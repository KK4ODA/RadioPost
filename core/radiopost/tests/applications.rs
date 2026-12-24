// SPDX-License-Identifier: MIT OR Apache-2.0
//! The gateway engine passing applications by radio on (RP-3 §5.11, §5.12) against
//! `vectors/applications-radio.json`: each `APPLY` of the file, framed as the caller sends it,
//! must reach the post office as the story's request body, and the story's answer must come back
//! as the file's `APPLIED`, byte for byte.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use radiopost::cbor::{self, Value};
use radiopost::session::Caps;
use radiopost::session::gateway::{
    APPLICATIONS_AN_HOUR, Applications, Gateway, GatewayConfig, Note, Refusal, Upstream,
};
use radiopost::{ContentId, ErrorCode};
use serde_json::Value as Json;

fn vectors() -> Json {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vectors/applications-radio.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the vector file")).expect("JSON")
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

/// The post office as the story answers it: each request the engine makes is kept, and answered
/// with the story's response to the same method and path.
struct Story {
    answers: HashMap<(String, String, String), Json>,
    asked: Arc<Mutex<Vec<(String, String, Json)>>>,
}

impl Story {
    fn answer(&self, method: &str, path: &str, body: Json) -> Json {
        let who = body["as"].as_str().unwrap_or_default().to_owned();
        self.asked
            .lock()
            .expect("log")
            .push((method.to_owned(), path.to_owned(), body));
        let r = &self.answers[&(method.to_owned(), path.to_owned(), who)];
        r["body"].clone()
    }
}

impl Upstream for Story {
    fn open(&mut self, _body: &Json) -> Result<Json, ErrorCode> {
        panic!("an application opens no session at the post office")
    }
    fn fetch(&mut self, _serial: u64) -> Result<Vec<u8>, ErrorCode> {
        panic!("nothing is fetched")
    }
    fn hand_in(
        &mut self,
        _messages: &[(ContentId, Vec<u8>)],
    ) -> Result<Vec<Result<(), ErrorCode>>, ErrorCode> {
        panic!("nothing is handed in")
    }
    fn picked_up(&mut self, _serials: &[u64]) -> Result<(), ErrorCode> {
        panic!("nothing is picked up")
    }
    fn files(&mut self, _asked: &[(u64, Vec<u8>)]) -> Result<(), ErrorCode> {
        panic!("no files are asked for")
    }
    fn close(&mut self) {}
    fn radio_apply(&mut self, body: &Json) -> Result<Json, Refusal> {
        Ok(self.answer("POST", "/radio-applications", body.clone()))
    }
    fn application(&mut self, id: &str) -> Result<Json, Refusal> {
        Ok(self.answer("GET", &format!("/applications/{id}"), Json::Null))
    }
}

/// The story's answers to the gateway, by method, path and the body's `as` (two applications
/// go to one path).
fn answers(v: &Json) -> HashMap<(String, String, String), Json> {
    v["story"]
        .as_array()
        .expect("story")
        .iter()
        .filter(|s| s["who"] == "KK4ODA-1")
        .filter_map(|s| {
            let r = s.get("request")?;
            Some((
                (
                    r["method"].as_str()?.to_owned(),
                    r["path"].as_str()?.to_owned(),
                    r["body"]["as"].as_str().unwrap_or_default().to_owned(),
                ),
                s["response"].clone(),
            ))
        })
        .collect()
}

fn pdu(v: &Json, name: &str) -> Json {
    v["pdus"]
        .as_array()
        .expect("pdus")
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("no PDU {name}"))
        .clone()
}

fn taking(v: &Json) -> Applications {
    let public = v["fingerprints"]
        .as_array()
        .expect("fingerprints")
        .iter()
        .find(|f| f["key"] == "po:radiopost.org")
        .expect("the post office's key");
    Applications {
        domain: "radiopost.org".into(),
        keys: vec![
            unhex(public["public_hex"].as_str().expect("hex"))
                .try_into()
                .expect("32"),
        ],
        api: Some("https://po.radiopost.org/rp/v1".into()),
        recent: Vec::new(),
    }
}

fn gateway(time: u64, story: Story, taking: Option<Applications>) -> Gateway {
    let cfg = GatewayConfig {
        callsign: "KK4ODA-1".into(),
        time,
        session_id: [7; 8],
        challenge: [0; 16],
        caps: Caps {
            compression: vec![0, 1],
            max_pdu: 4096,
            renew: false,
        },
        piece: 960,
        credentials: Vec::new(),
        uploads: HashMap::new(),
        refused: Vec::new(),
    };
    let story = Mutex::new(Some(story));
    let g = Gateway::new(
        cfg,
        Box::new(move |domain| {
            assert_eq!(domain, "radiopost.org", "only its own post office is asked");
            let s = story
                .lock()
                .expect("story")
                .take()
                .expect("asked once a session");
            Ok(Box::new(s))
        }),
        Box::new(|_| true),
    );
    match taking {
        Some(t) => g.taking_applications(t),
        None => g,
    }
}

/// `APPLIED`'s time (key 8), the gateway's clock when it answered.
fn time_of(applied: &[u8]) -> u64 {
    let v = radiopost::pdu::unframe(applied).expect("a frame");
    v.get(8).and_then(Value::as_u64).expect("key 8")
}

#[test]
fn the_gateway_passes_each_application_on_as_rp3_and_rp5_say() {
    let v = vectors();
    let cases = [
        (
            "APPLY, a new application",
            "APPLIED, pending",
            "POST",
            "/radio-applications",
        ),
        (
            "APPLY, asking after an application",
            "APPLIED, approved",
            "GET",
            "/applications/ap_62CHFQFl-EAMwn5t3dpuxQ",
        ),
        (
            "APPLY, with a code's tag",
            "APPLIED, approved at once",
            "POST",
            "/radio-applications",
        ),
    ];
    let story = v["story"].as_array().expect("story");
    for (apply, applied, method, path) in cases {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let office = Story {
            answers: answers(&v),
            asked: asked.clone(),
        };
        let want = unhex(pdu(&v, applied)["frame_hex"].as_str().expect("hex"));
        let mut g = gateway(time_of(&want), office, Some(taking(&v)));
        g.receive(&unhex(pdu(&v, apply)["frame_hex"].as_str().expect("hex")));
        let wrote = g.transmit().expect("APPLIED due");
        assert_eq!(cbor::hex(&wrote), cbor::hex(&want), "{apply}");
        assert_eq!(g.transmit(), None, "{apply}: nothing after APPLIED");
        let asked = asked.lock().expect("log");
        assert_eq!(asked.len(), 1, "{apply}: one request");
        let (m, p, body) = &asked[0];
        assert_eq!((m.as_str(), p.as_str()), (method, path), "{apply}");
        if method == "POST" {
            let sent = story
                .iter()
                .find(|s| s["request"]["path"] == path && s["request"]["body"]["as"] == body["as"])
                .expect("the story's request");
            assert_eq!(
                body, &sent["request"]["body"],
                "{apply}: the request's body"
            );
        }
        let new = g
            .take_notes()
            .iter()
            .any(|n| matches!(n, Note::Applied { operator, .. } if operator == "N7CALL" || operator == "N6CALL"));
        assert_eq!(new, method == "POST", "{apply}: a new application is noted");
    }
}

#[test]
fn a_gateway_not_taking_applications_and_a_busy_one_refuse() {
    let v = vectors();
    let frame = unhex(
        pdu(&v, "APPLY, a new application")["frame_hex"]
            .as_str()
            .expect("hex"),
    );
    let refused = |g: &mut Gateway| {
        g.receive(&frame);
        let wrote = g.transmit().expect("ERROR due");
        let e = radiopost::pdu::unframe(&wrote).expect("a frame");
        assert_eq!(
            e.get(0).and_then(Value::as_u64),
            Some(radiopost::pdu::kind::ERROR)
        );
        e.get(1).and_then(Value::as_u64).expect("a code")
    };
    let story = || Story {
        answers: answers(&v),
        asked: Arc::new(Mutex::new(Vec::new())),
    };
    let mut g = gateway(1_794_494_431, story(), None);
    assert_eq!(
        refused(&mut g),
        u64::from(ErrorCode::RefusedByPolicy.code())
    );
    let mut t = taking(&v);
    t.recent = vec![("N7CALL".into(), 1_794_494_000); APPLICATIONS_AN_HOUR];
    let mut g = gateway(1_794_494_431, story(), Some(t.clone()));
    assert_eq!(refused(&mut g), u64::from(ErrorCode::Busy.code()));
    t.recent = vec![("N7CALL".into(), 1_794_494_431 - 3600); APPLICATIONS_AN_HOUR];
    let mut g = gateway(1_794_494_431, story(), Some(t));
    g.receive(&frame);
    let wrote = g.transmit().expect("APPLIED due");
    let a = radiopost::pdu::unframe(&wrote).expect("a frame");
    assert_eq!(
        a.get(0).and_then(Value::as_u64),
        Some(radiopost::pdu::kind::APPLIED),
        "an hour on, it is taken again"
    );
}

fn seed(label: &str) -> ed25519_dalek::SigningKey {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vectors/keys.json");
    let keys: Json =
        serde_json::from_str(&std::fs::read_to_string(path).expect("keys.json")).expect("JSON");
    let k = keys["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .find(|k| k["label"] == label)
        .expect("the key");
    let seed: [u8; 32] = unhex(k["seed_hex"].as_str().expect("hex"))
        .try_into()
        .expect("32");
    ed25519_dalek::SigningKey::from_bytes(&seed)
}

/// The story's code for Lena, made at the operator's desk.
fn lenas_code(v: &Json) -> String {
    v["story"]
        .as_array()
        .expect("story")
        .iter()
        .find(|s| s["request"]["path"] == "/office/codes")
        .and_then(|s| s["response"]["body"]["code"].as_str())
        .expect("a code")
        .to_owned()
}

#[test]
fn the_applicant_writes_each_apply_and_reads_each_applied_as_rp3_says() {
    use radiopost::session::applicant::{Applicant, ApplyConfig, ApplyEvent, Asking};
    let v = vectors();
    let ruth = seed("device:ruth");
    let lena = seed("device:lena");
    let id: [u8; 16] = unhex("eb6087150165f8400cc27e6dddda6ec5")
        .try_into()
        .expect("16");
    let calls = [
        (
            "APPLY, a new application",
            "N7CALL",
            Asking::New {
                address: "ruth@radiopost.org".into(),
                operator: "N7CALL".into(),
                name: Some("Ruth Bell".into()),
                code: None,
                device: Box::new(ruth.clone()),
            },
            "APPLIED, pending",
        ),
        (
            "APPLY, asking after an application",
            "N7CALL",
            Asking::After(id),
            "APPLIED, approved",
        ),
        (
            "APPLY, with a code's tag",
            "N6CALL",
            Asking::New {
                address: "lena@radiopost.org".into(),
                operator: "N6CALL".into(),
                name: None,
                code: Some(lenas_code(&v)),
                device: Box::new(lena.clone()),
            },
            "APPLIED, approved at once",
        ),
    ];
    let fingerprint = v["fingerprints"]
        .as_array()
        .expect("fingerprints")
        .iter()
        .find(|f| f["key"] == "po:radiopost.org")
        .and_then(|f| f["fingerprint"].as_str())
        .expect("a fingerprint")
        .to_owned();
    for (apply, as_call, asking, applied) in calls {
        let mut a = Applicant::new(ApplyConfig {
            gateway: "KK4ODA-1".into(),
            as_call: as_call.into(),
            asking,
        });
        let want = pdu(&v, apply)["frame_hex"]
            .as_str()
            .expect("hex")
            .to_owned();
        assert_eq!(cbor::hex(&a.opening()), want, "{apply}");
        let answer = unhex(pdu(&v, applied)["frame_hex"].as_str().expect("hex"));
        let events = a.receive(&answer);
        assert!(a.is_over(), "{applied}: the caller hangs up");
        let [ApplyEvent::Applied(got)] = events.as_slice() else {
            panic!("{applied}: {events:?}");
        };
        if got.status == 0 {
            assert_eq!(got.id_text(), "ap_62CHFQFl-EAMwn5t3dpuxQ");
            assert!(got.credential.is_none() && got.expires.is_some());
            continue;
        }
        let (device, address, operator) = if as_call == "N7CALL" {
            (&ruth, "ruth@radiopost.org", "N7CALL")
        } else {
            (&lena, "lena@radiopost.org", "N6CALL")
        };
        let device = device.verifying_key().to_bytes();
        let checked = got
            .check(&device, address, operator, got.time)
            .expect("the credential checks");
        assert_eq!(checked.fingerprint, fingerprint, "{applied}");
        assert!(
            got.check(&[0; 32], address, operator, got.time).is_err(),
            "{applied}: another device's credential is refused"
        );
        let mut forged = got.clone();
        forged.keys = vec![[9; 32]];
        assert!(
            forged.check(&device, address, operator, got.time).is_err(),
            "{applied}: a credential no handed-over key signed is refused"
        );
    }
}

#[test]
fn an_older_gateway_answering_malformed_takes_no_applications() {
    use radiopost::session::applicant::{Applicant, ApplyConfig, ApplyEvent, Asking};
    let mut a = Applicant::new(ApplyConfig {
        gateway: "KK4ODA-1".into(),
        as_call: "N7CALL".into(),
        asking: Asking::After([1; 16]),
    });
    let error = Value::int_map(vec![
        (0, Value::Uint(radiopost::pdu::kind::ERROR)),
        (1, Value::Uint(u64::from(ErrorCode::Malformed.code()))),
    ]);
    let events = a.receive(&radiopost::pdu::frame(&error).expect("a frame"));
    assert_eq!(events, vec![ApplyEvent::NotTaken]);
    assert!(a.is_over());
}
