// SPDX-License-Identifier: MIT OR Apache-2.0
//! The gateway's panel: the page in `app/gateway/ui/` and a JSON API under `/api/`, served on the
//! loopback interface. The gateway app (Tauri) shows it in its window; `radiopost-gateway panel`
//! serves it for a browser on the same machine, as on a gateway with no screen.
//!
//! It sets the gateway up (its callsign and modem, its post office, its registration), starts and
//! stops it, and shows what it does: its state, the session under way, the sessions it carried,
//! its log, and how its post offices answer. The settings change only while it is stopped.
//!
//! Only this machine's own pages reach it: a request must name the panel's own host (so a page
//! that rebinds a name to 127.0.0.1 is refused), and a change must carry `X-RadioPost: 1`, which
//! another site's page cannot send without a preflight the panel never grants.

use std::collections::BTreeMap;
use std::io::Read;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use radiopost::base64url;
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

use radiopost_update::{Product, Watch};

use crate::operator;
use crate::runner::Runner;
use crate::station::{self, Settings, Station};

/// The panel's files, built into the program; a directory given serves them from disk instead.
const FILES: &[(&str, &str, &str)] = &[
    (
        "/icon.svg",
        "image/svg+xml",
        include_str!("../../../app/gateway/ui/icon.svg"),
    ),
    (
        "/",
        "text/html; charset=utf-8",
        include_str!("../../../app/gateway/ui/index.html"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_str!("../../../app/gateway/ui/app.js"),
    ),
    (
        "/style.css",
        "text/css; charset=utf-8",
        include_str!("../../../app/gateway/ui/style.css"),
    ),
];

/// Where Aether's control API is, as Aether runs it.
pub const AETHER: &str = "ws://127.0.0.1:8515/v1";

/// The gateway's panel.
#[derive(Clone)]
pub struct Panel {
    runner: Arc<Runner>,
    ui: Option<PathBuf>,
    addr: SocketAddr,
    updates: Arc<Watch>,
    /// The manual and the licences the release installed (`radiopost_update::docs`): beside the
    /// program, or among the desktop application's resources ([`Panel::with_docs`]).
    docs: Option<PathBuf>,
    /// The system's start-at-sign-in entry, which only the desktop application can read and set
    /// ([`Panel::with_start_at_login`]); `None` in the headless panel, which shows no box.
    start_at_login: Option<StartAtLogin>,
}

/// Reads (given `None`) or sets the system's entry that starts the gateway when the operator signs
/// in, answering whether it is set (design 10 §7).
pub type StartAtLogin = Arc<dyn Fn(Option<bool>) -> Result<bool, String> + Send + Sync>;

/// A callsign as RP-1 writes one: letters and digits, a `/` part or a `-` SSID allowed.
pub(crate) fn callsign_ok(c: &str) -> bool {
    c.len() >= 3
        && c.len() <= 16
        && c.chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '/' || ch == '-')
        && c.chars().any(|ch| ch.is_ascii_digit())
}

impl Panel {
    /// A panel for the gateway `runner` runs, serving its page from `ui` when given.
    #[must_use]
    pub fn new(runner: Arc<Runner>, ui: Option<PathBuf>) -> Panel {
        Panel {
            runner,
            ui,
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            updates: Watch::new(
                Product::Tools,
                env!("CARGO_PKG_VERSION"),
                &radiopost_update::channel(),
            ),
            docs: radiopost_update::docs::beside_program(),
            start_at_login: None,
        }
    }

    /// The same panel, with **Start with the computer** read and set through `hook` (the desktop
    /// application's autostart).
    #[must_use]
    pub fn with_start_at_login(mut self, hook: StartAtLogin) -> Panel {
        self.start_at_login = Some(hook);
        self
    }

    /// The same panel, opening the manual and the licences from `dir`: the desktop application's
    /// resources, where its installer put them.
    #[must_use]
    pub fn with_docs(mut self, dir: Option<PathBuf>) -> Panel {
        self.docs = dir;
        self
    }

    /// The same panel, showing `updates` (the desktop application's own, which installs).
    #[must_use]
    pub fn with_updates(mut self, updates: Arc<Watch>) -> Panel {
        self.updates = updates;
        self
    }

    /// What it shows of updates; [`Watch::watch`] starts asking the channel.
    #[must_use]
    pub fn updates(&self) -> &Arc<Watch> {
        &self.updates
    }

    /// Serves on `addr` (loopback; port 0 picks one) on a thread of its own; returns the address.
    ///
    /// # Errors
    ///
    /// The address cannot be taken, or is not a loopback address.
    pub fn start(mut self, addr: &str) -> Result<SocketAddr, String> {
        let server = Server::http(addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
        let local = server
            .server_addr()
            .to_ip()
            .ok_or("the panel listens on an IP address")?;
        if !local.ip().is_loopback() {
            return Err("the panel listens only on the loopback interface".into());
        }
        self.addr = local;
        thread::spawn(move || {
            for request in server.incoming_requests() {
                let panel = self.clone();
                // a request that waits on a post office holds up no other
                thread::spawn(move || panel.handle(request));
            }
        });
        Ok(local)
    }

    fn handle(&self, mut request: Request) {
        let host = request
            .headers()
            .iter()
            .find(|h| h.field.equiv("Host"))
            .map(|h| h.value.as_str().to_owned())
            .unwrap_or_default();
        let ours = [
            format!("127.0.0.1:{}", self.addr.port()),
            format!("localhost:{}", self.addr.port()),
        ];
        if !ours.contains(&host) {
            let _ = request
                .respond(Response::from_string("not this panel's host").with_status_code(403));
            return;
        }
        let url = request.url().to_owned();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let method = request.method().clone();
        if method == Method::Get && !path.starts_with("/api/") {
            let _ = request.respond(self.file(path));
            return;
        }
        let marked = request
            .headers()
            .iter()
            .any(|h| h.field.equiv("X-RadioPost") && h.value.as_str() == "1");
        if method == Method::Post && !marked {
            let _ = request.respond(
                Response::from_string("a change needs X-RadioPost: 1").with_status_code(403),
            );
            return;
        }
        let mut body = String::new();
        // a station's backup comes whole to /api/restore (design 10 §7)
        let limit = if path == "/api/restore" {
            1 << 30
        } else {
            1 << 20
        };
        let _ = request.as_reader().take(limit).read_to_string(&mut body);
        let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let dir = self.runner.dir();
        // the station's own post office's users (design 10 §3)
        let answer = if path == "/api/users" || path.starts_with("/api/users/") {
            crate::home::users(dir, &method.to_string(), path, &body)
        } else if method == Method::Post && path == "/api/station" {
            crate::home::make_here(dir, &body)
        } else if method == Method::Post && path == "/api/restore" {
            crate::home::restore_here(dir, &body)
        } else if path == "/api/backup" || path == "/api/backup/now" {
            Self::backup_api(dir, &method, path, &body)
        } else if path == "/api/start-at-login" {
            self.start_at_login_api(&method, &body)
        } else {
            self.api(&method, path, query, &body)
        };
        let (code, value) = match answer {
            Ok(v) => (200, v),
            Err(e) => (400, json!({"error": e})),
        };
        let response = Response::from_string(value.to_string())
            .with_status_code(code)
            .with_header(Header::from_bytes("Content-Type", "application/json").expect("a header"))
            .with_header(Header::from_bytes("Cache-Control", "no-store").expect("a header"));
        let _ = request.respond(response);
    }

    fn file(&self, path: &str) -> Response<std::io::Cursor<Vec<u8>>> {
        let Some((name, kind, built_in)) = FILES.iter().find(|(p, _, _)| *p == path) else {
            return Response::from_string("not found").with_status_code(404);
        };
        let text = self
            .ui
            .as_ref()
            .and_then(|dir| {
                let file = if *name == "/" {
                    "index.html"
                } else {
                    &name[1..]
                };
                std::fs::read_to_string(dir.join(file)).ok()
            })
            .unwrap_or_else(|| (*built_in).to_owned());
        Response::from_string(text)
            .with_header(Header::from_bytes("Content-Type", *kind).expect("a header"))
            .with_header(Header::from_bytes("Cache-Control", "no-store").expect("a header"))
    }

    /// The Backups box (design 10 §7): `GET` its state, `POST` a folder and passphrase, and
    /// `POST /api/backup/now`. Station mode only.
    fn backup_api(dir: &Path, method: &Method, path: &str, body: &Value) -> Result<Value, String> {
        if crate::home::running(dir).is_none() {
            return Err("this gateway runs no post office of its own".into());
        }
        if *method == Method::Get {
            return Ok(crate::backup::state(dir));
        }
        if path == "/api/backup/now" {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            return crate::backup::now(dir, now);
        }
        let passphrase = body["passphrase"].as_str();
        crate::backup::set(dir, text(body, "folder"), passphrase)?;
        Ok(crate::backup::state(dir))
    }

    /// **Start with the computer** (design 10 §7): `{available: false}` in the headless panel,
    /// else whether the system's entry is set; `POST {on}` sets or removes it.
    fn start_at_login_api(&self, method: &Method, body: &Value) -> Result<Value, String> {
        let Some(hook) = &self.start_at_login else {
            return Ok(json!({"available": false}));
        };
        let on = if *method == Method::Post {
            hook(Some(body["on"].as_bool().ok_or("on: true or false")?))?
        } else {
            hook(None)?
        };
        Ok(json!({"available": true, "on": on}))
    }

    /// Settings change only while the gateway is stopped: it holds them while it answers.
    fn stopped(&self) -> Result<(), String> {
        if self.runner.running() {
            Err("stop the gateway first: it holds its settings while it answers".into())
        } else {
            Ok(())
        }
    }

    /// Partners named and removed while the gateway is stopped, since it holds its settings while
    /// it answers; a forward asked of the answering loop, which calls between sessions (RP-7 §2).
    fn partners_api(&self, path: &str, body: &Value) -> Result<Value, String> {
        let dir = self.runner.dir();
        if path == "/api/forward" {
            let partner = text(body, "partner");
            if !Settings::load(dir)?.is_partner(partner) {
                return Err(format!("{partner} is not a partner"));
            }
            if !self.runner.running() {
                return Err("start the gateway first: it calls its partner on its modem".into());
            }
            self.runner.monitor().request_forward(partner);
            return Ok(json!({"said": format!("calling {partner} between sessions")}));
        }
        self.stopped()?;
        let mut s = Settings::load(dir)?;
        match (text(body, "add"), text(body, "remove")) {
            (add, "") if callsign_ok(&add.to_ascii_uppercase()) => {
                let call = add.to_ascii_uppercase();
                if !s.is_partner(&call) {
                    s.partners.push(station::PartnerSettings { callsign: call });
                }
            }
            ("", remove) if s.is_partner(remove) => {
                s.partners
                    .retain(|p| !p.callsign.eq_ignore_ascii_case(remove));
            }
            ("", remove) => return Err(format!("{remove} is not a partner")),
            (add, _) => return Err(format!("{add} is not a callsign")),
        }
        s.save(dir)?;
        Ok(partners(dir))
    }

    /// The gateway's own windows (RP-7 §5), added and removed while it is stopped; published at
    /// its next registration.
    fn windows_api(&self, body: &Value) -> Result<Value, String> {
        self.stopped()?;
        let dir = self.runner.dir();
        let mut s = Settings::load(dir)?;
        if let Some(n) = body["remove"].as_u64() {
            let i = usize::try_from(n).unwrap_or(0);
            if i == 0 || i > s.windows.len() {
                return Err(format!("there is no window {n}"));
            }
            s.windows.remove(i - 1);
        } else {
            let a = &body["add"];
            let n = |k: &str| {
                a[k].as_u64()
                    .ok_or_else(|| format!("the window's {k} is missing"))
            };
            let window = station::WindowSettings {
                dial_hz: n("dial_hz")?,
                mode: a["mode"].as_str().unwrap_or("USB").to_owned(),
                modem: a["modem"].as_str().unwrap_or("aether").to_owned(),
                bandwidth_hz: n("bandwidth_hz")?,
                every_s: n("every_s")?,
                at_s: n("at_s")?,
                length_s: n("length_s")?,
            };
            if let Some(why) = window.refused(&s.country) {
                return Err(format!("This window cannot be published: {why}."));
            }
            s.windows.push(window);
        }
        s.save(dir)?;
        Ok(windows(dir))
    }

    fn api(&self, method: &Method, path: &str, query: &str, body: &Value) -> Result<Value, String> {
        let param = |name: &str| {
            query
                .split('&')
                .find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='))
                .unwrap_or("")
                .to_owned()
        };
        let dir = self.runner.dir();
        let monitor = self.runner.monitor();
        match (method, path) {
            (Method::Get, "/api/state") => Ok(self.state()),
            (Method::Get, "/api/log") => {
                let (lines, next) = monitor.log_since(param("since").parse().unwrap_or(0));
                Ok(json!({"lines": lines, "next": next}))
            }
            (Method::Get, "/api/sessions") => Ok(json!(monitor.sessions())),
            (Method::Get, "/api/held") => Ok(held(dir)),
            // the callers refused (wishlist W24): changed while the gateway answers, read at the
            // next call
            (Method::Get, "/api/refused") => Ok(json!(crate::refused::list(dir))),
            (Method::Post, "/api/refused") => {
                let said = match text(body, "remove") {
                    "" => crate::refused::add(
                        dir,
                        text(body, "caller"),
                        text(body, "note"),
                        station::now(),
                    )?,
                    caller => {
                        if !crate::refused::remove(dir, caller)? {
                            return Err(format!("{caller} was not refused"));
                        }
                        format!("carrying {caller}'s sessions again from the next call on")
                    }
                };
                monitor.log(&said);
                Ok(json!(crate::refused::list(dir)))
            }
            // partners (RP-7 §1, §2)
            (Method::Get, "/api/partners") => Ok(partners(dir)),
            (Method::Post, "/api/partners" | "/api/forward") => self.partners_api(path, body),
            // its windows, when partners may call it (RP-7 §5)
            (Method::Get, "/api/windows") => Ok(windows(dir)),
            (Method::Post, "/api/windows") => self.windows_api(body),
            (Method::Post, "/api/setup") => {
                self.stopped()?;
                self.setup(body)?;
                Ok(self.state())
            }
            (Method::Post, "/api/post-office") => {
                self.stopped()?;
                let mut s = Settings::load(dir)?;
                let domain = text(body, "domain").to_lowercase();
                if !domain.contains('.') {
                    return Err("a post office's domain, such as radiopost.org".into());
                }
                match text(body, "url").trim_end_matches('/') {
                    "" => {
                        s.post_offices.remove(&domain);
                    }
                    url if url.starts_with("https://") || url.starts_with("http://") => {
                        s.post_offices.insert(domain, url.to_owned());
                    }
                    _ => return Err("the post office's API address starts with https://".into()),
                }
                s.save(dir)?;
                Ok(self.state())
            }
            (Method::Post, "/api/register") => {
                self.stopped()?;
                let (said, warnings) = self.register(body)?;
                Ok(json!({"said": said, "warnings": warnings, "state": self.state()}))
            }
            (Method::Post, "/api/accounts" | "/api/unregister") => {
                self.registration_api(path, body)
            }
            (Method::Post, "/api/credential") => {
                self.stopped()?;
                station::keep_credential(dir, text(body, "hex").as_bytes())?;
                Ok(self.state())
            }
            (Method::Post, "/api/start") => {
                self.runner.start()?;
                Ok(self.state())
            }
            (Method::Post, "/api/stop") => {
                self.runner.stop();
                Ok(self.state())
            }
            (Method::Post, "/api/hang-up") => self.hang_up(body),
            (Method::Post, "/api/check") => {
                self.runner.check()?;
                Ok(self.state())
            }
            (Method::Post, "/api/update" | "/api/update/check") => self.update(path),
            (Method::Post, "/api/doc") => {
                // the manual or the licences, by name only: the installed copy in the system's
                // viewer, which needs no Internet, or the online one (radiopost_update::docs)
                let doc = radiopost_update::docs::Doc::named(text(body, "doc"))
                    .ok_or("doc: manual or licences")?;
                let opened = radiopost_update::docs::open(self.docs.as_deref(), doc)?;
                Ok(json!({"opened": opened}))
            }
            _ => Err(format!("no {method} {path}")),
        }
    }

    /// The session card's **Stop calling**, **Disconnect** or **Abort** (`{how: "disconnect" |
    /// "abort"}`): the session under way ends, and the gateway goes on answering.
    fn hang_up(&self, body: &Value) -> Result<Value, String> {
        let how = match text(body, "how") {
            "disconnect" => crate::monitor::Stop::Disconnect,
            "abort" => crate::monitor::Stop::Abort,
            _ => return Err("how: disconnect or abort".into()),
        };
        self.runner.monitor().end_session(how)?;
        Ok(self.state())
    }

    /// `/api/update/check` asks the channel now, on a thread of its own; `/api/update` installs
    /// the update on offer through the desktop application, or opens its page for a download by
    /// hand.
    fn update(&self, path: &str) -> Result<Value, String> {
        if path == "/api/update/check" {
            self.updates.check_now();
        } else if self.updates.status()["can_install"] == true {
            self.updates.install()?;
        } else {
            self.updates.download()?;
        }
        Ok(self.state())
    }

    /// The gateway made, or its settings changed.
    fn setup(&self, body: &Value) -> Result<(), String> {
        let dir = self.runner.dir();
        let callsign = text(body, "callsign").to_uppercase();
        if !callsign_ok(&callsign) {
            return Err("the gateway's callsign, such as KK4ODA-1".into());
        }
        let modem = match text(body, "modem") {
            "" => AETHER.to_owned(),
            m => m.to_owned(),
        };
        // W26: more modems, one an entry, as the first is given
        let more_modems: Vec<String> = body["more_modems"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect();
        if more_modems.contains(&modem) {
            return Err("a modem is given twice: the first is not one of the others".into());
        }
        // a modem named with its adapter's name in front must be one whose adapter runs here
        for m in std::iter::once(&modem).chain(&more_modems) {
            radiopost_builtin::Builtin::of(m)?;
        }
        let country = match text(body, "country").to_uppercase() {
            c if c.is_empty() => "US".to_owned(),
            // the ISO code of the United Kingdom is GB, which its rules file goes by
            c if c == "UK" => "GB".to_owned(),
            c if c.len() == 2 && c.chars().all(|ch| ch.is_ascii_uppercase()) => c,
            _ => return Err("the country as two letters, such as US".into()),
        };
        let checks_rules = body["operator_checks_rules"].as_bool().unwrap_or(false);
        let at_start = body["answer_at_start"].as_bool().unwrap_or(true);
        let report_status = body["report_status"].as_bool().unwrap_or(true);
        let copies = copies_of(&body["copies"])?;
        // the token an Aether on another computer asks for (RP-4 §9.1), kept apart from the
        // settings and never sent back; left empty, the one kept stays
        let token = text(body, "token");
        if !token.is_empty() {
            radiopost_aether::tokens::Tokens::in_dir(dir).set(&modem, token)?;
        }
        match Settings::load(dir) {
            Ok(mut s) => {
                s.callsign = callsign;
                s.modem = modem;
                s.more_modems = more_modems;
                s.country = country;
                s.operator_checks_rules = checks_rules;
                s.answer_at_start = at_start;
                s.report_status = report_status;
                s.copies = copies;
                s.save(dir)
            }
            Err(_) => station::make(
                dir,
                &Settings {
                    callsign,
                    modem,
                    more_modems,
                    country,
                    post_offices: BTreeMap::new(),
                    resolver: "https://dns.google/resolve".into(),
                    blocked: Vec::new(),
                    only: None,
                    operator_checks_rules: checks_rules,
                    answer_at_start: at_start,
                    report_status,
                    copies,
                    partners: Vec::new(),
                    windows: Vec::new(),
                    scan: Vec::new(),
                    station: None,
                },
            ),
        }
    }

    /// The accounts of the RadioPost app at a home the operator names (W46), asked by `POST`
    /// so that a Windows path needs no escaping in a query; and the registration withdrawn at its
    /// post office and forgotten here (RP-5 §6.4), while the gateway is stopped.
    fn registration_api(&self, path: &str, body: &Value) -> Result<Value, String> {
        if path == "/api/accounts" {
            let home = match text(body, "home") {
                "" => operator::client_home(),
                h => PathBuf::from(h),
            };
            let accounts: Vec<Value> = operator::accounts(&home)
                .iter()
                .map(operator::ClientAccount::json)
                .collect();
            return Ok(json!({"home": home.display().to_string(), "accounts": accounts}));
        }
        self.stopped()?;
        let said = operator::unregister(self.runner.dir())?;
        self.runner.monitor().log(&said);
        Ok(json!({"said": said, "state": self.state()}))
    }

    /// RP-5 §6.4: the gateway registered with its operator's post office, logged in as the
    /// operator with the RadioPost app's enrollment on this computer.
    /// With it, what the first modem's rules say of the channels to scan (RP-4 1.15.0 §4.5): a
    /// warning for each one they refuse. The scan is saved all the same.
    fn register(&self, body: &Value) -> Result<(String, Vec<String>), String> {
        let base = match text(body, "home") {
            "" => operator::client_home(),
            h => PathBuf::from(h),
        };
        // the account the operator chose (W46): its address; none, the only one there is
        let home =
            operator::account(&base, Some(text(body, "account")).filter(|a| !a.is_empty()))?.home;
        let channels: Vec<Value> = body["channels"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                let hz = c["dial_hz"].as_u64().filter(|hz| *hz >= 1_800_000);
                let mode = c["mode"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                    .unwrap_or("USB");
                // RP-5 §4.4: a modem's bandwidth on single sideband, an FM channel's width
                let bw = c["bandwidth_hz"].as_u64().filter(|bw| match mode {
                    "USB" => (100..=3000).contains(bw),
                    "FM" => [12_500, 25_000].contains(bw),
                    _ => false,
                });
                // RP-0 §9.4: a modem's name is lower case, letters, digits and `-`
                let modem = c["modem"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                    .unwrap_or("aether");
                let named = modem
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
                // RP-5 §4.4: how it transmits there, each member optional
                let t = |k: &str| c["station"][k].as_str().unwrap_or("");
                let station = crate::site::station(
                    t("power_w"),
                    t("antenna"),
                    t("agl_m"),
                    t("gain_dbi"),
                    t("azimuth_deg"),
                )?;
                match (hz, bw) {
                    (Some(hz), Some(bw)) if named => {
                        let mut channel = json!({
                            "dial_hz": hz, "mode": mode, "modem": modem, "bandwidth_hz": bw,
                        });
                        if let Some(station) = station {
                            channel["station"] = station;
                        }
                        Ok(channel)
                    }
                    _ => Err(
                        "each channel has its dial frequency in hertz, a modem's name, and a \
                         bandwidth: up to 3000 Hz on USB, or an FM channel of 12500 or 25000 Hz"
                            .to_owned(),
                    ),
                }
            })
            .collect::<Result<_, _>>()?;
        if channels.is_empty() {
            return Err("at least one channel: where callers find the gateway".into());
        }
        let hours = match text(body, "hours") {
            "" => "always",
            h => h,
        };
        // *Scan these channels* (W50): the first modem scans them from the next start
        if let Some(dials) = body["scan"].as_array() {
            // a dial once, though channels of several modems share it (W26)
            let mut dials: Vec<u64> = dials.iter().filter_map(Value::as_u64).collect();
            let mut seen = std::collections::HashSet::new();
            dials.retain(|hz| seen.insert(*hz));
            if !dials.is_empty() && !(2..=4).contains(&dials.len()) {
                return Err("a scan takes two to four channels".into());
            }
            let dir = self.runner.dir();
            let mut s = Settings::load(dir)?;
            if s.scan != dials {
                s.scan = dials;
                s.save(dir)?;
            }
        }
        // when it listens, for programs (RP-5 §4.4 `listens`), and the same in words for people
        // when the hours were left as they came
        let listens = crate::listens::parse(text(body, "listens"))?;
        let hours = if listens.is_empty() || !matches!(hours, "always" | "") {
            hours.to_owned()
        } else {
            crate::listens::words(&listens)
        };
        let mut record = json!({"channels": channels, "hours": hours, "internet": true});
        if !listens.is_empty() {
            record["listens"] = json!(listens);
        }
        for key in ["grid", "place"] {
            if !text(body, key).is_empty() {
                record[key] = text(body, key).into();
            }
        }
        // where its antennas are (RP-5 §4.4 `site`), at the precision typed, in its grid square
        let t = |k: &str| body["site"][k].as_str().unwrap_or("");
        if let Some(site) = crate::site::site(t("lat"), t("lon"), t("agl_m"))? {
            crate::site::agrees(text(body, "grid"), &site)?;
            record["site"] = site;
        }
        let dir = self.runner.dir();
        let settings = Settings::load(dir)?;
        let warnings = station::check_scan(&settings, &settings.scan, &record);
        let said = operator::register(dir, &home, record)?;
        Ok((said, warnings))
    }

    /// What the page shows.
    fn state(&self) -> Value {
        let dir = self.runner.dir();
        let settings = Settings::load(dir).ok();
        let key = station::key(dir)
            .ok()
            .map(|k| base64url::encode(k.verifying_key().as_bytes()));
        let credential = Station::load(dir)
            .ok()
            .and_then(|s| s.credential())
            .map(|b| {
                json!({"operator": b.operator, "address": b.address, "serial": b.serial,
                       "expires": b.expires})
            });
        let home = operator::client_home();
        let enrolled = operator::enrolled_as(&home)
            .ok()
            .map(|b| json!({"address": b.address, "operator": b.operator}));
        let accounts: Vec<Value> = operator::accounts(&home)
            .iter()
            .map(operator::ClientAccount::json)
            .collect();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "dir": dir.display().to_string(),
            "settings": settings,
            "key": key,
            "credential": credential,
            "running": self.runner.running(),
            "status": self.runner.monitor().status(),
            "client": {"home": home.display().to_string(), "enrolled": enrolled,
                       "accounts": accounts},
            "registration": operator::registration(dir),
            "last_record": operator::last_record(dir),
            "held": held_summary(dir),
            "station": crate::home::summary(dir),
            "aether": AETHER,
            // whether a token is kept for the first modem, an Aether on another computer: null
            // for an Aether on this computer or another modem, which ask for none
            "token": settings.as_ref().and_then(|s| {
                radiopost_aether::tokens::elsewhere(&s.modem)
                    .then(|| radiopost_aether::tokens::Tokens::in_dir(dir).has(&s.modem))
            }),
            "update": self.updates.status(),
            // the countries with a rules file, for Setup's Country list and its "What this
            // gateway may do" box; any other country is in safe mode (design 14)
            "rules": radiopost::rules::Rules::all()
                .iter()
                .map(radiopost::rules::Rules::json)
                .collect::<Vec<_>>(),
        })
    }
}

/// When `store.json` was last read for the page's header, and what it said.
type Summary = Option<(
    std::path::PathBuf,
    Option<std::time::SystemTime>,
    u64,
    Value,
)>;

/// What the gateway holds, in numbers, for the page's header (W27, W28): read again only when
/// `store.json` changed, since the page asks every second and the copies' text makes it large.
fn held_summary(dir: &std::path::Path) -> Value {
    static LAST: std::sync::Mutex<Summary> = std::sync::Mutex::new(None);
    let meta = std::fs::metadata(dir.join("store.json")).ok();
    let stamp = (
        meta.as_ref().and_then(|m| m.modified().ok()),
        meta.as_ref().map_or(0, std::fs::Metadata::len),
    );
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((d, when, len, v)) = last.as_ref()
        && d == dir
        && (*when, *len) == stamp
    {
        return v.clone();
    }
    let s = crate::store::Store::load(dir);
    let v = json!({
        "copies": s.copies.iter().filter(|c| !c.picked).count(),
        "users": s.users().len(),
        "queued": s.records.iter().map(|r| r.messages.len()).sum::<usize>(),
        "records": s.records.len(),
        "forwards": s.forwards.len(),
    });
    *last = Some((dir.to_owned(), stamp.0, stamp.1, v.clone()));
    v
}

/// What the gateway holds, for the page's Held tab: the copies placed ahead by user (never their
/// text), the queue waiting to be reported, the last reports, the post offices it polls and the
/// keys it keeps.
fn held(dir: &std::path::Path) -> Value {
    let s = crate::store::Store::load(dir);
    let copies: Vec<Value> = s
        .copies
        .iter()
        .map(|c| {
            json!({"address": c.address, "serial": c.serial, "from": c.from,
                   "subject": c.subject, "size": c.size, "held": c.air.is_none(),
                   "expires": c.expires, "by": c.by, "picked": c.picked})
        })
        .collect();
    let queue: Vec<Value> = s
        .records
        .iter()
        .map(|r| {
            json!({"operator": r.operator, "address": r.address, "started": r.started,
                   "messages": r.messages.len(), "pickups": r.pickups.len(), "domain": r.domain,
                   "done": r.done, "tries": r.tries, "error": r.error, "path": r.path})
        })
        .collect();
    let keys: Value = s
        .keys
        .iter()
        .map(|(d, k)| {
            (
                d.clone(),
                json!({"how": k.how, "fetched": k.fetched, "error": k.error,
                       "keys": k.found.keys.len(), "revoked": k.found.serials.len()}),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    json!({"copies": copies, "queue": queue, "reported": s.reported, "polls": s.polls,
           "keys": keys, "forwards": s.forwards.len()})
}

/// RP-5 §4.4 `copies`: whether the gateway holds copies placed ahead, and its limits.
fn copies_of(v: &Value) -> Result<Option<station::CopiesSettings>, String> {
    if v.is_null() || v == &Value::Bool(false) || v["on"] == Value::Bool(false) {
        return Ok(None);
    }
    let n = |k: &str| v[k].as_u64().filter(|n| *n > 0);
    match (n("users"), n("days"), n("max_air_bytes")) {
        (Some(users), Some(days), Some(max_air_bytes)) if days <= 60 => {
            Ok(Some(station::CopiesSettings {
                users,
                days,
                max_air_bytes,
            }))
        }
        _ => Err(
            "copies placed ahead: how many users, how many days (at most 60) and the largest \
             message in bytes"
                .into(),
        ),
    }
}

/// The partners, each with how the last call to it went, what waits for it, and when its next
/// window opens, from the gateway lists it keeps (RP-7 §1, §3.2, §5).
fn partners(dir: &std::path::Path) -> Value {
    let settings = Settings::load(dir).ok();
    let s = crate::store::Store::load(dir);
    let me = settings
        .as_ref()
        .map(|x| x.callsign.clone())
        .unwrap_or_default();
    let country = settings
        .as_ref()
        .map(|x| x.country.clone())
        .unwrap_or_default();
    let own = station::identity(dir)
        .ok()
        .and_then(|(_, a)| radiopost::credential::Credential::decode(&a.credential))
        .map(|c| c.body.domain())
        .unwrap_or_default();
    let now = station::now();
    let list: Vec<Value> = settings
        .map(|x| x.partners)
        .unwrap_or_default()
        .iter()
        .map(|p| {
            let state = s.partners.get(&p.callsign).cloned().unwrap_or_default();
            let (records, messages) = crate::forward::outbox(&s, &me, &p.callsign);
            let next = s
                .record_of(&own, &p.callsign)
                .map(|r| crate::forward::windows_of(&r, &country))
                .and_then(|ws| ws.iter().map(|w| w.next(now)).min());
            json!({"callsign": p.callsign, "called": state.called, "said": state.said,
                   "online": state.online, "cursor": state.cursor,
                   "records": records.len(), "messages": messages.len(),
                   "forwards": s.forwards_for(&p.callsign, 0).len(), "next_window": next})
        })
        .collect();
    json!(list)
}

/// The gateway's own windows, each with whether its country's rules let it publish it (RP-7 §5,
/// §5.1).
fn windows(dir: &std::path::Path) -> Value {
    let Ok(s) = Settings::load(dir) else {
        return json!([]);
    };
    json!(
        s.windows
            .iter()
            .map(|w| {
                let mut v = w.record();
                v["why"] = w.refused(&s.country).map_or(Value::Null, Value::from);
                v
            })
            .collect::<Vec<_>>()
    )
}

fn text<'a>(body: &'a Value, name: &str) -> &'a str {
    body[name].as_str().unwrap_or("").trim()
}

#[cfg(test)]
mod tests {
    use super::callsign_ok;

    #[test]
    fn callsigns() {
        for ok in ["KK4ODA-1", "N0CALL", "W4/G4ABC", "KK4ODA"] {
            assert!(callsign_ok(ok), "{ok}");
        }
        for bad in ["", "KK", "kk4oda", "RADIO", "KK4ODA 1"] {
            assert!(!callsign_ok(bad), "{bad}");
        }
    }
}
