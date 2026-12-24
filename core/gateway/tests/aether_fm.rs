// SPDX-License-Identifier: MIT OR Apache-2.0
//! A gateway and a client on two Aether FM daemons (Aether's `aetherd --air fm`, its harness's
//! FM channel between them): Phase F's session list run on the bench before the air. Mail moves
//! both ways with a 50 kB attachment, a second call follows, and a call loses its path for 90 s
//! in the middle of a 50 kB message and is called again until the message is through, stored
//! once.
//!
//! The daemons are started outside the test, by Aether's scenario harness holding two stations
//! on an FM path in real time. Their control addresses are given as `AETHER_FM_GATEWAY` and
//! `AETHER_FM_USER` (`ws://127.0.0.1:<port>/v1`), and the harness's command file, which cuts the
//! path, as `AETHER_FM_COMMANDS`:
//!
//! ```text
//! AETHER_FM_GATEWAY=ws://… AETHER_FM_USER=ws://… AETHER_FM_COMMANDS=…/channel.cmd \
//!   cargo test -p radiopost-gateway --test aether_fm -- --ignored --nocapture
//! ```

mod common;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use radiopost::message::Compression;
use radiopost_client::compose::{Draft, File};
use radiopost_client::session::{self, Kind, Options, Report};
use radiopost_client::store::Store;
use radiopost_gateway::{operator, station};
use radiopost_postoffice::serve;
use serde_json::json;

use common::{client, draft, key, post_office, scratch};

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} names an Aether FM daemon"))
}

fn bytes(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()[0]
        })
        .collect()
}

fn with_file(
    from: &str,
    to: &str,
    subject: &str,
    n: usize,
    seed: u64,
) -> radiopost::message::Message {
    Draft {
        from: from.into(),
        to: vec![to.into()],
        cc: Vec::new(),
        date: serve::now(),
        subject: subject.into(),
        body: "Phase F bench.\n".into(),
        files: vec![File {
            name: format!("f{seed}.bin"),
            media_type: "application/octet-stream".into(),
            data: bytes(n, seed),
        }],
        priority: 0,
        reply_to: None,
        form: None,
    }
    .message()
    .expect("a message")
}

/// Calls the gateway, says how it went, and the report.
fn call(user: &mut Store, modem: &str, what: &str) -> (Report, f64) {
    let start = Instant::now();
    let mut said = Vec::new();
    let report = session::call(
        user,
        "KK4ODA-1",
        Kind::Gateway,
        &Options::new(modem),
        &mut |s| {
            said.push(s.to_owned());
        },
    )
    .expect("called");
    let s = start.elapsed().as_secs_f64();
    let sent: usize = report.transmissions.iter().map(Vec::len).sum();
    let dupes = {
        let mut seen = std::collections::HashSet::new();
        report
            .transmissions
            .iter()
            .filter(|t| !seen.insert(t.as_slice()))
            .count()
    };
    println!(
        "{what}: {s:.1} s, {} transmissions ({sent} bytes, {dupes} repeated whole), delivered {}, \
         received {}, failed {:?}",
        report.transmissions.len(),
        report.delivered.len(),
        report.received.len(),
        report.failed,
    );
    for line in &said {
        println!("  | {line}");
    }
    (report, s)
}

fn drain(rx: &Receiver<String>) {
    while let Ok(line) = rx.recv_timeout(Duration::from_millis(200)) {
        println!("  gateway | {line}");
    }
}

/// The gateway KK4ODA-1 on the Aether FM daemon at `at_gateway`, registered from its operator's
/// client with one FM channel and answering: what it says.
fn fm_gateway(
    dir: &std::path::Path,
    running: &serve::Running,
    base: &str,
    po_key: &ed25519_dalek::SigningKey,
    at_gateway: String,
) -> Receiver<String> {
    // the gateway, registered from its operator's client with one FM channel
    let _operator = client(
        &dir.join("kk4oda"),
        running,
        po_key,
        "facundo@test.example",
        "KK4ODA",
    );
    let gw = dir.join("gateway");
    std::fs::create_dir_all(&gw).expect("a directory");
    station::write(&gw, "key.hex", &radiopost::cbor::hex(&key().to_bytes())).expect("written");
    station::Settings {
        callsign: "KK4ODA-1".into(),
        modem: at_gateway,
        more_modems: Vec::new(),
        country: "US".into(),
        post_offices: BTreeMap::from([("test.example".into(), base.to_owned())]),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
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
    let said = operator::register(
        &gw,
        &dir.join("kk4oda"),
        json!({"channels": [{"dial_hz": 145_530_000, "mode": "FM", "modem": "aether-fm",
                             "bandwidth_hz": 12_500}],
               "hours": "Test sessions only", "internet": true}),
    )
    .expect("registered");
    println!("{said}");
    let (tx, rx) = std::sync::mpsc::channel();
    let gw_dir = gw.clone();
    thread::spawn(move || {
        let _ = station::serve(&gw_dir, &mut |line| {
            let _ = tx.send(line.to_owned());
        });
    });
    let first = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the gateway says something");
    println!("  gateway | {first}");
    thread::sleep(Duration::from_secs(3));

    rx
}

#[test]
#[ignore = "needs two Aether FM daemons: AETHER_FM_GATEWAY, AETHER_FM_USER"]
fn phase_f_sessions_on_two_fm_daemons() {
    let at_gateway = env("AETHER_FM_GATEWAY");
    let at_user = env("AETHER_FM_USER");
    let commands = std::env::var("AETHER_FM_COMMANDS").ok();
    let dir = scratch("aether-fm");
    let (running, base, po_key) = post_office(&dir.join("po"));

    let rx = fm_gateway(&dir, &running, &base, &po_key, at_gateway);

    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );

    // step 2: first contact, three messages out and a 50 kB one waiting
    let short = draft(
        "club@test.example",
        "maria@example.com",
        "Short",
        "Check-in.\n",
    );
    let ten = with_file("club@test.example", "maria@example.com", "Ten", 10_000, 1);
    let fifty = with_file("club@test.example", "maria@example.com", "Fifty", 50_000, 2);
    let ids = [short.content_id(), ten.content_id(), fifty.content_id()];
    for m in [&short, &ten, &fifty] {
        user.queue(m).expect("queued");
    }
    let waiting = with_file("maria@example.com", "club@test.example", "Down", 50_000, 3);
    {
        let mut office = running.office();
        let serial = office.next_mailbox_serial("club@test.example");
        office.deliver(
            "club@test.example",
            serial,
            &waiting.air_form(Compression::Deflate),
            "maria@example.com",
            "Down",
            0,
            false,
        );
    }
    let (r, _) = call(&mut user, &at_user, "first contact");
    drain(&rx);
    assert_eq!(r.failed, None);
    assert_eq!(r.delivered, ids);
    assert_eq!(r.received, [waiting.content_id()]);

    // step 3: a known peer
    let again = draft(
        "club@test.example",
        "maria@example.com",
        "Again",
        "Known peer.\n",
    );
    user.queue(&again).expect("queued");
    let (r, _) = call(&mut user, &at_user, "known peer");
    drain(&rx);
    assert_eq!(r.delivered, [again.content_id()]);

    // step 4: the path cut for 90 s in the middle of a 50 kB message, then called again
    let cut = with_file("club@test.example", "maria@example.com", "Cut", 50_000, 4);
    user.queue(&cut).expect("queued");
    if let Some(path) = commands.clone() {
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(40));
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .expect("commands");
            writeln!(f, "outage 90").expect("written");
            println!("(the path is cut for 90 s)");
        });
    }
    let mut through = false;
    for n in 1..=4 {
        let (r, _) = call(&mut user, &at_user, &format!("broken link, call {n}"));
        drain(&rx);
        if r.delivered.contains(&cut.content_id()) {
            through = true;
            break;
        }
    }
    assert!(through, "the 50 kB message never went through");
    let office = running.office();
    let stored = office
        .state
        .outgoing
        .iter()
        .filter(|o| o.id == cut.content_id().text())
        .count();
    assert_eq!(stored, 1, "the cut message is stored once");
}
