// SPDX-License-Identifier: MIT OR Apache-2.0
//! The channels to scan, checked when the operator saves them (RP-4 1.15.0 §4.5): a warning for
//! each dial the modem's rules refuse, naming where the band takes that bandwidth and another
//! bandwidth that would go there; a line saying they were not checked when the modem cannot be
//! asked. Nothing is refused: the gateway keeps what its operator saved.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use radiopost_gateway::station::{self, Settings};
use serde_json::{Value, json};

fn settings(modem: &str) -> Settings {
    Settings {
        callsign: "N1CALL-10".into(),
        modem: modem.into(),
        more_modems: Vec::new(),
        country: "US".into(),
        post_offices: BTreeMap::new(),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
        operator_checks_rules: false,
        answer_at_start: true,
        report_status: false,
        copies: None,
        partners: Vec::new(),
        windows: Vec::new(),
        scan: Vec::new(),
        station: None,
    }
}

/// An adapter that answers `hello` with `caps` and `check` as Aether 0.3.0-beta.47's rules do
/// on 40 m, under automatic control: 7.099 MHz takes 500 Hz, not 2300 Hz. It logs each check.
fn adapter(caps: Value) -> (String, std::sync::mpsc::Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("an address").to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let mut out = stream.try_clone().expect("a clone");
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let m: Value = serde_json::from_str(&line).expect("JSON");
            let answer = match m["op"].as_str() {
                Some("hello") => json!({"op": "hello", "id": m["id"], "version": 1,
                                        "modem": "Aether HF 0.3.0-beta.49", "caps": caps}),
                Some("check") => {
                    let _ = tx.send(m.clone());
                    let wide = m["bandwidth"] == 2300;
                    let dial = m["dial_hz"].as_u64().expect("a dial");
                    let (lo, hi) = if wide {
                        (7_099_810, 7_102_190)
                    } else {
                        (7_098_908, 7_103_092)
                    };
                    let allowed = (lo..=hi).contains(&dial) && dial > 7_000_000;
                    json!({"op": "check", "id": m["id"], "dial_hz": dial,
                           "bandwidth": m["bandwidth"], "allowed": allowed,
                           "fits": if dial > 7_000_000 { json!([[lo, hi]]) } else { json!([]) },
                           "text": if allowed { "FCC: permitted" } else {
                               "TX BLOCKED: automatic station using a 2520 Hz emission outside \
                                the §97.221(b) segments" }})
                }
                _ => json!({"op": "ok", "id": m["id"]}),
            };
            if writeln!(out, "{answer}").is_err() {
                return;
            }
        }
    });
    (at, rx)
}

fn record() -> Value {
    json!({"channels": [
        {"dial_hz": 7_099_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300},
        {"dial_hz": 3_590_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300},
    ]})
}

#[test]
fn a_channel_the_rules_refuse_is_said_with_where_it_would_go() {
    let caps = json!({"regulatory": true, "dial": true, "scan": true, "scan_bandwidths": true,
                      "check": true, "bandwidths": [2300, 500], "max_links": 1,
                      "max_queue": 65536});
    let (at, asked) = adapter(caps);
    let said = station::check_scan(&settings(&at), &[7_099_000, 3_590_000], &record());
    let asked: Vec<Value> = asked.try_iter().collect();
    // each dial at its channel's bandwidth, then the refused one at the other the modem runs
    assert_eq!(asked[0]["dial_hz"], 7_099_000);
    assert_eq!(asked[0]["bandwidth"], 2300);
    assert_eq!(asked[1]["bandwidth"], 500);
    assert_eq!(asked[2]["dial_hz"], 3_590_000);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("7.099 MHz at 2300 Hz: the modem's rules refuse it"));
    assert!(
        said[0].contains("the dial may be from 7.0999 to 7.1021 MHz"),
        "{}",
        said[0]
    );
    assert!(
        said[0].contains("At 500 Hz this dial is allowed"),
        "{}",
        said[0]
    );
    assert!(said[1].starts_with("3.590 MHz at 2300 Hz"), "{}", said[1]);
    assert!(
        said[1].contains("No dial of this band is allowed"),
        "{}",
        said[1]
    );
}

#[test]
fn a_modem_that_cannot_be_asked_is_said() {
    // an Aether older than the check: it judges the scan only when it starts
    let caps = json!({"regulatory": true, "dial": true, "scan": true, "bandwidths": [2300],
                      "max_links": 1, "max_queue": 65536});
    let (at, asked) = adapter(caps);
    let said = station::check_scan(&settings(&at), &[7_099_000, 3_590_000], &record());
    assert!(asked.try_iter().next().is_none());
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("The channels to scan were not checked"),
        "{}",
        said[0]
    );
    // nothing listening there
    let gone = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = gone.local_addr().expect("an address").to_string();
    drop(gone);
    let said = station::check_scan(&settings(&at), &[7_099_000, 3_590_000], &record());
    assert!(said[0].contains("does not answer"), "{}", said[0]);
}

#[test]
fn a_modem_with_no_rules_is_judged_by_the_gateway() {
    // RP-4 §8: the gateway judges each dial when the modem checks none
    let caps = json!({"dial": true, "scan": true, "bandwidths": [2300], "max_links": 1,
                      "max_queue": 65536});
    let (at, _) = adapter(caps);
    let said = station::check_scan(&settings(&at), &[7_099_000, 7_101_000], &record());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("7.099 MHz is outside the segments"),
        "{}",
        said[0]
    );
}
