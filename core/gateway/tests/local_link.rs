// SPDX-License-Identifier: MIT OR Apache-2.0
//! The local link end to end: a gateway's operator collects the mail it holds for them while the
//! Internet is down, from the RadioPost app on the same computer, with no radio.
//!
//! 1. KK4ODA's account names their own gateway, KK4ODA-1, as usual, and mail for them is copied
//!    ahead to it (RP-5 §5.8).
//! 2. The Internet is cut.
//! 3. The app finds KK4ODA-1 on the local link and calls it there: an ordinary gateway session
//!    (RP-3), which serves the copy and queues the operator's reply (RP-7 §3.1).
//! 4. The Internet comes back: KK4ODA-1 reports the session, so the post office marks the mail
//!    picked up and sends the reply on.
//!
//! The link takes `rpmi::local_link::PORT` on this computer, so this file holds one test.

mod common;

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use radiopost_client::session::{self, Kind, Options};
use radiopost_gateway::store::Store as Held;
use radiopost_gateway::{local_link, operator, station};
use serde_json::json;

use common::{Internet, client, draft, key, loopback, post_office_at, scratch};

/// Waits until `ok` holds of the gateway's store, or says what it holds.
fn until(gw: &Path, what: &str, ok: impl Fn(&Held) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let held = Held::load(gw);
        if ok(&held) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{what}: {}",
            serde_json::to_string_pretty(&held).unwrap_or_default()
        );
        thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn the_operator_collects_held_mail_over_the_local_link() {
    local_link::offer();
    let dir = scratch("local-link");
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let internet = Internet::new(listener.local_addr().expect("an address"));
    let base = format!("http://{}", internet.at);
    let (running, _, po_key) = post_office_at(&dir.join("po"), listener, &base);
    // the gateway's radio: the app's station on it is never used, as on one real radio
    let (_air, _at_user, at_gateway) = loopback();

    // the operator's home, which registers the gateway and then calls it
    let home = dir.join("kk4oda");
    let mut operator_home = client(&home, &running, &po_key, "facundo@test.example", "KK4ODA");
    operator_home.post_office = Some(base.clone());
    operator_home.save().expect("saved");
    let gw = dir.join("KK4ODA-1");
    std::fs::create_dir_all(&gw).expect("a directory");
    station::write(&gw, "key.hex", &radiopost::cbor::hex(&key().to_bytes())).expect("written");
    station::Settings {
        callsign: "KK4ODA-1".into(),
        modem: at_gateway.to_string(),
        more_modems: Vec::new(),
        country: "US".into(),
        post_offices: BTreeMap::from([("test.example".into(), base.clone())]),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
        operator_checks_rules: true,
        answer_at_start: true,
        report_status: false,
        copies: Some(station::CopiesSettings {
            users: 10,
            days: 7,
            max_air_bytes: 16_384,
        }),
        partners: Vec::new(),
        windows: Vec::new(),
        scan: Vec::new(),
        station: None,
    }
    .save(&gw)
    .expect("saved");
    operator::register(
        &gw,
        &home,
        json!({"channels": [{"dial_hz": 7_101_000, "mode": "USB", "modem": "tcp", "bandwidth_hz": 2300}],
               "hours": "always", "internet": true}),
    )
    .expect("registered");
    let (tx, says) = std::sync::mpsc::channel();
    let at = gw.clone();
    thread::spawn(move || {
        let _ = station::serve(&at, &mut |line| {
            let _ = tx.send(line.to_owned());
        });
    });
    until(&gw, "the post office's keys kept", |h| {
        h.keys.contains_key("test.example")
    });

    // 1. the operator's own gateway is usual, and mail for them is copied ahead to it
    radiopost_client::online::settings(
        &operator_home,
        Some(&json!({"usual_gateways": ["KK4ODA-1"]})),
    )
    .expect("settings saved at the post office");
    running
        .email_in(
            "maria@example.com",
            &["facundo@test.example".to_owned()],
            b"From: maria@example.com\r\nTo: facundo@test.example\r\nSubject: Shelter\r\n\
              Date: Thu, 17 Dec 2026 10:00:00 +0000\r\nMessage-ID: <shelter.1@example.com>\r\n\
              \r\nThe shelter opens at noon.\r\n",
        )
        .expect("taken");
    until(&gw, "the copy held", |h| {
        h.copies
            .iter()
            .any(|c| c.subject == "Shelter" && c.air.is_some())
    });

    // 2. the Internet goes down
    internet.cut();

    // 3. the app finds the gateway on this computer and calls it over the local link
    let deadline = Instant::now() + Duration::from_secs(20);
    let (callsign, link) = loop {
        if let Some(found) = radiopost_client::start::local_gateway() {
            break found;
        }
        assert!(Instant::now() < deadline, "no local link");
        thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(callsign, "KK4ODA-1");
    let reply = draft(
        "facundo@test.example",
        "maria@example.com",
        "Re: Shelter",
        "Thank you, on my way.\n",
    );
    let reply_id = operator_home.queue(&reply).expect("queued");
    // the gateway opens its end of the link a moment after it says where the app reaches it
    let deadline = Instant::now() + Duration::from_secs(30);
    let (report, said) = loop {
        let mut said = Vec::new();
        let report = session::call(
            &mut operator_home,
            "KK4ODA-1",
            Kind::Gateway,
            &Options::new(&link),
            &mut |s| said.push(s.to_owned()),
        );
        match report {
            Ok(r) if r.failed.is_none() => break (r, said),
            _ if Instant::now() < deadline => thread::sleep(Duration::from_millis(500)),
            other => panic!("no session over the local link: {other:?} {said:?}"),
        }
    };
    assert_eq!(report.received.len(), 1, "the copy came: {said:?}");
    assert_eq!(report.queued, [reply_id], "queued, not sent: {said:?}");
    until(&gw, "the session record kept", |h| {
        h.records.len() == 1 && h.records[0].done && h.records[0].pickups.len() == 1
    });
    let told: Vec<String> = says.try_iter().collect();
    assert!(
        told.iter().any(|l| l.contains("on the local link")),
        "{told:?}"
    );

    // 4. the Internet comes back: the session is reported, the pickup with it
    internet.restore();
    until(&gw, "the record reported", |h| {
        h.records.is_empty() && h.passed_on.contains_key(&reply_id.text())
    });
    assert!(
        running.office().state.mailboxes["facundo@test.example"]
            .iter()
            .all(|w| w.picked),
        "the pickup reported"
    );
    let _ = std::fs::remove_dir_all(dir);
}
