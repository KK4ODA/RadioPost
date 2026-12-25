// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-0 §5 and §6.3: hashes, key IDs, content IDs, signatures with a context, COSE_Sign1, and the
//! HMAC tags and keyword keys of RP-8's circles.

use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use sha2::{Digest as _, Sha256};

use crate::cbor::Value;

/// RP-0 §9.2: the signature contexts.
pub mod context {
    /// A credential's payload, as COSE external data (RP-1 §4).
    pub const CREDENTIAL: &str = "RadioPost-credential-v1";
    /// A session statement (RP-1 §6).
    pub const SESSION: &str = "RadioPost-session-v1";
    /// A post office API login (RP-5 §3.2).
    pub const API_LOGIN: &str = "RadioPost-api-login-v1";
    /// A new device's enrollment (RP-5 §6.1).
    pub const API_ENROLL: &str = "RadioPost-api-enroll-v1";
    /// A gateway's registration (RP-5 §6.4).
    pub const API_GATEWAY: &str = "RadioPost-api-gateway-v1";
    /// An application for an account, from a new device (RP-5 §6.7).
    pub const API_APPLY: &str = "RadioPost-api-apply-v1";
    /// An application sent by radio, signed over the gateway it is sent through (RP-3 §5.11).
    pub const APPLY_RADIO: &str = "RadioPost-apply-radio-v1";
    /// Not signed: the tag that proves an enrollment code without sending it (RP-3 §5.11).
    pub const APPLY_CODE: &str = "RadioPost-apply-code-v1";
    /// A device's grant to add another device to its account (RP-5 §6.10).
    pub const DEVICE_GRANT: &str = "RadioPost-device-grant-v1";
    /// A post office's placement, as COSE external data (RP-7 §4.2).
    pub const PLACEMENT: &str = "RadioPost-placement-v1";
    /// Not signed: the salt of a circle's key, made from its keyword (RP-8 §2).
    pub const CIRCLE: &str = "RadioPost-circle-v1";
    /// A circle's ID, a tag under its key (RP-8 §2).
    pub const CIRCLE_ID: &str = "RadioPost-circle-id-v1";
    /// An alert's tag, under its circle's key (RP-8 §3).
    pub const ALERT: &str = "RadioPost-alert-v1";
    /// A holding post office asking a user's home post office for the copies of its users'
    /// recent mail (RP-5 §6.12).
    pub const HELD_COPIES: &str = "RadioPost-held-copies-v1";
}

/// SHA-256.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// RP-0 §5: a key's ID, the first 4 bytes of SHA-256 of its 32-byte public key.
#[must_use]
pub fn kid(public: &[u8; 32]) -> [u8; 4] {
    let h = sha256(public);
    [h[0], h[1], h[2], h[3]]
}

/// RP-1 §7.6: a key's fingerprint, the first 8 bytes of SHA-256 of its public key as 16
/// lowercase hex digits in four groups of four (`fbbd 5f5c 4b59 770c`). The first two groups
/// are its key ID, so a fingerprint read aloud checks the key a credential names.
#[must_use]
pub fn fingerprint(public: &[u8; 32]) -> String {
    let h = sha256(public);
    h[..8]
        .chunks(2)
        .map(|pair| format!("{:02x}{:02x}", pair[0], pair[1]))
        .collect::<Vec<_>>()
        .join(" ")
}

/// RP-3 §5.11: what an applicant signs to send an application by radio through `gateway`.
#[must_use]
pub fn apply_signed(gateway: &str, address: &str, operator: &str) -> Vec<u8> {
    format!("{address}\n{operator}\n{gateway}").into_bytes()
}

/// RP-3 §5.11: a code's tag for one device, account and callsign. The code is the key, so the
/// tag proves the code without putting it on the air, and binds it to the device that applies.
#[must_use]
pub fn code_tag(code: &str, device: &[u8; 32], address: &str, operator: &str) -> [u8; 16] {
    let mut data = Vec::with_capacity(32 + address.len() + operator.len() + 1);
    data.extend_from_slice(device);
    data.extend_from_slice(address.as_bytes());
    data.push(b'\n');
    data.extend_from_slice(operator.as_bytes());
    let full = mac(code.as_bytes(), context::APPLY_CODE, &data);
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&full[..16]);
    tag
}

/// A content ID: the first 12 bytes of SHA-256 of a canonical encoding (RP-2 §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentId(pub [u8; 12]);

const BASE32: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

impl ContentId {
    /// The content ID of a canonical encoding.
    #[must_use]
    pub fn of(canonical: &[u8]) -> Self {
        let h = sha256(canonical);
        let mut id = [0u8; 12];
        id.copy_from_slice(&h[..12]);
        ContentId(id)
    }

    /// RP-0 §6.3: base32, lowercase, RFC 4648 alphabet, no padding (20 characters).
    #[must_use]
    pub fn text(&self) -> String {
        let mut bits: u32 = 0;
        let mut held = 0;
        let mut out = String::with_capacity(20);
        for &b in &self.0 {
            bits = (bits << 8) | u32::from(b);
            held += 8;
            while held >= 5 {
                held -= 5;
                out.push(char::from(BASE32[((bits >> held) & 31) as usize]));
            }
        }
        if held > 0 {
            out.push(char::from(BASE32[((bits << (5 - held)) & 31) as usize]));
        }
        out
    }

    /// A content ID from its text, or `None` when the text is not exactly one.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        if text.len() != 20 {
            return None;
        }
        let mut bits: u32 = 0;
        let mut held = 0;
        let mut out = Vec::with_capacity(12);
        for c in text.bytes() {
            let v = BASE32.iter().position(|&a| a == c)?;
            bits = (bits << 5) | u32::try_from(v).ok()?;
            held += 5;
            if held >= 8 {
                held -= 8;
                out.push(u8::try_from((bits >> held) & 0xff).ok()?);
            }
        }
        let id = ContentId(out.try_into().ok()?);
        // Unused low bits must be zero, so that each ID has one text.
        (id.text() == text).then_some(id)
    }

    /// The bytes as a slice.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// A content ID from 12 bytes held in a slice.
    #[must_use]
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        Some(ContentId(bytes.try_into().ok()?))
    }
}

/// RP-0 §5: the bytes a context signature is made over: the context, a zero byte, the data.
#[must_use]
pub fn signed_input(context: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(context.len() + 1 + data.len());
    out.extend_from_slice(context.as_bytes());
    out.push(0);
    out.extend_from_slice(data);
    out
}

/// HMAC-SHA256's inner and outer hashes with `key` taken in (RFC 2104), so a key used many times
/// (PBKDF2's iterations) is padded once.
fn hmac_keyed(key: &[u8]) -> (Sha256, Sha256) {
    let mut block = [0u8; 64];
    if key.len() > block.len() {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    (inner, outer)
}

fn hmac_finish((inner, outer): &(Sha256, Sha256), data: &[u8]) -> [u8; 32] {
    let mut i = inner.clone();
    i.update(data);
    let mut o = outer.clone();
    o.update(i.finalize());
    o.finalize().into()
}

/// HMAC-SHA256 (RFC 2104).
#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    hmac_finish(&hmac_keyed(key), data)
}

/// RP-0 §5: a tag, HMAC-SHA256 under a shared key over the context, a zero byte and the data.
#[must_use]
pub fn mac(key: &[u8], context: &str, data: &[u8]) -> [u8; 32] {
    hmac_sha256(key, &signed_input(context, data))
}

/// PBKDF2 with HMAC-SHA256 (RFC 8018 §5.2), one block: 32 bytes of key.
#[must_use]
pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let keyed = hmac_keyed(password);
    let mut first = salt.to_vec();
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_finish(&keyed, &first);
    let mut out = u;
    for _ in 1..iterations {
        u = hmac_finish(&keyed, &u);
        for (o, b) in out.iter_mut().zip(u) {
            *o ^= b;
        }
    }
    out
}

/// An Ed25519 signature over `data` with a context (RP-0 §5).
#[must_use]
pub fn sign(context: &str, data: &[u8], key: &SigningKey) -> [u8; 64] {
    key.sign(&signed_input(context, data)).to_bytes()
}

/// Whether `signature` is `public`'s over `data` with a context (RP-0 §5).
#[must_use]
pub fn verify(context: &str, data: &[u8], signature: &[u8], public: &[u8; 32]) -> bool {
    verify_raw(&signed_input(context, data), signature, public)
}

fn verify_raw(message: &[u8], signature: &[u8], public: &[u8; 32]) -> bool {
    let Ok(signature) = Signature::from_slice(signature) else {
        return false;
    };
    VerifyingKey::from_bytes(public).is_ok_and(|key| key.verify_strict(message, &signature).is_ok())
}

/// The COSE algorithm identifier of Ed25519 (RFC 9864).
pub const COSE_ED25519: i64 = -19;

/// RP-0 §5: a COSE_Sign1's protected header, exactly `{1: -19, 4: kid}`.
#[must_use]
pub fn protected_header(kid: &[u8; 4]) -> Vec<u8> {
    let header = Value::int_map(vec![(1, Value::int(COSE_ED25519)), (4, Value::bytes(kid))]);
    header.encode().unwrap_or_default()
}

/// RP-0 §5: COSE's `Sig_structure` (RFC 9052 §4.4), the context as external data.
#[must_use]
pub fn to_be_signed(context: &str, protected: &[u8], payload: &[u8]) -> Vec<u8> {
    let structure = Value::Array(vec![
        Value::text("Signature1"),
        Value::bytes(protected),
        Value::bytes(context.as_bytes()),
        Value::bytes(payload),
    ]);
    structure.encode().unwrap_or_default()
}

/// An untagged COSE_Sign1 in RadioPost's form (RP-0 §5), made or opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sign1 {
    /// The signing key's ID, from the protected header.
    pub kid: [u8; 4],
    /// The protected header's bytes.
    pub protected: Vec<u8>,
    /// The payload's bytes.
    pub payload: Vec<u8>,
    /// The signature.
    pub signature: [u8; 64],
}

impl Sign1 {
    /// Sign `payload` with `key`, under `context` (RP-0 §5).
    #[must_use]
    pub fn sign(context: &str, payload: &[u8], key: &SigningKey) -> Self {
        let kid = kid(&key.verifying_key().to_bytes());
        let protected = protected_header(&kid);
        let signature = key
            .sign(&to_be_signed(context, &protected, payload))
            .to_bytes();
        Sign1 {
            kid,
            protected,
            payload: payload.to_vec(),
            signature,
        }
    }

    /// The object's encoding: `[protected, {}, payload, signature]`.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        Value::Array(vec![
            Value::bytes(&self.protected),
            Value::Map(vec![]),
            Value::bytes(&self.payload),
            Value::bytes(&self.signature),
        ])
        .encode()
        .unwrap_or_default()
    }

    /// Open an object, or `None` if it is not in RadioPost's form: any other algorithm or header,
    /// an unprotected header that is not empty, a tag, or bytes that are not deterministic CBOR.
    #[must_use]
    pub fn open(object: &[u8]) -> Option<Self> {
        let outer = crate::cbor::decode(object).ok()?;
        let [protected, unprotected, payload, signature] = outer.as_array()? else {
            return None;
        };
        if !unprotected.as_map()?.is_empty() {
            return None;
        }
        let protected = protected.as_bytes()?.to_vec();
        let header = crate::cbor::decode(&protected).ok()?;
        let entries = header.as_map()?;
        if entries.len() != 2 || header.get(1)?.as_i64()? != COSE_ED25519 {
            return None;
        }
        let kid: [u8; 4] = header.get(4)?.as_bytes()?.try_into().ok()?;
        Some(Sign1 {
            kid,
            protected,
            payload: payload.as_bytes()?.to_vec(),
            signature: signature.as_bytes()?.try_into().ok()?,
        })
    }

    /// Whether the signature is `public`'s, under `context`.
    #[must_use]
    pub fn verify(&self, context: &str, public: &[u8; 32]) -> bool {
        verify_raw(
            &to_be_signed(context, &self.protected, &self.payload),
            &self.signature,
            public,
        )
    }
}

#[cfg(test)]
mod hmac_tests {
    use super::{hmac_sha256, pbkdf2_sha256};
    use crate::cbor::hex as hex_of;

    #[test]
    fn hmac_matches_rfc_4231() {
        // test case 2, and test case 6: a key longer than the block, hashed first
        assert_eq!(
            hex_of(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        let data = b"Test Using Larger Than Block-Size Key - Hash Key First";
        assert_eq!(
            hex_of(&hmac_sha256(&[0xaa; 131], data)),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn pbkdf2_matches_rfc_7914() {
        // RFC 7914 §11's PBKDF2-HMAC-SHA256 vectors, their first 32 bytes
        assert_eq!(
            hex_of(&pbkdf2_sha256(b"passwd", b"salt", 1)),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
        assert_eq!(
            hex_of(&pbkdf2_sha256(b"Password", b"NaCl", 80_000)),
            "4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56"
        );
    }
}
