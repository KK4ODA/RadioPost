// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-5 §6.10: a device grant, which one of an account's devices signs so that a new device can
//! enroll in the same account with no code from the operator.

use ed25519_dalek::SigningKey;

use crate::base64url;
use crate::cbor::{self, Value};
use crate::crypto::{self, context};

/// The longest a grant may last, in seconds from when the post office reads it (RP-5 §6.10).
pub const MOST_S: u64 = 3600;

/// A device grant: the granting device's credential, the grant's ID, when it ends, the post
/// office's base URL, and the granting device's signature over the four.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// The granting device's credential, its bytes (RP-1 §4).
    pub credential: Vec<u8>,
    /// Sixteen random bytes, which name the grant so it is used once.
    pub id: [u8; 16],
    /// When the grant ends, in Unix seconds.
    pub expires: u64,
    /// The base URL of the post office the grant is for.
    pub base_url: String,
    /// The granting device's signature over the body, with `RadioPost-device-grant-v1`.
    pub signature: [u8; 64],
}

fn body_of(credential: &[u8], id: &[u8; 16], expires: u64, base_url: &str) -> Value {
    Value::Map(vec![
        (Value::Uint(1), Value::Uint(1)),
        (Value::Uint(2), Value::bytes(credential)),
        (Value::Uint(3), Value::bytes(id)),
        (Value::Uint(4), Value::Uint(expires)),
        (Value::Uint(5), Value::text(base_url)),
    ])
}

fn encoded(value: &Value) -> Vec<u8> {
    // A map with five distinct keys always encodes.
    value.encode().unwrap_or_default()
}

impl Grant {
    /// A grant made and signed by the device whose key is `key` and whose credential is
    /// `credential`.
    #[must_use]
    pub fn make(
        credential: &[u8],
        id: [u8; 16],
        expires: u64,
        base_url: &str,
        key: &SigningKey,
    ) -> Self {
        let body = encoded(&body_of(credential, &id, expires, base_url));
        Grant {
            credential: credential.to_vec(),
            id,
            expires,
            base_url: base_url.to_owned(),
            signature: crypto::sign(context::DEVICE_GRANT, &body, key),
        }
    }

    /// The body's deterministic CBOR, what the signature is over.
    #[must_use]
    pub fn body(&self) -> Vec<u8> {
        encoded(&body_of(
            &self.credential,
            &self.id,
            self.expires,
            &self.base_url,
        ))
    }

    /// The grant's CBOR: an array of the body and the signature.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        encoded(&Value::Array(vec![
            body_of(&self.credential, &self.id, self.expires, &self.base_url),
            Value::bytes(&self.signature),
        ]))
    }

    /// The grant's text, its CBOR in base64url: what the new device is given.
    #[must_use]
    pub fn text(&self) -> String {
        base64url::encode(&self.encode())
    }

    /// A grant from its CBOR, or `None` when the bytes do not have the form: deterministic CBOR,
    /// exactly the five keys with their types, version 1, a 16-byte ID and a 64-byte signature.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let value = cbor::decode(bytes).ok()?;
        let [body, signature] = value.as_array()? else {
            return None;
        };
        let signature: [u8; 64] = signature.as_bytes()?.try_into().ok()?;
        if body.as_map()?.len() != 5 || body.get(1)?.as_u64()? != 1 {
            return None;
        }
        let credential = body.get(2)?.as_bytes()?.to_vec();
        let id: [u8; 16] = body.get(3)?.as_bytes()?.try_into().ok()?;
        let expires = body.get(4)?.as_u64()?;
        let base_url = body.get(5)?.as_text()?.to_owned();
        Some(Grant {
            credential,
            id,
            expires,
            base_url,
            signature,
        })
    }

    /// A grant from its text, or `None` when it is not one.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Self::decode(&base64url::decode(text.trim())?)
    }

    /// Whether the signature is the device's with public key `public` (its credential's device).
    #[must_use]
    pub fn signed_by(&self, public: &[u8; 32]) -> bool {
        crypto::verify(context::DEVICE_GRANT, &self.body(), &self.signature, public)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grant_reads_back_and_refuses_a_change() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let grant = Grant::make(
            b"credential",
            [1; 16],
            1_800_000_000,
            "https://po.example/",
            &key,
        );
        let back = Grant::from_text(&grant.text()).expect("reads back");
        assert_eq!(back, grant);
        assert!(back.signed_by(&key.verifying_key().to_bytes()));
        let mut other = back.clone();
        other.expires += 1;
        assert!(!other.signed_by(&key.verifying_key().to_bytes()));
        let mut bytes = grant.encode();
        bytes.push(0);
        assert_eq!(Grant::decode(&bytes), None, "a trailing byte");
    }
}
