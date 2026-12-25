// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-1 §4 and §5: credentials, how a post office makes them and how anyone checks them.

use std::collections::HashMap;

use ed25519_dalek::SigningKey;

use crate::cbor::{self, Value};
use crate::crypto::{self, Sign1, context};
use crate::error::ErrorCode;

/// RP-1 §4.1: what a credential allows.
pub mod flags {
    /// May send mail.
    pub const SEND: u64 = 1;
    /// May pick up mail.
    pub const RECEIVE: u64 = 2;
    /// A role mailbox.
    pub const ROLE: u64 = 4;
    /// May act as a gateway: relay sessions and forward mail.
    pub const GATEWAY: u64 = 8;
}

/// RP-1 §5, step 4: how far ahead of a verifier's clock `issued` may be.
pub const FUTURE_ISSUE_S: u64 = 600;

/// How long before a credential runs out its holder, a client or a gateway, starts renewing it
/// (RP-1 §4.2, RP-5 §6.2): a third of the 90 days a post office gives. Earlier, each session or
/// start would have the post office issue a credential for nothing and, by radio, spend air on it;
/// a month leaves weeks of chances.
pub const RENEW_WITHIN: u64 = 30 * 86_400;

/// How long after it runs out a credential its holder could not renew in time (no Internet, no
/// gateway: a storm, an attack) still renews at its own post office (RP-5 §3.2, design 13 §4).
pub const LAPSE_GRACE_S: u64 = 30 * 86_400;

/// Whether a credential that runs out at `expires` is to be renewed at `now`, renewing in its last
/// `within` seconds and for [`LAPSE_GRACE_S`] after it ran out (RP-5 §3.2, §6.2). Past that it
/// cannot log in to be renewed: its holder enrolls again.
#[must_use]
pub fn renewal_due(expires: u64, now: u64, within: u64) -> bool {
    if now < expires {
        expires - now <= within
    } else {
        now - expires <= LAPSE_GRACE_S
    }
}

/// RP-1 §4.1: a credential's body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    /// Format version: 1.
    pub v: u64,
    /// Unique among the credentials its post office has issued.
    pub serial: u64,
    /// The account (RP-0 §6.2).
    pub address: String,
    /// The operator's callsign.
    pub operator: String,
    /// The device's Ed25519 public key.
    pub device: [u8; 32],
    /// Time of issue.
    pub issued: u64,
    /// Not valid at or after this time.
    pub expires: u64,
    /// Bits of [`flags`].
    pub flags: u64,
}

impl Body {
    /// The body's CBOR map.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::int_map(vec![
            (1, Value::Uint(self.v)),
            (2, Value::Uint(self.serial)),
            (3, Value::text(&self.address)),
            (4, Value::text(&self.operator)),
            (5, Value::bytes(&self.device)),
            (6, Value::Uint(self.issued)),
            (7, Value::Uint(self.expires)),
            (9, Value::Uint(self.flags)),
        ])
    }

    /// A body from its map; `None` when a field is missing or of the wrong type.
    #[must_use]
    pub fn from_value(map: &Value) -> Option<Self> {
        let uint = |k| map.get(k).and_then(Value::as_u64);
        let text = |k| map.get(k).and_then(Value::as_text).map(str::to_owned);
        Some(Body {
            v: uint(1)?,
            serial: uint(2)?,
            address: text(3)?,
            operator: text(4)?,
            device: map.get(5)?.as_bytes()?.try_into().ok()?,
            issued: uint(6)?,
            expires: uint(7)?,
            flags: uint(9)?,
        })
    }

    /// The domain of the account's post office, in lowercase.
    #[must_use]
    pub fn domain(&self) -> String {
        self.address
            .rsplit_once('@')
            .map_or("", |(_, d)| d)
            .to_lowercase()
    }
}

/// A credential: the COSE_Sign1 a post office signed, and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credential {
    /// The signed object.
    pub sign1: Sign1,
    /// Its body, as the payload holds it.
    pub body: Body,
}

impl Credential {
    /// The post office signs a body (RP-1 §4.1).
    #[must_use]
    pub fn issue(body: &Body, key: &SigningKey) -> Self {
        let payload = body.to_value().encode().unwrap_or_default();
        Credential {
            sign1: Sign1::sign(context::CREDENTIAL, &payload, key),
            body: body.clone(),
        }
    }

    /// The credential's bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        self.sign1.encode()
    }

    /// A credential from its bytes, unverified; `None` when it does not decode as RP-1 §4.1 says.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let sign1 = Sign1::open(bytes)?;
        let body = Body::from_value(&cbor::decode(&sign1.payload).ok()?)?;
        Some(Credential { sign1, body })
    }
}

/// RP-1 §4.3: the first 8 bytes of SHA-256 of a credential's bytes.
#[must_use]
pub fn hash(credential: &[u8]) -> [u8; 8] {
    let h = crypto::sha256(credential);
    [h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]
}

/// A post office key a verifier holds, with its validity period (RP-1 §7.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostOfficeKey {
    /// The 32-byte public key.
    pub public: [u8; 32],
    /// Valid from this time.
    pub not_before: u64,
    /// Valid until (not at) this time.
    pub not_after: u64,
}

/// What a post office has revoked (RP-1 §8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Revocations {
    /// Credentials, by serial.
    pub serials: Vec<u64>,
    /// Post office keys, by ID.
    pub kids: Vec<[u8; 4]>,
}

/// The post offices a verifier knows: their keys and revocation lists, by domain.
#[derive(Clone, Debug, Default)]
pub struct Trust {
    /// Keys by domain.
    pub keys: HashMap<String, Vec<PostOfficeKey>>,
    /// Revocations by domain.
    pub revoked: HashMap<String, Revocations>,
}

/// A credential that failed RP-1 §5, with the body when it decoded that far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The error RP-1 §5 names.
    pub code: ErrorCode,
    /// The body, when the credential decoded.
    pub body: Option<Box<Body>>,
}

/// RP-1 §5: check a credential, in order, at `now`, for the flags `need`.
///
/// # Errors
/// The first check that fails, with its code.
pub fn verify(credential: &[u8], trust: &Trust, now: u64, need: u64) -> Result<Body, Refused> {
    let refuse = |code, body: Option<&Body>| Refused {
        code,
        body: body.cloned().map(Box::new),
    };
    let Some(Credential { sign1, body }) = Credential::decode(credential) else {
        return Err(refuse(ErrorCode::CredentialInvalid, None));
    };
    if body.v != 1 {
        return Err(refuse(ErrorCode::CredentialInvalid, Some(&body)));
    }
    let domain = body.domain();
    let Some(keys) = trust.keys.get(&domain).filter(|k| !k.is_empty()) else {
        return Err(refuse(ErrorCode::UnknownPostOffice, Some(&body)));
    };
    let signed = keys.iter().any(|k| {
        crypto::kid(&k.public) == sign1.kid
            && k.not_before <= body.issued
            && body.issued < k.not_after
            && sign1.verify(context::CREDENTIAL, &k.public)
    });
    if !signed {
        return Err(refuse(ErrorCode::CredentialInvalid, Some(&body)));
    }
    if now >= body.expires {
        return Err(refuse(ErrorCode::CredentialExpired, Some(&body)));
    }
    if body.issued > now.saturating_add(FUTURE_ISSUE_S) {
        return Err(refuse(ErrorCode::CredentialInvalid, Some(&body)));
    }
    let gone = trust.revoked.get(&domain);
    if gone.is_some_and(|g| g.serials.contains(&body.serial) || g.kids.contains(&sign1.kid)) {
        return Err(refuse(ErrorCode::CredentialRevoked, Some(&body)));
    }
    if body.flags & need != need {
        return Err(refuse(ErrorCode::NotAuthorized, Some(&body)));
    }
    Ok(body)
}

/// RP-1 §7.3: the keys of a post office reached at a URL without DNS, anchored on a credential it
/// issued over HTTPS to that URL. The anchor is the key, among those the post office's info
/// document (`info`, RP-1 §7.2) lists, that signed `credential`; the document must be signed by
/// it, and then every key it lists is returned with its validity, the anchor among them. Empty
/// when no listed key signed the credential or the anchor did not sign the document.
///
/// What this trusts is what HTTPS to the URL the user typed already gave: the credential came over
/// it. A document from elsewhere cannot add a key, since its signer would have to have signed the
/// credential.
#[must_use]
pub fn anchored_keys(credential: &[u8], info: &str) -> Vec<PostOfficeKey> {
    let Some(Credential { sign1, .. }) = Credential::decode(credential) else {
        return Vec::new();
    };
    // the document's keys, read unchecked only to find the anchor
    let unchecked = info
        .split('.')
        .nth(1)
        .and_then(crate::base64url::decode)
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let Some(unchecked) = unchecked else {
        return Vec::new();
    };
    let Some(anchor) = info_keys(&unchecked).into_iter().find(|k| {
        crypto::kid(&k.public) == sign1.kid && sign1.verify(context::CREDENTIAL, &k.public)
    }) else {
        return Vec::new();
    };
    signed_info_keys(info, &[anchor.public]).unwrap_or_default()
}

/// The keys an info document's payload lists (RP-1 §7.2), each with its validity; an entry whose
/// `kid` is not its key's is left out.
#[must_use]
pub fn info_keys(document: &serde_json::Value) -> Vec<PostOfficeKey> {
    document["keys"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| {
            let public: [u8; 32] = crate::base64url::decode(k["public"].as_str()?)?
                .try_into()
                .ok()?;
            let kid = k["kid"].as_str().map(str::to_lowercase);
            if kid.is_some_and(|kid| kid != cbor::hex(&crypto::kid(&public))) {
                return None;
            }
            Some(PostOfficeKey {
                public,
                not_before: k["not_before"].as_u64().unwrap_or(0),
                not_after: k["not_after"].as_u64().unwrap_or(u64::MAX),
            })
        })
        .collect()
}

/// The keys an info document lists, if one of `signers` signed it.
fn signed_info_keys(info: &str, signers: &[[u8; 32]]) -> Option<Vec<PostOfficeKey>> {
    let by_kid: HashMap<String, [u8; 32]> = signers
        .iter()
        .map(|p| (cbor::hex(&crypto::kid(p)), *p))
        .collect();
    crate::jws::verify(info, &by_kid)
        .ok()
        .map(|document| info_keys(&document))
}

/// The keys a client holds for its own post office after a contact (RP-1 §7.3): those in DNS
/// (`dns`) and those an info document signed by one of them lists (RP-1 §7.2), with the
/// document's validity where it gives one. With nothing from DNS, the keys an info document
/// signed by a key already `held` lists. `None` when neither can be checked: the client keeps what
/// it holds. A key no longer listed, a former key past its time or a revoked one, is dropped.
#[must_use]
pub fn followed_keys(
    dns: &[[u8; 32]],
    info: Option<&str>,
    held: &[PostOfficeKey],
) -> Option<Vec<PostOfficeKey>> {
    if dns.is_empty() {
        let signers: Vec<[u8; 32]> = held.iter().map(|k| k.public).collect();
        return info
            .and_then(|i| signed_info_keys(i, &signers))
            .filter(|k| !k.is_empty());
    }
    let listed = info
        .and_then(|i| signed_info_keys(i, dns))
        .unwrap_or_default();
    let mut keys: Vec<PostOfficeKey> = dns
        .iter()
        .map(|public| {
            listed
                .iter()
                .find(|k| k.public == *public)
                .cloned()
                .unwrap_or(PostOfficeKey {
                    public: *public,
                    not_before: 0,
                    not_after: u64::MAX,
                })
        })
        .collect();
    for k in listed {
        if !keys.iter().any(|held| held.public == k.public) {
            keys.push(k);
        }
    }
    Some(keys)
}

#[cfg(test)]
mod anchored {
    use ed25519_dalek::SigningKey;
    use serde_json::json;

    use super::{Body, Credential, PostOfficeKey, anchored_keys, followed_keys};
    use crate::{base64url, cbor, crypto, jws};

    fn key(n: u8) -> SigningKey {
        SigningKey::from_bytes(&[n; 32])
    }

    fn entry(k: &SigningKey) -> serde_json::Value {
        let public = k.verifying_key().to_bytes();
        json!({"kid": cbor::hex(&crypto::kid(&public)), "public": base64url::encode(&public),
               "not_before": 100, "not_after": 900})
    }

    fn credential(by: &SigningKey) -> Vec<u8> {
        let body = Body {
            v: 1,
            serial: 7,
            address: "wd5ema@radiopost.org".into(),
            operator: "WD5EMA".into(),
            device: key(9).verifying_key().to_bytes(),
            issued: 200,
            expires: 800,
            flags: 3,
        };
        Credential::issue(&body, by).encode()
    }

    #[test]
    fn the_key_that_signed_the_credential_brings_the_others() {
        let (old, new) = (key(1), key(2));
        let info = jws::sign(
            json!({"keys": [entry(&new), entry(&old)]})
                .to_string()
                .as_bytes(),
            &old,
        );
        let keys = anchored_keys(&credential(&old), &info);
        assert_eq!(keys.len(), 2, "{keys:?}");
        assert_eq!(keys[0].public, new.verifying_key().to_bytes());
        assert_eq!((keys[1].not_before, keys[1].not_after), (100, 900));
    }

    #[test]
    fn a_document_its_anchor_did_not_sign_adds_nothing() {
        let (old, other) = (key(1), key(3));
        // lists the credential's key but is signed by another
        let info = jws::sign(
            json!({"keys": [entry(&old), entry(&other)]})
                .to_string()
                .as_bytes(),
            &other,
        );
        assert_eq!(anchored_keys(&credential(&old), &info), Vec::new());
    }

    #[test]
    fn a_document_without_the_credentials_key_adds_nothing() {
        let (old, other) = (key(1), key(3));
        let info = jws::sign(
            json!({"keys": [entry(&other)]}).to_string().as_bytes(),
            &other,
        );
        assert_eq!(anchored_keys(&credential(&old), &info), Vec::new());
    }

    fn held(k: &SigningKey) -> PostOfficeKey {
        PostOfficeKey {
            public: k.verifying_key().to_bytes(),
            not_before: 0,
            not_after: u64::MAX,
        }
    }

    fn info(keys: &[&SigningKey], by: &SigningKey) -> String {
        let listed: Vec<_> = keys.iter().map(|k| entry(k)).collect();
        jws::sign(json!({"keys": listed}).to_string().as_bytes(), by)
    }

    #[test]
    fn a_client_follows_a_new_key_in_dns_and_drops_one_no_longer_listed() {
        let (old, new) = (key(1), key(2));
        let public = |k: &SigningKey| k.verifying_key().to_bytes();
        // the rotation: both in DNS, the info document signed by the new one lists both
        let both = followed_keys(
            &[public(&new), public(&old)],
            Some(&info(&[&new, &old], &new)),
            &[held(&old)],
        )
        .expect("checked");
        assert_eq!(both.len(), 2);
        assert_eq!(
            (both[1].not_before, both[1].not_after),
            (100, 900),
            "the document's dates"
        );
        // the old key revoked: in neither, so it goes
        let after =
            followed_keys(&[public(&new)], Some(&info(&[&new], &new)), &both).expect("checked");
        assert_eq!(
            after.iter().map(|k| k.public).collect::<Vec<_>>(),
            [public(&new)]
        );
        // a key only in the info document, announced before DNS spread (RP-1 §7.2)
        let early = followed_keys(
            &[public(&old)],
            Some(&info(&[&old, &new], &old)),
            &[held(&old)],
        )
        .expect("checked");
        assert_eq!(early.len(), 2);
        // a document no DNS key signed adds nothing
        let forged = followed_keys(&[public(&old)], Some(&info(&[&new], &new)), &[held(&old)])
            .expect("checked");
        assert_eq!(forged.len(), 1);
    }

    #[test]
    fn without_dns_only_a_document_a_held_key_signed_changes_anything() {
        let (old, new, other) = (key(1), key(2), key(3));
        let by_held = followed_keys(&[], Some(&info(&[&new, &old], &old)), &[held(&old)])
            .expect("checked by the held key");
        assert_eq!(by_held.len(), 2);
        assert_eq!(
            followed_keys(&[], Some(&info(&[&other], &other)), &[held(&old)]),
            None
        );
        assert_eq!(followed_keys(&[], None, &[held(&old)]), None);
    }
}
