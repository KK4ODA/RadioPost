// SPDX-License-Identifier: MIT OR Apache-2.0
//! The local link on the station's Wi-Fi (design 10 §11): a station's gateway answers its local
//! link on every interface at `rpmi::local_link::STATION_PORT` while its post office runs, and a
//! client whose post office is the station's finds it from the base URL and carries mail over it
//! with no radio. The test is the pass criteria N1 to N4 (§12); N5 is the client's own unit test.
//!
//! The link takes ports 8622 and 8623 on this computer, and is started once a process, so this
//! file holds one test. Another address of this computer stands for the station's Wi-Fi where it
//! has one; with only loopback, N1's check of another address is said and skipped.

mod common;

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::home::{self, Making};
use radiopost_gateway::local_link;
use radiopost_gateway::panel::Panel;
use radiopost_gateway::runner::Runner;
use radiopost_gateway::station::Settings;
use rpmi::host::Host;
use serde_json::{Value, json};

use common::{draft, loopback, scratch};

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

/// This computer's address toward the rest of the network, when it has one other than loopback.
/// A UDP socket "connected" to a documentation address sends nothing.
fn network_address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

fn answers(at: SocketAddr) -> bool {
    TcpStream::connect_timeout(&at, Duration::from_millis(500)).is_ok()
}

fn running(runner: &Arc<Runner>) -> SocketAddr {
    runner.start().expect("answering");
    let panel = Panel::new(runner.clone(), None)
        .start("127.0.0.1:0")
        .expect("a panel");
    let until = Instant::now() + Duration::from_secs(20);
    while runner.monitor().status().state != "listening" {
        assert!(Instant::now() < until, "never listening");
        thread::sleep(Duration::from_millis(50));
    }
    panel
}

fn post(at: SocketAddr, path: &str, body: &Value) -> Value {
    let mut s = TcpStream::connect(at).expect("connected");
    let body = body.to_string();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-RadioPost: 1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        at.port(),
        body.len()
    )
    .expect("sent");
    let mut text = String::new();
    s.read_to_string(&mut text).expect("an answer");
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or_default();
    serde_json::from_str(body).expect("JSON")
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn n1_to_n4_the_station_answers_its_local_link_on_its_network() {
    local_link::offer();
    let dir = scratch("station-link");
    let wide = network_address();
    let station_port = rpmi::local_link::station_port().expect("the station's port");
    let loop_port = rpmi::local_link::port().expect("the local link's port");

    // N1, its second half: the link as a gateway that is not a station starts it stays on
    // loopback, and nothing answers 8623
    local_link::start("N0CALL-5").expect("the local link");
    assert!(answers(SocketAddr::from(([127, 0, 0, 1], loop_port))));
    assert!(
        !answers(SocketAddr::from(([127, 0, 0, 1], station_port))),
        "8623 open without a station"
    );
    if let Some(ip) = wide {
        assert!(
            !answers(SocketAddr::from((ip, loop_port))),
            "8622 off loopback"
        );
        assert!(
            !answers(SocketAddr::from((ip, station_port))),
            "8623 off loopback"
        );
    }

    // the station, named for this network
    let (_air2, _, at_gateway) = loopback();
    let gw = dir.join("station");
    let made = home::make(
        &gw,
        &Making {
            domain: "field.n0call.org".into(),
            station_name: "station-n1.local".into(),
            operator: "N0CALL".into(),
            operator_address: "n0call@field.n0call.org".into(),
            operator_name: "Station Operator".into(),
            callsign: "N0CALL-10".into(),
            country: "US".into(),
            grid: "EM73".into(),
            modem: at_gateway.to_string(),
            operator_checks_rules: true,
            api_port: free_port(),
        },
    )
    .expect("a station");
    let mut s = Settings::load(&gw).expect("settings");
    s.resolver = "http://127.0.0.1:9/resolve".into();
    s.save(&gw).expect("saved");
    let runner = Arc::new(Runner::new(&gw));
    let panel = running(&runner);

    // N1: 8623 answers on another address, naming the gateway; 8622 stays on loopback
    let until = Instant::now() + Duration::from_secs(10);
    let probe_at = SocketAddr::from((wide.unwrap_or(Ipv4Addr::LOCALHOST), station_port));
    let named = loop {
        let mut conn = rpmi::tcp::Connection::open(probe_at).expect("8623 answers");
        conn.set_timeout(Some(Duration::from_secs(2)))
            .expect("a timeout");
        conn.send(&Host::new().hello("test")).expect("sent");
        let said = loop {
            let m = conn.read_message().expect("read").expect("a message");
            if let Ok(rpmi::host::Event::Hello { modem, .. }) = rpmi::host::Event::read(&m) {
                break modem;
            }
        };
        conn.close();
        if said.ends_with("N0CALL-10") || Instant::now() > until {
            break said;
        }
        thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(named, "RadioPost Gateway local link N0CALL-10");
    match wide {
        Some(ip) => assert!(
            !answers(SocketAddr::from((ip, loop_port))),
            "8622 off loopback"
        ),
        None => eprintln!("N1: this computer has only loopback; another address not checked"),
    }

    // N2: Ruth, enrolled at the station, finds its gateway from her post office's base URL
    let mut ruth = Store::open(&dir.join("ruth")).expect("a home");
    radiopost_client::near::take(
        &mut ruth,
        &made.base_url,
        "field.n0call.org",
        &made.fingerprint,
    )
    .expect("taken by the card");
    let card = post(
        panel,
        "/api/users/code",
        &json!({"address": "ruth@field.n0call.org", "operator": "WD5EMA"}),
    );
    radiopost_client::online::enroll(
        &mut ruth,
        None,
        "ruth@field.n0call.org",
        "WD5EMA",
        card["code"].as_str().expect("a code"),
    )
    .expect("enrolled");
    let base = ruth.post_office.clone().expect("the station's post office");
    let (callsign, link) =
        radiopost_client::start::station_gateway(&base).expect("the station's gateway found");
    assert_eq!(callsign, "N0CALL-10");
    assert!(link.ends_with(&format!(":{station_port}")), "{link}");

    // N4: a stranger on the network claims the gateway's callsign and listens
    let mut stranger = rpmi::tcp::Connection::open(probe_at).expect("8623");
    stranger
        .set_timeout(Some(Duration::from_millis(200)))
        .expect("a timeout");
    let mut host = Host::new();
    stranger.send(&host.hello("stranger")).expect("sent");
    stranger
        .send(&host.callsigns(&["N0CALL-10"]))
        .expect("sent");
    stranger.send(&host.listen(true)).expect("sent");

    // N2: mail both ways over 8623
    let to_operator = ruth
        .queue(&draft(
            "ruth@field.n0call.org",
            "n0call@field.n0call.org",
            "Water at the school",
            "The school has drinking water until 6 pm.\n",
        ))
        .expect("queued");
    let to_self = ruth
        .queue(&draft(
            "ruth@field.n0call.org",
            "ruth@field.n0call.org",
            "Note to self",
            "Bring the radio's charger.\n",
        ))
        .expect("queued");
    let first = session::call(
        &mut ruth,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&link),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(first.failed, None);
    assert_eq!(first.delivered, [to_operator, to_self]);
    let second = session::call(
        &mut ruth,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&link),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(second.failed, None);
    assert!(second.received.contains(&to_self), "{:?}", second.received);

    // N3: a credential from another post office moves no mail
    let (other, _, other_key) = common::post_office(&dir.join("other-po"));
    let mut outsider = common::client(
        &dir.join("outsider"),
        &other,
        &other_key,
        "sam@test.example",
        "N0CALL",
    );
    let id = outsider
        .queue(&draft(
            "sam@test.example",
            "n0call@field.n0call.org",
            "Let me in",
            "From another post office.\n",
        ))
        .expect("queued");
    let refused = session::call(
        &mut outsider,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&link),
        &mut |_| {},
    );
    match refused {
        Ok(r) => {
            assert!(r.failed.is_some(), "a foreign credential was taken");
            assert!(!r.delivered.contains(&id));
        }
        Err(e) => eprintln!("N3: refused before a session: {e}"),
    }
    // N4: the stranger hears no laptop's call, not even with the gateway no longer answering
    runner.stop();
    thread::sleep(Duration::from_secs(1));
    let mut caller = rpmi::tcp::Connection::open(probe_at).expect("8623");
    let mut laptop = Host::new();
    caller.send(&laptop.hello("laptop")).expect("sent");
    caller.send(&laptop.callsigns(&["WD5EMA"])).expect("sent");
    caller
        .send(&laptop.connect("N0CALL-10", Some("WD5EMA"), None))
        .expect("sent");
    let mut heard = Vec::new();
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        if let Ok(Some(m)) = stranger.read_message() {
            heard.push(m);
        }
    }
    assert!(
        !heard
            .iter()
            .any(|m| m.get("op").and_then(Value::as_str) == Some("incoming")),
        "the stranger was called: {heard:?}"
    );
    caller.close();
    stranger.close();
}
