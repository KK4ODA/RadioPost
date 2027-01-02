// SPDX-License-Identifier: MIT OR Apache-2.0
//! The gateway on the air: its directory (settings, key, credential, what it keeps), its modem
//! (any RPMI adapter, or Aether's control API through the Aether adapter in this process), and
//! the loop that answers each call and carries its session to the user's post office.

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ed25519_dalek::SigningKey;
use radiopost::ErrorCode;
use radiopost::base64url;
use radiopost::crypto::ContentId;
use radiopost::session::client::{Client, ClientConfig, Forwarding};
use radiopost::session::gateway::{
    Applications, Gateway, GatewayConfig, Note, Partners, Upstream, Upstreams,
};
use radiopost::session::{Caps, Event as SessionEvent, WaitingEntry};
use rpmi::host::{Carrier, Direction, Engine, Event, Host, Silence};
use rpmi::tcp::Connection;
use serde::{Deserialize, Serialize};

use crate::forward::{Outcome, Partner};
use crate::monitor::{Check, End, Monitor, Over, Stop};
use crate::offline::{Fallback, Offline};
use crate::store::Shared;
use crate::upstream::{self, Account};

/// RP-3 §8: nothing heard for this long ends the session.
pub const QUIET: Duration = Duration::from_secs(300);
/// Pieces of a broken upload are kept at least 24 hours (RP-3 §7); these are kept two days.
pub const UPLOAD_KEPT_S: u64 = 2 * 86_400;

/// A gateway's settings, as `gateway.json` holds them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    /// The callsign it answers to (RP-4 §1.1: on a shared modem, its own claim).
    pub callsign: String,
    /// Its modem: an RPMI adapter's `host:port`, or Aether's control API `ws://…`.
    pub modem: String,
    /// More modems it answers on, given as `modem` is (wishlist W26): Aether and Mercury on one
    /// radio, or HF and VHF packet on two. It carries one session at a time: while it carries one
    /// on a modem, the others do not answer. Calls it places (RP-7 §2) go on `modem` alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_modems: Vec<String>,
    /// The country it operates in, for third-party mail (RP-6 §5.1).
    #[serde(default = "us")]
    pub country: String,
    /// Post offices' API base URLs by domain, when DNS is not to be asked.
    #[serde(default)]
    pub post_offices: BTreeMap<String, String>,
    /// Where DNS is asked for `_radiopost.<domain>` (RP-1 §7.1): a DNS-over-HTTPS JSON resolver.
    #[serde(default = "resolver")]
    pub resolver: String,
    /// Post offices its operator will not carry sessions to (RP-1 §7.3).
    #[serde(default)]
    pub blocked: Vec<String>,
    /// When set, the only post offices it carries sessions to (RP-1 §7.3).
    #[serde(default)]
    pub only: Option<Vec<String>>,
    /// The modem does not check the band rules, and the operator does (RP-4 §8).
    #[serde(default)]
    pub operator_checks_rules: bool,
    /// The gateway app answers calls as soon as it starts (the command line's `serve` always does).
    #[serde(default = "yes")]
    pub answer_at_start: bool,
    /// It reports whether it is on the air to its own post office, which publishes it for anyone
    /// to read (RP-5 §4.6, §5.9; D45): *Report its status*, on unless the operator turns it off.
    #[serde(default = "yes")]
    pub report_status: bool,
    /// Whether it holds copies placed ahead, and its limits (RP-5 §4.4 `copies`, §5.8); none, it
    /// holds none and polls no post office.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<CopiesSettings>,
    /// Its partners (RP-7 §1): the gateways it forwards its queue to when it is cut off, and the
    /// only gateways whose forwarding sessions it answers (RP-7 §2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partners: Vec<PartnerSettings>,
    /// Its windows (RP-7 §5): when it listens for its partners' calls, published in its record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<WindowSettings>,
    /// The channels its first modem scans (W50, RP-4 §4.2), dials in hertz, the first the home:
    /// *Scan these channels*. Empty, the radio stays where it is. Its channels in the record then
    /// carry the `scan_s` the modem answers (RP-5 §4.4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scan: Vec<u64>,
    /// Station mode (design 10): the gateway runs its own post office from `post-office/` in its
    /// folder, for a station with no Internet. Left out, it reaches post offices over the network.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station: Option<crate::home::StationSettings>,
}

/// A window, as the operator sets it (RP-7 §5): a channel, and when it is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSettings {
    /// The dial frequency, hertz.
    pub dial_hz: u64,
    /// The radio's mode: `USB`, or `FM`.
    pub mode: String,
    /// The modem, by its registry name (RP-0 §9.4).
    pub modem: String,
    /// The modem's bandwidth, or an FM channel's width, hertz.
    pub bandwidth_hz: u64,
    /// How often it opens, seconds.
    pub every_s: u64,
    /// When in each period it opens, seconds.
    pub at_s: u64,
    /// How long it stays open, seconds.
    pub length_s: u64,
}

impl WindowSettings {
    /// Its signal's lowest and highest radio frequency (RP-7 §5), when known.
    #[must_use]
    pub fn occupied(&self) -> Option<(u64, u64)> {
        radiopost::forwarding::occupied(self.dial_hz, &self.mode, &self.modem, self.bandwidth_hz)
    }

    /// Why it may not be published from `country` (RP-7 §5, §5.1), or `None` when it may.
    #[must_use]
    pub fn refused(&self, country: &str) -> Option<String> {
        if self.every_s == 0 || self.length_s == 0 || self.length_s > self.every_s {
            return Some("a window opens every so often, for a time shorter than that".into());
        }
        let Some(occupied) = self.occupied() else {
            return Some(format!(
                "the band a {} signal at {} Hz occupies on {} is not known here",
                self.modem, self.bandwidth_hz, self.mode
            ));
        };
        if !radiopost::forwarding::window_allowed(occupied, country) {
            return Some(format!(
                "its signal, {} to {} Hz, is not inside one segment where {country}'s rules let \
                 an unattended station start a data transmission, 50 Hz or more from its ends \
                 (RP-7 §5, §5.1)",
                occupied.0, occupied.1
            ));
        }
        None
    }

    /// Its entry in the record's `forwarding` (RP-7 §5).
    #[must_use]
    pub fn record(&self) -> serde_json::Value {
        let (low, high) = self.occupied().unwrap_or_default();
        serde_json::json!({
            "channel": {"dial_hz": self.dial_hz, "mode": self.mode, "modem": self.modem,
                        "bandwidth_hz": self.bandwidth_hz, "occupied_hz": [low, high]},
            "every_s": self.every_s, "at_s": self.at_s, "length_s": self.length_s,
        })
    }

    /// The window's times.
    #[must_use]
    pub fn window(&self) -> radiopost::forwarding::Window {
        radiopost::forwarding::Window {
            every_s: self.every_s,
            at_s: self.at_s,
            length_s: self.length_s,
        }
    }
}

/// A partner, as the operator names it (RP-7 §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartnerSettings {
    /// Its callsign, as its credential names it.
    pub callsign: String,
}

impl Settings {
    /// Whether it polls the post offices for items placed at it (RP-5 §5.8): when its record
    /// holds copies or lists windows, or it runs its own post office (station mode).
    #[must_use]
    pub fn polls(&self) -> bool {
        // a station's own post office may name it for a radio link (RP-5 §7.10)
        self.copies.is_some() || !self.windows.is_empty() || self.station.is_some()
    }

    /// Whether `callsign` is one of its partners.
    #[must_use]
    pub fn is_partner(&self, callsign: &str) -> bool {
        self.partners
            .iter()
            .any(|p| p.callsign.eq_ignore_ascii_case(callsign))
    }
}

/// What a gateway that holds copies placed ahead says in its record (RP-5 §4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopiesSettings {
    /// How many users' copies it holds at most.
    pub users: u64,
    /// How many days a copy is kept.
    pub days: u64,
    /// The largest air form it holds; a larger message is listed with `held`.
    pub max_air_bytes: u64,
}

impl CopiesSettings {
    /// The record's `copies` member (RP-5 §4.4).
    #[must_use]
    pub fn record(&self) -> serde_json::Value {
        serde_json::json!({"users": self.users, "days": self.days,
                           "max_air_bytes": self.max_air_bytes})
    }
}

impl Settings {
    /// `gateway.json` in `dir`.
    ///
    /// # Errors
    ///
    /// It is missing or not settings.
    pub fn load(dir: &Path) -> Result<Settings, String> {
        serde_json::from_str(&read(&dir.join("gateway.json"))?)
            .map_err(|e| format!("gateway.json: {e}"))
    }

    /// Writes `gateway.json` in `dir`.
    ///
    /// # Errors
    ///
    /// It could not be written.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        write(
            dir,
            "gateway.json",
            &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?,
        )
    }
}

/// Keeps a credential a post office issued for the gateway's key (raw bytes, or hexadecimal
/// text), as `credential.hex`, and returns its body.
///
/// # Errors
///
/// It is not a credential, it is for another key, or it cannot be written.
pub fn keep_credential(dir: &Path, bytes: &[u8]) -> Result<radiopost::credential::Body, String> {
    let bytes = std::str::from_utf8(bytes)
        .ok()
        .and_then(unhex)
        .unwrap_or_else(|| bytes.to_vec());
    let body = radiopost::credential::Credential::decode(&bytes)
        .ok_or("that is not a credential (RP-1 §4)")?
        .body;
    if body.device != key(dir)?.verifying_key().to_bytes() {
        return Err("that credential is for another key than the gateway's".into());
    }
    write(dir, "credential.hex", &radiopost::cbor::hex(&bytes))?;
    Ok(body)
}

/// RP-5 §6.2: in its credential's last month ([`radiopost::credential::RENEW_WITHIN`], or `within`
/// seconds), the gateway asks its own account's post office for a new one, as any account may,
/// and keeps it; the answering loop takes it up before its next session. `None`: not due.
///
/// # Errors
///
/// Not registered, the post office not found or not reached, or it refused.
pub fn renew_if_due(
    dir: &Path,
    now: u64,
    within: u64,
) -> Result<Option<radiopost::credential::Body>, String> {
    let station = Station::load(dir)?;
    let body = station
        .credential()
        .ok_or("credential.hex is not a credential")?;
    if !radiopost::credential::renewal_due(body.expires, now, within) {
        return Ok(None);
    }
    let domain = body
        .address
        .rsplit_once('@')
        .map(|(_, d)| d.to_lowercase())
        .ok_or("the credential names no account")?;
    let url = station
        .post_office(&domain)
        .map_err(|code| format!("{domain}'s post office: {}", code.name()))?;
    let mut http = upstream::Http::new(&url, station.account.clone(), Arc::new(Mutex::new(None)));
    let issued = match http.call("POST", "/credentials", Some(&serde_json::json!({}))) {
        Ok((200, Some(answer))) => answer
            .get("credential")
            .and_then(serde_json::Value::as_str)
            .and_then(radiopost::base64url::decode)
            .ok_or("the post office's answer held no credential")?,
        Ok((status, answer)) => {
            return Err(format!(
                "{domain}'s post office refused ({status} {})",
                radiopost_api::code_of(answer.as_ref()).name()
            ));
        }
        Err(code) => return Err(format!("{domain}'s post office: {}", code.name())),
    };
    keep_credential(dir, &issued).map(Some)
}

/// How often the answering loop asks whether the gateway's credential is due ([`Renewal`]).
pub const RENEW_EVERY: Duration = Duration::from_secs(600);

/// What a try at renewing comes to, from its thread.
type Renewed = Result<Option<radiopost::credential::Body>, String>;

/// Renewing the gateway's own credential while it answers (RP-5 §6.2): a try every `every`, on a
/// thread of its own, so a post office slow to answer holds up no call; the answering loop says
/// what came of it, and a failure once until it changes. The app and a gateway with no screen
/// (`radiopost-gateway serve`) both renew this way.
pub struct Renewal {
    dir: PathBuf,
    every: Duration,
    within: u64,
    last: Option<Instant>,
    pending: Option<std::sync::mpsc::Receiver<Renewed>>,
    said: Option<String>,
}

impl Renewal {
    /// Renewing the gateway in `dir`, a try every `every` once it has `within` seconds or less to
    /// run.
    #[must_use]
    pub fn new(dir: &Path, every: Duration, within: u64) -> Renewal {
        Renewal {
            dir: dir.to_owned(),
            every,
            within,
            last: None,
            pending: None,
            said: None,
        }
    }

    /// Says what a finished try came to, and starts the next when it is time and none is under
    /// way.
    pub fn tick(&mut self, tell: &mut dyn FnMut(&str)) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    self.say(result, tell);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
            }
        }
        if self.last.is_some_and(|t| t.elapsed() < self.every) {
            return;
        }
        self.last = Some(Instant::now());
        let (tx, rx) = std::sync::mpsc::channel();
        let (dir, within) = (self.dir.clone(), self.within);
        std::thread::spawn(move || {
            let _ = tx.send(renew_if_due(&dir, now(), within));
        });
        self.pending = Some(rx);
    }

    fn say(&mut self, result: Renewed, tell: &mut dyn FnMut(&str)) {
        match result {
            Ok(None) => {}
            Ok(Some(body)) => {
                self.said = None;
                tell(&format!(
                    "renewed the gateway's credential: serial {}, good for {} days",
                    body.serial,
                    body.expires.saturating_sub(now()) / 86_400
                ));
            }
            Err(why) if self.said.as_deref() == Some(why.as_str()) => {}
            Err(why) => {
                tell(&format!(
                    "could not renew the gateway's credential: {why}; trying again later"
                ));
                self.said = Some(why);
            }
        }
    }
}

/// Makes a gateway in `dir`: its key and its settings.
///
/// # Errors
///
/// The directory already holds a gateway, or cannot be written.
pub fn make(dir: &Path, settings: &Settings) -> Result<(), String> {
    if dir.join("gateway.json").exists() {
        return Err("this directory already holds a gateway".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let seed: [u8; 32] = random();
    write(dir, "key.hex", &radiopost::cbor::hex(&seed))?;
    settings.save(dir)
}

/// The gateway's own key, `key.hex` in `dir`.
///
/// # Errors
///
/// It is missing or not a key.
pub fn key(dir: &Path) -> Result<SigningKey, String> {
    let seed: [u8; 32] = unhex(&read(&dir.join("key.hex"))?)
        .and_then(|b| b.try_into().ok())
        .ok_or("key.hex holds no 32-byte key")?;
    Ok(SigningKey::from_bytes(&seed))
}

fn us() -> String {
    "US".into()
}

fn yes() -> bool {
    true
}

/// The gateway's directory when none is named: `$RADIOPOST_GATEWAY`, else `.radiopost-gateway` in
/// the user's home directory.
#[must_use]
pub fn default_dir() -> PathBuf {
    if let Ok(d) = std::env::var("RADIOPOST_GATEWAY") {
        return PathBuf::from(d);
    }
    let base = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join(".radiopost-gateway")
}

fn resolver() -> String {
    "https://dns.google/resolve".into()
}

/// What a gateway keeps between sessions.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Held {
    /// Credentials seen, base64url, so callers may name theirs by hash (RP-3 §5.1).
    pub credentials: Vec<String>,
    /// Pieces of uploads broken off: (account, content ID, bytes base64url, total, when).
    pub uploads: Vec<(String, String, String, u64, u64)>,
    /// Applications passed on by radio in the last hour: (base callsign, when) (RP-3 §5.11).
    pub applied: Vec<(String, u64)>,
}

/// A gateway's directory.
pub struct Station {
    dir: PathBuf,
    /// Its settings.
    pub settings: Settings,
    account: Arc<Account>,
    tokens: HashMap<String, Arc<Mutex<Option<String>>>>,
    held: Held,
    store: Shared,
    /// Whether it last reached its own post office, and when it asked (RP-7 §1).
    reached: Option<(Instant, bool)>,
    /// When it calls its post office's partners (RP-7 §4.5).
    links: crate::office_link::LinkCaller,
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Hexadecimal text as bytes.
#[must_use]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    let t = text.trim();
    (t.len() % 2 == 0)
        .then(|| {
            (0..t.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&t[i..i + 2], 16).ok())
                .collect()
        })
        .flatten()
}

/// The clock, Unix seconds.
#[must_use]
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the system's random numbers");
    b
}

/// Writes a file whole, so a crash leaves the old one or the new one.
///
/// # Errors
///
/// It could not be written.
pub fn write(dir: &Path, name: &str, text: &str) -> Result<(), String> {
    let fresh = dir.join(format!(".{name}.new"));
    std::fs::write(&fresh, text).map_err(|e| format!("{}: {e}", fresh.display()))?;
    std::fs::rename(&fresh, dir.join(name)).map_err(|e| format!("{name}: {e}"))
}

/// The gateway's settings, its credential and key, as they stand on disk, without what it holds:
/// for the threads beside the answering loop, which read them often.
///
/// # Errors
///
/// A file is missing or unreadable.
pub fn identity(dir: &Path) -> Result<(Settings, Arc<Account>), String> {
    let settings = Settings::load(dir)?;
    let key = key(dir)?;
    let credential =
        unhex(&read(&dir.join("credential.hex"))?).ok_or("credential.hex is not hexadecimal")?;
    Ok((settings, Arc::new(Account { credential, key })))
}

impl Station {
    /// The gateway in `dir`: `gateway.json`, `key.hex`, `credential.hex`, and `held.json`.
    ///
    /// # Errors
    ///
    /// A file is missing or unreadable.
    pub fn load(dir: &Path) -> Result<Station, String> {
        let settings = Settings::load(dir)?;
        let key = key(dir)?;
        let credential = unhex(&read(&dir.join("credential.hex")).map_err(|_| {
            "no credential.hex: register the gateway first (`radiopost-gateway register`)"
                .to_owned()
        })?)
        .ok_or("credential.hex is not hexadecimal")?;
        let held = std::fs::read_to_string(dir.join("held.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Ok(Station {
            dir: dir.to_path_buf(),
            settings,
            account: Arc::new(Account { credential, key }),
            tokens: HashMap::new(),
            held,
            store: Shared::open(dir),
            reached: None,
            links: crate::office_link::LinkCaller::default(),
        })
    }

    /// The gateway's credential and key, to log in with.
    #[must_use]
    pub fn account(&self) -> Arc<Account> {
        self.account.clone()
    }

    /// What it holds for when the Internet is down.
    #[must_use]
    pub fn store(&self) -> &Shared {
        &self.store
    }

    fn save(&self) {
        let text = serde_json::to_string_pretty(&self.held).unwrap_or_default();
        if let Err(e) = write(&self.dir, "held.json", &text) {
            eprintln!("radiopost-gateway: cannot save what it holds: {e}");
        }
    }

    /// The API base URL of a domain's post office: from the settings, or from DNS (RP-1 §7.1),
    /// if the operator's choices let the gateway carry sessions there (RP-1 §7.3).
    ///
    /// # Errors
    ///
    /// `unknown-post-office`: none found, or one the operator blocked or left out.
    pub fn post_office(&self, domain: &str) -> Result<String, ErrorCode> {
        let s = &self.settings;
        if s.blocked.iter().any(|b| b == domain)
            || s.only
                .as_ref()
                .is_some_and(|o| !o.iter().any(|d| d == domain))
        {
            return Err(ErrorCode::UnknownPostOffice);
        }
        if let Some(url) = s.post_offices.get(domain) {
            return Ok(url.clone());
        }
        lookup(&s.resolver, domain).ok_or(ErrorCode::UnknownPostOffice)
    }

    /// The gateway's own credential's body: its operator, address and validity.
    #[must_use]
    pub fn credential(&self) -> Option<radiopost::credential::Body> {
        radiopost::credential::Credential::decode(&self.account.credential).map(|c| c.body)
    }

    /// Takes up the credential kept on disk when it is another than the one in use, as after a
    /// renewal ([`renew_if_due`]) or a registration while the gateway answers: whether it did. A
    /// gateway left answering for months logs in with the newest.
    pub fn reload_credential(&mut self) -> bool {
        let Some(bytes) = read(&self.dir.join("credential.hex"))
            .ok()
            .and_then(|t| unhex(&t))
        else {
            return false;
        };
        if bytes == self.account.credential
            || radiopost::credential::Credential::decode(&bytes).is_none()
        {
            return false;
        }
        self.account = Arc::new(Account {
            credential: bytes,
            key: self.account.key.clone(),
        });
        self.tokens.clear();
        true
    }

    /// Logs in at each post office the gateway knows of, as the gateway (RP-5 §3): its own
    /// account's, and those named in its settings. A post office that lets it in will open its
    /// users' sessions.
    #[must_use]
    pub fn check(&self) -> Vec<Check> {
        let mut domains: Vec<String> = self.settings.post_offices.keys().cloned().collect();
        if let Some(own) = self
            .credential()
            .and_then(|b| b.address.rsplit_once('@').map(|(_, d)| d.to_lowercase()))
            && !domains.contains(&own)
        {
            domains.insert(0, own);
        }
        domains
            .into_iter()
            .map(|domain| {
                let at = now();
                let Ok(url) = self.post_office(&domain) else {
                    return Check {
                        domain,
                        url: None,
                        ok: false,
                        said: "not found: no URL in the settings, and none in DNS".into(),
                        at,
                    };
                };
                let http =
                    upstream::Http::new(&url, self.account.clone(), Arc::new(Mutex::new(None)));
                let (ok, said) = match http.login() {
                    Ok(_) => (true, "the gateway logged in".to_owned()),
                    Err(ErrorCode::PostOfficeUnreachable) => (false, "no answer".to_owned()),
                    Err(code) => (false, format!("refused the gateway: {}", code.name())),
                };
                Check {
                    domain,
                    url: Some(url),
                    ok,
                    said,
                    at,
                }
            })
            .collect()
    }

    /// Each domain's post office for a session: reached over HTTPS when it can be, and
    /// otherwise the gateway's own answer from what it holds (RP-3 §9), with the keys it keeps
    /// (RP-1 §7.3). A post office it neither finds nor holds the keys of is unknown.
    fn upstreams(&mut self, at: u64) -> Upstreams {
        let account = self.account.clone();
        let settings = self.settings.clone();
        let store = self.store.clone();
        let tokens = Arc::new(Mutex::new(std::mem::take(&mut self.tokens)));
        Box::new(
            move |domain: &str| -> Result<Box<dyn Upstream + Send>, ErrorCode> {
                // the operator's choices (RP-1 §7.3): `api_of` finds no post office it blocked or
                // left out, and the keys it holds are trusted only as they allow
                let url = crate::upkeep::api_of(&settings, &store, domain);
                let known = store
                    .lock()
                    .trust(&settings.blocked, settings.only.as_deref())
                    .keys
                    .contains_key(domain);
                if url.is_none() && !known {
                    return Err(ErrorCode::UnknownPostOffice);
                }
                let online = url.map(|url| {
                    let token = tokens
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .entry(domain.to_owned())
                        .or_default()
                        .clone();
                    upstream::http(&url, account.clone(), token)
                });
                let offline = Offline::new(
                    store.clone(),
                    &settings.callsign,
                    settings.blocked.clone(),
                    settings.only.clone(),
                    at,
                );
                Ok(Box::new(Fallback::new(online, offline)))
            },
        )
    }

    /// Whether it is cut off (RP-7 §1): its own post office does not let it log in now. Asked at
    /// most once a minute.
    fn cut_off(&mut self) -> bool {
        if let Some((at, reached)) = self.reached
            && at.elapsed() < Duration::from_secs(60)
        {
            return !reached;
        }
        let reached = self
            .credential()
            .map(|b| b.domain())
            .and_then(|d| crate::upkeep::api_of(&self.settings, &self.store, &d))
            .is_some_and(|url| {
                upstream::Http::new(&url, self.account.clone(), Arc::new(Mutex::new(None)))
                    .login()
                    .is_ok()
            });
        self.reached = Some((Instant::now(), reached));
        !reached
    }

    /// The dial of `partner`'s window open at `at`, from its record (RP-7 §5): where the radio goes
    /// for the call.
    fn window_dial(&self, partner: &str, at: u64) -> Option<u64> {
        let own = self.credential().map(|b| b.domain()).unwrap_or_default();
        let record = self.store.lock().record_of(&own, partner)?;
        crate::forward::open_window_dial(&record, &self.settings.country, at)
    }

    /// A partner to call by itself now, if one is due (RP-7 §5, §6.2): cut off, in the partner's
    /// window, its record's window inside this gateway's country's segments.
    fn due_call(
        &mut self,
        caller: &mut crate::forward::Caller,
        busy: bool,
    ) -> Option<crate::forward::Due> {
        let partners: Vec<String> = self
            .settings
            .partners
            .iter()
            .map(|p| p.callsign.clone())
            .collect();
        if partners.is_empty() {
            return None;
        }
        let own = self.credential().map(|b| b.domain()).unwrap_or_default();
        let (windows, online): (HashMap<String, _>, HashMap<String, Option<bool>>) = {
            let s = self.store.lock();
            partners
                .iter()
                .map(|p| {
                    let ws = s
                        .record_of(&own, p)
                        .map(|r| crate::forward::windows_of(&r, &self.settings.country))
                        .unwrap_or_default();
                    let on = s.partners.get(p).and_then(|state| state.online);
                    ((p.clone(), ws), (p.clone(), on))
                })
                .unzip()
        };
        caller.due(
            &partners,
            |p| windows.get(p).cloned().unwrap_or_default(),
            |p| online.get(p).copied().flatten(),
            now(),
            busy,
            || self.cut_off(),
        )
    }

    /// The forwarding sessions it answers (RP-7 §2): its partners' alone, each from its own store.
    /// It reaches the Internet (`WELCOME` `online`) when it can log in at its own post office now.
    /// Where its own post office's API is, and the account it logs in with: where links' mail
    /// goes, asked with its gateway token.
    fn own_office(&self) -> Option<(String, Arc<Account>)> {
        let own = self.credential().map(|b| b.domain())?;
        let url = crate::upkeep::api_of(&self.settings, &self.store, &own)?;
        Some((url, self.account.clone()))
    }

    /// The stores of its post office's radio links, by the calling gateway's callsign (RP-7
    /// §4.5): a caller that is no link's partner is refused.
    fn office_links(&self, at: u64) -> Partners {
        let office = self.own_office();
        let store = self.store.clone();
        let callsign = self.settings.callsign.clone();
        Box::new(
            move |caller: &str| -> Result<Box<dyn Upstream + Send>, ErrorCode> {
                let link = store
                    .lock()
                    .office_links
                    .iter()
                    .find(|(_, l)| l.partner.eq_ignore_ascii_case(caller))
                    .map(|(d, l)| (d.clone(), l.clone()));
                let Some((domain, link)) = link else {
                    return Err(ErrorCode::RefusedByPolicy);
                };
                let (url, account) = office.clone().ok_or(ErrorCode::PostOfficeUnreachable)?;
                let office = upstream::Http::new(&url, account, Arc::new(Mutex::new(None)));
                Ok(Box::new(crate::office_link::LinkStore::new(
                    Box::new(office),
                    store.clone(),
                    (&domain, &link),
                    &callsign,
                    at,
                )))
            },
        )
    }

    fn partners(&self, at: u64) -> Partners {
        let settings = self.settings.clone();
        let store = self.store.clone();
        let account = self.account.clone();
        let own = self.credential().map(|b| b.domain());
        Box::new(
            move |caller: &str| -> Result<Box<dyn Upstream + Send>, ErrorCode> {
                if !settings.is_partner(caller) {
                    return Err(ErrorCode::RefusedByPolicy);
                }
                let online = own
                    .as_deref()
                    .and_then(|d| crate::upkeep::api_of(&settings, &store, d))
                    .is_some_and(|url| {
                        upstream::Http::new(&url, account.clone(), Arc::new(Mutex::new(None)))
                            .login()
                            .is_ok()
                    });
                Ok(Box::new(Partner::new(
                    store.clone(),
                    &settings.callsign,
                    caller,
                    (settings.blocked.clone(), settings.only.clone()),
                    at,
                    online,
                )))
            },
        )
    }

    /// Applications by radio (RP-3 §5.11), passed to its own post office only: the keys it
    /// holds for it go in `APPLIED`, for the applicant to check by fingerprint. A gateway with
    /// no credential yet takes none.
    fn applications(&self) -> Option<Applications> {
        let domain = self.credential()?.domain();
        // the keys handed to an applicant, fetched now when the cache has none yet
        crate::upkeep::own_keys_now(
            &self.settings,
            &self.store,
            &domain,
            &self.account.credential,
        );
        let keys = self
            .store
            .lock()
            .trust(&self.settings.blocked, self.settings.only.as_deref())
            .keys
            .get(&domain)
            .map(|ks| ks.iter().map(|k| k.public).collect())
            .unwrap_or_default();
        Some(Applications {
            api: crate::upkeep::api_of(&self.settings, &self.store, &domain),
            domain,
            keys,
            recent: self.held.applied.clone(),
        })
    }

    fn config(&self) -> GatewayConfig {
        let at = now();
        let uploads = self
            .held
            .uploads
            .iter()
            .filter(|(_, _, _, _, when)| at.saturating_sub(*when) < UPLOAD_KEPT_S)
            .filter_map(|(a, id, bytes, total, _)| {
                Some((
                    (a.clone(), ContentId::from_text(id)?),
                    (base64url::decode(bytes)?, *total),
                ))
            })
            .collect();
        GatewayConfig {
            callsign: self.settings.callsign.clone(),
            time: at,
            session_id: random(),
            challenge: random(),
            caps: Caps {
                compression: vec![0, 1],
                max_pdu: 4096,
                renew: false,
            },
            piece: 960,
            credentials: self
                .held
                .credentials
                .iter()
                .filter_map(|c| base64url::decode(c))
                .collect(),
            uploads,
            // read at each call, so a caller refused while the gateway answers is refused next
            refused: crate::refused::callers(&self.dir),
        }
    }

    /// What a session left to keep.
    fn keep(&mut self, notes: Vec<Note>) {
        let at = now();
        for note in notes {
            match note {
                Note::Credential(c) => {
                    let c = base64url::encode(&c);
                    if !self.held.credentials.contains(&c) {
                        self.held.credentials.push(c);
                    }
                }
                Note::Upload {
                    address,
                    id,
                    held,
                    total,
                } => {
                    self.held
                        .uploads
                        .retain(|(a, i, ..)| !(a == &address && i == &id.text()));
                    if !held.is_empty() {
                        self.held.uploads.push((
                            address,
                            id.text(),
                            base64url::encode(&held),
                            total,
                            at,
                        ));
                    }
                }
                Note::Applied { operator, at, .. } => self.held.applied.push((operator, at)),
                Note::PostOffice(_) | Note::Refused(_) | Note::RecordRefused { .. } => {}
            }
        }
        self.held
            .uploads
            .retain(|(.., when)| at.saturating_sub(*when) < UPLOAD_KEPT_S);
        self.held
            .applied
            .retain(|(_, when)| at.saturating_sub(*when) < 3600);
        self.save();
    }
}

/// RP-1 §7.1: a domain's API record, by DNS over HTTPS.
#[must_use]
pub fn lookup(resolver: &str, domain: &str) -> Option<String> {
    radiopost_api::lookup(resolver, domain)
}

/// The gateway's engine on a link: the caller speaks first, and hangs up (RP-3 §8).
struct Answering(Gateway);

impl Engine for Answering {
    type Event = SessionEvent;
    fn opening(&mut self) -> Option<Vec<u8>> {
        None
    }
    fn receive(&mut self, bytes: &[u8]) -> Vec<SessionEvent> {
        self.0.receive(bytes)
    }
    fn transmit(&mut self) -> Option<Vec<u8>> {
        self.0.transmit()
    }
    fn is_over(&self) -> bool {
        false
    }
    fn link_lost(&mut self) -> Vec<SessionEvent> {
        self.0.link_closed()
    }
}

/// A cut-off gateway's engine on a link to its partner: it speaks first, and hangs up (RP-7 §2).
struct Calling(Client);

impl Engine for Calling {
    type Event = SessionEvent;
    fn opening(&mut self) -> Option<Vec<u8>> {
        Some(self.0.hello())
    }
    fn receive(&mut self, bytes: &[u8]) -> Vec<SessionEvent> {
        self.0.receive(bytes)
    }
    fn transmit(&mut self) -> Option<Vec<u8>> {
        self.0.transmit()
    }
    fn is_over(&self) -> bool {
        self.0.is_over()
    }
    fn link_lost(&mut self) -> Vec<SessionEvent> {
        self.0.link_broken()
    }
}

/// The address of the modem's RPMI adapter: as given, or for a modem named with its adapter's
/// name in front (`ws://…` for Aether, `mercury://…`, `data2g://…`), the adapter this process
/// runs for it (`radiopost_builtin`), which updates with the gateway.
fn adapter_for(modem: &str) -> Result<SocketAddr, String> {
    if let Some(at) =
        radiopost_builtin::adapter_for(modem, radiopost::logfile::line, radiopost::logfile::path())?
    {
        return Ok(at);
    }
    modem
        .parse()
        .or_else(|_| {
            std::net::ToSocketAddrs::to_socket_addrs(modem)
                .ok()
                .and_then(|mut a| a.next())
                .ok_or(())
        })
        .map_err(|()| format!("{modem} is not a modem's address"))
}

struct Modem {
    conn: Connection,
    host: Host,
    /// The modem's name and version, as its `hello` says (RP-4 §3): kept with each session.
    name: String,
    /// What the modem said it can do (RP-4 §3): `dial`, the radio's dial (§4.1); `scan`, a list
    /// of dials (§4.2); `arriving`, a call to the gateway arriving (§5).
    caps: rpmi::wire::Caps,
    /// The gateway judges the dial itself (RP-4 §8, wishlist W40): the modem checks no band rules
    /// and the operator has not said they do.
    judges: bool,
    /// Why it does not answer with the radio where it is, when it judges the dial.
    outside: Option<String>,
    /// The dials it is scanning, the first the home; empty when it is not.
    scanning: Vec<u64>,
    /// The radio's dial, as the modem last said (RP-4 §4.1): where it stays when a scan ends.
    at_hz: Option<u64>,
    /// The dial the radio was on before it last moved, and when the gateway learned of the move:
    /// another modem's word of a call may be about the dial left ([`heard_on`]).
    moved: Option<(u64, Instant)>,
    /// A scan ended and the dial was asked, with this request `id`: the answer, or the dial's
    /// next change, says where the radio stays (RP-4 §4.2: the end is said before the dial).
    stay_asked: Option<serde_json::Value>,
    /// Each scanned dial's bandwidth, from the channels registered on it ([`scan_widths`]): asked
    /// for with the scan when the modem takes one a dial (`caps.scan_bandwidths`, RP-4 §4.2).
    widths: std::collections::HashMap<u64, u64>,
}

impl Modem {
    /// Stops answering while the gateway carries a session on another of its modems (W26).
    fn hold(&mut self) {
        let off = self.host.listen(false);
        let _ = self.conn.send(&off);
    }

    /// Answers again once the gateway's session on another modem is over (W26). A call this
    /// modem answered meanwhile, before it heard `listen` off, was never carried: it is aborted.
    fn release(&mut self, name: &str, tell: &mut dyn FnMut(&str)) -> io::Result<()> {
        while let Some(e) = self.next()? {
            if let Event::Connected {
                link,
                remote,
                direction: Direction::In,
                ..
            } = e
            {
                let abort = self.host.abort(Some(&link));
                self.conn.send(&abort)?;
                tell(&format!(
                    "{remote} called on {name} while another session was carried: the call was ended"
                ));
            }
        }
        if self.outside.is_none() {
            let on = self.host.listen(true);
            self.conn.send(&on)?;
        }
        Ok(())
    }

    fn next(&mut self) -> io::Result<Option<Event>> {
        match self.conn.read_message() {
            Ok(Some(m)) => Event::read(&m)
                .map(Some)
                .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, why)),
            Ok(None) => Err(io::ErrorKind::ConnectionAborted.into()),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn ask(&mut self, request: &rpmi::Message) -> Result<Event, String> {
        self.conn.send(request).map_err(|e| e.to_string())?;
        let id = request.get("id").cloned();
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < deadline {
            match self
                .next()
                .map_err(|e| format!("the modem's adapter: {e}"))?
            {
                Some(Event::Error {
                    id: Some(i),
                    code,
                    text,
                }) if Some(&i) == id.as_ref() => {
                    return Err(format!(
                        "the modem refused: {code} {}",
                        text.unwrap_or_default()
                    ));
                }
                // a request's answer, not another's: the answering loop sends `listen` unawaited
                Some(e @ Event::Ok { .. }) if matches!(&e, Event::Ok { id: i } if Some(i) == id.as_ref()) =>
                {
                    return Ok(e);
                }
                Some(e @ Event::Hello { .. }) => return Ok(e),
                Some(e @ Event::Dial { id: Some(_), .. }) if e_dial_id(&e) == id => {
                    if let Event::Dial { dial_hz, .. } = e {
                        self.dial_is(dial_hz);
                    }
                    return Ok(e);
                }
                Some(e @ Event::Scan { id: Some(_), .. }) if e_scan_id(&e) == id => return Ok(e),
                Some(e @ Event::Check { id: Some(_), .. }) if e_check_id(&e) == id => return Ok(e),
                // the radio moved meanwhile: a scan's move, or another program's tune
                Some(Event::Dial { id: None, dial_hz }) => self.dial_is(dial_hz),
                _ => {}
            }
        }
        Err("the modem's adapter did not answer".into())
    }

    /// The radio's dial as the modem says it now; a change is kept with when it was learned.
    fn dial_is(&mut self, dial_hz: u64) {
        if let Some(was) = self.at_hz
            && was != dial_hz
        {
            self.moved = Some((was, Instant::now()));
        }
        self.at_hz = Some(dial_hz);
    }

    /// The radio's dial, asked of the modem (RP-4 §4.1).
    fn read_dial(&mut self) -> Result<u64, String> {
        let read = self.host.dial();
        match self.ask(&read)? {
            Event::Dial { dial_hz, .. } => Ok(dial_hz),
            _ => Err("the modem did not say where its dial is".into()),
        }
    }

    /// Answering turned on or off as the dial allows (W40), when the gateway judges it: `None`
    /// when nothing changed, else what to say. `ask`s only while opening; in the answering loop
    /// the modem's `ok` is one more event.
    fn judge(
        &mut self,
        dial_hz: u64,
        country: &str,
        opening: bool,
    ) -> Result<Option<String>, String> {
        if !self.judges {
            return Ok(None);
        }
        let outside = crate::rules::verdict(dial_hz, country);
        if outside == self.outside && !opening {
            return Ok(None);
        }
        let listen = self.host.listen(outside.is_none());
        if opening {
            self.ask(&listen)?;
        } else {
            self.conn.send(&listen).map_err(|e| e.to_string())?;
        }
        let said = outside.clone().unwrap_or_else(|| {
            format!(
                "the radio is at {} MHz, inside a segment where the gateway may answer",
                crate::rules::mhz(dial_hz)
            )
        });
        self.outside = outside;
        Ok(Some(said))
    }

    /// Starts the scan of `dials` (RP-4 §4.2): the dials and `scan_s` as the modem answers. When
    /// the gateway judges the dial itself (W40) it judges every dial first and does not ask for a
    /// list naming one outside the segments; the scan's moves then leave answering on.
    fn start_scan(
        &mut self,
        dials: &[u64],
        country: &str,
    ) -> Result<(Vec<u64>, Option<u64>), String> {
        if !self.caps.scan {
            return Err(
                "the modem does not scan (RP-4 §4.2): the gateway answers on the radio's dial"
                    .into(),
            );
        }
        if self.judges
            && let Some(outside) = dials
                .iter()
                .find_map(|&hz| crate::rules::verdict(hz, country))
        {
            return Err(format!("not scanning: {outside}"));
        }
        if self.caps.dial {
            // where the radio is as the scan starts: it may stay there, and the modem then says
            // nothing of the dial until its first move
            self.at_hz = self.read_dial().ok();
        }
        let scan = match self.bandwidths_for(dials) {
            Some(bandwidths) => self.host.scan_with(dials, &bandwidths),
            None => self.host.scan(dials),
        };
        let Event::Scan { dials, scan_s, .. } = self.ask(&scan)? else {
            return Err("the modem did not answer the scan".into());
        };
        self.scanning.clone_from(&dials);
        if self.judges && self.outside.is_some() {
            let listen = self.host.listen(true);
            self.ask(&listen)?;
            self.outside = None;
        }
        Ok((dials, scan_s))
    }

    /// Each dial's bandwidth for the scan (RP-4 §4.2): the widest the modem runs that fits in the
    /// channel registered on the dial, else its narrowest. `None` when the modem takes no
    /// bandwidth a dial, or a dial has no channel's: every dial then runs the modem's own.
    fn bandwidths_for(&self, dials: &[u64]) -> Option<Vec<u64>> {
        if !self.caps.scan_bandwidths {
            return None;
        }
        let runs: Vec<u64> = self
            .caps
            .bandwidths
            .iter()
            .filter_map(|&b| u64::try_from(b).ok())
            .collect();
        dials
            .iter()
            .map(|hz| Some(width_in(&runs, *self.widths.get(hz)?)))
            .collect()
    }

    /// What the scan of `dials` will not do for want of the modem: a channel registered narrower
    /// than another one scanned, which an older modem scans at its own bandwidth.
    fn widths_unheeded(&self, dials: &[u64]) -> Option<String> {
        let widths: Vec<u64> = dials
            .iter()
            .filter_map(|hz| self.widths.get(hz))
            .copied()
            .collect();
        let differ = widths.iter().min() != widths.iter().max();
        (differ && !self.caps.scan_bandwidths).then(|| {
            "the channels scanned are registered at different bandwidths, and this modem scans \
             every one at its own (Aether 0.3.0-beta.47 or later runs each at its channel's)"
                .to_owned()
        })
    }

    /// Stops the scan (RP-4 §4.2): the dials it scanned, for starting it again; none when it was
    /// not scanning. With `stay` the radio is left where it is, not sent home (RP-4 1.11.0).
    fn stop_scan(&mut self, stay: bool) -> Result<Vec<u64>, String> {
        if self.scanning.is_empty() {
            return Ok(Vec::new());
        }
        let stop = if stay {
            self.host.scan_stop_staying()
        } else {
            self.host.scan(&[])
        };
        self.ask(&stop)?;
        Ok(std::mem::take(&mut self.scanning))
    }

    /// Tunes the radio to `dial_hz` for a call (RP-4 §4.1), and gives the dial it left, to go
    /// back to; `None` when it is there already.
    fn tune_away(&mut self, dial_hz: u64) -> Result<Option<u64>, String> {
        let was = self.read_dial()?;
        if was == dial_hz {
            return Ok(None);
        }
        let tune = self.host.tune(dial_hz);
        self.ask(&tune).map_err(|e| {
            format!(
                "cannot tune the radio to {} MHz: {e}",
                crate::rules::mhz(dial_hz)
            )
        })?;
        self.dial_is(dial_hz);
        Ok(Some(was))
    }

    /// Tunes the radio back after a call; the adapter may not have put the link down yet, so
    /// `busy` is tried again for a while.
    fn tune_back(&mut self, was: u64) -> Result<(), String> {
        let patience = Instant::now() + Duration::from_secs(30);
        loop {
            let tune = self.host.tune(was);
            match self.ask(&tune) {
                Ok(_) => {
                    self.dial_is(was);
                    return Ok(());
                }
                Err(e) if e.starts_with("the modem refused: busy") && Instant::now() < patience => {
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(e) => return Err(e),
            }
        }
    }
}

/// A `dial` answer's `id`.
fn e_dial_id(e: &Event) -> Option<serde_json::Value> {
    match e {
        Event::Dial { id, .. } => id.clone(),
        _ => None,
    }
}

/// A `scan` answer's `id`.
fn e_scan_id(e: &Event) -> Option<serde_json::Value> {
    match e {
        Event::Scan { id, .. } => id.clone(),
        _ => None,
    }
}

fn e_check_id(e: &Event) -> Option<serde_json::Value> {
    match e {
        Event::Check { id, .. } => id.clone(),
        _ => None,
    }
}

/// Why a scan ended (RP-4 §4.2), in the operator's words.
fn scan_ended(why: Option<&str>) -> &'static str {
    match why {
        Some("left") => "the modem lost the gateway's connection",
        Some("tuned") => "another program tuned the radio",
        Some("knob") => "the radio's dial was moved at the radio",
        Some("operator") => "the modem's operator stopped it",
        Some("radio") => "fewer than two of its channels are left that the radio will take",
        _ => "as the gateway asked",
    }
}

/// A list of dials, in megahertz.
fn dials_in_mhz(dials: &[u64]) -> String {
    dials
        .iter()
        .map(|&hz| crate::rules::mhz(hz))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why the modem could not be opened.
enum Unopened {
    /// It may open later: it is not running yet, or it refused for now.
    Later(String),
    /// It never will as the gateway is set: the operator must change something.
    Never(String),
}

/// Opens the modem at `address`: `hello`, the gateway's callsign, and `listen` on (RP-4 §3, §4).
fn open(station: &Station, address: &str) -> Result<Modem, Unopened> {
    let at = adapter_for(address).map_err(Unopened::Never)?;
    let conn = Connection::open(at)
        .map_err(|e| Unopened::Later(format!("cannot reach the modem at {at}: {e}")))?;
    conn.set_timeout(Some(Duration::from_millis(250)))
        .map_err(|e| Unopened::Later(e.to_string()))?;
    let mut modem = Modem {
        conn,
        host: Host::new(),
        name: String::new(),
        caps: rpmi::wire::Caps::default(),
        judges: false,
        outside: None,
        scanning: Vec::new(),
        at_hz: None,
        moved: None,
        stay_asked: None,
        widths: std::collections::HashMap::new(),
    };
    let hello = modem
        .host
        .hello(concat!("radiopost-gateway ", env!("CARGO_PKG_VERSION")));
    let Event::Hello {
        caps, modem: name, ..
    } = modem.ask(&hello).map_err(Unopened::Later)?
    else {
        return Err(Unopened::Later("the modem did not say hello".into()));
    };
    modem.name = name;
    modem.caps = caps.clone();
    // RP-4 §8: a modem that checks no band rules leaves them to the gateway, which judges the
    // radio's dial when the modem says where it is (W40), or to its operator, who says so
    modem.judges = !caps.regulatory && caps.dial && !station.settings.operator_checks_rules;
    if !caps.regulatory && !caps.dial && !station.settings.operator_checks_rules {
        return Err(Unopened::Never(
            "this modem neither checks the band rules nor says where the radio's dial is (RP-4 \
             §8): the gateway's operator must check them, and says so in the gateway's settings \
             (`operator_checks_rules` in gateway.json)"
                .into(),
        ));
    }
    let calls = modem.host.callsigns(&[station.settings.callsign.as_str()]);
    modem.ask(&calls).map_err(Unopened::Later)?;
    if !modem.judges && caps.dial {
        // where the radio is, for the sessions list; the modem says each move after this
        modem.at_hz = modem.read_dial().ok();
    }
    if modem.judges {
        let dial = modem.read_dial().map_err(Unopened::Later)?;
        modem
            .judge(dial, &station.settings.country, true)
            .map_err(Unopened::Later)?;
    } else {
        let listen = modem.host.listen(true);
        modem.ask(&listen).map_err(Unopened::Later)?;
    }
    Ok(modem)
}

/// Waits up to `d`, or less when the gateway is asked to stop.
fn pause(monitor: &Monitor, d: Duration) {
    let until = Instant::now() + d;
    while Instant::now() < until && !monitor.stopping() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Opens the modem, trying again every 5 seconds while it cannot be reached: `None` when the
/// gateway was asked to stop first.
///
/// # Errors
///
/// The modem never will open as the gateway is set.
fn open_when_able(
    station: &Station,
    monitor: &Monitor,
    tell: &mut dyn FnMut(&str),
) -> Result<Option<Modem>, String> {
    let mut said = None;
    loop {
        if monitor.stopping() {
            return Ok(None);
        }
        match open(station, &station.settings.modem) {
            Ok(m) => return Ok(Some(m)),
            Err(Unopened::Never(e)) => return Err(e),
            Err(Unopened::Later(e)) => {
                if said.as_ref() != Some(&e) {
                    tell(&format!("waiting for the modem: {e}"));
                    said = Some(e.clone());
                }
                monitor.set_state("opening", Some(e));
                pause(monitor, Duration::from_secs(5));
            }
        }
    }
}

/// Answers calls until the process ends, carrying each session (RP-3 §9), and says what
/// happens on `say`.
///
/// # Errors
///
/// The gateway is not set up, or its modem never will open as it is set.
pub fn serve(dir: &Path, say: &mut dyn FnMut(&str)) -> Result<(), String> {
    let monitor = std::sync::Arc::new(Monitor::new());
    // its status reported beside it (RP-5 §5.9), as the gateway app's runner does
    let _status = crate::status::start(dir, monitor.clone());
    run(dir, &monitor, say)
}

/// Answers calls until `monitor` is asked to stop, carrying each session (RP-3 §9): it waits for
/// the modem while it cannot be reached, and opens it again when it goes away. What happens goes
/// to `monitor` and to `say`.
///
/// # Errors
///
/// The gateway is not set up, or its modem never will open as it is set.
#[allow(
    clippy::too_many_lines,
    reason = "the answering loop, read in one place: each modem's events and the calls it places"
)]
pub fn run(dir: &Path, monitor: &Monitor, say: &mut dyn FnMut(&str)) -> Result<(), String> {
    let mut tell = |line: &str| {
        monitor.log(line);
        say(line);
    };
    // a station's own post office runs in this process before its gateway logs in to it
    if let Some(po) = crate::home::start(dir)? {
        tell(&format!(
            "the post office {} is running",
            po.office().config.base_url
        ));
    }
    let mut station = Station::load(dir)?;
    monitor.set_state("opening", None);
    let Some(mut modem) = open_when_able(&station, monitor, &mut tell)? else {
        return stopped(monitor, &mut tell);
    };
    let listening = listening_line(&station.settings);
    answering(&modem, monitor, &listening, &mut tell);
    scan_at_start(&mut station, &mut modem, monitor, &mut tell);
    let mut others = Others::new(&station.settings.more_modems);
    others.add_local_link(&station.settings.callsign, &mut tell);
    let mut hold = ScanHold::default();
    let mut renewal = Renewal::new(dir, RENEW_EVERY, radiopost::credential::RENEW_WITHIN);
    let mut caller = crate::forward::Caller::default();
    let mut busy = false;
    let mut checked = Instant::now();
    // copies, the key cache and reports, beside the answering loop while it runs
    let (said, upkeep_says) = std::sync::mpsc::channel();
    let _upkeep = crate::upkeep::start(dir, station.store().clone(), said);
    loop {
        renewal.tick(&mut tell);
        while let Ok(line) = upkeep_says.try_recv() {
            tell(&line);
        }
        if monitor.stopping() {
            let off = modem.host.listen(false);
            let _ = modem.conn.send(&off);
            modem.conn.close();
            others.close();
            return stopped(monitor, &mut tell);
        }
        let auto = checked.elapsed() >= Duration::from_secs(5);
        if auto {
            checked = Instant::now();
        }
        others.open_due(&station, &mut tell);
        if hold.arrival.is_none() {
            hold.resume_due(&mut modem, &station.settings.country, &mut tell);
        }
        monitor.set_radio(crate::monitor::Radio {
            at_hz: modem.at_hz,
            several: others.0.iter().any(|o| !o.local),
            others_away: others
                .0
                .iter()
                .filter(|o| !o.local && o.modem.is_none())
                .count(),
            others_outside: others
                .0
                .iter()
                .filter(|o| o.modem.as_ref().is_some_and(|m| m.outside.is_some()))
                .count(),
        });
        // nor while another modem's call arrives: the radio stays where it is
        let busy_now = busy || others.busy() || hold.arrival.is_some();
        calls_between_sessions(
            &mut station,
            (&mut modem, &mut others),
            monitor,
            (&mut caller, busy_now, auto),
            &mut tell,
        );
        if carried_on_another(
            &mut station,
            (&mut modem, &mut others, &mut hold),
            monitor,
            &mut tell,
        ) {
            answering(&modem, monitor, &listening, &mut |_| {});
            continue;
        }
        let event = match modem.next() {
            Ok(Some(Event::Busy(b))) => {
                busy = b; // RP-4 §5: no call on a busy channel
                continue;
            }
            // the radio moved (W40): answering follows where it may, but for a scan's own moves,
            // whose dials were judged before it started
            // where the radio stays once a scan has ended: the answer to the dial asked, or a
            // failure to say, which leaves the last dial known
            Ok(Some(Event::Dial {
                id: Some(id),
                dial_hz,
            })) if modem.stay_asked.as_ref() == Some(&id) => {
                modem.dial_is(dial_hz);
                stays_at(&mut station, &mut modem, Some(dial_hz), &mut tell);
                continue;
            }
            Ok(Some(Event::Error { id: Some(id), .. }))
                if modem.stay_asked.as_ref() == Some(&id) =>
            {
                let at = modem.at_hz;
                stays_at(&mut station, &mut modem, at, &mut tell);
                continue;
            }
            Ok(Some(Event::Dial { id: None, dial_hz })) => {
                modem.dial_is(dial_hz);
                monitor.scan_at(dial_hz);
                if modem.stay_asked.is_some() {
                    // the scan ended as the radio moved: it stays where it was put
                    stays_at(&mut station, &mut modem, Some(dial_hz), &mut tell);
                }
                if modem.scanning.contains(&dial_hz) {
                    continue;
                }
                match modem.judge(dial_hz, &station.settings.country, false) {
                    Ok(Some(said)) => {
                        tell(&said);
                        answering(&modem, monitor, &listening, &mut |_| {});
                    }
                    Ok(None) => {}
                    Err(e) => tell(&format!("could not change answering: {e}")),
                }
                continue;
            }
            Ok(Some(Event::Scan {
                id: None,
                dials,
                scan_s,
                why,
            })) => {
                scan_changed(
                    &mut station,
                    &mut modem,
                    (dials, scan_s, why),
                    monitor,
                    &mut tell,
                );
                continue;
            }
            Ok(Some(e)) => e,
            Ok(None) => continue,
            Err(e) => {
                tell(&format!(
                    "the modem's adapter went away ({e}); opening it again"
                ));
                monitor.set_state(
                    "opening",
                    Some(format!("the modem's adapter went away: {e}")),
                );
                pause(monitor, Duration::from_secs(5));
                match open_when_able(&station, monitor, &mut tell)? {
                    Some(m) => modem = m,
                    None => return stopped(monitor, &mut tell),
                }
                answering(&modem, monitor, &listening, &mut tell);
                // a scan held for another modem's call starts afresh with the modem
                hold = ScanHold::default();
                scan_at_start(&mut station, &mut modem, monitor, &mut tell);
                continue;
            }
        };
        if let Event::Connected {
            direction: Direction::In,
            ..
        } = &event
        {
            others.hold(None);
            let address = station.settings.modem.clone();
            carry_call(
                &mut station,
                &mut modem,
                &event,
                &address,
                monitor,
                &mut tell,
            );
            others.release(None, &mut tell);
            if !others.0.is_empty() {
                answering(&modem, monitor, &listening, &mut |_| {});
            }
        }
    }
}

/// What one of the other modems said, acted on (W26): a call it answered is carried while the
/// first modem and the rest hold their answering. The first modem's scan holds while a call to
/// another modem arrives and while it is carried, the radio left on the dial the call came on (W50,
/// RP-4 §5 `arriving`), and scans again [`SCAN_AGAIN_AFTER`] later. Whether a session was carried.
fn carried_on_another(
    station: &mut Station,
    (modem, others, hold): (&mut Modem, &mut Others, &mut ScanHold),
    monitor: &Monitor,
    tell: &mut dyn FnMut(&str),
) -> bool {
    let country = station.settings.country.clone();
    if let Some((i, since)) = hold.arrival
        && since.elapsed() >= ARRIVAL_LIMIT
    {
        tell(&format!(
            "the call arriving on {} came to nothing that was said",
            others.0[i].address
        ));
        arrival_over(station, (modem, others, hold), i, tell);
    }
    let Some((i, said)) = others.next(&country, tell) else {
        return false;
    };
    let address = others.0[i].name().to_owned();
    let local = others.0[i].local;
    let event = match said {
        Said::Arriving(true) => {
            if hold.arrival.is_none() {
                modem.hold();
                others.hold(Some(i));
                hold.stop(modem, &format!("a call may be arriving on {address}"), tell);
                hold.arrival = Some((i, Instant::now()));
            }
            return false;
        }
        Said::Arriving(false) => {
            if hold.arrival.is_some_and(|(at, _)| at == i) {
                arrival_over(station, (modem, others, hold), i, tell);
            }
            return false;
        }
        Said::Call(event) => *event,
    };
    if hold.arrival.take().is_none() {
        // a call with no word of its arriving, from an adapter without `caps.arriving`
        modem.hold();
        others.hold(Some(i));
    }
    // a call on the local link moves no radio: the scan goes on, held from answering
    if let Event::Connected { remote, .. } = &event
        && !local
    {
        hold.stop(modem, &format!("{remote} called on {address}"), tell);
    }
    if let Some(m) = others.0[i].modem.as_mut() {
        let _ = m.conn.set_timeout(Some(SESSION_WAIT));
        carry_call(station, m, &event, &address, monitor, tell);
        let _ = m.conn.set_timeout(Some(OTHER_WAIT));
    }
    others.release(None, tell);
    if let Err(e) = modem.release(&station.settings.modem, tell) {
        tell(&format!("the modem's adapter: {e}"));
    }
    if !local {
        hold.again = Some(Instant::now() + SCAN_AGAIN_AFTER);
    }
    true
}

/// A call another modem said was arriving came to nothing: the modems answer again, and the scan
/// waits [`SCAN_AGAIN_AFTER`], through the caller's next try, before it moves the radio.
fn arrival_over(
    station: &Station,
    (modem, others, hold): (&mut Modem, &mut Others, &mut ScanHold),
    i: usize,
    tell: &mut dyn FnMut(&str),
) {
    hold.arrival = None;
    hold.again = Some(Instant::now() + SCAN_AGAIN_AFTER);
    others.release(Some(i), tell);
    if let Err(e) = modem.release(&station.settings.modem, tell) {
        tell(&format!("the modem's adapter: {e}"));
    }
}

/// How long the first modem's scan stays stopped after another modem's call or session (W26,
/// W50): the other modem's adapter identifies the station after a session (Mercury's CQ frame 2 s
/// after it, Data2G's ID 2.5 s after), and a caller tries again after a call that came to nothing
/// (Data2G about 13 s later).
const SCAN_AGAIN_AFTER: Duration = Duration::from_secs(15);

/// How long a call another modem said was arriving holds the scan with nothing more said.
const ARRIVAL_LIMIT: Duration = Duration::from_secs(60);

/// How long after the gateway learns the radio moved another modem's word of a call is still
/// taken to be about the dial it left. Data2G says `PENDING` a second or more after the audio it
/// heard: at KK4ODA-1 on 2026-12-07, 6 of its 20 notices came 0.14 to 0.42 s after a scan's move
/// and were about the dial left, and those 1.7 s or more after a move were about the new one.
const NOTICE_LAG: Duration = Duration::from_secs(1);

/// The dial another modem's call was heard on (W26, W50): `moved`'s, the dial the radio left,
/// when the gateway learned of the move less than [`NOTICE_LAG`] before `now`; else `at_hz`.
fn heard_on(at_hz: Option<u64>, moved: Option<(u64, Instant)>, now: Instant) -> Option<u64> {
    match moved {
        Some((left, when)) if now.saturating_duration_since(when) < NOTICE_LAG => Some(left),
        _ => at_hz,
    }
}

/// The first modem's scan, held for the other modems' calls (W26, W50).
#[derive(Default)]
struct ScanHold {
    /// The other modem a call may be arriving on, and since when.
    arrival: Option<(usize, Instant)>,
    /// The dials the first modem scanned when the scan was stopped, to scan again at `again`.
    dials: Vec<u64>,
    /// When the scan starts again.
    again: Option<Instant>,
}

impl ScanHold {
    /// Stops the first modem's scan, the radio left where it is, keeping its dials; said once.
    fn stop(&mut self, modem: &mut Modem, why: &str, tell: &mut dyn FnMut(&str)) {
        self.again = None;
        if modem.scanning.is_empty() {
            return;
        }
        // the radio stays on the dial the other modem's call came in on: the dial it just left
        // when the word came soon after a move, and where it was when a move under way as the
        // scan was stopped took it on
        let heard = heard_on(modem.at_hz, modem.moved, Instant::now());
        match modem.stop_scan(true) {
            Ok(dials) => {
                let on = heard.map_or_else(String::new, |hz| {
                    format!(" on {} MHz", crate::rules::mhz(hz))
                });
                tell(&format!("the scan holds{on}: {why}"));
                self.dials = dials;
            }
            Err(e) => {
                tell(&format!("could not hold the scan: {e}"));
                return;
            }
        }
        let (Some(heard), Some(at)) = (heard, modem.at_hz) else {
            return;
        };
        if heard == at {
            return;
        }
        let tune = modem.host.tune(heard);
        match modem.ask(&tune) {
            Ok(_) => tell(&format!(
                "the radio goes back to {} MHz, where the call was heard: the scan had just moved it to {} MHz",
                crate::rules::mhz(heard),
                crate::rules::mhz(at)
            )),
            Err(e) => tell(&format!(
                "could not put the radio back on {} MHz, where the call was heard: {e}",
                crate::rules::mhz(heard)
            )),
        }
    }

    /// Scans again once its time has come.
    fn resume_due(&mut self, modem: &mut Modem, country: &str, tell: &mut dyn FnMut(&str)) {
        if self.again.is_none_or(|t| Instant::now() < t) {
            return;
        }
        self.again = None;
        let dials = std::mem::take(&mut self.dials);
        if dials.is_empty() {
            return;
        }
        match modem.start_scan(&dials, country) {
            Ok((dials, _)) => tell(&format!("scanning again: {} MHz", dials_in_mhz(&dials))),
            Err(e) => tell(&format!("could not scan again: {e}")),
        }
    }
}

/// A call answered on the modem at `address`, carried to its end (RP-3 §9).
fn carry_call(
    station: &mut Station,
    modem: &mut Modem,
    event: &Event,
    address: &str,
    monitor: &Monitor,
    tell: &mut dyn FnMut(&str),
) {
    let Event::Connected {
        remote, bandwidth, ..
    } = event
    else {
        return;
    };
    if station.settings.more_modems.is_empty() && address != "the local link" {
        tell(&format!("{remote} called"));
    } else {
        tell(&format!("{remote} called on {address}"));
    }
    if station.reload_credential() {
        tell("this session uses the gateway's renewed credential");
    }
    monitor.begin(remote);
    let heard = heard_on(modem.at_hz, modem.moved, Instant::now());
    monitor.carried_on(&modem.name, heard, *bandwidth);
    let over = carry(station, modem, event, monitor);
    if over.end == End::Completed {
        tell(&format!("the session with {remote} is over"));
    } else {
        tell(&format!("the session with {remote} ended: {}", over.said()));
    }
    monitor.end(&over);
}

/// How long a read from one of the gateway's other modems waits, between sessions: each is asked
/// in turn after the first, which waits longer.
const OTHER_WAIT: Duration = Duration::from_millis(20);
/// How long a read waits while a session is carried, as on the first modem.
const SESSION_WAIT: Duration = Duration::from_millis(250);

/// What one of the other modems said that the answering loop acts on.
enum Said {
    /// A call it answered (`connected`): carried. Boxed, since an event is large.
    Call(Box<Event>),
    /// A call to the gateway may be arriving (`true`), or that one came to nothing (RP-4 §5).
    Arriving(bool),
}

/// One of the gateway's other modems (W26).
struct Other {
    address: String,
    modem: Option<Modem>,
    /// When to try opening it again; `None` once it never will open as the gateway is set.
    retry: Option<Instant>,
    /// What was last said of why it is not open, so it is said once.
    said: Option<String>,
    busy: bool,
    /// The local link to the RadioPost app on this computer ([`crate::local_link`]): no radio, so
    /// a call on it leaves the scan alone, and it is named as the link, not by its port.
    local: bool,
}

impl Other {
    /// How the log names it.
    fn name(&self) -> &str {
        if self.local {
            "the local link"
        } else {
            &self.address
        }
    }
}

/// The gateway's other modems (W26): opened when they can be, read between sessions, and kept
/// from answering while a session runs on another.
struct Others(Vec<Other>);

impl Others {
    fn new(addresses: &[String]) -> Others {
        Others(
            addresses
                .iter()
                .map(|a| Other {
                    address: a.clone(),
                    modem: None,
                    retry: Some(Instant::now()),
                    said: None,
                    busy: false,
                    local: false,
                })
                .collect(),
        )
    }

    /// Adds the local link to the RadioPost app on this computer, starting it if it is not yet,
    /// and says where the app reaches it, or why there is none.
    fn add_local_link(&mut self, callsign: &str, tell: &mut dyn FnMut(&str)) {
        if !crate::local_link::offered() {
            return;
        }
        match crate::local_link::start(callsign) {
            Ok((gateway_at, app_at)) => {
                tell(&format!(
                    "the RadioPost app on this computer reaches {callsign} on the local link \
                     ({app_at}), with no radio"
                ));
                self.0.push(Other {
                    address: gateway_at,
                    modem: None,
                    retry: Some(Instant::now()),
                    said: None,
                    busy: false,
                    local: true,
                });
            }
            Err(e) => tell(&format!(
                "no local link to the RadioPost app on this computer: {e}"
            )),
        }
    }

    /// Opens those whose turn to try has come.
    fn open_due(&mut self, station: &Station, tell: &mut dyn FnMut(&str)) {
        for o in &mut self.0 {
            if o.modem.is_some() || o.retry.is_none_or(|r| Instant::now() < r) {
                continue;
            }
            let name = o.name().to_owned();
            match open(station, &o.address) {
                Ok(m) => {
                    let _ = m.conn.set_timeout(Some(OTHER_WAIT));
                    // the local link was said as it started; it has no radio to hold a scan for
                    if !o.local {
                        tell(&match &m.outside {
                            Some(why) => format!("{name}: {why}"),
                            None => format!("also listening on {name}"),
                        });
                    }
                    if !o.local && !m.caps.arriving && !station.settings.scan.is_empty() {
                        tell(&format!(
                            "{name} does not say when a call is arriving (RP-4 §5): the scan \
                             holds only once it has answered one"
                        ));
                    }
                    o.modem = Some(m);
                    o.said = None;
                }
                Err(Unopened::Never(e)) => {
                    tell(&format!("{name} will not be used: {e}"));
                    o.retry = None;
                }
                Err(Unopened::Later(e)) => {
                    if o.said.as_ref() != Some(&e) {
                        tell(&format!("waiting for {name}: {e}"));
                        o.said = Some(e);
                    }
                    o.retry = Some(Instant::now() + Duration::from_secs(5));
                }
            }
        }
    }

    /// Whether any says the channel is busy (RP-4 §5).
    fn busy(&self) -> bool {
        self.0.iter().any(|o| o.modem.is_some() && o.busy)
    }

    /// Reads each open one's events: the first call answered, or a call's arriving or its end,
    /// with its modem's place.
    fn next(&mut self, country: &str, tell: &mut dyn FnMut(&str)) -> Option<(usize, Said)> {
        for (i, o) in self.0.iter_mut().enumerate() {
            let name = o.name().to_owned();
            let Some(m) = o.modem.as_mut() else {
                continue;
            };
            loop {
                match m.next() {
                    Ok(Some(Event::Busy(b))) => o.busy = b,
                    Ok(Some(Event::Dial { id: None, dial_hz })) => {
                        m.dial_is(dial_hz);
                        if let Ok(Some(said)) = m.judge(dial_hz, country, false) {
                            tell(&format!("{name}: {said}"));
                        }
                    }
                    Ok(Some(
                        e @ Event::Connected {
                            direction: Direction::In,
                            ..
                        },
                    )) => {
                        return Some((i, Said::Call(Box::new(e))));
                    }
                    Ok(Some(Event::Arriving { on })) => return Some((i, Said::Arriving(on))),
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(e) => {
                        tell(&format!(
                            "the adapter of {name} went away ({e}); opening it again"
                        ));
                        o.modem = None;
                        o.busy = false;
                        o.retry = Some(Instant::now() + Duration::from_secs(5));
                        break;
                    }
                }
            }
        }
        None
    }

    /// Keeps all but `except` from answering.
    fn hold(&mut self, except: Option<usize>) {
        for (i, o) in self.0.iter_mut().enumerate() {
            if Some(i) != except
                && let Some(m) = o.modem.as_mut()
            {
                m.hold();
            }
        }
    }

    /// Lets all but `except` answer again.
    fn release(&mut self, except: Option<usize>, tell: &mut dyn FnMut(&str)) {
        for (i, o) in self.0.iter_mut().enumerate() {
            if Some(i) == except {
                continue;
            }
            let name = o.name().to_owned();
            if let Some(m) = o.modem.as_mut()
                && let Err(e) = m.release(&name, tell)
            {
                tell(&format!("the adapter of {name}: {e}"));
                o.modem = None;
                o.retry = Some(Instant::now() + Duration::from_secs(5));
            }
        }
    }

    /// Lets them all go, as the gateway stops.
    fn close(&mut self) {
        for o in &mut self.0 {
            if let Some(mut m) = o.modem.take() {
                m.hold();
                m.conn.close();
            }
        }
    }
}

/// The line that says where the gateway listens.
fn listening_line(settings: &Settings) -> String {
    let mut modems = vec![settings.modem.as_str()];
    modems.extend(settings.more_modems.iter().map(String::as_str));
    format!(
        "listening as {} on {}",
        settings.callsign,
        modems.join(" and ")
    )
}

/// Starts the first modem's scan when the gateway is set to scan (W50, RP-4 §4.2), and says so.
/// A modem that cannot scan, or a list naming a dial the gateway may not answer on (W40), leaves
/// the radio where it is, said once and shown.
fn scan_at_start(
    station: &mut Station,
    modem: &mut Modem,
    monitor: &Monitor,
    tell: &mut dyn FnMut(&str),
) {
    let dials = station.settings.scan.clone();
    modem.widths = crate::operator::last_record(&station.dir)
        .map(|record| scan_widths(&record))
        .unwrap_or_default();
    if let Some(note) = modem.widths_unheeded(&dials) {
        tell(&note);
    }
    if dials.is_empty() {
        monitor.set_scan(None);
        // set not to scan: the record's channels lose their `scan_s` (RP-5 §4.4)
        let store = station.store().lock();
        let scanned = !store.scan_dials.is_empty() || !store.scan_left.is_empty();
        drop(store);
        if scanned {
            keep_scan(station, (Vec::new(), None), None, tell);
        }
        return;
    }
    match modem.start_scan(&dials, &station.settings.country) {
        Ok((dials, scan_s)) => scanning(station, dials, scan_s, monitor, tell),
        Err(e) => {
            tell(&e);
            // the rules' word on each channel, whoever refused: the modem judges with the same
            // segments (Aether's rules check), and its refusal's words are its own
            let rules = dials
                .iter()
                .copied()
                .find(|&hz| crate::rules::verdict(hz, &station.settings.country).is_some());
            monitor.set_scan(Some(crate::monitor::Scanning {
                not: Some(e),
                rules,
                ..crate::monitor::Scanning::default()
            }));
        }
    }
}

/// Each dial's bandwidth from a record's channels (RP-5 §4.4), as the panel picks the dials to
/// scan: Aether's channels on single sideband, or any on single sideband when none is Aether's;
/// the widest where several share a dial.
fn scan_widths(record: &serde_json::Value) -> std::collections::HashMap<u64, u64> {
    let hf: Vec<&serde_json::Value> = record["channels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["mode"].as_str() != Some("FM"))
        .collect();
    let aether = hf.iter().any(|c| c["modem"].as_str() == Some("aether"));
    let mut widths = std::collections::HashMap::new();
    for c in hf {
        if aether && c["modem"].as_str() != Some("aether") {
            continue;
        }
        if let (Some(hz), Some(bw)) = (c["dial_hz"].as_u64(), c["bandwidth_hz"].as_u64()) {
            let w = widths.entry(hz).or_insert(bw);
            *w = (*w).max(bw);
        }
    }
    widths
}

/// The bandwidth a dial is scanned at: the widest of `runs` (the modem's) that fits in the
/// `channel` registered there, else the narrowest it runs.
fn width_in(runs: &[u64], channel: u64) -> u64 {
    runs.iter()
        .copied()
        .filter(|&b| b <= channel)
        .max()
        .or_else(|| runs.iter().copied().min())
        .unwrap_or(channel)
}

/// What a modem that answers no `check` leaves said of the dials (RP-4 §4.5): the gateway's own
/// judgement when the modem checks no rules (§8), or that they are checked when the scan starts.
fn unchecked(settings: &Settings, caps: &rpmi::wire::Caps, dials: &[u64]) -> Vec<String> {
    if !caps.regulatory && !settings.operator_checks_rules {
        // RP-4 §8: a modem with no rules leaves them to the gateway, which judges each dial
        return dials
            .iter()
            .filter(|&&hz| !crate::rules::may_answer_at(hz, &settings.country))
            .map(|&hz| {
                format!(
                    "{} MHz is outside the segments where an unattended station may answer \
                     in {} (its signal reaches 3 kHz above the dial): the gateway will not \
                     answer there.",
                    crate::rules::mhz(hz),
                    settings.country
                )
            })
            .collect();
    }
    if caps.regulatory {
        return not_checked_for(
            "this modem cannot be asked before the scan starts (Aether 0.3.0-beta.49 or \
             later can)",
        );
    }
    Vec::new()
}

/// The line said when the channels to scan could not be checked, and why.
fn not_checked_for(why: &str) -> Vec<String> {
    vec![format!(
        "The channels to scan were not checked: {why}. The modem checks them when the scan \
         starts."
    )]
}

/// What the first modem's rules say of the dials the gateway will scan, asked while its operator
/// saves them (RP-4 1.15.0 §4.5): a line for each dial they refuse, with where that band takes the
/// bandwidth and which other bandwidth would go there, or a line saying why the dials were not
/// checked. Empty when every dial is allowed. It warns and stops nothing: the settings are saved
/// as the operator typed them, and the scan is judged again when it starts (RP-4 §4.2).
#[must_use]
pub fn check_scan(settings: &Settings, dials: &[u64], record: &serde_json::Value) -> Vec<String> {
    if dials.is_empty() {
        return Vec::new();
    }

    let opened = adapter_for(&settings.modem).and_then(|at| {
        Connection::open(at).map_err(|e| format!("the modem at {at} does not answer ({e})"))
    });
    let conn = match opened {
        Ok(c) => c,
        Err(e) => return not_checked_for(&e),
    };
    if let Err(e) = conn.set_timeout(Some(Duration::from_millis(250))) {
        return not_checked_for(&e.to_string());
    }
    let mut modem = Modem {
        conn,
        host: Host::new(),
        name: String::new(),
        caps: rpmi::wire::Caps::default(),
        judges: false,
        outside: None,
        scanning: Vec::new(),
        at_hz: None,
        moved: None,
        stay_asked: None,
        widths: scan_widths(record),
    };
    let hello = modem
        .host
        .hello(concat!("radiopost-gateway ", env!("CARGO_PKG_VERSION")));
    let caps = match modem.ask(&hello) {
        Ok(Event::Hello { caps, .. }) => caps,
        Ok(_) => return not_checked_for("the modem did not say hello"),
        Err(e) => return not_checked_for(&e),
    };
    if !caps.check {
        return unchecked(settings, &caps, dials);
    }
    let runs: Vec<u64> = caps
        .bandwidths
        .iter()
        .filter_map(|&b| u64::try_from(b).ok())
        .collect();
    let mut said = Vec::new();
    for &hz in dials {
        let width = caps
            .scan_bandwidths
            .then(|| modem.widths.get(&hz).map(|&c| width_in(&runs, c)))
            .flatten();
        let asked = modem.host.check(hz, width);
        let (bandwidth, fits, text) = match modem.ask(&asked) {
            Ok(Event::Check { allowed: true, .. }) => continue,
            Ok(Event::Check {
                bandwidth,
                fits,
                text,
                ..
            }) => (bandwidth.or(width), fits, text),
            Ok(_) => continue,
            Err(e) => {
                said.push(format!(
                    "{} MHz was not checked: {e}.",
                    crate::rules::mhz(hz)
                ));
                continue;
            }
        };
        let mut line = refusal(hz, bandwidth, fits, text);
        // another bandwidth at the same dial, when the scan can run it there
        if caps.scan_bandwidths {
            for &other in runs.iter().filter(|&&b| Some(b) != bandwidth) {
                let asked = modem.host.check(hz, Some(other));
                if let Ok(Event::Check { allowed: true, .. }) = modem.ask(&asked) {
                    line = format!(
                        "{line} At {other} Hz this dial is allowed: register its channel at \
                         {other} Hz to scan it that way."
                    );
                    break;
                }
            }
        }
        said.push(line);
    }
    said
}

/// What the gateway says of a dial the modem's rules refuse at `bandwidth` (RP-4 §4.5): the
/// modem's reason, and the dials of the band that take that bandwidth, in whole hundreds of hertz.
fn refusal(
    hz: u64,
    bandwidth: Option<u64>,
    fits: Option<Vec<(u64, u64)>>,
    text: Option<String>,
) -> String {
    let at = bandwidth.map_or_else(String::new, |b| format!(" at {b} Hz"));
    let mhz = crate::rules::mhz;
    let why = text
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!(" ({t})"));
    let mut sentences = vec![format!(
        "{} MHz{at}: the modem's rules refuse it{why}.",
        mhz(hz)
    )];
    if let Some(fits) = fits {
        let ranges: Vec<String> = fits
            .iter()
            .map(|&(lo, hi)| {
                let (lo, hi) = (lo.div_ceil(100) * 100, hi / 100 * 100);
                format!("{} to {} MHz", mhz(lo), mhz(hi))
            })
            .collect();
        sentences.push(if ranges.is_empty() {
            format!("No dial of this band takes it{at}.")
        } else {
            format!(
                "On this band it{at} goes with the dial from {}.",
                ranges.join(" or from ")
            )
        });
    }
    sentences.join(" ")
}

/// The modem's scan as it now runs (RP-4 §4.2): said, shown, its `scan_s` kept, and the gateway
/// record updated when what it publishes changed (RP-5 §4.4, §6.4).
fn scanning(
    station: &mut Station,
    dials: Vec<u64>,
    scan_s: Option<u64>,
    monitor: &Monitor,
    tell: &mut dyn FnMut(&str),
) {
    tell(&format!(
        "scanning {} channels, {} MHz: a call must keep trying {} s to find the gateway",
        dials.len(),
        dials_in_mhz(&dials),
        scan_s.map_or_else(|| "?".to_owned(), |s| s.to_string())
    ));
    monitor.set_scan(Some(crate::monitor::Scanning {
        dials: dials.clone(),
        scan_s,
        at_hz: None,
        not: None,
        rules: None,
    }));
    keep_scan(station, (dials, scan_s), None, tell);
}

/// Keeps the scan the modem answered, and updates the gateway's record when it no longer says it
/// (RP-5 §4.4, §6.4), as its operator's enrollment on this computer lets it. The channels
/// it is set to scan and no longer listens on are left out of the record: dials the modem dropped,
/// or, with no scan (`dials` empty), all but the one the radio `stays` on.
fn keep_scan(
    station: &mut Station,
    (dials, scan_s): (Vec<u64>, Option<u64>),
    stays: Option<u64>,
    tell: &mut dyn FnMut(&str),
) {
    let set = &station.settings.scan;
    let left: Vec<u64> = if dials.is_empty() {
        stays.map_or_else(Vec::new, |at| {
            set.iter().copied().filter(|&hz| hz != at).collect()
        })
    } else {
        set.iter()
            .copied()
            .filter(|hz| !dials.contains(hz))
            .collect()
    };
    if let Err(e) = station.store().change(|s| {
        s.scan_dials = dials;
        s.scan_s = scan_s;
        s.scan_left = left;
    }) {
        tell(&format!("could not keep the scan: {e}"));
    }
    match crate::operator::register_again(&station.dir) {
        None => {}
        Some(Ok(said)) => {
            tell(&format!(
                "registration updated, since what it listens on changed: {said}"
            ));
            station.reload_credential();
        }
        Some(Err(e)) => tell(&format!(
            "register the gateway again: its record does not say where it listens now ({e})"
        )),
    }
}

/// A `scan` event (RP-4 §4.2): a dial dropped, or the scan ended. The gateway does not start an
/// ended scan again by itself: the operator moved the radio, or the modem cannot go on.
fn scan_changed(
    station: &mut Station,
    modem: &mut Modem,
    (dials, scan_s, why): (Vec<u64>, Option<u64>, Option<String>),
    monitor: &Monitor,
    tell: &mut dyn FnMut(&str),
) {
    if dials.is_empty() {
        modem.scanning.clear();
        let said = format!(
            "the scan ended: {}; the radio stays where it is",
            scan_ended(why.as_deref())
        );
        tell(&said);
        monitor.set_scan(Some(crate::monitor::Scanning {
            not: Some(said),
            ..crate::monitor::Scanning::default()
        }));
        // RP-5 §4.4: its record names only what it listens on now, the dial the radio stays on,
        // with no `scan_s`. The modem says the end before the dial it leaves the radio on (RP-4
        // §4.2), so the dial is asked, and the answering loop goes on meanwhile.
        if modem.caps.dial {
            let ask = modem.host.dial();
            modem.stay_asked = ask.get("id").cloned();
            if modem.conn.send(&ask).is_ok() {
                return;
            }
        }
        let at = modem.at_hz;
        stays_at(station, modem, at, tell);
        return;
    }
    modem.scanning.clone_from(&dials);
    scanning(station, dials, scan_s, monitor, tell);
}

/// A scan has ended and the radio stays at `at`, when the modem says: the gateway listens there
/// only, and registers again with that channel alone (RP-5 §4.4).
fn stays_at(station: &mut Station, modem: &mut Modem, at: Option<u64>, tell: &mut dyn FnMut(&str)) {
    modem.stay_asked = None;
    match at {
        Some(hz) => tell(&format!(
            "listening on {} MHz only, until the scan runs again",
            crate::rules::mhz(hz)
        )),
        None => tell("the modem has not said where the radio stays"),
    }
    keep_scan(station, (Vec::new(), None), at, tell);
}

/// Says whether the gateway answers: listening, or not where the radio is (W40).
fn answering(modem: &Modem, monitor: &Monitor, listening: &str, tell: &mut dyn FnMut(&str)) {
    if let Some(why) = &modem.outside {
        tell(why);
        monitor.set_state("outside", Some(why.clone()));
    } else {
        tell(listening);
        monitor.set_state("listening", None);
    }
}

/// What happens between sessions (RP-7 §2, §5): when `auto`, a call to a partner whose window is
/// open while this gateway is cut off; and a call the operator asked for.
fn calls_between_sessions(
    station: &mut Station,
    (modem, others): (&mut Modem, &mut Others),
    monitor: &Monitor,
    (caller, busy, auto): (&mut crate::forward::Caller, bool, bool),
    tell: &mut dyn FnMut(&str),
) {
    let due = if auto {
        station.due_call(caller, busy)
    } else {
        None
    };
    let asked = monitor.take_forward();
    let mut call = |partner: &str, records: bool, why: &str, tell: &mut dyn FnMut(&str)| {
        tell(&format!("calling {partner} {why}"));
        monitor.calling(partner);
        let dial = station.window_dial(partner, now());
        others.hold(None);
        let result = forward(station, modem, partner, monitor, (records, dial));
        others.release(None, tell);
        let through = result.is_ok();
        let over = match result {
            Ok((line, over)) => {
                tell(&line);
                if over.end != End::Completed {
                    tell(&format!("the call to {partner} ended: {}", over.said()));
                }
                over
            }
            Err(over) => {
                tell(&format!("the call to {partner} failed: {}", over.said()));
                over
            }
        };
        monitor.end(&over);
        if modem.outside.is_none() {
            monitor.set_state("listening", None);
        } else {
            monitor.set_state("outside", modem.outside.clone());
        }
        through
    };
    // in a partner's window while cut off, it calls by itself (RP-7 §5, §6.2)
    if let Some(due) = due {
        let why = if due.records {
            "in its window to forward the queue"
        } else {
            "in its window to collect the mail: it is cut off too, and a partner that reaches \
             the Internet opens a window within the hour"
        };
        let through = call(&due.partner, due.records, why, tell);
        caller.called(&due.partner, through);
    }
    // the operator asked for its queue to go to a partner
    if let Some(partner) = asked {
        call(&partner, true, "to forward the queue", tell);
    }
    // its post office's links: in every one of a partner's windows (RP-7 §4.5)
    if auto {
        let links = station.store.lock().office_links.clone();
        if let Some(due) = station.links.due(&links, now(), busy) {
            tell(&format!(
                "calling {} in its window, the link with {}",
                due.partner, due.domain
            ));
            monitor.calling(&due.partner);
            others.hold(None);
            let result = on_partners_dial(
                station,
                modem,
                (&due.partner, Some(due.dial_hz)),
                monitor,
                &mut |station, modem| link_here(station, modem, &due, monitor),
            );
            others.release(None, tell);
            // a session cut short owes the rest: the next try in the window finishes it
            let through = matches!(&result, Ok((_, over)) if matches!(over.end, End::Completed));
            let over = match result {
                Ok((line, over)) => {
                    tell(&line);
                    over
                }
                Err(over) => {
                    tell(&format!(
                        "the call to {} failed: {}",
                        due.partner,
                        over.said()
                    ));
                    over
                }
            };
            monitor.end(&over);
            if modem.outside.is_none() {
                monitor.set_state("listening", None);
            } else {
                monitor.set_state("outside", modem.outside.clone());
            }
            station.links.called(&due.domain, through);
        }
    }
}

/// The loop stopped as the operator asked.
#[allow(clippy::unnecessary_wraps, reason = "what `run` returns, in one place")]
fn stopped(monitor: &Monitor, tell: &mut dyn FnMut(&str)) -> Result<(), String> {
    tell("stopped answering");
    monitor.set_state("stopped", None);
    // the scan ended with the gateway's connection to its modem (RP-4 §1.1)
    monitor.set_scan(None);
    Ok(())
}

/// How long an `abort` waits for the adapter to say the call or the link is gone (RP-4 §4: at
/// once on every adapter RP-4 maps). Past it, the session is ended here.
const ABORT_PATIENCE: Duration = Duration::from_secs(10);

/// What ends a session the adapter never said had ended, after an abort.
const ABORT_UNANSWERED: &str =
    "the modem did not say the link had ended: the session is ended here";

/// The operator's word to end the session under way ([`Monitor::end_session`]), as a session's
/// loop heeds it: the modem is asked once for each word (`disconnect`, then `abort` if it follows),
/// nothing more of the engine's goes to the modem once a word is said, and the session ends when
/// the adapter says the link is gone, as a broken link does (RP-3 §7, §8): what was received in
/// part is kept and what was not receipted is offered again.
#[derive(Default)]
struct Ending(Option<(Stop, Instant)>);

impl Ending {
    /// Asks the modem to end `link` with `remote` as a word said since the last look says, and
    /// logs it.
    fn heed(
        &mut self,
        monitor: &Monitor,
        modem: &mut Modem,
        link: Option<&str>,
        remote: &str,
    ) -> io::Result<()> {
        let Some(how) = monitor.end_asked() else {
            return Ok(());
        };
        if self.0.is_some_and(|(was, _)| was >= how) {
            return Ok(());
        }
        if let Some(link) = link {
            let request = match how {
                Stop::Disconnect => modem.host.disconnect(link),
                Stop::Abort => modem.host.abort(Some(link)),
            };
            modem.conn.send(&request)?;
        }
        monitor.log(&match how {
            Stop::Disconnect => format!(
                "disconnecting from {remote}, as the operator asked: what the modem holds goes \
                 first"
            ),
            Stop::Abort => format!("aborting the session with {remote}, as the operator asked"),
        });
        self.0 = Some((how, Instant::now()));
        Ok(())
    }

    /// Whether nothing more of the engine's goes to the modem: a word has been said.
    fn holding(monitor: &Monitor) -> bool {
        monitor.end_asked().is_some()
    }

    /// Whether an abort has gone unanswered for [`ABORT_PATIENCE`].
    fn unanswered(&self) -> bool {
        matches!(self.0, Some((Stop::Abort, at)) if at.elapsed() >= ABORT_PATIENCE)
    }

    /// How the session ended, when it ended on the operator's word.
    fn word(&self) -> Option<Over> {
        match self.0 {
            None => None,
            Some((Stop::Disconnect, _)) => Some(Over::just(End::Disconnected)),
            Some((Stop::Abort, _)) => Some(Over::just(End::Aborted)),
        }
    }

    /// An abort the modem never answered: the session is ended here.
    fn abort_unanswered() -> Over {
        Over::with(End::Aborted, ABORT_UNANSWERED)
    }
}

/// What a session's link and engine said of how it ended, gathered as it runs: the [`End`] its
/// record keeps when the link ended on its own.
#[derive(Default)]
struct Course {
    /// The modem's `disconnected` for the session's link: its `reason` and text (RP-4 §5).
    link: Option<(String, Option<String>)>,
    /// This side's engine was over before the link ended: a caller's session was done.
    done: bool,
    /// The code this side refused the other with.
    refused: Option<ErrorCode>,
    /// The code of an `ERROR` that was the last thing the other station said: one about a single
    /// message lets the session go on (RP-3 §5.9).
    error: Option<ErrorCode>,
    /// A message arrived only in part.
    partial: bool,
    /// The first bytes the link delivered, [`OPENING`] at most: what the other station opened with.
    opening: Vec<u8>,
}

/// How many of the first bytes [`Course`] keeps to tell text from RadioPost's frames.
const OPENING: usize = 8;

/// Whether bytes a station opened with are typed text (printable ASCII, spaces, line ends), not a
/// RadioPost frame: a frame opens with its length's two bytes (RP-3 §2), and a length whose first
/// byte is printable is 8,192 bytes or more, past any `max_pdu` a station uses.
fn looks_like_text(opening: &[u8]) -> bool {
    opening.len() >= 2
        && opening
            .iter()
            .all(|&b| (0x20..0x7f).contains(&b) || matches!(b, b'\r' | b'\n' | b'\t'))
}

/// What a refusal of a caller that opened with text says: a chat program, or another mail
/// system's, called the gateway's callsign, and RadioPost could read none of it.
const SENT_TEXT: &str = "it sent text, not RadioPost (a chat or other mail program called)";

impl Course {
    /// One event from the modem, before the carrier has it: `over` is whether this side's engine is
    /// over now.
    fn heard(&mut self, event: &Event, link: Option<&str>, over: bool) {
        if let Event::Disconnected {
            link: l,
            reason,
            text,
        } = event
            && link == Some(l.as_str())
        {
            self.link = Some((reason.clone(), text.clone()));
            self.done = over;
        }
        if let Event::Received { link: l, data } = event
            && link == Some(l.as_str())
            && self.opening.len() < OPENING
        {
            let room = OPENING - self.opening.len();
            self.opening.extend(data.iter().take(room));
        }
    }

    /// What the engine said.
    fn said(&mut self, events: &[SessionEvent]) {
        for e in events {
            match e {
                SessionEvent::Refused(code) => self.refused = Some(*code),
                SessionEvent::Error { code, .. } => self.error = Some(*code),
                SessionEvent::Held(_) => self.partial = true,
                SessionEvent::End => {}
                // the session went on after it
                _ => self.error = None,
            }
        }
    }

    /// How a session whose link ended on its own ended: `notes` are the gateway's notes, when this
    /// side answered the call, and `placed` says this side called.
    fn end(&self, notes: &[Note], placed: bool) -> Over {
        let mut partial = self.partial;
        for note in notes {
            match note {
                Note::PostOffice(_) => return Over::just(End::PostOffice),
                Note::Refused(_) => return Over::just(End::Refused),
                Note::Upload { held, .. } if !held.is_empty() => partial = true,
                _ => {}
            }
        }
        if let Some(code) = self.refused {
            // a frame's length read from typed text is past any `max_pdu`, and may be `malformed`
            // once a PDU is read from it
            if matches!(code, ErrorCode::TooLarge | ErrorCode::Malformed)
                && looks_like_text(&self.opening)
            {
                return Over::with(End::Refused, SENT_TEXT);
            }
            return Over::with(End::Refused, code.name());
        }
        if let Some(code) = self.error {
            return Over::with(End::Error, code.name());
        }
        let Some((reason, text)) = &self.link else {
            return Over::just(End::LinkLost);
        };
        // the caller hangs up once its session is done (RP-3 §8)
        let done = if placed {
            self.done
        } else {
            reason == "remote"
        };
        if done && !partial {
            Over::just(End::Completed)
        } else if reason == "remote" || reason == "local" {
            Over::just(End::CutShort)
        } else {
            // the modem's own words say more than RP-4's reason: Aether's `link timeout`
            Over::with(
                End::LinkLost,
                text.clone()
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| reason.clone()),
            )
        }
    }
}

/// One session, from the link coming up until the caller hangs up, the link is quiet too long, the
/// operator ends it ([`Ending`]), or the gateway is asked to stop.
impl Station {
    /// The session engine for one call: its upstreams, partners and the applications it takes.
    fn engine(&mut self) -> Gateway {
        let country = self.settings.country.clone();
        let config = self.config();
        let at = config.time;
        let engine = Gateway::new(
            config,
            self.upstreams(at),
            Box::new(move |call| radiopost::thirdparty::may_hand(call, &country)),
        )
        .with_partner(self.partners(at))
        .with_office_links(self.office_links(at));
        match self.applications() {
            Some(taking) => engine.taking_applications(taking),
            None => engine,
        }
    }
}

fn carry(station: &mut Station, modem: &mut Modem, connected: &Event, monitor: &Monitor) -> Over {
    let mut carrier = Carrier::new(Answering(station.engine()));
    // each event is handed to the engine once: a quiet read hands it nothing
    let mut event = Some(connected.clone());
    // RP-3 §8: from the last bytes, stopped while the modem receives
    let mut silence = Silence::new();
    let remote = match connected {
        Event::Connected { remote, .. } => remote.clone(),
        _ => String::new(),
    };
    let mut ending = Ending::default();
    let mut course = Course::default();
    let hang_up = |carrier: &mut Carrier<Answering>, modem: &mut Modem| {
        if let Some(link) = carrier.link() {
            let bye = modem.host.disconnect(link);
            let _ = modem.conn.send(&bye);
        }
        carrier.engine_mut().link_lost()
    };
    let result = loop {
        if let Some(e) = event.take() {
            course.heard(&e, carrier.link(), carrier.engine().is_over());
            let (requests, events) = carrier.on_event(&mut modem.host, &e);
            course.said(&events);
            for e in &events {
                monitor.event(e);
            }
            monitor.account(carrier.engine().0.account());
            let requests = if Ending::holding(monitor) {
                Vec::new()
            } else {
                requests
            };
            if let Some(err) = requests.iter().find_map(|r| modem.conn.send(r).err()) {
                carrier.engine_mut().link_lost();
                break Some(Over::with(End::Modem, err.to_string()));
            }
        }
        if carrier.is_ended() {
            break ending.word();
        }
        if monitor.stopping() {
            hang_up(&mut carrier, modem);
            break Some(Over::just(End::Stopped));
        }
        if let Err(err) = ending.heed(monitor, modem, carrier.link(), &remote) {
            carrier.engine_mut().link_lost();
            break Some(Over::with(End::Modem, err.to_string()));
        }
        if ending.unanswered() {
            hang_up(&mut carrier, modem);
            break Some(Ending::abort_unanswered());
        }
        match modem.next() {
            Ok(Some(e)) => {
                silence.heard(&e);
                event = Some(e);
            }
            Ok(None) => {}
            Err(e) => {
                carrier.engine_mut().link_lost();
                break Some(Over::with(End::Modem, e.to_string()));
            }
        }
        if silence.over(QUIET) {
            // RP-3 §8: the station called asks the modem to disconnect
            hang_up(&mut carrier, modem);
            break Some(Over::just(End::Silent));
        }
    };
    let notes = carrier.engine_mut().0.take_notes();
    let over = result.unwrap_or_else(|| course.end(&notes, false));
    for note in &notes {
        match note {
            Note::PostOffice(code) => monitor.post_office_failed(*code),
            Note::Refused(entry) => monitor.refused(entry),
            _ => {}
        }
    }
    station.keep(notes);
    // the caller's post office: its documents kept, and asked whether it places copies here
    if let Some(domain) = carrier
        .engine()
        .0
        .account()
        .and_then(|a| a.rsplit_once('@'))
        .map(|(_, d)| d.to_lowercase())
    {
        let _ = station.store.change(|s| {
            if !s.learn.contains(&domain) {
                s.learn.push(domain);
            }
        });
    }
    over
}

/// What a forwarding session asks to come unasked: every forward item the partner holds for this
/// gateway, up to a megabyte each (RP-7 §2 `auto`, "as large as it can take").
pub const FORWARD_AUTO: u64 = 1 << 20;

/// How long a call to a partner may take to come up.
pub const CALL_WAIT: Duration = Duration::from_secs(180);

/// The client a cut-off gateway calls `partner` with (RP-7 §2): its own credential and key, the
/// records and messages its store holds for the partner, and the keys it checks placements with.
fn forwarding_client(
    station: &Station,
    partner: &str,
    (at, records): (u64, bool),
    own: &str,
) -> Result<Client, String> {
    let me = station.settings.callsign.clone();
    let (records, outbox, state, trust) = {
        let s = station.store.lock();
        // a call that only collects mail offers nothing (RP-7 §6.2)
        let (records, outbox) = if records {
            crate::forward::outbox(&s, &me, partner)
        } else {
            (Vec::new(), Vec::new())
        };
        let state = s.partners.get(partner).cloned().unwrap_or_default();
        let trust = s.trust(&station.settings.blocked, station.settings.only.as_deref());
        (records, outbox, state, trust)
    };
    let cfg = ClientConfig {
        credential: station.account.credential.clone(),
        device: station.account.key.clone(),
        called: partner.to_owned(),
        time: at,
        nonce: random(),
        outbox,
        cursor: state.cursor,
        auto: FORWARD_AUTO,
        partials: Vec::new(),
        caps: Caps {
            compression: vec![0, 1],
            max_pdu: 4096,
            renew: false,
        },
        credential_cached: state.holds.iter().any(|h| h == own),
        piece: 960,
        station: None,
    };
    let everything = Box::new(|entries: &[WaitingEntry]| entries.iter().map(|e| e.id).collect());
    Ok(Client::new(cfg, everything)
        .map_err(|e| format!("cannot start a forwarding session: {e}"))?
        .forwarding(Forwarding { records, trust }))
}

/// The call to `partner` placed, on the modem and dial the sessions list keeps (the link's
/// bandwidth once it comes up): the `connected` event.
fn call_up(modem: &mut Modem, partner: &str, monitor: &Monitor) -> Result<Event, Over> {
    monitor.carried_on(&modem.name, modem.at_hz, None);
    let connected = place_call(modem, partner, monitor)?;
    if let Event::Connected { bandwidth, .. } = &connected {
        monitor.carried_on(&modem.name, modem.at_hz, *bandwidth);
    }
    Ok(connected)
}

/// Calls `partner` on `modem`: its `connected`, once the link is up. The operator's word to end
/// the session (either one) stops the call: the modem's `abort` ends it, with `failed` `aborted`.
/// A link that came up as the word was said is handed on, and the session's loop ends it at once.
fn place_call(modem: &mut Modem, partner: &str, monitor: &Monitor) -> Result<Event, Over> {
    let connect = modem.host.connect(partner, None, None);
    let id = connect.get("id").cloned();
    modem
        .ask(&connect)
        .map_err(|e| Over::with(End::CallFailed, e))?;
    let since = Instant::now();
    // when the operator's word went to the modem as `abort`
    let mut aborted: Option<Instant> = None;
    loop {
        if monitor.stopping() {
            return Err(Over::just(End::Stopped));
        }
        if aborted.is_none() && monitor.end_asked().is_some() {
            let abort = modem.host.abort(None);
            modem
                .conn
                .send(&abort)
                .map_err(|e| Over::with(End::Modem, e.to_string()))?;
            monitor.log(&format!(
                "stopping the call to {partner}, as the operator asked"
            ));
            aborted = Some(Instant::now());
        }
        if aborted.is_some_and(|at| at.elapsed() >= ABORT_PATIENCE) {
            return Err(Over::just(End::CallStopped));
        }
        if since.elapsed() > CALL_WAIT {
            return Err(Over::with(
                End::NoAnswer,
                format!("no link to {partner} in {} seconds", CALL_WAIT.as_secs()),
            ));
        }
        match modem
            .next()
            .map_err(|e| Over::with(End::Modem, e.to_string()))?
        {
            Some(e @ Event::Connected { id: Some(_), .. }) if e_id(&e) == id => return Ok(e),
            Some(Event::Failed { id: i, .. }) if i == id && aborted.is_some() => {
                return Err(Over::just(End::CallStopped));
            }
            Some(Event::Failed {
                id: i, code, text, ..
            }) if i == id => {
                let why = format!(
                    "{code}{}",
                    text.map(|t| format!(" ({t})")).unwrap_or_default()
                );
                // RP-4 §5: `timeout` is a call nobody answered
                let end = if code == "timeout" {
                    End::NoAnswer
                } else {
                    End::CallFailed
                };
                return Err(Over::with(end, why));
            }
            _ => {}
        }
    }
}

/// The client's configuration for a post office link session (RP-7 §4.5): no cursor, the
/// credential sent whole, the forwarding session's caps.
fn link_config(
    station: &Station,
    partner: &str,
    at: u64,
    outbox: Vec<radiopost::session::Outgoing>,
) -> ClientConfig {
    ClientConfig {
        credential: station.account.credential.clone(),
        device: station.account.key.clone(),
        called: partner.to_owned(),
        time: at,
        nonce: random(),
        outbox,
        cursor: 0,
        auto: FORWARD_AUTO,
        partials: Vec::new(),
        caps: Caps {
            compression: vec![0, 1],
            max_pdu: 4096,
            renew: false,
        },
        credential_cached: false,
        piece: 960,
        station: None,
    }
}

/// A call carried once the radio is on a partner's dial: a line for the log and how it ended.
type OnDial<'a> = dyn FnMut(&mut Station, &mut Modem) -> Result<(String, Over), Over> + 'a;

/// Calls the partner of its post office's link to `due.domain` and carries the post office link
/// (RP-7 §4.5): the `relay` items its post office placed go out with their records, the other
/// post office's mail for this one comes in and goes into its own post office (RP-5 §5.10), and
/// keys kept by fingerprint from `WELCOME` go there too. The items the partner took go back as
/// `POST /copies/relayed`.
///
/// # Errors
///
/// The link is gone, its own post office cannot be reached, the call failed or did not come up,
/// the modem's adapter failed, or the operator ended the session or stopped the gateway.
fn link_here(
    station: &mut Station,
    modem: &mut Modem,
    due: &crate::office_link::LinkDue,
    monitor: &Monitor,
) -> Result<(String, Over), Over> {
    use crate::office_link::{
        hand_back, link_outgoing, post_relayed, proof_json, relays_for, taken_relays,
    };
    let at = now();
    let domain = due.domain.clone();
    let partner = due.partner.as_str();
    let link = station
        .store
        .lock()
        .office_links
        .get(&domain)
        .cloned()
        .ok_or_else(|| Over::with(End::CallFailed, format!("no radio link to {domain}")))?;
    let (url, account) = station.own_office().ok_or_else(|| {
        Over::with(
            End::CallFailed,
            "its own post office cannot be reached".to_owned(),
        )
    })?;
    let office = || upstream::Http::new(&url, account.clone(), Arc::new(Mutex::new(None)));
    let relays = relays_for(&station.store, &domain);
    let (records, outbox) = link_outgoing(&relays);
    let held = link.partner_keys();
    let trust =
        radiopost::forwarding::trust_with(&radiopost::credential::Trust::default(), &domain, &held);
    let mut delivering = office();
    let deliver_to = domain.clone();
    let deliver: radiopost::session::client::Deliver =
        Box::new(move |checked, message, air, keys| {
            let id = message.content_id().text();
            let (results, _) = post_relayed(
                &mut delivering,
                &deliver_to,
                keys,
                &[(proof_json(checked), air.to_vec())],
            )?;
            results
                .get(&id)
                .copied()
                .unwrap_or(Err(ErrorCode::Internal))
        });
    let cfg = link_config(station, partner, at, outbox);
    let everything = Box::new(|entries: &[WaitingEntry]| entries.iter().map(|e| e.id).collect());
    let client = Client::new(cfg, everything)
        .map_err(|e| Over::with(End::CallFailed, format!("cannot start a link session: {e}")))?
        .office_link(
            Forwarding { records, trust },
            radiopost::session::client::OfficeLink {
                partner_domain: domain.clone(),
                typed: link.fingerprints.clone(),
                offer: link.own_keys(),
                keys_held: !held.is_empty(),
                domains: link.domains.clone(),
                deliver,
            },
        );
    let connected = call_up(modem, partner, monitor)?;
    let (mut kept, mut taken, mut sent, mut came) = (Vec::new(), Vec::new(), Vec::new(), 0usize);
    let result = carry_client(
        modem,
        partner,
        monitor,
        (client, connected),
        &mut |events| {
            for e in events {
                match e {
                    SessionEvent::LinkKeys { kept: k, .. } => kept.extend_from_slice(k),
                    SessionEvent::Records(r) => taken.extend_from_slice(r),
                    SessionEvent::Delivered(id) => sent.push(id.text()),
                    SessionEvent::Relayed { .. } => came += 1,
                    _ => {}
                }
            }
        },
    );
    // the keys its operator typed a fingerprint for, kept at its post office
    if !kept.is_empty()
        && let Err(code) = post_relayed(&mut office(), &domain, &kept, &[])
    {
        monitor.log(&format!(
            "could not hand {domain}'s keys to its post office: {code}"
        ));
    }
    let handed = taken_relays(&relays, &taken, &sent);
    if let Err(code) = hand_back(&mut office(), &station.store, &handed) {
        monitor.log(&format!(
            "could not tell its post office what {partner} took: {code}"
        ));
    }
    let said = format!(
        "link with {domain} through {partner}: {} message{} passed on, {came} received",
        sent.len(),
        if sent.len() == 1 { "" } else { "s" },
    );
    match result {
        Ok(over) if over.end == End::Completed => {
            Ok((said.clone(), Over::with(End::Completed, said)))
        }
        Ok(over) => Ok((format!("{said}; then {}", over.said()), over)),
        Err(over) => Err(over),
    }
}

/// Calls the partner `partner` on `modem` and carries a forwarding session (RP-7 §2): the
/// gateway's queue out, the forward items its partner holds for it in, each event kept in the
/// store as it comes. Returns what it came to, and how the link ended once it came up.
///
/// # Errors
///
/// The call failed or did not come up, the modem's adapter failed, or the operator ended the
/// session or stopped the gateway.
fn forward(
    station: &mut Station,
    modem: &mut Modem,
    partner: &str,
    monitor: &Monitor,
    (records, dial): (bool, Option<u64>),
) -> Result<(String, Over), Over> {
    on_partners_dial(
        station,
        modem,
        (partner, dial),
        monitor,
        &mut |station, modem| forward_here(station, modem, partner, monitor, records),
    )
}

/// Runs `call` with the radio on `partner`'s channel `dial` (a scan stopped, or the radio tuned
/// there), and puts the radio back after: the scan started again, or tuned back.
///
/// # Errors
///
/// The modem's adapter failed, or what `call` answers.
fn on_partners_dial(
    station: &mut Station,
    modem: &mut Modem,
    (partner, dial): (&str, Option<u64>),
    monitor: &Monitor,
    call: &mut OnDial<'_>,
) -> Result<(String, Over), Over> {
    let modem_failed = |e: String| Over::with(End::Modem, e);
    // a scan stops for the call and starts again after it, in place of tuning back (W50)
    let scanned = if dial.is_some() {
        modem.stop_scan(false).map_err(modem_failed)?
    } else {
        Vec::new()
    };
    // in the partner's window the radio goes to its channel, and back after (RP-4 §4.1)
    let back = match dial {
        Some(hz) if modem.caps.dial => {
            let back = modem.tune_away(hz).map_err(modem_failed)?;
            if back.is_some() {
                monitor.log(&format!(
                    "tuned the radio to {} MHz, {partner}'s channel",
                    crate::rules::mhz(hz)
                ));
            }
            back
        }
        Some(hz) => {
            monitor.log(&format!(
                "calling on the radio's own dial: this modem cannot tune it to {partner}'s \
                 channel, {} MHz",
                crate::rules::mhz(hz)
            ));
            None
        }
        None => None,
    };
    let result = call(station, modem);
    if !scanned.is_empty() {
        let country = station.settings.country.clone();
        match modem.start_scan(&scanned, &country) {
            Ok((dials, _)) => monitor.log(&format!("scanning again: {} MHz", dials_in_mhz(&dials))),
            Err(e) => monitor.log(&format!("could not scan again after the call: {e}")),
        }
    } else if let Some(was) = back {
        match modem.tune_back(was) {
            Ok(()) => monitor.log(&format!(
                "tuned the radio back to {} MHz",
                crate::rules::mhz(was)
            )),
            Err(e) => monitor.log(&format!(
                "could not tune the radio back to {} MHz: {e}",
                crate::rules::mhz(was)
            )),
        }
    }
    result
}

/// [`forward`] with the radio where the call goes.
fn forward_here(
    station: &mut Station,
    modem: &mut Modem,
    partner: &str,
    monitor: &Monitor,
    records: bool,
) -> Result<(String, Over), Over> {
    let at = now();
    let own = radiopost::cbor::hex(&radiopost::credential::hash(&station.account.credential));
    let client = forwarding_client(station, partner, (at, records), &own)
        .map_err(|e| Over::with(End::CallFailed, e))?;
    let connected = call_up(modem, partner, monitor)?;
    let mut outcome = Outcome::default();
    let store = station.store.clone();
    let result = carry_client(
        modem,
        partner,
        monitor,
        (client, connected),
        &mut |events| {
            let _ = store.change(|s| {
                for e in events {
                    outcome.apply(s, partner, e, at);
                }
            });
        },
    );
    let summary = match &result {
        Ok(over) if over.end == End::Completed => outcome.summary(partner),
        Ok(over) | Err(over) => format!("{}; then {}", outcome.summary(partner), over.said()),
    };
    let _ = station.store.change(|s| {
        let p = s.partners.entry(partner.to_owned()).or_default();
        p.called = at;
        p.said.clone_from(&summary);
        // a partner that welcomed this gateway keeps its credential (RP-3 §5.1)
        if outcome.online.is_some() && !p.holds.contains(&own) {
            p.holds.push(own.clone());
        }
    });
    for line in &outcome.problems {
        monitor.log(line);
    }
    result.map(|over| match over.end {
        End::Completed => (summary.clone(), Over::with(End::Completed, summary)),
        _ => (summary, over),
    })
}

/// Carries `client`'s session on the link that `connected` brought up with `partner`, handing
/// `heard` each batch of the session's events as they come. Returns how the link ended.
///
/// # Errors
///
/// The modem's adapter failed, the link went silent, or the operator ended the session or stopped
/// the gateway.
fn carry_client(
    modem: &mut Modem,
    partner: &str,
    monitor: &Monitor,
    (client, connected): (Client, Event),
    heard: &mut dyn FnMut(&[SessionEvent]),
) -> Result<Over, Over> {
    monitor.linked();
    let mut carrier = Carrier::new(Calling(client));
    let mut event = Some(connected);
    // RP-3 §8: from the last bytes, stopped while the modem receives
    let mut silence = Silence::new();
    let mut ending = Ending::default();
    let mut course = Course::default();
    loop {
        if let Some(e) = event.take() {
            course.heard(&e, carrier.link(), carrier.engine().is_over());
            let (requests, events) = carrier.on_event(&mut modem.host, &e);
            course.said(&events);
            heard(&events);
            for e in &events {
                monitor.event(e);
            }
            let requests = if Ending::holding(monitor) {
                Vec::new()
            } else {
                requests
            };
            if let Some(err) = requests.iter().find_map(|r| modem.conn.send(r).err()) {
                carrier.engine_mut().link_lost();
                break Err(Over::with(End::Modem, err.to_string()));
            }
        }
        if carrier.is_ended() {
            break ending.word().map_or_else(|| Ok(course.end(&[], true)), Err);
        }
        if monitor.stopping() {
            if let Some(link) = carrier.link() {
                let bye = modem.host.disconnect(link);
                let _ = modem.conn.send(&bye);
            }
            carrier.engine_mut().link_lost();
            break Err(Over::just(End::Stopped));
        }
        if let Err(err) = ending.heed(monitor, modem, carrier.link(), partner) {
            carrier.engine_mut().link_lost();
            break Err(Over::with(End::Modem, err.to_string()));
        }
        if ending.unanswered() {
            if let Some(link) = carrier.link() {
                let bye = modem.host.disconnect(link);
                let _ = modem.conn.send(&bye);
            }
            carrier.engine_mut().link_lost();
            break Err(Ending::abort_unanswered());
        }
        match modem.next() {
            Ok(Some(e)) => {
                silence.heard(&e);
                event = Some(e);
            }
            Ok(None) => {}
            Err(e) => {
                carrier.engine_mut().link_lost();
                break Err(Over::with(End::Modem, e.to_string()));
            }
        }
        if silence.over(QUIET) {
            if let Some(link) = carrier.link() {
                let bye = modem.host.disconnect(link);
                let _ = modem.conn.send(&bye);
            }
            carrier.engine_mut().link_lost();
            break Err(Over::just(End::Silent));
        }
    }
}

/// A `connected` event's `id`, when it has one.
fn e_id(e: &Event) -> Option<serde_json::Value> {
    match e {
        Event::Connected { id, .. } => id.clone(),
        _ => None,
    }
}

/// Opens the gateway's modem, calls `partner` once and forwards its queue (RP-7 §2), saying what
/// happens on `say`: the command line's `forward`, for a gateway that is not answering.
///
/// # Errors
///
/// The gateway is not set up, its modem cannot be opened, or the call or the session failed.
pub fn forward_once(dir: &Path, partner: &str, say: &mut dyn FnMut(&str)) -> Result<(), String> {
    let mut station = Station::load(dir)?;
    let monitor = Monitor::new();
    let address = station.settings.modem.clone();
    let mut modem = match open(&station, &address) {
        Ok(m) => m,
        Err(Unopened::Later(e) | Unopened::Never(e)) => return Err(e),
    };
    say(&format!("calling {partner} to forward the queue"));
    let dial = station.window_dial(partner, now());
    let result = forward(&mut station, &mut modem, partner, &monitor, (true, dial));
    for (_, line) in monitor.log_since(0).0 {
        say(&line);
    }
    let off = modem.host.listen(false);
    let _ = modem.conn.send(&off);
    modem.conn.close();
    let (line, over) = result.map_err(|over| over.said())?;
    say(&line);
    if over.end != End::Completed {
        say(&format!("the call to {partner} ended: {}", over.said()));
    }
    Ok(())
}

#[cfg(test)]
mod course {
    use super::*;

    /// Each scanned dial's bandwidth is its Aether channel's, the widest where two share it;
    /// another modem's channel counts only where no channel is Aether's (the panel's scan list).
    #[test]
    fn a_scanned_dials_bandwidth_is_its_channels() {
        let record = serde_json::json!({"channels": [
            {"dial_hz": 7_099_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 500},
            {"dial_hz": 7_099_000, "mode": "USB", "modem": "mercury", "bandwidth_hz": 2300},
            {"dial_hz": 3_590_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 500},
            {"dial_hz": 3_590_000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2750},
            {"dial_hz": 145_530_000, "mode": "FM", "modem": "aether", "bandwidth_hz": 12_500},
        ]});
        let widths = scan_widths(&record);
        assert_eq!(widths.get(&7_099_000), Some(&500));
        assert_eq!(widths.get(&3_590_000), Some(&2750));
        assert_eq!(widths.get(&145_530_000), None);
        let mercury = serde_json::json!({"channels": [
            {"dial_hz": 7_099_000, "mode": "USB", "modem": "mercury", "bandwidth_hz": 2300},
        ]});
        assert_eq!(scan_widths(&mercury).get(&7_099_000), Some(&2300));
    }

    fn gone(reason: &str, text: Option<&str>) -> Event {
        Event::Disconnected {
            link: "c1".into(),
            reason: reason.into(),
            text: text.map(str::to_owned),
        }
    }

    fn ended(event: &Event, done: bool) -> Course {
        let mut c = Course::default();
        c.heard(event, Some("c1"), done);
        c
    }

    fn word(over: &Over) -> &'static str {
        over.end.word()
    }

    /// A caller that hangs up has done its session (RP-3 §8), unless a message of its arrived in
    /// part; the modem's timeout or failure is a lost link, with its reason.
    #[test]
    fn an_answered_session_ends_as_its_link_says() {
        let c = ended(&gone("remote", None), false);
        assert_eq!(word(&c.end(&[], false)), "completed");
        let part = Note::Upload {
            address: "ana@radiopost.org".into(),
            id: ContentId::of(b"m"),
            held: vec![1, 2, 3],
            total: 10,
        };
        assert_eq!(word(&c.end(&[part], false)), "cut-short");
        let whole = Note::Upload {
            address: "ana@radiopost.org".into(),
            id: ContentId::of(b"m"),
            held: Vec::new(),
            total: 0,
        };
        assert_eq!(word(&c.end(&[whole], false)), "completed");
        let lost = ended(&gone("timeout", Some("link timeout")), false).end(&[], false);
        assert_eq!(lost, Over::with(End::LinkLost, "link timeout"));
        let failed = ended(&gone("failure", None), false).end(&[], false);
        assert_eq!(failed, Over::with(End::LinkLost, "failure"));
        // another link's end is not this session's
        let mut other = Course::default();
        other.heard(&gone("remote", None), Some("c2"), false);
        assert_eq!(word(&other.end(&[], false)), "link-lost");
    }

    /// What the session refused, or was told, comes before how the link ended.
    #[test]
    fn a_refusal_or_an_error_says_more_than_the_link() {
        let mut c = ended(&gone("remote", None), false);
        assert_eq!(
            word(&c.end(&[Note::PostOffice(ErrorCode::PostOfficeUnreachable)], false)),
            "post-office"
        );
        assert_eq!(
            word(&c.end(&[Note::Refused("WD5EMA".into())], false)),
            "refused"
        );
        c.said(&[SessionEvent::Error {
            code: ErrorCode::CredentialInvalid,
            text: None,
        }]);
        assert_eq!(
            c.end(&[], false),
            Over::with(End::Error, "credential-invalid")
        );
        // one about a single message, and the session went on
        c.said(&[SessionEvent::Delivered(ContentId::of(b"m"))]);
        assert_eq!(word(&c.end(&[], false)), "completed");
        c.said(&[SessionEvent::Error {
            code: ErrorCode::CredentialInvalid,
            text: None,
        }]);
        c.said(&[SessionEvent::Refused(ErrorCode::Malformed)]);
        assert_eq!(c.end(&[], false), Over::with(End::Refused, "malformed"));
    }

    /// A caller that opened with typed text (KE4QCM's chat to KK4ODA-1, 2026-12-20) is refused
    /// for that, not for a frame too large: the text's first two bytes read as a length.
    #[test]
    fn a_caller_that_sent_text_is_said_to_have() {
        let text = Event::Received {
            link: "c1".into(),
            data: b"Hi Facundo, test...\n".to_vec(),
        };
        let mut c = Course::default();
        c.heard(&text, Some("c1"), false);
        c.said(&[SessionEvent::Refused(ErrorCode::TooLarge)]);
        c.heard(&gone("timeout", Some("link timeout")), Some("c1"), true);
        assert_eq!(c.end(&[], false), Over::with(End::Refused, SENT_TEXT));
        assert_eq!(
            c.end(&[], false).said(),
            "the caller was refused: it sent text, not RadioPost (a chat or other mail program called)"
        );
        // a frame too large is still that
        let mut f = Course::default();
        f.heard(
            &Event::Received {
                link: "c1".into(),
                data: vec![0x40, 0x00, 0xa1, 0x01],
            },
            Some("c1"),
            false,
        );
        f.said(&[SessionEvent::Refused(ErrorCode::TooLarge)]);
        assert_eq!(f.end(&[], false), Over::with(End::Refused, "too-large"));
        // another link's bytes are not this session's
        let mut o = Course::default();
        o.heard(&text, Some("c2"), false);
        o.said(&[SessionEvent::Refused(ErrorCode::TooLarge)]);
        assert_eq!(o.end(&[], false), Over::with(End::Refused, "too-large"));
    }

    /// A call this gateway placed is done when its own engine was over as the link ended.
    #[test]
    fn a_placed_call_is_done_when_its_engine_was() {
        assert_eq!(
            word(&ended(&gone("local", None), true).end(&[], true)),
            "completed"
        );
        assert_eq!(
            word(&ended(&gone("remote", None), false).end(&[], true)),
            "cut-short"
        );
        let mut c = ended(&gone("local", None), true);
        c.said(&[SessionEvent::Held(radiopost::session::Partial {
            id: ContentId::of(b"m"),
            held: vec![1],
            total: 4,
            serial: None,
        })]);
        assert_eq!(word(&c.end(&[], true)), "cut-short");
        assert_eq!(
            ended(&gone("timeout", None), false).end(&[], true),
            Over::with(End::LinkLost, "timeout")
        );
    }
}

#[cfg(test)]
mod scan_hold {
    use super::*;

    /// Word of a call soon after a move is about the dial left; later, about where the radio is.
    #[test]
    fn a_call_is_heard_on_the_dial_left_when_word_of_it_follows_a_move() {
        let moved_at = Instant::now();
        let later = |ms: u64| moved_at + Duration::from_millis(ms);
        let moved = Some((3_590_000, moved_at));
        assert_eq!(heard_on(Some(7_101_000), None, later(200)), Some(7_101_000));
        for ms in [0, 140, 420, 999] {
            assert_eq!(
                heard_on(Some(7_101_000), moved, later(ms)),
                Some(3_590_000),
                "{ms} ms"
            );
        }
        for ms in [1_000, 1_700, 60_000] {
            assert_eq!(
                heard_on(Some(7_101_000), moved, later(ms)),
                Some(7_101_000),
                "{ms} ms"
            );
        }
        assert_eq!(heard_on(None, None, later(0)), None);
    }
}
