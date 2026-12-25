// SPDX-License-Identifier: MIT OR Apache-2.0
//! Copies of recent mail held at another, independent post office (design 14, RP-5 §6.12), the
//! post offices' side of criteria C1 to C5 and C7: two test post offices in one process, the home
//! one served over HTTP with a Stalwart stand-in, the holding one asking it as its hourly round
//! does. The client's side (C4 with the home post office stopped, C6) is in the client's tests.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ed25519_dalek::SigningKey;
use radiopost::base64url;
use radiopost::crypto::{self, context};
use radiopost_api::sealing::open_as_device;
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::mailboxes::MailboxSettings;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::{Value as Json, json};

const HOME: &str = "https://po.home.example/rp/v1";
const HOLD: &str = "https://po.hold.example/rp/v1";
const OTHER: &str = "https://po.other.example/rp/v1";
const DAY: u64 = 86_400;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("radiopost-held-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    dir
}

fn settings(domain: &str, base: &str, known: Vec<Json>, mailboxes: MailboxSettings) -> Settings {
    Settings {
        domains: vec![domain.into()],
        base_url: base.into(),
        listen: "127.0.0.1:0".into(),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: "N0CALL".into(),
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
        resolver: Some("http://127.0.0.1:9/resolve".into()),
        hooks: None,
        hook_token: None,
        smtp: None,
        operators: Vec::new(),
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes,
        health: radiopost_postoffice::serve::HealthSettings::default(),
        mail_server: true,
        compress: true,
    }
}

fn office(dir: &Path, s: &Settings, key: u8) -> Running {
    let files = Files::new(dir);
    files
        .write("key.hex", &format!("{key:02x}").repeat(32))
        .expect("written");
    files
        .write("config.json", &serde_json::to_string(s).expect("JSON"))
        .expect("written");
    Running::load(dir, serve::system_draw()).expect("loaded")
}

fn known(domain: &str, api: &str, key: u8) -> Json {
    let public = SigningKey::from_bytes(&[key; 32])
        .verifying_key()
        .to_bytes();
    json!({"domain": domain, "api": api,
           "keys": [{"public": base64url::encode(&public), "not_before": 0, "not_after": u64::MAX}]})
}

fn call(r: &Running, method: &str, path: &str, token: Option<&str>, body: &Json) -> (u16, Json) {
    let bytes = if body.is_null() {
        Vec::new()
    } else {
        body.to_string().into_bytes()
    };
    let (status, _, text) = r.api(method, &format!("/rp/v1{path}"), token, &bytes);
    (
        status,
        serde_json::from_str(&text).unwrap_or(Json::String(text)),
    )
}

fn admin(r: &Running, method: &str, path: &str, body: &Json) -> (u16, Json) {
    let (status, text) = r.admin(method, path, body.to_string().as_bytes());
    (status, serde_json::from_str(&text).expect("JSON"))
}

fn enroll(r: &Running, base: &str, address: &str, device: &SigningKey) -> String {
    let (_, made) = admin(
        r,
        "POST",
        "/code",
        &json!({"address": address, "operator": "N0CALL"}),
    );
    let code = made["code"].as_str().expect("a code");
    let signed = format!("{code}{base}");
    let body = json!({"address": address, "operator": "N0CALL", "code": code,
        "device": base64url::encode(&device.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_ENROLL, signed.as_bytes(), device))});
    let (status, answer) = call(r, "POST", "/enroll", None, &body);
    assert_eq!(status, 200, "{answer}");
    answer["credential"]
        .as_str()
        .expect("a credential")
        .to_owned()
}

/// Logs in at `r` (whose base URL is `base`): the token, or the refusal.
fn login(r: &Running, base: &str, credential: &str, device: &SigningKey) -> Result<String, String> {
    let (_, c) = call(r, "POST", "/auth/challenge", None, &Json::Null);
    let nonce = c["nonce"].as_str().expect("a nonce").to_owned();
    let mut signed = base64url::decode(&nonce).expect("base64url");
    signed.extend_from_slice(base.as_bytes());
    let body = json!({"credential": credential, "nonce": nonce,
        "signature": base64url::encode(&crypto::sign(context::API_LOGIN, &signed, device))});
    let (status, answer) = call(r, "POST", "/auth/token", None, &body);
    if status == 200 {
        Ok(answer["token"].as_str().expect("a token").to_owned())
    } else {
        Err(format!(
            "{status} {}",
            answer["name"].as_str().unwrap_or("?")
        ))
    }
}

/// A Stalwart stand-in: each account's messages as `(account id, email id, Message-ID,
/// received, raw)`.
#[derive(Default)]
struct Stand {
    emails: Vec<(String, String, String, u64, Vec<u8>)>,
}

const ACCOUNTS: [(&str, &str); 4] = [
    ("a", "ana@home.example"),
    ("b", "bob@home.example"),
    ("c", "cid@home.example"),
    ("d", "dan@home.example"),
];

fn put(stand: &Arc<Mutex<Stand>>, account: &str, id: &str, at: u64) -> Vec<u8> {
    let raw = format!(
        "From: net@elsewhere.example\r\nSubject: Net tonight {id}\r\nMessage-ID: <{id}>\r\n\r\n\
         Meet on 3.590 MHz at 8 pm, {id}."
    )
    .into_bytes();
    let mut m = stand.lock().expect("the stand-in");
    let n = m.emails.len();
    m.emails
        .push((account.into(), format!("E{n}"), id.into(), at, raw.clone()));
    raw
}

fn stalwart(stand: Arc<Mutex<Stand>>) -> MailboxSettings {
    let server = tiny_http::Server::http("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", server.server_addr());
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut body = Vec::new();
            let _ = std::io::Read::read_to_end(request.as_reader(), &mut body);
            let path = request.url().to_owned();
            let m = stand.lock().expect("the stand-in");
            let reply: Vec<u8> = if path == "/jmap/session" {
                json!({"downloadUrl": "https://mail.public.example/jmap/download/{accountId}/{blobId}/{name}?accept={type}"})
                    .to_string()
                    .into_bytes()
            } else if let Some(rest) = path.strip_prefix("/jmap/download/") {
                let blob = rest.split('/').nth(1).unwrap_or_default();
                m.emails
                    .iter()
                    .find(|e| e.1 == blob)
                    .map(|e| e.4.clone())
                    .unwrap_or_default()
            } else {
                let asked: Json = serde_json::from_slice(&body).unwrap_or(Json::Null);
                let mut answers = Vec::new();
                let mut ids: Vec<String> = Vec::new();
                for c in asked["methodCalls"].as_array().cloned().unwrap_or_default() {
                    let account = c[1]["accountId"].as_str().unwrap_or("").to_owned();
                    match c[0].as_str().unwrap_or("") {
                        "x:Account/get" => {
                            let list: Vec<Json> = ACCOUNTS
                                .iter()
                                .map(|(id, a)| json!({"id": id, "emailAddress": a}))
                                .collect();
                            answers.push(json!(["x:Account/get", {"list": list}, c[2]]));
                        }
                        "Email/query" => {
                            let after = c[1]["filter"]["after"]
                                .as_str()
                                .and_then(radiopost_postoffice::recent::seconds_of);
                            let mut found: Vec<_> = m
                                .emails
                                .iter()
                                .filter(|e| e.0 == account && after.is_none_or(|t| e.3 > t))
                                .collect();
                            found.sort_by_key(|e| e.3);
                            ids = found.iter().map(|e| e.1.clone()).collect();
                            answers.push(json!(["Email/query", {"ids": ids}, c[2]]));
                        }
                        "Email/get" => {
                            let list: Vec<Json> = ids
                                .iter()
                                .filter_map(|id| m.emails.iter().find(|e| &e.1 == id))
                                .map(|e| {
                                    json!({"id": e.1, "messageId": [e.2],
                                           "receivedAt": radiopost_postoffice::mail::iso(e.3),
                                           "blobId": e.1, "size": e.4.len()})
                                })
                                .collect();
                            answers.push(json!(["Email/get", {"list": list}, c[2]]));
                        }
                        // making mailboxes at enrollment: not this story's
                        other => answers.push(json!([other, {"list": [], "created": {}}, c[2]])),
                    }
                }
                json!({"methodResponses": answers}).to_string().into_bytes()
            };
            drop(m);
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

/// Every file under `dir`, read whole.
fn every_file(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(every_file(&path));
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push((path, bytes));
        }
    }
    out
}

fn held(r: &Running, token: &str) -> (u16, Json) {
    call(r, "GET", "/held-copies/held", Some(token), &Json::Null)
}

fn opened(answer: &Json, device: &SigningKey) -> Vec<Vec<u8>> {
    answer["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|m| {
            let sealed = base64url::decode(m["sealed"].as_str().expect("sealed")).expect("b64");
            open_as_device(&sealed, device).expect("opens on the account's device")
        })
        .collect()
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn a_holding_post_office_keeps_sealed_copies_for_the_users_who_opt_in() {
    let now = serve::now();
    let stand = Arc::new(Mutex::new(Stand::default()));
    let mut sent: BTreeMap<&str, Vec<Vec<u8>>> = BTreeMap::new();
    put(&stand, "a", "old.ana@elsewhere.example", now - 8 * DAY); // past seven days
    sent.entry("a")
        .or_default()
        .push(put(&stand, "a", "1.ana@elsewhere.example", now - 3 * DAY));
    sent.entry("a")
        .or_default()
        .push(put(&stand, "a", "2.ana@elsewhere.example", now - DAY));
    sent.entry("b")
        .or_default()
        .push(put(&stand, "b", "1.bob@elsewhere.example", now - DAY));
    put(&stand, "c", "1.cid@elsewhere.example", now - DAY);
    put(&stand, "d", "1.dan@elsewhere.example", now - DAY);

    // the home post office, served over HTTP, knowing the holder by a typed key
    let home_dir = scratch("home");
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let home_api = format!("http://{}/rp/v1", listener.local_addr().expect("addr"));
    let home = Arc::new(office(
        &home_dir,
        &settings(
            "home.example",
            HOME,
            vec![known("hold.example", HOLD, 0x51)],
            stalwart(stand.clone()),
        ),
        0x41,
    ));
    serve::serve_on(home.clone(), listener, "127.0.0.1:0").expect("serving");

    // the holding post office knows the home one, and another post office
    let hold_dir = scratch("hold");
    let hold = office(
        &hold_dir,
        &settings(
            "hold.example",
            HOLD,
            vec![
                known("home.example", &home_api, 0x41),
                known("other.example", OTHER, 0x61),
            ],
            MailboxSettings::default(),
        ),
        0x51,
    );
    let other_dir = scratch("other");
    let other = office(
        &other_dir,
        &settings(
            "other.example",
            OTHER,
            Vec::new(),
            MailboxSettings::default(),
        ),
        0x61,
    );

    let ana = SigningKey::from_bytes(&[1; 32]);
    let ana_phone = SigningKey::from_bytes(&[2; 32]);
    let bob = SigningKey::from_bytes(&[3; 32]);
    let cid = SigningKey::from_bytes(&[4; 32]);
    let dan = SigningKey::from_bytes(&[5; 32]);
    let eve = SigningKey::from_bytes(&[6; 32]);
    let ana_c = enroll(&home, HOME, "ana@home.example", &ana);
    let ana_phone_c = enroll(&home, HOME, "ana@home.example", &ana_phone);
    let bob_c = enroll(&home, HOME, "bob@home.example", &bob);
    let cid_c = enroll(&home, HOME, "cid@home.example", &cid);
    let dan_c = enroll(&home, HOME, "dan@home.example", &dan);
    let eve_c = enroll(&other, OTHER, "eve@other.example", &eve);

    // no holder yet: a user is told so
    let ana_home = login(&home, HOME, &ana_c, &ana).expect("ana at home");
    let (status, state) = call(&home, "GET", "/held-copies", Some(&ana_home), &Json::Null);
    assert_eq!(status, 200, "{state}");
    assert_eq!(state["state"], "unavailable");

    // the home operator names the holder; ana, bob and dan opt in, cid does not
    let (status, h) = admin(
        &home,
        "POST",
        "/held-copies",
        &json!({"holder": "hold.example"}),
    );
    assert_eq!(status, 200, "{h}");
    assert_eq!(h["holder_known"], true);
    for (credential, device) in [(&ana_c, &ana), (&bob_c, &bob), (&dan_c, &dan)] {
        let token = login(&home, HOME, credential, device).expect("login at home");
        let (status, state) = call(
            &home,
            "PUT",
            "/held-copies",
            Some(&token),
            &json!({"on": true}),
        );
        assert_eq!(status, 200, "{state}");
        assert_eq!(state["state"], "waiting");
        assert_eq!(state["holder"], "hold.example");
        assert_eq!(state["holder_api"], HOLD);
    }

    // the holder takes 100 MB in all: room for two accounts
    let (status, h) = admin(
        &hold,
        "POST",
        "/holding",
        &json!({"add": "home.example", "total_mb": 100}),
    );
    assert_eq!(status, 200, "{h}");
    let (status, said) = admin(&hold, "POST", "/holding", &json!({"fetch": "home.example"}));
    assert_eq!(status, 200, "{said}");

    // C1: only the accounts that opted in, in the room there is, are held
    let files = every_file(&hold_dir.join("held").join("home.example"));
    let names: Vec<String> = files
        .iter()
        .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.contains(&"ana@home.example.json".to_owned()));
    assert!(names.contains(&"bob@home.example.json".to_owned()));

    // C2: past the holder's total, a user who opted in is refused, and told why
    let dan_home = login(&home, HOME, &dan_c, &dan).expect("dan at home");
    let (_, state) = call(&home, "GET", "/held-copies", Some(&dan_home), &Json::Null);
    assert_eq!(state["state"], "refused", "{state}");
    let (_, state) = call(&home, "GET", "/held-copies", Some(&ana_home), &Json::Null);
    assert_eq!(state["state"], "on", "{state}");
    let cid_home = login(&home, HOME, &cid_c, &cid).expect("cid at home");
    let (_, state) = call(&home, "GET", "/held-copies", Some(&cid_home), &Json::Null);
    assert_eq!(state["state"], "off", "{state}");

    // C3: the holder's files hold no word of the mail, and nothing it holds opens it
    for (path, bytes) in every_file(&hold_dir) {
        for word in ["Net tonight", "3.590", "elsewhere.example", "Meet on"] {
            assert!(
                !bytes.windows(word.len()).any(|w| w == word.as_bytes()),
                "{} holds {word}",
                path.display()
            );
        }
    }
    let ana_list = hold_dir.join("held/home.example/ana@home.example.json");
    let ana_list: Json =
        serde_json::from_slice(&std::fs::read(ana_list).expect("read")).expect("JSON");
    let hold_key = SigningKey::from_bytes(&[0x51; 32]);
    for copy in ana_list.as_array().expect("copies") {
        let sealed = base64url::decode(copy["sealed"].as_str().expect("sealed")).expect("b64");
        assert!(
            sealed.starts_with(radiopost_api::sealing::DEVICES_MAGIC),
            "not sealed"
        );
        for word in ["Net tonight", "3.590", "Meet on"] {
            assert!(
                !sealed.windows(word.len()).any(|w| w == word.as_bytes()),
                "{word}"
            );
        }
        assert!(open_as_device(&sealed, &hold_key).is_err());
    }

    // C2 and C4: ana, at the holder, with her own credential: the last seven days, byte for
    // byte, on either of her devices; the eight-day-old message is not there
    let ana_hold = login(&hold, HOLD, &ana_c, &ana).expect("ana logs in at the holder");
    let (status, answer) = held(&hold, &ana_hold);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(opened(&answer, &ana), sent["a"]);
    assert_eq!(opened(&answer, &ana_phone), sent["a"]);
    assert_eq!(answer["home"], "home.example");

    // a second round adds only what is new
    let newer = put(&stand, "a", "3.ana@elsewhere.example", now);
    admin(&hold, "POST", "/holding", &json!({"fetch": "home.example"}));
    let (_, answer) = held(&hold, &ana_hold);
    let mut expected = sent["a"].clone();
    expected.push(newer);
    assert_eq!(opened(&answer, &ana), expected);

    // C5: bob gets his own copies and not ana's; cid, not held, gets nothing; eve, of a post
    // office the holder knows but holds nothing for, gets nothing; a request signed by another
    // post office's key is refused at the home post office
    let bob_hold = login(&hold, HOLD, &bob_c, &bob).expect("bob");
    let (status, answer) = held(&hold, &bob_hold);
    assert_eq!(status, 200);
    assert_eq!(opened(&answer, &bob), sent["b"]);
    let cid_hold = login(&hold, HOLD, &cid_c, &cid).expect("cid");
    assert_eq!(held(&hold, &cid_hold).0, 404);
    let eve_hold = login(&hold, HOLD, &eve_c, &eve).expect("eve");
    assert_eq!(held(&hold, &eve_hold).0, 404);
    assert_eq!(held(&hold, "not-a-token").0, 401);
    let text = radiopost_postoffice::held_copies::request_text(
        "hold.example",
        "home.example",
        now,
        &BTreeMap::new(),
        10,
    );
    let forged = crypto::sign(
        context::HELD_COPIES,
        text.as_bytes(),
        &SigningKey::from_bytes(&[0x61; 32]),
    );
    let (status, answer) = call(
        &home,
        "POST",
        "/held-copies/fetch",
        None,
        &json!({"request": text, "signature": base64url::encode(&forged)}),
    );
    assert_eq!(status, 403, "{answer}");

    // C5: ana's phone revoked at home: at the next round the holder serves it nothing, though
    // its credential still logs in there until the holder reads the revocation list
    let ana_phone_hold = login(&hold, HOLD, &ana_phone_c, &ana_phone).expect("the phone");
    assert_eq!(held(&hold, &ana_phone_hold).0, 200);
    admin(
        &home,
        "POST",
        "/revoke",
        &json!({"device": base64url::encode(&ana_phone.verifying_key().to_bytes())}),
    );
    admin(&hold, "POST", "/holding", &json!({"fetch": "home.example"}));
    assert_eq!(held(&hold, &ana_phone_hold).0, 404);
    assert_eq!(held(&hold, &ana_hold).0, 200);

    // C7: bob opts out: his copies go at the next round, and dan takes his room
    let bob_home = login(&home, HOME, &bob_c, &bob).expect("bob at home");
    call(
        &home,
        "PUT",
        "/held-copies",
        Some(&bob_home),
        &json!({"on": false}),
    );
    admin(&hold, "POST", "/holding", &json!({"fetch": "home.example"}));
    assert_eq!(held(&hold, &bob_hold).0, 404);
    assert!(
        !hold_dir
            .join("held/home.example/bob@home.example.json")
            .exists()
    );
    let (_, state) = call(&home, "GET", "/held-copies", Some(&dan_home), &Json::Null);
    assert_eq!(state["state"], "on", "{state}");

    // C7: the home operator ends it: every copy goes at the next round
    admin(&home, "POST", "/held-copies", &json!({"holder": null}));
    let (status, said) = admin(&hold, "POST", "/holding", &json!({"fetch": "home.example"}));
    assert_eq!(status, 400, "{said}");
    assert!(
        said["error"]
            .as_str()
            .is_some_and(|e| e.contains("deleted")),
        "{said}"
    );
    let left = every_file(&hold_dir.join("held").join("home.example"));
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(held(&hold, &ana_hold).0, 404);

    // C7: and the holding operator can end it too
    admin(
        &home,
        "POST",
        "/held-copies",
        &json!({"holder": "hold.example"}),
    );
    admin(&hold, "POST", "/holding", &json!({"fetch": "home.example"}));
    assert_eq!(held(&hold, &ana_hold).0, 200);
    let (status, _) = admin(
        &hold,
        "POST",
        "/holding",
        &json!({"remove": "home.example"}),
    );
    assert_eq!(status, 200);
    assert!(!hold_dir.join("held").join("home.example").exists());
    assert_eq!(held(&hold, &ana_hold).0, 404);

    for d in [home_dir, hold_dir, other_dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}
