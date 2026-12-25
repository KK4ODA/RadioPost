// SPDX-License-Identifier: MIT OR Apache-2.0
//! Recent mail kept at the standby (design 12, the resilience plan's Phase 3).
//!
//! A standby ([`crate::standby`]) holds the mailboxes as they were at the main post office's
//! last nightly backup. For the accounts the operator chooses, the main post office also hands it
//! the messages each received since, every hour with the copy: read from Stalwart over JMAP
//! ([`read`]), sealed to the standby's key. The standby keeps them per account in
//! `standby/recent/`, the oldest dropped past the account's cap in days or megabytes ([`trim`],
//! [`take`]). At a take-over, once the nightly backup is back in Stalwart, [`put_back`] imports
//! them into each account's Inbox, skipping every message whose `Message-ID` the mailbox holds
//! already.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::mailboxes::{self, MailboxSettings};

/// How many days of an account's mail the standby keeps, unless the operator says otherwise.
pub const KEEP_DAYS: u64 = 7;

/// How many megabytes of an account's mail the standby keeps, unless the operator says otherwise.
pub const KEEP_MB: u64 = 200;

/// The most messages one hourly answer reads of an account.
const READ_AT_MOST: usize = 500;

/// The capabilities a JMAP request for mail names.
const MAIL: &[&str] = &["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail"];

/// Messages by account.
pub type ByAccount = BTreeMap<String, Vec<Kept>>;

/// How the main post office reads recent mail for a standby: its choice, and when the newest
/// message it holds of each account was received.
pub type Reader<'a> = dyn Fn(&Choice, &BTreeMap<String, u64>) -> Result<ByAccount, String> + 'a;

/// One message kept: its `Message-ID` (no angle brackets), when the main mail server received it,
/// and the message itself (base64url).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The `Message-ID`, angle brackets left out.
    pub message_id: String,
    /// When the main mail server received it (Unix seconds).
    pub received: u64,
    /// The message as RFC 5322 bytes, base64url.
    pub raw: String,
}

impl Kept {
    /// The message's own size, about.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.raw.len() as u64 * 3 / 4
    }
}

/// Which accounts a standby keeps recent mail for, and how much of each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The accounts, lowercase.
    pub accounts: Vec<String>,
    /// Days of mail kept for each.
    pub keep_days: u64,
    /// Megabytes of mail kept for each.
    pub keep_mb: u64,
}

impl Choice {
    /// The choice kept with a standby's entry (`accounts`, `keep_days`, `keep_mb`), or in an
    /// answer's `recent_choice`.
    #[must_use]
    pub fn of(fields: &Json) -> Choice {
        let accounts = fields["accounts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(radiopost::address::lowercase)
            .collect();
        Choice {
            accounts,
            keep_days: fields["keep_days"].as_u64().unwrap_or(KEEP_DAYS),
            keep_mb: fields["keep_mb"].as_u64().unwrap_or(KEEP_MB),
        }
    }

    /// As it is kept and sent.
    #[must_use]
    pub fn shown(&self) -> Json {
        json!({"accounts": self.accounts, "keep_days": self.keep_days, "keep_mb": self.keep_mb})
    }
}

/// An account's messages in order of arrival, each once, none older than `keep_days` before
/// `at`, and the oldest dropped while they take more than `keep_mb` megabytes.
pub fn trim(list: &mut Vec<Kept>, keep_days: u64, keep_mb: u64, at: u64) {
    list.sort_by(|a, b| {
        a.received
            .cmp(&b.received)
            .then(a.message_id.cmp(&b.message_id))
    });
    let mut seen = std::collections::BTreeSet::new();
    list.retain(|k| seen.insert(k.message_id.clone()));
    let oldest = at.saturating_sub(keep_days * 86_400);
    list.retain(|k| k.received >= oldest);
    let cap = keep_mb * 1_000_000;
    let mut total: u64 = list.iter().map(Kept::bytes).sum();
    let mut drop = 0;
    while total > cap && drop < list.len() {
        total -= list[drop].bytes();
        drop += 1;
    }
    list.drain(..drop);
}

// -- the main post office ----------------------------------------------------------------------

/// The `Message-ID` of a raw message, angle brackets left out.
fn message_id_of(raw: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(raw);
    let head = text.split("\r\n\r\n").next().unwrap_or(&text);
    let head = head.split("\n\n").next().unwrap_or(head);
    head.lines().find_map(|l| {
        let (name, value) = l.split_once(':')?;
        name.trim().eq_ignore_ascii_case("message-id").then(|| {
            value
                .trim()
                .trim_start_matches('<')
                .trim_end_matches('>')
                .to_owned()
        })
    })
}

/// Unix seconds of an RFC 3339 time in UTC (`2026-12-25T01:00:00Z`, fractions and offsets read).
#[must_use]
pub fn seconds_of(iso: &str) -> Option<u64> {
    let (date, time) = iso.split_once(['T', 't'])?;
    let mut ymd = date.split('-');
    let year: i64 = ymd.next()?.parse().ok()?;
    let month: i64 = ymd.next()?.parse().ok()?;
    let day: i64 = ymd.next()?.parse().ok()?;
    let (clock, offset) = match time.find(['Z', 'z', '+', '-']) {
        Some(i) => (&time[..i], &time[i..]),
        None => (time, "Z"),
    };
    let mut hms = clock.split(':');
    let hour: i64 = hms.next()?.parse().ok()?;
    let minute: i64 = hms.next()?.parse().ok()?;
    let second: i64 = hms.next()?.split('.').next()?.parse().ok()?;
    let shift = match offset.as_bytes().first() {
        Some(b'+' | b'-') => {
            let (oh, om) = offset[1..].split_once(':')?;
            let east = oh.parse::<i64>().ok()? * 3600 + om.parse::<i64>().ok()? * 60;
            if offset.starts_with('+') { east } else { -east }
        }
        _ => 0,
    };
    // days from 1970-01-01 to the civil date (Howard Hinnant's algorithm)
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hour * 3600 + minute * 60 + second - shift).ok()
}

/// The mail server's JMAP session.
fn session(settings: &MailboxSettings) -> Result<Json, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("{}/jmap/session", settings.url.trim_end_matches('/'));
    let mut ask = agent.get(&url);
    if let Some(a) = mailboxes::authorization(settings) {
        ask = ask.header("Authorization", &a);
    }
    let mut answer = ask.call().map_err(|e| format!("Stalwart at {url}: {e}"))?;
    let text = answer.body_mut().read_to_string().unwrap_or_default();
    serde_json::from_str(&text).map_err(|_| format!("Stalwart at {url} gave no session"))
}

/// The download path for a blob from the session's `downloadUrl` template, its host left out:
/// Stalwart names its public host there, and the service may reach it on another.
#[must_use]
pub fn download_path(template: &str, account: &str, blob: &str) -> String {
    let path = template.find("/jmap/download").map_or(
        "/jmap/download/{accountId}/{blobId}/{name}?accept={type}",
        |i| &template[i..],
    );
    path.replace("{accountId}", account)
        .replace("{blobId}", blob)
        .replace("{name}", "message.eml")
        .replace("{type}", "message%2Frfc822")
}

fn download(settings: &MailboxSettings, path: &str) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("{}{path}", settings.url.trim_end_matches('/'));
    let mut ask = agent.get(&url);
    if let Some(a) = mailboxes::authorization(settings) {
        ask = ask.header("Authorization", &a);
    }
    let mut answer = ask.call().map_err(|e| format!("Stalwart at {url}: {e}"))?;
    let status = answer.status().as_u16();
    if status != 200 {
        return Err(format!("Stalwart at {url}: {status}"));
    }
    answer
        .body_mut()
        .with_config()
        .limit(64 << 20)
        .read_to_vec()
        .map_err(|e| format!("Stalwart at {url}: {e}"))
}

/// What the main post office hands a standby for `choice`: each account's messages received after
/// what the standby holds of it (`after`, Unix seconds, a second's overlap) and in its last
/// `keep_days`, oldest first, up to `keep_mb` megabytes and [`READ_AT_MOST`] messages. An account
/// with no mailbox is left out.
///
/// # Errors
///
/// The mail server is not Stalwart, could not be reached, or refused.
pub fn read(
    settings: &MailboxSettings,
    choice: &Choice,
    after: &BTreeMap<String, u64>,
    at: u64,
) -> Result<BTreeMap<String, Vec<Kept>>, String> {
    if settings.kind != "stalwart" || settings.url.is_empty() {
        return Err(
            "recent mail is read from Stalwart: set mailboxes to Stalwart with its key (the \
             desk's Settings, Mailboxes)"
                .into(),
        );
    }
    let ids = crate::seen::account_ids(settings)?;
    let template = session(settings)?["downloadUrl"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut out = BTreeMap::new();
    for address in &choice.accounts {
        let Some(account) = ids.get(address) else {
            continue;
        };
        let since = after
            .get(address)
            .copied()
            .unwrap_or(0)
            .max(at.saturating_sub(choice.keep_days * 86_400));
        let responses = mailboxes::jmap_using(
            settings,
            MAIL,
            &json!([
                ["Email/query", {"accountId": account,
                                 "filter": {"after": crate::mail::iso(since.saturating_sub(1))},
                                 "sort": [{"property": "receivedAt", "isAscending": true}],
                                 "limit": READ_AT_MOST}, "q"],
                ["Email/get", {"accountId": account,
                               "properties": ["messageId", "receivedAt", "blobId", "size"],
                               "#ids": {"resultOf": "q", "name": "Email/query", "path": "/ids"}},
                 "g"]
            ]),
        )?;
        let mut list = Vec::new();
        let mut bytes = 0u64;
        for e in responses
            .iter()
            .filter(|r| r[0] == "Email/get")
            .flat_map(|r| r[1]["list"].as_array().cloned().unwrap_or_default())
        {
            let Some(blob) = e["blobId"].as_str() else {
                continue;
            };
            let received = e["receivedAt"].as_str().and_then(seconds_of).unwrap_or(at);
            bytes += e["size"].as_u64().unwrap_or(0);
            if bytes > choice.keep_mb * 1_000_000 {
                break;
            }
            let raw = download(settings, &download_path(&template, account, blob))?;
            let message_id = e["messageId"][0]
                .as_str()
                .map(str::to_owned)
                .or_else(|| message_id_of(&raw))
                // a message with none is still kept, by its place in the mail server
                .unwrap_or_else(|| format!("{account}.{blob}@no-message-id"));
            list.push(Kept {
                message_id,
                received,
                raw: radiopost::base64url::encode(&raw),
            });
        }
        out.insert(address.clone(), list);
    }
    Ok(out)
}

// -- the standby -------------------------------------------------------------------------------

fn folder(dir: &Path) -> PathBuf {
    dir.join("standby").join("recent")
}

fn file_of(dir: &Path, account: &str) -> PathBuf {
    let safe: String = account
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "@.-_+".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    folder(dir).join(format!("{safe}.json"))
}

/// What the standby keeps, by account.
#[must_use]
pub fn held(dir: &Path) -> BTreeMap<String, Vec<Kept>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(folder(dir))
        .into_iter()
        .flatten()
        .flatten()
    {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(account) = name.strip_suffix(".json") else {
            continue;
        };
        if let Some(list) = std::fs::read(entry.path())
            .ok()
            .and_then(|t| serde_json::from_slice::<Vec<Kept>>(&t).ok())
        {
            out.insert(account.to_owned(), list);
        }
    }
    out
}

/// When the newest message the standby keeps of each account was received: what it asks after.
#[must_use]
pub fn newest(dir: &Path) -> BTreeMap<String, u64> {
    held(dir)
        .into_iter()
        .filter_map(|(a, l)| Some((a, l.iter().map(|k| k.received).max()?)))
        .collect()
}

/// Takes what came in: each chosen account's messages added to what is kept and trimmed to its
/// cap, an account no longer chosen forgotten. Returns, by account, how many messages are kept,
/// their bytes, and the oldest's and newest's times.
///
/// # Errors
///
/// A file could not be written.
pub fn take(
    dir: &Path,
    came: BTreeMap<String, Vec<Kept>>,
    choice: &Choice,
    at: u64,
) -> Result<Json, String> {
    std::fs::create_dir_all(folder(dir)).map_err(|e| e.to_string())?;
    let mut kept = held(dir);
    kept.retain(|a, _| choice.accounts.contains(a));
    for entry in std::fs::read_dir(folder(dir))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let account = name.trim_end_matches(".json");
        if !choice.accounts.iter().any(|a| a == account) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    for (account, list) in came {
        if choice.accounts.contains(&account) {
            kept.entry(account).or_default().extend(list);
        }
    }
    let mut summary = serde_json::Map::new();
    for (account, mut list) in kept {
        trim(&mut list, choice.keep_days, choice.keep_mb, at);
        let text = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
        crate::standby::write_private(&file_of(dir, &account), &text)?;
        summary.insert(
            account,
            json!({"messages": list.len(), "bytes": list.iter().map(Kept::bytes).sum::<u64>(),
                   "oldest": list.first().map(|k| k.received),
                   "newest": list.last().map(|k| k.received)}),
        );
    }
    Ok(Json::Object(summary))
}

/// The account's mailbox with the role `inbox` (RFC 8621 §2).
fn inbox(settings: &MailboxSettings, account: &str) -> Result<String, String> {
    let responses = mailboxes::jmap_using(
        settings,
        MAIL,
        &json!([["Mailbox/query", {"accountId": account, "filter": {"role": "inbox"}}, "m"]]),
    )?;
    responses
        .iter()
        .filter(|r| r[0] == "Mailbox/query")
        .find_map(|r| r[1]["ids"][0].as_str().map(str::to_owned))
        .ok_or_else(|| "the account has no mailbox with the role inbox".into())
}

/// Puts what the standby keeps into the mailboxes (at a take-over, once Stalwart holds the
/// nightly backup again): each message not already in its account imported into the Inbox, with
/// the time it was first received. Returns what was done.
///
/// # Errors
///
/// The mail server could not be reached or refused; what was put back stays, and a second run
/// skips it.
pub fn put_back(dir: &Path, settings: &MailboxSettings) -> Result<String, String> {
    let kept = held(dir);
    if kept.is_empty() {
        return Ok("no recent mail kept here".into());
    }
    if settings.kind != "stalwart" || settings.url.is_empty() {
        return Err(
            "recent mail goes back into Stalwart: the copy's settings name no Stalwart \
                    with its key (the desk's Settings, Mailboxes)"
                .into(),
        );
    }
    let ids = crate::seen::account_ids(settings)?;
    let (mut put, mut there, mut accounts) = (0usize, 0usize, 0usize);
    let mut missing = Vec::new();
    for (address, list) in &kept {
        let Some(account) = ids.get(address) else {
            missing.push(address.clone());
            continue;
        };
        accounts += 1;
        let into = inbox(settings, account)?;
        for k in list {
            if !crate::mirror::found(settings, account, &k.message_id)?.is_empty() {
                there += 1;
                continue;
            }
            let raw = radiopost::base64url::decode(&k.raw).ok_or("a kept message is damaged")?;
            let blob = crate::mirror::upload(settings, account, &raw)?;
            let responses = mailboxes::jmap_using(
                settings,
                MAIL,
                &json!([["Email/import", {"accountId": account, "emails": {"e": {
                    "blobId": blob, "mailboxIds": {into.as_str(): true},
                    "receivedAt": crate::mail::iso(k.received)}}}, "i"]]),
            )?;
            crate::mirror::refused_in(&responses, "Email/import", "notCreated")?;
            put += 1;
        }
    }
    let mut said = format!(
        "recent mail put back: {put} messages for {accounts} accounts, {there} already there"
    );
    if !missing.is_empty() {
        said = format!(
            "{said}; no mailbox for {}: make it (`radiopost-po mailbox`) and run `radiopost-po \
             put-back-recent`",
            missing.join(", ")
        );
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(id: &str, received: u64, bytes: usize) -> Kept {
        Kept {
            message_id: id.into(),
            received,
            raw: radiopost::base64url::encode(&vec![b'x'; bytes]),
        }
    }

    /// M2: an account's copy keeps to its days and its megabytes, the oldest going first, and a
    /// message that came twice is kept once.
    #[test]
    fn an_accounts_copy_keeps_to_its_cap() {
        let day = 86_400;
        let at = 30 * day;
        let mut list = vec![
            kept("c", at - day, 300_000),
            kept("a", at - 9 * day, 300_000),
            kept("b", at - 3 * day, 300_000),
            kept("c", at - day, 300_000),
            kept("d", at, 300_000),
        ];
        trim(&mut list, 7, 10, at);
        let ids: Vec<&str> = list.iter().map(|k| k.message_id.as_str()).collect();
        assert_eq!(
            ids,
            ["b", "c", "d"],
            "\"a\" is past 7 days, the second \"c\" once"
        );
        trim(&mut list, 7, 1, at);
        assert_eq!(list.len(), 3, "900 kB fit in a megabyte");
        list.push(kept("e", at, 300_000));
        trim(&mut list, 7, 1, at);
        let ids: Vec<&str> = list.iter().map(|k| k.message_id.as_str()).collect();
        assert_eq!(ids, ["c", "d", "e"], "the oldest goes past a megabyte");
    }

    #[test]
    fn times_and_message_ids_are_read() {
        assert_eq!(seconds_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            seconds_of(&crate::mail::iso(1_798_000_123)),
            Some(1_798_000_123)
        );
        assert_eq!(
            seconds_of("2026-12-25T01:00:00.5+01:00"),
            seconds_of("2026-12-25T00:00:00Z")
        );
        assert_eq!(
            message_id_of(b"From: a@b\r\nMessage-Id: <x.1@b>\r\n\r\nMessage-ID: <no@b>"),
            Some("x.1@b".into())
        );
        assert_eq!(
            download_path(
                "https://m.example/jmap/download/{accountId}/{blobId}/{name}?accept={type}",
                "b",
                "B1"
            ),
            "/jmap/download/b/B1/message.eml?accept=message%2Frfc822"
        );
    }

    /// M1 at the standby: what came for an account not chosen is not kept, and an account taken
    /// off the choice is forgotten.
    #[test]
    fn only_chosen_accounts_are_kept() {
        let dir = std::env::temp_dir().join(format!("radiopost-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut choice = Choice::of(&json!({"accounts": ["A@x.org", "b@x.org"]}));
        assert_eq!((choice.keep_days, choice.keep_mb), (KEEP_DAYS, KEEP_MB));
        let came = BTreeMap::from([
            ("a@x.org".to_owned(), vec![kept("1", 100, 10)]),
            ("c@x.org".to_owned(), vec![kept("2", 100, 10)]),
        ]);
        let said = take(&dir, came, &choice, 200).expect("taken");
        assert_eq!(said["a@x.org"]["messages"], 1);
        assert_eq!(newest(&dir), BTreeMap::from([("a@x.org".to_owned(), 100)]));
        choice.accounts.retain(|a| a != "a@x.org");
        take(&dir, BTreeMap::new(), &choice, 200).expect("taken");
        assert!(held(&dir).is_empty(), "{:?}", held(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Stalwart stand-in: accounts `a@x.org` (`a`), `b@x.org` (`b`) and `c@x.org` (`c`), each
    /// account's messages as `[id, messageId, received, blob, mailbox]`, and the blobs.
    #[derive(Default)]
    struct Stand {
        emails: Vec<(String, String, String, u64, String, String)>,
        blobs: BTreeMap<String, Vec<u8>>,
        imports: usize,
    }

    #[allow(clippy::too_many_lines, reason = "one stand-in, its methods in turn")]
    fn stalwart(stand: std::sync::Arc<std::sync::Mutex<Stand>>) -> MailboxSettings {
        let server = tiny_http::Server::http("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", server.server_addr());
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let mut body = Vec::new();
                let _ = std::io::Read::read_to_end(request.as_reader(), &mut body);
                let path = request.url().to_owned();
                let mut m = stand.lock().expect("the stand-in");
                let reply: Vec<u8> = if path == "/jmap/session" {
                    // Stalwart names its public host, which the service may not reach it by
                    json!({"downloadUrl": "https://mail.public.example/jmap/download/{accountId}/{blobId}/{name}?accept={type}",
                           "uploadUrl": "https://mail.public.example/jmap/upload/{accountId}/"})
                        .to_string()
                        .into_bytes()
                } else if let Some(rest) = path.strip_prefix("/jmap/download/") {
                    let blob = rest.split('/').nth(1).unwrap_or_default();
                    m.blobs.get(blob).cloned().unwrap_or_default()
                } else if path.starts_with("/jmap/upload/") {
                    let blob = format!("U{}", m.blobs.len());
                    m.blobs.insert(blob.clone(), body);
                    json!({"blobId": blob}).to_string().into_bytes()
                } else {
                    let asked: Json = serde_json::from_slice(&body).unwrap_or(Json::Null);
                    let mut answers = Vec::new();
                    let mut ids: Vec<String> = Vec::new();
                    for c in asked["methodCalls"].as_array().cloned().unwrap_or_default() {
                        let account = c[1]["accountId"].as_str().unwrap_or("").to_owned();
                        match c[0].as_str().unwrap_or("") {
                            "x:Account/get" => answers.push(json!(["x:Account/get", {"list": [
                                {"id": "a", "emailAddress": "a@x.org"},
                                {"id": "b", "emailAddress": "B@x.org"},
                                {"id": "c", "emailAddress": "c@x.org"}]}, c[2]])),
                            "Mailbox/query" => {
                                assert_eq!(c[1]["filter"], json!({"role": "inbox"}));
                                answers.push(json!(["Mailbox/query", {"ids": ["in"]}, c[2]]));
                            }
                            "Email/query" => {
                                let f = &c[1]["filter"];
                                let after = f["after"].as_str().and_then(seconds_of);
                                let header = f["header"][1].as_str();
                                let mut found: Vec<_> = m
                                    .emails
                                    .iter()
                                    .filter(|e| e.0 == account)
                                    .filter(|e| after.is_none_or(|t| e.3 > t))
                                    .filter(|e| header.is_none_or(|h| e.2 == h))
                                    .collect();
                                found.sort_by_key(|e| e.3);
                                ids = found.iter().map(|e| e.1.clone()).collect();
                                answers.push(json!(["Email/query", {"ids": ids}, c[2]]));
                            }
                            "Email/get" => {
                                let list: Vec<Json> = ids
                                    .iter()
                                    .filter_map(|id| m.emails.iter().find(|e| &e.1 == id))
                                    .map(|e| {
                                        json!({"id": e.1, "messageId": [e.2],
                                        "receivedAt": crate::mail::iso(e.3), "blobId": e.4,
                                        "size": m.blobs.get(&e.4).map_or(0, Vec::len),
                                        "keywords": {}, "mailboxIds": {e.5.as_str(): true}})
                                    })
                                    .collect();
                                answers.push(json!(["Email/get", {"list": list}, c[2]]));
                            }
                            "Email/import" => {
                                let e = &c[1]["emails"]["e"];
                                let blob = e["blobId"].as_str().unwrap_or_default().to_owned();
                                let raw = m.blobs.get(&blob).cloned().unwrap_or_default();
                                let id = message_id_of(&raw).unwrap_or_default();
                                let received =
                                    e["receivedAt"].as_str().and_then(seconds_of).unwrap_or(0);
                                let into = e["mailboxIds"]
                                    .as_object()
                                    .and_then(|o| o.keys().next().cloned())
                                    .unwrap_or_default();
                                let n = m.emails.len();
                                m.emails.push((
                                    account.clone(),
                                    format!("E{n}"),
                                    id,
                                    received,
                                    blob,
                                    into,
                                ));
                                m.imports += 1;
                                answers.push(json!(["Email/import", {"created": {"e": {"id": format!("E{n}")}}}, c[2]]));
                            }
                            other => panic!("the stand-in was asked {other}"),
                        }
                    }
                    json!({"methodResponses": answers}).to_string().into_bytes()
                };
                drop(m);
                let _ = request.respond(tiny_http::Response::from_data(reply));
            }
        });
        MailboxSettings {
            kind: "stalwart".into(),
            url,
            api_key: Some("key".into()),
            ..MailboxSettings::default()
        }
    }

    fn put(stand: &mut Stand, account: &str, id: &str, at: u64) {
        let blob = format!("B{}", stand.blobs.len());
        let raw = format!("From: x@y.org\r\nMessage-ID: <{id}>\r\n\r\nbody of {id}");
        stand.blobs.insert(blob.clone(), raw.into_bytes());
        let n = stand.emails.len();
        stand.emails.push((
            account.into(),
            format!("E{n}"),
            id.into(),
            at,
            blob,
            "in".into(),
        ));
    }

    /// M1, M3 and M4 through JMAP: the main mail server's chosen accounts' messages since the
    /// standby's newest are read with their bytes; at a take-over they go into the restored
    /// mailboxes' Inboxes with their first times, a message already there skipped, and a second
    /// run puts nothing twice.
    #[test]
    fn recent_mail_is_read_from_stalwart_and_put_back_once() {
        let day = 86_400;
        let at = 100 * day;
        let main = std::sync::Arc::new(std::sync::Mutex::new(Stand::default()));
        {
            let mut m = main.lock().expect("the stand-in");
            put(&mut m, "a", "old@x", at - 9 * day);
            put(&mut m, "a", "one@x", at - 2 * day);
            put(&mut m, "a", "two@x", at - day);
            put(&mut m, "b", "three@x", at - 3600);
            put(&mut m, "c", "not-chosen@x", at - 3600);
        }
        let settings = stalwart(main.clone());
        let choice = Choice::of(&json!({"accounts": ["a@x.org", "b@x.org"]}));
        let came = read(&settings, &choice, &BTreeMap::new(), at).expect("read");
        let ids = |l: &[Kept]| l.iter().map(|k| k.message_id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&came["a@x.org"]), ["one@x", "two@x"]);
        assert_eq!(ids(&came["b@x.org"]), ["three@x"]);
        assert!(!came.contains_key("c@x.org"));
        assert_eq!(came["a@x.org"][1].received, at - day);
        let raw = radiopost::base64url::decode(&came["a@x.org"][0].raw).expect("bytes");
        assert!(String::from_utf8_lossy(&raw).ends_with("body of one@x"));
        // asked after what the standby holds
        let after = BTreeMap::from([("a@x.org".to_owned(), at - 2 * day)]);
        let later = read(&settings, &choice, &after, at).expect("read");
        assert_eq!(
            ids(&later["a@x.org"]),
            ["one@x", "two@x"],
            "a second's overlap"
        );
        let after = BTreeMap::from([("a@x.org".to_owned(), at - day + 5)]);
        let none = read(&settings, &choice, &after, at).expect("read");
        assert_eq!(ids(&none["a@x.org"]), Vec::<String>::new());

        // the standby keeps them; the restored mailboxes already hold "one@x"
        let dir =
            std::env::temp_dir().join(format!("radiopost-recent-jmap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        take(&dir, came, &choice, at).expect("kept");
        let restored = std::sync::Arc::new(std::sync::Mutex::new(Stand::default()));
        put(
            &mut restored.lock().expect("the stand-in"),
            "a",
            "one@x",
            at - 2 * day,
        );
        let settings = stalwart(restored.clone());
        let said = put_back(&dir, &settings).expect("put back");
        assert!(
            said.contains("2 messages for 2 accounts, 1 already there"),
            "{said}"
        );
        {
            let r = restored.lock().expect("the stand-in");
            let two = r.emails.iter().find(|e| e.2 == "two@x").expect("imported");
            assert_eq!(
                (two.0.as_str(), two.3, two.5.as_str()),
                ("a", at - day, "in")
            );
            assert!(r.emails.iter().any(|e| e.2 == "three@x" && e.0 == "b"));
        }
        let again = put_back(&dir, &settings).expect("put back");
        assert!(again.contains("0 messages"), "{again}");
        assert_eq!(restored.lock().expect("the stand-in").imports, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
