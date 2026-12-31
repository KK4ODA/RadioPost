// SPDX-License-Identifier: MIT OR Apache-2.0
//! The client and its post office over the Internet (RP-5): enrolling a device with a one-time
//! code (§6.1), renewing the credential (§6.2), the settings (§6.3) and the accept list (§6.5),
//! the station-to-station sessions reported (§6.6), and the gateways the post office lists with
//! those of every post office it knows (§4.4), when the user has the Internet.
//!
//! The post office's API is the one the home names (`post_office`), or the one its domain's DNS
//! records name (RP-1 §7.1). Its key is trusted as `trust` added it, or from the same records, or,
//! when DNS gives none, from its info document anchored on the home's credential (RP-1 §7.3).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use ed25519_dalek::SigningKey;
use radiopost::credential::PostOfficeKey;
use radiopost::{cbor, crypto, gateway_list, jws};
use radiopost_api::{Account, Http, RESOLVER, code_of};
use serde_json::{Value, json};

use crate::store::{Error, Store};

/// The domain of an address.
fn domain_of(address: &str) -> String {
    address
        .rsplit_once('@')
        .map_or(address, |(_, d)| d)
        .to_lowercase()
}

/// The API base URL of the post office for `domain`: the home's, or DNS's.
///
/// # Errors
///
/// None set and none found in DNS.
pub fn post_office(store: &Store, domain: &str) -> Result<String, Error> {
    if let Some(url) = &store.post_office {
        return Ok(url.clone());
    }
    radiopost_api::lookup(RESOLVER, domain).ok_or_else(|| {
        format!(
            "no post office found for {domain} in DNS: name it with `radiopost post-office URL`"
        )
    })
}

/// RP-5 §4.1: the info document of the post office for `domain` (DNS's, or the one at `url`),
/// summed up for a newcomer by [`crate::start::office_summary`]: whether it takes applications,
/// for which domains, and its contact. Checked with the keys DNS gives for the domain; shown
/// unchecked when none signed it, since nothing is done on its word.
///
/// # Errors
///
/// No post office found for the domain, or no answer.
pub fn office_info(domain: &str, url: Option<&str>) -> Result<Value, Error> {
    let domain = domain.trim().trim_start_matches('@').to_lowercase();
    if domain.is_empty() || !domain.contains('.') {
        return Err("a post office's domain, such as radiopost.org".into());
    }
    let base = match url.map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) => u.trim_end_matches('/').to_owned(),
        None => radiopost_api::lookup(RESOLVER, &domain)
            .ok_or_else(|| format!("no post office found for {domain} in DNS"))?,
    };
    let text = fetch(&base, "/info")?;
    let keys = crate::start::keys_by_id(&radiopost_api::keys(RESOLVER, &domain));
    let (document, verified) = match radiopost::jws::verify(&text, &keys) {
        Ok(document) => (document, true),
        Err(_) => (
            crate::start::unverified_payload(&text)
                .ok_or_else(|| format!("{base}/info is not a post office's info document"))?,
            false,
        ),
    };
    Ok(crate::start::office_summary(
        &domain, &base, &document, verified,
    ))
}

/// Where the keys of a post office were found, when [`trust_post_office`] added some.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trusted {
    /// The home already trusted a key for the domain, and its own post office's keys, if it is
    /// that, are as published. A key the user added stays the only one, as `radiopost trust`
    /// means it.
    Already,
    /// Its own post office's keys followed (RP-1 §7.3): a new key added or one no longer listed
    /// dropped. How many keys it trusts now.
    Followed(usize),
    /// From the domain's DNS records (RP-1 §7.1): how many keys.
    Dns(usize),
    /// From the info document at the post office's URL, anchored on this home's credential
    /// (RP-1 §7.3), when DNS gave none: how many keys.
    Info(usize),
    /// None found.
    Nothing,
}

/// The post office's keys, trusted when the home trusts none for the domain yet: from DNS
/// (RP-1 §7.1), else, for its own post office, from the info document at the URL the home
/// enrolled at, anchored on the key that signed its credential (RP-1 §7.3). A computer whose DNS over HTTPS fails (the
/// mountain's, 2026-12-14) still checks the stations of its own post office that way.
#[must_use]
pub fn trust_post_office(store: &Store, domain: &str) -> Trusted {
    let own = store.credential().ok().filter(|c| {
        radiopost::credential::Credential::decode(c).is_some_and(|c| c.body.domain() == domain)
    });
    let held = store
        .trust()
        .ok()
        .and_then(|t| t.keys.get(domain).cloned())
        .unwrap_or_default();
    if !held.is_empty() {
        if own.is_none() || store.pinned(domain) {
            return Trusted::Already;
        }
        return follow(store, domain, &held);
    }
    let keys = radiopost_api::keys(RESOLVER, domain);
    for public in &keys {
        let _ = store.add_trust(
            domain,
            &PostOfficeKey {
                public: *public,
                not_before: 0,
                not_after: u64::MAX,
            },
        );
    }
    if !keys.is_empty() {
        return Trusted::Dns(keys.len());
    }
    let (Some(credential), Some(base)) = (own, store.post_office.as_deref()) else {
        return Trusted::Nothing;
    };
    let Ok(info) = fetch(base, "/info") else {
        return Trusted::Nothing;
    };
    let keys = radiopost::credential::anchored_keys(&credential, &info);
    for key in &keys {
        let _ = store.add_trust(domain, key);
    }
    if keys.is_empty() {
        Trusted::Nothing
    } else {
        Trusted::Info(keys.len())
    }
}

/// Its own post office's keys, as DNS and the info document give them now (RP-1 §7.3): a
/// rotated key is followed, and a revoked one dropped. Held keys stay when neither can be read.
/// Without DNS, a new key is followed once the home's credential is signed with it, at its next
/// renewal.
fn follow(store: &Store, domain: &str, held: &[PostOfficeKey]) -> Trusted {
    let dns = radiopost_api::keys(RESOLVER, domain);
    let info = store
        .post_office
        .as_deref()
        .and_then(|base| fetch(base, "/info").ok());
    let followed =
        radiopost::credential::followed_keys(&dns, info.as_deref(), held).or_else(|| {
            // no DNS, and no held key signed the document: the key that signed this home's
            // credential, renewed since the post office's new key, anchors it (RP-1 §7.3)
            let credential = store.credential().ok()?;
            let keys = radiopost::credential::anchored_keys(&credential, info.as_deref()?);
            (dns.is_empty() && !keys.is_empty()).then_some(keys)
        });
    match followed {
        Some(keys) if !keys.is_empty() && !same_keys(&keys, held) => {
            match store.replace_trust(domain, &keys) {
                Ok(()) => Trusted::Followed(keys.len()),
                Err(_) => Trusted::Already,
            }
        }
        _ => Trusted::Already,
    }
}

fn same_keys(a: &[PostOfficeKey], b: &[PostOfficeKey]) -> bool {
    a.len() == b.len() && a.iter().all(|k| b.contains(k))
}

/// What to tell the user of [`trust_post_office`]'s finding, when it found something.
#[must_use]
pub fn trusted_said(domain: &str, base: &str, trusted: Trusted) -> Option<String> {
    match trusted {
        Trusted::Dns(_) => Some(format!("{domain}'s key trusted from DNS")),
        Trusted::Info(_) => Some(format!(
            "{domain}'s key trusted from its info document at {base}, signed by the key that \
             signed this credential (DNS gave none)"
        )),
        Trusted::Followed(n) => Some(format!(
            "{domain}'s keys updated from DNS and its info document ({n} trusted now)"
        )),
        Trusted::Already | Trusted::Nothing => None,
    }
}

/// RP-5 §6.1: enrolls this device (its key, made now if there is none) for `address` and
/// `operator` with the operator's one-time code, keeps the credential, and remembers where the
/// post office is. Returns what to tell the user.
///
/// # Errors
///
/// No post office found, or it refused the code.
pub fn enroll(
    store: &mut Store,
    url: Option<&str>,
    address: &str,
    operator: &str,
    code: &str,
) -> Result<String, Error> {
    let address = &radiopost::address::lowercase(address.trim());
    let domain = domain_of(address);
    let base = match url {
        Some(u) => u.trim_end_matches('/').to_owned(),
        None => post_office(store, &domain)?,
    };
    let key = device_key(store)?;
    let credential = radiopost_api::enroll(&base, address, &operator.to_uppercase(), code, &key)?;
    let body = store.set_credential(&credential)?;
    store.post_office = Some(base.clone());
    // a code by post answers the application for the same account: it is done
    if store.application.as_ref().is_some_and(|a| {
        a["address"]
            .as_str()
            .is_some_and(|x| radiopost::address::same(x, &body.address))
    }) {
        store.application = None;
    }
    store.save()?;
    let found = trust_post_office(store, &domain);
    let mut said = format!(
        "{} ({}) enrolled at {base}, credential {}",
        body.address, body.operator, body.serial
    );
    if let Some(how) = trusted_said(&domain, &base, found) {
        let _ = write!(said, "; {how}");
    } else if found == Trusted::Nothing {
        let _ = write!(
            said,
            "; trust {domain}'s key with the line its operator gives (`radiopost trust …`)"
        );
    }
    Ok(said)
}

/// How long a device grant lasts unless the user says (RP-5 §6.10 allows an hour at most).
pub const GRANT_MINUTES: u64 = 10;

/// RP-5 §6.10: a grant from this device, good for `minutes` (1 to 60), for a new device of the same
/// account to enroll with. Returns its text, which the user carries to the new device (copied,
/// typed or as a QR code); it is never sent by radio.
///
/// # Errors
///
/// No credential, or no post office known.
pub fn grant(store: &Store, minutes: u64) -> Result<radiopost::grant::Grant, Error> {
    if !(1..=60).contains(&minutes) {
        return Err("a grant lasts 1 to 60 minutes".into());
    }
    let credential = store.credential()?;
    let key = store.device()?;
    let base = store
        .post_office
        .clone()
        .ok_or("no post office is known yet: renew or enroll this device first")?;
    let mut id = [0u8; 16];
    getrandom::fill(&mut id).map_err(|e| e.to_string())?;
    Ok(radiopost::grant::Grant::make(
        &credential,
        id,
        now() + minutes * 60,
        &base,
        &key,
    ))
}

/// A grant's text as a QR code (ISO/IEC 18004, the lowest error correction that fits), for a
/// phone to scan: its width in modules and each row's modules, `1` dark, top to bottom, with no
/// quiet zone. `None` when the text does not fit a QR code.
#[must_use]
pub fn qr_modules(text: &str) -> Option<Value> {
    let code =
        qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::L).ok()?;
    let width = code.width();
    let dark: String = code
        .to_colors()
        .iter()
        .map(|c| if *c == qrcode::Color::Dark { '1' } else { '0' })
        .collect();
    let rows: Vec<&str> = (0..width)
        .map(|r| &dark[r * width..(r + 1) * width])
        .collect();
    Some(json!({"width": width, "rows": rows}))
}

/// RP-5 §6.1 with a device grant (§6.10): enrolls this device (its key, made now if there is
/// none) in the account of the device that made `grant`, at the post office the grant names,
/// keeps the credential, and remembers the post office. Returns what to tell the user.
///
/// # Errors
///
/// The text is not a grant, or the post office refused it.
pub fn enroll_granted(store: &mut Store, grant: &str) -> Result<String, Error> {
    let read = radiopost::grant::Grant::from_text(grant)
        .ok_or("that is not a device grant: copy the whole text the other device shows")?;
    let base = read.base_url.trim_end_matches('/').to_owned();
    let key = device_key(store)?;
    let credential = radiopost_api::enroll_granted(&base, grant, &key)?;
    let body = store.set_credential(&credential)?;
    store.post_office = Some(base.clone());
    store.save()?;
    let domain = domain_of(&body.address);
    let found = trust_post_office(store, &domain);
    let mut said = format!(
        "{} ({}) added at {base} by another of its devices, credential {}",
        body.address, body.operator, body.serial
    );
    if let Some(how) = trusted_said(&domain, &base, found) {
        let _ = write!(said, "; {how}");
    }
    Ok(said)
}

/// This device's key, made now if there is none: it never leaves the computer.
pub(crate) fn device_key(store: &Store) -> Result<SigningKey, Error> {
    if let Ok(k) = store.device() {
        return Ok(k);
    }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
    let k = SigningKey::from_bytes(&seed);
    store.set_device(&k)?;
    Ok(k)
}

/// RP-5 §6.7: asks the post office of `address`'s domain for an account, from this device (its
/// key made now if there is none), and keeps the application to ask after. Returns what to tell
/// the user.
///
/// # Errors
///
/// No post office found, or it refused the application.
pub fn apply(
    store: &mut Store,
    url: Option<&str>,
    address: &str,
    operator: &str,
    name: &str,
    contact: &str,
) -> Result<String, Error> {
    let address = address.trim().to_lowercase();
    let operator = operator.trim().to_uppercase();
    let domain = domain_of(&address);
    let base = match url {
        Some(u) => u.trim_end_matches('/').to_owned(),
        None => post_office(store, &domain)?,
    };
    let key = device_key(store)?;
    let answer = radiopost_api::apply(
        &base,
        &address,
        &operator,
        name.trim(),
        contact.trim(),
        &key,
    )?;
    let id = answer["application"].as_str().unwrap_or("").to_owned();
    store.application = Some(json!({
        "id": id, "base": base, "address": address, "operator": operator,
        "name": name.trim(), "contact": contact.trim(), "status": "pending",
        "expires": answer["expires"],
    }));
    store.save()?;
    if answer["status"] == "approved" {
        // RP-5 §6.7: a test post office approves as the application arrives
        let app = check_application(store)?;
        return Ok(app["said"].as_str().unwrap_or("Approved.").to_owned());
    }
    Ok(format!(
        "Applied for {address} ({operator}) at {base}. The post office's operators decide; \
         this client asks how it stands and takes the credential once it is approved."
    ))
}

/// RP-5 §6.7: asks where the application stands. Approved, the credential is kept, the post
/// office remembered and its key trusted from DNS, and the application set aside; declined or
/// sent by postcard, the application keeps what the post office said. Returns the application,
/// with `said`, what to tell the user.
///
/// # Errors
///
/// No application waiting, or no answer.
pub fn check_application(store: &mut Store) -> Result<Value, Error> {
    let mut app = store.application.clone().ok_or("no application waiting")?;
    if let Some(gateway) = app["by_radio"].as_str() {
        return Err(format!(
            "the application went by radio: call {gateway} again to ask after it"
        ));
    }
    let base = app["base"].as_str().unwrap_or("").to_owned();
    let id = app["id"].as_str().unwrap_or("").to_owned();
    let answer = match radiopost_api::application(&base, &id) {
        Ok(a) => a,
        Err(e) if e.contains("404") => json!({"status": "forgotten"}),
        Err(e) => return Err(e),
    };
    let status = answer["status"].as_str().unwrap_or("pending").to_owned();
    app["status"] = json!(status);
    let said = match status.as_str() {
        "approved" => {
            let bytes = answer["credential"]
                .as_str()
                .and_then(radiopost::base64url::decode)
                .ok_or("the post office's answer held no credential")?;
            let body = store.set_credential(&bytes)?;
            store.post_office = Some(base.clone());
            store.application = None;
            store.save()?;
            let _ = trust_post_office(store, &domain_of(&body.address));
            format!(
                "Approved: {} ({}), credential {}. Welcome to RadioPost.",
                body.address, body.operator, body.serial
            )
        }
        "declined" => {
            app["text"] = answer["text"].clone();
            format!(
                "Declined: {}",
                answer["text"]
                    .as_str()
                    .unwrap_or("the post office gave no reason")
            )
        }
        "postcard" => "The post office is sending a code by post to the address on your licence. \
                       When the card comes, enroll with its code."
            .to_owned(),
        "forgotten" => "The post office no longer knows this application: apply again.".to_owned(),
        _ => "Still waiting for the post office's operators.".to_owned(),
    };
    if status != "approved" {
        store.application = Some(app.clone());
        store.save()?;
    }
    app["said"] = json!(said);
    Ok(app)
}

/// RP-5 §7, and what the post office adds to it: one request under `/office/` as this device's
/// credential, sharing `token` between requests. Returns the status and the body, so that the
/// caller shows a refusal as the post office gave it.
///
/// # Errors
///
/// No credential, a path outside `/office/`, or no answer.
pub fn office(
    store: &Store,
    token: &Arc<Mutex<Option<String>>>,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Value), Error> {
    office_reading(
        store,
        token,
        method,
        path,
        body,
        radiopost_api::ANSWER_LIMIT,
    )
}

/// As [`office`], reading answers of up to `limit` bytes: a backup carries the mailboxes.
///
/// # Errors
///
/// No credential, a path outside `/office/`, or no answer.
pub fn office_reading(
    store: &Store,
    token: &Arc<Mutex<Option<String>>>,
    method: &str,
    path: &str,
    body: Option<&Value>,
    limit: u64,
) -> Result<(u16, Value), Error> {
    if !path.starts_with("/office/") || path.contains("..") {
        return Err(format!("{path} is not an operator's request"));
    }
    if !matches!(method, "GET" | "POST" | "PUT" | "DELETE") {
        return Err(format!("no {method}"));
    }
    let me = store.me()?;
    let base = post_office(store, &domain_of(&me.address))?;
    let mut api = Http::new(
        &base,
        Arc::new(Account {
            credential: store.credential()?,
            key: store.device()?,
        }),
        Arc::clone(token),
    )
    .reading_up_to(limit);
    match api.call(method, path, body) {
        Ok((status, answer)) => Ok((status, answer.unwrap_or(Value::Null))),
        Err(code) => Err(format!("the post office: {}", code.name())),
    }
}

/// The API as this user, logged in with the home's credential.
fn http(store: &Store) -> Result<Http, Error> {
    let credential = store.credential()?;
    let me = store.me()?;
    let base = post_office(store, &domain_of(&me.address))?;
    Ok(Http::new(
        &base,
        Arc::new(Account {
            credential,
            key: store.device()?,
        }),
        Arc::new(Mutex::new(None)),
    ))
}

/// One request as this user: the body of a 2xx answer, or why not.
fn ask(store: &Store, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Error> {
    let mut api = http(store)?;
    match api.call(method, path, body) {
        Ok((status, answer)) if status < 300 => Ok(answer.unwrap_or(Value::Null)),
        Ok((status, answer)) => Err(format!(
            "the post office refused ({status} {})",
            code_of(answer.as_ref()).name()
        )),
        Err(code) => Err(format!("the post office: {}", code.name())),
    }
}

/// One request to the home post office as this user (RP-5 §6.12's held copies): the body of a
/// 2xx answer, or why not.
///
/// # Errors
///
/// No credential, a refusal, or no answer.
pub fn ask_home(
    store: &Store,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<Value, Error> {
    ask(store, method, path, body)
}

/// RP-5 §6.2: a new credential for this device, kept.
///
/// # Errors
///
/// The post office could not be reached or refused.
pub fn renew(store: &Store) -> Result<String, Error> {
    let bytes = renewal(store)?;
    let body = store.set_credential(&bytes)?;
    // a contact: the post office's keys followed, should it have a new one (RP-1 §7.3)
    let _ = trust_post_office(store, &domain_of(&body.address));
    Ok(described(&body))
}

/// RP-5 §6.2: a new credential for this device, as the post office issued it, not yet kept: the
/// panel keeps it only between sessions ([`Store::set_credential`]).
///
/// # Errors
///
/// The post office could not be reached or refused.
pub fn renewal(store: &Store) -> Result<Vec<u8>, Error> {
    let answer = ask(store, "POST", "/credentials", Some(&json!({})))?;
    answer
        .get("credential")
        .and_then(Value::as_str)
        .and_then(radiopost::base64url::decode)
        .ok_or_else(|| "the post office's answer held no credential".into())
}

/// A credential as a renewal says it: its serial, address and callsign.
#[must_use]
pub fn described(body: &radiopost::credential::Body) -> String {
    format!(
        "credential {} for {} ({})",
        body.serial, body.address, body.operator
    )
}

/// The key IDs (hex) the revocation list at `api` names (RP-1 §8 `kids`), its signature not
/// checked: for [`crate::renewal::key_withdrawn`] alone, which only renews early on it. Empty
/// when it cannot be fetched or read.
pub(crate) fn revoked_kids_unchecked(api: &str) -> Vec<String> {
    let Ok(text) = fetch(api, "/revocations") else {
        return Vec::new();
    };
    text.split('.')
        .nth(1)
        .and_then(radiopost::base64url::decode)
        .and_then(|p| serde_json::from_slice::<Value>(&p).ok())
        .and_then(|v| {
            v.get("kids")?.as_array().map(|k| {
                k.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// A document from a post office's API, as text.
pub(crate) fn fetch(api: &str, path: &str) -> Result<String, Error> {
    let http = Http::anonymous(api);
    match http.send_text("GET", path, None, None) {
        Ok((200, text)) => Ok(text.trim().to_owned()),
        Ok((status, _)) => Err(format!("{api}{path} answered {status}")),
        Err(_) => Err(format!("cannot reach {api}")),
    }
}

/// RP-5 §4.4: the gateway list of each post office the home's `/post-offices` names (`known`),
/// each API asked once, into `lists` by domain. One that does not answer keeps its last list; one
/// that does not verify is dropped; each says why in `errors`. Those no longer named are dropped.
fn other_lists(
    home: &str,
    known: &Value,
    at: u64,
    lists: &mut serde_json::Map<String, Value>,
    errors: &mut serde_json::Map<String, Value>,
) {
    let entries = gateway_list::entries(known);
    // each API once, the home's own entry passed over (RP-5 §4.4)
    let asked = gateway_list::by_api(&entries, home);
    lists.retain(|d, _| asked.iter().any(|e| &e.domain == d));
    for entry in &asked {
        // what befalls a list befalls every domain naming its API
        let say = |errors: &mut serde_json::Map<String, Value>, why: String| {
            for d in &entry.domains {
                errors.insert(d.clone(), json!(why));
            }
        };
        let text = match fetch(&entry.api, "/gateways") {
            Ok(text) => text,
            Err(why) => {
                say(errors, why);
                continue;
            }
        };
        let info = fetch(&entry.api, "/info").ok();
        match gateway_list::verify_list(entry, info.as_deref(), &text) {
            Ok(records) => {
                lists.insert(
                    entry.domain.clone(),
                    json!({"api": entry.api, "fetched": at, "gateways": records}),
                );
            }
            Err(code) => {
                lists.remove(&entry.domain);
                say(
                    errors,
                    format!(
                        "its gateway list is not signed by its keys ({})",
                        code.name()
                    ),
                );
            }
        }
    }
}

/// RP-5 §4.4: the gateways the user's post office lists, and those of every post office it names
/// in `/post-offices`. The home's list is checked with the keys the home trusts for the domain and
/// those its signed info document adds (RP-1 §7.2); each other list with the keys its entry gives,
/// or that its own info document adds, signed by one of them. Each API is asked once; a list that
/// does not come keeps the last one checked, and one that does not verify is left out. The home's
/// record wins a callsign; one listed by two others is kept from each, and named ambiguous. When
/// the home says `gateways: "listed"`, only its own are taken: it lets no other gateway in (§2).
/// Kept in the home, for the radio when there is no Internet. Returns how many it lists.
///
/// # Errors
///
/// No identity or post office, no answer, or a list the post office's keys did not sign.
pub fn gateways(store: &mut Store) -> Result<usize, Error> {
    let list = gateway_list(store)?;
    let count = list["gateways"].as_array().map_or(0, Vec::len);
    store.gateway_list = Some(list);
    store.save()?;
    Ok(count)
}

/// How often the panel fetches the gateway list by itself (RP-5 §4.4), when the Internet answers:
/// a gateway's channels and `scan_s` change with its operator's settings.
pub const GATEWAYS_EVERY_S: u64 = 6 * 3600;

/// Whether the kept gateway list is missing or older than [`GATEWAYS_EVERY_S`] at `now`.
#[must_use]
pub fn gateways_due(store: &Store, now: u64) -> bool {
    store
        .gateway_list
        .as_ref()
        .and_then(|l| l["fetched"].as_u64())
        .is_none_or(|at| now.saturating_sub(at) >= GATEWAYS_EVERY_S)
}

/// [`gateways`]' fetch and checks, writing nothing: the list to keep as the store's
/// `gateway_list`. The panel fetches it with no lock held and keeps it between sessions.
///
/// # Errors
/// As [`gateways`]: no post office, no trusted key, or a list that did not come or is not signed.
pub fn gateway_list(store: &Store) -> Result<Value, Error> {
    let domain = domain_of(&store.me()?.address);
    let base = post_office(store, &domain)?;
    let _ = trust_post_office(store, &domain);
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let trusted: HashMap<String, [u8; 32]> = store
        .trust()?
        .keys
        .get(&domain)
        .into_iter()
        .flatten()
        .filter(|k| k.not_before <= at && at <= k.not_after)
        .map(|k| (cbor::hex(&crypto::kid(&k.public)), k.public))
        .collect();
    if trusted.is_empty() {
        return Err(format!(
            "this home trusts no key of {domain}'s post office: add it in Setup (`radiopost trust`)"
        ));
    }
    let info = fetch(&base, "/info").ok();
    let keys = jws::accepted_keys(&trusted, info.as_deref());
    let document = jws::verify(&fetch(&base, "/gateways")?, &keys).map_err(|code| {
        format!(
            "the gateway list is not signed by {domain}'s post office ({})",
            code.name()
        )
    })?;
    let home_gateways = document["gateways"].as_array().cloned().unwrap_or_default();
    let listed = info
        .as_deref()
        .and_then(|i| jws::verify(i, &keys).ok())
        .is_some_and(|i| i["gateways"] == "listed");
    // the lists last checked, kept for a post office that does not answer now
    let mut lists: serde_json::Map<String, Value> = store
        .gateway_list
        .as_ref()
        .and_then(|l| l["lists"].as_object().cloned())
        .unwrap_or_default();
    let mut errors = serde_json::Map::new();
    if listed {
        lists.clear();
    } else if let Some(known) = fetch(&base, "/post-offices")
        .ok()
        .and_then(|t| jws::verify(&t, &keys).ok())
    {
        other_lists(&domain, &known, at, &mut lists, &mut errors);
    } else {
        errors.insert(
            domain.clone(),
            json!("its list of post offices did not come, or is not signed by its keys"),
        );
    }
    let others: Vec<(String, Vec<Value>)> = lists
        .iter()
        .map(|(d, l)| {
            (
                d.clone(),
                l["gateways"].as_array().cloned().unwrap_or_default(),
            )
        })
        .collect();
    let merged = gateway_list::merge(&domain, &home_gateways, &others);
    Ok(json!({
        "domain": domain, "fetched": at, "issued": document["issued"],
        "gateways": merged.gateways, "ambiguous": merged.ambiguous,
        "lists": lists, "errors": errors,
    }))
}

/// RP-5 §6.3: the settings, after `change`'s members are set (a member set to `null` is
/// removed). `PUT` replaces the settings whole, so the change is merged into what is there.
///
/// # Errors
///
/// The post office could not be reached or refused.
pub fn settings(store: &Store, change: Option<&Value>) -> Result<Value, Error> {
    let now = ask(store, "GET", "/settings", None)?;
    let Some(change) = change else {
        return Ok(now);
    };
    let mut merged = now.as_object().cloned().unwrap_or_default();
    for (k, v) in change.as_object().ok_or("a change is a JSON object")? {
        if v.is_null() {
            merged.remove(k);
        } else {
            merged.insert(k.clone(), v.clone());
        }
    }
    ask(store, "PUT", "/settings", Some(&Value::Object(merged)))?;
    ask(store, "GET", "/settings", None)
}

/// RP-5 §4.7: the template with this fingerprint (16 lowercase hex digits) from the post office at
/// `api`, its bytes checked to hash to it. Anyone may ask: no credential.
///
/// # Errors
///
/// The post office could not be reached, does not hold it, or answered with something else.
pub fn template(api: &str, fingerprint: &str) -> Result<Vec<u8>, Error> {
    let text = fetch(api, &format!("/forms/{fingerprint}"))?;
    let answer: Value = serde_json::from_str(&text).map_err(|e| format!("{api}: {e}"))?;
    let bytes = answer["template"]
        .as_str()
        .and_then(radiopost::base64url::decode)
        .ok_or_else(|| format!("{api}: no template in its answer"))?;
    let hashed = radiopost::cbor::hex(&radiopost::crypto::sha256(&bytes)[..8]);
    if hashed != fingerprint {
        return Err(format!("{api} answered with another template ({hashed})"));
    }
    Ok(bytes)
}

/// RP-5 §6.8: hands this template (its deterministic CBOR) in to the user's post office.
///
/// # Errors
///
/// The post office could not be reached or refused.
pub fn hand_in_template(store: &Store, bytes: &[u8]) -> Result<(), Error> {
    let fingerprint = radiopost::cbor::hex(&radiopost::crypto::sha256(bytes)[..8]);
    let body = json!({"template": radiopost::base64url::encode(bytes)});
    ask(store, "PUT", &format!("/forms/{fingerprint}"), Some(&body)).map(|_| ())
}

/// RP-5 §6.5: the accept list, after adding and removing entries.
///
/// # Errors
///
/// The post office could not be reached or refused.
pub fn accept_list(store: &Store, add: &[String], remove: &[String]) -> Result<Vec<String>, Error> {
    let answer = if add.is_empty() && remove.is_empty() {
        ask(store, "GET", "/accept-list", None)?
    } else {
        ask(
            store,
            "POST",
            "/accept-list",
            Some(&json!({"add": add, "remove": remove})),
        )?
    };
    Ok(answer
        .get("entries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_str().map(str::to_owned))
        .collect())
}

/// RP-5 §6.9: the lists that name this account, fetched and kept for when there is no Internet.
///
/// # Errors
///
/// The post office could not be reached or refused: what was kept stays.
pub fn lists(store: &mut Store) -> Result<Vec<Value>, Error> {
    let answer = ask(store, "GET", "/lists", None)?;
    let lists = answer["lists"].as_array().cloned().unwrap_or_default();
    store.lists = Some(json!({"fetched": now(), "lists": lists}));
    store.save()?;
    Ok(lists)
}

/// RP-5 §6.9: an owner's change to a list, replacing its name and sets whole; the kept lists
/// fetched again after.
///
/// # Errors
///
/// The post office could not be reached or refused (not an owner, an address or callsign that is
/// none, no owner left, too many).
pub fn change_list(store: &mut Store, address: &str, list: &Value) -> Result<Value, Error> {
    let address = radiopost::address::lowercase(address.trim());
    let body = json!({
        "name": list["name"].as_str().unwrap_or(""),
        "owners": list["owners"], "senders": list["senders"],
        "members": list["members"], "gateways": list["gateways"],
    });
    let answer = ask(store, "PUT", &format!("/lists/{address}"), Some(&body))?;
    lists(store)?;
    Ok(answer)
}

/// RP-5 §6.13: the role mailboxes this account is a trustee of, each with its trustees, its
/// volunteers' credentials and its unused codes.
///
/// # Errors
///
/// The post office could not be reached or refused.
pub fn roles(store: &Store) -> Result<Vec<Value>, Error> {
    let answer = ask(store, "GET", "/roles", None)?;
    Ok(answer["roles"].as_array().cloned().unwrap_or_default())
}

/// RP-5 §6.13: a trustee's code for a volunteer of a role mailbox, under the volunteer's
/// callsign, good for a week.
///
/// # Errors
///
/// The post office could not be reached or refused (not a trustee, a callsign that is none, or
/// an operator's callsign).
pub fn role_code(store: &Store, role: &str, operator: &str) -> Result<Value, Error> {
    let role = radiopost::address::lowercase(role.trim());
    let body = json!({"operator": operator.trim().to_uppercase()});
    ask(store, "POST", &format!("/roles/{role}/codes"), Some(&body))
}

/// RP-5 §6.13: a volunteer of a role mailbox removed: every credential under the callsign
/// revoked and its unused codes dropped. Answers the serials revoked.
///
/// # Errors
///
/// As [`role_code`].
pub fn role_revoke(store: &Store, role: &str, operator: &str) -> Result<Vec<u64>, Error> {
    let role = radiopost::address::lowercase(role.trim());
    let body = json!({"operator": operator.trim().to_uppercase()});
    let answer = ask(store, "POST", &format!("/roles/{role}/revoke"), Some(&body))?;
    Ok(answer["revoked"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default())
}

/// RP-5 §6.9: who has each of a list's messages of the last 30 days, for its senders and owners.
///
/// # Errors
///
/// The post office could not be reached or refused (not a sender or an owner).
pub fn list_messages(store: &Store, address: &str) -> Result<Vec<Value>, Error> {
    let address = radiopost::address::lowercase(address.trim());
    let answer = ask(store, "GET", &format!("/lists/{address}/messages"), None)?;
    Ok(answer["messages"].as_array().cloned().unwrap_or_default())
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// RP-5 §6.6: the station-to-station sessions waiting, reported oldest first. Each session the
/// post office answered leaves the home; the lines say what came of each.
///
/// # Errors
///
/// The post office could not be reached, or refused the request as a whole: the sessions stay.
pub fn send_reports(store: &mut Store) -> Result<Vec<String>, Error> {
    if store.reports.is_empty() {
        return Ok(Vec::new());
    }
    let answer = ask(
        store,
        "POST",
        "/direct",
        Some(&json!({"sessions": store.reports})),
    )?;
    let results = answer
        .get("sessions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut said = Vec::new();
    for (session, result) in store.reports.iter().zip(&results) {
        let when = session["started"].as_u64().unwrap_or(0);
        if let Some(name) = result.get("name").and_then(Value::as_str) {
            said.push(format!("session at {when}: refused, {name}"));
            continue;
        }
        let statuses: Vec<String> = result
            .get("results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|r| {
                let id = r["id"].as_str().unwrap_or("?");
                let status = r["status"]
                    .as_str()
                    .or_else(|| r["name"].as_str())
                    .unwrap_or("?");
                format!("{id} {status}")
            })
            .collect();
        said.push(format!("session at {when}: {}", statuses.join(", ")));
    }
    let answered = results.len().min(store.reports.len());
    store.reports.drain(..answered);
    store.save()?;
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::qr_modules;

    #[test]
    fn a_grant_sized_text_makes_a_square_qr_code() {
        // a grant carries a credential, a URL and a signature: about 600 characters of base64url
        let text = "A".repeat(600);
        let qr = qr_modules(&text).expect("fits");
        let width = usize::try_from(qr["width"].as_u64().unwrap()).unwrap();
        let rows = qr["rows"].as_array().unwrap();
        assert_eq!(rows.len(), width);
        assert!(rows.iter().all(|r| r.as_str().unwrap().len() == width));
        // the finder pattern's top row: seven dark modules in the corner
        assert!(rows[0].as_str().unwrap().starts_with("1111111"));
        assert!(
            qr_modules(&"A".repeat(5000)).is_none(),
            "past a QR code's capacity"
        );
    }
}
