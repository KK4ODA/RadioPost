// SPDX-License-Identifier: MIT OR Apache-2.0
//! A gateway on a real Data2G (wishlist W26, RP-4 §9.7): KK4ODA-1 answers on Data2G alone, and on
//! Data2G as its third modem, beside two loopback channels, the first in Aether's place. Data2G is
//! reached through the VARA adapter speaking Data2G. A user calls it over a second Data2G, whose
//! audio is joined to the gateway's by two named pipes, as Data2G's own end-to-end test joins them.
//! Mail moves both ways. (`several_modems.rs` checks that the other modems hold while one carries a
//! session.)
//!
//! It needs a `data2g-host` of 1.0.0-beta1 or later, named by `DATA2G` (built as
//! `adapters/vara/tests/data2g_host.rs` says), and takes as long as the session takes on the air
//! (24 seconds here):
//!
//! ```text
//! DATA2G=/path/to/data2g-host cargo test -p radiopost-gateway --test data2g -- --ignored
//! ```

#![cfg(unix)]

mod common;

use std::collections::BTreeMap;
use std::fs::File;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use radiopost::message::Compression;
use radiopost_client::session::{self, Kind, Options};
use radiopost_gateway::{operator, station};
use radiopost_mercury::bridge::Dialect;
use radiopost_mercury::serve::{Note, listen_speaking};
use serde_json::json;

use common::{client, draft, key, loopback, post_office, scratch};

/// A `data2g-host` with no radio and no sound card, its audio on two pipes.
struct Data2G {
    child: Child,
    log: PathBuf,
}

impl Drop for Data2G {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Data2G {
    /// Starts one on free ports, hearing `rx` and sending on `tx`; its command port.
    fn start(binary: &str, dir: &Path, name: &str, rx: &Path, tx: &Path) -> (Data2G, u16) {
        let (base, kiss) = ports();
        let conf = dir.join(format!("{name}.conf"));
        File::create(&conf).expect("an empty settings file: none of the user's is read");
        let log = dir.join(format!("{name}.log"));
        let child = Command::new(binary)
            .arg("--config")
            .arg(&conf)
            .args(["--command-port", &base.to_string()])
            .args(["--kiss-port", &kiss.to_string()])
            .arg("--audio-io")
            .arg(format!("pipe:{},{}", rx.display(), tx.display()))
            .args(["--no-rig", "--no-realtime", "--threads", "2"])
            .stdout(Stdio::from(File::create(&log).expect("a log")))
            .stderr(Stdio::from(
                File::create(dir.join(format!("{name}.err"))).expect("a log"),
            ))
            .spawn()
            .expect("data2g-host starts");
        let mut modem = Data2G { child, log };
        modem.ready(base);
        (modem, base)
    }

    /// Waits for the command port, as long as the modem runs.
    fn ready(&mut self, base: u16) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                panic!("data2g-host exited {status}: see {}", self.log.display());
            }
            if TcpStream::connect(("127.0.0.1", base)).is_ok() {
                // that connection was a command client: let Data2G see it go
                thread::sleep(Duration::from_millis(300));
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        panic!("data2g-host's command port {base} never opened");
    }
}

/// A free port whose next is free too (Data2G's command and data ports), and one for its KISS port.
fn ports() -> (u16, u16) {
    for _ in 0..200 {
        let a = TcpListener::bind("127.0.0.1:0").expect("a port");
        let base = a.local_addr().expect("bound").port();
        let Some(next) = base.checked_add(1) else {
            continue;
        };
        let Ok(b) = TcpListener::bind(("127.0.0.1", next)) else {
            continue;
        };
        let c = TcpListener::bind("127.0.0.1:0").expect("a port");
        let kiss = c.local_addr().expect("bound").port();
        drop((a, b, c));
        return (base, kiss);
    }
    panic!("no two ports in a row are free");
}

fn fifo(path: &Path) {
    let _ = std::fs::remove_file(path);
    let made = Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "mkfifo {}", path.display());
}

/// The VARA adapter speaking Data2G, in front of the Data2G whose command port is `base`.
fn adapter(base: u16) -> SocketAddr {
    let quiet: Note = Arc::new(|_: &str| {});
    listen_speaking(
        "127.0.0.1:0",
        &format!("127.0.0.1:{base}"),
        Dialect::Data2G,
        quiet,
    )
    .expect("a port")
}

/// Lines the gateway says until one matches `what`, within `wait`.
fn until(rx: &Receiver<String>, what: &str, wait: Duration) -> Vec<String> {
    let deadline = Instant::now() + wait;
    let mut lines = Vec::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(line) = rx.recv_timeout(left) else {
            break;
        };
        let found = line.contains(what);
        lines.push(line);
        if found {
            return lines;
        }
    }
    panic!("never said {what:?}: {lines:#?}");
}

#[test]
#[ignore = "needs a data2g-host binary: DATA2G=<path>"]
fn a_gateway_answers_on_data2g_beside_two_other_modems() {
    mail_crosses("data2g-third", 2);
}

#[test]
#[ignore = "needs a data2g-host binary: DATA2G=<path>"]
fn a_gateway_answers_on_data2g_alone() {
    mail_crosses("data2g-alone", 0);
}

/// KK4ODA-1 answers on `others` loopback modems nobody calls on, then on Data2G; WD5EMA calls it
/// over a second Data2G, and mail moves both ways.
#[allow(
    clippy::too_many_lines,
    reason = "one gateway's session, told in order"
)]
fn mail_crosses(name: &str, others: usize) {
    let binary = std::env::var("DATA2G").expect("DATA2G names a data2g-host binary");
    let dir = scratch(name);
    let (running, base, po_key) = post_office(&dir.join("po"));

    // the loopback channels, kept open for the test
    let loopbacks: Vec<_> = (0..others).map(|_| loopback()).collect();
    let mut modems: Vec<String> = loopbacks.iter().map(|(_, _, at)| at.to_string()).collect();
    // Data2G at the gateway, and the user's, each hearing what the other sends
    let (to_user, to_gateway) = (dir.join("to-user"), dir.join("to-gateway"));
    fifo(&to_user);
    fifo(&to_gateway);
    let (_gateway_modem, gateway_base) =
        Data2G::start(&binary, &dir, "gateway", &to_gateway, &to_user);
    let (_user_modem, user_base) = Data2G::start(&binary, &dir, "user", &to_user, &to_gateway);
    let data2g = adapter(gateway_base).to_string();
    modems.push(data2g.clone());
    let user_adapter = adapter(user_base);

    let _operator = client(
        &dir.join("kk4oda"),
        &running,
        &po_key,
        "facundo@test.example",
        "KK4ODA",
    );
    let gw = dir.join("gateway");
    std::fs::create_dir_all(&gw).expect("a directory");
    station::write(&gw, "key.hex", &radiopost::cbor::hex(&key().to_bytes())).expect("written");
    station::Settings {
        callsign: "KK4ODA-1".into(),
        modem: modems[0].clone(),
        more_modems: modems[1..].to_vec(),
        country: "US".into(),
        post_offices: BTreeMap::from([("test.example".into(), base.clone())]),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
        // Data2G checks no band rules and does not say where the radio's dial is
        operator_checks_rules: true,
        answer_at_start: true,
        report_status: false,
        copies: None,
        partners: Vec::new(),
        windows: Vec::new(),
        scan: Vec::new(),
        station: None,
    }
    .save(&gw)
    .expect("saved");
    let mut channels =
        vec![json!({"dial_hz": 7_101_000, "mode": "USB", "modem": "data2g", "bandwidth_hz": 2300})];
    if others > 0 {
        channels.insert(
            0,
            json!({"dial_hz": 7_101_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300}),
        );
    }
    operator::register(
        &gw,
        &dir.join("kk4oda"),
        json!({"channels": channels, "hours": "always", "internet": true}),
    )
    .expect("registered");
    let (tx, rx) = std::sync::mpsc::channel();
    let gw_dir = gw.clone();
    thread::spawn(move || {
        let _ = station::serve(&gw_dir, &mut |line| {
            let _ = tx.send(line.to_owned());
        });
    });
    let wait = Duration::from_secs(60);
    until(
        &rx,
        &format!("listening as KK4ODA-1 on {}", modems.join(" and ")),
        wait,
    );
    for more in &modems[1..] {
        until(&rx, &format!("also listening on {more}"), wait);
    }

    // the user, WD5EMA, on Data2G: one message out, and one waiting at the post office
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let out = draft(
        "club@test.example",
        "maria@example.com",
        "Net tonight",
        "Check-ins start at 8 pm on 3.590.\n",
    );
    let out_id = user.queue(&out).expect("queued");
    let waiting = draft(
        "maria@example.com",
        "club@test.example",
        "Re: Net tonight",
        "Count me in.\n",
    );
    {
        let mut office = running.office();
        let serial = office.next_mailbox_serial("club@test.example");
        office.deliver(
            "club@test.example",
            serial,
            &waiting.air_form(Compression::Deflate),
            "maria@example.com",
            "Re: Net tonight",
            0,
            false,
        );
    }
    let mut said = Vec::new();
    let report = session::call(
        &mut user,
        "KK4ODA-1",
        Kind::Gateway,
        &Options::new(&user_adapter.to_string()),
        &mut |s| said.push(s.to_owned()),
    )
    .expect("called");
    assert_eq!(report.failed, None, "{said:?}");
    assert_eq!(report.delivered, [out_id], "{said:?}");
    assert_eq!(report.received, [waiting.content_id()], "{said:?}");

    // the gateway carried it on Data2G, and the post office has the message to send on
    let lines = until(&rx, "the session with WD5EMA is over", wait);
    let called = if others == 0 {
        "WD5EMA called".to_owned()
    } else {
        format!("WD5EMA called on {data2g}")
    };
    assert!(lines.contains(&called), "{lines:#?}");
    let office = running.office();
    let outgoing: Vec<&str> = office
        .state
        .outgoing
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(outgoing, [out_id.text().as_str()]);
    drop(office);
    drop(loopbacks);
    let _ = std::fs::remove_dir_all(dir.as_path() as &Path);
}
