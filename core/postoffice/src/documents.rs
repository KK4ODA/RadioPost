// SPDX-License-Identifier: MIT OR Apache-2.0
//! A post office's public documents (RP-5 §4, RP-1 §7, §8), each a JWS signed with its key.

use radiopost::base64url;
use radiopost::credential::PostOfficeKey;
use radiopost::crypto;
use radiopost::jws;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::office::PostOffice;

/// How long a revocation list says it holds before the next (RP-1 §8).
pub const REVOCATIONS_EVERY_S: u64 = 6 * 3600;

/// What an operator says of its post office in the info document (RP-5 §4.1).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Info {
    /// The operator's callsign.
    pub operator: String,
    /// Where to write to the operator.
    pub contact: String,
    /// The country the post office is in (RP-6 §5.1).
    pub country: String,
    /// The largest air form it sends or takes by radio (RP-2 §5).
    pub max_air_bytes: u64,
    /// The largest ordinary email it accepts (RP-6).
    pub max_email_bytes: u64,
    /// `any` or `listed` (RP-5 §4.1).
    pub gateways: String,
    /// Where its users' mail programs connect: `jmap`, `imap`.
    pub mail: Json,
    /// When the operator last changed what this says.
    pub updated: u64,
    /// Its keys' validity, for the info document's `keys` (RP-1 §7.2).
    pub not_before: u64,
    /// The end of its key's validity.
    pub not_after: u64,
    /// The post offices it knows, as `/post-offices` lists them (RP-5 §4.3): filled from the
    /// known post offices when the list is published, never kept in `config.json`.
    #[serde(default, skip_serializing)]
    pub post_offices: Vec<Json>,
    /// `open` when it takes applications for accounts (RP-5 §4.1, §6.7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applications: Option<String>,
    /// `automatic` on a test post office that approves each application as it comes (RP-5 §4.1,
    /// §6.7); never on a post office whose API DNS publishes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<String>,
    /// `false` when its operators turned device grants off (RP-5 §6.10); left out, they are on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_grants: Option<bool>,
    /// Keys it signed with before its key was replaced, listed until every credential they
    /// signed has expired (RP-1 §7.4): `radiopost-po key --new`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub former_keys: Vec<FormerKey>,
    /// The IDs of its keys it revoked, in hex: its revocation list's `kids` (RP-1 §8),
    /// `radiopost-po key --revoke`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revoked_keys: Vec<String>,
}

/// A key a post office signed with before its key was replaced (RP-1 §7.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormerKey {
    /// The public key, base64url.
    pub public: String,
    /// Valid from this time.
    pub not_before: u64,
    /// Valid until this time: when the last credential it signed expires.
    pub not_after: u64,
}

impl FormerKey {
    /// The key as a verifier holds it, when its public key is 32 bytes.
    #[must_use]
    pub fn key(&self) -> Option<PostOfficeKey> {
        let public = base64url::decode(&self.public)?.try_into().ok()?;
        Some(PostOfficeKey {
            public,
            not_before: self.not_before,
            not_after: self.not_after,
        })
    }

    /// Its key ID, in hex (RP-0 §5).
    #[must_use]
    pub fn kid(&self) -> Option<String> {
        self.key().map(|k| kid_hex(&k.public))
    }
}

impl Info {
    /// Whether it takes enrollments with a device grant (RP-5 §6.10): on unless turned off.
    #[must_use]
    pub fn grants_on(&self) -> bool {
        self.device_grants != Some(false)
    }

    /// Whether it approves applications as they come (RP-5 §6.7): a test post office, with
    /// applications open.
    #[must_use]
    pub fn approves_automatically(&self) -> bool {
        self.applications.as_deref() == Some("open")
            && self.approval.as_deref() == Some("automatic")
    }
}

/// The info document's `applications`, `approval` and `device_grants` members (RP-5 §4.1).
trait WithApplications {
    fn with_applications(self, info: &Info) -> Self;
}

impl WithApplications for Json {
    fn with_applications(mut self, info: &Info) -> Json {
        if let Some(a) = &info.applications {
            self["applications"] = json!(a);
        }
        if info.approves_automatically() {
            self["approval"] = json!("automatic");
        }
        if info.grants_on() {
            self["device_grants"] = json!(true);
        }
        self
    }
}

/// A key's ID in hex (RP-0 §5).
#[must_use]
pub fn kid_hex(public: &[u8; 32]) -> String {
    radiopost::cbor::hex(&crypto::kid(public))
}

/// RP-1 §7.1: a public key in standard base64, as a `t=key` record's `p`.
fn standard_base64(public: &[u8; 32]) -> String {
    let mut s = base64url::encode(public)
        .replace('-', "+")
        .replace('_', "/");
    while s.len() % 4 != 0 {
        s.push('=');
    }
    s
}

impl PostOffice {
    /// The payload of a public document at `path`, at `now`, if there is one (RP-5 §4).
    #[must_use]
    pub fn document(&self, info: &Info, path: &str, now: u64) -> Option<Json> {
        Some(match path {
            "/info" => json!({
                "version": 1,
                "domains": self.config.domains,
                "operator": info.operator,
                "contact": info.contact,
                "country": info.country,
                "keys": self.listed_keys(info, now).iter().map(|k| json!({
                    "kid": kid_hex(&k.public), "public": base64url::encode(&k.public),
                    "not_before": k.not_before, "not_after": k.not_after,
                })).collect::<Vec<_>>(),
                "limits": {"max_air_bytes": info.max_air_bytes,
                           "max_email_bytes": info.max_email_bytes},
                "gateways": info.gateways,
                "mail": info.mail,
                "updated": info.updated,
            })
            .with_applications(info),
            "/revocations" => json!({
                "issued": now,
                "next": now + REVOCATIONS_EVERY_S,
                "serials": self.state.revoked,
                "kids": self.revoked_kids().iter().map(|k| radiopost::cbor::hex(k))
                    .collect::<Vec<_>>(),
            }),
            "/post-offices" => json!({"issued": now, "post_offices": info.post_offices}),
            "/gateways" => json!({
                "issued": now,
                "gateways": self.state.gateways.iter().map(|(callsign, record)| {
                    let mut record = record.clone();
                    // when it last reached this post office, to the minute (RP-5 §4.4)
                    if let Some(t) = self.state.gateways_seen.get(callsign) {
                        record["seen"] = json!(t / 60 * 60);
                    }
                    record
                }).collect::<Vec<_>>(),
            }),
            "/routes" => json!({"issued": now, "routes": self.state.routes}),
            "/gateways/status" => self.status_list(now),
            _ => return None,
        })
    }

    /// The document at `path`, signed (RP-5 §1, §4).
    #[must_use]
    pub fn signed_document(&self, info: &Info, path: &str, now: u64) -> Option<String> {
        let payload = self.document(info, path, now)?;
        Some(jws::sign(payload.to_string().as_bytes(), &self.config.key))
    }

    /// The keys it lists (RP-1 §7.2, §7.4): the key it signs with, then each former key not yet
    /// expired at `now` and not revoked. The former keys are its own in its trust, which
    /// [`crate::serve::trust_of`] fills from the settings.
    #[must_use]
    pub fn listed_keys(&self, info: &Info, now: u64) -> Vec<PostOfficeKey> {
        let current = self.config.key.verifying_key().to_bytes();
        let revoked = self.revoked_kids();
        let mut keys = vec![PostOfficeKey {
            public: current,
            not_before: info.not_before,
            not_after: info.not_after,
        }];
        let own = self
            .config
            .domains
            .first()
            .and_then(|d| self.config.trust.keys.get(d));
        for k in own.into_iter().flatten() {
            if k.public != current
                && k.not_after > now
                && !revoked.contains(&crypto::kid(&k.public))
                && !keys.iter().any(|h| h.public == k.public)
            {
                keys.push(k.clone());
            }
        }
        keys
    }

    /// The IDs of its own keys it revoked (RP-1 §8), from its trust.
    #[must_use]
    pub fn revoked_kids(&self) -> Vec<[u8; 4]> {
        self.config
            .domains
            .first()
            .and_then(|d| self.config.trust.revoked.get(d))
            .map(|r| r.kids.clone())
            .unwrap_or_default()
    }

    /// The DNS records that publish this post office (RP-1 §7.1), one line each, for a zone file:
    /// the API, and a `t=key` record for each key it lists at `now` (§7.4).
    #[must_use]
    pub fn dns_records(&self, info: &Info, now: u64) -> Vec<String> {
        let keys = self.listed_keys(info, now);
        self.config
            .domains
            .iter()
            .flat_map(|d| {
                std::iter::once(format!(
                    "_radiopost.{d}. TXT \"v=RP1; t=api; url={}\"",
                    self.config.base_url
                ))
                .chain(keys.iter().map(move |k| {
                    format!(
                        "_radiopost.{d}. TXT \"v=RP1; t=key; kid={}; p={}\"",
                        kid_hex(&k.public),
                        standard_base64(&k.public)
                    )
                }))
            })
            .collect()
    }
}
