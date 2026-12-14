// SPDX-License-Identifier: MIT OR Apache-2.0
//! A post office's public documents (RP-5 §4, RP-1 §7, §8), each a JWS signed with its key.

use radiopost::base64url;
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

fn kid_hex(public: &[u8; 32]) -> String {
    radiopost::cbor::hex(&crypto::kid(public))
}

impl PostOffice {
    /// The payload of a public document at `path`, at `now`, if there is one (RP-5 §4).
    #[must_use]
    pub fn document(&self, info: &Info, path: &str, now: u64) -> Option<Json> {
        let public = self.config.key.verifying_key().to_bytes();
        Some(match path {
            "/info" => json!({
                "version": 1,
                "domains": self.config.domains,
                "operator": info.operator,
                "contact": info.contact,
                "country": info.country,
                "keys": [{"kid": kid_hex(&public), "public": base64url::encode(&public),
                          "not_before": info.not_before, "not_after": info.not_after}],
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
                "kids": [],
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

    /// The DNS records that publish this post office (RP-1 §7.1), one line each, for a zone file.
    #[must_use]
    pub fn dns_records(&self) -> Vec<String> {
        let public = self.config.key.verifying_key().to_bytes();
        let standard = {
            let mut s = base64url::encode(&public)
                .replace('-', "+")
                .replace('_', "/");
            while s.len() % 4 != 0 {
                s.push('=');
            }
            s
        };
        self.config
            .domains
            .iter()
            .flat_map(|d| {
                [
                    format!(
                        "_radiopost.{d}. TXT \"v=RP1; t=api; url={}\"",
                        self.config.base_url
                    ),
                    format!(
                        "_radiopost.{d}. TXT \"v=RP1; t=key; kid={}; p={standard}\"",
                        kid_hex(&public)
                    ),
                ]
            })
            .collect()
    }
}
