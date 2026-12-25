// SPDX-License-Identifier: MIT OR Apache-2.0
//! Station mode (design 10): the gateway's own post office, run in this process from
//! `post-office/` in the gateway's folder, for a station with no Internet.
//!
//! The post office serves its API on the station's network so users can enroll and apply. The
//! gateway signs the post office's base URL, as RP-5 §1 asks, but sends its own requests to the
//! loopback port ([`radiopost_api::reach`]), so the station needs no hosts line.

use std::collections::{BTreeMap, HashMap};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use radiopost_postoffice::documents::Info;
use radiopost_postoffice::serve::{self, Files, Running};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::station::{self, Settings};

/// The post office's folder inside the gateway's.
pub const FOLDER: &str = "post-office";
/// The API's path under the station's address (RP-5 §1).
pub const API_PATH: &str = "/rp/v1";
/// The API's port unless the operator sets another.
pub const API_PORT: u16 = 8770;

/// Station mode's settings in `gateway.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationSettings {
    /// Where the post office's API listens on the station's network; 0 takes any free port (the
    /// tests: the base URL still names the port users are told).
    #[serde(default = "api_port")]
    pub api_port: u16,
}

fn api_port() -> u16 {
    API_PORT
}

/// The post offices running in this process, by gateway folder, with where their API listens.
type Started = Mutex<HashMap<PathBuf, (Arc<Running>, SocketAddr)>>;

fn running_ones() -> &'static Started {
    static RUNNING: OnceLock<Started> = OnceLock::new();
    RUNNING.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key_of(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// The station's post office, when the gateway in `dir` runs one and it has started.
#[must_use]
pub fn running(dir: &Path) -> Option<Arc<Running>> {
    running_ones()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key_of(dir))
        .map(|(r, _)| r.clone())
}

/// Where the station's post office's API listens, once started.
#[must_use]
pub fn listening(dir: &Path) -> Option<SocketAddr> {
    running_ones()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key_of(dir))
        .map(|(_, a)| *a)
}

/// Starts the post office of the gateway in `dir` when it is in station mode, once per process:
/// its API on every interface at its port, its operator's port on loopback, and this process's
/// requests to its base URL sent to the loopback port. `None` when not in station mode.
///
/// # Errors
///
/// The post office's files cannot be read, or its port cannot be taken.
pub fn start(dir: &Path) -> Result<Option<Arc<Running>>, String> {
    if !dir.join("gateway.json").exists() {
        return Ok(None);
    }
    let settings = Settings::load(dir)?;
    let Some(station) = settings.station else {
        return Ok(None);
    };
    let mut all = running_ones()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some((r, _)) = all.get(&key_of(dir)) {
        return Ok(Some(r.clone()));
    }
    let po = Arc::new(Running::load(&dir.join(FOLDER), serve::system_draw())?);
    let listener = TcpListener::bind(("0.0.0.0", station.api_port)).map_err(|e| {
        format!(
            "the post office's port {}: {e} (is another program using it?)",
            station.api_port
        )
    })?;
    let (api_at, _) = serve::serve_on(po.clone(), listener, "127.0.0.1:0")?;
    let at: SocketAddr = api_at
        .parse()
        .map_err(|_| format!("the post office listens at {api_at}"))?;
    let base = po.office().config.base_url.clone();
    radiopost_api::reach(&base, &format!("http://127.0.0.1:{}{API_PATH}", at.port()));
    all.insert(key_of(dir), (po.clone(), at));
    drop(all);
    announce(dir, &po, &base);
    open_to_network();
    backups_hourly(dir);
    Ok(Some(po))
}

type Announced = Mutex<HashMap<PathBuf, radiopost_api::near::Announcement>>;

fn announced() -> &'static Announced {
    static ANNOUNCED: OnceLock<Announced> = OnceLock::new();
    ANNOUNCED.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A station near me (design 10 §9): a station whose name is a `.local` one answers for it by
/// multicast DNS and announces its post office, with its domain and key's fingerprint, for as
/// long as the program runs. One that cannot is said in the log and stops nothing: its users
/// reach it by its name in their hosts files.
fn announce(dir: &Path, po: &Running, base: &str) {
    if radiopost_api::near::local_host(base).is_none() {
        return;
    }
    let office = po.office();
    let fingerprint = radiopost::crypto::fingerprint(&office.config.key.verifying_key().to_bytes());
    let domain = office.config.domains.first().cloned().unwrap_or_default();
    match radiopost_api::near::Announcement::start(base, &domain, &fingerprint) {
        Ok(a) => {
            radiopost::logfile::line(&format!(
                "station: announced on the local network as {base}"
            ));
            announced()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key_of(dir), a);
        }
        Err(e) => radiopost::logfile::line(&format!("station: not announced on the network: {e}")),
    }
}

/// The local link on the station's Wi-Fi (design 10 §11): the laptops on its network reach the
/// gateway with no radio. Said once in the log; a link that cannot open stops nothing.
fn open_to_network() {
    static SAID: std::sync::Once = std::sync::Once::new();
    if !crate::local_link::offered() {
        return;
    }
    let result = crate::local_link::widen();
    SAID.call_once(|| {
        radiopost::logfile::line(&match result {
            Ok(at) => format!(
                "station: the local link answers on the network at port {}",
                at.port()
            ),
            Err(e) => format!("station: the local link is not on the network: {e}"),
        });
    });
}

/// Stops announcing the station in `dir` on the local network, with a goodbye (design 10 §9).
pub fn withdraw(dir: &Path) {
    let a = announced()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&key_of(dir));
    if let Some(a) = a {
        a.withdraw();
    }
}

/// Whether the station in `dir` is announced on the local network.
#[must_use]
pub fn is_announced(dir: &Path) -> bool {
    announced()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains_key(&key_of(dir))
}

/// The name a station's users reach it by unless its operator types another (design 10 §9).
pub const STATION_NAME: &str = "radiopost-station.local";

/// The station's backups to a folder (design 10 §7): checked an hour after the post office starts
/// and every hour after, on a thread of its own for as long as the program runs. A failure is kept
/// for the Backups box and stops nothing.
fn backups_hourly(dir: &Path) {
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            crate::backup::hourly(&dir, now);
        }
    });
}

/// The empty-folder screen's `POST /api/restore` (design 10 §7): a station's backup, sent as
/// `data` in base64url with its `passphrase`, restored into `dir` and its post office started.
/// Answers what `/api/state` says of the station.
///
/// # Errors
///
/// The folder holds a gateway already, the passphrase is wrong, the file is not a station's
/// backup, or the post office cannot start.
pub fn restore_here(dir: &Path, body: &Json) -> Result<Json, String> {
    let data = body["data"]
        .as_str()
        .and_then(radiopost::base64url::decode)
        .ok_or("the backup file, in base64url")?;
    let passphrase = body["passphrase"].as_str().unwrap_or("");
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    crate::backup::restore(dir, &data, passphrase)?;
    start(dir)?;
    Ok(summary(dir))
}

/// What the operator says to make a station (design 10 §2).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Making {
    /// The post office's domain: users' addresses end in it (`field.n0call.org`).
    pub domain: String,
    /// The name users' computers reach the station by; empty means [`STATION_NAME`].
    #[serde(default)]
    pub station_name: String,
    /// The operator's callsign.
    pub operator: String,
    /// The operator's own address at this post office.
    pub operator_address: String,
    /// The operator's name.
    #[serde(default)]
    pub operator_name: String,
    /// The gateway's callsign.
    pub callsign: String,
    /// The country, ISO 3166 (RP-6 §5.1).
    #[serde(default = "us")]
    pub country: String,
    /// Its grid square, for the gateway's record.
    #[serde(default)]
    pub grid: String,
    /// The gateway's modem, as `gateway.json`'s `modem`.
    pub modem: String,
    /// The modem checks no band rules, and the operator does (RP-4 §8).
    #[serde(default)]
    pub operator_checks_rules: bool,
    /// The API's port; 0 means [`API_PORT`].
    #[serde(default)]
    pub api_port: u16,
}

fn us() -> String {
    "US".into()
}

/// What making a station gave.
#[derive(Clone, Debug, Serialize)]
pub struct Made {
    /// The post office's base URL, as users reach it.
    pub base_url: String,
    /// The operator's code for their own account, shown once.
    pub code: String,
    /// The post office key's fingerprint (RP-1 §7.6), for the station's card.
    pub fingerprint: String,
}

/// Makes a station in `dir` (design 10 §2): the post office in `post-office/`, the gateway with its
/// credential from that post office, and a code for the operator's own account. The post office is
/// not left running: [`start`] runs it.
///
/// # Errors
///
/// A value is missing or malformed, or `dir` already holds a gateway or a post office.
pub fn make(dir: &Path, m: &Making) -> Result<Made, String> {
    let domain = m.domain.trim().to_lowercase();
    let name = match m.station_name.trim().to_lowercase() {
        n if n.is_empty() => STATION_NAME.to_owned(),
        n => n.trim_end_matches('.').to_owned(),
    };
    let operator = m.operator.trim().to_uppercase();
    let callsign = m.callsign.trim().to_uppercase();
    let address = radiopost::address::lowercase(m.operator_address.trim());
    if !domain.contains('.') || domain.contains(['/', ':', ' ', '@']) {
        return Err(format!(
            "{domain:?} is not a name shaped like a domain (field.n0call.org)"
        ));
    }
    if name.contains(['/', ':', ' ', '@']) || name.starts_with('.') {
        return Err(format!(
            "{name:?} is not a computer's name ({STATION_NAME})"
        ));
    }
    if operator.is_empty() || callsign.is_empty() {
        return Err("the operator's and the gateway's callsigns are needed".into());
    }
    if address.rsplit_once('@').map(|(_, d)| d) != Some(domain.as_str()) {
        return Err(format!("the operator's address must end in @{domain}"));
    }
    if !radiopost_postoffice::operator::account_address(&address) {
        return Err(format!(
            "{address:?} is not an address the post office can make: letters, digits, . - and _ \
             before the @"
        ));
    }
    let po_dir = dir.join(FOLDER);
    if po_dir.join("key.hex").exists() {
        return Err("this folder already holds a post office".into());
    }
    if dir.join("credential.hex").exists() || dir.join("gateway.json").exists() {
        return Err("this folder already holds a gateway".into());
    }
    let port = if m.api_port == 0 {
        API_PORT
    } else {
        m.api_port
    };
    let base_url = format!("http://{name}:{port}{API_PATH}");
    std::fs::create_dir_all(&po_dir).map_err(|e| format!("{}: {e}", po_dir.display()))?;
    let files = Files::new(&po_dir);
    files.write("key.hex", &radiopost::cbor::hex(&station::random::<32>()))?;
    let config = post_office_settings(&domain, &base_url, port, &operator, &address, m);
    files.write(
        "config.json",
        &serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
    )?;
    let po = Running::load(&po_dir, serve::system_draw())?;
    let settings = Settings {
        callsign: callsign.clone(),
        modem: m.modem.trim().to_owned(),
        more_modems: Vec::new(),
        country: m.country.trim().to_uppercase(),
        post_offices: BTreeMap::from([(domain.clone(), base_url.clone())]),
        resolver: "https://dns.google/resolve".into(),
        blocked: Vec::new(),
        only: None,
        operator_checks_rules: m.operator_checks_rules,
        answer_at_start: true,
        report_status: false,
        copies: None,
        partners: Vec::new(),
        windows: Vec::new(),
        scan: Vec::new(),
        station: Some(StationSettings { api_port: port }),
    };
    station::make(dir, &settings)?;
    let device = station::key(dir)?.verifying_key().to_bytes();
    let mut record = json!({"callsign": callsign, "operator": operator, "channels": []});
    if !m.grid.trim().is_empty() {
        record["grid"] = m.grid.trim().to_uppercase().into();
    }
    let credential = po.change(|o| o.register_own_gateway(&address, record, device));
    station::keep_credential(dir, &credential)?;
    let fingerprint =
        radiopost::crypto::fingerprint(&po.office().config.key.verifying_key().to_bytes());
    let made = po.admin(
        "POST",
        "/code",
        json!({"address": address, "operator": operator, "name": m.operator_name.trim(),
               "flags": ["send", "receive"]})
        .to_string()
        .as_bytes(),
    );
    let code = serde_json::from_str::<Json>(&made.1)
        .ok()
        .and_then(|j| j["code"].as_str().map(str::to_owned))
        .ok_or_else(|| format!("the post office made no code: {}", made.1))?;
    Ok(Made {
        base_url,
        code,
        fingerprint,
    })
}

/// The station's post office's `config.json`: no mail server, applications open and decided by
/// hand, the operator its one operator.
fn post_office_settings(
    domain: &str,
    base_url: &str,
    port: u16,
    operator: &str,
    address: &str,
    m: &Making,
) -> serve::Settings {
    let now = serve::now();
    serve::Settings {
        domains: vec![domain.to_owned()],
        base_url: base_url.to_owned(),
        listen: format!("0.0.0.0:{port}"),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: operator.to_owned(),
            contact: address.to_owned(),
            country: m.country.trim().to_uppercase(),
            max_air_bytes: 65_536,
            max_email_bytes: 100_000,
            gateways: "any".into(),
            mail: json!({}),
            updated: now,
            not_before: now,
            not_after: u64::MAX,
            post_offices: Vec::new(),
            // applications by radio or on the Wi-Fi wait for the operator (RP-5 §6.7, §7.3)
            applications: Some("open".into()),
            approval: None,
            device_grants: None,
            former_keys: Vec::new(),
            revoked_keys: Vec::new(),
        },
        known: Vec::new(),
        blocked: Vec::new(),
        resolver: None,
        hooks: None,
        hook_token: None,
        smtp: None,
        operators: vec![operator.to_owned()],
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes: radiopost_postoffice::mailboxes::MailboxSettings::default(),
        health: serve::HealthSettings::default(),
        mail_server: true,
        compress: true,
    }
}

/// What `/api/state` says of the station's post office (design 10 §5): its domain, base URL and
/// key's fingerprint, or `null` when the gateway runs none.
#[must_use]
pub fn summary(dir: &Path) -> Json {
    running(dir).map_or(Json::Null, |po| station_card(&po))
}

/// The tutorial's `POST /api/station` (design 10 §5): makes the station in `dir` and starts its
/// post office, so that the Users page answers at once.
///
/// # Errors
///
/// The folder holds a gateway already, a value is missing or malformed, or the post office cannot
/// start.
pub fn make_here(dir: &Path, body: &Json) -> Result<Json, String> {
    if Settings::load(dir).is_ok() {
        return Err("this gateway is set up already: a station is made in an empty folder".into());
    }
    let making: Making =
        serde_json::from_value(body.clone()).map_err(|e| format!("the station's details: {e}"))?;
    let made = make(dir, &making)?;
    start(dir)?;
    serde_json::to_value(made).map_err(|e| e.to_string())
}

/// The Users tab's requests (design 10 §3): `GET /api/users`, and `POST /api/users/code`,
/// `/api/users/decide` and `/api/users/revoke`, answered by the station's own post office through
/// its operator's door in this process.
///
/// # Errors
///
/// The gateway runs no post office, or the post office refused the request (its words).
pub fn users(dir: &Path, method: &str, path: &str, body: &Json) -> Result<Json, String> {
    let po = running(dir).ok_or("this gateway runs no post office of its own")?;
    let text = |k: &str| body[k].as_str().unwrap_or("").trim().to_owned();
    let admin = |m: &str, p: &str, b: Json| -> Result<Json, String> {
        let (status, answer) = po.admin(m, p, b.to_string().as_bytes());
        let j: Json = serde_json::from_str(&answer).unwrap_or_default();
        if status == 200 {
            Ok(j)
        } else {
            Err(j["error"].as_str().unwrap_or(&answer).to_owned())
        }
    };
    match (method, path) {
        ("GET", "/api/users") => Ok(listed(&po)),
        ("POST", "/api/users/code") => {
            let address = radiopost::address::lowercase(&text("address"));
            let operator = text("operator").to_uppercase();
            let domains = po.office().config.domains.clone();
            let domain = address.rsplit_once('@').map_or("", |(_, d)| d);
            if !domains.iter().any(|d| d == domain) {
                return Err(format!(
                    "an address here ends in @{}",
                    domains.first().map_or("", String::as_str)
                ));
            }
            if operator.is_empty() {
                return Err("the user's callsign is needed".into());
            }
            let made = admin(
                "POST",
                "/code",
                json!({"address": address, "operator": operator, "name": text("name"),
                       "flags": ["send", "receive"]}),
            )?;
            let mut card = station_card(&po);
            card["code"] = made["code"].clone();
            card["address"] = address.into();
            card["operator"] = operator.into();
            Ok(card)
        }
        ("POST", "/api/users/decide") => {
            let decision = text("decision");
            if decision != "approve" && decision != "decline" {
                return Err("decision: approve or decline".into());
            }
            admin(
                "POST",
                "/decide",
                json!({"application": text("application"), "decision": decision}),
            )?;
            Ok(listed(&po))
        }
        ("POST", "/api/users/revoke") => {
            // the list names a device in hex, as the post office keeps it; its door takes
            // base64url
            let device = station::unhex(&text("device"))
                .filter(|d| d.len() == 32)
                .ok_or("a device key, in hex as the list gives it")?;
            admin(
                "POST",
                "/revoke",
                json!({"device": radiopost::base64url::encode(&device)}),
            )?;
            Ok(listed(&po))
        }
        _ => Err(format!("no {method} {path}")),
    }
}

/// What a user's card says of the station: its post office's address and key's fingerprint.
fn station_card(po: &Running) -> Json {
    let office = po.office();
    json!({
        "base_url": office.config.base_url,
        "domain": office.config.domains.first(),
        "fingerprint": radiopost::crypto::fingerprint(&office.config.key.verifying_key().to_bytes()),
    })
}

/// The accounts, their devices' credentials, the codes not yet used (never their text) and the
/// applications waiting.
fn listed(po: &Running) -> Json {
    let mut out = station_card(po);
    let office = po.office();
    let now = serve::now();
    let s = &office.state;
    let revoked: std::collections::BTreeSet<u64> = s.revoked.iter().copied().collect();
    let accounts: Vec<Json> = s
        .accounts
        .iter()
        .map(|a| {
            let credentials: Vec<Json> = s
                .credentials
                .iter()
                .filter(|(serial, c)| {
                    c.address == *a && c.expires > now && !revoked.contains(serial)
                })
                .map(|(serial, c)| {
                    json!({"serial": serial, "operator": c.operator, "device": c.device,
                           "expires": c.expires,
                           "gateway": c.flags & radiopost::credential::flags::GATEWAY != 0})
                })
                .collect();
            json!({"address": a, "name": s.names.get(a), "credentials": credentials})
        })
        .collect();
    let codes: Vec<Json> = s
        .codes
        .values()
        .filter(|c| c.expires > now)
        .map(|c| json!({"address": c.address, "operator": c.operator, "expires": c.expires}))
        .collect();
    let applications: Vec<Json> = s
        .applications
        .iter()
        .filter(|a| a.status == "pending")
        .map(|a| {
            json!({"application": a.application, "address": a.address, "operator": a.operator,
                   "name": a.name, "device": a.device, "received": a.received,
                   "by_radio": a.by_radio})
        })
        .collect();
    out["accounts"] = accounts.into();
    out["codes"] = codes.into();
    out["applications"] = applications.into();
    out
}
