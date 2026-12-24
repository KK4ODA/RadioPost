// SPDX-License-Identifier: MIT OR Apache-2.0
//! Enrolling by radio (RP-3 §5.11, §5.12; the design's `09-enrolling-by-radio.md`): an
//! application sent to a gateway in a call with no credential, and the credential it brings
//! back, kept only once the user has compared the post office's key.
//!
//! The application is kept in the home's `application` with `by_radio` naming the gateway, so
//! a later call can ask after it. A credential that came back and checked waits in `offered`
//! (the credential, the key that signed it, its fingerprint, the post office's base URL) until
//! [`accept`]: nothing is stored as the credential, and no key trusted, before that.

use radiopost::session::applicant::{Applied, ApplyEvent, Asking};
use serde_json::{Value, json};

use crate::session::{self, Options};
use crate::store::{Error, Store};

/// A new application (RP-3 §5.11).
#[derive(Clone, Debug)]
pub struct Application {
    /// The account asked for.
    pub address: String,
    /// The licensed callsign.
    pub operator: String,
    /// The name on the licence; required without a code.
    pub name: Option<String>,
    /// The code the station's operator gave, when there is one: proven, never sent.
    pub code: Option<String>,
}

/// Calls `gateway` with a new application from this device (its key made now if there is none),
/// keeps what came of it, and says it in words.
///
/// # Errors
///
/// A credential is already kept, the call failed, or the gateway refused.
pub fn apply(
    store: &mut Store,
    gateway: &str,
    app: &Application,
    opts: &Options,
    say: &mut dyn FnMut(&str),
) -> Result<String, Error> {
    if store.credential().is_ok() {
        return Err("this callsign already has a credential: nothing to apply for".into());
    }
    if app.name.is_none() && app.code.is_none() {
        return Err("an application without a code needs the name on your licence".into());
    }
    let address = radiopost::address::lowercase(app.address.trim());
    let operator = app.operator.trim().to_uppercase();
    let device = crate::online::device_key(store)?;
    let gateway = gateway.trim().to_uppercase();
    let event = session::call_to_apply(
        store,
        &gateway,
        &operator,
        Asking::New {
            address: address.clone(),
            operator: operator.clone(),
            name: app.name.clone(),
            code: app.code.clone(),
            device: Box::new(device),
        },
        opts,
        say,
    )?;
    store.application = Some(json!({
        "by_radio": gateway,
        "address": address,
        "operator": operator,
        "name": app.name,
        "status": "sent",
    }));
    take(store, event, &gateway)
}

/// Calls the gateway the application went to and asks what became of it.
///
/// # Errors
///
/// No application by radio is kept, the call failed, or the gateway refused.
pub fn ask_after(
    store: &mut Store,
    opts: &Options,
    say: &mut dyn FnMut(&str),
) -> Result<String, Error> {
    let app = store
        .application
        .clone()
        .filter(|a| a["by_radio"].is_string())
        .ok_or("no application by radio is kept")?;
    let gateway = app["by_radio"].as_str().unwrap_or_default().to_owned();
    let id: [u8; 16] = app["id"]
        .as_str()
        .and_then(|i| i.strip_prefix("ap_"))
        .and_then(radiopost::base64url::decode)
        .and_then(|b| b.try_into().ok())
        .ok_or("the application kept has no ID yet: apply again")?;
    let operator = app["operator"].as_str().unwrap_or_default().to_owned();
    let event = session::call_to_apply(store, &gateway, &operator, Asking::After(id), opts, say)?;
    take(store, event, &gateway)
}

/// Keeps what the gateway answered and says it.
fn take(store: &mut Store, event: ApplyEvent, gateway: &str) -> Result<String, Error> {
    let said = match event {
        ApplyEvent::Applied(a) => match applied(store, &a) {
            Ok(said) => said,
            Err(e) => {
                store.save()?;
                return Err(e);
            }
        },
        ApplyEvent::NotTaken => {
            store.application = None;
            store.save()?;
            return Err(format!(
                "{gateway} does not take applications by radio: its program is older than this \
                 one, or its operator has not turned them on. Ask the operator for another way \
                 to enroll."
            ));
        }
        ApplyEvent::Refused { code, text } => {
            store.save()?;
            let why = text.map_or_else(String::new, |t| format!(": {t}"));
            return Err(match code {
                radiopost::ErrorCode::Busy => format!(
                    "{gateway} has taken four applications for this callsign in the last hour: \
                     try again later{why}"
                ),
                radiopost::ErrorCode::PostOfficeUnreachable => {
                    format!("{gateway} cannot reach its post office now: try again later{why}")
                }
                radiopost::ErrorCode::AlreadyHave => {
                    format!("the post office already has an account for this callsign{why}")
                }
                c => format!("{gateway} refused the application ({}){why}", c.name()),
            });
        }
        ApplyEvent::Broken => {
            store.save()?;
            return Err(format!(
                "the link to {gateway} broke before it answered: call again to ask after it"
            ));
        }
    };
    store.save()?;
    Ok(said)
}

fn applied(store: &mut Store, a: &Applied) -> Result<String, Error> {
    let mut app = store.application.clone().unwrap_or_else(|| json!({}));
    app["id"] = json!(a.id_text());
    if let Some(t) = &a.text {
        app["text"] = json!(t);
    }
    let said = match a.status {
        1 => {
            let device = store.device()?.verifying_key().to_bytes();
            let checked = match a.check(
                &device,
                app["address"].as_str().unwrap_or_default(),
                app["operator"].as_str().unwrap_or_default(),
                now(),
            ) {
                Ok(c) => c,
                Err(e) => {
                    // the application is kept, so that a later call can ask after it
                    app["status"] = json!("approved");
                    store.application = Some(app);
                    return Err(format!(
                        "approved, but the credential that came back does not check ({e}):                          nothing is kept. Call again to ask after it."
                    ));
                }
            };
            app["status"] = json!("approved");
            app["offered"] = json!({
                "credential": radiopost::base64url::encode(a.credential.as_deref().unwrap_or_default()),
                "key": radiopost::cbor::hex(&checked.key),
                "fingerprint": checked.fingerprint,
                "api": a.api,
                "domain": checked.body.domain(),
            });
            format!(
                "Approved: {} ({}). Before this computer keeps the credential, compare the post \
                 office's key with the station's card or its operator: {}. If it matches: \
                 radiopost accept-key \"{}\"",
                checked.body.address,
                checked.body.operator,
                checked.fingerprint,
                checked.fingerprint
            )
        }
        2 => {
            app["status"] = json!("declined");
            format!(
                "Declined: {}",
                a.text
                    .as_deref()
                    .unwrap_or("the post office gave no reason")
            )
        }
        3 => {
            app["status"] = json!("postcard");
            "The post office is sending a code by post to the address on your licence. When the \
             card comes, apply by radio again with its code."
                .to_owned()
        }
        _ => {
            app["status"] = json!("pending");
            if let Some(e) = a.expires {
                app["expires"] = json!(e);
            }
            "Sent. The station's operator decides; call the gateway again later to ask after it \
             (radiopost apply-by-radio --ask)."
                .to_owned()
        }
    };
    store.application = Some(app);
    Ok(said)
}

/// The fingerprint waiting for the user's check, when a credential came back.
#[must_use]
pub fn offered(store: &Store) -> Option<Value> {
    store
        .application
        .as_ref()
        .and_then(|a| a.get("offered"))
        .filter(|o| o.is_object())
        .cloned()
}

/// How a key was accepted (RP-1 §7.6): compared with the station's fingerprint, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepted {
    /// The user typed the fingerprint they were given, and it matched.
    Compared,
    /// The user accepted the key without comparing it. Setup says so.
    Unchecked,
}

/// Keeps the credential that came back and trusts the key that signed it, once the user has
/// compared `typed` (the fingerprint from the station's card or its operator) with it; `None`
/// accepts it unchecked, which Setup then shows as such.
///
/// # Errors
///
/// Nothing waits to be accepted, or the fingerprint typed is another.
pub fn accept(store: &mut Store, typed: Option<&str>) -> Result<String, Error> {
    let o = offered(store).ok_or("no credential waits for its key to be checked")?;
    let fingerprint = o["fingerprint"].as_str().unwrap_or_default();
    let how = match typed {
        Some(t) if same_fingerprint(t, fingerprint) => Accepted::Compared,
        Some(t) => {
            return Err(format!(
                "the fingerprint {t} is not the key the gateway handed over ({fingerprint}): \
                 nothing is kept. Do not accept it; ask the station's operator."
            ));
        }
        None => Accepted::Unchecked,
    };
    let bytes = o["credential"]
        .as_str()
        .and_then(radiopost::base64url::decode)
        .ok_or("the credential kept is not readable")?;
    let public: [u8; 32] = o["key"]
        .as_str()
        .and_then(crate::store::unhex)
        .and_then(|b| b.try_into().ok())
        .ok_or("the key kept is not readable")?;
    let domain = o["domain"].as_str().unwrap_or_default().to_owned();
    let body = store.set_credential(&bytes)?;
    store.add_trust_as(
        &domain,
        &radiopost::credential::PostOfficeKey {
            public,
            not_before: 0,
            not_after: u64::MAX,
        },
        match how {
            Accepted::Compared => "fingerprint",
            Accepted::Unchecked => "unchecked",
        },
    )?;
    if let Some(api) = o["api"].as_str() {
        store.post_office = Some(api.trim_end_matches('/').to_owned());
    }
    store.application = None;
    store.save()?;
    Ok(match how {
        Accepted::Compared => format!(
            "{} ({}) enrolled, credential {}; {domain}'s key {fingerprint} trusted, compared",
            body.address, body.operator, body.serial
        ),
        Accepted::Unchecked => format!(
            "{} ({}) enrolled, credential {}; {domain}'s key {fingerprint} trusted WITHOUT a \
             check: compare it with the station's card when you can",
            body.address, body.operator, body.serial
        ),
    })
}

/// Two fingerprints are the same whatever their spaces and case.
#[must_use]
pub fn same_fingerprint(a: &str, b: &str) -> bool {
    let norm = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_hexdigit)
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };
    let (a, b) = (norm(a), norm(b));
    a.len() == 16 && a == b
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
