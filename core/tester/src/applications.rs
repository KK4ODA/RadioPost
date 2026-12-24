// SPDX-License-Identifier: MIT OR Apache-2.0
//! G-11, applications by radio (RP-3 §5.11, §5.12; RP-5 §6.11): the tester calls the gateway
//! with no credential and sends `APPLY`, built here from RP-3's table with the core library's
//! encodings and none of the session engines, and judges each `APPLIED` or `ERROR`.

use ed25519_dalek::SigningKey;
use radiopost::cbor::Value;
use radiopost::credential::{self, PostOfficeKey, Trust, flags};
use radiopost::crypto::{self, context};
use radiopost::pdu::kind;
use radiopost::session::VERSION;

use crate::gateway::{GATEWAY, Run, bytes_of, check_error, kind_of};
use crate::harness::{Outcome, Peer, new_key, now};

/// An application by radio: the new device's key, the account and, with a code, its tag.
struct Asking<'a> {
    address: &'a str,
    operator: &'a str,
    name: Option<&'a str>,
    code: Option<&'a str>,
    device: SigningKey,
}

impl Asking<'_> {
    /// RP-3 §5.11: keys 1 to 8, and 9 with a code; signed over the gateway called.
    fn pdu(&self, gateway: &str) -> Value {
        let device = self.device.verifying_key().to_bytes();
        let signed = format!("{}\n{}\n{gateway}", self.address, self.operator);
        let signature = crypto::sign(context::APPLY_RADIO, signed.as_bytes(), &self.device);
        let mut entries = vec![
            (0, Value::Uint(kind::APPLY)),
            (
                1,
                Value::Array(vec![Value::Uint(VERSION), Value::Uint(VERSION)]),
            ),
            (2, Value::text(gateway)),
            (3, Value::text("WD5EMA")),
            (4, Value::text(self.address)),
            (5, Value::text(self.operator)),
        ];
        if let Some(name) = self.name {
            entries.push((6, Value::text(name)));
        }
        entries.push((7, Value::Bytes(device.to_vec())));
        entries.push((8, Value::Bytes(signature.to_vec())));
        if let Some(code) = self.code {
            let tag = crypto::code_tag(code, &device, self.address, self.operator);
            entries.push((9, Value::Bytes(tag.to_vec())));
        }
        Value::int_map(entries)
    }
}

/// RP-3 §5.11: asking after an application by its ID alone.
fn asking_after(id: &[u8]) -> Value {
    Value::int_map(vec![
        (0, Value::Uint(kind::APPLY)),
        (
            1,
            Value::Array(vec![Value::Uint(VERSION), Value::Uint(VERSION)]),
        ),
        (2, Value::text(GATEWAY)),
        (3, Value::text("WD5EMA")),
        (10, Value::Bytes(id.to_vec())),
    ])
}

/// The gateway's one answer to `pdu`, and its hang-up waited for (RP-3 §5.12: the caller hangs
/// up after `APPLIED` or `ERROR`, so the tester does).
fn answer_to(peer: &mut Peer, pdu: &Value) -> Result<Value, String> {
    let p = Run::first_answer(peer, pdu)?;
    peer.hang_up();
    Ok(p)
}

/// An `APPLIED` of `status`, with its 16-byte ID, the gateway's time and at least one key.
fn expect_applied(p: &Value, status: u64) -> Result<Vec<u8>, String> {
    if kind_of(p) != kind::APPLIED {
        return Err(format!(
            "{} where APPLIED was due (RP-3 §5.12)",
            p.diagnostic()
        ));
    }
    let got = p.get(1).and_then(Value::as_u64);
    if got != Some(status) {
        return Err(format!("APPLIED status {got:?} where {status} was due"));
    }
    let id = bytes_of(p.get(2));
    if id.len() != 16 {
        return Err(format!(
            "APPLIED's application is {} bytes, not 16",
            id.len()
        ));
    }
    if p.get(8).and_then(Value::as_u64).is_none() {
        return Err("APPLIED without the gateway's time (key 8)".into());
    }
    if keys_of(p).is_empty() {
        return Err("APPLIED with no post office key (key 6)".into());
    }
    if status == 0 && p.get(3).and_then(Value::as_u64).is_none() {
        return Err("a pending APPLIED without expires (key 3)".into());
    }
    Ok(id)
}

fn keys_of(p: &Value) -> Vec<[u8; 32]> {
    p.get(6)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|k| k.as_bytes().and_then(|b| <[u8; 32]>::try_from(b).ok()))
                .collect()
        })
        .unwrap_or_default()
}

/// RP-3 §5.12: the credential checks against the keys `APPLIED` carries, and names the account,
/// the callsign and the device that applied.
fn check_credential(p: &Value, asking: &Asking<'_>) -> Outcome {
    let cred = bytes_of(p.get(4));
    if cred.is_empty() {
        return Err("an approved APPLIED without the credential (key 4)".into());
    }
    let domain = asking.address.rsplit_once('@').map_or("", |(_, d)| d);
    let mut trust = Trust::default();
    trust.keys.insert(
        domain.to_owned(),
        keys_of(p)
            .into_iter()
            .map(|public| PostOfficeKey {
                public,
                not_before: 0,
                not_after: u64::MAX,
            })
            .collect(),
    );
    let body = credential::verify(&cred, &trust, now(), flags::SEND).map_err(|r| {
        format!(
            "the credential does not check against APPLIED's keys: {}",
            r.code.name()
        )
    })?;
    if body.address != asking.address
        || body.operator != asking.operator
        || body.device != asking.device.verifying_key().to_bytes()
    {
        return Err(format!(
            "the credential names {} ({}) and another device, not the application's",
            body.address, body.operator
        ));
    }
    Ok(())
}

impl Run<'_> {
    /// G-11: applications by radio, each answered with `APPLIED` or the right `ERROR`.
    ///
    /// # Errors
    ///
    /// The first deviation found.
    pub fn g11(&mut self, transcript: &mut Vec<String>) -> Outcome {
        let (office, _adapter, _gw, mut peer) = self.world("G-11")?;
        let result = (|| -> Outcome {
            let code = {
                let mut o = office.office();
                o.at(now());
                let code = o.new_code();
                o.add_code_for(
                    &code,
                    "ruth@radiopost.org",
                    "N7CALL",
                    flags::SEND | flags::RECEIVE,
                    7 * 86_400,
                );
                code
            };
            // a code's tag: approved in the same call
            peer.transcript
                .push("— an application with a code's tag".into());
            let ruth = Asking {
                address: "ruth@radiopost.org",
                operator: "N7CALL",
                name: None,
                code: Some(&code),
                device: new_key(),
            };
            let p = answer_to(&mut peer, &ruth.pdu(GATEWAY))?;
            let id = expect_applied(&p, 1)?;
            check_credential(&p, &ruth)?;
            // asked after by its ID: approved, with the credential again
            peer.transcript.push("— asking after it".into());
            let p = answer_to(&mut peer, &asking_after(&id))?;
            expect_applied(&p, 1)?;
            check_credential(&p, &ruth)?;
            // the same code again from another device: the code is spent (RP-5 §6.11)
            peer.transcript
                .push("— the code again, from another device".into());
            let again = Asking {
                device: new_key(),
                ..ruth
            };
            let p = answer_to(&mut peer, &again.pdu(GATEWAY))?;
            check_error(&p, "not-authorized")?;
            // an APPLY that both applies and asks after: malformed
            peer.transcript
                .push("— an APPLY that applies and asks after".into());
            let mut both = again.pdu(GATEWAY);
            if let Value::Map(entries) = &mut both {
                entries.push((Value::Uint(10), Value::Bytes(id.clone())));
            }
            let p = answer_to(&mut peer, &both)?;
            check_error(&p, "malformed")?;
            // signed for another gateway: the post office refuses the signature
            peer.transcript.push("— signed for another gateway".into());
            let lena = Asking {
                address: "lena@radiopost.org",
                operator: "N6CALL",
                name: Some("Lena Example"),
                code: None,
                device: new_key(),
            };
            office.office().config.applications_open = true;
            let p = answer_to(&mut peer, &lena.pdu("N9CALL-1"))?;
            check_error(&p, "signature-invalid")?;
            // four applications without a code from one callsign wait; the fifth is turned away
            for n in 1..=5 {
                let address = format!("lena{n}@radiopost.org");
                peer.transcript
                    .push(format!("— application {n} from N6CALL, no code"));
                let asking = Asking {
                    address: &address,
                    device: new_key(),
                    ..lena
                };
                let p = answer_to(&mut peer, &asking.pdu(GATEWAY))?;
                if n < 5 {
                    expect_applied(&p, 0).map_err(|e| format!("application {n}: {e}"))?;
                } else {
                    check_error(&p, "busy").map_err(|e| {
                        format!(
                            "a fifth application within an hour from one callsign: {e} (RP-3 §5.11)"
                        )
                    })?;
                }
            }
            Ok(())
        })();
        transcript.append(&mut peer.transcript);
        result
    }
}
