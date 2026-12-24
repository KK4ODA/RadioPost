// SPDX-License-Identifier: MIT OR Apache-2.0
//! Accounts at the station's computer (design 10 §13): the operator's client turns **Share this
//! computer** on, a station user is added with a code from the gateway's Users page and a passcode
//! of their own, and picks up their mail over the station's local link, signed with their own key.
//! The test is the pass criteria A2 to A5 and A7 (§14); A1, A4's bad code, A6 and A8 are the
//! client's unit tests, and A9 is every other test, run unchanged.
//!
//! The local link takes ports 8622 and 8623 and starts once a process, and the client keeps the
//! seeds it holds in the process, so this file holds one test.

mod common;

use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use radiopost::credential::PostOfficeKey;
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::home::{self, Making};
use radiopost_gateway::local_link;
use radiopost_gateway::panel::Panel;
use radiopost_gateway::runner::Runner;
use radiopost_gateway::station::Settings;
use serde_json::{Value, json};

use common::{draft, loopback, scratch};

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

fn http(at: SocketAddr, method: &str, path: &str, body: &Value) -> (u16, Value) {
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

/// The post office key, as an operator who compared the card's fingerprint trusts it.
fn trust_card_key(gw: &Path, store: &Store) {
    let po = home::running(gw).expect("running");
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

fn code(gateway: SocketAddr, address: &str, call: &str) -> String {
    let (status, card) = http(
        gateway,
        "POST",
        "/api/users/code",
        &json!({"address": address, "operator": call}),
    );
    assert_eq!(status, 200, "{card}");
    card["code"].as_str().expect("a code").to_owned()
}

fn device_hex(store: &Store) -> String {
    radiopost::cbor::hex(&store.device().expect("a key").verifying_key().to_bytes())
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn a2_to_a5_a7_one_station_user_reads_their_own_mail_at_the_shared_computer() {
    local_link::offer();
    let dir = scratch("station-accounts");
    let (_air, _, at_gateway) = loopback();
    let gw = dir.join("station");
    let made = home::make(
        &gw,
        &Making {
            domain: "field.n0call.org".into(),
            station_name: "station-a5.local".into(),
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
    runner.start().expect("answering");
    let gateway = Panel::new(runner.clone(), None)
        .start("127.0.0.1:0")
        .expect("a panel");
    let until = Instant::now() + Duration::from_secs(20);
    while runner.monitor().status().state != "listening" {
        assert!(Instant::now() < until, "never listening");
        thread::sleep(Duration::from_millis(50));
    }

    // the operator's client at the station's computer, enrolled; a message to Ruth crosses
    let op_home = dir.join("client");
    let mut op = Store::open(&op_home).expect("a home");
    trust_card_key(&gw, &op);
    radiopost_client::online::enroll(
        &mut op,
        Some(&made.base_url),
        "n0call@field.n0call.org",
        "N0CALL",
        &code(gateway, "n0call@field.n0call.org", "N0CALL"),
    )
    .expect("the operator enrolled");
    let base = op.post_office.clone().expect("the station's post office");
    let (_, link) =
        radiopost_client::start::station_gateway(&base).expect("the station's gateway found");
    let operator_key = device_hex(&op);
    drop(op);
    radiopost_client::addresses::add(&op_home, "Lena <lena@field.n0call.org>").expect("added");

    let client = radiopost_client::panel::Panel::new(&op_home, None)
        .with_signed_idle(Duration::from_secs(2))
        .start("127.0.0.1:0")
        .expect("the client's panel");
    let (status, said) = http(
        client,
        "POST",
        "/api/share",
        &json!({"on": true, "passcodes": {"1": "operator-pass"}}),
    );
    assert_eq!(status, 200, "{said}");
    assert!(!op_home.join("device.key").exists(), "a plain key is left");

    // A2: signed out, the mail and the address list do not answer; the state lists the accounts
    let (status, said) = http(client, "GET", "/api/folder?name=sent", &json!(null));
    assert_eq!(status, 400, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap_or("")
            .contains("nobody is signed in"),
        "{said}"
    );
    let (status, said) = http(client, "GET", "/api/addresses", &json!(null));
    assert_eq!(status, 400, "{said}");
    let (_, state) = http(client, "GET", "/api/state", &json!(null));
    assert_eq!(state["shared"], true, "{state}");
    assert_eq!(state["signed_in"], Value::Null, "{state}");
    assert_eq!(
        state["me"],
        Value::Null,
        "nothing of the operator's: {state}"
    );
    assert_eq!(state["accounts"].as_array().map(Vec::len), Some(1));
    let wrong = http(
        client,
        "POST",
        "/api/sign-in",
        &json!({"id": 1, "passcode": "not this one"}),
    );
    assert_eq!(wrong.0, 400, "{}", wrong.1);

    // A4: a bad code leaves no home; a good one makes Ruth's own key, named by her credential
    let ruth_code = code(gateway, "ruth@field.n0call.org", "WD5EMA");
    let user = |code: &str| {
        json!({"name": "Ruth", "operator": "WD5EMA", "address": "ruth@field.n0call.org",
               "code": code, "passcode": "ruth-pass"})
    };
    let (status, said) = http(client, "POST", "/api/add-user", &user("WRONG-CODE"));
    assert_eq!(status, 400, "{said}");
    assert!(
        !op_home.join("callsigns").join("2").exists(),
        "a home is left"
    );
    let (status, said) = http(client, "POST", "/api/add-user", &user(&ruth_code));
    assert_eq!(status, 200, "{said}");
    let id = said["id"].as_u64().expect("an id");
    let (_, state) = http(client, "GET", "/api/state", &json!(null));
    assert_eq!(state["signed_in"]["id"], id, "{state}");
    assert_eq!(state["signed_in"]["user"], true, "{state}");
    assert_eq!(state["me"]["address"], "ruth@field.n0call.org", "{state}");
    let ruth_home = op_home.join("callsigns").join(id.to_string());
    let mut ruth = Store::open(&ruth_home).expect("Ruth's home");
    let ruth_key = device_hex(&ruth);
    assert_ne!(ruth_key, operator_key, "Ruth signs with the operator's key");
    assert_eq!(
        radiopost::cbor::hex(&ruth.me().expect("a credential").device),
        ruth_key
    );
    assert_eq!(state["device"], ruth_key.as_str(), "{state}");
    // her address list is her own: the operator's correspondent is not in it
    let (status, book) = http(client, "GET", "/api/addresses", &json!(null));
    assert_eq!(status, 200, "{book}");
    assert!(!book.to_string().contains("lena@"), "{book}");

    // A3: one account only; the operator's mail does not show
    let (status, said) = http(client, "POST", "/api/callsigns", &json!({"choose": 1}));
    assert_eq!(status, 400, "{said}");
    let (_, sent_folder) = http(client, "GET", "/api/folder?name=sent", &json!(null));
    assert_eq!(
        sent_folder,
        json!([]),
        "the operator's sent mail: {sent_folder}"
    );
    let (status, said) = http(client, "GET", "/api/office", &json!(null));
    assert_eq!(status, 400, "the desk is the operator's: {said}");

    // the operator signs in and sends Ruth a message, signed with the operator's sealed key
    let (status, said) = http(
        client,
        "POST",
        "/api/sign-in",
        &json!({"id": 1, "passcode": "operator-pass"}),
    );
    assert_eq!(status, 200, "{said}");
    assert!(
        ruth.device().is_err(),
        "Ruth's key stays open after another signs in"
    );
    let mut op = Store::open(&op_home).expect("the operator's home");
    assert_eq!(
        device_hex(&op),
        operator_key,
        "the seed sealed is the seed kept"
    );
    let to_ruth = op
        .queue(&draft(
            "n0call@field.n0call.org",
            "ruth@field.n0call.org",
            "Shelter list",
            "The shelter list is on the board by the door.\n",
        ))
        .expect("queued");
    let sent = session::call(
        &mut op,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&link),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(sent.delivered, [to_ruth]);
    drop(op);
    let (status, said) = http(
        client,
        "POST",
        "/api/sign-in",
        &json!({"id": id, "passcode": "ruth-pass"}),
    );
    assert_eq!(status, 200, "{said}");

    // A5: Ruth's call over the local link brings the operator's message
    let report = session::call(
        &mut ruth,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&link),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(report.failed, None);
    assert!(report.received.contains(&to_ruth), "{:?}", report.received);

    // A7: Sign out locks her account; ten minutes with nothing asked does too (two seconds here)
    let (status, _) = http(client, "POST", "/api/sign-out", &json!({}));
    assert_eq!(status, 200);
    assert!(ruth.device().is_err(), "her key stays open after Sign out");
    let (status, said) = http(
        client,
        "POST",
        "/api/sign-in",
        &json!({"id": id, "passcode": "ruth-pass"}),
    );
    assert_eq!(status, 200, "{said}");
    assert!(ruth.device().is_ok());
    thread::sleep(Duration::from_secs(3));
    let (_, state) = http(client, "GET", "/api/state", &json!(null));
    assert_eq!(state["signed_in"], Value::Null, "{state}");
    assert!(ruth.device().is_err(), "her key stays open when idle");

    // the operator signs in and sees their own mail again
    let (status, said) = http(
        client,
        "POST",
        "/api/sign-in",
        &json!({"id": 1, "passcode": "operator-pass"}),
    );
    assert_eq!(status, 200, "{said}");
    let (_, sent_folder) = http(client, "GET", "/api/folder?name=sent", &json!(null));
    assert_eq!(
        sent_folder.as_array().map(Vec::len),
        Some(1),
        "{sent_folder}"
    );
    runner.stop();
}
