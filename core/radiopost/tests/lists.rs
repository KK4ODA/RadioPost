// SPDX-License-Identifier: MIT OR Apache-2.0
//! A cut-off gateway's lists against `vectors/lists.json`'s `local` (RP-7 §4.4): the `list` items
//! it received, in order, make the lists it holds, and a message is kept for the local members of
//! a list its sender may write to, or refused.

use std::collections::BTreeMap;
use std::path::PathBuf;

use radiopost::ErrorCode;
use radiopost::message::Message;
use radiopost::session::gateway::{HeldList, hold_list, local_kept};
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
    let file = vectors("messages.json");
    let hex = file["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .find(|m| m["name"] == name)
        .and_then(|m| m["canonical_hex"].as_str())
        .unwrap_or_else(|| panic!("no message {name}"))
        .to_owned();
    Message::from_canonical(&unhex(&hex)).expect("a message")
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array()
        .expect("an array")
        .iter()
        .map(|s| s.as_str().expect("text").to_owned())
        .collect()
}

#[test]
fn a_cut_off_gateway_keeps_a_lists_mail_for_its_local_members() {
    let file = vectors("lists.json");
    let cases = file["local"].as_array().expect("local");
    assert_eq!(cases.len(), 8);
    let now = 1_794_753_600;
    for case in cases {
        let what = case["what"].as_str().expect("what");
        let mut held: BTreeMap<String, HeldList> = BTreeMap::new();
        for item in case["items"].as_array().expect("items") {
            hold_list(&mut held, item);
        }
        let want: BTreeMap<String, HeldList> = case["held"]
            .as_object()
            .expect("held")
            .iter()
            .map(|(a, l)| {
                let list = HeldList {
                    senders: strings(&l["senders"]),
                    members: strings(&l["members"]),
                };
                (a.clone(), list)
            })
            .collect();
        assert_eq!(held, want, "{what}: the lists held");
        let seen: BTreeMap<String, u64> = strings(&case["local_users"])
            .into_iter()
            .map(|a| (a, now - 3600))
            .collect();
        let m = message(case["message"].as_str().expect("message"));
        let got = match local_kept(&m, &seen, now, &held) {
            Ok(kept) => json!({"kept_for": kept}),
            Err(ErrorCode::NotAuthorized) => json!({"refused": "not-authorized"}),
            Err(other) => panic!("{what}: {other:?}"),
        };
        assert_eq!(got, case["expect"], "{what}");
    }
}

#[test]
fn a_local_user_is_local_for_thirty_days_on_a_list_too() {
    let mut held = BTreeMap::new();
    let item = json!({"kind": "list", "address": "ARES@RadioPost.org",
                      "senders": ["shelter3@radiopost.org"],
                      "members": ["facundo@radiopost.org"]});
    assert!(hold_list(&mut held, &item));
    let m = message("shelter3-to-ares");
    let now = 1_794_753_600;
    let seen = BTreeMap::from([("facundo@radiopost.org".to_owned(), now - 31 * 86_400)]);
    assert_eq!(local_kept(&m, &seen, now, &held), Ok(Vec::new()));
}
