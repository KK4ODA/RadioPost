// SPDX-License-Identifier: MIT OR Apache-2.0
//! Getting started's **A station near me** (design 10 §9): the stations announcing their post
//! offices on this computer's network, listed, and one taken once the user has typed the
//! fingerprint printed on its card (RP-1 §7.6). The announcement is a label: only the card
//! decides which key is trusted, and nothing is kept until it matches.

use std::time::Duration;

use radiopost::credential::PostOfficeKey;
use serde_json::{Value, json};

use crate::by_radio::same_fingerprint;
use crate::store::{Error, Store};

/// How long the list listens for stations.
pub const LISTEN: Duration = Duration::from_secs(4);

/// The stations heard on this computer's networks within [`LISTEN`]: each its domain, name, base
/// URL and the fingerprint it announces.
///
/// # Errors
///
/// Multicast DNS cannot start on this computer.
pub fn find() -> Result<Value, Error> {
    let found = radiopost_api::near::stations(LISTEN)?;
    Ok(json!({"stations": found.iter().map(|s| json!({
        "domain": s.domain,
        "name": s.name,
        "base_url": s.base_url(),
        "fingerprint": s.fingerprint,
    })).collect::<Vec<_>>()}))
}

/// Takes the station whose post office answers at `base` for `domain`: its info document fetched,
/// the key listed there whose fingerprint is `typed` found, the document checked with that key,
/// and the key trusted for the domain and the base URL kept as the home's post office. Returns
/// what to tell the user.
///
/// # Errors
///
/// No answer at `base`; no key there has the fingerprint typed; the document is not signed by
/// it or is not for `domain`. Nothing is kept then.
pub fn take(store: &mut Store, base: &str, domain: &str, typed: &str) -> Result<String, Error> {
    let base = base.trim().trim_end_matches('/');
    let domain = domain.trim().to_ascii_lowercase();
    if typed.chars().filter(char::is_ascii_hexdigit).count() < 16 {
        return Err("the fingerprint printed on the station's card, 16 letters and digits".into());
    }
    let info = crate::online::fetch(base, "/info")?;
    let unchecked = crate::start::unverified_payload(&info)
        .ok_or("the station's answer is not an info document")?;
    let listed: Vec<[u8; 32]> = unchecked["keys"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| {
            radiopost::base64url::decode(k["public"].as_str()?)?
                .try_into()
                .ok()
        })
        .collect();
    let Some(key) = listed
        .iter()
        .find(|k| same_fingerprint(typed, &radiopost::crypto::fingerprint(k)))
    else {
        let heard: Vec<String> = listed.iter().map(radiopost::crypto::fingerprint).collect();
        return Err(format!(
            "the station at {base} has no key with the fingerprint {typed} (it has {}): nothing \
             is kept. Check the card, or ask the station's operator.",
            heard.join(", ")
        ));
    };
    let document = radiopost::jws::verify(&info, &crate::start::keys_by_id(&[*key]))
        .map_err(|_| format!("the station's info document is not signed by the key {typed}"))?;
    let domains: Vec<&str> = document["domains"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !domains.iter().any(|d| d.eq_ignore_ascii_case(&domain)) {
        return Err(format!(
            "the station's post office is for {}, not {domain}",
            domains.join(", ")
        ));
    }
    store.add_trust_as(
        &domain,
        &PostOfficeKey {
            public: *key,
            not_before: 0,
            not_after: u64::MAX,
        },
        "fingerprint",
    )?;
    store.post_office = Some(base.to_owned());
    store.save()?;
    Ok(format!(
        "{domain}'s key trusted by its fingerprint {}; its post office is {base}",
        radiopost::crypto::fingerprint(key)
    ))
}
