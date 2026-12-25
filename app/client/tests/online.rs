// SPDX-License-Identifier: MIT OR Apache-2.0
//! The client and its post office over the Internet (RP-5 §6): two users enroll with the codes
//! their operator gave, using the `radiopost` program; one changes a setting and the accept list
//! and renews; they carry a station-to-station session through the loopback adapter; and each
//! reports it, so the post office files what crossed the air and sends the copy on (RP-5 §6.6).

mod common;

use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use radiopost_client::compose::Draft;
use radiopost_client::session::{self, Fetch, Kind, Options, Packing};
use radiopost_client::store::Store;
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::json;

use common::{loopback, scratch};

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
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn users_enroll_change_settings_and_report_their_sessions() {
    let dir = scratch("online");
    let (running, base, public) = post_office(&dir.join("po"));
    let code = |address: &str, operator: &str| {
        let (_, answer) = running.admin(
            "POST",
            "/code",
            json!({"address": address, "operator": operator, "flags": ["send", "receive"]})
                .to_string()
                .as_bytes(),
        );
        serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
            .as_str()
            .expect("a code")
            .to_owned()
    };
    let facundo = dir.join("facundo");
    let ana = dir.join("ana");
    for (home, address, call) in [
        (&facundo, "facundo@test.example", "KK4ODA"),
        (&ana, "ana@test.example", "n0call"),
    ] {
        radiopost(home, &["trust", "test.example", &public]).expect("trusted");
        // a wrong code first: refused, and nothing kept
        let refused = radiopost(
            home,
            &[
                "enroll",
                "--address",
                address,
                "--operator",
                call,
                "--code",
                "AAAA-BBBB",
                "--post-office",
                &base,
            ],
        )
        .expect_err("a wrong code");
        assert!(refused.contains("not-authorized"), "{refused}");
        let c = code(address, &call.to_uppercase());
        let said = radiopost(
            home,
            &[
                "enroll",
                "--address",
                address,
                "--operator",
                call,
                "--code",
                &c,
                "--post-office",
                &base,
            ],
        )
        .expect("enrolled");
        assert!(
            said.contains(&format!("{address} ({})", call.to_uppercase())),
            "{said}"
        );
        // the code is used once
        radiopost(
            home,
            &[
                "enroll",
                "--address",
                address,
                "--operator",
                call,
                "--code",
                &c,
            ],
        )
        .expect_err("a code used");
    }

    // Facundo's settings and accept list, and a renewed credential
    let s = radiopost(
        &facundo,
        &["settings", "--set", r#"{"attach_bytes": 8000}"#],
    )
    .expect("set");
    assert!(s.contains("\"attach_bytes\": 8000"), "{s}");
    let list = radiopost(
        &facundo,
        &[
            "accept",
            "--add",
            "Maria@Example.com",
            "--add",
            "@redcross.example",
        ],
    )
    .expect("added");
    assert_eq!(list, "maria@example.com\n@redcross.example\n");
    let list = radiopost(&facundo, &["accept", "--remove", "@redcross.example"]).expect("removed");
    assert_eq!(list, "maria@example.com\n");
    let before = Store::open(&facundo)
        .expect("home")
        .me()
        .expect("me")
        .serial;
    radiopost(&facundo, &["renew"]).expect("renewed");
    assert!(
        Store::open(&facundo)
            .expect("home")
            .me()
            .expect("me")
            .serial
            > before
    );

    // a station-to-station session: Facundo writes to Ana, with a copy to Maria by email
    let mut f = Store::open(&facundo).expect("home");
    let mut a = Store::open(&ana).expect("home");
    let message = Draft {
        from: "facundo@test.example".into(),
        to: vec!["ana@test.example".into()],
        cc: vec!["maria@example.com".into()],
        date: serve::now(),
        subject: "Net at 8".into(),
        body: "See you on 3.590.\n".into(),
        ..Draft::default()
    }
    .message()
    .expect("a message");
    let id = f.queue(&message).expect("queued");
    let (_server, at_f, at_a) = loopback();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut a_opts = Options::new(&at_a.to_string());
    a_opts.packing = Packing::None;
    let answering = thread::spawn(move || {
        let mut say = |s: &str| {
            if s.starts_with("listening") {
                let _ = tx.send(());
            }
        };
        session::answer(&mut a, &a_opts, &mut say).expect("answered");
        a
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("Ana listens");
    let mut f_opts = Options::new(&at_f.to_string());
    f_opts.fetch = Fetch::Nothing;
    let mut said = Vec::new();
    let report = session::call(&mut f, "N0CALL", Kind::Station, &f_opts, &mut |s| {
        said.push(s.to_owned());
    })
    .expect("called");
    let a = answering.join().expect("Ana's side");
    assert_eq!(report.failed, None, "{said:?}");
    assert_eq!((f.reports.len(), a.reports.len()), (1, 1));
    drop((f, a));

    // each reports it: Ana's copy filed as picked up, Maria's copy waiting to go by email
    let out = radiopost(&facundo, &["report"]).expect("reported");
    assert!(out.contains(&format!("{} accepted", id.text())), "{out}");
    let out = radiopost(&ana, &["report"]).expect("reported");
    assert!(out.contains(&format!("{} accepted", id.text())), "{out}");
    assert_eq!(
        radiopost(&ana, &["report"]).expect("again"),
        "nothing to report\n"
    );
    let office = running.office();
    let filed = &office.state.mailboxes["ana@test.example"];
    assert_eq!(filed.len(), 1, "Ana's mailbox holds it once");
    assert!(
        filed[0].picked,
        "already picked up: no gateway offers it again"
    );
    let outgoing: Vec<(&str, &[String])> = office
        .state
        .outgoing
        .iter()
        .map(|o| (o.id.as_str(), o.to.as_slice()))
        .collect();
    assert_eq!(
        outgoing,
        [(id.text().as_str(), &["maria@example.com".to_owned()][..])]
    );
    // and the recipients joined Facundo's accept list (RP-5 §6.5): Maria was there, Ana is new
    assert_eq!(
        office.state.accept["facundo@test.example"],
        ["maria@example.com", "ana@test.example"]
    );
}

/// A computer whose DNS gives no key for the domain (DNS over HTTPS failing on the mountain's PC,
/// 2026-12-14) enrolls at the post office's URL and trusts its key from the info document there,
/// anchored on the credential it was just issued (RP-1 §7.3): a station of that post office is no
/// longer refused `unknown-post-office`.
#[test]
fn a_home_enrolled_without_dns_trusts_its_post_office_from_the_info_document() {
    let dir = scratch("no-dns");
    let (running, base, public) = post_office(&dir.join("po"));
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "wd5ema@test.example", "operator": "WD5EMA",
               "flags": ["send", "receive"]})
        .to_string()
        .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let home = dir.join("mountain");
    let said = radiopost(
        &home,
        &[
            "enroll",
            "--address",
            "wd5ema@test.example",
            "--operator",
            "WD5EMA",
            "--code",
            &code,
            "--post-office",
            &base,
        ],
    )
    .expect("enrolled");
    assert!(said.contains("trusted from its info document"), "{said}");
    let trust = Store::open(&home).expect("home").trust().expect("trust");
    let keys = &trust.keys["test.example"];
    assert_eq!(keys.len(), 1, "{keys:?}");
    assert_eq!(radiopost::cbor::hex(&keys[0].public), public);
}

/// RP-1 §7.3, §7.4: the post office takes a new key and lists both. The home, enrolled before and
/// with no DNS here, follows it once its renewed credential is signed with it, and then checks the
/// gateway list, which the new key signs. Once the old key is revoked, the home drops it.
#[test]
fn a_home_follows_its_post_offices_new_key_and_drops_the_revoked_one() {
    let dir = scratch("follow-keys");
    let (running, base, old) = post_office(&dir.join("po"));
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "wd5ema@test.example", "operator": "WD5EMA",
               "flags": ["send", "receive"]})
        .to_string()
        .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let home = dir.join("home");
    radiopost(
        &home,
        &[
            "enroll",
            "--address",
            "wd5ema@test.example",
            "--operator",
            "WD5EMA",
            "--code",
            &code,
            "--post-office",
            &base,
        ],
    )
    .expect("enrolled");
    let held = || -> Vec<String> {
        let trust = Store::open(&home).expect("home").trust().expect("trust");
        let mut keys: Vec<String> = trust.keys["test.example"]
            .iter()
            .map(|k| radiopost::cbor::hex(&k.public))
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(held(), std::slice::from_ref(&old));

    let (status, answer) = running.admin("POST", "/keys", br#"{"new": true}"#);
    assert_eq!(status, 200, "{answer}");
    let keys: serde_json::Value = serde_json::from_str(&answer).expect("JSON");
    let signing = |k: &serde_json::Value| k["signing"] == true;
    let new_key = keys["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .find(|k| signing(k))
        .expect("one signs");
    let new = radiopost::cbor::hex(
        &radiopost::base64url::decode(new_key["public"].as_str().expect("public")).expect("b64"),
    );
    let old_kid = keys["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .find(|k| !signing(k))
        .expect("the former")["kid"]
        .as_str()
        .expect("kid")
        .to_owned();

    // before: the list, signed by the new key, does not check against the old key alone
    assert!(radiopost(&home, &["gateways", "--refresh"]).is_err());
    assert_eq!(held(), std::slice::from_ref(&old));
    // the renewal is signed with the new key, which anchors the info document listing both
    radiopost(&home, &["renew"]).expect("renewed with the old credential");
    radiopost(&home, &["gateways", "--refresh"]).expect("the list checks after the new key");
    let mut both = vec![old.clone(), new.clone()];
    both.sort();
    assert_eq!(held(), both);

    let (status, answer) = running.admin(
        "POST",
        "/keys",
        json!({"revoke": old_kid}).to_string().as_bytes(),
    );
    assert_eq!(status, 200, "{answer}");
    radiopost(&home, &["renew"]).expect("renewed with the new key");
    assert_eq!(
        held(),
        std::slice::from_ref(&new),
        "the revoked key dropped"
    );
    radiopost(&home, &["gateways", "--refresh"]).expect("still checks");
}

/// RP-5 §3.2, design 11 K3: the post office's key is stolen, so it takes a new one and revokes
/// the old at once. The home, whose credential the old key signed, sees the key withdrawn and
/// renews it with that credential, with no code, and then holds the new key alone.
#[test]
fn a_home_renews_at_once_when_its_post_office_revokes_the_key_that_signed_it() {
    let dir = scratch("stolen-key");
    let (running, base, old) = post_office(&dir.join("po"));
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "wd5ema@test.example", "operator": "WD5EMA",
               "flags": ["send", "receive"]})
        .to_string()
        .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let home = dir.join("home");
    radiopost(
        &home,
        &[
            "enroll",
            "--address",
            "wd5ema@test.example",
            "--operator",
            "WD5EMA",
            "--code",
            &code,
            "--post-office",
            &base,
        ],
    )
    .expect("enrolled");
    let store = || Store::open(&home).expect("home");
    assert!(
        !radiopost_client::renewal::key_withdrawn(&store()),
        "nothing withdrawn yet"
    );

    let (status, answer) = running.admin("POST", "/keys", br#"{"new": true}"#);
    assert_eq!(status, 200, "{answer}");
    let old_kid = radiopost::cbor::hex(&radiopost::crypto::kid(
        &<[u8; 32]>::try_from(radiopost_client::store::unhex(&old).expect("hex"))
            .expect("32 bytes"),
    ));
    let (status, answer) = running.admin(
        "POST",
        "/keys",
        json!({"revoke": old_kid}).to_string().as_bytes(),
    );
    assert_eq!(status, 200, "{answer}");

    assert!(
        radiopost_client::renewal::key_withdrawn(&store()),
        "the revocation list names the key"
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock")
        .as_secs();
    let renewed = radiopost_client::renewal::renew_if_due(&store(), now, 0)
        .expect("renewed with the revoked key's credential")
        .expect("due though months are left");
    assert!(renewed.contains("wd5ema@test.example"), "{renewed}");
    let trust = store().trust().expect("trust");
    let held: Vec<String> = trust.keys["test.example"]
        .iter()
        .map(|k| radiopost::cbor::hex(&k.public))
        .collect();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_ne!(held[0], old, "the new key alone");
    assert!(!radiopost_client::renewal::key_withdrawn(&store()));
    radiopost(&home, &["gateways", "--refresh"]).expect("the list checks with the new key");
}

#[test]
fn a_device_adds_another_with_a_grant() {
    let dir = scratch("grant");
    let (running, base, public) = post_office(&dir.join("po"));
    let laptop = dir.join("laptop");
    enroll(&running, &base, &public, &laptop);
    let grant = radiopost(&laptop, &["grant", "--minutes", "5"]).expect("a grant");
    let grant = grant.trim();
    let phone = dir.join("phone");
    let said = radiopost(&phone, &["enroll", "--grant", grant]).expect("enrolled by the grant");
    assert!(
        said.contains("facundo@test.example (KK4ODA) added"),
        "{said}"
    );
    let laptop_key = Store::open(&laptop).expect("home").device().expect("a key");
    let phone_store = Store::open(&phone).expect("home");
    assert_ne!(
        phone_store.device().expect("a key").verifying_key(),
        laptop_key.verifying_key(),
        "the phone has a key of its own"
    );
    assert!(phone_store.credential().is_ok());
    // RP-5 §6.10: a grant enrolls one device
    let again = radiopost(&dir.join("tablet"), &["enroll", "--grant", grant])
        .expect_err("a grant used once");
    assert!(again.contains("not-authorized"), "{again}");
    // the new device logs in: its settings are the account's
    radiopost(&phone, &["renew"]).expect("the phone renews");
    // RP-5 §6.10: its operators may turn grants off
    let late = radiopost(&laptop, &["grant"]).expect("a grant");
    running
        .change_settings(|s| s.info.device_grants = Some(false))
        .expect("changed");
    let off = radiopost(&dir.join("tablet"), &["enroll", "--grant", late.trim()])
        .expect_err("grants off");
    assert!(off.contains("refused-by-policy"), "{off}");
}

/// One request to the panel's API, marked as the panel marks its own: the status and the JSON.
fn panel(
    at: std::net::SocketAddr,
    path: &str,
    body: &serde_json::Value,
) -> (u16, serde_json::Value) {
    use std::io::{Read as _, Write as _};
    let mut s = std::net::TcpStream::connect(at).expect("the panel");
    let text = body.to_string();
    write!(
        s,
        "POST /api/{path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-RadioPost: 1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        at.port(),
        text.len()
    )
    .expect("sent");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("an answer");
    let status = answer[9..12].parse().expect("a status");
    let json = answer
        .split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b).ok())
        .unwrap_or(serde_json::Value::Null);
    (status, json)
}

/// The panel's Setup: a device enrolls with its code, and the accept list is read and changed.
#[test]
fn a_device_enrolls_from_the_panel() {
    let dir = scratch("panel-enroll");
    let (running, base, public) = post_office(&dir.join("po"));
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "shelter3@test.example", "operator": "N3CALL",
               "flags": ["send", "receive"]})
        .to_string()
        .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let at = radiopost_client::panel::Panel::new(&dir.join("home"), None)
        .start("127.0.0.1:0")
        .expect("the panel");
    let (status, _) = panel(
        at,
        "trust",
        &json!({"domain": "test.example", "public": public}),
    );
    assert_eq!(status, 200);
    let (status, said) = panel(
        at,
        "enroll",
        &json!({"address": "shelter3@test.example", "operator": "n3call", "code": code,
                "url": base}),
    );
    assert_eq!(status, 200, "{said}");
    assert!(
        said["said"]
            .as_str()
            .is_some_and(|s| s.starts_with("shelter3@test.example (N3CALL)")),
        "{said}"
    );
    let (_, state) = panel(at, "post-office", &json!({"url": base}));
    assert_eq!(state["me"]["operator"], "N3CALL");
    assert_eq!(state["post_office"], base.as_str());
    let (_, list) = panel(at, "accept", &json!({"add": ["@RedCross.example"]}));
    assert_eq!(list["entries"], json!(["@redcross.example"]));
    let (status, refused) = panel(
        at,
        "enroll",
        &json!({"address": "x@test.example",
        "operator": "N0CALL", "code": "AAAA-BBBB", "url": base}),
    );
    assert_eq!(status, 400, "{refused}");
    // RP-5 §6.10: Setup's Add a device makes a grant; a second panel enrolls with it
    let (status, made) = panel(at, "grant", &json!({}));
    assert_eq!(status, 200, "{made}");
    let second = radiopost_client::panel::Panel::new(&dir.join("phone"), None)
        .start("127.0.0.1:0")
        .expect("the second panel");
    let (status, said) = panel(second, "enroll", &json!({"grant": made["grant"]}));
    assert_eq!(status, 200, "{said}");
    assert!(
        said["said"]
            .as_str()
            .is_some_and(|s| s.starts_with("shelter3@test.example (N3CALL) added")),
        "{said}"
    );
}

/// A GET of the panel's API at `at`, its JSON answer.
fn panel_get(at: std::net::SocketAddr, path: &str) -> serde_json::Value {
    use std::io::{Read as _, Write as _};
    let mut s = std::net::TcpStream::connect(at).expect("the panel");
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\n\r\n"
    )
    .expect("asked");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("answered");
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    serde_json::from_str(body).expect("JSON")
}

/// The panel's log at `at`, every line.
fn panel_log(at: std::net::SocketAddr) -> Vec<String> {
    panel_get(at, "/api/log?since=0")["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// A change asked of the panel at `at`: what it answered, or its error.
fn panel_post(
    at: std::net::SocketAddr,
    path: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    use std::io::{Read as _, Write as _};
    let mut s = std::net::TcpStream::connect(at).expect("the panel");
    let body = body.to_string();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: {at}\r\nX-RadioPost: 1\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("asked");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("answered");
    let ok = answer.starts_with("HTTP/1.1 200");
    let v: serde_json::Value =
        serde_json::from_str(answer.split_once("\r\n\r\n").map_or("", |(_, b)| b)).expect("JSON");
    if ok {
        Ok(v)
    } else {
        Err(v["error"].as_str().unwrap_or("").to_owned())
    }
}

/// Facundo's home at `home`, enrolled with the post office at `base` with a code its operator
/// made.
fn enroll(running: &Running, base: &str, public: &str, home: &Path) {
    radiopost(home, &["trust", "test.example", public]).expect("trusted");
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "facundo@test.example", "operator": "KK4ODA", "flags": ["send", "receive"]})
            .to_string()
            .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let address = ["--address", "facundo@test.example", "--operator", "KK4ODA"];
    let mut args = vec!["enroll"];
    args.extend(address);
    args.extend(["--code", &code, "--post-office", base]);
    radiopost(home, &args).expect("enrolled");
}

/// A post office out of reach that says so at once: a port that takes each connection and closes
/// it, which the HTTP client reports as the post office unreachable. Not a closed port: Windows
/// refuses a connection to one only after about two seconds of retries (Linux at once), longer
/// than the tests that count failures wait.
fn out_of_reach() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
        }
    });
    format!("http://{at}")
}

/// RP-1 §4.2: the open window renews the credential over the Internet in its last month, says so
/// in its log, and with no post office to reach says why once, not at every try.
#[test]
fn the_open_window_renews_the_credential_in_its_last_month() {
    use radiopost_client::panel::Panel;
    use radiopost_client::renewal;

    let dir = scratch("renewal");
    let (running, base, public) = post_office(&dir.join("po"));
    let home = dir.join("facundo");
    enroll(&running, &base, &public, &home);
    let me = || {
        Store::open(&home)
            .expect("home")
            .me()
            .expect("a credential")
    };
    let before = me();

    // a credential just issued has 90 days: not due, and nothing is asked
    let store = Store::open(&home).expect("home");
    assert_eq!(
        renewal::renew_if_due(&store, serve::now(), renewal::WITHIN),
        Ok(None)
    );
    assert_eq!(me().serial, before.serial);

    // a window renewing in the last 100 days finds it due when it opens, and tries again in an
    // hour (with every try at once, a credential just renewed would be due again)
    let within = 100 * 86_400;
    let at = Panel::new(&home, None)
        .with_renewal(Duration::ZERO, Duration::from_secs(3600), within)
        .start("127.0.0.1:0")
        .expect("a panel");
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while me().serial == before.serial {
        assert!(std::time::Instant::now() < until, "not renewed");
        thread::sleep(Duration::from_millis(50));
    }
    let after = me();
    let same = |b: &radiopost::credential::Body| (b.address.clone(), b.operator.clone(), b.device);
    assert_eq!(same(&after), same(&before));
    assert!(after.expires >= before.expires, "{after:?}");
    // the panel saves the credential before it logs the renewal: wait for the line too
    let renewed = "renewed the credential over the Internet: credential";
    let mut lines = panel_log(at);
    while !lines.iter().any(|l| l.starts_with(renewed)) {
        assert!(std::time::Instant::now() < until, "{lines:?}");
        thread::sleep(Duration::from_millis(50));
        lines = panel_log(at);
    }
    assert_eq!(panel_get(at, "/api/state")["activity"]["state"], "idle");

    // with its post office out of reach, a window trying every 50 ms says why once
    let mut store = Store::open(&home).expect("home");
    store.post_office = Some(out_of_reach());
    store.save().expect("saved");
    let away = Panel::new(&home, None)
        .with_renewal(Duration::ZERO, Duration::from_millis(50), within)
        .start("127.0.0.1:0")
        .expect("a panel");
    thread::sleep(Duration::from_millis(1500));
    let log = panel_log(away);
    let failed: Vec<&String> = log
        .iter()
        .filter(|l| l.starts_with("could not renew the credential, which runs out in"))
        .collect();
    assert_eq!(failed.len(), 1, "{log:?}");
    assert!(failed[0].ends_with("trying again every hour, and on the next gateway call"));
    assert_eq!(me().serial, after.serial, "nothing kept");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A house station listens for P2P for days (the 40 m sessions of 2026-11-18): its window renews
/// the credential while it listens, by itself and from Setup, without taking the station, which
/// goes on listening.
#[test]
fn the_window_renews_the_credential_while_listening_for_p2p() {
    use radiopost_client::panel::Panel;

    let dir = scratch("renewal-listening");
    let (running, base, public) = post_office(&dir.join("po"));
    let home = dir.join("facundo");
    enroll(&running, &base, &public, &home);
    let serial = || {
        Store::open(&home)
            .expect("home")
            .me()
            .expect("a credential")
            .serial
    };
    let before = serial();
    // its first try a second after the window opens, by when the station listens
    let at = Panel::new(&home, None)
        .with_renewal(
            Duration::from_secs(1),
            Duration::from_secs(3600),
            100 * 86_400,
        )
        .start("127.0.0.1:0")
        .expect("a panel");
    let (_server, at_f, _) = loopback();
    panel_post(at, "/api/listen", &json!({"adapter": at_f.to_string()})).expect("listening");
    wait_until("renewed", || serial() != before);
    let lines = panel_log(at);
    let at_line = |start: &str| lines.iter().position(|l| l.starts_with(start));
    let listening = at_line("listening as KK4ODA").expect("listening");
    let renewed = at_line("renewed the credential over the Internet: credential").expect("renewed");
    assert!(listening < renewed, "renewed while listening: {lines:?}");
    let listens = || {
        let a = panel_get(at, "/api/state")["activity"].clone();
        (a["state"].clone(), a["listen"].clone())
    };
    assert_eq!(listens(), (json!("listening"), json!(true)));

    // Setup's Renew credential, while it listens
    let now = serial();
    let said = panel_post(at, "/api/renew", &json!({})).expect("renewed from Setup");
    assert!(
        said["said"]
            .as_str()
            .is_some_and(|s| s.starts_with("credential ") && s.ends_with("(KK4ODA)")),
        "{said}"
    );
    assert_ne!(serial(), now, "kept at once, no session holding the home");
    assert_eq!(listens(), (json!("listening"), json!(true)));
    panel_post(at, "/api/stop", &json!({})).expect("stopped");
    wait_until("idle", || listens().0 == "idle");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Joining from the panels (RP-5 §6.7, §7): the operator's panel shows the desk, an applicant's
/// panel applies, the operator approves from the desk, and the applicant's panel takes the
/// credential; another applicant is sent a code by post and enrolls with it.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn an_applicant_joins_and_the_operator_decides_from_the_panels() {
    let dir = scratch("panel-join");
    let (running, base, _) = post_office(&dir.join("po"));
    running.take_applications(true).expect("opened");
    // the operator, KK4ODA, enrolled with a code made on the server
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "kk4oda@test.example", "operator": "KK4ODA"})
            .to_string()
            .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let op = radiopost_client::panel::Panel::new(&dir.join("operator"), None)
        .start("127.0.0.1:0")
        .expect("the operator's panel");
    let (status, said) = panel(
        op,
        "enroll",
        &json!({"address": "kk4oda@test.example", "operator": "KK4ODA", "code": code,
                "url": base}),
    );
    assert_eq!(status, 200, "{said}");
    let desk = |method: &str, path: &str, body: serde_json::Value| {
        panel(
            op,
            "office",
            &json!({"method": method, "path": path, "body": body}),
        )
    };

    // José applies from his panel; he waits
    let jose = radiopost_client::panel::Panel::new(&dir.join("jose"), None)
        .start("127.0.0.1:0")
        .expect("José's panel");
    let (status, said) = panel(
        jose,
        "apply",
        &json!({"address": "Jose@test.example", "operator": "n5call", "name": "José Pérez",
                "contact": "jose@example.net", "url": base}),
    );
    assert_eq!(status, 200, "{said}");
    let (_, state) = panel(jose, "application", &json!({}));
    assert_eq!(state["status"], "pending", "{state}");
    assert_eq!(state["address"], "jose@test.example");

    // the operator's desk lists him, and approves
    let (status, answer) = desk("GET", "/office/status", json!(null));
    assert_eq!(status, 200);
    assert_eq!(answer["status"], 200, "{answer}");
    assert_eq!(answer["body"]["applications"], 1);
    let (_, list) = desk("GET", "/office/applications", json!(null));
    let id = list["body"]["applications"][0]["application"]
        .as_str()
        .expect("an ID")
        .to_owned();
    let (_, decided) = desk(
        "POST",
        &format!("/office/applications/{id}"),
        json!({"decision": "approve"}),
    );
    assert_eq!(decided["body"]["status"], "approved", "{decided}");

    // José's panel takes the credential, and its desk is closed to him
    let (_, state) = panel(jose, "application", &json!({}));
    assert_eq!(state["status"], "approved", "{state}");
    let me = panel_get(jose, "/api/state");
    assert_eq!(me["me"]["address"], "jose@test.example");
    assert_eq!(me["me"]["operator"], "N5CALL");
    assert_eq!(me["application"], serde_json::Value::Null);
    let (_, refused) = panel(
        jose,
        "office",
        &json!({"method": "GET", "path": "/office/status"}),
    );
    assert_eq!(refused["status"], 403, "{refused}");
    let (status, _) = panel(jose, "office", &json!({"method": "GET", "path": "/info"}));
    assert_eq!(status, 400, "only /office/ paths pass");

    // Ruth is sent a postcard, and enrolls with its code
    let ruth = radiopost_client::panel::Panel::new(&dir.join("ruth"), None)
        .start("127.0.0.1:0")
        .expect("Ruth's panel");
    let (status, _) = panel(
        ruth,
        "apply",
        &json!({"address": "ruth@test.example", "operator": "N7CALL", "name": "Ruth Bell",
                "contact": "ruth@example.com", "url": base}),
    );
    assert_eq!(status, 200);
    let (_, list) = desk("GET", "/office/applications", json!(null));
    let id = list["body"]["applications"][1]["application"]
        .as_str()
        .expect("an ID")
        .to_owned();
    let (_, card) = desk(
        "POST",
        &format!("/office/applications/{id}"),
        json!({"decision": "postcard"}),
    );
    let card_code = card["body"]["code"].as_str().expect("a code").to_owned();
    let (_, state) = panel(ruth, "application", &json!({}));
    assert_eq!(state["status"], "postcard", "{state}");
    let (status, said) = panel(
        ruth,
        "enroll",
        &json!({"address": "ruth@test.example", "operator": "N7CALL", "code": card_code,
                "url": base}),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        panel_get(ruth, "/api/state")["application"],
        serde_json::Value::Null
    );

    // nobody becomes an operator by applying, even with the operator's callsign (RP-5 §7.1)
    let mallory = radiopost_client::panel::Panel::new(&dir.join("mallory"), None)
        .start("127.0.0.1:0")
        .expect("Mallory's panel");
    let (status, said) = panel(
        mallory,
        "apply",
        &json!({"address": "boss@test.example", "operator": "KK4ODA", "name": "Facundo",
                "contact": "mallory@example.com", "url": base}),
    );
    assert_eq!(status, 400, "{said}");
    assert!(
        said.to_string()
            .contains("KK4ODA operates this post office"),
        "{said}"
    );

    // a code naming KK4ODA for someone else's address is made only when asked for in so many
    // words; one for the operator's own account, a new device, needs no asking
    let club = json!({"address": "club@test.example", "operator": "KK4ODA"});
    let (_, refused) = desk("POST", "/office/codes", club.clone());
    assert_eq!(refused["status"], 403, "{refused}");
    assert_eq!(refused["body"]["operates"], "KK4ODA", "{refused}");
    let mut confirmed = club;
    confirmed["operates"] = json!(true);
    let (_, made) = desk("POST", "/office/codes", confirmed);
    assert_eq!(made["status"], 200, "{made}");
    assert_eq!(made["body"]["operates"], true, "{made}");
    let (_, own) = desk(
        "POST",
        "/office/codes",
        json!({"address": "kk4oda@test.example", "operator": "KK4ODA"}),
    );
    assert_eq!(own["status"], 200, "{own}");
    let (_, plain) = desk(
        "POST",
        "/office/codes",
        json!({"address": "ana@test.example", "operator": "N2CALL"}),
    );
    assert_eq!(plain["status"], 200, "{plain}");
    assert_eq!(plain["body"].get("operates"), None, "{plain}");
}

/// Two callsigns on one computer (wishlist W46 and W7): Facundo's own account and the club's,
/// each enrolled with its own code on this computer's one device key. The header's list chooses
/// which one the panel works as; each keeps its own mail; the address list is the computer's;
/// `--as` reaches the other from the command line; and the open window renews both credentials.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn two_callsigns_share_one_computer_and_keep_their_own_mail() {
    use radiopost_client::panel::Panel;

    let dir = scratch("two-callsigns");
    let (running, base, public) = post_office(&dir.join("po"));
    let home = dir.join("facundo");
    enroll(&running, &base, &public, &home);
    let at = Panel::new(&home, None)
        .start("127.0.0.1:0")
        .expect("a panel");
    let state = panel_get(at, "/api/state");
    assert_eq!(state["me"]["operator"], "KK4ODA");
    let device = state["device"].clone();
    assert_eq!(
        state["callsigns"],
        json!([{"id": 1, "chosen": true, "address": "facundo@test.example",
                "operator": "KK4ODA", "expires": state["me"]["expires"]}])
    );

    // the club's callsign: a home of its own, chosen, with the computer's key and trust
    let (status, state) = panel(at, "callsigns", &json!({"add": true}));
    assert_eq!(status, 200, "{state}");
    assert!(state["me"].is_null(), "{state}");
    assert_eq!(state["device"], device, "one device key");
    assert_eq!(state["trusted"], json!(["test.example"]));
    assert_eq!(state["callsigns"][1]["chosen"], true);
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "club@test.example", "operator": "WD5EMA", "flags": ["send", "receive"]})
            .to_string()
            .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let (status, said) = panel(
        at,
        "enroll",
        &json!({"address": "club@test.example", "operator": "WD5EMA", "code": code,
                "url": base}),
    );
    assert_eq!(status, 200, "{said}");
    let state = panel_get(at, "/api/state");
    assert_eq!(state["me"]["operator"], "WD5EMA");
    assert_eq!(state["device"], device);

    // a message written as the club goes out from the club's address, in the club's outbox
    let (status, written) = panel(
        at,
        "compose",
        &json!({"to": "Ana <ana@test.example>", "subject": "Net tonight", "body": "21:00"}),
    );
    assert_eq!(status, 200, "{written}");
    let outbox = panel_get(at, "/api/folder?name=outbox");
    assert_eq!(outbox[0]["from"], "club@test.example", "{outbox}");

    // back to Facundo's own: his outbox is empty, and Ana is in the computer's address list
    let (status, state) = panel(at, "callsigns", &json!({"choose": 1}));
    assert_eq!(status, 200, "{state}");
    assert_eq!(state["me"]["operator"], "KK4ODA");
    assert_eq!(state["counts"]["outbox"], 0);
    let list = panel_get(at, "/api/addresses");
    assert_eq!(list["entries"][0]["address"], "ana@test.example", "{list}");
    let (status, refused) = panel(at, "callsigns", &json!({"choose": 9}));
    assert_eq!(status, 400, "{refused}");
    let (status, refused) = panel(at, "callsigns", &json!({"remove": 2}));
    assert_eq!(status, 400, "the club's home holds mail: {refused}");

    // the command line reaches the club's mail with --as, and lists both, Facundo's chosen
    let listed = radiopost(&home, &["--as", "wd5ema", "outbox"]).expect("the club's outbox");
    assert!(listed.contains("Net tonight"), "{listed}");
    let mine = radiopost(&home, &["outbox"]).expect("Facundo's outbox");
    assert!(!mine.contains("Net tonight"), "{mine}");
    let both = radiopost(&home, &["callsigns"]).expect("listed");
    let lines: Vec<&str> = both.lines().collect();
    assert_eq!(lines.len(), 2, "{both}");
    assert!(
        lines[0].starts_with("* 1  facundo@test.example · KK4ODA"),
        "{both}"
    );
    assert!(
        lines[1].starts_with("  2  club@test.example · WD5EMA"),
        "{both}"
    );
    assert!(radiopost(&home, &["--as", "N0CALL", "outbox"]).is_err());

    // a window renewing in the last 100 days renews both, the one not chosen too
    let serial = |id: u32| {
        Store::open(&radiopost_client::callsigns::home_of(&home, id))
            .expect("home")
            .me()
            .expect("a credential")
            .serial
    };
    let before = (serial(1), serial(2));
    let renewing = Panel::new(&home, None)
        .with_renewal(Duration::ZERO, Duration::from_secs(3600), 100 * 86_400)
        .start("127.0.0.1:0")
        .expect("a panel");
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while serial(1) == before.0 || serial(2) == before.1 {
        assert!(std::time::Instant::now() < until, "not both renewed");
        thread::sleep(Duration::from_millis(50));
    }
    let lines = panel_log(renewing);
    for who in [
        "facundo@test.example (KK4ODA)",
        "club@test.example (WD5EMA)",
    ] {
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("renewed the credential") && l.ends_with(who)),
            "{who}: {lines:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Waits, a tenth of a second at a time for at most 30 s, until `done` says so.
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(std::time::Instant::now() < deadline, "never: {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

/// The post office's operator keeps its backups on a computer of theirs by themselves (wishlist
/// W38): turned on from the panel, the computer registers its key and fetches the backup at once,
/// again only when the server has made a new one, into the folder chosen; the file opens with that
/// computer's key alone, as the zip `radiopost-po restore` takes; and a computer the post office
/// has forgotten stops, and says why.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn the_operators_computer_keeps_the_post_offices_backups() {
    let dir = scratch("panel-backups");
    let po = dir.join("po");
    let (running, base, _) = post_office(&po);
    let (_, answer) = running.admin(
        "POST",
        "/code",
        json!({"address": "kk4oda@test.example", "operator": "KK4ODA"})
            .to_string()
            .as_bytes(),
    );
    let code = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["code"]
        .as_str()
        .expect("a code")
        .to_owned();
    let home = dir.join("operator");
    let op = radiopost_client::panel::Panel::new(&home, None)
        .with_backups_every(Duration::from_millis(300))
        .start("127.0.0.1:0")
        .expect("the operator's panel");
    let (status, said) = panel(
        op,
        "enroll",
        &json!({"address": "kk4oda@test.example", "operator": "KK4ODA", "code": code,
                "url": base}),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        panel_get(op, "/api/backups")["on"],
        false,
        "off until turned on"
    );

    // last night's backup is on the server; the operator turns this on, into a drive of theirs
    radiopost_postoffice::backups::nightly(&po, "2026-11-13").expect("made");
    let usb = dir.join("usb");
    let (status, on) = panel(
        op,
        "backups",
        &json!({"on": true, "computer": "shack-pc", "folder": usb}),
    );
    assert_eq!(status, 200, "{on}");
    assert_eq!(on["on"], true);
    assert_eq!(on["computer"], "shack-pc");
    assert_eq!(on["folder"], usb.display().to_string());
    let kept_lines = || {
        panel_log(op)
            .iter()
            .filter(|l| l.starts_with("kept the post office's backup"))
            .count()
    };
    wait_until("the first backup is fetched", || kept_lines() == 1);
    // the server's newest backup made again under its own name, a second later
    let made_again = || {
        thread::sleep(Duration::from_millis(1100));
        let newest = radiopost_postoffice::backups::list(&po)[0].0.clone();
        let day = newest
            .strip_prefix("radiopost-")
            .and_then(|n| n.strip_suffix(".zip"))
            .expect("a nightly's name");
        radiopost_postoffice::backups::nightly(&po, day).expect("made");
    };
    let fetched = panel_get(op, "/api/backups")["fetched"].clone();
    let path = std::path::PathBuf::from(fetched["path"].as_str().expect("a path"));
    assert!(path.starts_with(&usb), "{fetched}");
    let file = std::fs::read(&path).expect("kept");
    assert!(radiopost_api::sealing::is_sealed(&file), "sealed");
    assert_eq!(
        radiopost_postoffice::backups::offsite(&po, serve::now())["last"]["to"],
        "shack-pc",
        "the post office wrote it down"
    );

    // it opens on this computer, as the zip a restore takes
    let out = dir.join("restore-me.zip");
    let said = radiopost(
        &home,
        &[
            "backups",
            "open",
            path.to_str().expect("a path"),
            out.to_str().expect("a path"),
        ],
    )
    .expect("opened");
    assert!(said.contains("radiopost-po restore"), "{said}");
    let to = dir.join("restored");
    let written =
        radiopost_postoffice::backups::restore(&std::fs::read(&out).expect("written"), &to, false)
            .expect("restored");
    assert!(written.contains(&"key.hex".to_owned()));
    assert_eq!(
        std::fs::read(to.join("key.hex")).expect("read"),
        std::fs::read(po.join("key.hex")).expect("read")
    );
    // and nowhere else: another home's key does not open it
    let stranger = dir.join("stranger");
    std::fs::create_dir_all(&stranger).expect("a home");
    assert!(radiopost_client::backups::open(&stranger, &file).is_err());

    // nothing new on the server: nothing fetched, however often it looks
    thread::sleep(Duration::from_millis(1200));
    assert_eq!(kept_lines(), 1, "fetched once");
    // a backup made again: fetched once more, though it keeps its name (the service made today's
    // at start, and a backup made again the same day is named alike)
    made_again();
    wait_until("the new backup is fetched", || kept_lines() == 2);

    // turned off: the post office forgets this computer, and nothing more comes
    let (status, off) = panel(op, "backups", &json!({"on": false}));
    assert_eq!(status, 200, "{off}");
    assert_eq!(off["on"], false);
    assert_eq!(
        radiopost_postoffice::backups::keys(&po),
        Vec::<serde_json::Value>::new()
    );
    made_again();
    thread::sleep(Duration::from_millis(1200));
    assert_eq!(kept_lines(), 2, "off");

    // on again, then forgotten on the server's side: it stops, and says why
    let (status, _) = panel(op, "backups", &json!({"on": true, "folder": usb}));
    assert_eq!(status, 200);
    wait_until("fetched again", || kept_lines() == 3);
    let id = panel_get(op, "/api/backups")["key"]
        .as_str()
        .expect("a key")
        .to_owned();
    assert!(radiopost_postoffice::backups::remove_key(&po, &id).expect("forgotten"));
    made_again();
    wait_until("it says the post office forgot it", || {
        panel_log(op)
            .iter()
            .any(|l| l.contains("no longer knows this computer"))
    });
    assert_eq!(panel_get(op, "/api/backups")["on"], false);
    let _ = std::fs::remove_dir_all(&dir);
}

/// RP-5 §6.8 and §4.7: a template imported on one computer is handed in to the post office, which
/// writes its forms into email, and another computer fetches it by its fingerprint for a form that
/// came in.
#[test]
fn a_groups_form_is_handed_in_and_fetched_by_its_fingerprint() {
    let dir = scratch("online-forms");
    let (running, base, public) = post_office(&dir.join("po"));
    let (one, other) = (dir.join("one"), dir.join("other"));
    enroll(&running, &base, &public, &one);
    enroll(&running, &base, &public, &other);
    let file = dir.join("shelter-roll.json");
    std::fs::write(
        &file,
        r#"{"name": "Shelter roll", "fields": [
            {"n": 1, "label": "Shelter", "type": "line", "required": true},
            {"n": 2, "label": "Cots", "type": "number"}]}"#,
    )
    .expect("written");
    let kept = radiopost(&one, &["forms", "import", file.to_str().expect("a path")]).expect("kept");
    let fingerprint = kept
        .rsplit_once('(')
        .and_then(|(_, f)| f.strip_suffix(")\n"))
        .expect("its fingerprint")
        .to_owned();
    // not held yet: the other computer cannot fetch it
    let missing = radiopost(&other, &["forms", "fetch", &fingerprint]).expect_err("not held");
    assert!(missing.contains("404"), "{missing}");
    assert_eq!(
        radiopost(&one, &["forms", "hand-in"]).expect("handed in"),
        "handed in 1 form(s)\n"
    );
    assert_eq!(
        radiopost(&one, &["forms", "hand-in"]).expect("asked"),
        "handed in 0 form(s)\n",
        "once"
    );
    assert_eq!(running.office().held_templates().len(), 1);
    let fetched = radiopost(&other, &["forms", "fetch", &fingerprint]).expect("fetched");
    assert_eq!(fetched, format!("kept Shelter roll ({fingerprint})\n"));
    let listed = radiopost(&other, &["forms"]).expect("listed");
    assert!(
        listed.contains(&format!("Shelter roll ({fingerprint}, kept here)")),
        "{listed}"
    );
    // a published form is the programs' own: never removed
    assert!(radiopost(&other, &["forms", "remove", "ics-213"]).is_err());
    radiopost(&other, &["forms", "remove", "shelter roll"]).expect("removed");
    assert!(
        !radiopost(&other, &["forms"])
            .expect("listed")
            .contains("Shelter roll")
    );
}
