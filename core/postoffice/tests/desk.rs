// SPDX-License-Identifier: MIT OR Apache-2.0
//! The operator's desk over HTTP: the operator enrolls and logs in, opens applications from the
//! client, an applicant applies and is approved, collects the credential and logs in; the desk
//! refuses everyone else; and the applications and their opening survive a restart.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::sync::Arc;

use ed25519_dalek::SigningKey;
use radiopost::base64url;
use radiopost::crypto::{self, context};
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::{Value as Json, json};

const BASE: &str = "https://po.test.example/rp/v1";

fn http(
    at: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Json>,
) -> (u16, Json) {
    let mut s = TcpStream::connect(at).expect("the post office");
    let text = body.map(Json::to_string).unwrap_or_default();
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {at}\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
    .expect("sent");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("an answer");
    let status = answer
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .expect("a status");
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    (status, serde_json::from_str(body).unwrap_or(Json::Null))
}

fn settings() -> Settings {
    Settings {
        domains: vec!["test.example".into()],
        base_url: BASE.into(),
        listen: "127.0.0.1:0".into(),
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
    }
}

fn start(dir: &std::path::Path) -> (String, String) {
    let running = Arc::new(Running::load(dir, serve::system_draw()).expect("loaded"));
    serve::serve(running, "127.0.0.1:0", "127.0.0.1:0").expect("serving")
}

fn login(api: &str, credential: &str, device: &SigningKey) -> Json {
    let (_, c) = http(api, "POST", "/rp/v1/auth/challenge", None, None);
    let nonce = c["nonce"].as_str().expect("a nonce").to_owned();
    let mut signed = base64url::decode(&nonce).expect("base64url");
    signed.extend_from_slice(BASE.as_bytes());
    let body = json!({"credential": credential, "nonce": nonce,
        "signature": base64url::encode(&crypto::sign(context::API_LOGIN, &signed, device))});
    let (status, answer) = http(api, "POST", "/rp/v1/auth/token", None, Some(&body));
    assert_eq!(status, 200, "{answer}");
    answer
}

fn application(device: &SigningKey) -> Json {
    let signed = format!("jose@test.example\nN5CALL\n{BASE}");
    json!({"address": "jose@test.example", "operator": "N5CALL", "name": "José Pérez",
           "contact": "jose@example.net",
           "device": base64url::encode(&device.verifying_key().to_bytes()),
           "signature": base64url::encode(&crypto::sign(context::API_APPLY, signed.as_bytes(), device))})
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn the_operator_runs_applications_from_the_client() {
    let dir = std::env::temp_dir().join(format!("radiopost-desk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let files = Files::new(&dir);
    files.write("key.hex", &"07".repeat(32)).expect("written");
    files
        .write(
            "config.json",
            &serde_json::to_string(&settings()).expect("JSON"),
        )
        .expect("written");
    // the service asks for the night's backup of the mailboxes by itself when it starts within
    // `backups::MAIL_HOURS_UTC` (a CI run at 11:10 UTC once found it among the jobs below)
    let nightly =
        radiopost_postoffice::backups::MAIL_HOURS_UTC.contains(&(serve::now() % 86_400 / 3600));
    let (api, admin) = start(&dir);

    // the operator's laptop enrolls with a code made on the server, and logs in
    let (_, made) = http(
        &admin,
        "POST",
        "/code",
        None,
        Some(&json!({"address": "kk4oda@test.example", "operator": "KK4ODA"})),
    );
    let code = made["code"].as_str().expect("a code").to_owned();
    let laptop = SigningKey::from_bytes(&[3; 32]);
    let signed = format!("{code}{BASE}");
    let enroll = json!({"address": "kk4oda@test.example", "operator": "KK4ODA", "code": code,
        "device": base64url::encode(&laptop.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_ENROLL, signed.as_bytes(), &laptop))});
    let (status, enrolled) = http(&api, "POST", "/rp/v1/enroll", None, Some(&enroll));
    assert_eq!(status, 200, "{enrolled}");
    let op_credential = enrolled["credential"]
        .as_str()
        .expect("a credential")
        .to_owned();
    let op = login(&api, &op_credential, &laptop);
    assert_eq!(op["office"], json!(true));
    let op = op["token"].as_str().expect("a token").to_owned();

    // applications are closed until the operator opens them from the client
    let jose = SigningKey::from_bytes(&[5; 32]);
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/applications",
        None,
        Some(&application(&jose)),
    );
    assert_eq!(status, 403);
    let (status, s) = http(
        &api,
        "PUT",
        "/rp/v1/office/settings",
        Some(&op),
        Some(&json!({"applications": "open"})),
    );
    assert_eq!((status, s["applications"].as_str()), (200, Some("open")));
    let (status, applied) = http(
        &api,
        "POST",
        "/rp/v1/applications",
        None,
        Some(&application(&jose)),
    );
    assert_eq!(status, 202, "{applied}");
    let id = applied["application"].as_str().expect("an ID").to_owned();

    // the status carries RP-5 §7.2's members and the service's own
    let (status, s) = http(&api, "GET", "/rp/v1/office/status", Some(&op), None);
    assert_eq!(status, 200);
    assert_eq!(s["applications"], json!(1));
    assert_eq!(s["applications_open"], json!(true));
    assert_eq!(s["operators"], json!(["KK4ODA"]));
    assert_eq!(s["version"], json!(env!("CARGO_PKG_VERSION")));

    // approved from the client; the applicant collects the credential and logs in
    let (status, entry) = http(
        &api,
        "POST",
        &format!("/rp/v1/office/applications/{id}"),
        Some(&op),
        Some(&json!({"decision": "approve"})),
    );
    assert_eq!(
        (status, entry["status"].as_str()),
        (200, Some("approved")),
        "{entry}"
    );
    let (_, got) = http(
        &api,
        "GET",
        &format!("/rp/v1/applications/{id}"),
        None,
        None,
    );
    let credential = got["credential"].as_str().expect("a credential").to_owned();
    let jose_login = login(&api, &credential, &jose);
    assert_eq!(jose_login.get("office"), None);
    let jose_token = jose_login["token"].as_str().expect("a token").to_owned();

    // the desk answers its operators only
    for path in [
        "/rp/v1/office/outgoing",
        "/rp/v1/office/settings",
        "/rp/v1/office/status",
    ] {
        assert_eq!(
            http(&api, "GET", path, Some(&jose_token), None).0,
            403,
            "{path}"
        );
        assert_eq!(http(&api, "GET", path, None, None).0, 401, "{path}");
    }
    let (status, named) = http(
        &api,
        "POST",
        "/rp/v1/office/name",
        Some(&op),
        Some(&json!({"address": "jose@test.example", "name": "José"})),
    );
    assert_eq!((status, named["name"].as_str()), (200, Some("José")));
    let (status, accounts) = http(&api, "GET", "/rp/v1/office/accounts", Some(&op), None);
    assert_eq!(status, 200);
    let jose_account = accounts["accounts"]
        .as_array()
        .expect("accounts")
        .iter()
        .find(|a| a["address"] == "jose@test.example")
        .expect("José's account")
        .clone();
    assert_eq!(jose_account["name"], json!("José"));
    assert_eq!(jose_account["credentials"][0]["operator"], json!("N5CALL"));

    // with the FCC copy on, a new application is looked up as it arrives
    let mut copy = Vec::new();
    let rec = |kind: &str, width: usize, fields: &[(usize, &str)]| {
        let mut f = vec![String::new(); width];
        f[0] = kind.to_owned();
        for (i, v) in fields {
            f[*i] = (*v).to_owned();
        }
        f.join("|") + "\n"
    };
    // Lena's licence, and a club's whose trustee she is
    let hd = |usi: &str, call: &str| {
        rec(
            "HD",
            59,
            &[
                (1, usi),
                (4, call),
                (5, "A"),
                (7, "01/02/2024"),
                (8, "01/02/2034"),
            ],
        )
    };
    radiopost_postoffice::licences::build(
        (hd("7", "N6CALL") + &hd("8", "W5CLB")).as_bytes(),
        (rec(
            "EN",
            30,
            &[
                (1, "7"),
                (4, "N6CALL"),
                (8, "LENA"),
                (10, "ORTIZ"),
                (15, "1 OAK ST"),
                (16, "MACON"),
                (17, "GA"),
                (18, "31201"),
            ],
        ) + &rec(
            "EN",
            30,
            &[
                (1, "8"),
                (4, "W5CLB"),
                (7, "OAK STREET RADIO CLUB"),
                (15, "1 OAK ST"),
                (16, "MACON"),
                (17, "GA"),
                (18, "31201"),
            ],
        ))
            .as_bytes(),
        (rec("AM", 18, &[(1, "7"), (4, "N6CALL"), (5, "G")])
            + &rec("AM", 18, &[(1, "8"), (4, "W5CLB"), (8, "N6CALL")]))
            .as_bytes(),
        &mut copy,
    )
    .expect("a copy");
    std::fs::create_dir_all(dir.join("licences")).expect("a directory");
    std::fs::write(dir.join("licences/fcc.tsv"), copy).expect("written");
    let (status, s) = http(
        &api,
        "PUT",
        "/rp/v1/office/settings",
        Some(&op),
        Some(&json!({"fcc": true})),
    );
    assert_eq!((status, s["fcc"]["on"].as_bool()), (200, Some(true)), "{s}");
    let lena = SigningKey::from_bytes(&[6; 32]);
    let signed = format!("lena@test.example\nN6CALL\n{BASE}");
    let body = json!({"address": "lena@test.example", "operator": "N6CALL", "name": "Lena Ortiz",
        "contact": "lena.ortiz@hampost.org",
        "device": base64url::encode(&lena.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_APPLY, signed.as_bytes(), &lena))});
    let (status, applied) = http(&api, "POST", "/rp/v1/applications", None, Some(&body));
    assert_eq!(status, 202, "{applied}");
    let mut evidence = Json::Null;
    for _ in 0..50 {
        let (_, list) = http(&api, "GET", "/rp/v1/office/applications", Some(&op), None);
        evidence = list["applications"][1]["evidence"].clone();
        if !evidence.is_null() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(evidence["verdict"], "good", "{evidence}");
    assert_eq!(
        evidence["mail_to"],
        json!(["LENA ORTIZ", "1 OAK ST", "MACON, GA 31201"])
    );
    let (_, found) = http(
        &api,
        "GET",
        "/rp/v1/office/lookup/N0CALL?name=No+Body",
        Some(&op),
        None,
    );
    assert_eq!(found["verdict"], "bad", "{found}");
    // a club callsign: its trustee is looked up too, and a stranger told from her
    let club = |name: &str| {
        http(
            &api,
            "GET",
            &format!("/rp/v1/office/lookup/W5CLB?name={name}"),
            Some(&op),
            None,
        )
        .1
    };
    let trustee = club("Lena+Ortiz");
    assert_eq!(trustee["verdict"], "warn", "{trustee}");
    assert!(
        trustee["lines"].to_string().contains("Trustee: N6CALL"),
        "{trustee}"
    );
    let stranger = club("Probe+Name");
    assert_eq!(stranger["verdict"], "bad", "{stranger}");
    assert!(
        stranger["flags"].to_string().contains("neither the club"),
        "{stranger}"
    );
    // an application with an address no reply can reach: said, beside the licence
    let probe = SigningKey::from_bytes(&[7; 32]);
    let signed = format!("probe@test.example\nN6CALL\n{BASE}");
    let body = json!({"address": "probe@test.example", "operator": "N6CALL", "name": "Lena Ortiz",
        "contact": "probe@example.com",
        "device": base64url::encode(&probe.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_APPLY, signed.as_bytes(), &probe))});
    let (status, applied) = http(&api, "POST", "/rp/v1/applications", None, Some(&body));
    assert_eq!(status, 202, "{applied}");
    let mut evidence = Json::Null;
    for _ in 0..50 {
        let (_, list) = http(&api, "GET", "/rp/v1/office/applications", Some(&op), None);
        evidence = list["applications"][2]["evidence"].clone();
        if !evidence.is_null() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(evidence["verdict"], "bad", "{evidence}");
    assert!(
        evidence["flags"]
            .to_string()
            .contains("probe@example.com is at a domain reserved"),
        "{evidence}"
    );
    assert_eq!(
        http(
            &api,
            "GET",
            "/rp/v1/office/lookup/N6CALL",
            Some(&jose_token),
            None
        )
        .0,
        403
    );

    // a job asked for waits for the runner, which says how it went
    let (status, jobs) = http(&api, "POST", "/rp/v1/office/jobs/disk", Some(&op), None);
    assert_eq!(status, 200, "{jobs}");
    let disk = |j: &Json| {
        j["jobs"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["name"] == "disk").cloned())
            .expect("the disk job")
    };
    assert_eq!(disk(&jobs)["asked"], json!(true));
    assert_eq!(
        http(&api, "POST", "/rp/v1/office/jobs/rm", Some(&op), None).0,
        404
    );
    assert_eq!(
        http(
            &api,
            "POST",
            "/rp/v1/office/jobs/disk",
            Some(&jose_token),
            None
        )
        .0,
        403
    );
    let exe = std::path::Path::new("/usr/local/bin/radiopost-po");
    let table = radiopost_postoffice::jobs::table(&dir, exe);
    let said = radiopost_postoffice::jobs::run_pending(&dir, &table, serve::now);
    // with no mail server here, the nightly backup fails when the clock asked for it
    let mut expected = vec!["disk: done"];
    if nightly {
        expected.push("mail-backup: failed");
    }
    assert_eq!(said, expected);
    let (_, jobs) = http(&api, "GET", "/rp/v1/office/jobs", Some(&op), None);
    assert_eq!(disk(&jobs)["last"]["by"], json!("KK4ODA"));

    // a standby is added at the desk, its token shown once, and an update asked for there goes
    // to it at its next check-in, by its token alone
    let public = "11".repeat(32);
    let (status, added) = http(
        &api,
        "POST",
        "/rp/v1/office/standby",
        Some(&op),
        Some(&json!({"add": "po2", "public": public, "addresses": ["192.0.2.7"]})),
    );
    assert_eq!(status, 200, "{added}");
    let standby_token = added["token"].as_str().expect("the token, once").to_owned();
    assert_eq!(added["standby"][0]["name"], "po2");
    assert!(
        added["primary"]
            .as_str()
            .is_some_and(|p| p.ends_with("/rp/v1")),
        "{added}"
    );
    let (_, listed) = http(&api, "GET", "/rp/v1/office/standby", Some(&op), None);
    assert!(
        listed["token"].is_null(),
        "the token is shown once: {listed}"
    );
    let ask = |job: &str, token: &str| {
        http(
            &api,
            "POST",
            "/rp/v1/office/standby",
            Some(token),
            Some(&json!({"standby": "po2", "job": job})),
        )
    };
    assert_eq!(ask("update", &jose_token).0, 403, "an operator's alone");
    assert_eq!(ask("restart-mail", &op).0, 400, "a standby has no such job");
    let (status, asked) = ask("update", &op);
    assert_eq!(status, 200, "{asked}");
    assert_eq!(
        asked["standby"][0]["jobs"]["jobs"][0]["asked"]["by"],
        "KK4ODA"
    );
    let check_in = |token: Option<&str>| {
        http(
            &api,
            "POST",
            "/rp/v1/standby/jobs",
            token,
            Some(&json!({"version": "0.0.1"})),
        )
    };
    assert_eq!(
        check_in(Some(&op)).0,
        401,
        "an operator's token is no standby's"
    );
    let (status, sent) = check_in(Some(&standby_token));
    assert_eq!(status, 200, "{sent}");
    assert_eq!(sent["jobs"][0]["job"], "update");
    let (_, listed) = http(&api, "GET", "/rp/v1/office/standby", Some(&op), None);
    let po2 = &listed["standby"][0]["jobs"];
    assert_eq!(po2["version"], "0.0.1");
    assert!(po2["jobs"][0]["sent"]["sent_at"].is_u64(), "{po2}");
    let (_, removed) = http(
        &api,
        "POST",
        "/rp/v1/office/standby",
        Some(&op),
        Some(&json!({"remove": "po2"})),
    );
    assert_eq!(removed["standby"], json!([]));

    // the DKIM keys are rotated through Stalwart, which this post office cannot reach: said
    let (status, dkim) = http(&api, "GET", "/rp/v1/office/dkim", Some(&op), None);
    assert_eq!(status, 400, "{dkim}");
    assert!(
        dkim["title"]
            .as_str()
            .is_some_and(|t| t.contains("set mailboxes to Stalwart")),
        "{dkim}"
    );
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/office/dkim",
        None,
        Some(&json!({"step": "start"})),
    );
    assert_eq!(status, 401, "only an operator");

    // nothing has left the server yet
    let (_, listed) = http(&api, "GET", "/rp/v1/office/backups", Some(&op), None);
    assert_eq!(listed["downloaded"], Json::Null, "{listed}");
    assert_eq!(listed["mail"], json!([]), "{listed}");

    // the jobs runner backed the mailboxes up last night (a stand-in archive here)
    let mail = dir.join("backups/mail");
    std::fs::create_dir_all(&mail).expect("a directory");
    std::fs::write(mail.join("stalwart-2026-11-13.tar.gz"), b"the mailboxes").expect("written");

    // a backup sealed with the operator's passphrase, which opens with it alone
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/office/backup",
        Some(&op),
        Some(&json!({"passphrase": "short"})),
    );
    assert_eq!(status, 400);
    let (status, sealed) = http(
        &api,
        "POST",
        "/rp/v1/office/backup",
        Some(&op),
        Some(&json!({"passphrase": "a passphrase long enough"})),
    );
    assert_eq!(status, 200);
    let data = base64url::decode(sealed["data"].as_str().expect("data")).expect("base64url");
    assert!(radiopost_postoffice::backups::open(&data, Some("another passphrase")).is_err());
    let zip = radiopost_postoffice::backups::open(&data, Some("a passphrase long enough"))
        .expect("opened");
    let to = dir.join("restored");
    let written = radiopost_postoffice::backups::restore(&zip, &to, false).expect("restored");
    assert!(written.contains(&"key.hex".to_owned()) && written.contains(&"state.json".to_owned()));
    assert_eq!(
        std::fs::read(to.join("key.hex")).expect("read"),
        std::fs::read(dir.join("key.hex")).expect("read")
    );
    // it carries the mailboxes, and the download is written down
    assert_eq!(sealed["mail"], "stalwart-2026-11-13.tar.gz");
    let mut opened = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("a zip");
    let mut carried = Vec::new();
    std::io::Read::read_to_end(
        &mut opened
            .by_name("mail/stalwart-2026-11-13.tar.gz")
            .expect("the mailboxes"),
        &mut carried,
    )
    .expect("read");
    assert_eq!(carried, b"the mailboxes");
    let (_, listed) = http(&api, "GET", "/rp/v1/office/backups", Some(&op), None);
    assert_eq!(listed["mail"][0]["name"], "stalwart-2026-11-13.tar.gz");
    assert_eq!(listed["downloaded"]["by"], "KK4ODA");
    assert_eq!(listed["downloaded"]["mail"], "stalwart-2026-11-13.tar.gz");
    // which Health reads: green until a week has passed (`health::offsite_line`)
    let off = radiopost_postoffice::health::offsite_line(
        &radiopost_postoffice::backups::offsite(&dir, serve::now()),
        serve::now(),
    );
    assert_eq!(
        off.text,
        "backups off the server: last downloaded today, by KK4ODA, with the mailboxes"
    );

    // the operator's computer fetches backups by itself: it registers its public key once,
    // and each backup comes sealed to it, with nothing secret on the server
    let shack = radiopost_api::sealing::KeyPair::generate().expect("a key pair");
    let other = radiopost_api::sealing::KeyPair::generate().expect("a key pair");
    let public = radiopost::cbor::hex(&shack.public());
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/office/backup-keys",
        Some(&op),
        Some(&json!({"public": "abcd", "label": "shack-pc"})),
    );
    assert_eq!(status, 400, "not a key");
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/office/backup-keys",
        Some(&jose_token),
        Some(&json!({"public": public, "label": "shack-pc"})),
    );
    assert_eq!(status, 403, "only an operator");
    let (status, added) = http(
        &api,
        "POST",
        "/rp/v1/office/backup-keys",
        Some(&op),
        Some(&json!({"public": public, "label": "shack-pc"})),
    );
    assert_eq!(status, 200, "{added}");
    assert_eq!(added["id"], shack.id().as_str());
    assert_eq!(added["keys"][0]["label"], "shack-pc");
    assert_eq!(added["keys"][0]["added_by"], "KK4ODA");
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/office/backup",
        Some(&op),
        Some(&json!({"key": other.id()})),
    );
    assert_eq!(status, 404, "a computer never registered");
    let (status, fetched) = http(
        &api,
        "POST",
        "/rp/v1/office/backup",
        Some(&op),
        Some(&json!({"key": shack.id()})),
    );
    assert_eq!(status, 200, "{fetched}");
    assert_eq!(fetched["mail"], "stalwart-2026-11-13.tar.gz");
    let file = base64url::decode(fetched["data"].as_str().expect("data")).expect("base64url");
    assert!(
        radiopost_postoffice::backups::open(&file, Some("a passphrase long enough"))
            .expect_err("sealed to a computer, not a passphrase")
            .contains(&shack.id())
    );
    assert!(radiopost_api::sealing::open(&file, &other).is_err());
    let zip = radiopost_api::sealing::open(&file, &shack).expect("opened on its computer");
    let to = dir.join("restored-from-shack");
    let written = radiopost_postoffice::backups::restore(&zip, &to, false).expect("restored");
    assert!(written.contains(&"key.hex".to_owned()));
    let mut opened = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("a zip");
    assert!(
        opened.by_name("mail/stalwart-2026-11-13.tar.gz").is_ok(),
        "the mailboxes"
    );
    // written down for Health, and for the computer
    let (_, listed) = http(&api, "GET", "/rp/v1/office/backups", Some(&op), None);
    assert_eq!(listed["downloaded"]["to"], "shack-pc");
    assert_eq!(listed["keys"][0]["fetched_bytes"], file.len());
    let off = radiopost_postoffice::health::offsite_line(
        &radiopost_postoffice::backups::offsite(&dir, serve::now()),
        serve::now(),
    );
    assert_eq!(
        off.text,
        "backups off the server: last fetched today, by KK4ODA's computer shack-pc, with the \
         mailboxes"
    );
    // forgotten, it gets no more
    let (status, _) = http(
        &api,
        "DELETE",
        &format!("/rp/v1/office/backup-keys/{}", shack.id()),
        Some(&op),
        None,
    );
    assert_eq!(status, 200);
    let (status, _) = http(
        &api,
        "POST",
        "/rp/v1/office/backup",
        Some(&op),
        Some(&json!({"key": shack.id()})),
    );
    assert_eq!(status, 404, "forgotten");
    let (status, _) = http(
        &api,
        "DELETE",
        &format!("/rp/v1/office/backup-keys/{}", shack.id()),
        Some(&op),
        None,
    );
    assert_eq!(status, 404, "already forgotten");

    // the server's own commands see the same
    let (_, listed) = http(&admin, "GET", "/applications", None, None);
    assert_eq!(listed["applications"][0]["status"], json!("approved"));

    // a restart keeps the applications and their opening
    let (api, _) = start(&dir);
    let op = login(&api, &op_credential, &laptop)["token"]
        .as_str()
        .expect("a token")
        .to_owned();
    let (_, list) = http(&api, "GET", "/rp/v1/office/applications", Some(&op), None);
    assert_eq!(
        list["applications"][0]["address"],
        json!("jose@test.example")
    );
    let (_, s) = http(&api, "GET", "/rp/v1/office/settings", Some(&op), None);
    assert_eq!(s["applications"], json!("open"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An account made on the server and enrolled from a device: its credential, base64url.
fn enrolled(api: &str, admin: &str, address: &str, operator: &str, device: &SigningKey) -> String {
    let (_, made) = http(
        admin,
        "POST",
        "/code",
        None,
        Some(&json!({"address": address, "operator": operator})),
    );
    let code = made["code"].as_str().expect("a code").to_owned();
    let signed = format!("{code}{BASE}");
    let enroll = json!({"address": address, "operator": operator, "code": code,
        "device": base64url::encode(&device.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_ENROLL, signed.as_bytes(), device))});
    let (status, enrolled) = http(api, "POST", "/rp/v1/enroll", None, Some(&enroll));
    assert_eq!(status, 200, "{enrolled}");
    enrolled["credential"]
        .as_str()
        .expect("a credential")
        .to_owned()
}

#[test]
fn the_desk_lists_the_gateways_and_withdraws_one_registered_by_mistake() {
    let dir = std::env::temp_dir().join(format!("radiopost-desk-gw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let files = Files::new(&dir);
    files.write("key.hex", &"09".repeat(32)).expect("written");
    files
        .write(
            "config.json",
            &serde_json::to_string(&settings()).expect("JSON"),
        )
        .expect("written");
    let (api, admin) = start(&dir);
    let laptop = SigningKey::from_bytes(&[3; 32]);
    let op_credential = enrolled(&api, &admin, "kk4oda@test.example", "KK4ODA", &laptop);
    let op = login(&api, &op_credential, &laptop)["token"]
        .as_str()
        .expect("a token")
        .to_owned();

    // Shelter 3 registers N3CALL-1 under its account (RP-5 §6.4)
    let shelter = SigningKey::from_bytes(&[11; 32]);
    let shelter_credential = enrolled(&api, &admin, "shelter3@test.example", "N3CALL", &shelter);
    let user = login(&api, &shelter_credential, &shelter)["token"]
        .as_str()
        .expect("a token")
        .to_owned();
    let gateway = SigningKey::from_bytes(&[12; 32]);
    let signed = format!("N3CALL-1{BASE}");
    let body = json!({
        "record": {"callsign": "N3CALL-1", "operator": "N3CALL", "place": "Shelter 3",
                   "channels": [{"dial_hz": 7_101_000, "mode": "USB", "modem": "aether",
                                 "bandwidth_hz": 2300}],
                   "hours": "always", "internet": true},
        "device": base64url::encode(&gateway.verifying_key().to_bytes()),
        "signature": base64url::encode(&crypto::sign(context::API_GATEWAY, signed.as_bytes(), &gateway)),
    });
    let (status, issued) = http(&api, "POST", "/rp/v1/gateways", Some(&user), Some(&body));
    assert_eq!(status, 201, "{issued}");

    // the desk lists it with the account that registered it; a user who is no operator is refused
    let (status, list) = http(&api, "GET", "/rp/v1/office/gateways", Some(&op), None);
    assert_eq!(status, 200, "{list}");
    let g = &list["gateways"][0];
    assert_eq!(
        (
            g["callsign"].as_str(),
            g["address"].as_str(),
            g["operator"].as_str()
        ),
        (
            Some("N3CALL-1"),
            Some("shelter3@test.example"),
            Some("N3CALL")
        )
    );
    let serial = g["credentials"][0]["serial"].clone();
    assert_eq!(g["credentials"][0]["revoked"], json!(false));
    let (status, _) = http(&api, "GET", "/rp/v1/office/gateways", Some(&user), None);
    assert_eq!(status, 403);
    let (status, _) = http(
        &api,
        "DELETE",
        "/rp/v1/office/gateways/N3CALL-1",
        Some(&user),
        None,
    );
    assert_eq!(status, 403);

    // the operator withdraws it (RP-5 §7.7): off the list, its credential revoked
    let (status, gone) = http(
        &api,
        "DELETE",
        "/rp/v1/office/gateways/N3CALL-1",
        Some(&op),
        None,
    );
    assert_eq!(status, 200, "{gone}");
    assert_eq!(gone, json!({"callsign": "N3CALL-1", "revoked": [serial]}));
    let (_, list) = http(&api, "GET", "/rp/v1/office/gateways", Some(&op), None);
    assert_eq!(list["gateways"], json!([]));
    let (status, _) = http(
        &api,
        "DELETE",
        "/rp/v1/office/gateways/N3CALL-1",
        Some(&op),
        None,
    );
    assert_eq!(status, 404);
    // and the operator's port says so too
    let (status, listed) = http(&admin, "GET", "/gateways", None, None);
    assert_eq!((status, listed["gateways"].clone()), (200, json!([])));
    let (status, said) = http(&admin, "DELETE", "/gateways/N3CALL-1", None, None);
    assert_eq!(status, 400, "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}
