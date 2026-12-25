// SPDX-License-Identifier: MIT OR Apache-2.0
//! Lists (RP-5 §6.9) from the client: the post office's operator makes one, its owner fetches it
//! and adds a member and a sender with `radiopost lists set`, the member sees it as a member and
//! may not ask who has its mail, and the owner may.

mod common;

use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use radiopost_client::store::Store;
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
        operators: Vec::new(),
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

#[test]
fn an_owner_keeps_a_list_and_a_member_sees_it() {
    let dir = scratch("lists");
    let (running, base, public) = post_office(&dir.join("po"));
    let facundo = dir.join("facundo");
    let ana = dir.join("ana");
    for (home, address, call) in [
        (&facundo, "facundo@test.example", "KK4ODA"),
        (&ana, "ana@test.example", "N0CALL"),
    ] {
        radiopost(home, &["trust", "test.example", &public]).expect("trusted");
        let (_, answer) = running.admin(
            "POST",
            "/code",
            json!({"address": address, "operator": call, "flags": ["send", "receive"]})
                .to_string()
                .as_bytes(),
        );
        let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
            .as_str()
            .expect("a code")
            .to_owned();
        let enroll = [
            "enroll",
            "--address",
            address,
            "--operator",
            call,
            "--code",
            &code,
            "--post-office",
            &base,
        ];
        radiopost(home, &enroll).expect("enrolled");
    }
    // the operator makes it on the server, naming its owner
    let (status, made) = running.admin(
        "POST",
        "/lists",
        json!({"address": "ARES@test.example", "name": "County ARES",
               "owners": ["facundo@test.example"]})
        .to_string()
        .as_bytes(),
    );
    assert_eq!(status, 200, "{made}");
    // a list's address takes no code
    let (_, refused) = running.admin(
        "POST",
        "/code",
        json!({"address": "ares@test.example", "operator": "N9CALL"})
            .to_string()
            .as_bytes(),
    );
    assert!(refused.contains("is a list"), "{refused}");
    let none = radiopost(&ana, &["lists", "--refresh"]).expect("asked");
    assert!(none.starts_with("no lists name this account"), "{none}");
    let mine = radiopost(&facundo, &["lists", "--refresh"]).expect("asked");
    assert_eq!(
        mine,
        "ares@test.example (County ARES): you are owner, 0 members\n"
    );
    let changed = radiopost(
        &facundo,
        &[
            "lists",
            "set",
            "ares@test.example",
            "--add-member",
            "Ana@Test.example",
            "--add-member",
            "facundo@test.example",
            "--add-sender",
            "facundo@test.example",
            "--add-gateway",
            "n2call-5",
        ],
    )
    .expect("changed");
    assert_eq!(changed, "ares@test.example changed: 2 members, 1 sender\n");
    let kept = Store::open(&facundo).expect("home").lists();
    assert_eq!(
        kept[0]["members"],
        json!(["ana@test.example", "facundo@test.example"])
    );
    assert_eq!(kept[0]["gateways"], json!(["N2CALL-5"]));
    let hers = radiopost(&ana, &["lists", "--refresh"]).expect("asked");
    assert_eq!(hers, "ares@test.example (County ARES): you are member\n");
    assert_eq!(
        Store::open(&ana).expect("home").list_addresses(),
        ["ares@test.example"]
    );
    // who has its mail: its owner may ask, a member may not
    let who = radiopost(&facundo, &["lists", "who", "ares@test.example"]).expect("asked");
    assert_eq!(
        who,
        "no messages to ares@test.example in the last 30 days\n"
    );
    let refused = radiopost(&ana, &["lists", "who", "ares@test.example"]).expect_err("a member");
    assert!(refused.contains("not-authorized"), "{refused}");
    let refused = radiopost(&ana, &["lists", "set", "ares@test.example", "--name", "X"])
        .expect_err("a member");
    assert!(refused.contains("owners"), "{refused}");
}
