// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-5 over HTTPS, as gateways and clients use it: logging in with a credential (RP-5 §3) and
//! renewing the token when it runs out, requests and their problem codes (§1), enrollment (§6.1),
//! and a domain's post office found in DNS (RP-1 §7.1) by DNS over HTTPS.

pub mod near;
pub mod passcode;
pub mod sealing;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

use ed25519_dalek::SigningKey;
use radiopost::ErrorCode;
use radiopost::base64url;
use radiopost::crypto::{self, context};
use serde_json::{Value as Json, json};

/// Where DNS is asked when nothing else is set: a DNS-over-HTTPS JSON resolver.
pub const RESOLVER: &str = "https://dns.google/resolve";

/// What one RP-5 request comes to: a status and a body.
pub type Answer = (u16, Option<Json>);

/// The error a problem body names (RP-5 §1): its `code`, or, for a code this reader does not
/// know, its `name`; `internal` when it names none.
#[must_use]
pub fn code_of(body: Option<&Json>) -> ErrorCode {
    named(body).unwrap_or(ErrorCode::Internal)
}

fn named(body: Option<&Json>) -> Option<ErrorCode> {
    let body = body?;
    body.get("code")
        .and_then(Json::as_u64)
        .and_then(ErrorCode::from_code)
        .or_else(|| {
            body.get("name")
                .and_then(Json::as_str)
                .and_then(ErrorCode::from_name)
        })
}

/// RP-5 §1: the error an answer of `status` stands for: what its problem body names, or, failing
/// that (a code this reader does not know, or a proxy's page), the one error the status alone
/// says. 403 and 422 name no one error alone, and are read as `not-authorized` and
/// `credential-invalid`, the first each table row gives; anything else is `internal`.
#[must_use]
pub fn error_of(status: u16, body: Option<&Json>) -> ErrorCode {
    named(body).unwrap_or(match status {
        400 => ErrorCode::Malformed,
        401 | 403 => ErrorCode::NotAuthorized,
        404 => ErrorCode::UnknownMessage,
        409 => ErrorCode::AlreadyHave,
        413 => ErrorCode::TooLarge,
        422 => ErrorCode::CredentialInvalid,
        429 => ErrorCode::Busy,
        502 => ErrorCode::PostOfficeUnreachable,
        504 => ErrorCode::Timeout,
        507 => ErrorCode::QuotaExceeded,
        _ => ErrorCode::Internal,
    })
}

/// Where this process reaches a base URL other than at itself: a post office in the same program,
/// whose base URL names the station as its users reach it (design 10 §1).
static REACH: RwLock<Option<HashMap<String, String>>> = RwLock::new(None);

/// From now on, requests in this process to the API at `base` go to `at` instead. Signatures still
/// cover `base` (RP-5 §1): only where the bytes are sent changes.
pub fn reach(base: &str, at: &str) {
    let mut map = REACH.write().unwrap_or_else(PoisonError::into_inner);
    map.get_or_insert_with(HashMap::new).insert(
        base.trim_end_matches('/').to_owned(),
        at.trim_end_matches('/').to_owned(),
    );
}

/// Where requests to `base` go: `base` itself unless [`reach`] said otherwise, with a `.local`
/// host resolved by multicast DNS ([`near::resolved`]).
#[must_use]
pub fn reached_at(base: &str) -> String {
    REACH
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|m| m.get(base.trim_end_matches('/')).cloned())
        .unwrap_or_else(|| near::resolved(base))
}

/// A credential and the device key it is for, to log in with.
pub struct Account {
    /// The credential (RP-1 §4).
    pub credential: Vec<u8>,
    /// Its device key.
    pub key: SigningKey,
}

/// A post office's API at its base URL, with the token logged in for, renewed when it runs out
/// (RP-5 §3).
pub struct Http {
    base: String,
    account: Option<Arc<Account>>,
    token: Arc<Mutex<Option<String>>>,
    agent: ureq::Agent,
    limit: u64,
}

/// The largest answer read, unless a request says otherwise ([`Http::reading_up_to`]): what ureq
/// reads by default.
pub const ANSWER_LIMIT: u64 = 10 * 1024 * 1024;

impl Http {
    /// The API at `base` (its base URL, RP-5 §1), logged in as `account`; `token` may be shared by
    /// every user of that post office's API in the process.
    #[must_use]
    pub fn new(base: &str, account: Arc<Account>, token: Arc<Mutex<Option<String>>>) -> Http {
        Http {
            base: base.trim_end_matches('/').to_owned(),
            account: Some(account),
            token,
            agent: agent(base),
            limit: ANSWER_LIMIT,
        }
    }

    /// The same API, reading answers of up to `bytes`: a post office's backup, which carries its
    /// mailboxes, is larger than any other answer.
    #[must_use]
    pub fn reading_up_to(mut self, bytes: u64) -> Http {
        self.limit = bytes;
        self
    }

    /// The API at `base` with no credential: enrollment and the public documents.
    #[must_use]
    pub fn anonymous(base: &str) -> Http {
        Http {
            base: base.trim_end_matches('/').to_owned(),
            account: None,
            token: Arc::new(Mutex::new(None)),
            agent: agent(base),
            limit: ANSWER_LIMIT,
        }
    }

    /// The base URL, as signed at login and enrollment.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// One request with no token, or `token`: its status and its body, read as JSON when it is.
    ///
    /// # Errors
    ///
    /// `post-office-unreachable`: no answer.
    pub fn send(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Json>,
    ) -> Result<Answer, ErrorCode> {
        let (status, text) = self.send_text(method, path, token, body)?;
        Ok((status, serde_json::from_str(&text).ok()))
    }

    /// As [`Http::send`], the body as text (a JWS document, RP-5 §4).
    ///
    /// # Errors
    ///
    /// `post-office-unreachable`: no answer.
    pub fn send_text(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Json>,
    ) -> Result<(u16, String), ErrorCode> {
        let url = format!("{}{path}", reached_at(&self.base));
        let auth = token.map(|t| format!("Bearer {t}"));
        let result = match (method, body) {
            ("GET", _) => {
                let mut r = self.agent.get(&url);
                if let Some(a) = &auth {
                    r = r.header("Authorization", a);
                }
                r.call()
            }
            ("DELETE", _) => {
                let mut r = self.agent.delete(&url);
                if let Some(a) = &auth {
                    r = r.header("Authorization", a);
                }
                r.call()
            }
            (m, body) => {
                let mut r = if m == "PUT" {
                    self.agent.put(&url)
                } else {
                    self.agent.post(&url)
                };
                if let Some(a) = &auth {
                    r = r.header("Authorization", a);
                }
                r = r.header("Content-Type", "application/json");
                r.send(body.map(Json::to_string).unwrap_or_default())
            }
        };
        let mut response = result.map_err(|_| ErrorCode::PostOfficeUnreachable)?;
        let status = response.status().as_u16();
        // an answer cut off at the limit is no answer, not an empty one
        let text = response
            .body_mut()
            .with_config()
            .limit(self.limit)
            .lossy_utf8(true)
            .read_to_string()
            .map_err(|_| ErrorCode::PostOfficeUnreachable)?;
        Ok((status, text))
    }

    /// RP-5 §3: a challenge, then a token for the account's credential.
    ///
    /// # Errors
    ///
    /// No account, no answer, or the post office refused the credential or the signature.
    pub fn login(&self) -> Result<String, ErrorCode> {
        let account = self.account.as_ref().ok_or(ErrorCode::CredentialRequired)?;
        let (_, challenge) = self.send("POST", "/auth/challenge", None, None)?;
        let nonce = challenge
            .as_ref()
            .and_then(|c| c.get("nonce"))
            .and_then(Json::as_str)
            .ok_or(ErrorCode::PostOfficeUnreachable)?
            .to_owned();
        let mut signed = base64url::decode(&nonce).ok_or(ErrorCode::Malformed)?;
        signed.extend_from_slice(self.base.as_bytes());
        let signature = crypto::sign(context::API_LOGIN, &signed, &account.key);
        let body = json!({"credential": base64url::encode(&account.credential),
                          "nonce": nonce, "signature": base64url::encode(&signature)});
        match self.send("POST", "/auth/token", None, Some(&body))? {
            (200, Some(t)) => t
                .get("token")
                .and_then(Json::as_str)
                .map(str::to_owned)
                .ok_or(ErrorCode::Internal),
            (status, body) => Err(error_of(status, body.as_ref())),
        }
    }

    /// One request as the logged-in account: logging in first, and again when the token ran
    /// out (RP-5 §3.2).
    ///
    /// # Errors
    ///
    /// The post office could not be reached, or refused the login.
    pub fn call(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&Json>,
    ) -> Result<Answer, ErrorCode> {
        let held = self
            .token
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let token = match held {
            Some(t) => t,
            None => self.login()?,
        };
        let mut answer = self.send(method, path, Some(&token), body)?;
        let mut current = token;
        if answer.0 == 401 {
            current = self.login()?;
            answer = self.send(method, path, Some(&current), body)?;
        }
        *self.token.lock().unwrap_or_else(PoisonError::into_inner) = Some(current);
        Ok(answer)
    }
}

/// The HTTP agent for the API at `base`. A station named `.local` is found by multicast DNS on
/// this link, where no web proxy can reach it, so its requests go direct whatever the
/// environment's `HTTPS_PROXY` says (design 10 §11).
fn agent(base: &str) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)));
    if near::local_host(base).is_some() {
        config.proxy(None).build().into()
    } else {
        config.build().into()
    }
}

/// RP-5 §6.1: enrolls the device key `key` with a one-time code, and returns the credential.
///
/// # Errors
///
/// No answer, or the post office refused the code or the signature: the reason, in words.
pub fn enroll(
    base: &str,
    address: &str,
    operator: &str,
    code: &str,
    key: &SigningKey,
) -> Result<Vec<u8>, String> {
    let http = Http::anonymous(base);
    let mut signed = code.as_bytes().to_vec();
    signed.extend_from_slice(http.base().as_bytes());
    let signature = crypto::sign(context::API_ENROLL, &signed, key);
    let body = json!({"address": address, "operator": operator, "code": code,
                      "device": base64url::encode(key.verifying_key().as_bytes()),
                      "signature": base64url::encode(&signature)});
    enrolled(&http, &body)
}

/// RP-5 §6.1 with a device grant (§6.10): enrolls the device key `key` with a grant another of the
/// account's devices made, at the post office the grant names, and returns the credential.
///
/// # Errors
///
/// No answer, or the post office refused the grant or the signature: the reason, in words.
pub fn enroll_granted(base: &str, grant: &str, key: &SigningKey) -> Result<Vec<u8>, String> {
    let http = Http::anonymous(base);
    let grant = grant.trim();
    let mut signed = grant.as_bytes().to_vec();
    signed.extend_from_slice(http.base().as_bytes());
    let signature = crypto::sign(context::API_ENROLL, &signed, key);
    let body = json!({"grant": grant,
                      "device": base64url::encode(key.verifying_key().as_bytes()),
                      "signature": base64url::encode(&signature)});
    enrolled(&http, &body)
}

fn enrolled(http: &Http, body: &Json) -> Result<Vec<u8>, String> {
    match http.send("POST", "/enroll", None, Some(body)) {
        Ok((200, Some(answer))) => answer
            .get("credential")
            .and_then(Json::as_str)
            .and_then(base64url::decode)
            .ok_or_else(|| "the post office's answer held no credential".to_owned()),
        Ok((status, body)) => Err(format!(
            "the post office refused ({status} {}): {}",
            code_of(body.as_ref()).name(),
            body.as_ref()
                .and_then(|b| b.get("title"))
                .and_then(Json::as_str)
                .unwrap_or("")
        )),
        Err(_) => Err(format!("cannot reach {}", http.base())),
    }
}

/// RP-5 §6.7: asks for an account from the device key `key`. Returns the post office's answer:
/// the application's ID, `pending`, and when it is forgotten.
///
/// # Errors
///
/// No answer, or the post office refused: the reason, in words.
pub fn apply(
    base: &str,
    address: &str,
    operator: &str,
    name: &str,
    contact: &str,
    key: &SigningKey,
) -> Result<Json, String> {
    let http = Http::anonymous(base);
    let signed = format!("{address}\n{operator}\n{}", http.base());
    let signature = crypto::sign(context::API_APPLY, signed.as_bytes(), key);
    let body = json!({"address": address, "operator": operator, "name": name,
                      "contact": contact,
                      "device": base64url::encode(key.verifying_key().as_bytes()),
                      "signature": base64url::encode(&signature)});
    match http.send("POST", "/applications", None, Some(&body)) {
        Ok((202, Some(answer))) => Ok(answer),
        Ok((status, body)) => Err(refusal(status, body.as_ref(), "application")),
        Err(_) => Err(format!("cannot reach {}", http.base())),
    }
}

/// RP-5 §6.7: where an application stands: `pending`, `approved` with its `credential`,
/// `declined` with its `text`, or `postcard`.
///
/// # Errors
///
/// No answer, or the post office does not know the application (forgotten, or never made).
pub fn application(base: &str, id: &str) -> Result<Json, String> {
    let http = Http::anonymous(base);
    match http.send("GET", &format!("/applications/{id}"), None, None) {
        Ok((200, Some(answer))) => Ok(answer),
        Ok((status, body)) => Err(refusal(status, body.as_ref(), "application")),
        Err(_) => Err(format!("cannot reach {}", http.base())),
    }
}

/// A refusal in words: what RP-5 §6.7 means by each.
fn refusal(status: u16, body: Option<&Json>, what: &str) -> String {
    let code = code_of(body);
    let operates = body.and_then(|b| b.get("operates")).and_then(Json::as_str);
    let why = match (what, code) {
        ("application", ErrorCode::RefusedByPolicy) if operates.is_some() => format!(
            "{} operates this post office, so nobody may apply with it (RP-5 §7.1); its operator \
             adds a device of their own with a code from the post office's desk",
            operates.unwrap_or_default()
        ),
        ("application", ErrorCode::RefusedByPolicy) => {
            "it takes no applications, or not for that domain".to_owned()
        }
        ("application", ErrorCode::AlreadyHave) => {
            "that address is taken, or already asked for".to_owned()
        }
        ("application", ErrorCode::Malformed) => "a field is not as it should be: the address \
            in lowercase, the callsign as licensed, with no SSID, your name and an email address"
            .to_owned(),
        ("application", ErrorCode::UnknownMessage) => {
            "it does not know the application: it was forgotten after 30 days, or never made"
                .to_owned()
        }
        _ => code.name().to_owned(),
    };
    format!("the post office refused ({status} {}): {why}", code.name())
}

/// The record types `query` asks for, by name and RFC 1035 number.
const TYPES: [(&str, u64); 6] = [
    ("A", 1),
    ("CNAME", 5),
    ("PTR", 12),
    ("MX", 15),
    ("TXT", 16),
    ("AAAA", 28),
];

/// One question to a DNS-over-HTTPS resolver that answers in JSON (Google's and Cloudflare's
/// form): the data of each answer of type `kind`, a TXT record's strings joined into one. A
/// name that does not exist, or has no such record, gives an empty list.
///
/// # Errors
///
/// The resolver cannot be reached, does not answer in JSON, or reports a failure other than a
/// name that does not exist.
pub fn query(resolver: &str, name: &str, kind: &str) -> Result<Vec<String>, String> {
    query_signed(resolver, name, kind).map(|(answers, _)| answers)
}

/// [`query`], and whether the resolver validated the answer with DNSSEC (its `AD` flag).
///
/// # Errors
///
/// As [`query`].
pub fn query_signed(resolver: &str, name: &str, kind: &str) -> Result<(Vec<String>, bool), String> {
    let number = TYPES
        .iter()
        .find(|(n, _)| *n == kind)
        .map(|(_, t)| *t)
        .ok_or_else(|| format!("{kind}: not a record type asked here"))?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let answer: Json = agent
        .get(resolver)
        .query("name", name)
        .query("type", kind)
        .header("Accept", "application/dns-json")
        .call()
        .map_err(|e| format!("{resolver}: {e}"))?
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(|| format!("{resolver} gave no JSON for {name} {kind}"))?;
    match answer.get("Status").and_then(Json::as_u64) {
        Some(0 | 3) => {}
        other => return Err(format!("{name} {kind}: the resolver's status is {other:?}")),
    }
    let signed = answer.get("AD").and_then(Json::as_bool) == Some(true);
    let answers = answer
        .get("Answer")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter(|a| a.get("type").and_then(Json::as_u64) == Some(number))
        .filter_map(|a| a.get("data")?.as_str())
        .map(|d| {
            if kind == "TXT" {
                d.split('"')
                    .filter(|s| !s.trim().is_empty())
                    .collect::<String>()
            } else {
                d.to_owned()
            }
        })
        .collect();
    Ok((answers, signed))
}

/// RP-1 §7.1: a domain's `_radiopost` TXT records, read by DNS over HTTPS, each as its tags.
#[must_use]
pub fn records(resolver: &str, domain: &str) -> Vec<std::collections::BTreeMap<String, String>> {
    records_signed(resolver, domain)
        .map(|(r, _)| r)
        .unwrap_or_default()
}

/// [`records`], and whether DNSSEC signed them, with a lookup that failed told apart from a
/// domain that has none (RP-1 §7.5: a post office keeps what it holds when a refresh fails).
///
/// # Errors
///
/// The resolver could not be asked, or did not answer.
pub fn records_signed(
    resolver: &str,
    domain: &str,
) -> Result<(Vec<std::collections::BTreeMap<String, String>>, bool), String> {
    let (texts, signed) = query_signed(resolver, &format!("_radiopost.{domain}"), "TXT")?;
    Ok((
        texts
            .iter()
            .filter_map(|txt| radiopost::dns::parse(txt))
            .collect(),
        signed,
    ))
}

/// RP-1 §7.1: a domain's post office API, from its `t=api` record: none when two give
/// different URLs ([`radiopost::dns::api_of`]).
#[must_use]
pub fn lookup(resolver: &str, domain: &str) -> Option<String> {
    radiopost::dns::api_of(&records(resolver, domain))
}

/// RP-1 §7.1: a domain's post office keys, from its `t=key` records.
#[must_use]
pub fn keys(resolver: &str, domain: &str) -> Vec<[u8; 32]> {
    records(resolver, domain)
        .iter()
        .filter(|t| t.get("t").map(String::as_str) == Some("key"))
        .filter_map(radiopost::dns::key_of)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RP-5 §1: `code` first, then `name` for a code this reader does not know, then the status.
    #[test]
    fn an_error_is_read_by_its_code_then_its_name_then_its_status() {
        let known = json!({"code": 4, "name": "credential-expired"});
        assert_eq!(error_of(422, Some(&known)), ErrorCode::CredentialExpired);
        let disagree = json!({"code": 4, "name": "busy"});
        assert_eq!(error_of(422, Some(&disagree)), ErrorCode::CredentialExpired);
        let new_code = json!({"code": 99, "name": "busy"});
        assert_eq!(error_of(429, Some(&new_code)), ErrorCode::Busy);
        let unknown = json!({"code": 99, "name": "something-new"});
        assert_eq!(error_of(413, Some(&unknown)), ErrorCode::TooLarge);
        assert_eq!(error_of(502, None), ErrorCode::PostOfficeUnreachable);
        assert_eq!(
            error_of(404, Some(&json!("<html>"))),
            ErrorCode::UnknownMessage
        );
        assert_eq!(error_of(418, None), ErrorCode::Internal);
        assert_eq!(code_of(Some(&new_code)), ErrorCode::Busy);
    }
}
