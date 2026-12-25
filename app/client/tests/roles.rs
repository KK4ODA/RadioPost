// SPDX-License-Identifier: MIT OR Apache-2.0
//! Role mailboxes (RP-5 §6.13, §7.9; wishlist W11) from the client: the post office's operator
//! names José trustee of Shelter 3's account, and José gives a volunteer a code and removes her
//! with `radiopost roles`, never touching an operator's callsign.

mod common;

use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use radiopost_postoffice::documents::Info;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::json;

use common::scratch;

/// The post office for `test.example`, at a base URL that is the port it listens on.
fn post_office(dir: &Path) -> (Arc<Running>, String, String) {
    let port = TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .expect("a free port")
        .port();
    let base = format!("http://127.0.0.1:{port}");
    std::fs::create_dir_all(dir).expect("a directory");
    let files = Files::new(dir);
    files.write("key.hex", &"2a".repeat(32)).expect("written");
    let key = ed25519_dalek::SigningKey::from_bytes(&[0x2a; 32]);
    let settings = Settings {
        domains: vec!["test.example".into()],
        base_url: base.clone(),
        listen: format!("127.0.0.1:{port}"),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: "KK4ODA".into(),
            contact: "postmaster@test.example".into(),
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
        known: Vec::new(),
        blocked: Vec::new(),
        resolver: None,
        hooks: None,
        hook_token: None,
        smtp: None,
        operators: vec!["KK4ODA".into()],
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes: radiopost_postoffice::mailboxes::MailboxSettings::default(),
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
    let public = radiopost::cbor::hex(&key.verifying_key().to_bytes());
    (running, base, public)
}

/// Runs the `radiopost` program on a home; its output, or why it failed.
fn radiopost(home: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(env!("CARGO_BIN_EXE_radiopost"))
        .arg("--home")
        .arg(home)
        .args(args)
        .output()
        .expect("the program runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("{text}{}", String::from_utf8_lossy(&out.stderr)))
    }
}

/// A code made on the operator's port for `address` under `call`.
fn code(running: &Running, address: &str, call: &str) -> String {
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": address, "operator": call, "flags": ["send", "receive", "role"]})
            .to_string()
            .as_bytes(),
    );
    serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned()
}

fn enroll(home: &Path, public: &str, base: &str, address: &str, call: &str, code: &str) {
    radiopost(home, &["trust", "test.example", public]).expect("trusted");
    let args = [
        "enroll",
        "--address",
        address,
        "--operator",
        call,
        "--code",
        code,
        "--post-office",
        base,
    ];
    radiopost(home, &args).expect("enrolled");
}

#[test]
fn a_trustee_adds_and_removes_a_volunteer() {
    let dir = scratch("roles");
    let (running, base, public) = post_office(&dir.join("po"));
    let (facundo, jose, lena) = (dir.join("facundo"), dir.join("jose"), dir.join("lena"));
    let first = code(&running, "facundo@test.example", "KK4ODA");
    enroll(
        &facundo,
        &public,
        &base,
        "facundo@test.example",
        "KK4ODA",
        &first,
    );
    let first = code(&running, "jose@test.example", "N5CALL");
    enroll(&jose, &public, &base, "jose@test.example", "N5CALL", &first);
    // Shelter 3's account exists once a code names it; the operator names José its trustee
    code(&running, "shelter3@test.example", "N9CALL");
    let (status, named) = running.admin(
        "PUT",
        "/trustees",
        json!({"address": "Shelter3@test.example", "trustees": ["Jose@test.example"]})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(status, 200, "{named}");
    assert!(named.contains("jose@test.example"), "{named}");
    let none = radiopost(&facundo, &["roles"]).expect("asked");
    assert_eq!(none, "you are no role mailbox's trustee\n");
    let refused = radiopost(
        &facundo,
        &["roles", "code", "shelter3@test.example", "N6CALL"],
    )
    .expect_err("no trustee");
    assert!(refused.contains("not-authorized"), "{refused}");
    // a trustee cannot make an operator
    let refused = radiopost(&jose, &["roles", "code", "shelter3@test.example", "kk4oda"])
        .expect_err("an operator's callsign");
    assert!(refused.contains("refused-by-policy"), "{refused}");
    let made =
        radiopost(&jose, &["roles", "code", "shelter3@test.example", "n6call"]).expect("a code");
    assert!(
        made.contains(" for shelter3@test.example as N6CALL, good until "),
        "{made}"
    );
    let lenas = made.split_whitespace().next().expect("the code").to_owned();
    let listed = radiopost(&jose, &["roles"]).expect("asked");
    assert!(
        listed.contains("N6CALL       code not yet used"),
        "{listed}"
    );
    enroll(
        &lena,
        &public,
        &base,
        "shelter3@test.example",
        "N6CALL",
        &lenas,
    );
    radiopost(&lena, &["lists", "--refresh"]).expect("her credential works");
    let listed = radiopost(&jose, &["roles"]).expect("asked");
    assert!(listed.contains("N6CALL       credential "), "{listed}");
    assert!(
        !listed.contains("N6CALL       code not yet used"),
        "{listed}"
    );
    let removed = radiopost(
        &jose,
        &["roles", "revoke", "shelter3@test.example", "N6CALL"],
    )
    .expect("removed");
    assert!(
        removed.starts_with("credential ") && removed.ends_with(" revoked\n"),
        "{removed}"
    );
    radiopost(&lena, &["lists", "--refresh"]).expect_err("her credential is revoked");
    let listed = radiopost(&jose, &["roles"]).expect("asked");
    assert!(listed.contains(", revoked"), "{listed}");
    // the operator names none: José keeps no role mailbox
    let (status, _) = running.admin(
        "PUT",
        "/trustees",
        json!({"address": "shelter3@test.example", "trustees": []})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(status, 200);
    let none = radiopost(&jose, &["roles"]).expect("asked");
    assert_eq!(none, "you are no role mailbox's trustee\n");
}
