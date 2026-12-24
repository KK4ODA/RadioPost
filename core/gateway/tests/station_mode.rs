// SPDX-License-Identifier: MIT OR Apache-2.0
//! Station mode (design 10): the gateway runs its own post office in the same process. Each test
//! is one of the design's pass criteria M1 to M5. No test reaches the Internet: the gateway's
//! resolver is an address that does not answer, and each user trusts the post office key from
//! the station's card, as a user who compared its fingerprint would.

mod common;

use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use radiopost::credential::{PostOfficeKey, flags};
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::home::{self, Made, Making};
use radiopost_gateway::panel::Panel;
use radiopost_gateway::runner::Runner;
use radiopost_gateway::station::{self, Settings};
use serde_json::{Value, json};

use common::{draft, loopback, scratch};

/// A port free a moment ago, for the post office's API (the base URL names it).
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

fn making(modem: SocketAddr, port: u16) -> Making {
    Making {
        domain: "field.n0call.org".into(),
        station_name: "radiopost-station".into(),
        operator: "N0CALL".into(),
        operator_address: "n0call@field.n0call.org".into(),
        operator_name: "Station Operator".into(),
        callsign: "N0CALL-10".into(),
        country: "US".into(),
        grid: "EM73".into(),
        modem: modem.to_string(),
        operator_checks_rules: true,
        api_port: port,
    }
}

/// A station made in `dir`, its resolver pointed at nothing.
fn station_in(dir: &Path, modem: SocketAddr) -> Made {
    let made = home::make(dir, &making(modem, free_port())).expect("a station");
    let mut s = Settings::load(dir).expect("settings");
    s.resolver = "http://127.0.0.1:9/resolve".into();
    s.save(dir).expect("saved");
    made
}

/// The gateway app as the operator runs it: the runner answering and the panel on loopback.
fn running_station(dir: &Path) -> (Arc<Runner>, SocketAddr) {
    let runner = Arc::new(Runner::new(dir));
    runner.start().expect("answering");
    let panel = Panel::new(runner.clone(), None)
        .start("127.0.0.1:0")
        .expect("a panel");
    let until = Instant::now() + Duration::from_secs(20);
    while runner.monitor().status().state != "listening" {
        assert!(
            Instant::now() < until,
            "never listening: {:?}",
            runner.monitor().log_since(0)
        );
        thread::sleep(Duration::from_millis(50));
    }
    (runner, panel)
}

fn panel_http(at: SocketAddr, method: &str, path: &str, body: &Value) -> (u16, Value) {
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

/// A user enrolled with a code from the Users tab, at the base URL on the card, with the key
/// trusted as the card's fingerprint says.
fn user_enrolled(dir: &Path, gw: &Path, panel: SocketAddr, who: &str, call: &str) -> Store {
    let (status, card) = panel_http(
        panel,
        "POST",
        "/api/users/code",
        &json!({"address": format!("{who}@field.n0call.org"), "operator": call}),
    );
    assert_eq!(status, 200, "{card}");
    let home: PathBuf = dir.join(who);
    let mut store = Store::open(&home).expect("a home");
    trust_card_key(gw, &store);
    let said = radiopost_client::online::enroll(
        &mut store,
        card["base_url"].as_str(),
        &format!("{who}@field.n0call.org"),
        call,
        card["code"].as_str().expect("a code"),
    )
    .expect("enrolled");
    assert!(
        said.contains("enrolled at http://radiopost-station:"),
        "{said}"
    );
    store
}

/// The post office key, as a user who compared the card's fingerprint trusts it.
fn trust_card_key(dir: &Path, store: &Store) {
    let po = home::running(dir).expect("running");
    let public = po.office().config.key.verifying_key().to_bytes();
    store
        .add_trust(
            "field.n0call.org",
            &PostOfficeKey {
                public,
                not_before: 0,
                not_after: u64::MAX,
            },
        )
        .expect("trusted");
}

/// M1 and M5: a station in a fresh folder; its gateway's credential from its own post office,
/// the ports where design 10 puts them, and a second `station` refused.
#[test]
fn m1_m5_a_station_makes_a_post_office_and_a_gateway_that_log_in_to_each_other() {
    let dir = scratch("station-m1");
    let (_server, at_user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    let mut bad = making(at_gateway, free_port());
    bad.operator_address = "bad address@field.n0call.org".into();
    let refused = home::make(&gw, &bad).expect_err("a malformed address is refused");
    assert!(refused.contains("not an address"), "{refused}");
    assert!(!gw.join("gateway.json").exists(), "nothing is made");
    let made = station_in(&gw, at_gateway);
    assert!(
        made.base_url.starts_with("http://radiopost-station:") && made.base_url.ends_with("/rp/v1"),
        "{}",
        made.base_url
    );
    assert!(made.code.len() >= 8, "{}", made.code);
    let (runner, panel) = running_station(&gw);
    let po = home::running(&gw).expect("the post office runs");
    let public = po.office().config.key.verifying_key().to_bytes();
    assert_eq!(made.fingerprint, radiopost::crypto::fingerprint(&public));

    // the gateway's credential, checked under its post office's key, with the gateway flag
    let hexed = std::fs::read_to_string(gw.join("credential.hex")).expect("a credential");
    let bytes = station::unhex(hexed.trim()).expect("hex");
    let mut trust = radiopost::credential::Trust::default();
    trust.keys.insert(
        "field.n0call.org".into(),
        vec![PostOfficeKey {
            public,
            not_before: 0,
            not_after: u64::MAX,
        }],
    );
    let body = radiopost::credential::verify(&bytes, &trust, station::now(), flags::GATEWAY)
        .expect("the post office's own credential");
    assert_eq!(body.address, "n0call@field.n0call.org");
    assert_eq!(body.operator, "N0CALL-10");
    assert!(body.flags & flags::GATEWAY != 0);
    let gateway_key = station::key(&gw).expect("a key").verifying_key().to_bytes();
    assert_eq!(body.device, gateway_key);

    // M5: the API at the base URL's port on every interface, the operator's port on loopback
    let port: u16 = made
        .base_url
        .rsplit_once(':')
        .and_then(|(_, p)| p.trim_end_matches("/rp/v1").parse().ok())
        .expect("a port");
    let api = home::listening(&gw).expect("listening");
    assert_eq!(api.port(), port);
    assert!(api.ip().is_unspecified(), "{api}");
    let config: Value = serde_json::from_str(
        &std::fs::read_to_string(gw.join("post-office/config.json")).expect("config"),
    )
    .expect("json");
    assert!(
        config["admin"]
            .as_str()
            .is_some_and(|a| a.starts_with("127.0.0.1:")),
        "{config}"
    );
    let again = home::make(&gw, &making(at_gateway, free_port())).expect_err("refused");
    assert!(again.contains("already holds"), "{again}");

    // the login itself: the operator enrolls their own account and calls the gateway
    let mut me = Store::open(&dir.join("n0call")).expect("a home");
    trust_card_key(&gw, &me);
    radiopost_client::online::enroll(
        &mut me,
        Some(&made.base_url),
        "n0call@field.n0call.org",
        "N0CALL",
        &made.code,
    )
    .expect("enrolled");
    let report = session::call(
        &mut me,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&at_user.to_string()),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(report.failed, None);
    // the Users tab lists the operator and the gateway's credential
    let (status, users) = panel_http(panel, "GET", "/api/users", &json!(null));
    assert_eq!(status, 200, "{users}");
    let me_listed = users["accounts"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["address"] == "n0call@field.n0call.org"))
        .cloned()
        .expect("listed");
    assert_eq!(me_listed["name"], "Station Operator");
    assert_eq!(me_listed["credentials"].as_array().map(Vec::len), Some(2));
    revoke_the_operators_device(panel, &me_listed);
    runner.stop();
}

/// Revokes the operator's device as the Users list names it (in hex): the gateway's credential is
/// left.
fn revoke_the_operators_device(panel: SocketAddr, me_listed: &Value) {
    let device = me_listed["credentials"]
        .as_array()
        .and_then(|c| c.iter().find(|c| c["gateway"] == false))
        .map(|c| c["device"].clone())
        .expect("the operator's device");
    let (status, after) = panel_http(
        panel,
        "POST",
        "/api/users/revoke",
        &json!({"device": device}),
    );
    assert_eq!(status, 200, "{after}");
    let left = after["accounts"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["address"] == "n0call@field.n0call.org"))
        .and_then(|a| a["credentials"].as_array().cloned())
        .expect("listed");
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["gateway"], true);
}

/// M2: two users enrolled at the station's base URL send mail to each other through a gateway
/// call over the radio (the loopback modem), and M4: a restart keeps it all.
#[test]
fn m2_m4_two_users_enrolled_on_the_station_exchange_mail_and_a_restart_keeps_it() {
    let dir = scratch("station-m2");
    let (_server, at_user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    station_in(&gw, at_gateway);
    let (runner, panel) = running_station(&gw);
    let mut ruth = user_enrolled(&dir, &gw, panel, "ruth", "WD5EMA");
    let mut lena = user_enrolled(&dir, &gw, panel, "lena", "KG9NI");
    let opts = Options::new(&at_user.to_string());

    let out = draft(
        "ruth@field.n0call.org",
        "lena@field.n0call.org",
        "Water at the school",
        "The school has drinking water until 6 pm.\n",
    );
    let out_id = ruth.queue(&out).expect("queued");
    let report =
        session::call(&mut ruth, "N0CALL-10", Kind::Gateway, &opts, &mut |_| {}).expect("a call");
    assert_eq!(report.failed, None);
    assert_eq!(report.delivered, [out_id]);

    // M4: the gateway stops and starts; the post office's state and the login are kept
    runner.stop();
    drop(runner);
    let po_before = home::running(&gw).expect("running");
    let accounts = po_before.office().state.accounts.len();
    let (runner, _panel) = running_station(&gw);
    assert_eq!(
        home::running(&gw)
            .expect("running")
            .office()
            .state
            .accounts
            .len(),
        accounts
    );
    let report =
        session::call(&mut lena, "N0CALL-10", Kind::Gateway, &opts, &mut |_| {}).expect("a call");
    assert_eq!(report.failed, None);
    assert_eq!(report.received, [out_id]);
    runner.stop();

    // the post office's files, loaded afresh as the next run of the program would
    let fresh = radiopost_postoffice::serve::Running::load(
        &gw.join("post-office"),
        radiopost_postoffice::serve::system_draw(),
    )
    .expect("loads");
    let state = &fresh.office().state;
    assert!(state.accounts.contains("ruth@field.n0call.org"));
    assert!(state.accounts.contains("lena@field.n0call.org"));
    assert!(state.gateways.contains_key("N0CALL-10"));
}

/// M3: an application by radio waits until the operator approves it in the Users tab; the
/// applicant's next call takes the credential.
#[test]
fn m3_an_application_by_radio_waits_for_the_users_tab() {
    use radiopost_client::by_radio::{self, Application};

    let dir = scratch("station-m3");
    let (_server, at_user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    station_in(&gw, at_gateway);
    let (runner, panel) = running_station(&gw);
    let home = dir.join("ruth");
    let mut ruth = Store::open(&home).expect("a home");
    let opts = Options::new(&at_user.to_string());
    let app = Application {
        address: "ruth@field.n0call.org".into(),
        operator: "WD5EMA".into(),
        name: Some("Ruth Example".into()),
        code: None,
    };
    let said = by_radio::apply(&mut ruth, "N0CALL-10", &app, &opts, &mut |_| {})
        .expect("the application went");
    assert!(said.starts_with("Sent."), "{said}");

    let (_, users) = panel_http(panel, "GET", "/api/users", &json!(null));
    let waiting = users["applications"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(waiting.len(), 1, "{users}");
    assert_eq!(waiting[0]["by_radio"], "N0CALL-10");
    assert_eq!(waiting[0]["name"], "Ruth Example");
    let id = waiting[0]["application"]
        .as_str()
        .expect("an ID")
        .to_owned();

    let (status, users) = panel_http(
        panel,
        "POST",
        "/api/users/decide",
        &json!({"application": id, "decision": "approve"}),
    );
    assert_eq!(status, 200, "{users}");
    assert_eq!(users["applications"], json!([]), "{users}");
    let said = by_radio::ask_after(&mut ruth, &opts, &mut |_| {}).expect("asked");
    assert!(said.starts_with("Approved"), "{said}");
    let fingerprint = users["fingerprint"].as_str().expect("a fingerprint");
    by_radio::accept(&mut ruth, Some(fingerprint)).expect("accepted");
    assert_eq!(
        ruth.me().expect("a credential").address,
        "ruth@field.n0call.org"
    );
    runner.stop();
}
