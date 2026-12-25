// SPDX-License-Identifier: MIT OR Apache-2.0
//! Copies of recent mail held at another post office (RP-5 §6.12, design 14) from the client:
//! the user opts in through the panel, the holder takes the copies, and while the home post
//! office is out of reach the panel's held folder reads them from the holder with the user's own
//! credential, byte for byte (C4); once home answers again the folder hides and the mailbox was
//! never written to (C6).

mod common;

use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use radiopost_client::panel::Panel;
use radiopost_client::store::Store;
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::mailboxes::MailboxSettings;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::{Value, json};

use common::scratch;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .expect("a free port")
        .port()
}

fn public(key: u8) -> [u8; 32] {
    ed25519_dalek::SigningKey::from_bytes(&[key; 32])
        .verifying_key()
        .to_bytes()
}

fn known(domain: &str, api: &str, key: u8) -> Value {
    json!({"domain": domain, "api": api, "keys": [{"public": radiopost::base64url::encode(&public(key)),
           "not_before": 0, "not_after": u64::MAX}]})
}

/// A post office for `domain`, served at a base URL that is the port it listens on.
fn post_office(
    dir: &Path,
    domain: &str,
    port: u16,
    key: u8,
    known: Vec<Value>,
    mailboxes: MailboxSettings,
) -> Arc<Running> {
    let base = format!("http://127.0.0.1:{port}");
    std::fs::create_dir_all(dir).expect("a directory");
    let files = Files::new(dir);
    files
        .write("key.hex", &format!("{key:02x}").repeat(32))
        .expect("written");
    let settings = Settings {
        domains: vec![domain.into()],
        base_url: base,
        listen: format!("127.0.0.1:{port}"),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: "KK4ODA".into(),
            contact: format!("postmaster@{domain}"),
            country: "US".into(),
            max_air_bytes: 65_536,
            max_email_bytes: 10_485_760,
            gateways: "any".into(),
            mail: json!({}),
            updated: 0,
            not_before: 0,
            not_after: u64::MAX,
            post_offices: Vec::new(),
            applications: None,
            approval: None,
            device_grants: None,
            former_keys: Vec::new(),
            revoked_keys: Vec::new(),
        },
        known,
        blocked: Vec::new(),
        resolver: None,
        hooks: None,
        hook_token: None,
        smtp: None,
        operators: Vec::new(),
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes,
        health: radiopost_postoffice::serve::HealthSettings::default(),
        mail_server: true,
        compress: true,
    };
    files
        .write(
            "config.json",
            &serde_json::to_string(&settings).expect("JSON"),
        )
        .expect("written");
    let running = Arc::new(Running::load(dir, serve::system_draw()).expect("loaded"));
    serve::serve(running.clone(), &settings.listen, "127.0.0.1:0").expect("serving");
    running
}

/// A Stalwart stand-in holding ana's mail; it keeps the name of every method it was asked.
fn stalwart(mail: Vec<(String, u64, Vec<u8>)>, asked: Arc<Mutex<Vec<String>>>) -> MailboxSettings {
    let server = tiny_http::Server::http("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", server.server_addr());
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut body = Vec::new();
            let _ = std::io::Read::read_to_end(request.as_reader(), &mut body);
            let path = request.url().to_owned();
            let reply: Vec<u8> = if path == "/jmap/session" {
                json!({"downloadUrl": "https://mail.example/jmap/download/{accountId}/{blobId}/{name}"})
                    .to_string()
                    .into_bytes()
            } else if let Some(rest) = path.strip_prefix("/jmap/download/") {
                let blob: usize = rest
                    .split('/')
                    .nth(1)
                    .and_then(|b| b.parse().ok())
                    .unwrap_or(0);
                mail.get(blob).map(|m| m.2.clone()).unwrap_or_default()
            } else {
                let asked_now: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                let mut answers = Vec::new();
                for c in asked_now["methodCalls"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                {
                    let method = c[0].as_str().unwrap_or("").to_owned();
                    asked.lock().expect("asked").push(method.clone());
                    let answer = match method.as_str() {
                        "x:Account/get" => {
                            json!({"list": [{"id": "a", "emailAddress": "ana@home.example"}]})
                        }
                        "Email/query" => {
                            json!({"ids": (0..mail.len()).map(|i| i.to_string()).collect::<Vec<_>>()})
                        }
                        "Email/get" => json!({"list": mail.iter().enumerate().map(|(i, m)| json!({
                            "id": i.to_string(), "messageId": [m.0],
                            "receivedAt": radiopost_postoffice::mail::iso(m.1),
                            "blobId": i.to_string(), "size": m.2.len()})).collect::<Vec<_>>()}),
                        _ => json!({"list": [], "created": {}}),
                    };
                    answers.push(json!([method, answer, c[2]]));
                }
                json!({"methodResponses": answers}).to_string().into_bytes()
            };
            let _ = request.respond(tiny_http::Response::from_data(reply));
        }
    });
    MailboxSettings {
        kind: "stalwart".into(),
        url,
        api_key: Some("key".into()),
        ..MailboxSettings::default()
    }
}

fn radiopost(home: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_radiopost"))
        .arg("--home")
        .arg(home)
        .args(args)
        .output()
        .expect("the program runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn panel(at: std::net::SocketAddr, method: &str, path: &str, body: &Value) -> Value {
    use std::io::{Read as _, Write as _};
    let mut s = std::net::TcpStream::connect(at).expect("the panel");
    let body = if method == "GET" {
        String::new()
    } else {
        body.to_string()
    };
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {at}\r\nX-RadioPost: 1\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("asked");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("answered");
    let text = answer.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    serde_json::from_str(text).unwrap_or_else(|_| panic!("{answer}"))
}

fn out_of_reach() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
        }
    });
    format!("http://{at}")
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn the_held_folder_reads_the_holders_copies_while_home_is_out_of_reach() {
    let dir = scratch("held-copies");
    let now = radiopost_postoffice::serve::now();
    let mail: Vec<(String, u64, Vec<u8>)> = (1..=3)
        .map(|n| {
            let raw = format!(
                "From: net@elsewhere.example\r\nSubject: Net tonight {n}\r\nMessage-ID: <{n}@x>\r\n\r\n\
                 Meet on 3.590 MHz, number {n}.\r\n"
            )
            .into_bytes();
            (format!("<{n}@x>"), now - 3600 * n, raw)
        })
        .collect();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (home_port, hold_port) = (free_port(), free_port());
    let home_base = format!("http://127.0.0.1:{home_port}");
    let hold_base = format!("http://127.0.0.1:{hold_port}");
    let home = post_office(
        &dir.join("home-po"),
        "home.example",
        home_port,
        0x41,
        vec![known("hold.example", &hold_base, 0x51)],
        stalwart(mail.clone(), asked.clone()),
    );
    let hold = post_office(
        &dir.join("hold-po"),
        "hold.example",
        hold_port,
        0x51,
        vec![known("home.example", &home_base, 0x41)],
        MailboxSettings::default(),
    );

    // ana enrolls with her home post office
    let ana = dir.join("ana");
    radiopost(
        &ana,
        &[
            "trust",
            "home.example",
            &radiopost::cbor::hex(&public(0x41)),
        ],
    );
    let (_, made) = home.admin(
        "POST",
        "/code",
        json!({"address": "ana@home.example", "operator": "N0CALL"})
            .to_string()
            .as_bytes(),
    );
    let code = serde_json::from_str::<Value>(&made).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    radiopost(
        &ana,
        &[
            "enroll",
            "--address",
            "ana@home.example",
            "--operator",
            "N0CALL",
            "--code",
            &code,
            "--post-office",
            &home_base,
        ],
    );
    let at = Panel::new(&ana, None)
        .start("127.0.0.1:0")
        .expect("a panel");

    // the operators set it up; ana opts in from Setup
    let _ = home.admin(
        "POST",
        "/held-copies",
        json!({"holder": "hold.example"}).to_string().as_bytes(),
    );
    let _ = hold.admin(
        "POST",
        "/holding",
        json!({"add": "home.example"}).to_string().as_bytes(),
    );
    let state = panel(at, "GET", "/api/held-copies", &Value::Null);
    assert_eq!(state["state"], "off", "{state}");
    assert_eq!(state["holder"], "hold.example");
    let state = panel(at, "POST", "/api/held-copies", &json!({"on": true}));
    assert_eq!(state["state"], "waiting", "{state}");
    let (status, said) = hold.admin(
        "POST",
        "/holding",
        json!({"fetch": "home.example"}).to_string().as_bytes(),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        panel(at, "GET", "/api/held-copies", &Value::Null)["state"],
        "on"
    );

    // home answers: the folder shows nothing
    let folder = panel(at, "GET", "/api/held", &Value::Null);
    assert_eq!(folder["home"], true, "{folder}");

    // C4: home out of reach: the folder holds the last days' mail, byte for byte, read from
    // the holder with ana's own credential and opened on her device
    let mut store = Store::open(&ana).expect("home");
    store.post_office = Some(out_of_reach());
    store.save().expect("saved");
    let folder = panel(at, "GET", "/api/held", &Value::Null);
    assert_eq!(folder["home"], false, "{folder}");
    assert_eq!(folder["holder"], "hold.example");
    let messages = folder["held"].as_array().expect("held");
    let raws: Vec<Vec<u8>> = messages
        .iter()
        .map(|m| radiopost::base64url::decode(m["raw"].as_str().expect("raw")).expect("b64"))
        .collect();
    let mut expected: Vec<Vec<u8>> = mail.iter().map(|m| m.2.clone()).collect();
    expected.reverse(); // the oldest first
    assert_eq!(raws, expected);
    assert_eq!(messages[0]["subject"], "Net tonight 3");
    assert!(
        messages[0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("3.590 MHz")
    );

    // C6: home answers again: the folder hides, and the mailbox was only ever read
    let mut store = Store::open(&ana).expect("home");
    store.post_office = Some(home_base);
    store.save().expect("saved");
    std::thread::sleep(Duration::from_millis(50));
    let folder = panel(at, "GET", "/api/held", &Value::Null);
    assert_eq!(folder["home"], true, "{folder}");
    let asked = asked.lock().expect("asked").clone();
    assert!(
        asked.iter().all(|m| matches!(
            m.as_str(),
            "x:Account/get" | "Email/query" | "Email/get" | "x:Domain/get"
        )),
        "{asked:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
