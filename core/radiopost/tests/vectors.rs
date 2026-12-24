// SPDX-License-Identifier: MIT OR Apache-2.0
//! The library against the test vectors in `vectors/` (vectors/README.md, "Using them"): make
//! each object and compare the bytes, check each case and compare the verdict, refuse each
//! `invalid` item. A mismatch is a bug in this library, never a reason to edit a vector.

use std::collections::HashMap;
use std::path::PathBuf;

use ed25519_dalek::SigningKey;
use radiopost::cbor::{self, hex};
use radiopost::credential::{self, Body, Credential, PostOfficeKey, Revocations, Trust, flags};
use radiopost::crypto::{self, ContentId, context};
use radiopost::message::{Compression, Message};
use radiopost::pdu;
use radiopost::statement::{self, Freshness, Statement};
use serde_json::{Value as Json, json};

fn vectors(name: &str) -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vectors")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("a vector file is JSON")
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn text<'a>(j: &'a Json, key: &str) -> &'a str {
    j[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} is text in {j}"))
}

fn bytes(j: &Json, key: &str) -> Vec<u8> {
    unhex(text(j, key))
}

fn array<const N: usize>(v: &[u8]) -> [u8; N] {
    v.try_into().expect("the right length")
}

struct Keys {
    seeds: HashMap<String, [u8; 32]>,
    trust: Vec<(String, PostOfficeKey)>,
}

fn keys() -> Keys {
    let file = vectors("keys.json");
    let mut seeds = HashMap::new();
    let mut trust = Vec::new();
    for k in file["keys"].as_array().expect("keys") {
        let label = text(k, "label").to_owned();
        let seed = array(&bytes(k, "seed_hex"));
        let public = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
        assert_eq!(
            public.to_vec(),
            bytes(k, "public_hex"),
            "{label}: public key from seed"
        );
        assert_eq!(
            crypto::kid(&public).to_vec(),
            bytes(k, "kid_hex"),
            "{label}: kid"
        );
        if let Some(domain) = label.strip_prefix("po:") {
            let domain = domain.split(':').next().unwrap_or(domain).to_owned();
            let not_before = k["not_before"].as_u64().expect("validity");
            let not_after = k["not_after"].as_u64().expect("validity");
            trust.push((
                domain,
                PostOfficeKey {
                    public,
                    not_before,
                    not_after,
                },
            ));
        }
        seeds.insert(label, seed);
    }
    Keys { seeds, trust }
}

impl Keys {
    fn signing(&self, label: &str) -> SigningKey {
        SigningKey::from_bytes(&self.seeds[label])
    }

    fn trust(&self, known: &[&str], revoked: &Json) -> Trust {
        let mut trust = Trust::default();
        for (domain, key) in &self.trust {
            if known.contains(&domain.as_str()) {
                trust
                    .keys
                    .entry(domain.clone())
                    .or_default()
                    .push(key.clone());
            }
        }
        for (domain, r) in revoked.as_object().into_iter().flatten() {
            let serials = r["serials"].as_array().into_iter().flatten();
            let kids = r["kids"].as_array().into_iter().flatten();
            trust.revoked.insert(
                domain.clone(),
                Revocations {
                    serials: serials.filter_map(Json::as_u64).collect(),
                    kids: kids
                        .map(|k| array(&unhex(k.as_str().expect("kid"))))
                        .collect(),
                },
            );
        }
        trust
    }
}

#[test]
fn keys_derive_as_published() {
    let k = keys();
    assert_eq!(k.seeds.len(), 19);
}

#[test]
fn cbor_encodes_and_refuses_as_rp0_says() {
    let file = vectors("cbor.json");
    for v in file["valid"].as_array().expect("valid") {
        let raw = bytes(v, "hex");
        let value = cbor::decode(&raw).unwrap_or_else(|e| panic!("{}: {e}", text(v, "what")));
        assert_eq!(value.encode().expect("encodes"), raw, "{}", text(v, "what"));
        assert_eq!(
            value.diagnostic(),
            text(v, "diagnostic"),
            "{}",
            text(v, "what")
        );
    }
    for v in file["invalid"].as_array().expect("invalid") {
        assert!(
            cbor::decode(&bytes(v, "hex")).is_err(),
            "took invalid CBOR: {}",
            text(v, "why")
        );
    }
}

#[test]
fn messages_have_their_ids_and_air_forms() {
    let file = vectors("messages.json");
    for m in file["messages"].as_array().expect("messages") {
        let name = text(m, "name");
        let canonical = bytes(m, "canonical_hex");
        let message = Message::from_canonical(&canonical).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(message.map().diagnostic(), text(m, "diagnostic"), "{name}");
        assert_eq!(
            message.content_id().0.to_vec(),
            bytes(m, "content_id_hex"),
            "{name}"
        );
        assert_eq!(
            message.content_id().text(),
            text(m, "content_id_text"),
            "{name}"
        );
        assert_eq!(
            ContentId::from_text(text(m, "content_id_text")),
            Some(message.content_id())
        );
        for air in m["air"].as_array().expect("air forms") {
            let raw = bytes(air, "hex");
            let back = Message::from_air(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                back.canonical(),
                canonical.as_slice(),
                "{name}: air form decodes"
            );
            match air["compression"].as_u64() {
                Some(0) => assert_eq!(message.air_form(Compression::None), raw, "{name}"),
                Some(1) => {
                    // Inexact (vectors/README.md): any valid stream; ours must decode too.
                    let ours = message.air_form(Compression::Deflate);
                    assert_eq!(Message::from_air(&ours).expect("ours decodes"), message);
                }
                other => panic!("{name}: compression {other:?}"),
            }
        }
    }
    for bad in file["invalid"].as_array().expect("invalid") {
        let refused = Message::from_air(&bytes(bad, "air_hex"))
            .err()
            .unwrap_or_else(|| panic!("took: {}", text(bad, "why")));
        assert_eq!(
            refused.code().name(),
            text(bad, "expect"),
            "{}",
            text(bad, "why")
        );
    }
    for good in file["taken"].as_array().expect("taken") {
        let message = Message::from_air(&bytes(good, "air_hex"))
            .unwrap_or_else(|e| panic!("{}: {e}", text(good, "why")));
        assert_eq!(
            message.content_id().as_bytes().to_vec(),
            bytes(good, "content_id_hex"),
            "{}",
            text(good, "why")
        );
    }
    for bad in file["invalid_ids"].as_array().expect("invalid_ids") {
        assert_eq!(
            ContentId::from_text(text(bad, "text")),
            None,
            "took: {}",
            text(bad, "why")
        );
    }
}

fn need(j: &Json) -> u64 {
    j["need"]
        .as_array()
        .expect("need")
        .iter()
        .fold(0, |acc, f| {
            acc | match f.as_str() {
                Some("send") => flags::SEND,
                Some("receive") => flags::RECEIVE,
                Some("role") => flags::ROLE,
                Some("gateway") => flags::GATEWAY,
                other => panic!("flag {other:?}"),
            }
        })
}

fn verdict<T, E: std::fmt::Display>(result: &Result<T, E>) -> String {
    match result {
        Ok(_) => "ok".to_owned(),
        Err(e) => e.to_string(),
    }
}

#[test]
fn credentials_are_made_and_checked_as_rp1_says() {
    let k = keys();
    let file = vectors("credentials.json");
    let mut by_name = HashMap::new();
    for c in file["credentials"].as_array().expect("credentials") {
        let name = text(c, "name");
        let b = &c["body"];
        let body = Body {
            v: b["v"].as_u64().expect("v"),
            serial: b["serial"].as_u64().expect("serial"),
            address: text(b, "address").to_owned(),
            operator: text(b, "operator").to_owned(),
            device: array(&bytes(b, "device_hex")),
            issued: b["issued"].as_u64().expect("issued"),
            expires: b["expires"].as_u64().expect("expires"),
            flags: b["flags"].as_u64().expect("flags"),
        };
        let made = Credential::issue(&body, &k.signing(text(c, "signed_by")));
        assert_eq!(made.sign1.kid.to_vec(), bytes(c, "kid_hex"), "{name}");
        assert_eq!(made.sign1.payload, bytes(c, "payload_hex"), "{name}");
        assert_eq!(made.sign1.protected, bytes(c, "protected_hex"), "{name}");
        let signed = crypto::to_be_signed(
            context::CREDENTIAL,
            &made.sign1.protected,
            &made.sign1.payload,
        );
        assert_eq!(signed, bytes(c, "to_be_signed_hex"), "{name}");
        assert_eq!(
            made.sign1.signature.to_vec(),
            bytes(c, "signature_hex"),
            "{name}"
        );
        let encoded = made.encode();
        assert_eq!(encoded, bytes(c, "credential_hex"), "{name}");
        assert_eq!(
            credential::hash(&encoded).to_vec(),
            bytes(c, "credential_hash_hex"),
            "{name}"
        );
        assert_eq!(
            Credential::decode(&encoded),
            Some(made),
            "{name}: decodes as made"
        );
        by_name.insert(name.to_owned(), encoded);
    }
    for case in file["verification"].as_array().expect("verification") {
        let what = text(case, "what");
        let raw = match case["credential_hex"].as_str() {
            Some(h) => unhex(h),
            None => by_name[text(case, "credential")].clone(),
        };
        let known: Vec<&str> = case["known_post_offices"]
            .as_array()
            .expect("known")
            .iter()
            .filter_map(Json::as_str)
            .collect();
        let mut trust = k.trust(&known, &case["revoked"]);
        // keys known only from DNS have no validity period (RP-1 §5 step 3)
        let dns_only: Vec<&str> = case["dns_only_kids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .collect();
        for key in trust.keys.values_mut().flatten() {
            if dns_only
                .contains(&radiopost::cbor::hex(&radiopost::crypto::kid(&key.public)).as_str())
            {
                key.not_before = 0;
                key.not_after = u64::MAX;
            }
        }
        let now = case["now"].as_u64().expect("now");
        let result = credential::verify(&raw, &trust, now, need(case)).map_err(|r| r.code);
        assert_eq!(verdict(&result), text(case, "expect"), "{what}");
    }
}

#[test]
fn statements_are_signed_and_checked_as_rp1_says() {
    let k = keys();
    let creds = vectors("credentials.json");
    let device_of: HashMap<&str, &str> = creds["credentials"]
        .as_array()
        .expect("credentials")
        .iter()
        .map(|c| (text(c, "name"), text(c, "device")))
        .collect();
    let body_of = |name: &str| -> Body {
        let c = creds["credentials"]
            .as_array()
            .expect("credentials")
            .iter()
            .find(|c| text(c, "name") == name);
        Credential::decode(&bytes(c.expect("a credential"), "credential_hex"))
            .expect("decodes")
            .body
    };
    let file = vectors("statements.json");
    for s in file["statements"].as_array().expect("statements") {
        let name = text(s, "name");
        let raw = bytes(s, "statement_hex");
        let st = Statement::decode(&raw).unwrap_or_else(|| panic!("{name}: decodes"));
        assert_eq!(st.encode(), raw, "{name}");
        assert_eq!(st.to_value().diagnostic(), text(s, "diagnostic"), "{name}");
        assert_eq!(
            crypto::signed_input(context::SESSION, &raw),
            bytes(s, "signed_input_hex"),
            "{name}"
        );
        let device = k.signing(device_of[text(s, "credential")]);
        assert_eq!(
            st.sign(&device).to_vec(),
            bytes(s, "signature_hex"),
            "{name}"
        );
    }
    for case in file["verification"].as_array().expect("verification") {
        let what = text(case, "what");
        let st = Statement::decode(&bytes(case, "statement_hex")).expect("a statement");
        let seen: Vec<(String, [u8; 8])> = case["seen"]
            .as_array()
            .expect("seen")
            .iter()
            .map(|p| {
                (
                    p[0].as_str().expect("address").to_owned(),
                    array(&unhex(p[1].as_str().expect("nonce"))),
                )
            })
            .collect();
        let freshness = Freshness {
            now: case["now"].as_u64().expect("now"),
            seen: &seen,
            challenge: case["challenge_hex"].as_str().map(|h| array(&unhex(h))),
            sent_nonce: case["sent_nonce_hex"].as_str().map(|h| array(&unhex(h))),
        };
        let body = body_of(text(case, "credential"));
        let me = match text(case, "verifier_role") {
            "gateway" => statement::Verifier::Gateway(text(case, "verifier")),
            "client" => statement::Verifier::Client(text(case, "verifier")),
            other => panic!("{what}: a verifier is a gateway or a client, not {other}"),
        };
        let result = statement::verify(&st, &bytes(case, "signature_hex"), &body, me, &freshness);
        assert_eq!(verdict(&result), text(case, "expect"), "{what}");
    }
    // RP-0 §6.1: each callsign's base
    for c in file["base_callsigns"].as_array().expect("base callsigns") {
        let callsign = text(c, "callsign");
        assert_eq!(
            radiopost::callsign::base(callsign),
            text(c, "base"),
            "{callsign}"
        );
    }
}

#[test]
fn pdus_frame_and_refuse_as_rp3_says() {
    let file = vectors("pdus.json");
    for p in file["pdus"].as_array().expect("pdus") {
        let name = text(p, "name");
        let value = cbor::decode(&bytes(p, "pdu_hex")).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(value.diagnostic(), text(p, "diagnostic"), "{name}");
        let framed = bytes(p, "frame_hex");
        assert_eq!(pdu::frame(&value).expect("frames"), framed, "{name}");
        assert_eq!(pdu::unframe(&framed).expect("unframes"), value, "{name}");
        let mut stream = pdu::Deframer::new();
        for b in &framed {
            stream.push(&[*b]);
        }
        assert_eq!(
            stream.next(65535),
            Some(Ok(value)),
            "{name}: one byte at a time"
        );
    }
    for bad in file["invalid"].as_array().expect("invalid") {
        let frame = bytes(bad, "frame_hex");
        let got = match bad["max_pdu"].as_u64() {
            // a receiver with a limit reads the frame as it arrives (RP-3 §2)
            Some(max) => {
                let mut stream = pdu::Deframer::new();
                stream.push(&frame);
                stream
                    .next(usize::try_from(max).expect("a size"))
                    .expect("the length is known from the first two bytes")
            }
            None => pdu::unframe(&frame),
        };
        assert_eq!(verdict(&got), text(bad, "expect"), "{}", text(bad, "why"));
    }
    // RP-3 §5.2: a waiting entry's subject, cut between Unicode scalar values
    for s in file["subjects"].as_array().expect("subjects") {
        assert_eq!(
            radiopost::session::subject40(text(s, "subject")),
            text(s, "cut"),
            "{}",
            text(s, "what")
        );
    }
    assert_eq!(hex(&[0x0a, 0xff]), "0aff");
}

#[test]
fn public_documents_are_signed_and_checked_as_rp0_and_rp1_say() {
    let keys = keys();
    let file = vectors("jws.json");
    for d in file["documents"].as_array().expect("documents") {
        let key = SigningKey::from_bytes(&keys.seeds[text(d, "signed_by")]);
        let payload = radiopost::base64url::decode(text(d, "payload_b64url")).expect("base64url");
        assert_eq!(
            radiopost::jws::sign(&payload, &key),
            text(d, "jws"),
            "{}",
            text(d, "name")
        );
    }
    let publics: HashMap<String, [u8; 32]> = keys
        .seeds
        .values()
        .map(|s| {
            let public = SigningKey::from_bytes(s).verifying_key().to_bytes();
            (hex(&crypto::kid(&public)), public)
        })
        .collect();
    for c in file["verification"].as_array().expect("verification") {
        let dns: HashMap<String, [u8; 32]> = c["dns_kids"]
            .as_array()
            .expect("dns_kids")
            .iter()
            .map(|k| {
                let k = k.as_str().expect("a kid");
                (k.to_owned(), publics[k])
            })
            .collect();
        let accepted = radiopost::jws::accepted_keys(&dns, c["info_jws"].as_str());
        let got = match radiopost::jws::verify(text(c, "jws"), &accepted) {
            Ok(_) => "ok".to_owned(),
            Err(e) => e.to_string(),
        };
        assert_eq!(got, text(c, "expect"), "{}", text(c, "what"));
    }
}

#[test]
fn third_party_mail_is_listed_only_where_rp6_5_1_allows() {
    let file = vectors("third-party.json");
    let country = text(&file["context"], "gateway_country");
    for c in file["callsign_cases"].as_array().expect("callsign cases") {
        let call = text(c, "callsign");
        assert_eq!(
            radiopost::thirdparty::station_designator(call).as_deref(),
            c["where"].as_str(),
            "{}",
            text(c, "what")
        );
        assert_eq!(
            radiopost::thirdparty::may_hand(call, country),
            c["expect"].as_bool().expect("expect"),
            "{}",
            text(c, "what")
        );
    }
    let flagged: Vec<bool> = file["waiting"]
        .as_array()
        .expect("waiting")
        .iter()
        .map(|w| w["third_party"].as_bool().expect("a flag"))
        .collect();
    for c in file["listing_cases"].as_array().expect("listing cases") {
        let may = radiopost::thirdparty::may_hand(text(c, "operator"), country);
        let held_back = flagged.iter().filter(|f| **f && !may).count() as u64;
        assert_eq!(
            Some(held_back),
            c["held_back"].as_u64(),
            "{}",
            text(c, "operator")
        );
    }
    // the table's own prefixes as written
    assert_eq!(radiopost::thirdparty::prefixes("LO–LW").len(), 9);
}

#[test]
fn dns_records_are_read_and_post_offices_trusted_as_rp1_7_says() {
    use radiopost::dns::{Found, Meets, api_of, meets, parse, trusts};
    let file = vectors("dns.json");
    for r in file["records"].as_array().expect("records") {
        let got = parse(text(r, "txt")).map(|t| serde_json::to_value(t).expect("JSON"));
        let want = (!r["result"].is_null()).then(|| r["result"].clone());
        assert_eq!(got, want, "{}", text(r, "what"));
    }
    // RP-1 §7.1: one API, or none when two records give different URLs
    for set in file["record_sets"].as_array().expect("record sets") {
        let records: Vec<_> = set["txts"]
            .as_array()
            .expect("txts")
            .iter()
            .filter_map(|t| parse(t.as_str().expect("text")))
            .collect();
        assert_eq!(
            api_of(&records).as_deref(),
            set["api"].as_str(),
            "{}",
            text(set, "what")
        );
    }
    let found: std::collections::BTreeMap<String, Found> = file["found"]
        .as_object()
        .expect("found")
        .iter()
        .map(|(d, how)| {
            let how = how.as_str().expect("how");
            let f = how
                .strip_prefix("list:")
                .map_or(Found::Dns, |by| Found::ListOf(by.to_owned()));
            (d.clone(), f)
        })
        .collect();
    let list = |v: &Json| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    for c in file["trust_cases"].as_array().expect("trust cases") {
        let only = (!c["only"].is_null()).then(|| list(&c["only"]));
        assert_eq!(
            trusts(
                text(c, "domain"),
                &found,
                &list(&c["blocked"]),
                only.as_deref()
            ),
            c["expect"].as_bool().expect("expect"),
            "{}",
            text(c, "what")
        );
    }
    // RP-1 §7.5: what a post office makes of the domains it meets
    let office = &file["office"];
    let (own, accepted, blocked) = (
        list(&office["own"]),
        list(&office["accepted"]),
        list(&office["blocked"]),
    );
    for c in file["office_cases"].as_array().expect("office cases") {
        let records: Vec<_> = list(&office["zone"][text(c, "domain")])
            .iter()
            .filter_map(|t| parse(t))
            .collect();
        let got = match meets(text(c, "domain"), &records, &own, &accepted, &blocked) {
            Meets::Known => "known",
            Meets::Seen => "seen",
            Meets::Ignored => "ignored",
        };
        assert_eq!(got, text(c, "expect"), "{}", text(c, "what"));
    }
}

#[test]
fn where_a_gateway_is_and_how_it_transmits_are_read_as_rp5_4_4_says() {
    use radiopost::gateway_list::{site, station};
    let file = vectors("gateway-lists.json");
    let cases = file["site_cases"].as_array().expect("site cases");
    assert_ne!(cases.len(), 0, "no site cases in gateway-lists.json");
    for c in cases {
        let what = c["what"].as_str().unwrap_or("?");
        let got = site(&c["record"]).map(|s| {
            let mut v = json!({"lat": s.lat, "lon": s.lon});
            if let Some(h) = s.agl_m {
                v["agl_m"] = json!(h);
            }
            v
        });
        assert!(
            same_numbers(&got.unwrap_or(Json::Null), &c["site"]),
            "{what}: site"
        );
        let st = station(&c["record"]["channels"][0]);
        let mut v = json!({});
        for (k, x) in [
            ("power_w", st.power_w),
            ("agl_m", st.agl_m),
            ("gain_dbi", st.gain_dbi),
            ("azimuth_deg", st.azimuth_deg),
        ] {
            if let Some(x) = x {
                v[k] = json!(x);
            }
        }
        if let Some(a) = st.antenna {
            v["antenna"] = json!(a);
        }
        assert!(
            same_numbers(&v, &c["station"]),
            "{what}: station {v} for {}",
            c["station"]
        );
    }
}

/// Two JSON values equal, numbers compared as numbers (the reference writes 18, Rust reads 18.0).
fn same_numbers(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(x), Json::Number(y)) => x.as_f64() == y.as_f64(),
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| same_numbers(v, w)))
        }
        (Json::Array(x), Json::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_numbers(v, w))
        }
        _ => a == b,
    }
}

#[test]
fn when_a_gateway_listens_is_read_as_rp5_4_4_says() {
    use radiopost::gateway_list::{listening, listens};
    let file = vectors("gateway-lists.json");
    for c in file["listens_cases"].as_array().expect("listens cases") {
        let what = text(c, "what");
        let kept = listens(&c["record"]).map(|ws| {
            ws.iter()
                .map(|w| json!({"every_s": w.every_s, "at_s": w.at_s, "length_s": w.length_s}))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            kept.map_or(Json::Null, Json::from),
            c["kept"],
            "{what}: kept"
        );
        let l = listening(&c["record"], c["now"].as_u64().expect("now"));
        assert_eq!(
            json!({"open": l.open, "changes": l.changes}),
            c["expect"],
            "{what}"
        );
    }
}

#[test]
fn gateway_lists_are_read_from_every_post_office_the_home_knows() {
    use radiopost::gateway_list::{by_api, entries, merge, verify_list};
    let file = vectors("gateway-lists.json");
    let home = text(&file, "home");
    let home_gateways = file["home_gateways"].as_array().expect("the home's");
    let all = entries(&file["post_offices"]);
    for c in file["cases"].as_array().expect("cases") {
        let what = text(c, "what");
        let wanted: Vec<&str> = c["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .filter_map(Json::as_str)
            .collect();
        let taken: Vec<_> = if c["home_listed"] == true {
            Vec::new()
        } else {
            all.iter()
                .filter(|e| wanted.contains(&e.domain.as_str()))
                .cloned()
                .collect()
        };
        let mut fetched = Vec::new();
        let mut others = Vec::new();
        let mut left_out = serde_json::Map::new();
        for entry in by_api(&taken, home) {
            fetched.push(Json::String(entry.api.clone()));
            let served = &file["served"][&entry.api];
            let verdict = match served["gateways"].as_str() {
                None => Err("unreachable"),
                Some(list) => verify_list(&entry, served["info"].as_str(), list)
                    .map_err(radiopost::ErrorCode::name),
            };
            match verdict {
                Ok(records) => others.push((entry.domain.clone(), records)),
                // every domain naming the API is left out with it
                Err(why) => {
                    for d in &entry.domains {
                        left_out.insert(d.clone(), why.into());
                    }
                }
            }
        }
        let merged = merge(home, home_gateways, &others);
        let expect = &c["expect"];
        assert_eq!(Json::Array(fetched), expect["fetched"], "{what}: fetched");
        assert_eq!(
            Json::Object(left_out),
            expect["left_out"],
            "{what}: left out"
        );
        assert_eq!(
            serde_json::to_value(&merged.ambiguous).expect("JSON"),
            expect["ambiguous"],
            "{what}: ambiguous"
        );
        assert_eq!(
            Json::Array(merged.gateways),
            expect["gateways"],
            "{what}: gateways"
        );
    }
}

/// RP-8 §2: each circle's key, ID and check from its keyword, and each keyword normalised, kept
/// or refused.
#[test]
fn alert_circles() {
    use radiopost::alert;
    let file = vectors("alerts.json");
    let circles = alert_circles_of(&file);
    for c in file["circles"].as_array().expect("circles") {
        let made = &circles[text(c, "name")];
        assert_eq!(
            alert::normalise_keyword(text(c, "keyword")),
            text(c, "normalised")
        );
        assert_eq!(hex(&made.key), text(c, "key_hex"), "{}", text(c, "name"));
        assert_eq!(hex(&made.id), text(c, "id_hex"), "{}", text(c, "name"));
        assert_eq!(made.check(), text(c, "check"));
    }
    for k in file["keywords"].as_array().expect("keywords") {
        let typed = text(k, "keyword");
        assert_eq!(
            alert::normalise_keyword(typed),
            text(k, "normalised"),
            "{typed:?}"
        );
        let got = alert::keyword_problem(typed).unwrap_or_else(|| "kept".into());
        assert_eq!(got, text(k, "expect"), "{}", text(k, "what"));
    }
}

fn alert_circles_of(file: &Json) -> HashMap<String, radiopost::alert::Circle> {
    file["circles"]
        .as_array()
        .expect("circles")
        .iter()
        .map(|c| {
            let made =
                radiopost::alert::Circle::from_keyword(text(c, "keyword")).expect("a keyword kept");
            (text(c, "name").to_owned(), made)
        })
        .collect()
}

/// RP-8 §3, §5: each frame decodes, and made again from what it says gives the same bytes; an
/// answer is made from the alert or the report it answers.
#[test]
fn alert_frames() {
    use radiopost::alert::{self, Draft, Heard, Kind};
    use std::collections::HashSet;
    let file = vectors("alerts.json");
    let circles = alert_circles_of(&file);
    let mut answerable: Vec<alert::Frame> = Vec::new();
    for f in file["frames"].as_array().expect("frames") {
        let raw = bytes(f, "hex");
        let circle = &circles[text(f, "circle")];
        let at_epoch = alert::hear(&raw, &[], std::slice::from_ref(circle), 0, &HashSet::new());
        // a station with no callsign, at the epoch: the tag checks before the time and the address
        assert_eq!(at_epoch.verdict(), "out of time", "{}", text(f, "name"));
        let sent_at = cbor::decode(&raw)
            .expect("CBOR")
            .get(4)
            .and_then(radiopost::Value::as_u64)
            .expect("time");
        let mine = [
            "N0CALL".to_owned(),
            "KK4ODA".to_owned(),
            "N3CALL".to_owned(),
        ];
        let got = alert::hear(
            &raw,
            &mine,
            std::slice::from_ref(circle),
            sent_at,
            &HashSet::new(),
        );
        let Heard::New(frame) = got else {
            panic!("{}: heard as {got:?}", text(f, "name"));
        };
        assert_eq!(hex(&frame.tag), text(f, "tag_hex"));
        let again = match frame.re {
            Some(re) => {
                let answered = answerable
                    .iter()
                    .find(|a| a.tag == re)
                    .expect("its alert or report");
                alert::answer(
                    circle,
                    answered,
                    frame.kind,
                    &frame.from,
                    frame.time,
                    frame.text.as_deref(),
                )
            }
            None if frame.kind == Kind::Report => alert::report(
                circle,
                &frame.from,
                frame.to.as_deref(),
                frame.time,
                frame.form.as_ref().expect("a report's form"),
            ),
            None => alert::make(
                circle,
                &Draft {
                    kind: Kind::Alert,
                    from: &frame.from,
                    to: frame.to.as_deref(),
                    time: frame.time,
                    text: frame.text.as_deref(),
                    re: None,
                    form: None,
                },
            ),
        };
        assert_eq!(
            hex(&again.expect("made")),
            text(f, "hex"),
            "{}",
            text(f, "name")
        );
        if matches!(frame.kind, Kind::Alert | Kind::Report) {
            answerable.push(frame);
        }
    }
}

/// RP-8 §4, §5: what each station makes of each broadcast, and what it sends at once by itself.
#[test]
fn alert_hearing() {
    use radiopost::alert::{self, Circle};
    use std::collections::HashSet;
    let file = vectors("alerts.json");
    let circles = alert_circles_of(&file);
    for h in file["hearing"].as_array().expect("hearing") {
        let what = text(h, "what");
        let mine: Vec<String> = h["station"]
            .as_array()
            .expect("callsigns")
            .iter()
            .map(|c| c.as_str().expect("a callsign").to_owned())
            .collect();
        let known: Vec<Circle> = h["circles"]
            .as_array()
            .expect("circles")
            .iter()
            .map(|n| circles[n.as_str().expect("a name")].clone())
            .collect();
        let heard: HashSet<[u8; 8]> = h["heard"]
            .as_array()
            .expect("tags")
            .iter()
            .map(|t| array(&unhex(t.as_str().expect("hex"))))
            .collect();
        let now = h["now"].as_u64().expect("now");
        let got = alert::hear(&bytes(h, "hex"), &mine, &known, now, &heard);
        assert_eq!(got.verdict(), text(h, "expect"), "{what}");
        assert_eq!(
            got.answer_at_once().map(alert::Kind::name),
            h["answer"].as_str(),
            "{what}: answered at once"
        );
    }
}

#[test]
fn a_device_grant_is_made_and_read_as_rp5_says() {
    let keys = keys();
    let file = vectors("api.json");
    let g = &file["grant"];
    let creds = vectors("credentials.json");
    let cred = creds["credentials"]
        .as_array()
        .expect("credentials")
        .iter()
        .find(|c| c["name"] == g["credential"])
        .expect("the granting credential");
    let credential = bytes(cred, "credential_hex");
    let granting = keys.signing(text(g, "granting_device"));
    let made = radiopost::grant::Grant::make(
        &credential,
        array(&bytes(g, "id_hex")),
        g["expires"].as_u64().expect("expires"),
        text(g, "base_url"),
        &granting,
    );
    assert_eq!(made.body(), bytes(g, "body_hex"), "the body");
    assert_eq!(
        crypto::signed_input(context::DEVICE_GRANT, &made.body()),
        bytes(g, "signed_input_hex"),
        "the signed input"
    );
    assert_eq!(made.encode(), bytes(g, "grant_hex"), "the grant");
    assert_eq!(made.text(), text(g, "grant"), "its text");
    let read = radiopost::grant::Grant::from_text(text(g, "grant")).expect("reads");
    assert_eq!(read, made);
    assert!(read.signed_by(&granting.verifying_key().to_bytes()));
    let device = keys.signing(text(g, "device"));
    assert_eq!(
        device.verifying_key().to_bytes().to_vec(),
        bytes(g, "device_public_hex")
    );
    let enroll_in = [text(g, "grant").as_bytes(), text(g, "base_url").as_bytes()].concat();
    assert_eq!(
        crypto::signed_input(context::API_ENROLL, &enroll_in),
        bytes(g, "enroll_signed_input_hex")
    );
    assert_eq!(
        crypto::sign(context::API_ENROLL, &enroll_in, &device).to_vec(),
        bytes(g, "enroll_signature_hex")
    );
}

#[test]
fn enrolling_by_radio_as_rp1_and_rp3_say() {
    let file = vectors("applications-radio.json");
    for f in file["fingerprints"].as_array().expect("fingerprints") {
        let public = array(&bytes(f, "public_hex"));
        assert_eq!(crypto::fingerprint(&public), text(f, "fingerprint"));
        assert_eq!(hex(&crypto::kid(&public)), text(f, "kid_hex"));
        // RP-1 §7.6: the first two groups are the key ID
        assert!(
            crypto::fingerprint(&public)
                .replace(' ', "")
                .starts_with(text(f, "kid_hex"))
        );
    }
    let tags = file["tags"].as_array().expect("tags");
    for t in tags {
        let device = array(&bytes(t, "device_hex"));
        let tag = crypto::code_tag(
            text(t, "code"),
            &device,
            text(t, "address"),
            text(t, "operator"),
        );
        assert_eq!(hex(&tag), text(t, "tag_hex"), "{t}");
    }
    let pdus = file["pdus"].as_array().expect("pdus");
    assert_eq!(pdus.len(), 6);
    for p in pdus {
        let name = text(p, "name");
        let raw = bytes(p, "pdu_hex");
        let value = cbor::decode(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(value.encode().expect("encodes"), raw, "{name}");
        assert_eq!(
            pdu::frame(&value).expect("frames"),
            bytes(p, "frame_hex"),
            "{name}"
        );
        let back = pdu::unframe(&bytes(p, "frame_hex")).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let kind = pdu::kind_of(&back).expect("a known type");
        let get = |k: i64| value.get(k);
        if name.starts_with("APPLY,") {
            assert_eq!(kind, pdu::kind::APPLY, "{name}");
            let Some(device) = get(7).and_then(cbor::Value::as_bytes) else {
                continue; // asking after an application carries no key
            };
            let device = array(device);
            let (address, operator) = (
                get(4).and_then(cbor::Value::as_text).expect("address"),
                get(5).and_then(cbor::Value::as_text).expect("operator"),
            );
            let gateway = get(2).and_then(cbor::Value::as_text).expect("gateway");
            let signature = get(8).and_then(cbor::Value::as_bytes).expect("signature");
            let signed = crypto::apply_signed(gateway, address, operator);
            assert!(
                crypto::verify(context::APPLY_RADIO, &signed, signature, &device),
                "{name}"
            );
            if let Some(tag) = get(9).and_then(cbor::Value::as_bytes) {
                // the code the operator made in the story, for this account
                let code = file["story"]
                    .as_array()
                    .expect("story")
                    .iter()
                    .filter(|e| e["request"]["path"] == "/office/codes")
                    .filter(|e| e["request"]["body"]["address"] == address)
                    .find_map(|e| e["response"]["body"]["code"].as_str())
                    .expect("a code for the tagged account");
                let made = crypto::code_tag(code, &device, address, operator);
                assert_eq!(made.as_slice(), tag, "{name}");
            }
        } else {
            assert_eq!(kind, pdu::kind::APPLIED, "{name}");
        }
    }
    // a type past APPLIED is still unknown (RP-3 §4)
    let unknown = cbor::Value::int_map(vec![(0, cbor::Value::Uint(14))]);
    assert!(pdu::kind_of(&unknown).is_none());
}
