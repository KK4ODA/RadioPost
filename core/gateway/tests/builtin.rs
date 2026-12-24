// SPDX-License-Identifier: MIT OR Apache-2.0
//! Adapters the programs run inside themselves (`radiopost_builtin`): KK4ODA-1 answers on a
//! loopback channel in Aether's place and on Mercury, named in its More modems as
//! `mercury://host:port`, Mercury's own control port. A user calls it with `mercury://` as its
//! modem too. Neither starts an adapter program: each runs Mercury's adapter itself. The two
//! Mercury modems are the adapter's stand-in (`adapters/mercury/tests/common`), on one channel.
//! Mail moves both ways.

mod common;

#[path = "../../../adapters/mercury/tests/common/mod.rs"]
mod air;

use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use radiopost::message::Compression;
use radiopost_client::session::{self, Kind, Options};
use radiopost_gateway::{operator, station};
use serde_json::json;

use common::{client, draft, key, loopback, post_office, scratch};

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
#[allow(
    clippy::too_many_lines,
    reason = "one gateway's session, told in order"
)]
fn a_gateway_and_a_user_reach_mercury_through_adapters_of_their_own() {
    let dir = scratch("builtin-mercury");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (air, [at_gateway, at_user]) = air::Air::new();
    let (_channel, _station, first) = loopback();
    let mercury = format!("mercury://{at_gateway}");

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
        modem: first.to_string(),
        more_modems: vec![mercury.clone()],
        country: "US".into(),
        post_offices: BTreeMap::from([("test.example".into(), base.clone())]),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
        // Mercury checks no band rules and does not say where the radio's dial is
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
    operator::register(
        &gw,
        &dir.join("kk4oda"),
        json!({"channels": [
            {"dial_hz": 7_101_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300},
            {"dial_hz": 7_101_000, "mode": "USB", "modem": "mercury", "bandwidth_hz": 2300},
        ], "hours": "always", "internet": true}),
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
        &format!("listening as KK4ODA-1 on {first} and {mercury}"),
        wait,
    );
    // Mercury's adapter, run by the gateway, reached the stand-in and says when a call arrives
    let opened = until(&rx, &format!("also listening on {mercury}"), wait);
    assert!(
        !opened
            .iter()
            .any(|l| l.contains("does not say when a call")),
        "{opened:#?}"
    );
    // the adapter's LISTEN ON may reach the stand-in just after the gateway says it listens
    let by = std::time::Instant::now() + Duration::from_secs(5);
    while !air.listening(0) && std::time::Instant::now() < by {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(air.listening(0), "the gateway's Mercury listens");

    // the user, WD5EMA, on Mercury: one message out, and one waiting at the post office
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
        &Options::new(&format!("mercury://{at_user}")),
        &mut |s| said.push(s.to_owned()),
    )
    .expect("called");
    assert_eq!(report.failed, None, "{said:?}");
    assert_eq!(report.delivered, [out_id], "{said:?}");
    assert_eq!(report.received, [waiting.content_id()], "{said:?}");

    // the gateway carried it on Mercury, and the post office has the message to send on
    let lines = until(&rx, "the session with WD5EMA is over", wait);
    let called = format!("WD5EMA called on {mercury}");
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
    assert_eq!(
        air.faults(),
        Vec::<String>::new(),
        "what a real Mercury would refuse"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
