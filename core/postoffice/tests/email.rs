// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-6 against the vectors: the door's answers (`email-door.json`), emails made into messages,
//! a bounce and the message part between post offices (`email-in.json`), and messages made into
//! emails (`email-out.json`). A mismatch is a bug here, never a reason to change a vector.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;

use ed25519_dalek::SigningKey;
use radiopost::cbor::Value;
use radiopost::credential::{PostOfficeKey, Trust};
use radiopost::crypto::ContentId;
use radiopost::message::Message;
use radiopost::statement::{Form, Statement};
use radiopost_postoffice::mail::{self, Arrival, Bounce, Carried, Door, Leaving, Verdicts};
use serde_json::Value as Json;

fn vectors(name: &str) -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vectors")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).expect("a vector file")).expect("JSON")
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array()
        .expect("a list")
        .iter()
        .map(|s| s.as_str().expect("text").to_owned())
        .collect()
}

/// `sent_by_this_post_office`: content IDs by `Message-ID`.
fn sent_ids(v: &Json) -> HashMap<String, [u8; 12]> {
    v.as_object()
        .expect("a map")
        .iter()
        .map(|(k, h)| {
            (
                k.clone(),
                unhex(h.as_str().expect("hex"))
                    .try_into()
                    .expect("12 bytes"),
            )
        })
        .collect()
}

fn trust() -> Trust {
    let mut trust = Trust::default();
    for k in vectors("keys.json")["keys"].as_array().expect("keys") {
        let label = k["label"].as_str().expect("label");
        if let Some(domain) = label.strip_prefix("po:") {
            let domain = domain.split(':').next().unwrap_or(domain).to_owned();
            let seed: [u8; 32] = unhex(k["seed_hex"].as_str().expect("seed"))
                .try_into()
                .expect("32");
            trust.keys.entry(domain).or_default().push(PostOfficeKey {
                public: SigningKey::from_bytes(&seed).verifying_key().to_bytes(),
                not_before: k["not_before"].as_u64().expect("validity"),
                not_after: k["not_after"].as_u64().expect("validity"),
            });
        }
    }
    trust
}

fn message(name: &str) -> Message {
    let m = vectors("messages.json")["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .find(|m| m["name"] == name)
        .and_then(|m| m["canonical_hex"].as_str())
        .map(unhex)
        .expect("a message");
    Message::from_canonical(&m).expect("canonical")
}

/// A map of address lists, as the door's context gives accounts' accept lists and lists' senders.
fn by_address(v: &Json) -> BTreeMap<String, Vec<String>> {
    v.as_object()
        .expect("a map")
        .iter()
        .map(|(a, l)| (a.clone(), strings(l)))
        .collect()
}

#[test]
fn the_door_answers_as_rp6_2_1_says() {
    let file = vectors("email-door.json");
    let ctx = &file["context"];
    let accounts = by_address(&ctx["accounts"]);
    let lists = by_address(&ctx["lists"]);
    let known = strings(&ctx["known_post_offices"]);
    let sent = sent_ids(&ctx["sent_by_this_post_office"]);
    let is_sent = |id: &str| sent.contains_key(id);
    for case in file["cases"].as_array().expect("cases") {
        let what = case["what"].as_str().expect("what");
        let door = Door {
            accounts: &accounts,
            known_post_offices: &known,
            max_email_bytes: case["max_email_bytes"]
                .as_u64()
                .or_else(|| ctx["max_email_bytes"].as_u64())
                .expect("a limit"),
            sent: &is_sent,
            lists: &lists,
        };
        let verdicts = Verdicts {
            dmarc: case["dmarc"].as_str().expect("dmarc"),
            dkim_pass: &strings(&case["dkim_pass"]),
        };
        let (rcpt, data) = mail::door(
            case["mail_from"].as_str().expect("from"),
            case["rcpt_to"].as_str().expect("to"),
            case["email"].as_str().expect("email").as_bytes(),
            &verdicts,
            &door,
        );
        assert_eq!(rcpt, case["expect"]["rcpt"], "{what}: RCPT TO");
        assert_eq!(
            data.map_or(Json::Null, Json::from),
            case["expect"]["data"],
            "{what}: DATA"
        );
        // the reason the operator's log gives, for the reply that decided
        let from = case["mail_from"].as_str().expect("from");
        let to = case["rcpt_to"].as_str().expect("to");
        let at_rcpt = mail::rcpt_why(from, to, &door);
        let (reply, why) = if at_rcpt.0 == mail::OK_RCPT {
            let raw = case["email"].as_str().expect("email").as_bytes();
            mail::data_why(from, to, raw, &verdicts, &door)
        } else {
            at_rcpt
        };
        assert_eq!(
            reply,
            data.unwrap_or(rcpt),
            "{what}: the reply with a reason"
        );
        let want = match what {
            "a sender not on the list" => "the envelope sender is not on the accept list",
            "envelope sender on the list, header sender not" => {
                "the From: address is not on the accept list"
            }
            "DMARC fails for the `From:` domain" => "DMARC fails for the From: domain",
            "over the post office's `max_email_bytes` (here 100)" => "larger than max_email_bytes",
            "inline PGP" | "PGP/MIME, multipart/encrypted" | "S/MIME enveloped-data" => "encrypted",
            "an executable attachment" => "an executable attachment",
            "null sender, not a delivery report" => {
                "a null sender, but no report about mail sent from here"
            }
            "an address that is no account (`postmaster@`): the mail server's" => {
                "no account here: the mail server's"
            }
            _ if reply == mail::OK_DATA => "taken",
            _ => "",
        };
        if !want.is_empty() {
            assert_eq!(why, want, "{what}: the reason");
        }
    }
}

/// RP-6 §2.7: the door for a list, its senders in the place of an accept list, and shown.
#[test]
fn the_door_answers_for_a_list_as_rp6_2_7_says() {
    let file = vectors("email-door.json");
    let ctx = &file["context"];
    let accounts = by_address(&ctx["accounts"]);
    let lists = by_address(&ctx["lists"]);
    let known = strings(&ctx["known_post_offices"]);
    let never = |_: &str| false;
    let cases = file["lists"].as_array().expect("lists");
    assert_eq!(cases.len(), 14, "the list's cases to replay");
    for case in cases {
        let what = case["what"].as_str().expect("what");
        let door = Door {
            accounts: &accounts,
            known_post_offices: &known,
            max_email_bytes: case["max_email_bytes"]
                .as_u64()
                .or_else(|| ctx["max_email_bytes"].as_u64())
                .expect("a limit"),
            sent: &never,
            lists: &lists,
        };
        let verdicts = Verdicts {
            dmarc: case["dmarc"].as_str().expect("dmarc"),
            dkim_pass: &strings(&case["dkim_pass"]),
        };
        let from = case["mail_from"].as_str().expect("from");
        let to = case["rcpt_to"].as_str().expect("to");
        let raw = case["email"].as_str().expect("email").as_bytes();
        let (rcpt, data) = mail::door(from, to, raw, &verdicts, &door);
        assert_eq!(rcpt, case["expect"]["rcpt"], "{what}: RCPT TO");
        assert_eq!(
            data.map_or(Json::Null, Json::from),
            case["expect"]["data"],
            "{what}: DATA"
        );
        let at_rcpt = mail::rcpt_why(from, to, &door);
        let (reply, why) = if at_rcpt.0 == mail::OK_RCPT {
            mail::data_why(from, to, raw, &verdicts, &door)
        } else {
            at_rcpt
        };
        assert_eq!(
            reply,
            data.unwrap_or(rcpt),
            "{what}: the reply with a reason"
        );
        let want = match what {
            "not a sender, though on Facundo's accept list"
            | "a user of a known post office who is not a sender" => {
                "the envelope sender is not one of the list's senders"
            }
            "the null sender" => "the null sender, to a list",
            "envelope sender a sender, `From:` not" => {
                "the From: address is not one of the list's senders"
            }
            "a sender, neither DMARC nor DKIM passes"
            | "a sender, DKIM passes for another domain only"
            | "a sender, DMARC fails" => "neither DMARC nor DKIM passes for the From: domain",
            "a sender, over `max_email_bytes` (here 100)" => "larger than max_email_bytes",
            "a sender, PGP/MIME" => "encrypted",
            "a sender, an executable attachment" => "an executable attachment",
            _ => "taken",
        };
        assert_eq!(why, want, "{what}: the reason");
    }
}

/// RP-6 §2.6 and §2.7: a submission to a list, from one of its senders signed in as its `From:`.
#[test]
fn submissions_to_a_list_are_judged_as_rp6_2_7_says() {
    let file = vectors("email-door.json");
    let accounts = by_address(&file["context"]["accounts"]);
    let lists = by_address(&file["context"]["lists"]);
    let domains = ["radiopost.org".to_owned()];
    let cases = file["list_submissions"]
        .as_array()
        .expect("list_submissions");
    assert_eq!(cases.len(), 7, "the list submissions to replay");
    for case in cases {
        let what = case["what"].as_str().expect("what");
        assert_eq!(case["expect"]["rcpt"], mail::OK_RCPT, "{what}: RCPT TO");
        let raw = case["email"].as_str().expect("email").as_bytes();
        let login = case["login"].as_str().expect("login");
        let rcpt = strings(&case["rcpt_to"]);
        let (reply, why) = mail::submitted_why(&rcpt, raw, &accounts, &lists, login, &domains);
        assert_eq!(reply, case["expect"]["data"], "{what}: DATA");
        let want = match what {
            "Shelter 3, not a sender" => "the From: address is not one of the list's senders",
            "Facundo, signed in, writing as Maria, a sender" => {
                "the From: address is not the address signed in as"
            }
            "Facundo, a sender, PGP/MIME to the list alone" => "encrypted",
            "Facundo, a sender, an executable to the list alone" => "an executable attachment",
            _ => "taken",
        };
        assert_eq!(why, want, "{what}: the reason");
        // a mail server may name the account by its local part alone
        let local = login.split('@').next().expect("a local part");
        assert_eq!(
            mail::submitted_why(&rcpt, raw, &accounts, &lists, local, &domains).0,
            reply,
            "{what}: signed in by the local part"
        );
    }
}

/// RP-6 §2.7: who an email taken for lists reaches, and each list's copy, byte for byte.
#[test]
fn an_email_to_a_list_reaches_whom_rp6_2_7_says() {
    let file = vectors("lists.json");
    let ctx = &file["email_context"];
    let attach: BTreeMap<String, u64> = ctx["accounts"]
        .as_object()
        .expect("accounts")
        .iter()
        .map(|(a, n)| (a.clone(), n.as_u64().expect("attach_bytes")))
        .collect();
    let lists: BTreeMap<String, radiopost_postoffice::lists::MailList> = ctx["lists"]
        .as_object()
        .expect("lists")
        .iter()
        .map(|(a, l)| {
            let list = radiopost_postoffice::lists::MailList {
                name: l["name"].as_str().expect("name").to_owned(),
                senders: strings(&l["senders"]),
                members: strings(&l["members"]),
                ..Default::default()
            };
            (a.clone(), list)
        })
        .collect();
    let cases = file["email"].as_array().expect("email");
    assert_eq!(cases.len(), 7, "the emails to replay");
    for case in cases {
        let what = case["what"].as_str().expect("what");
        let raw = case["email"].as_str().expect("email").as_bytes();
        let (sender, named) = mail::sender_and_named(raw).expect("a From: address");
        let reach = radiopost_postoffice::lists::email_reach(
            &strings(&case["rcpt_to"]),
            &sender,
            &named,
            &lists,
            &|a| attach.contains_key(a),
        );
        let want = &case["expect"];
        assert_eq!(reach.radio, strings(&want["radio"]), "{what}: by radio");
        let smallest = reach.radio.iter().map(|a| attach[a]).min();
        assert_eq!(
            smallest.or_else(|| ctx["max_air_bytes"].as_u64()),
            want["attach_bytes"].as_u64(),
            "{what}: attach_bytes"
        );
        let copies = want["copies"].as_array().expect("copies");
        assert_eq!(reach.copies.len(), copies.len(), "{what}: the copies");
        for ((list, to), c) in reach.copies.iter().zip(copies) {
            assert_eq!(list, c["list"].as_str().expect("list"), "{what}: the list");
            assert_eq!(*to, strings(&c["to"]), "{what}: where {list}'s copy goes");
            let copy = mail::list_copy(raw, list, &lists[list].name).expect("a copy");
            assert_eq!(
                String::from_utf8(copy).expect("text"),
                c["email"].as_str().expect("the copy"),
                "{what}: {list}'s copy"
            );
        }
    }
}

/// RP-6 §2.6: mail a signed-in user submits. `RCPT TO` is never judged (the hook answers it
/// before reading anything), and `DATA` by `submitted_why` alone.
#[test]
fn submissions_are_judged_as_rp6_2_6_says() {
    let file = vectors("email-door.json");
    let accounts = by_address(&file["context"]["accounts"]);
    let lists = by_address(&file["context"]["lists"]);
    let cases = file["submissions"].as_array().expect("submissions");
    assert_eq!(cases.len(), 11, "the submissions to replay");
    for case in cases {
        let what = case["what"].as_str().expect("what");
        assert_eq!(case["expect"]["rcpt"], mail::OK_RCPT, "{what}: RCPT TO");
        let (reply, why) = mail::submitted_why(
            &strings(&case["rcpt_to"]),
            case["email"].as_str().expect("email").as_bytes(),
            &accounts,
            &lists,
            case["login"].as_str().expect("login"),
            &["radiopost.org".to_owned()],
        );
        assert_eq!(reply, case["expect"]["data"], "{what}: DATA");
        let want = match what {
            "PGP/MIME to a user here"
            | "inline PGP to a user here"
            | "S/MIME enveloped-data to a user here"
            | "PGP/MIME to an address elsewhere and a user here" => "encrypted",
            "an executable attachment to a user here"
            | "an executable to a user here, signed in as an email-only member" => {
                "an executable attachment"
            }
            "PGP/MIME to an address elsewhere only" | "PGP/MIME to `postmaster@`, no account" => {
                "no account here: the mail server's"
            }
            _ => "taken",
        };
        assert_eq!(why, want, "{what}: the reason");
    }
}

/// Everything but the text, for a message whose text came from HTML.
fn without_body(m: &Message) -> Vec<(Value, Value)> {
    m.map()
        .as_map()
        .expect("a map")
        .iter()
        .filter(|(k, _)| k.as_i64() != Some(radiopost::message::key::BODY))
        .cloned()
        .collect()
}

#[test]
fn emails_become_the_messages_rp6_2_4_says() {
    let file = vectors("email-in.json");
    let ctx = &file["context"];
    let sent = sent_ids(&ctx["sent_by_this_post_office"]);
    let lookup = |id: &str| sent.get(id).copied();
    for e in file["emails"].as_array().expect("emails") {
        let name = e["name"].as_str().expect("name");
        let held_refs = e["context"]["held_refs"]
            .as_array()
            .map(|r| {
                r.iter()
                    .map(|h| unhex(h.as_str().expect("hex")).try_into().expect("8 bytes"))
                    .collect()
            })
            .unwrap_or_default();
        let arrival = Arrival {
            arrival: ctx["arrival"].as_u64().expect("arrival"),
            attach_bytes: ctx["attach_bytes"].as_u64().expect("attach_bytes"),
            // a case's own limit replaces the file's
            max_air_bytes: e["context"]["max_air_bytes"]
                .as_u64()
                .or_else(|| ctx["max_air_bytes"].as_u64())
                .expect("max_air_bytes"),
            sent: &lookup,
            held_refs,
            // the vectors' air forms are uncompressed (RP-5 §5.3 asks only SHOULD)
            compress: false,
        };
        let made = mail::to_message(e["email"].as_str().expect("email").as_bytes(), &arrival)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        let want = Message::from_canonical(&unhex(e["canonical_hex"].as_str().expect("hex")))
            .expect("canonical");
        assert_eq!(made.from_html, e["exact"] == false, "{name}: from HTML");
        if e["exact"] == true {
            assert_eq!(
                made.message.map().diagnostic(),
                want.map().diagnostic(),
                "{name}"
            );
            assert_eq!(
                made.message.content_id().text(),
                e["content_id_text"],
                "{name}"
            );
        } else {
            assert_eq!(without_body(&made.message), without_body(&want), "{name}");
        }
    }

    let b = &file["bounce"];
    let made = mail::bounce(
        b["email"].as_str().expect("email").as_bytes(),
        &Bounce {
            domain: "radiopost.org",
            sender: "facundo@radiopost.org",
            arrival: b["arrival"].as_u64().expect("arrival"),
            sent: &lookup,
        },
    )
    .expect("a bounce");
    assert_eq!(
        radiopost::cbor::hex(made.canonical()),
        b["canonical_hex"].as_str().expect("hex"),
        "{}",
        made.map().diagnostic()
    );

    let trust = trust();
    for case in file["between"].as_array().expect("between") {
        let what = case["what"].as_str().expect("what");
        let raw = case["email"].as_str().expect("email").as_bytes();
        let recipient = case["recipient"].as_str().expect("recipient");
        let part = mail::find_part(raw).expect("a part");
        let checked = mail::check_part(&part, recipient, &trust);
        assert_eq!(
            checked.as_ref().map_or_else(|c| c.name(), |_| "ok"),
            case["part_check"],
            "{what}"
        );
        let used = checked.unwrap_or_else(|_| {
            let arrival = Arrival {
                arrival: ctx["arrival"].as_u64().expect("arrival"),
                attach_bytes: ctx["attach_bytes"].as_u64().expect("attach_bytes"),
                max_air_bytes: ctx["max_air_bytes"].as_u64().expect("max_air_bytes"),
                sent: &|_| None,
                held_refs: Vec::new(),
                compress: false,
            };
            mail::to_message(raw, &arrival).expect("converted").message
        });
        assert_eq!(
            radiopost::cbor::hex(used.canonical()),
            case["canonical_hex"].as_str().expect("hex"),
            "{what}: {}",
            used.map().diagnostic()
        );
        assert_eq!(used.content_id().text(), case["content_id_text"], "{what}");
    }
}

/// RP-5 §5.3: the air form a post office serves is the smaller of none and DEFLATE, and inflates
/// to the same message; every email of the vectors, made with compression on.
#[test]
fn the_air_form_served_is_the_smaller_and_the_same_message() {
    let file = vectors("email-in.json");
    let ctx = &file["context"];
    for e in file["emails"].as_array().expect("emails") {
        let name = e["name"].as_str().expect("name");
        let arrival = Arrival {
            arrival: ctx["arrival"].as_u64().expect("arrival"),
            attach_bytes: ctx["attach_bytes"].as_u64().expect("attach_bytes"),
            max_air_bytes: ctx["max_air_bytes"].as_u64().expect("max_air_bytes"),
            sent: &|_| None,
            held_refs: vec![[7; 8]; 8],
            compress: true,
        };
        let made = mail::to_message(e["email"].as_str().expect("email").as_bytes(), &arrival)
            .unwrap_or_else(|why| panic!("{name}: {why}"))
            .message;
        let plain = made.air_form(radiopost::message::Compression::None);
        let served = radiopost_postoffice::air_form(&made, true);
        assert!(served.len() <= plain.len(), "{name}");
        assert_eq!(served[0] == 1, served.len() < plain.len(), "{name}");
        assert_eq!(Message::from_air(&served).as_ref(), Ok(&made), "{name}");
        assert_eq!(
            radiopost_postoffice::air_form(&made, false),
            plain,
            "{name}"
        );
    }
}

/// RP-5 §5.3, RP-6 §2.4 step 5: whether attachments are carried is judged on the air form the
/// post office will serve. A log file too large for the air uncompressed, and well under it as
/// DEFLATE, is carried when the post office compresses, and held when it does not.
#[test]
fn attachments_are_held_by_the_size_of_the_air_form_served() {
    let mut log = String::new();
    for n in 0..2_000 {
        let _ = write!(
            log,
            "12:{:02}:{:02} net control: check-in {n}\r\n",
            n / 60 % 60,
            n % 60
        );
    }
    assert!(log.len() > 65_536, "too large for the air as it is");
    let b64 = {
        let mut t = radiopost::base64url::encode(log.as_bytes())
            .replace('-', "+")
            .replace('_', "/");
        while t.len() % 4 != 0 {
            t.push('=');
        }
        t
    };
    let email = format!(
        "From: eoc@example.org\r\nTo: facundo@radiopost.org\r\nSubject: Net log\r\n\
         MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b\"\r\n\r\n\
         --b\r\nContent-Type: text/plain\r\n\r\nLast night's log.\r\n--b\r\n\
         Content-Type: text/plain\r\nContent-Disposition: attachment; filename=\"net.log\"\r\n\
         Content-Transfer-Encoding: base64\r\n\r\n{b64}\r\n--b--\r\n"
    );
    for (compress, carried) in [(true, true), (false, false)] {
        let made = mail::to_message(
            email.as_bytes(),
            &Arrival {
                arrival: 1_794_240_000,
                attach_bytes: 65_536,
                max_air_bytes: 65_536,
                sent: &|_| None,
                held_refs: vec![[7; 8]],
                compress,
            },
        )
        .expect("converted");
        assert_eq!(made.held.is_empty(), carried, "compress {compress}");
        let served = radiopost_postoffice::air_form(&made.message, compress);
        assert!(
            served.len() <= 65_536,
            "compress {compress}: {}",
            served.len()
        );
        assert_eq!(served[0], u8::from(compress));
    }
}

/// A header's value as a reader sees it: unfolded, RFC 2047 decoded.
fn decoded(value: &str) -> String {
    let raw = format!("Subject: {value}\r\n\r\n");
    mail::parse(raw.as_bytes())
        .and_then(|m| m.subject().map(str::to_owned))
        .unwrap_or_default()
}

/// Session-01's statement and signature, rebuilt from its `HELLO` as a gateway does.
fn session_01_proof() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let file = vectors("session-01.json");
    let first = unhex(file["transmissions"][0]["bytes_hex"].as_str().expect("hex"));
    let hello = radiopost::pdu::unframe(&first).expect("HELLO");
    let text = |k| {
        hello
            .get(k)
            .and_then(Value::as_text)
            .expect("text")
            .to_owned()
    };
    let stmt = Statement {
        address: text(3),
        operator: text(4),
        gateway: text(5),
        messages: hello
            .get(8)
            .and_then(Value::as_array)
            .expect("offers")
            .iter()
            .filter_map(|o| ContentId::from_slice(o.as_array()?.first()?.as_bytes()?))
            .collect(),
        form: Form::Time {
            time: hello.get(6).and_then(Value::as_u64).expect("time"),
            nonce: hello
                .get(7)
                .and_then(Value::as_bytes)
                .and_then(|n| n.try_into().ok())
                .expect("nonce"),
        },
    };
    let credential = vectors("credentials.json")["credentials"]
        .as_array()
        .expect("credentials")
        .iter()
        .find(|c| c["name"] == "facundo")
        .and_then(|c| c["credential_hex"].as_str())
        .map(unhex)
        .expect("Facundo's credential");
    let signature = hello
        .get(15)
        .and_then(Value::as_bytes)
        .expect("signature")
        .to_vec();
    (credential, stmt.encode(), signature)
}

#[test]
fn messages_become_the_emails_rp6_3_says() {
    let file = vectors("email-out.json");
    let facundo = Carried {
        operator: "KK4ODA".into(),
        gateways: vec!["N1CALL-10".into()],
        started: 1_794_235_240,
        session: "ec7b31841ec47c47".into(),
        proof: Some(session_01_proof()),
    };
    let shelter = Carried {
        operator: "N3CALL".into(),
        gateways: vec!["N2CALL-5".into()],
        started: 1_794_234_060,
        session: "86e5b36c010212ce".into(),
        proof: None,
    };
    let shelter_form = Carried {
        operator: "N3CALL".into(),
        gateways: vec!["N2CALL-5".into()],
        started: 1_794_233_340,
        session: "221dbd553c46664d".into(),
        proof: None,
    };
    // the forms with positions (RP-6 §3.1), each from a session of its own
    let shelter_map = |session: &str| Carried {
        operator: "N3CALL".into(),
        gateways: vec!["N2CALL-5".into()],
        started: 1_794_234_240,
        session: session.into(),
        proof: None,
    };
    let (storm, medical) = (
        shelter_map("a8fe3d366856f884"),
        shelter_map("c6a96183ccd04c50"),
    );
    let maria_419 = message("maria-419").content_id().0;
    let facundo_reply = message("facundo-reply").content_id();
    let sent_reply = format!("<{}@radiopost.org>", facundo_reply.text());
    // the email #419 came as (§2.4 step 8), and the one this post office sent (§3.1, gap G17)
    let ids = |id: &[u8]| {
        if id == maria_419 {
            Some("<CAF.maria.419@mail.example.com>".to_owned())
        } else {
            (id == facundo_reply.0).then(|| sent_reply.clone())
        }
    };
    for e in file["emails"].as_array().expect("emails") {
        let name = e["message"].as_str().expect("name");
        let m = message(name);
        let (display, path, with_part) = match name {
            "facundo-reply" | "facundo-followup" => ("Facundo", &facundo, false),
            "facundo-to-ana" => ("Facundo", &facundo, true),
            "shelter3-213" => ("Shelter 3", &shelter_form, false),
            "shelter3-storm" => ("Shelter 3", &storm, false),
            "shelter3-206" => ("Shelter 3", &medical, false),
            _ => ("Shelter 3", &shelter, false),
        };
        let (headers, email) = mail::from_message(
            &m,
            &Leaving {
                display_name: display,
                path,
                message_id: &ids,
                with_part,
                // the vectors' part holds an uncompressed air form
                compress: false,
                templates: &[],
            },
        );
        let got: HashMap<&str, String> = headers
            .iter()
            .map(|(k, v)| (k.as_str(), decoded(v)))
            .collect();
        for (k, want) in e["headers"].as_object().expect("headers") {
            if k == "Content-Type" && want.as_str().is_some_and(|w| w.starts_with("multipart")) {
                assert!(
                    got[k.as_str()].starts_with("multipart/mixed"),
                    "{name}: {k}"
                );
                continue;
            }
            let want = decoded(want.as_str().expect("text"));
            assert_eq!(got.get(k.as_str()), Some(&want), "{name}: {k}");
        }
        assert_eq!(
            got.len(),
            e["headers"].as_object().expect("headers").len(),
            "{name}"
        );
        // the decoded text is the vector email's: the body and the footer, for a form its text
        // (RP-2 §8.4) with a map link for each position it holds (RP-6 §3.1)
        let parsed = mail::parse(&email).expect("an email");
        let text = mail::text(&parsed.body_text(0).expect("a text part"));
        let theirs = e["email"].as_str().expect("the email");
        let vector = mail::parse(theirs.as_bytes()).expect("the vector's email");
        let want = mail::text(&vector.body_text(0).expect("its text part"));
        assert_eq!(text, want, "{name}");
        assert!(text.ends_with(mail::FOOTER), "{name}");
        let part = mail::find_part(&email).map(|p| radiopost::cbor::hex(&p));
        assert_eq!(part.as_deref(), e["part_hex"].as_str(), "{name}");
    }
}

/// RP-6 §3.1 with RP-5 §6.8: a form whose template its sender's client handed in is written as
/// its text; without the template, by its fields' numbers.
#[test]
fn a_form_on_a_template_handed_in_is_written_as_its_text() {
    let e = vectors("forms.json")["every_type"].clone();
    let example = &e["messages"][0];
    let m = Message::from_canonical(&unhex(example["canonical_hex"].as_str().expect("hex")))
        .expect("the example");
    let t =
        radiopost::forms::Template::from_cbor(&unhex(e["canonical_hex"].as_str().expect("hex")))
            .expect("the test template");
    let ids = |_: &[u8]| None;
    for (held, want) in [
        (vec![t], example["text"].as_str().expect("text")),
        (
            Vec::new(),
            example["text_without_template"].as_str().expect("text"),
        ),
    ] {
        let (_, email) = mail::from_message(
            &m,
            &Leaving {
                display_name: "Shelter 3",
                path: &mail::Carried::default(),
                message_id: &ids,
                with_part: false,
                compress: false,
                templates: &held,
            },
        );
        let parsed = mail::parse(&email).expect("an email");
        let text = mail::text(&parsed.body_text(0).expect("a text part"));
        let first = want.lines().next().expect("a line");
        assert!(text.starts_with(first), "{text}");
        assert_eq!(text.contains("Maps:"), !held.is_empty(), "{text}");
    }
}

/// RP-6 §3.1: a map link opens at 17, or closer to the world the farther off a position may be.
#[test]
fn map_links_open_as_close_as_rp6_3_1_says() {
    let file = vectors("email-out.json");
    for z in file["map_zooms"].as_array().expect("zooms") {
        let place = radiopost::forms::Place {
            label: String::new(),
            n: 1,
            lat: 337_812_300,
            lon: -843_876_500,
            within: z["within"].as_u64(),
        };
        let want = z["zoom"].as_u64().expect("a zoom");
        assert_eq!(u64::from(place.zoom()), want, "{z}");
        assert!(place.osm_link().contains(&format!("#map={want}/")), "{z}");
    }
}
