// SPDX-License-Identifier: MIT OR Apache-2.0
//! Enrolling by radio, end to end (RP-3 §5.11, §5.12; RP-5 §6.11; RP-1 §7.6): a user with no
//! credential calls the gateway through the loopback adapter, the gateway passes the
//! application to its post office over HTTP, and the credential comes back in the same call.
//! Nothing is kept until the user has compared the post office key's fingerprint; then a gateway
//! call with the new credential carries mail.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use radiopost_client::by_radio::{self, Application};
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::{monitor::Monitor, operator, station};
use radiopost_postoffice::serve::{self, Running};
use serde_json::json;

use common::{client, key, loopback, post_office, scratch};

/// KK4ODA-1, registered by its operator and answering calls, and how to stop it.
fn answering_gateway(
    dir: &Path,
    running: &Running,
    base: &str,
    po_key: &ed25519_dalek::SigningKey,
    at_gateway: std::net::SocketAddr,
) -> (
    std::sync::Arc<Monitor>,
    thread::JoinHandle<Result<(), String>>,
) {
    let _operator = client(
        &dir.join("kk4oda"),
        running,
        po_key,
        "facundo@test.example",
        "KK4ODA",
    );
    let gw: PathBuf = dir.join("gateway");
    std::fs::create_dir_all(&gw).expect("a directory");
    station::write(&gw, "key.hex", &radiopost::cbor::hex(&key().to_bytes())).expect("written");
    station::Settings {
        callsign: "KK4ODA-1".into(),
        modem: at_gateway.to_string(),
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
        json!({"channels": [{"dial_hz": 7_101_000, "mode": "USB", "modem": "tcp", "bandwidth_hz": 2300}],
               "hours": "always", "internet": true}),
    )
    .expect("registered");
    assert!(said.starts_with("KK4ODA-1 registered"), "{said}");
    let monitor = std::sync::Arc::new(Monitor::new());
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = {
        let monitor = std::sync::Arc::clone(&monitor);
        thread::spawn(move || {
            station::run(&gw, &monitor, &mut |line| {
                let _ = tx.send(line.to_owned());
            })
        })
    };
    let first = rx.recv_timeout(Duration::from_secs(10)).expect("a line");
    assert!(first.starts_with("listening as KK4ODA-1"), "{first}");
    // the receiver goes with the thread's sender; the lines are not read further
    thread::spawn(move || while rx.recv().is_ok() {});
    (monitor, handle)
}

fn code_for(running: &Running, address: &str, operator: &str) -> String {
    let mut office = running.office();
    office.at(serve::now());
    let code = office.new_code();
    office.add_code_for(
        &code,
        address,
        operator,
        radiopost::credential::flags::SEND | radiopost::credential::flags::RECEIVE,
        7 * 86_400,
    );
    code
}

fn trusted_how(home: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(home.join("trust.json")).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    v["test.example"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|k| k["how"].as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_user_with_a_code_enrolls_by_radio_and_then_carries_mail() {
    let dir = scratch("by-radio-code");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (monitor, gateway) = answering_gateway(&dir, &running, &base, &po_key, at_gateway);

    let code = code_for(&running, "ruth@test.example", "WD5EMA");
    let home = dir.join("wd5ema");
    let mut user = Store::open(&home).expect("a home");
    let opts = Options::new(&at_user.to_string());
    let app = Application {
        address: "Ruth@test.example".into(),
        operator: "wd5ema".into(),
        name: None,
        code: Some(code.clone()),
    };
    let said = by_radio::apply(&mut user, "KK4ODA-1", &app, &opts, &mut |_| {})
        .expect("the application went");
    let fingerprint = radiopost::crypto::fingerprint(&po_key.verifying_key().to_bytes());
    assert!(
        said.starts_with("Approved: ruth@test.example (WD5EMA)"),
        "{said}"
    );
    assert!(said.contains(&fingerprint), "{said}");

    // S2: nothing kept as the credential and no key trusted before the comparison
    assert!(user.credential().is_err(), "no credential before the check");
    assert!(
        trusted_how(&home).is_empty(),
        "no key trusted before the check"
    );
    // a fingerprint that is not the key's keeps nothing
    let wrong = by_radio::accept(&mut user, Some("0000 0000 0000 0000")).expect_err("refused");
    assert!(wrong.contains("nothing is kept"), "{wrong}");
    assert!(user.credential().is_err());

    // typed as a person would, in capitals without spaces
    let typed = fingerprint.replace(' ', "").to_uppercase();
    let kept = by_radio::accept(&mut user, Some(&typed)).expect("accepted");
    assert!(kept.contains("trusted, compared"), "{kept}");
    let body = user.me().expect("a credential");
    assert_eq!(body.address, "ruth@test.example");
    assert_eq!(body.operator, "WD5EMA");
    assert_eq!(trusted_how(&home), ["fingerprint"]);
    assert_eq!(user.post_office.as_deref(), Some(base.as_str()));
    assert!(user.application.is_none());

    // the code is spent: a second device cannot use it
    let other_home = dir.join("wd5ema-2");
    let mut other = Store::open(&other_home).expect("a home");
    let again = by_radio::apply(&mut other, "KK4ODA-1", &app, &opts, &mut |_| {})
        .expect_err("the code was spent");
    assert!(again.contains("refused"), "{again}");

    // E1's last part: the new credential carries a gateway session
    let report = session::call(&mut user, "KK4ODA-1", Kind::Gateway, &opts, &mut |_| {})
        .expect("a gateway call");
    assert!(report.failed.is_none(), "{:?}", report.failed);

    monitor.stop();
    gateway.join().expect("the loop").expect("stopped");
}

#[test]
fn an_application_without_a_code_waits_and_a_key_accepted_unchecked_is_said() {
    let dir = scratch("by-radio-pending");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (monitor, gateway) = answering_gateway(&dir, &running, &base, &po_key, at_gateway);
    // the post office takes applications (RP-5 §6.7): closed by default
    let (status, answer) = running.admin("POST", "/applications", br#"{"applications": "open"}"#);
    assert_eq!(status, 200, "{answer}");
    let home = dir.join("wd5ema");
    let mut user = Store::open(&home).expect("a home");
    let opts = Options::new(&at_user.to_string());
    let app = Application {
        address: "ruth@test.example".into(),
        operator: "WD5EMA".into(),
        name: Some("Ruth Example".into()),
        code: None,
    };
    let said = by_radio::apply(&mut user, "KK4ODA-1", &app, &opts, &mut |_| {})
        .expect("the application went");
    assert!(said.starts_with("Sent."), "{said}");
    let kept = user.application.clone().expect("kept");
    assert_eq!(kept["by_radio"], "KK4ODA-1");
    assert_eq!(kept["status"], "pending");
    assert!(kept["id"].as_str().is_some_and(|i| i.starts_with("ap_")));
    let id = kept["id"].as_str().expect("an ID").to_owned();
    assert!(
        running
            .office()
            .state
            .applications
            .iter()
            .any(|a| a.application == id && a.status == "pending"),
        "the post office holds {id}"
    );

    // asked after, still waiting
    let said = by_radio::ask_after(&mut user, &opts, &mut |_| {}).expect("asked");
    assert!(said.starts_with("Sent."), "{said}");

    // the operator approves it at the desk; asked after again, the credential comes back
    let body = json!({"application": id, "decision": "approve"}).to_string();
    let (status, answer) = running.admin("POST", "/decide", body.as_bytes());
    assert_eq!(status, 200, "{answer}");
    let said = by_radio::ask_after(&mut user, &opts, &mut |_| {}).expect("asked");
    assert!(said.starts_with("Approved"), "{said}");
    let kept = by_radio::accept(&mut user, None).expect("accepted unchecked");
    assert!(kept.contains("WITHOUT a check"), "{kept}");
    assert_eq!(trusted_how(&home), ["unchecked"]);
    assert!(user.credential().is_ok());

    monitor.stop();
    gateway.join().expect("the loop").expect("stopped");
}

/// One HTTP exchange with a panel on loopback, as its page makes one: the status and the JSON.
fn panel_http(
    at: std::net::SocketAddr,
    method: &str,
    path: &str,
    body: &serde_json::Value,
) -> (u16, serde_json::Value) {
    use std::io::{Read as _, Write as _};
    let mut s = std::net::TcpStream::connect(at).expect("the panel");
    let body = if method == "POST" {
        body.to_string()
    } else {
        String::new()
    };
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-RadioPost: 1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        at.port(),
        body.len()
    )
    .expect("sent");
    let mut text = String::new();
    s.read_to_string(&mut text).expect("an answer");
    let status = text[9..12].parse().expect("a status");
    let json = text
        .split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b).ok())
        .unwrap_or_default();
    (status, json)
}

/// The panel's state once the station is idle again.
fn idle_state(panel: std::net::SocketAddr) -> serde_json::Value {
    let until = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let (_, state) = panel_http(panel, "GET", "/api/state", &json!(null));
        if state["activity"]["state"] == "idle" {
            return state;
        }
        assert!(std::time::Instant::now() < until, "never idle: {state}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// Getting started's **By radio, through a station**, through the panel: the call goes, the
/// fingerprint waits in the state, and the credential is kept only once it is typed right.
#[test]
fn the_panel_applies_by_radio_and_keeps_the_credential_once_the_fingerprint_matches() {
    use radiopost_client::panel::Panel;

    let dir = scratch("by-radio-panel");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (monitor, gateway) = answering_gateway(&dir, &running, &base, &po_key, at_gateway);
    let code = code_for(&running, "ruth@test.example", "WD5EMA");
    let home = dir.join("wd5ema");
    let panel = Panel::new(&home, None)
        .start("127.0.0.1:0")
        .expect("a port");
    let (status, said) = panel_http(
        panel,
        "POST",
        "/api/apply-by-radio",
        &json!({"gateway": "kk4oda-1", "address": "ruth@test.example", "operator": "WD5EMA",
                "code": code, "adapter": at_user.to_string()}),
    );
    assert_eq!(status, 200, "{said}");
    let state = idle_state(panel);
    assert_eq!(
        state["activity"]["failed"],
        serde_json::Value::Null,
        "{state}"
    );
    let offered = &state["application"]["offered"];
    let fingerprint = radiopost::crypto::fingerprint(&po_key.verifying_key().to_bytes());
    assert_eq!(offered["fingerprint"], fingerprint.as_str(), "{state}");
    assert_eq!(state["me"], serde_json::Value::Null, "nothing kept yet");

    let (status, said) = panel_http(
        panel,
        "POST",
        "/api/accept-key",
        &json!({"fingerprint": ""}),
    );
    assert_eq!(status, 400, "{said}");
    let (status, said) = panel_http(
        panel,
        "POST",
        "/api/accept-key",
        &json!({"fingerprint": fingerprint}),
    );
    assert_eq!(status, 200, "{said}");
    let (_, state) = panel_http(panel, "GET", "/api/state", &json!(null));
    assert_eq!(state["me"]["address"], "ruth@test.example", "{state}");
    assert_eq!(state["unchecked"], json!([]), "{state}");
    monitor.stop();
    gateway.join().expect("the loop").expect("stopped");
}
