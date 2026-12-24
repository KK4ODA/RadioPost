// SPDX-License-Identifier: MIT OR Apache-2.0
//! The local link: a modem with no radio that joins the gateway to the RadioPost app on the same
//! computer, so its operator can collect the mail it holds while the Internet is down.
//!
//! The operator's app cannot call the gateway by radio: both run on one radio, which does not
//! hear itself. The local link is RP-4's loopback channel (`rpmi::channel`) inside the gateway's
//! process, with two stations: the gateway's, which it opens as one more modem, and the app's,
//! served on `127.0.0.1` at `rpmi::local_link::PORT`. A call over it is an ordinary gateway
//! session (RP-3), so the credential is checked as on the air, the copies picked up are recorded
//! with the caller's own signed statement and reported later (RP-7 §3.1), and what the caller
//! sends goes into the queue.
//!
//! Nothing on it is on the air, so the modem says it checks the band rules (RP-4 §8): there are
//! none to check. It listens on loopback, and a station's gateway also on every interface at
//! `rpmi::local_link::STATION_PORT` once its post office runs ([`widen`], design 10 §11), so the
//! laptops on the station's network reach it too. Both ends are the app's station of the channel.
//!
//! It is started once a process ([`start`]): the answering loop starts again when Setup is saved,
//! and the listening sockets stay with the process. Its `hello` names the gateway
//! (`HELLO` and the callsign), set at each start of the loop.

use std::net::SocketAddr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rpmi::channel::{Channel, StationConfig};
use rpmi::local_link::{HELLO, port};
use rpmi::tcp::Server;
use rpmi::wire::Caps;

/// The gateway's station on the channel, and the app's.
const GATEWAY: usize = 0;
const APP: usize = 1;

/// The local link, once started.
struct Link {
    server: Server,
    /// Where the gateway opens its end, as a modem's address.
    gateway_at: SocketAddr,
    /// Where the app reaches it.
    app_at: SocketAddr,
}

static LINK: OnceLock<Result<Link, String>> = OnceLock::new();

/// The app's end on every interface, once a station's post office has asked for it.
static WIDE: OnceLock<Result<SocketAddr, String>> = OnceLock::new();

/// Whether this program offers the local link: the gateway's own programs do ([`offer`]); a
/// program that runs several gateways, such as a test, does not, since a computer has one.
static OFFERED: AtomicBool = AtomicBool::new(false);

/// Offers the local link from this program: the answering loop starts it beside the modems.
pub fn offer() {
    OFFERED.store(true, Ordering::Relaxed);
}

/// Whether [`offer`] was called.
#[must_use]
pub fn offered() -> bool {
    OFFERED.load(Ordering::Relaxed)
}

/// What the modem can do: links at once, delivery reported, no busy channel, no radio.
fn caps() -> Caps {
    Caps {
        bandwidths: Vec::new(),
        max_links: 1,
        delivery: true,
        broadcast: false,
        quality: false,
        busy: false,
        regulatory: true,
        max_queue: 1 << 16,
        shared: true,
        ..Caps::default()
    }
}

fn station(name: &str) -> StationConfig {
    StationConfig {
        name: name.to_owned(),
        modem: HELLO.to_owned(),
        caps: caps(),
        prefix: name[..1].to_owned(),
        frame_bytes: 4096,
        dial_hz: None,
    }
}

fn open() -> Result<Link, String> {
    let port = port().ok_or("turned off")?;
    let mut channel = Channel::new();
    let gateway = channel.add_station(station("gateway"));
    let app = channel.add_station(station("app"));
    debug_assert_eq!((gateway, app), (GATEWAY, APP));
    let server = Server::new(channel, Duration::from_secs(30));
    // the app's end first: a port taken (another gateway on this computer) leaves no half link
    let app_at = server
        .listen(APP, ("127.0.0.1", port))
        .map_err(|e| format!("127.0.0.1:{port} cannot be taken ({e})"))?;
    let gateway_at = server
        .listen(GATEWAY, ("127.0.0.1", 0))
        .map_err(|e| format!("no port for the gateway's end ({e})"))?;
    Ok(Link {
        server,
        gateway_at,
        app_at,
    })
}

/// Starts the local link, or finds it started, naming the gateway `callsign` in its `hello`:
/// the address of the gateway's end, to open as a modem, and of the app's. `Err` says why there
/// is none.
///
/// # Errors
///
/// Turned off by `rpmi::local_link::PORT_VARIABLE`, or the port is taken.
pub fn start(callsign: &str) -> Result<(String, String), String> {
    match LINK.get_or_init(open) {
        Ok(link) => {
            let words = format!("{HELLO} {callsign}");
            link.server.with_channel(|c| {
                c.set_modem(GATEWAY, &words);
                c.set_modem(APP, &words);
            });
            Ok((link.gateway_at.to_string(), link.app_at.to_string()))
        }
        Err(e) => Err(e.clone()),
    }
}

/// Opens the app's end of the local link on every interface as well, at
/// `rpmi::local_link::STATION_PORT`, for the laptops on a station's network (design 10 §11):
/// once a process, by a program that offers the link ([`offer`]). The address it listens at, or
/// why there is none.
///
/// # Errors
///
/// Not offered, turned off by either port's variable, or a port is taken.
pub fn widen() -> Result<SocketAddr, String> {
    if !offered() {
        return Err("not offered by this program".into());
    }
    WIDE.get_or_init(|| {
        let link = LINK.get_or_init(open).as_ref().map_err(Clone::clone)?;
        let port = rpmi::local_link::station_port().ok_or("turned off")?;
        link.server
            .listen(APP, ("0.0.0.0", port))
            .map_err(|e| format!("port {port} cannot be taken ({e})"))
    })
    .clone()
}
