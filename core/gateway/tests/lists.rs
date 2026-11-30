// SPDX-License-Identifier: MIT OR Apache-2.0
//! A cut-off gateway and the lists its post office told it of (RP-5 §5.8, RP-7 §4.4): the `list`
//! item polled is held, a sender's message to the list is kept for the list's local members, a
//! member's is refused and goes into no record, and an item with no members ends the list.

use std::path::PathBuf;

use radiopost::ErrorCode;
use radiopost::message::{Compression, Message};
use radiopost_gateway::store::{Record, Store};
use serde_json::{Value as Json, json};

fn vectors(name: &str) -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vectors")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("a vector file")).expect("JSON")
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn message(name: &str) -> Message {
    let hex = vectors("messages.json")["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .find(|m| m["name"] == name)
        .and_then(|m| m["canonical_hex"].as_str())
        .expect("the message")
        .to_owned();
    Message::from_canonical(&unhex(&hex)).expect("a message")
}

fn handed(name: &str) -> (radiopost::crypto::ContentId, Vec<u8>) {
    let m = message(name);
    (m.content_id(), m.air_form(Compression::None))
}

const NOW: u64 = 1_794_753_600;

/// N2CALL-5's store, cut off: a copy for Facundo made him local, the list's item came with it,
/// and a session is open for `key`.
fn store(key: &(String, u64)) -> Store {
    let mut s = Store::default();
    let copy = json!({"kind": "copy", "address": "facundo@radiopost.org", "serial": 1,
                      "id": "aaaaaaaaaaaaaaaaaaaa", "from": "maria@example.com", "subject": "",
                      "size": 10, "priority": 0, "third_party": true, "expires": NOW + 86_400});
    let list = vectors("lists.json")["local"][0]["items"][0].clone();
    assert_eq!(list["kind"], "list");
    s.apply_at("radiopost.org", &[copy, list], None, NOW - 3600);
    s.records.push(Record {
        domain: "radiopost.org".into(),
        gateway_session: key.0.clone(),
        started: key.1,
        ..Record::default()
    });
    s
}

#[test]
fn a_senders_message_to_a_list_is_kept_for_its_local_members() {
    let key = ("0011223344556677".to_owned(), NOW);
    let mut s = store(&key);
    assert_eq!(s.mail_lists.len(), 1, "the list is held");
    let results = s
        .take_handed_in(&key, &[handed("shelter3-to-ares")], NOW)
        .expect("the record");
    assert_eq!(results, [Ok(())]);
    let kept: Vec<&str> = s.local.iter().map(|l| l.address.as_str()).collect();
    assert_eq!(
        kept,
        ["facundo@radiopost.org"],
        "the list's one local member"
    );
    assert_eq!(
        s.records[0].messages.len(),
        1,
        "it goes to the post office too"
    );
}

#[test]
fn a_members_message_to_a_list_is_refused_and_goes_nowhere() {
    let key = ("8899aabbccddeeff".to_owned(), NOW);
    let mut s = store(&key);
    let results = s
        .take_handed_in(
            &key,
            &[handed("facundo-to-ares"), handed("shelter3-to-ares")],
            NOW,
        )
        .expect("the record");
    assert_eq!(results, [Err(ErrorCode::NotAuthorized), Ok(())]);
    let ids: Vec<&str> = s.records[0]
        .messages
        .iter()
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(ids, [message("shelter3-to-ares").content_id().text()]);
}

#[test]
fn a_list_item_with_no_members_ends_the_list() {
    let key = ("0123456789abcdef".to_owned(), NOW);
    let mut s = store(&key);
    let ended = json!({"kind": "list", "address": "ares@radiopost.org",
                       "senders": [], "members": []});
    s.apply_at("radiopost.org", &[ended], None, NOW);
    assert_eq!(s.mail_lists.len(), 0, "{:?}", s.mail_lists);
    // the list is no longer held: a member's message to it is taken, as an older gateway takes it
    let results = s
        .take_handed_in(&key, &[handed("facundo-to-ares")], NOW)
        .expect("the record");
    assert_eq!(results, [Ok(())], "a list it does not hold refuses nothing");
    assert_eq!(s.local.len(), 0, "{:?}", s.local);
}
