// SPDX-License-Identifier: MIT OR Apache-2.0
//! A standby post office (the resilience plan's Phase 1): a second server, at another provider,
//! that holds a fresh copy of the post office with its services stopped, and takes over when the
//! main one is lost.
//!
//! **The main post office** registers the standby as one more computer its backups are sealed to
//! ([`crate::backups::add_key`]), with a name, the addresses the standby answers at, and a token
//! of its own (shown once, kept as its hash: [`add`]). The standby asks for a copy every hour at
//! [`BACKUP_PATH`] with that token; the main answers with the post office sealed to the
//! standby's key, the newest backup of the mailboxes only when the standby does not hold it yet,
//! and nothing at all when nothing changed since the copy the standby holds ([`answer`]). When
//! each standby last asked is on Health.
//!
//! **The standby** keeps its private key, its settings and what it holds in `standby/` in the
//! post office's directory ([`fetch_once`], [`run`]). Each copy goes in as `restore --force`
//! would put it: the post office's key, settings, state and held attachments, and the mailboxes'
//! backup kept aside. It never serves while it is a standby ([`refuses_to_serve`]).
//!
//! **Taking over** ([`take_over`]) refuses while the main post office answers its `info`
//! document, puts the mailboxes back, marks the directory taken over, and starts the services.
//! The operator then points the post office's name at the standby in DNS.
//!
//! **The guard** ([`guard`]): a main post office that starts while DNS names one of its
//! standbys' addresses, and none of its own, stays stopped and says why. A server that came back
//! after its standby took over does not answer for the post office beside it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::backups;

/// Where a standby asks the main post office for its copy (a `POST` with its token).
pub const BACKUP_PATH: &str = "/standby/backup";

/// How often a standby asks.
pub const FETCH_EVERY: Duration = Duration::from_secs(3600);

/// How old the last answer to a standby may be before Health fails it: a day, and two hours of
/// slack for a missed hour or a slow night.
pub const STALE_AFTER_S: u64 = 26 * 3600;

/// The exit status of a post office that refuses to serve (a standby, or a main one whose name
/// DNS gives its standby): its unit's `RestartPreventExitStatus`, so systemd does not start it
/// again and again.
pub const REFUSED_EXIT: u8 = 3;

/// The folder in a post office's directory that makes it a standby.
const FOLDER: &str = "standby";

fn folder(dir: &Path) -> PathBuf {
    dir.join(FOLDER)
}

// -- the main post office ----------------------------------------------------------------------

/// Registers a standby on the main post office: its `name`, its public key (`public`, hex), the
/// addresses it answers at (for the [`guard`]), and a token made from `random`. Returns the
/// token, to be shown once.
///
/// # Errors
///
/// No name, an address that is not one, not a usable key, or the list could not be written.
pub fn add(
    dir: &Path,
    name: &str,
    public: &str,
    addresses: &[String],
    random: &[u8],
    at: u64,
) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a standby needs a name".into());
    }
    let mut kept = Vec::new();
    for a in addresses.iter().map(|a| a.trim()).filter(|a| !a.is_empty()) {
        let ip: std::net::IpAddr = a.parse().map_err(|_| format!("{a} is not an IP address"))?;
        kept.push(ip.to_string());
    }
    // a name added again replaces the standby before it
    remove(dir, name)?;
    let id = backups::add_key(dir, public, &format!("standby {name}"), "standby", at)?;
    let token = radiopost::base64url::encode(random);
    backups::set_key_fields(
        dir,
        &id,
        &json!({"standby": name, "token_hash": crate::backup_mx::token_hash(&token),
                "addresses": kept}),
    )?;
    Ok(token)
}

/// Forgets the standby `name`. Whether there was one.
///
/// # Errors
///
/// The list could not be written.
pub fn remove(dir: &Path, name: &str) -> Result<bool, String> {
    let mut removed = false;
    for k in list(dir) {
        if k["standby"] == name.trim() {
            removed |= backups::remove_key(dir, k["id"].as_str().unwrap_or_default())?;
        }
    }
    Ok(removed)
}

/// The registered standbys: each a computer of [`backups::keys`] with `standby` (its name),
/// `addresses`, and `asked_at` and `copied_at` once it has asked.
#[must_use]
pub fn list(dir: &Path) -> Vec<Json> {
    backups::keys(dir)
        .into_iter()
        .filter(|k| k["standby"].is_string())
        .collect()
}

/// What the main post office answers a standby that gave `token`, holding the copy `have` (its
/// [`backups::contents_digest`]) and the mailboxes' backup `mail`: `401` to a token it does not
/// know; otherwise `changed` false, or the copy sealed to the standby's key (`sealed`,
/// base64url), its `digest`, and the mailboxes' backup it carries (`mail`, or none when the
/// standby holds the newest already).
#[must_use]
pub fn answer(dir: &Path, token: Option<&str>, body: &Json, at: u64) -> (u16, Json) {
    let hash = token.map(crate::backup_mx::token_hash);
    let Some(standby) = list(dir)
        .into_iter()
        .find(|k| hash.is_some() && k["token_hash"].as_str() == hash.as_deref())
    else {
        return (401, json!({"error": "not a standby of this post office"}));
    };
    let id = standby["id"].as_str().unwrap_or_default().to_owned();
    let digest = backups::contents_digest(dir);
    let newest_mail = backups::mail_list(dir)
        .into_iter()
        .next()
        .map(|(n, _, _)| n);
    let needs_mail = newest_mail.is_some() && body["mail"].as_str() != newest_mail.as_deref();
    let mut said = json!({"asked_at": at});
    let reply = if body["have"].as_str() == Some(digest.as_str()) && !needs_mail {
        json!({"changed": false, "digest": digest, "mail": newest_mail})
    } else {
        let sealed = backups::archive(dir, needs_mail).and_then(|zip| {
            let public = radiopost_api::sealing::public_from_hex(
                standby["public"].as_str().unwrap_or_default(),
            )?;
            radiopost_api::sealing::seal(&zip, &public)
        });
        match sealed {
            Ok(sealed) => {
                said["copied_at"] = at.into();
                said["copied_bytes"] = sealed.len().into();
                json!({"changed": true, "digest": digest,
                       "mail": if needs_mail { newest_mail } else { None },
                       "sealed": radiopost::base64url::encode(&sealed)})
            }
            Err(e) => return (500, json!({"error": e})),
        }
    };
    if let Err(e) = backups::set_key_fields(dir, &id, &said) {
        eprintln!("radiopost-po: the standby's visit could not be written down: {e}");
    }
    (200, reply)
}

/// What Health says of one standby at `at`: whether it asked in the last [`STALE_AFTER_S`].
/// `(failed, text)`.
#[must_use]
pub fn health_text(standby: &Json, at: u64) -> (bool, String) {
    let name = standby["standby"].as_str().unwrap_or("?");
    let Some(asked) = standby["asked_at"].as_u64() else {
        let added = standby["added_at"].as_u64().unwrap_or(at);
        let late = at.saturating_sub(added) > STALE_AFTER_S;
        return (
            late,
            format!("standby {name}: has not asked for a copy yet; is its service running?"),
        );
    };
    let ago = at.saturating_sub(asked);
    let copied = standby["copied_at"].as_u64().map_or_else(String::new, |c| {
        format!(", its copy from {} ago", hours(at.saturating_sub(c)))
    });
    if ago > STALE_AFTER_S {
        (
            true,
            format!(
                "standby {name}: last asked {} ago{copied}: it would take over with old mail",
                hours(ago)
            ),
        )
    } else {
        (
            false,
            format!("standby {name}: asked {} ago{copied}", hours(ago)),
        )
    }
}

fn hours(seconds: u64) -> String {
    match seconds {
        s if s < 3600 => format!("{} minutes", s / 60),
        s if s < 7200 => "an hour".into(),
        s => format!("{} hours", s / 3600),
    }
}

// -- the guard ---------------------------------------------------------------------------------

/// The guard's verdict: why a main post office must not start, when DNS names (`named`) an
/// address of one of its standbys (`standbys`, `(name, address)`) and none of this server's own
/// (`own`).
#[must_use]
pub fn judge(
    host: &str,
    named: &[String],
    standbys: &[(String, String)],
    own: &[String],
) -> Option<String> {
    let same = |a: &str, b: &str| {
        let (a, b) = (a.parse::<std::net::IpAddr>(), b.parse::<std::net::IpAddr>());
        matches!((a, b), (Ok(a), Ok(b)) if a == b)
    };
    if named.iter().any(|n| own.iter().any(|o| same(n, o))) {
        return None;
    }
    let (name, address) = standbys
        .iter()
        .find(|(_, a)| named.iter().any(|n| same(n, a)))?;
    Some(format!(
        "DNS gives {host} the address {address}, which is the standby {name}'s: it has taken \
         over, and this server must not answer for the post office beside it. To make this \
         server the post office again, point {host} back at it in DNS and start it again"
    ))
}

/// The host part of a base URL, when it is a name DNS answers for (not an address, not
/// `localhost`).
fn host_of(base_url: &str) -> Option<String> {
    let rest = base_url.split_once("://").map_or(base_url, |(_, r)| r);
    let host = rest.split(['/', '?']).next()?.rsplit_once('@').map_or_else(
        || rest.split(['/', '?']).next().unwrap_or_default(),
        |(_, h)| h,
    );
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.split_once(']').map(|(h, _)| h))
        .unwrap_or_else(|| host.split(':').next().unwrap_or_default());
    let host = host.to_lowercase();
    let plain = host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.parse::<std::net::IpAddr>().is_ok();
    (!plain).then_some(host)
}

/// This server's own addresses, as `ip` lists them on its interfaces; none where it cannot be
/// asked.
#[must_use]
pub fn own_addresses() -> Vec<String> {
    let Ok(out) = std::process::Command::new("ip")
        .args(["-o", "addr", "show"])
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            words.find(|w| *w == "inet" || *w == "inet6")?;
            let address = words.next()?.split('/').next()?;
            address
                .parse::<std::net::IpAddr>()
                .ok()
                .map(|a| a.to_string())
        })
        .collect()
}

/// The guard, run as a main post office starts: an error when DNS gives its base URL's name the
/// address of one of its standbys and none of its own. Nothing is refused when there is no
/// standby with an address, the name is not one DNS answers for, or DNS cannot be asked (a
/// post office cut off from the Internet still starts).
///
/// # Errors
///
/// [`judge`]'s reason.
pub fn guard(dir: &Path, base_url: &str, resolver: &str) -> Result<(), String> {
    let standbys: Vec<(String, String)> = list(dir)
        .iter()
        .flat_map(|k| {
            let name = k["standby"].as_str().unwrap_or_default().to_owned();
            k["addresses"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Json::as_str)
                .map(move |a| (name.clone(), a.to_owned()))
                .collect::<Vec<_>>()
        })
        .collect();
    if standbys.is_empty() {
        return Ok(());
    }
    let Some(host) = host_of(base_url) else {
        return Ok(());
    };
    let mut named = Vec::new();
    for kind in ["A", "AAAA"] {
        match radiopost_api::query(resolver, &host, kind) {
            Ok(found) => named.extend(found),
            Err(e) => {
                eprintln!("radiopost-po: the standby guard could not ask DNS ({e}): starting");
                return Ok(());
            }
        }
    }
    match judge(&host, &named, &standbys, &own_addresses()) {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

// -- the standby -------------------------------------------------------------------------------

/// A standby's settings, kept in `standby/settings.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// The main post office's base URL, which it asks for its copy.
    pub primary: String,
    /// Its token, which the main post office gave when it registered the standby.
    pub token: String,
}

/// The standby's key pair, made the first time (`standby/key.hex`, its owner's alone).
///
/// # Errors
///
/// It could not be made, read or written.
pub fn key(dir: &Path) -> Result<radiopost_api::sealing::KeyPair, String> {
    let path = folder(dir).join("key.hex");
    if let Ok(text) = std::fs::read_to_string(&path) {
        return radiopost_api::sealing::KeyPair::from_hex(&text);
    }
    let keys = radiopost_api::sealing::KeyPair::generate()?;
    std::fs::create_dir_all(folder(dir)).map_err(|e| e.to_string())?;
    write_private(&path, keys.secret_hex().as_bytes())?;
    Ok(keys)
}

fn write_private(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let part = path.with_extension("part");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options
        .open(&part)
        .and_then(|mut f| f.write_all(data))
        .map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Keeps a standby's settings.
///
/// # Errors
///
/// They could not be written.
pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(folder(dir)).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    write_private(&folder(dir).join("settings.json"), text.as_bytes())
}

/// The standby's settings, when `dir` is a standby's.
#[must_use]
pub fn settings(dir: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(folder(dir).join("settings.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// When the standby took over, if it did.
#[must_use]
pub fn taken_over(dir: &Path) -> Option<u64> {
    std::fs::read_to_string(folder(dir).join("taken-over"))
        .ok()
        .and_then(|t| t.trim().parse().ok())
}

/// Why `dir` must not serve: it is a standby that has not taken over.
#[must_use]
pub fn refuses_to_serve(dir: &Path) -> Option<String> {
    (settings(dir).is_some() && taken_over(dir).is_none()).then(|| {
        format!(
            "{} is a standby's copy of the post office: it serves only after `radiopost-po \
             --dir {} take-over`",
            dir.display(),
            dir.display()
        )
    })
}

/// What the standby holds: `checked_at` (its last answer from the main post office),
/// `copied_at` (when the copy it holds came), `digest`, `mail` (the mailboxes' backup it holds)
/// and `mail_at`, and `error` with `error_at` when the last try failed.
#[must_use]
pub fn status(dir: &Path) -> Json {
    std::fs::read_to_string(folder(dir).join("status.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

fn save_status(dir: &Path, status: &Json) -> Result<(), String> {
    write_private(
        &folder(dir).join("status.json"),
        status.to_string().as_bytes(),
    )
}

/// What the standby asks the main post office: the copy and the mailboxes' backup it holds.
#[must_use]
pub fn request(dir: &Path) -> Json {
    let s = status(dir);
    json!({"have": s["digest"], "mail": s["mail"]})
}

/// Takes the main post office's `answer` in: a copy changed is opened with the standby's key and
/// put in `dir` as a restore would put it (the held attachments emptied first), and a backup of
/// the mailboxes it carries is kept in `standby/mail/` (the newest alone). Returns what was done.
///
/// # Errors
///
/// The standby has taken over, or the copy does not open, is not a backup, or cannot be written.
pub fn apply(dir: &Path, answer: &Json, at: u64) -> Result<String, String> {
    if taken_over(dir).is_some() {
        return Err("this standby has taken over: it takes no more copies".into());
    }
    let mut s = status(dir);
    s["checked_at"] = at.into();
    s["error"] = Json::Null;
    if answer["changed"] != true {
        save_status(dir, &s)?;
        return Ok("the copy held is the main post office's".into());
    }
    let sealed = answer["sealed"]
        .as_str()
        .and_then(radiopost::base64url::decode)
        .ok_or("the answer carries no copy")?;
    let zip = radiopost_api::sealing::open(&sealed, &key(dir)?)?;
    let mail = backups::mail_in(&zip)?;
    // checked before anything here changes: a copy that is no backup leaves the last one alone
    let scratch = folder(dir).join("incoming");
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
    let checked = backups::restore(&zip, &scratch, true).and_then(|_| {
        for name in ["config.json", "state.json"] {
            let text = std::fs::read(scratch.join(name)).map_err(|e| format!("{name}: {e}"))?;
            serde_json::from_slice::<Json>(&text)
                .map_err(|e| format!("the copy's {name} is not JSON: {e}"))?;
        }
        Ok(())
    });
    let _ = std::fs::remove_dir_all(&scratch);
    checked?;
    for held in backups::held_dirs(dir) {
        let _ = std::fs::remove_dir_all(held);
    }
    let written = backups::restore(&zip, dir, true)?;
    let mut said = format!("copy taken in: {}", written.len());
    if let Some((name, data)) = mail {
        let into = folder(dir).join("mail");
        std::fs::create_dir_all(&into).map_err(|e| e.to_string())?;
        write_private(&into.join(&name), &data)?;
        for old in std::fs::read_dir(&into).into_iter().flatten().flatten() {
            if old.file_name().to_str() != Some(name.as_str()) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        said.push_str(" files, and the mailboxes' backup ");
        said.push_str(&name);
        s["mail"] = name.into();
        s["mail_at"] = at.into();
    } else {
        said.push_str(" files");
    }
    s["digest"] = answer["digest"].clone();
    s["copied_at"] = at.into();
    save_status(dir, &s)?;
    Ok(said)
}

/// Asks the main post office once, and takes its answer in ([`apply`]); a failure is written down
/// in the status.
///
/// # Errors
///
/// No answer, a refusal, or [`apply`]'s.
pub fn fetch_once(dir: &Path, settings: &Settings, at: u64) -> Result<String, String> {
    let result = ask(&settings.primary, &settings.token, &request(dir))
        .and_then(|answer| apply(dir, &answer, at));
    if let Err(e) = &result {
        let mut s = status(dir);
        s["error"] = e.clone().into();
        s["error_at"] = at.into();
        let _ = save_status(dir, &s);
    }
    result
}

fn ask(primary: &str, token: &str, body: &Json) -> Result<Json, String> {
    if let Some(why) = named_here(primary) {
        return Err(why);
    }
    let url = format!("{}{BACKUP_PATH}", primary.trim_end_matches('/'));
    let mut answer = ureq::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .config()
        .timeout_global(Some(Duration::from_secs(1800)))
        .http_status_as_error(false)
        .build()
        .send(body.to_string())
        .map_err(|e| format!("{url}: {e}"))?;
    let status = answer.status().as_u16();
    let text = answer
        .body_mut()
        .with_config()
        .limit(4 << 30)
        .read_to_string()
        .map_err(|e| format!("{url}: {e}"))?;
    match status {
        200 => serde_json::from_str(&text).map_err(|e| format!("{url}: {e}")),
        401 => Err(format!(
            "{url}: the main post office does not know this standby's token"
        )),
        s => Err(format!("{url}: {s}")),
    }
}

/// Runs the standby in `dir`: a copy asked for at once and every [`FETCH_EVERY`], until it takes
/// over.
///
/// # Errors
///
/// `dir` is no standby, or it has taken over.
pub fn run(dir: &Path, now: impl Fn() -> u64) -> Result<(), String> {
    loop {
        let settings = settings(dir).ok_or("no standby set up here")?;
        if taken_over(dir).is_some() {
            return Err("this standby has taken over: run the post office instead".into());
        }
        match fetch_once(dir, &settings, now()) {
            Ok(said) => eprintln!("radiopost-po: standby: {said}"),
            Err(e) => eprintln!("radiopost-po: standby: {e}"),
        }
        std::thread::sleep(FETCH_EVERY);
    }
}

/// Whether the main post office answers its `info` document at `primary` (a `200` within 15
/// seconds).
///
/// # Errors
///
/// This server resolves the main post office's name to itself ([`named_here`]): asking would
/// find no one, and take that for the main post office being down.
pub fn main_answers(primary: &str) -> Result<bool, String> {
    if let Some(why) = named_here(primary) {
        return Err(why);
    }
    let url = format!("{}/info", primary.trim_end_matches('/'));
    Ok(ureq::get(&url)
        .config()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .call()
        .is_ok_and(|a| a.status().as_u16() == 200))
}

/// Why `url`'s host cannot be asked from here, when this server resolves it to itself (a
/// loopback address). A standby whose `/etc/hosts` names it as the post office, as the main
/// server's rightly does, would ask itself for copies and find "the main post office" down.
#[must_use]
pub fn named_here(url: &str) -> Option<String> {
    use std::net::ToSocketAddrs;
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split('/').next().unwrap_or(rest);
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => authority.split(':').next().unwrap_or(authority),
    };
    let addresses: Vec<std::net::IpAddr> = (host, 443)
        .to_socket_addrs()
        .map(|a| a.map(|s| s.ip()).collect())
        .unwrap_or_default();
    let ip = addresses.iter().find(|ip| ip.is_loopback())?;
    Some(format!(
        "{host} resolves to this server ({ip}): the standby must ask DNS for the main post \
         office, so its /etc/hosts must not name {host} (on Debian, the 127.0.1.1 line)"
    ))
}

/// Takes over: refused while `answers` says the main post office answers; then the mailboxes put
/// back from the backup the standby holds (unless `mail` is `None`), the directory marked taken
/// over, and each of `start` run in turn. Returns what was done.
///
/// # Errors
///
/// No standby here, taken over already, the main post office answers or cannot be asked
/// (`answers`' error), no copy held, or a step
/// failed (the steps before it stay done).
pub fn take_over(
    dir: &Path,
    answers: impl Fn(&str) -> Result<bool, String>,
    mail: Option<&backups::MailServer>,
    start: &[Vec<String>],
    at: u64,
) -> Result<Vec<String>, String> {
    let settings = settings(dir).ok_or_else(|| format!("{} is no standby", dir.display()))?;
    if let Some(t) = taken_over(dir) {
        return Err(format!(
            "this standby took over {} ago already",
            hours(at.saturating_sub(t))
        ));
    }
    if answers(&settings.primary)? {
        return Err(format!(
            "the main post office answers at {}: stop it first (at its provider, if you cannot \
             reach it), and take over once it is down",
            settings.primary
        ));
    }
    let s = status(dir);
    if s["copied_at"].as_u64().is_none() || !dir.join("key.hex").is_file() {
        return Err("this standby holds no copy yet".into());
    }
    let mut done = Vec::new();
    if let Some(server) = mail {
        match s["mail"].as_str() {
            Some(name) => {
                let said =
                    backups::restore_mail_file(&folder(dir).join("mail").join(name), server, at)?;
                done.push(said);
            }
            None => {
                done.push("no backup of the mailboxes held: the mail server is untouched".into());
            }
        }
    }
    // readable by the post office's service, which takes it as leave to serve, though root
    // writes it
    let marker = folder(dir).join("taken-over");
    std::fs::write(&marker, at.to_string()).map_err(|e| format!("{}: {e}", marker.display()))?;
    backups::owned_like(&marker, dir);
    let age = |k: &str| hours(at.saturating_sub(s[k].as_u64().unwrap_or(at)));
    done.push(format!(
        "taken over with the copy that came {} ago (the main post office last answered {} ago): \
         mail it took after that is not here",
        age("copied_at"),
        age("checked_at")
    ));
    for command in start {
        let (program, args) = command.split_first().ok_or("an empty command")?;
        let ran = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .status()
            .map_err(|e| format!("{}: {e}", command.join(" ")))?;
        if !ran.success() {
            return Err(format!("{} failed ({ran})", command.join(" ")));
        }
        done.push(command.join(" "));
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn office(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("radiopost-standby-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("held")).expect("a directory");
        std::fs::write(dir.join("key.hex"), "07".repeat(32)).expect("written");
        std::fs::write(dir.join("config.json"), "{\"a\": 1}").expect("written");
        std::fs::write(dir.join("state.json"), "{\"next_serial\": 9}").expect("written");
        std::fs::write(dir.join("held/ab12"), b"an attachment").expect("written");
        dir
    }

    fn standby(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("radiopost-standby-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        dir
    }

    /// A standby registered on `main`: its token.
    fn paired(main: &Path, spare: &Path) -> String {
        let public = radiopost::cbor::hex(&key(spare).expect("a key").public());
        let token =
            add(main, "po2", &public, &["192.0.2.7".into()], &[9; 32], 1000).expect("registered");
        save_settings(
            spare,
            &Settings {
                primary: "https://po.example.org".into(),
                token: token.clone(),
            },
        )
        .expect("kept");
        token
    }

    #[test]
    fn a_standby_holds_the_main_post_offices_copy_and_is_sent_it_once() {
        let main = office("main1");
        let spare = standby("spare1");
        let token = paired(&main, &spare);

        let (code, first) = answer(&main, Some(&token), &request(&spare), 2000);
        assert_eq!(code, 200);
        assert_eq!(first["changed"], true);
        apply(&spare, &first, 2000).expect("taken in");
        for f in ["key.hex", "config.json", "state.json", "held/ab12"] {
            assert_eq!(
                std::fs::read(main.join(f)).expect("main"),
                std::fs::read(spare.join(f)).expect("standby"),
                "{f}"
            );
        }

        // nothing changed: nothing sent, the visit still written down
        let (_, again) = answer(&main, Some(&token), &request(&spare), 3000);
        assert_eq!(again["changed"], false);
        assert!(again.get("sealed").is_none());
        apply(&spare, &again, 3000).expect("taken in");
        assert_eq!(status(&spare)["checked_at"], 3000);
        assert_eq!(status(&spare)["copied_at"], 2000);
        let k = &list(&main)[0];
        assert_eq!(
            (k["asked_at"].as_u64(), k["copied_at"].as_u64()),
            (Some(3000), Some(2000))
        );

        // an attachment let go of on the main goes from the standby too
        std::fs::remove_file(main.join("held/ab12")).expect("removed");
        std::fs::write(main.join("state.json"), "{\"next_serial\": 10}").expect("written");
        let (_, third) = answer(&main, Some(&token), &request(&spare), 4000);
        assert_eq!(third["changed"], true);
        apply(&spare, &third, 4000).expect("taken in");
        assert!(!spare.join("held/ab12").exists());
        assert_eq!(
            std::fs::read_to_string(spare.join("state.json")).expect("read"),
            "{\"next_serial\": 10}"
        );
    }

    #[test]
    fn a_token_the_main_post_office_did_not_give_gets_nothing() {
        let main = office("main2");
        let spare = standby("spare2");
        paired(&main, &spare);
        assert_eq!(answer(&main, Some("another"), &json!({}), 2000).0, 401);
        assert_eq!(answer(&main, None, &json!({}), 2000).0, 401);
        // a computer registered for backups, not as a standby, has no token
        let pc = radiopost_api::sealing::KeyPair::generate().expect("a key");
        backups::add_key(
            &main,
            &radiopost::cbor::hex(&pc.public()),
            "shack",
            "KK4ODA",
            1,
        )
        .expect("added");
        assert_eq!(list(&main).len(), 1);
    }

    #[test]
    fn the_mailboxes_backup_goes_to_the_standby_once() {
        let main = office("main3");
        let spare = standby("spare3");
        let token = paired(&main, &spare);
        std::fs::create_dir_all(main.join("backups/mail")).expect("a directory");
        std::fs::write(
            main.join("backups/mail/stalwart-2026-12-24.tar.gz"),
            b"a tarball",
        )
        .expect("written");
        let (_, first) = answer(&main, Some(&token), &request(&spare), 2000);
        assert_eq!(first["mail"], "stalwart-2026-12-24.tar.gz");
        apply(&spare, &first, 2000).expect("taken in");
        assert_eq!(
            std::fs::read(spare.join("standby/mail/stalwart-2026-12-24.tar.gz")).expect("kept"),
            b"a tarball"
        );
        // the state changes; the mailboxes do not: the copy comes without them
        std::fs::write(main.join("state.json"), "{\"next_serial\": 11}").expect("written");
        let (_, second) = answer(&main, Some(&token), &request(&spare), 3000);
        assert_eq!(second["changed"], true);
        assert_eq!(second["mail"], Json::Null);
        apply(&spare, &second, 3000).expect("taken in");
        assert_eq!(status(&spare)["mail"], "stalwart-2026-12-24.tar.gz");
        assert!(
            spare
                .join("standby/mail/stalwart-2026-12-24.tar.gz")
                .is_file()
        );
    }

    #[test]
    fn a_copy_that_does_not_open_leaves_the_last_one_alone() {
        let main = office("main4");
        let spare = standby("spare4");
        let token = paired(&main, &spare);
        let (_, first) = answer(&main, Some(&token), &request(&spare), 2000);
        apply(&spare, &first, 2000).expect("taken in");
        let mut bad = first.clone();
        bad["sealed"] = radiopost::base64url::encode(b"not sealed").into();
        assert!(apply(&spare, &bad, 3000).is_err());
        assert_eq!(status(&spare)["copied_at"], 2000);
        assert!(spare.join("key.hex").is_file());
    }

    #[test]
    fn a_standby_never_serves_and_takes_over_only_while_the_main_one_is_silent() {
        let main = office("main5");
        let spare = standby("spare5");
        let token = paired(&main, &spare);
        assert!(refuses_to_serve(&spare).is_some());
        assert!(refuses_to_serve(&main).is_none());

        // no copy yet
        let none = take_over(&spare, |_| Ok(false), None, &[], 1500).expect_err("no copy");
        assert!(none.contains("no copy"), "{none}");

        let (_, first) = answer(&main, Some(&token), &request(&spare), 2000);
        apply(&spare, &first, 2000).expect("taken in");

        let asked = std::cell::RefCell::new(Vec::new());
        let refused = take_over(
            &spare,
            |at| {
                asked.borrow_mut().push(at.to_owned());
                Ok(true)
            },
            None,
            &[],
            3000,
        )
        .expect_err("the main one answers");
        assert!(refused.contains("answers"), "{refused}");
        assert_eq!(asked.borrow().as_slice(), ["https://po.example.org"]);
        let unasked = take_over(
            &spare,
            |_| Err("resolves to this server".into()),
            None,
            &[],
            3500,
        )
        .expect_err("cannot be asked");
        assert!(unasked.contains("this server"), "{unasked}");
        assert!(refuses_to_serve(&spare).is_some());

        let done = take_over(&spare, |_| Ok(false), None, &[vec!["true".into()]], 4000)
            .expect("taken over");
        assert_eq!(done.last().map(String::as_str), Some("true"));
        assert_eq!(taken_over(&spare), Some(4000));
        assert!(refuses_to_serve(&spare).is_none());
        // and takes no more copies
        let (_, later) = answer(&main, Some(&token), &request(&spare), 5000);
        assert!(apply(&spare, &later, 5000).is_err());
        assert!(take_over(&spare, |_| Ok(false), None, &[], 6000).is_err());
    }

    #[test]
    fn the_guard_keeps_a_main_post_office_stopped_once_dns_names_its_standby() {
        let standbys = [("po2".to_owned(), "192.0.2.7".to_owned())];
        let own = ["2.25.117.37".to_owned(), "127.0.0.1".to_owned()];
        let host = "po.example.org";
        // DNS names this server: it starts
        assert!(judge(host, &["2.25.117.37".into()], &standbys, &own).is_none());
        // DNS names the standby: it does not
        let why = judge(host, &["192.0.2.7".into()], &standbys, &own).expect("refused");
        assert!(why.contains("po2"), "{why}");
        // DNS names another address altogether (a move this guard knows nothing of): it starts
        assert!(judge(host, &["198.51.100.1".into()], &standbys, &own).is_none());
        // both, while DNS changes: this server is still named
        assert!(
            judge(
                host,
                &["192.0.2.7".into(), "2.25.117.37".into()],
                &standbys,
                &own
            )
            .is_none()
        );
        // the same IPv6 address written two ways
        let v6 = [("po2".to_owned(), "2001:db8::7".to_owned())];
        assert!(judge(host, &["2001:0db8:0:0::7".into()], &v6, &own).is_some());
    }

    #[test]
    fn the_guard_asks_dns_only_for_a_name() {
        assert_eq!(
            host_of("https://po.Example.org/api").as_deref(),
            Some("po.example.org")
        );
        assert_eq!(
            host_of("https://po.example.org:8443").as_deref(),
            Some("po.example.org")
        );
        assert_eq!(host_of("http://127.0.0.1:8471"), None);
        assert_eq!(host_of("http://[::1]:8471/"), None);
        assert_eq!(host_of("http://localhost:8471"), None);
        // no standby with an address: DNS is not asked at all
        let main = office("main6");
        assert!(guard(&main, "https://po.example.org", "http://127.0.0.1:9/").is_ok());
    }

    #[test]
    fn health_fails_a_standby_that_stopped_asking() {
        let fresh = json!({"standby": "po2", "added_at": 1000});
        assert!(!health_text(&fresh, 2000).0);
        assert!(health_text(&fresh, 1000 + STALE_AFTER_S + 1).0);
        let asked = json!({"standby": "po2", "asked_at": 10_000, "copied_at": 10_000 - 7200});
        let (failed, text) = health_text(&asked, 10_000 + 1800);
        assert!(!failed);
        assert_eq!(
            text,
            "standby po2: asked 30 minutes ago, its copy from 2 hours ago"
        );
        assert!(health_text(&asked, 10_000 + STALE_AFTER_S + 1).0);
    }

    #[test]
    fn a_standby_names_its_addresses_as_addresses() {
        let main = office("main7");
        let pc = radiopost_api::sealing::KeyPair::generate().expect("a key");
        let public = radiopost::cbor::hex(&pc.public());
        assert!(
            add(
                &main,
                "po2",
                &public,
                &["po2.example.org".into()],
                &[1; 32],
                1
            )
            .is_err()
        );
        assert!(add(&main, " ", &public, &[], &[1; 32], 1).is_err());
        add(&main, "po2", &public, &["2001:0db8::7".into()], &[1; 32], 1).expect("added");
        add(&main, "po2", &public, &["192.0.2.8".into()], &[2; 32], 2).expect("again");
        let l = list(&main);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["addresses"], json!(["192.0.2.8"]));
        assert!(remove(&main, "po2").expect("removed"));
        assert_eq!(list(&main), Vec::<Json>::new());
    }

    #[test]
    fn a_name_this_server_gives_itself_is_not_asked() {
        let why = named_here("http://localhost:8770/rp/v1").expect("loopback");
        assert!(why.contains("/etc/hosts"), "{why}");
        assert!(named_here("http://127.0.0.1/rp/v1").is_some());
        assert!(named_here("http://[::1]:8770/rp/v1").is_some());
        assert!(named_here("https://192.0.2.7/rp/v1").is_none());
        assert!(main_answers("http://localhost:9/rp/v1").is_err());
    }
}
