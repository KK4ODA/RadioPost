// SPDX-License-Identifier: MIT OR Apache-2.0
//! Copies of recent mail held at another, independent post office (design 14, RP-5 §6.12): a
//! user who opts in can read the last days of their mail in the RadioPost client while their own
//! post office is down.
//!
//! **The home post office** names one holding post office ([`set_holder`]); each user opts in or
//! out ([`opt`], `PUT /held-copies`). Every hour the holder asks at [`FETCH_PATH`], signing its
//! request with its own post office key, which the home post office checks against the keys it
//! trusts for the holder's domain (the known post offices, RP-1 §7.5). The answer
//! ([`answer_fetch`]) carries, for the accounts that opted in and fit the holder's room, each new
//! message sealed to every device key the home post office has a current credential for
//! (`radiopost_api::sealing::seal_to_devices`), and those device keys.
//!
//! **The holding post office** keeps its arrangements in `held/arrangements.json` and each
//! account's copies in `held/<home>/<account>.json` ([`fetch_once`]): a message's sealed bytes,
//! a hash of its `Message-ID`, when it came and its size. It cannot open them. It keeps
//! [`KEEP_DAYS`] days and [`KEEP_MB`] MB an account, deletes an account the answer no longer
//! names, and serves an account's copies only to a credential of that account whose device the
//! last answer listed ([`held_for`], `GET /held-copies/held`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use radiopost::base64url;
use radiopost::credential::Trust;
use radiopost::crypto;
use serde_json::{Value as Json, json};

use crate::office::PostOffice;
use crate::recent::{Choice, Kept};

/// Where a holding post office asks a home post office for its copies (a signed `POST`).
pub const FETCH_PATH: &str = "/held-copies/fetch";

/// Where a user opts in or out at their home post office, and reads how it stands.
pub const USER_PATH: &str = "/held-copies";

/// Where a user reads their copies at the holding post office.
pub const HELD_PATH: &str = "/held-copies/held";

/// Days of mail held for each account.
pub const KEEP_DAYS: u64 = 7;

/// Megabytes of mail held for each account.
pub const KEEP_MB: u64 = 50;

/// How often a holding post office asks.
pub const FETCH_EVERY: Duration = Duration::from_secs(3600);

/// How far a request's time may be from the home post office's clock.
pub const CLOCK_SLACK_S: u64 = 600;

/// How long a home post office may go unasked before Health fails it.
pub const STALE_AFTER_S: u64 = 26 * 3600;

const HOME_FILE: &str = "held-copies.json";
const HOLDER_FOLDER: &str = "held";
const ARRANGEMENTS: &str = "arrangements.json";

fn read(path: &Path) -> Json {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| json!({}))
}

fn write(path: &Path, value: &Json) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let text = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    crate::standby::write_private(path, &text)
}

fn strings(v: &Json) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .map(str::to_owned)
        .collect()
}

fn domain_of(account: &str) -> &str {
    account.rsplit_once('@').map_or("", |(_, d)| d)
}

fn is_domain(d: &str) -> bool {
    !d.is_empty()
        && d.len() <= 253
        && d.contains('.')
        && d.split('.').all(|l| {
            !l.is_empty()
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// An account whose address can name a file: no folder, no hidden file.
fn safe_account(a: &str) -> bool {
    !a.starts_with('.')
        && a.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"@.-_+".contains(&b))
}

/// A short, fixed name for a message that says nothing of what it holds.
fn id_of(message_id: &str) -> String {
    radiopost::cbor::hex(&crypto::sha256(message_id.as_bytes())[..12])
}

// -- the home post office ----------------------------------------------------------------------

/// The home post office's arrangement: the holder named, the accounts that opted in (in the order
/// they did), and what the holder's last request took.
#[must_use]
pub fn home(dir: &Path) -> Json {
    read(&dir.join(HOME_FILE))
}

fn save_home(dir: &Path, value: &Json) -> Result<(), String> {
    write(&dir.join(HOME_FILE), value)
}

/// Names the post office that holds the copies (`None` ends the arrangement). The accounts'
/// choices are kept: they opted in to their copies being held, and the next holder holds them.
///
/// # Errors
///
/// Not a domain, the post office's own, or the file could not be written.
pub fn set_holder(dir: &Path, holder: Option<&str>, own: &[String]) -> Result<Json, String> {
    let mut h = home(dir);
    match holder.map(radiopost::address::lowercase) {
        Some(d) if !is_domain(&d) => return Err(format!("{d} is not a domain")),
        Some(d) if own.contains(&d) => {
            return Err(format!(
                "{d} is this post office: copies are held elsewhere"
            ));
        }
        Some(d) => {
            if h["holder"].as_str() != Some(d.as_str()) {
                h["asked_at"] = Json::Null;
                h["taken"] = json!([]);
                h["refused"] = json!([]);
            }
            h["holder"] = d.into();
        }
        None => {
            h["holder"] = Json::Null;
            h["taken"] = json!([]);
            h["refused"] = json!([]);
        }
    }
    save_home(dir, &h)?;
    Ok(h)
}

/// `account` opts in (`on`) or out. Opting out takes it off the list; the holder deletes its
/// copies at its next request.
///
/// # Errors
///
/// The file could not be written.
pub fn opt(dir: &Path, account: &str, on: bool) -> Result<(), String> {
    let account = radiopost::address::lowercase(account);
    let mut h = home(dir);
    let mut list = strings(&h["accounts"]);
    list.retain(|a| a != &account);
    if on {
        list.push(account);
    }
    h["accounts"] = json!(list);
    save_home(dir, &h)
}

/// How it stands for `account`, as `GET /held-copies` answers it: the holder (and where its API
/// is, from the known post offices), whether the account opted in, and `state`: `off`, `on` (the
/// holder's last request took it), `waiting` (opted in, not yet asked for), `refused` (the
/// holder is full) or `unavailable` (no holder named).
#[must_use]
pub fn user_state(dir: &Path, account: &str, holder_api: Option<&str>) -> Json {
    let account = radiopost::address::lowercase(account);
    let h = home(dir);
    let on = strings(&h["accounts"]).contains(&account);
    let holder = h["holder"].as_str();
    let state = match (holder, on) {
        (None, _) => "unavailable",
        (Some(_), false) => "off",
        _ if strings(&h["taken"]).contains(&account) => "on",
        _ if strings(&h["refused"]).contains(&account) => "refused",
        _ => "waiting",
    };
    json!({"holder": holder, "holder_api": holder_api, "on": on, "state": state,
           "keep_days": KEEP_DAYS, "keep_mb": KEEP_MB, "asked_at": h["asked_at"]})
}

/// The request a holding post office signs (its bytes are what the signature covers).
#[must_use]
pub fn request_text(
    holder: &str,
    home: &str,
    at: u64,
    after: &BTreeMap<String, u64>,
    room: u64,
) -> String {
    json!({"holder": holder, "home": home, "at": at, "after": after, "room": room}).to_string()
}

fn signed_by(trust: &Trust, domain: &str, text: &str, signature: &[u8], at: u64) -> bool {
    trust.keys.get(domain).is_some_and(|keys| {
        keys.iter().any(|k| {
            k.not_before <= at
                && at < k.not_after
                && crypto::verify(
                    crypto::context::HELD_COPIES,
                    text.as_bytes(),
                    signature,
                    &k.public,
                )
        })
    })
}

/// What [`answer_fetch`] needs of the post office, taken under its lock so the mail is read
/// without it.
pub struct Snapshot {
    /// The domains the post office serves.
    pub domains: Vec<String>,
    /// The keys it trusts, by domain.
    pub trust: Trust,
    /// The current device keys of each account that opted in and still is one.
    pub devices: BTreeMap<String, Vec<[u8; 32]>>,
}

impl Snapshot {
    /// Taken from `office`, for the accounts opted in at `dir`.
    #[must_use]
    pub fn of(dir: &Path, office: &PostOffice) -> Snapshot {
        let devices = strings(&home(dir)["accounts"])
            .into_iter()
            .filter(|a| office.state.accounts.contains(a))
            .map(|a| {
                let keys = office.devices_of(&a);
                (a, keys)
            })
            .collect();
        Snapshot {
            domains: office.config.domains.clone(),
            trust: office.trust(),
            devices,
        }
    }
}

/// Device keys by account.
type Devices = BTreeMap<String, Vec<[u8; 32]>>;

/// The accounts that opted in split by the holder's room, in the order they opted in: those
/// taken, those refused, and the device keys of each taken. An account with no device is left
/// out: there would be nothing it could read.
fn by_room(h: &Json, snapshot: &Snapshot, room: usize) -> (Vec<String>, Vec<String>, Devices) {
    let mut taken = Vec::new();
    let mut refused = Vec::new();
    let mut devices = BTreeMap::new();
    for account in strings(&h["accounts"]) {
        let keys = snapshot.devices.get(&account).cloned().unwrap_or_default();
        if keys.is_empty() {
            continue;
        }
        if taken.len() < room {
            devices.insert(account.clone(), keys);
            taken.push(account);
        } else {
            refused.push(account);
        }
    }
    (taken, refused, devices)
}

/// Reads the chosen accounts' mail since each one's time (as [`crate::recent::read`]).
pub type ReadMail<'a> =
    dyn Fn(&Choice, &BTreeMap<String, u64>) -> Result<BTreeMap<String, Vec<Kept>>, String> + 'a;

/// Answers a holding post office's request (`body`: `request`, the text it signed, and
/// `signature`, base64url). `read` reads the accounts' mail since each `after` (as
/// [`crate::recent::read`]). Returns the HTTP status and the answer.
pub fn answer_fetch(
    dir: &Path,
    snapshot: &Snapshot,
    body: &Json,
    read: &ReadMail<'_>,
    at: u64,
) -> (u16, Json) {
    let refuse = |status: u16, why: &str| (status, json!({"error": why}));
    let text = body["request"].as_str().unwrap_or_default();
    let Some(signature) = body["signature"].as_str().and_then(base64url::decode) else {
        return refuse(400, "no signature");
    };
    let Ok(request) = serde_json::from_str::<Json>(text) else {
        return refuse(400, "no request");
    };
    let mut h = home(dir);
    let Some(holder) = h["holder"].as_str().map(str::to_owned) else {
        return refuse(410, "this post office has no copies held elsewhere");
    };
    if request["holder"].as_str() != Some(holder.as_str()) {
        return refuse(
            410,
            "this post office's copies are held by another post office",
        );
    }
    let home_domain = request["home"].as_str().unwrap_or_default();
    if !snapshot.domains.iter().any(|d| d == home_domain) {
        return refuse(403, "a request for another post office");
    }
    let when = request["at"].as_u64().unwrap_or(0);
    if when.abs_diff(at) > CLOCK_SLACK_S {
        return refuse(403, "the request's time is not now");
    }
    if !signed_by(&snapshot.trust, &holder, text, &signature, at) {
        return refuse(
            403,
            "the request is not signed by a key of the holding post office",
        );
    }
    let room = usize::try_from(request["room"].as_u64().unwrap_or(0)).unwrap_or(usize::MAX);
    let (taken, refused, devices) = by_room(&h, snapshot, room);
    let after: BTreeMap<String, u64> = request["after"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(a, _)| taken.contains(*a))
        .filter_map(|(a, t)| Some((a.clone(), t.as_u64()?)))
        .collect();
    let choice = Choice {
        accounts: taken.clone(),
        keep_days: KEEP_DAYS,
        keep_mb: KEEP_MB,
    };
    let mail = if taken.is_empty() {
        Ok(BTreeMap::new())
    } else {
        read(&choice, &after)
    };
    let mail = match mail {
        Ok(m) => m,
        Err(e) => {
            h["error"] = e.clone().into();
            let _ = save_home(dir, &h);
            return refuse(500, &e);
        }
    };
    let mut copies = serde_json::Map::new();
    for account in &taken {
        let keys = &devices[account];
        let mut list = Vec::new();
        for kept in mail.get(account).into_iter().flatten() {
            let Some(raw) = base64url::decode(&kept.raw) else {
                continue;
            };
            match radiopost_api::sealing::seal_to_devices(&raw, keys) {
                Ok(sealed) => list.push(json!({"id": id_of(&kept.message_id),
                    "received": kept.received, "bytes": raw.len(),
                    "sealed": base64url::encode(&sealed)})),
                Err(e) => eprintln!("radiopost-po: held copies: {account}: {e}"),
            }
        }
        copies.insert(account.clone(), Json::Array(list));
    }
    let shown_devices: BTreeMap<&String, Vec<String>> = devices
        .iter()
        .map(|(a, ks)| (a, ks.iter().map(|k| radiopost::cbor::hex(k)).collect()))
        .collect();
    h["asked_at"] = at.into();
    h["taken"] = json!(taken);
    h["refused"] = json!(refused);
    h["error"] = Json::Null;
    let _ = save_home(dir, &h);
    (
        200,
        json!({"accounts": taken, "refused": refused, "devices": shown_devices,
               "keep_days": KEEP_DAYS, "keep_mb": KEEP_MB, "copies": copies}),
    )
}

/// Health's line for the home post office's arrangement, when it has one: whether it failed, and
/// what it says.
#[must_use]
pub fn health_text(dir: &Path, at: u64) -> Option<(bool, String)> {
    let h = home(dir);
    let holder = h["holder"].as_str()?;
    let accounts = strings(&h["accounts"]).len();
    let Some(asked) = h["asked_at"].as_u64() else {
        return Some((
            false,
            format!(
                "held copies at {holder}: not asked for yet ({accounts} accounts opted in); the \
                 holding post office asks every hour once its operator adds this one"
            ),
        ));
    };
    let ago = at.saturating_sub(asked);
    let refused = strings(&h["refused"]).len();
    let full = if refused > 0 {
        format!(", {refused} refused for want of room there")
    } else {
        String::new()
    };
    let text = format!(
        "held copies at {holder}: asked {} min ago, {} of {accounts} accounts held{full}",
        ago / 60,
        strings(&h["taken"]).len()
    );
    if let Some(e) = h["error"].as_str() {
        return Some((true, format!("{text}; the mail could not be read: {e}")));
    }
    Some((ago > STALE_AFTER_S, text))
}

// -- the holding post office -------------------------------------------------------------------

fn holder_folder(dir: &Path) -> PathBuf {
    dir.join(HOLDER_FOLDER)
}

/// The holding post office's arrangements, by home post office.
#[must_use]
pub fn arrangements(dir: &Path) -> Json {
    read(&holder_folder(dir).join(ARRANGEMENTS))
}

fn save_arrangements(dir: &Path, value: &Json) -> Result<(), String> {
    write(&holder_folder(dir).join(ARRANGEMENTS), value)
}

fn account_file(dir: &Path, home: &str, account: &str) -> PathBuf {
    holder_folder(dir)
        .join(home)
        .join(format!("{account}.json"))
}

/// The copies held for `account` from `home`.
#[must_use]
pub fn copies(dir: &Path, home: &str, account: &str) -> Vec<Json> {
    read(&account_file(dir, home, account))
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// Holds copies for `home`, `total_mb` in all: room for `total_mb` / [`KEEP_MB`] accounts.
///
/// # Errors
///
/// Not a domain, this post office's own, under one account's room, or not written.
pub fn add(dir: &Path, home: &str, total_mb: u64, own: &[String], at: u64) -> Result<Json, String> {
    let home = radiopost::address::lowercase(home);
    if !is_domain(&home) {
        return Err(format!("{home} is not a domain"));
    }
    if own.contains(&home) {
        return Err(format!("{home} is this post office"));
    }
    if total_mb < KEEP_MB {
        return Err(format!("a total under {KEEP_MB} MB holds no account"));
    }
    let mut all = arrangements(dir);
    let entry = all
        .as_object_mut()
        .ok_or("the arrangements file is not an object")?
        .entry(home)
        .or_insert_with(|| json!({"added_at": at, "accounts": [], "refused": []}));
    entry["total_mb"] = total_mb.into();
    save_arrangements(dir, &all)?;
    Ok(all)
}

/// Stops holding copies for `home` and deletes them.
///
/// # Errors
///
/// None held for it, or the files could not be changed.
pub fn remove(dir: &Path, home: &str) -> Result<Json, String> {
    let mut all = arrangements(dir);
    if all.as_object_mut().and_then(|o| o.remove(home)).is_none() {
        return Err(format!("no copies are held for {home}"));
    }
    save_arrangements(dir, &all)?;
    let folder = holder_folder(dir).join(home);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    Ok(all)
}

/// The newest message's time held for each of `home`'s accounts.
fn newest(dir: &Path, home: &str, accounts: &[String]) -> BTreeMap<String, u64> {
    accounts
        .iter()
        .filter_map(|a| {
            let t = copies(dir, home, a)
                .iter()
                .filter_map(|c| c["received"].as_u64())
                .max()?;
            Some((a.clone(), t))
        })
        .collect()
}

/// `list` trimmed to [`KEEP_DAYS`] before `at` and the newest [`KEEP_MB`] megabytes, oldest
/// first.
fn trim(mut list: Vec<Json>, at: u64) -> Vec<Json> {
    let since = at.saturating_sub(KEEP_DAYS * 86_400);
    list.retain(|c| c["received"].as_u64().unwrap_or(0) >= since);
    list.sort_by_key(|c| c["received"].as_u64().unwrap_or(0));
    let mut total = 0u64;
    let mut keep = Vec::new();
    for c in list.into_iter().rev() {
        total += c["bytes"].as_u64().unwrap_or(0);
        if total > KEEP_MB * 1_000_000 {
            break;
        }
        keep.push(c);
    }
    keep.reverse();
    keep
}

/// Takes in a home post office's answer: the accounts it no longer names are deleted, the new
/// copies added once, and each account trimmed.
///
/// # Errors
///
/// The files could not be written.
pub fn apply(dir: &Path, home: &str, answer: &Json, at: u64) -> Result<String, String> {
    let accounts: Vec<String> = strings(&answer["accounts"])
        .into_iter()
        .filter(|a| domain_of(a) == home && safe_account(a))
        .collect();
    let folder = holder_folder(dir).join(home);
    if let Ok(entries) = std::fs::read_dir(&folder) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let account = name.strip_suffix(".json").unwrap_or(&name);
            if !accounts.iter().any(|a| a == account) {
                std::fs::remove_file(entry.path())
                    .map_err(|e| format!("{}: {e}", entry.path().display()))?;
            }
        }
    }
    let mut added = 0usize;
    for account in &accounts {
        let mut list = copies(dir, home, account);
        for c in answer["copies"][account].as_array().into_iter().flatten() {
            let Some(id) = c["id"].as_str() else { continue };
            if c["sealed"].as_str().is_none() || list.iter().any(|h| h["id"] == id) {
                continue;
            }
            list.push(
                json!({"id": id, "received": c["received"], "bytes": c["bytes"],
                             "sealed": c["sealed"]}),
            );
            added += 1;
        }
        write(
            &account_file(dir, home, account),
            &Json::Array(trim(list, at)),
        )?;
    }
    let mut all = arrangements(dir);
    if let Some(entry) = all.get_mut(home) {
        entry["answered_at"] = at.into();
        entry["accounts"] = json!(accounts);
        entry["refused"] = answer["refused"].clone();
        entry["devices"] = answer["devices"].clone();
        entry["error"] = Json::Null;
    }
    save_arrangements(dir, &all)?;
    Ok(format!(
        "{home}: {} accounts held, {added} new messages",
        accounts.len()
    ))
}

/// Asks `home` at its API `api` once, signing with `key` as `own` (this post office's domain),
/// and takes the answer in. A failure is written in the arrangement.
///
/// # Errors
///
/// No arrangement for `home`, no answer, a refusal, or the files could not be written.
pub fn fetch_once(
    dir: &Path,
    key: &ed25519_dalek::SigningKey,
    own: &str,
    home: &str,
    api: &str,
    at: u64,
) -> Result<String, String> {
    let mut all = arrangements(dir);
    let Some(entry) = all.get(home).cloned() else {
        return Err(format!("no copies are held for {home}"));
    };
    let room = entry["total_mb"].as_u64().unwrap_or(0) / KEEP_MB;
    let held = strings(&entry["accounts"]);
    let text = request_text(own, home, at, &newest(dir, home, &held), room);
    let signature = crypto::sign(crypto::context::HELD_COPIES, text.as_bytes(), key);
    let body = json!({"request": text, "signature": base64url::encode(&signature)});
    let result = match ask(api, &body) {
        Ok(answer) => apply(dir, home, &answer, at),
        // the home post office ended it, or named another holder: its copies go now
        Err((410, why)) => {
            let folder = holder_folder(dir).join(home);
            if folder.exists() {
                std::fs::remove_dir_all(&folder)
                    .map_err(|e| format!("{}: {e}", folder.display()))?;
            }
            if let Some(entry) = all.get_mut(home) {
                entry["accounts"] = json!([]);
                entry["devices"] = json!({});
            }
            Err(format!("{why}; its copies are deleted"))
        }
        Err((_, why)) => Err(why),
    };
    if let Some(entry) = all.get_mut(home) {
        entry["asked_at"] = at.into();
        if let Err(e) = &result {
            entry["error"] = e.clone().into();
            entry["error_at"] = at.into();
        }
    }
    if result.is_err() {
        save_arrangements(dir, &all)?;
    } else {
        let mut now = arrangements(dir);
        if let Some(e) = now.get_mut(home) {
            e["asked_at"] = at.into();
        }
        save_arrangements(dir, &now)?;
    }
    result
}

fn ask(api: &str, body: &Json) -> Result<Json, (u16, String)> {
    let url = format!("{}{FETCH_PATH}", api.trim_end_matches('/'));
    let failed = |e: String| (0, e);
    let mut answer = ureq::post(&url)
        .header("Content-Type", "application/json")
        .config()
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .send(body.to_string())
        .map_err(|e| failed(format!("{url}: {e}")))?;
    let status = answer.status().as_u16();
    let text = answer
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_string()
        .map_err(|e| failed(format!("{url}: {e}")))?;
    let parsed: Json = serde_json::from_str(&text).unwrap_or(Json::Null);
    match status {
        200 => Ok(parsed),
        s => Err((
            s,
            format!(
                "{url}: {s} {}",
                parsed["detail"].as_str().unwrap_or_default()
            ),
        )),
    }
}

/// What a holding post office serves to the holder of a token for `account` whose device key is
/// `device` (hex): the account's copies, when `account`'s home post office is one it holds for,
/// the account is held, and the home post office listed that device at its last answer.
#[must_use]
pub fn held_for(dir: &Path, account: &str, device: &str) -> Option<Json> {
    let account = radiopost::address::lowercase(account);
    let home = domain_of(&account);
    let all = arrangements(dir);
    let entry = all.get(home)?;
    if !strings(&entry["accounts"]).contains(&account) {
        return None;
    }
    if !strings(&entry["devices"][&account])
        .iter()
        .any(|d| d.eq_ignore_ascii_case(device))
    {
        return None;
    }
    Some(json!({"home": home, "answered_at": entry["answered_at"],
                "keep_days": KEEP_DAYS, "keep_mb": KEEP_MB,
                "messages": copies(dir, home, &account)}))
}

/// Health's lines for the holding post office's arrangements.
#[must_use]
pub fn holder_health(dir: &Path, at: u64) -> Vec<(bool, String)> {
    let all = arrangements(dir);
    all.as_object()
        .into_iter()
        .flatten()
        .map(|(home, e)| {
            let held = strings(&e["accounts"]).len();
            let room = e["total_mb"].as_u64().unwrap_or(0) / KEEP_MB;
            match (e["answered_at"].as_u64(), e["error"].as_str()) {
                (_, Some(err)) => (true, format!("holding copies for {home}: {err}")),
                (None, None) => (
                    false,
                    format!("holding copies for {home}: not answered yet (room for {room} accounts)"),
                ),
                (Some(t), None) => (
                    at.saturating_sub(t) > STALE_AFTER_S,
                    format!(
                        "holding copies for {home}: {held} of {room} accounts, last answer {} min ago",
                        at.saturating_sub(t) / 60
                    ),
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_keep_seven_days_and_fifty_megabytes_newest_first() {
        let day = 86_400;
        let at = 100 * day;
        let c = |t: u64, b: u64| json!({"id": format!("{t}"), "received": t, "bytes": b});
        let kept = trim(
            vec![
                c(at - 8 * day, 1),
                c(at - day, 30_000_000),
                c(at, 30_000_000),
            ],
            at,
        );
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0]["received"], at);
        let kept = trim(vec![c(at - 6 * day, 10), c(at - day, 20)], at);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn a_holder_is_a_domain_and_not_this_post_office() {
        let dir = std::env::temp_dir().join(format!("held-{}", std::process::id()));
        let own = vec!["x.org".to_owned()];
        assert!(set_holder(&dir, Some("x.org"), &own).is_err());
        assert!(set_holder(&dir, Some("not a domain"), &own).is_err());
        assert!(set_holder(&dir, Some("Hold.Example"), &own).is_ok());
        assert_eq!(home(&dir)["holder"], "hold.example");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
