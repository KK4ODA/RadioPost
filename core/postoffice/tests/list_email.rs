// SPDX-License-Identifier: MIT OR Apache-2.0
//! Email to a list at a running post office (RP-6 §2.7): the list made on the operator's port
//! gets its address at the mail server (here a command that records it); the door takes a
//! sender's mail, shown by DMARC, and refuses anyone else's with the list's words; the hook's
//! answer leaves the list out of the mail server's delivery; the members here get one RadioPost
//! message, the sender none; a sender signed in to the mail server writes too; who has it is told;
//! and the list's copy leaves from `postmaster@`, from the list's address.

use std::path::Path;
use std::sync::{Arc, Mutex};

use radiopost::base64url;
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::office::Outgoing;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use serde_json::{Value as Json, json};

const ARES: &str = "ares@radiopost.org";

/// What the stand-in submission took: envelope sender, recipients, the email.
type Took = Arc<Mutex<Vec<(String, Vec<String>, String)>>>;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("radiopost-lists-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    dir
}

/// A post office for radiopost.org whose mailboxes are made by a command that writes each
/// address and name it is given to `made.txt`.
fn post_office(dir: &Path) -> Arc<Running> {
    let files = Files::new(dir);
    files.write("key.hex", &"07".repeat(32)).expect("written");
    let made = dir.join("made.txt");
    let settings = Settings {
        domains: vec!["radiopost.org".into()],
        base_url: "https://po.radiopost.org/rp/v1".into(),
        listen: "127.0.0.1:0".into(),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: "KK4ODA".into(),
            contact: "postmaster@radiopost.org".into(),
            country: "US".into(),
            max_air_bytes: 65_536,
            max_email_bytes: 100_000,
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
        hook_token: Some("door-secret".into()),
        smtp: None,
        operators: Vec::new(),
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes: radiopost_postoffice::mailboxes::MailboxSettings {
            kind: "command".into(),
            command: vec![
                "/bin/sh".into(),
                "-c".into(),
                format!(
                    "echo \"$1 | $2 | ${{#RADIOPOST_PASSWORD}}\" >> {}",
                    made.display()
                ),
                "sh".into(),
            ],
            ..Default::default()
        },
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
    Arc::new(Running::load(dir, serve::system_draw()).expect("loaded"))
}

/// Stalwart's shape of a hook call, with its verdicts in `serverHeaders` and, for a
/// submission, the account signed in.
fn stalwart(
    stage: &str,
    from: &str,
    to: &[&str],
    email: &str,
    dmarc: &str,
    login: &str,
) -> Vec<u8> {
    let (head, contents) = email.split_once("\r\n\r\n").unwrap_or((email, ""));
    let headers: Vec<Json> = head
        .split("\r\n")
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| json!([n, format!("{v}\r\n")]))
        .collect();
    let to: Vec<Json> = to.iter().map(|a| json!({"address": a})).collect();
    let mut call = json!({
        "context": {"stage": stage, "protocol": {"version": 1},
                    "client": {"ip": "192.0.2.1", "helo": "mail.example.com"}},
        "envelope": {"from": {"address": from}, "to": to},
        "message": {"headers": headers, "contents": contents, "size": email.len(),
                    "serverHeaders": [["Authentication-Results",
                        format!(" po.radiopost.org; dmarc={dmarc} header.from=example.com")]]}
    });
    if !login.is_empty() {
        call["context"]["sasl"] = json!({"login": login});
    }
    call.to_string().into_bytes()
}

fn email(from: &str, to: &str, subject: &str) -> String {
    format!(
        "From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\nDate: Mon, 30 Nov 2026 14:00:00 +0000\r\n\
         Message-ID: <{}@mail.example.com>\r\nMIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\r\nReport to the EOC at 0800.\r\n",
        subject.to_lowercase().replace(' ', "-")
    )
}

fn answer(running: &Running, body: &[u8]) -> Json {
    let (status, text) = running.hook(body);
    assert_eq!(status, 200, "{text}");
    serde_json::from_str(&text).expect("JSON")
}

fn subjects(running: &Running, address: &str) -> Vec<(String, bool)> {
    running
        .office()
        .state
        .mailboxes
        .get(address)
        .map(|b| {
            b.iter()
                .map(|w| (w.subject.clone(), w.third_party))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn email_to_a_list_reaches_its_members_from_the_list() {
    let dir = scratch("story");
    let running = post_office(&dir);
    {
        let mut office = running.office();
        office.at(serve::now());
        for a in ["kk4oda@radiopost.org", "facundo@radiopost.org"] {
            office.add_code(&format!("CODE-{a}"), a, "KK4ODA", 3);
            office.state.accounts.insert(a.into());
        }
        office.state.accept.insert(
            "facundo@radiopost.org".into(),
            vec!["maria@example.com".into()],
        );
    }

    // made on the operator's port: the list's address at the mail server, no password told
    let (status, made) = running.admin(
        "POST",
        "/lists",
        br#"{"address": "ARES@radiopost.org", "name": "DeKalb ARES",
             "owners": ["kk4oda@radiopost.org"]}"#,
    );
    assert_eq!(status, 200, "{made}");
    let made: Json = serde_json::from_str(&made).expect("JSON");
    assert_eq!(made["mailbox"]["list"], true, "{made}");
    assert!(made["mailbox"].get("password").is_none(), "{made}");
    let recorded = std::fs::read_to_string(dir.join("made.txt")).expect("the command ran");
    assert_eq!(recorded.trim(), "ares@radiopost.org | DeKalb ARES | 20");
    let list = json!({"name": "DeKalb ARES", "owners": ["kk4oda@radiopost.org"],
                      "senders": ["kk4oda@radiopost.org", "maria@example.com"],
                      "members": ["kk4oda@radiopost.org", "facundo@radiopost.org",
                                  "club@radiopost.org", "bob@example.org"],
                      "gateways": []});
    let (status, _) = running.admin(
        "PUT",
        "/lists/ares@radiopost.org",
        list.to_string().as_bytes(),
    );
    assert_eq!(status, 200);

    // a stranger is refused at RCPT TO, in the list's words
    let maria = email("Maria Alvarez <maria@example.com>", ARES, "Condition 2");
    let refused = answer(
        &running,
        &stalwart("rcpt", "stranger@example.net", &[ARES], &maria, "pass", ""),
    );
    assert_eq!(refused["action"], "reject");
    assert_eq!(refused["response"]["status"], 550);
    let said = refused["response"]["message"].as_str().expect("text");
    assert!(said.contains("is a list: only its senders"), "{said}");

    // a sender is taken, and the mail server delivers nothing at the list's own address
    let taken = answer(
        &running,
        &stalwart("rcpt", "maria@example.com", &[ARES], &maria, "pass", ""),
    );
    assert_eq!(taken, json!({"action": "accept"}));
    let taken = answer(
        &running,
        &stalwart("data", "maria@example.com", &[ARES], &maria, "pass", ""),
    );
    assert_eq!(taken, json!({"action": "discard"}));
    let both = [("Condition 2".to_owned(), true)];
    assert_eq!(subjects(&running, "kk4oda@radiopost.org"), both);
    assert_eq!(subjects(&running, "facundo@radiopost.org"), both);
    assert_eq!(subjects(&running, ARES), [], "a list keeps no mailbox");

    // not shown: neither DMARC nor DKIM passes for maria@example.com
    let unshown = email("Maria Alvarez <maria@example.com>", ARES, "Unshown");
    let refused = answer(
        &running,
        &stalwart("data", "maria@example.com", &[ARES], &unshown, "none", ""),
    );
    assert_eq!(refused["action"], "reject");
    assert_eq!(subjects(&running, "facundo@radiopost.org").len(), 1);

    // to the list and Facundo, whose accept list has Maria, in one envelope: the list alone is
    // left out of the delivery
    let to_both = email("Maria Alvarez <maria@example.com>", ARES, "Both");
    let taken = answer(
        &running,
        &stalwart(
            "data",
            "maria@example.com",
            &[ARES, "facundo@radiopost.org"],
            &to_both,
            "pass",
            "",
        ),
    );
    assert_eq!(
        taken,
        json!({"action": "accept",
               "modifications": [{"type": "deleteRecipient", "value": ARES}]})
    );
    assert_eq!(
        subjects(&running, "facundo@radiopost.org")
            .iter()
            .filter(|(s, _)| s == "Both")
            .count(),
        1,
        "Facundo gets it once"
    );

    // a sender signed in to the mail server writes as himself; another address is refused
    let mine = email("KK4ODA <kk4oda@radiopost.org>", ARES, "Net at 1900");
    let taken = answer(
        &running,
        &stalwart(
            "data",
            "kk4oda@radiopost.org",
            &[ARES],
            &mine,
            "none",
            "kk4oda",
        ),
    );
    assert_eq!(taken, json!({"action": "discard"}));
    let facundo = subjects(&running, "facundo@radiopost.org");
    assert!(
        facundo.contains(&("Net at 1900".to_owned(), true)),
        "{facundo:?}"
    );
    assert!(
        !subjects(&running, "kk4oda@radiopost.org")
            .iter()
            .any(|(s, _)| s == "Net at 1900"),
        "the sender gets no copy"
    );
    let as_maria = email("Maria Alvarez <maria@example.com>", ARES, "Forged");
    let refused = answer(
        &running,
        &stalwart(
            "data",
            "kk4oda@radiopost.org",
            &[ARES],
            &as_maria,
            "none",
            "kk4oda",
        ),
    );
    assert_eq!(refused["action"], "reject");

    // who has it: every message the list took, with each member's state
    let told = running.office().list_messages(ARES);
    let subjects_told: Vec<&str> = told.iter().filter_map(|m| m["subject"].as_str()).collect();
    assert_eq!(subjects_told, ["Net at 1900", "Both", "Condition 2"]);
    assert_eq!(
        told[2]["members"][1],
        json!({"address": "facundo@radiopost.org",
                                             "state": "waiting"})
    );
    assert_eq!(
        told[2]["members"][3],
        json!({"address": "bob@example.org", "state": "sent-on"})
    );

    // the copies leave as they are, from postmaster@, from the list's address
    let shown = running.office().state.outgoing[0].shown();
    assert!(
        shown.get("email").is_none(),
        "the desk is not sent the copy"
    );
    let took: Took = Arc::default();
    let keep = took.clone();
    let send = move |from: &str, to: &[String], email: &[u8]| {
        keep.lock().expect("lock").push((
            from.to_owned(),
            to.to_vec(),
            String::from_utf8_lossy(email).into_owned(),
        ));
        Ok(())
    };
    running.send_waiting(&send);
    let took = took.lock().expect("lock");
    assert_eq!(took.len(), 3, "{took:?}");
    let (from, to, copy) = &took[0];
    assert_eq!(from, "postmaster@radiopost.org");
    assert_eq!(
        *to,
        [
            "kk4oda@radiopost.org",
            "facundo@radiopost.org",
            "club@radiopost.org",
            "bob@example.org"
        ]
    );
    assert!(
        copy.starts_with(
            "From: Maria Alvarez via DeKalb ARES <ares@radiopost.org>\r\n\
             Reply-To: maria@example.com\r\nList-Id: DeKalb ARES <ares.radiopost.org>\r\n"
        ),
        "{copy}"
    );
    assert!(copy.contains("Message-ID: <condition-2@mail.example.com>"));
    // Facundo was in the envelope of "Both": the mail server gave him the email itself
    assert!(
        !took[1].1.contains(&"facundo@radiopost.org".to_owned()),
        "{took:?}"
    );
    assert!(running.office().state.outgoing.is_empty());
}

/// `Outgoing` read from a `state.json` written before lists took email.
#[test]
fn an_older_outgoing_entry_reads_with_no_copy() {
    let old: Outgoing = serde_json::from_value(json!({
        "id": "kdj2eowb2e7wqq4y5ttq", "air": base64url::encode(b"x"),
        "to": ["maria@example.com"], "queued": 1
    }))
    .expect("read");
    assert_eq!(old.email, None);
    assert!(
        serde_json::to_value(&old)
            .expect("JSON")
            .get("email")
            .is_none()
    );
}
