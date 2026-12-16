// SPDX-License-Identifier: MIT OR Apache-2.0
//! The modems' adapters (RP-4 §9) a RadioPost program runs inside itself. A modem is named by its
//! own port with the modem's name (RP-0 §9.4) in front, such as `mercury://127.0.0.1:8400`. The
//! first time a program is given that address it starts the modem's adapter on a loopback port of
//! its own, keeps it while it runs, and reaches the modem through it. An adapter run this way is
//! the program's own release, so it updates when the program does, with nothing more to install
//! or start.
//!
//! `ws://…` is Aether's control API (RP-4 §9.1), whose adapter the gateway and the client ran
//! this way first. An Aether on this computer that listens for RPMI hosts itself (its ADR-0153)
//! is reached on that port instead, with no adapter between ([`native`]). An address with no name in front, `host:port`, is an adapter run as a program
//! of its own, and is reached as it is.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use radiopost_mercury::bridge::Dialect;

pub mod native;

/// Where an adapter run inside the program says what it saw of its modem, one line at a time.
pub type Note = Arc<dyn Fn(&str) + Send + Sync>;

/// The modems a program runs the adapter of: each name (RP-0 §9.4), and the port the modem
/// listens on unless set otherwise, for the examples in what is said.
const NAMED: [(&str, u16); 6] = [
    ("mercury", 8300),
    ("data2g", 8300),
    ("vara-hf", 8300),
    ("vara-fm", 8300),
    ("ardop", 8515),
    ("ax25", 8000),
];

/// A modem whose adapter runs inside the program, and where it is reached.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Builtin {
    /// Aether HF, by its control API's URL (RP-4 §9.1).
    Aether(String),
    /// A modem behind VARA's host interface, by its command port: Mercury (§9.6), VARA HF and
    /// VARA FM (§9.2), Data2G (§9.7).
    Tnc(Dialect, String),
    /// ARDOP, by its command port (§9.3).
    Ardop(String),
    /// AX.25 packet, by a TNC's AGWPE port and the TNC's radio port, 0 for its first (§9.4).
    Packet(String, u8),
}

impl Builtin {
    /// Reads a modem's address: `None` for an adapter's own `host:port`.
    ///
    /// # Errors
    ///
    /// A name in front that is no modem RadioPost runs the adapter of, or an address after it that
    /// is not `host:port`.
    pub fn of(modem: &str) -> Result<Option<Builtin>, String> {
        let modem = modem.trim();
        if modem.starts_with("ws://") {
            return Ok(Some(Builtin::Aether(modem.to_owned())));
        }
        let Some((name, rest)) = modem.split_once("://") else {
            return Ok(None);
        };
        let name = name.to_ascii_lowercase();
        let Some(&(_, port)) = NAMED.iter().find(|(n, _)| *n == name) else {
            let names: Vec<&str> = NAMED.iter().map(|(n, _)| *n).collect();
            return Err(format!(
                "{modem}: RadioPost runs no adapter for `{name}`. It runs one for {}, and for \
                 Aether HF at ws://…; any other modem's adapter is given as host:port",
                names.join(", ")
            ));
        };
        let (at, radio_port) = match rest.split_once('/') {
            // a TNC's radio ports are numbered, 0 the first (AGWPE)
            Some((at, n)) if name == "ax25" => match n.parse::<u8>() {
                Ok(n) => (at, n),
                Err(_) => {
                    return Err(format!(
                        "{modem}: after the AGWPE port, the TNC's radio port is a number from 0, \
                         such as ax25://127.0.0.1:8000/1"
                    ));
                }
            },
            Some(_) => {
                return Err(format!(
                    "{modem}: give the modem's port alone, such as {name}://127.0.0.1:{port}"
                ));
            }
            None => (rest, 0),
        };
        let fits = at
            .rsplit_once(':')
            .is_some_and(|(host, p)| !host.is_empty() && p.parse::<u16>().is_ok_and(|p| p > 0));
        if !fits {
            return Err(format!(
                "{modem}: give the modem's port as host:port, such as {name}://127.0.0.1:{port}"
            ));
        }
        let at = at.to_owned();
        Ok(Some(match name.as_str() {
            "mercury" => Builtin::Tnc(Dialect::Mercury, at),
            "data2g" => Builtin::Tnc(Dialect::Data2G, at),
            "vara-hf" => Builtin::Tnc(Dialect::VaraHf, at),
            "vara-fm" => Builtin::Tnc(Dialect::VaraFm, at),
            "ardop" => Builtin::Ardop(at),
            _ => Builtin::Packet(at, radio_port),
        }))
    }

    /// The modem, as its adapter's lines in the program's log name it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Builtin::Aether(_) => "Aether",
            Builtin::Tnc(dialect, _) => dialect.name(),
            Builtin::Ardop(_) => "ARDOP",
            Builtin::Packet(..) => "Packet",
        }
    }

    /// Starts the adapter on a loopback port the system picks, and returns it. `log` is the
    /// program's log file, which Aether's adapter offers to Aether (RP-4 §9.1).
    fn start(&self, note: Note, log: Option<PathBuf>) -> std::io::Result<SocketAddr> {
        const ANY: &str = "127.0.0.1:0";
        match self {
            Builtin::Aether(url) => radiopost_aether::serve::listen_noting(ANY, url, note, log),
            Builtin::Tnc(dialect, at) => {
                radiopost_mercury::serve::listen_speaking(ANY, at, *dialect, note)
            }
            Builtin::Ardop(at) => radiopost_ardop::listen(ANY, at, note),
            Builtin::Packet(at, port) => radiopost_packet::serve::listen(ANY, at, *port, note),
        }
    }
}

/// The adapter to reach `modem` through: for a modem named with its adapter's name in front, the
/// one this program runs for it, started the first time and kept, one for each address; `None` for
/// an adapter's own `host:port`. `say` takes the adapter's lines, each after its modem's name;
/// `log` is the program's log file.
///
/// # Errors
///
/// The address does not read ([`Builtin::of`]), or the adapter could not take a port.
pub fn adapter_for(
    modem: &str,
    say: impl Fn(&str) + Send + Sync + 'static,
    log: Option<PathBuf>,
) -> Result<Option<SocketAddr>, String> {
    static RUNNING: OnceLock<Mutex<HashMap<Builtin, SocketAddr>>> = OnceLock::new();
    let Some(builtin) = Builtin::of(modem)? else {
        return Ok(None);
    };
    if let Builtin::Aether(url) = &builtin
        && let Some(at) = native::rpmi_port(url)
    {
        // asked each time: an Aether updated, restarted or stopped since is found as it is now
        static SAID: OnceLock<Mutex<HashMap<String, SocketAddr>>> = OnceLock::new();
        let mut said = SAID
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if said.get(url) != Some(&at) {
            said.insert(url.clone(), at);
            say(&format!(
                "Aether at {url} speaks RPMI itself, on {at}: reached there"
            ));
            if let Some(log) = log.as_deref().and_then(|p| p.to_str()) {
                native::offer_log(url, log);
            }
        }
        return Ok(Some(at));
    }
    let mut running = RUNNING
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(at) = running.get(&builtin) {
        return Ok(Some(*at));
    }
    let name = builtin.name();
    let note: Note = Arc::new(move |line: &str| say(&format!("{name} adapter: {line}")));
    let at = builtin
        .start(note, log)
        .map_err(|e| format!("cannot start the {name} adapter: {e}"))?;
    running.insert(builtin, at);
    Ok(Some(at))
}

#[cfg(test)]
mod tests {
    use super::{Builtin, Dialect, adapter_for};
    use rpmi::host::{Event, Host};
    use rpmi::tcp::Connection;
    use std::time::Duration;

    #[test]
    fn an_address_names_the_modem_whose_adapter_runs_here() {
        let cases = [
            ("127.0.0.1:8601", None),
            (
                "ws://127.0.0.1:8515/v1",
                Some(Builtin::Aether("ws://127.0.0.1:8515/v1".into())),
            ),
            (
                "mercury://127.0.0.1:8400",
                Some(Builtin::Tnc(Dialect::Mercury, "127.0.0.1:8400".into())),
            ),
            (
                " Data2G://127.0.0.1:8500 ",
                Some(Builtin::Tnc(Dialect::Data2G, "127.0.0.1:8500".into())),
            ),
            (
                "vara-hf://pi:8300",
                Some(Builtin::Tnc(Dialect::VaraHf, "pi:8300".into())),
            ),
            (
                "vara-fm://127.0.0.1:8300",
                Some(Builtin::Tnc(Dialect::VaraFm, "127.0.0.1:8300".into())),
            ),
            (
                "ardop://127.0.0.1:8515",
                Some(Builtin::Ardop("127.0.0.1:8515".into())),
            ),
            (
                "ax25://127.0.0.1:8000",
                Some(Builtin::Packet("127.0.0.1:8000".into(), 0)),
            ),
            (
                "ax25://127.0.0.1:8000/1",
                Some(Builtin::Packet("127.0.0.1:8000".into(), 1)),
            ),
        ];
        for (modem, want) in cases {
            assert_eq!(Builtin::of(modem), Ok(want), "{modem}");
        }
    }

    #[test]
    fn an_address_that_names_no_modem_or_no_port_is_refused() {
        for (modem, says) in [
            ("tcp://127.0.0.1:8600", "runs no adapter for `tcp`"),
            ("winmor://127.0.0.1:8500", "mercury, data2g, vara-hf"),
            ("mercury://", "such as mercury://127.0.0.1:8300"),
            ("mercury://127.0.0.1", "as host:port"),
            ("data2g://127.0.0.1:port", "such as data2g://127.0.0.1:8300"),
            ("ardop://:8515", "as host:port"),
            ("mercury://127.0.0.1:0", "as host:port"),
            ("mercury://127.0.0.1:8400/1", "the modem's port alone"),
            ("ax25://127.0.0.1:8000/x", "radio port is a number"),
            ("ax25://127.0.0.1:8000/300", "radio port is a number"),
        ] {
            let said = Builtin::of(modem).expect_err(modem);
            assert!(said.contains(says), "{modem}: {said}");
        }
    }

    /// A port nothing listens on: a modem that is not running.
    fn nobody() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = listener.local_addr().expect("its address");
        drop(listener);
        at.to_string()
    }

    /// What the adapter at `at` answers a host's `hello`.
    fn hello(at: std::net::SocketAddr) -> Event {
        let mut conn = Connection::open(at).expect("the adapter listens");
        conn.set_timeout(Some(Duration::from_secs(10)))
            .expect("a wait");
        conn.send(&Host::new().hello("a test")).expect("hello sent");
        let m = conn.read_message().expect("an answer").expect("not closed");
        Event::read(&m).expect("an event")
    }

    #[test]
    fn each_modem_s_adapter_starts_once_and_says_which_modem_it_could_not_reach() {
        for (name, says) in [
            ("mercury", "Mercury at"),
            ("data2g", "Data2G at"),
            ("vara-hf", "VARA HF at"),
            ("vara-fm", "VARA FM at"),
            ("ardop", "ARDOP at"),
            ("ax25", "the TNC's AGWPE port at"),
        ] {
            let modem = format!("{name}://{}", nobody());
            let at = adapter_for(&modem, |_| {}, None)
                .expect("started")
                .expect("an adapter runs here");
            assert_eq!(
                adapter_for(&modem, |_| {}, None),
                Ok(Some(at)),
                "{modem}: the same adapter again"
            );
            match hello(at) {
                Event::Error { code, text, .. } => {
                    assert_eq!(code, "no-modem", "{modem}");
                    let text = text.unwrap_or_default();
                    assert!(text.starts_with(says), "{modem}: {text}");
                }
                other => panic!("{modem}: {other:?}"),
            }
        }
        assert_eq!(adapter_for("127.0.0.1:8601", |_| {}, None), Ok(None));
    }
}
