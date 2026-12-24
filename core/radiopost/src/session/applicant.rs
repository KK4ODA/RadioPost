// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-3 §5.11 and §5.12: the applicant's side of a session with no credential. The caller sends
//! one `APPLY` in place of `HELLO` and the gateway answers one `APPLIED` or an `ERROR`; then the
//! caller hangs up. Sans-IO: the device key, the code and the clock come in through
//! [`ApplyConfig`].
//!
//! What comes back is checked here ([`Applied::check`]) but trusted by nobody until the user has
//! compared the signing key's fingerprint (RP-1 §7.6) with the station's card or its operator's
//! word: off the Internet there is no DNS to find the key by.

use ed25519_dalek::SigningKey;

use crate::ErrorCode;
use crate::cbor::Value;
use crate::credential::{self, Body, PostOfficeKey, Trust};
use crate::crypto::{self, context};
use crate::pdu::{self, Deframer, kind};

use super::VERSION;

/// What the application asks.
#[derive(Clone, Debug)]
pub enum Asking {
    /// A new application, from this device's key.
    New {
        /// The account asked for.
        address: String,
        /// The callsign it is for.
        operator: String,
        /// The applicant's name; required without a code (RP-3 §5.11).
        name: Option<String>,
        /// A code the post office's operator gave, proven by its tag and never sent.
        code: Option<String>,
        /// This device's key, whose public half the credential will name.
        device: Box<SigningKey>,
    },
    /// What became of an application made earlier, by its ID.
    After([u8; 16]),
}

/// An applicant's call.
#[derive(Clone, Debug)]
pub struct ApplyConfig {
    /// The gateway called.
    pub gateway: String,
    /// The callsign the caller sends as (`APPLY` key 3).
    pub as_call: String,
    /// What it asks.
    pub asking: Asking,
}

/// The gateway's answer (RP-3 §5.12), as it came, unchecked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// 0 pending, 1 approved, 2 declined, 3 postcard (RP-5 §6.7).
    pub status: u64,
    /// The application's ID, to ask after it.
    pub application: [u8; 16],
    /// When the post office forgets a pending application.
    pub expires: Option<u64>,
    /// The credential, when approved.
    pub credential: Option<Vec<u8>>,
    /// For the applicant: why, or what to do next.
    pub text: Option<String>,
    /// The post office's keys, as the gateway holds them.
    pub keys: Vec<[u8; 32]>,
    /// The post office's base URL.
    pub api: Option<String>,
    /// The gateway's clock.
    pub time: u64,
}

/// A credential that checked against the keys `APPLIED` carried: what the user is asked to
/// accept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The credential's body.
    pub body: Body,
    /// The key that signed it, which is the one the user compares.
    pub key: [u8; 32],
    /// Its fingerprint, as the user reads it (RP-1 §7.6).
    pub fingerprint: String,
}

impl Applied {
    /// The application's ID as RP-5 writes it (`ap_…`).
    #[must_use]
    pub fn id_text(&self) -> String {
        format!("ap_{}", crate::base64url::encode(&self.application))
    }

    /// RP-3 §5.12: the credential is for this device, account and callsign, and one of the keys
    /// the gateway handed over signed it (RP-1 §5, at `now`).
    ///
    /// # Errors
    ///
    /// No credential, or one that does not check, said in words.
    pub fn check(
        &self,
        device: &[u8; 32],
        address: &str,
        operator: &str,
        now: u64,
    ) -> Result<Checked, String> {
        let bytes = self.credential.as_ref().ok_or("no credential came")?;
        let cred = credential::Credential::decode(bytes).ok_or("what came is not a credential")?;
        let body = &cred.body;
        if &body.device != device {
            return Err("the credential is for another device's key".into());
        }
        if !crate::address::same(&body.address, address)
            || !body.operator.eq_ignore_ascii_case(operator)
        {
            return Err(format!(
                "the credential is for {} ({}), not what was asked",
                body.address, body.operator
            ));
        }
        let key = self
            .keys
            .iter()
            .find(|k| crypto::kid(k) == cred.sign1.kid)
            .ok_or("none of the keys the gateway handed over signed the credential")?;
        let mut trust = Trust::default();
        trust.keys.insert(
            body.domain(),
            vec![PostOfficeKey {
                public: *key,
                not_before: 0,
                not_after: u64::MAX,
            }],
        );
        let body = credential::verify(bytes, &trust, now, 0)
            .map_err(|r| format!("the credential does not check: {}", r.code.name()))?;
        Ok(Checked {
            body,
            key: *key,
            fingerprint: crypto::fingerprint(key),
        })
    }
}

/// What the call came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyEvent {
    /// The gateway answered.
    Applied(Applied),
    /// The gateway or its post office refused, with RP-3 §6's code.
    Refused {
        /// The code.
        code: ErrorCode,
        /// The text, when one came.
        text: Option<String>,
    },
    /// The gateway did not know `APPLY`: it answered `malformed` to the first PDU, as RP-3 §2
    /// has an older gateway do. It does not take applications by radio.
    NotTaken,
    /// The link went before an answer.
    Broken,
}

/// The applicant's engine: one `APPLY` out, one answer in.
#[derive(Debug)]
pub struct Applicant {
    cfg: ApplyConfig,
    stream: Deframer,
    over: bool,
}

impl Applicant {
    /// An applicant for one call.
    #[must_use]
    pub fn new(cfg: ApplyConfig) -> Self {
        Applicant {
            cfg,
            stream: Deframer::new(),
            over: false,
        }
    }

    /// The `APPLY` PDU (RP-3 §5.11), unframed.
    #[must_use]
    pub fn apply_pdu(&self) -> Value {
        let mut entries = vec![
            (0, Value::Uint(kind::APPLY)),
            (
                1,
                Value::Array(vec![Value::Uint(VERSION), Value::Uint(VERSION)]),
            ),
            (2, Value::text(&self.cfg.gateway)),
            (3, Value::text(&self.cfg.as_call)),
        ];
        match &self.cfg.asking {
            Asking::After(id) => entries.push((10, Value::bytes(id))),
            Asking::New {
                address,
                operator,
                name,
                code,
                device,
            } => {
                let public = device.verifying_key().to_bytes();
                let signed = crypto::apply_signed(&self.cfg.gateway, address, operator);
                let signature = crypto::sign(context::APPLY_RADIO, &signed, device);
                entries.push((4, Value::text(address)));
                entries.push((5, Value::text(operator)));
                if let Some(n) = name {
                    entries.push((6, Value::text(n)));
                }
                entries.push((7, Value::bytes(&public)));
                entries.push((8, Value::bytes(&signature)));
                if let Some(c) = code {
                    entries.push((
                        9,
                        Value::bytes(&crypto::code_tag(c, &public, address, operator)),
                    ));
                }
            }
        }
        Value::int_map(entries)
    }

    /// The first transmission: the framed `APPLY`.
    #[must_use]
    pub fn opening(&self) -> Vec<u8> {
        pdu::frame(&self.apply_pdu()).unwrap_or_default()
    }

    /// Bytes the link delivered.
    pub fn receive(&mut self, bytes: &[u8]) -> Vec<ApplyEvent> {
        if self.over {
            return Vec::new();
        }
        self.stream.push(bytes);
        let Some(next) = self.stream.next(pdu::MIN_MAX_PDU.max(4096)) else {
            return Vec::new();
        };
        self.over = true;
        let Ok(pdu) = next else {
            return vec![ApplyEvent::Refused {
                code: ErrorCode::Malformed,
                text: Some("the gateway's answer did not decode".into()),
            }];
        };
        vec![answer(&pdu)]
    }

    /// Whether the call is done: the caller hangs up (RP-3 §5.12).
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.over
    }

    /// The link went.
    pub fn link_broken(&mut self) -> Vec<ApplyEvent> {
        if self.over {
            return Vec::new();
        }
        self.over = true;
        vec![ApplyEvent::Broken]
    }
}

fn answer(pdu: &Value) -> ApplyEvent {
    match pdu::kind_of(pdu) {
        Some(kind::APPLIED) => applied(pdu).map_or(
            ApplyEvent::Refused {
                code: ErrorCode::Malformed,
                text: Some("the gateway's APPLIED is not as RP-3 §5.12 says".into()),
            },
            ApplyEvent::Applied,
        ),
        Some(kind::ERROR) => {
            let code = pdu
                .get(1)
                .and_then(Value::as_u64)
                .and_then(ErrorCode::from_code)
                .unwrap_or(ErrorCode::Internal);
            let text = pdu.get(2).and_then(Value::as_text).map(str::to_owned);
            if code == ErrorCode::Malformed {
                ApplyEvent::NotTaken
            } else {
                ApplyEvent::Refused { code, text }
            }
        }
        _ => ApplyEvent::Refused {
            code: ErrorCode::Malformed,
            text: Some("the gateway answered with something other than APPLIED".into()),
        },
    }
}

fn applied(pdu: &Value) -> Option<Applied> {
    let uint = |k| pdu.get(k).and_then(Value::as_u64);
    let status = uint(1).filter(|s| *s <= 3)?;
    let application: [u8; 16] = pdu.get(2)?.as_bytes()?.try_into().ok()?;
    let keys = pdu
        .get(6)?
        .as_array()?
        .iter()
        .map(|k| k.as_bytes()?.try_into().ok())
        .collect::<Option<Vec<[u8; 32]>>>()?;
    let credential = match pdu.get(4) {
        Some(c) => Some(c.as_bytes()?.to_vec()),
        None => None,
    };
    let text = match pdu.get(5) {
        Some(t) => Some(t.as_text()?.to_owned()),
        None => None,
    };
    let api = match pdu.get(7) {
        Some(t) => Some(t.as_text()?.to_owned()),
        None => None,
    };
    if status == 1 && credential.is_none() {
        return None;
    }
    Some(Applied {
        status,
        application,
        expires: uint(3),
        credential,
        text,
        keys,
        api,
        time: uint(8)?,
    })
}
