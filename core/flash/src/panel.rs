// SPDX-License-Identifier: MIT OR Apache-2.0
//! Flash's window: the page in `app/flash/ui/` and a JSON API under `/api/`, served on the
//! loopback interface, in the shape of RadioPost Gateway's panel.
//!
//! The page has two parts. **Make a stick** scans this computer, lists what it can copy, checks
//! the drive (BitLocker, room) and copies, with a bar. **On this stick**, when Flash runs from
//! a stick, has a tile per program with **Start**, the interface line at the top, and **Eject**,
//! which asks the programs to close and then lets the stick go. At home, from the stick, both
//! show: Make a stick refreshes it.
//!
//! Only this machine's own pages reach it: a request must name the panel's own host, and a
//! change must carry `X-RadioPost: 1`.

use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::interface::{self, Interface};
use crate::launch::{self, Choice};
use crate::recipe;
use crate::scan::{self, Scan};
use crate::stick::{self, Progress, State};
use crate::system::System;

/// The page's files, built into the program; a directory given serves them from disk instead.
const FILES: &[(&str, &str, &str)] = &[
    (
        "/icon.svg",
        "image/svg+xml",
        include_str!("../../../app/flash/ui/icon.svg"),
    ),
    (
        "/",
        "text/html; charset=utf-8",
        include_str!("../../../app/flash/ui/index.html"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_str!("../../../app/flash/ui/app.js"),
    ),
    (
        "/style.css",
        "text/css; charset=utf-8",
        include_str!("../../../app/flash/ui/style.css"),
    ),
];

/// A copy under way, or the last one's end.
#[derive(Debug, Default, Serialize)]
struct Job {
    running: bool,
    drive: String,
    progress: Progress,
    error: Option<String>,
    done: bool,
    #[serde(skip)]
    cancel: Arc<AtomicBool>,
}

/// Flash's panel.
#[derive(Clone)]
pub struct Panel {
    system: Arc<dyn System>,
    /// The stick Flash runs from, when it does.
    stick: Option<PathBuf>,
    ui: Option<PathBuf>,
    addr: SocketAddr,
    scan: Arc<Mutex<Option<Scan>>>,
    /// How far the scan under way has got, for the page to show while it waits.
    looking: Arc<Mutex<Option<scan::Looking>>>,
    job: Arc<Mutex<Job>>,
    /// Eject went through: every program closed and the stick is let go at exit.
    released: Arc<AtomicBool>,
}

impl Panel {
    /// A panel for this computer; `stick` is the stick Flash runs from, if any.
    #[must_use]
    pub fn new(system: Arc<dyn System>, stick: Option<PathBuf>, ui: Option<PathBuf>) -> Panel {
        Panel {
            system,
            stick,
            ui,
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            scan: Arc::default(),
            looking: Arc::default(),
            job: Arc::default(),
            released: Arc::default(),
        }
    }

    /// Whether the member pressed Eject and every program closed: the window may close, and the
    /// stick is let go when it does.
    #[must_use]
    pub fn released(&self) -> bool {
        self.released.load(Ordering::Relaxed)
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
        let path = url.split_once('?').map_or(url.as_str(), |(p, _)| p);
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
        let _ = request.as_reader().take(1 << 20).read_to_string(&mut body);
        let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        // a fault in one request is said on the page, not left as an empty answer
        let answered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.api(&method, path, &body)
        }));
        let (code, value) = match answered {
            Ok(Ok(v)) => (200, v),
            Ok(Err(e)) => (400, json!({"error": e})),
            Err(fault) => {
                let said = fault
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| fault.downcast_ref::<&str>().copied())
                    .unwrap_or("no message");
                (
                    500,
                    json!({"error": format!("RadioPost Flash hit a fault ({path}): {said}")}),
                )
            }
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

    /// Answers one request.
    ///
    /// # Errors
    ///
    /// What the page shows the member.
    pub fn api(&self, method: &Method, path: &str, body: &Value) -> Result<Value, String> {
        match (method, path) {
            (Method::Get, "/api/state") => Ok(self.state()),
            (Method::Post, "/api/scan") => {
                let found = scan::scan_with(self.system.as_ref(), &mut |l| {
                    if let Ok(mut at) = self.looking.lock() {
                        *at = Some(l.clone());
                    }
                });
                *self.looking.lock().map_err(|_| "busy")? = None;
                *self.scan.lock().map_err(|_| "busy")? = Some(found.clone());
                Ok(json!(found))
            }
            (Method::Get, "/api/looking") => Ok(json!(*self.looking.lock().map_err(|_| "busy")?)),
            (Method::Post, "/api/page") => {
                let (_, state) = self.on_stick()?;
                let page = state
                    .programs
                    .get(index_of(body)?)
                    .and_then(|p| recipe::by_id(&p.recipe))
                    .and_then(|r| r.page)
                    .ok_or("this program has no page")?;
                self.system.open_page(page)?;
                Ok(json!({}))
            }
            (Method::Get, "/api/drives") => Ok(self.drives()),
            (Method::Post, "/api/build") => self.build(body),
            (Method::Post, "/api/cancel") => {
                self.job
                    .lock()
                    .map_err(|_| "busy")?
                    .cancel
                    .store(true, Ordering::Relaxed);
                Ok(json!({}))
            }
            (Method::Post, "/api/bitlocker") => {
                let drive = text(body, "drive")?;
                self.system.open_bitlocker(Path::new(&drive))?;
                Ok(json!({}))
            }
            (Method::Post, "/api/choose") => {
                let (root, mut state) = self.on_stick()?;
                state
                    .choices
                    .insert(self.system.computer(), text(body, "key")?);
                state.write(&root).map_err(|e| e.to_string())?;
                Ok(json!({}))
            }
            (Method::Post, "/api/start") => self.start_program(body),
            (Method::Post, "/api/eject") => {
                let (root, state) = self.on_stick()?;
                let asked = launch::ask_all_to_close(self.system.as_ref(), &root, &state);
                Ok(json!({ "asked": asked }))
            }
            (Method::Post, "/api/release") => {
                let (root, state) = self.on_stick()?;
                if !launch::running(self.system.as_ref(), &root, &state).is_empty() {
                    return Err("a program still runs from the stick: close it first".into());
                }
                self.system.eject_after_exit(&root)?;
                self.released.store(true, Ordering::Relaxed);
                Ok(json!({}))
            }
            _ => Err(format!("no {method} {path}")),
        }
    }

    fn on_stick(&self) -> Result<(PathBuf, State), String> {
        let root = self
            .stick
            .clone()
            .ok_or("Flash is not running from a stick")?;
        let state = State::read(&root).ok_or("this stick has no programs from Flash")?;
        Ok((root, state))
    }

    fn state(&self) -> Value {
        let computer = self.system.computer();
        let edition = self.system.edition();
        let job = self.job.lock().map_or(Value::Null, |j| json!(*j));
        let mut out = json!({
            "computer": computer,
            "edition": edition,
            "can_encrypt": stick::can_encrypt(&edition),
            "version": env!("CARGO_PKG_VERSION"),
            "job": job,
            "stick": null,
            "trouble": self.system.trouble(),
            // where this program file is: a stick that is not read says so in the header
            "runs_from": std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)),
        });
        if let Ok((root, state)) = self.on_stick() {
            let interfaces = interface::find(&self.system.devices());
            let choice = launch::choose(&state, &computer, &interfaces);
            let running = launch::running(self.system.as_ref(), &root, &state);
            let programs: Vec<Value> = state
                .programs
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let r = recipe::by_id(&p.recipe);
                    json!({
                        "name": p.name,
                        "version": p.version,
                        "running": running.iter().any(|(j, _)| *j == i),
                        "there": state.exe(&root, p).is_file(),
                        "note": r.and_then(|r| r.note),
                        "page": r.and_then(|r| r.page),
                    })
                })
                .collect();
            out["stick"] = json!({
                "root": root,
                "built_by": state.built_by,
                "refreshed_at": state.refreshed_at,
                "stale": state.stale(stick::now()),
                "home": computer.eq_ignore_ascii_case(&state.built_by),
                "programs": programs,
                "choice": choice,
                "released": self.released(),
            });
        }
        out
    }

    fn drives(&self) -> Value {
        let drives: Vec<Value> = self
            .system
            .drives()
            .into_iter()
            .filter(|d| d.removable)
            .map(|d| {
                let built = State::read(&d.root);
                json!({
                    "root": d.root,
                    "label": d.label,
                    "free": d.free,
                    "size": d.size,
                    "protection": d.protection,
                    "built_by": built.as_ref().map(|s| s.built_by.clone()),
                    "programs": built.map(|s| s.programs.into_iter().map(|p| p.name).collect::<Vec<_>>()),
                })
            })
            .collect();
        json!(drives)
    }

    fn build(&self, body: &Value) -> Result<Value, String> {
        let drive = text(body, "drive")?;
        let unencrypted_ok = body["unencrypted_ok"].as_bool().unwrap_or(false);
        let chosen: Vec<usize> = body["programs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_u64)
                    .filter_map(|v| usize::try_from(v).ok())
                    .collect()
            })
            .unwrap_or_default();
        let scanned = self
            .scan
            .lock()
            .map_err(|_| "busy")?
            .clone()
            .ok_or("scan this computer first")?;
        let picked = stick::with_needs(&scanned.found, &chosen);
        let found: Vec<scan::Found> = picked.iter().map(|&i| scanned.found[i].clone()).collect();
        if found.is_empty() {
            return Err("pick at least one program".into());
        }
        if let Some(f) = found.iter().find(|f| f.refused.is_some()) {
            return Err(f.refused.clone().unwrap_or_default());
        }
        let d = self
            .system
            .drives()
            .into_iter()
            .find(|d| d.root.to_string_lossy().eq_ignore_ascii_case(&drive))
            .ok_or("that drive is gone")?;
        let need: u64 = found.iter().map(|f| f.bytes).sum();
        if let Err(refusal) = stick::check(&d, &self.system.edition(), unencrypted_ok, need) {
            return Ok(json!({ "refused": refusal }));
        }
        let mut job = self.job.lock().map_err(|_| "busy")?;
        if job.running {
            return Err("a copy is under way".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *job = Job {
            running: true,
            drive: drive.clone(),
            cancel: Arc::clone(&cancel),
            ..Job::default()
        };
        drop(job);
        let (system, jobs) = (Arc::clone(&self.system), Arc::clone(&self.job));
        let root = d.root;
        thread::spawn(move || {
            let mut report = |p: &Progress| {
                if let Ok(mut j) = jobs.lock() {
                    j.progress = p.clone();
                }
            };
            let r = stick::build(
                system.as_ref(),
                &root,
                &found,
                unencrypted_ok,
                &mut report,
                &cancel,
            );
            if let Ok(mut j) = jobs.lock() {
                j.running = false;
                j.done = r.is_ok();
                j.error = r.err();
            }
        });
        Ok(json!({ "started": true, "added": picked }))
    }

    fn start_program(&self, body: &Value) -> Result<Value, String> {
        let index = index_of(body)?;
        let (root, mut state) = self.on_stick()?;
        let computer = self.system.computer();
        let interfaces = interface::find(&self.system.devices());
        let here: Option<Interface> = match launch::choose(&state, &computer, &interfaces) {
            Choice::Use { interface } => Some(interface),
            Choice::None => None,
            Choice::Ask { .. } => return Err("pick the radio interface first".into()),
        };
        let mut prepared = launch::prepare(&root, &mut state, here.as_ref())?;
        if let Err(e) = launch::place_window(&root, &state, index) {
            prepared.problems.push(e);
        }
        let pid = launch::start(self.system.as_ref(), &root, &state, index)?;
        let page = state
            .programs
            .get(index)
            .and_then(|p| recipe::by_id(&p.recipe))
            .and_then(|r| r.page);
        if let Some(page) = page {
            let system = Arc::clone(&self.system);
            thread::spawn(move || open_when_up(system.as_ref(), page, PAGE_WAIT));
        }
        Ok(json!({ "pid": pid, "prepared": prepared }))
    }
}

/// How long a program that serves its page has to answer before Flash stops waiting to open it:
/// from a slow stick Graywolf takes a while to start.
const PAGE_WAIT: Duration = Duration::from_secs(120);

/// Opens a program's page in the browser once something answers at its address, or gives up
/// after `wait` (the tile's button still opens it). Says whether it opened it.
fn open_when_up(system: &dyn System, page: &str, wait: Duration) -> bool {
    let Some(addr) = page
        .strip_prefix("http://")
        .and_then(|rest| rest.split('/').next())
        .and_then(|a| a.parse::<SocketAddr>().ok())
    else {
        return false;
    };
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok() {
            return system.open_page(page).is_ok();
        }
        thread::sleep(Duration::from_millis(500));
    }
    false
}

fn index_of(body: &Value) -> Result<usize, String> {
    body["program"]
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| "which program?".to_owned())
}

fn text(body: &Value, key: &str) -> Result<String, String> {
    body[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("no {key}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Drive, Fake, Protection};
    use crate::testing::{tempdir, touch, write};

    #[test]
    fn a_page_opens_once_its_program_answers_and_not_before() {
        let fake = Fake::default();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let up = format!("http://{}", listener.local_addr().expect("its address"));
        assert!(open_when_up(&fake, &up, Duration::from_secs(5)));
        drop(listener);
        // nothing answers there now: it gives up and opens nothing
        assert!(!open_when_up(&fake, &up, Duration::from_millis(700)));
        assert_eq!(fake.log.lock().expect("log").pages, [up]);
    }

    #[test]
    fn a_stick_is_made_then_its_programs_start() {
        let dir = tempdir("panel");
        let c = dir.join("C");
        touch(&c.join("VARA/VARA.exe"), 100);
        write(
            &c.join("VARA/VARA.ini"),
            "In=Microphone (USB Audio CODEC)\r\n",
        );
        let stick_root = dir.join("E");
        std::fs::create_dir_all(&stick_root).expect("stick");
        let mut fake = Fake::default();
        fake.folders.insert("SystemDrive".into(), c);
        fake.edition = "Windows 11 Pro".into();
        fake.computer = "HOME".into();
        fake.devices = crate::interface::tests::ftdx10_home();
        fake.drives.push(Drive {
            root: stick_root.clone(),
            removable: true,
            free: Some(1 << 30),
            protection: Protection::Off,
            ..Drive::default()
        });
        let fake = Arc::new(fake);
        let home = Panel::new(fake.clone(), None, None);
        let drive = stick_root.to_string_lossy().into_owned();
        assert!(
            home.api(
                &Method::Post,
                "/api/build",
                &json!({"drive": drive, "programs": [0]})
            )
            .is_err(),
            "scan first"
        );
        let found = home
            .api(&Method::Post, "/api/scan", &Value::Null)
            .expect("scanned");
        assert_eq!(found["found"][0]["recipe"], "vara-hf");
        let refused = home
            .api(
                &Method::Post,
                "/api/build",
                &json!({"drive": drive, "programs": [0]}),
            )
            .expect("answered");
        assert_eq!(refused["refused"]["why"], "not_encrypted");
        let drives = home
            .api(&Method::Get, "/api/drives", &Value::Null)
            .expect("drives");
        assert_eq!(drives[0]["protection"], "off");

        // the laptop: BitLocker on, the copy made there for the test's sake
        let laptop = Fake {
            computer: "LAPTOP".into(),
            edition: "Windows 11 Enterprise".into(),
            devices: crate::interface::tests::digirig_laptop(),
            ..Fake::default()
        };
        let cancel = AtomicBool::new(false);
        let scanned = scan::scan(fake.as_ref());
        stick::build(
            fake.as_ref(),
            &stick_root,
            &scanned.found,
            false,
            &mut |_| {},
            &cancel,
        )
        .expect("built");
        let laptop = Arc::new(laptop);
        let away = Panel::new(laptop.clone(), Some(stick_root.clone()), None);
        let state = away
            .api(&Method::Get, "/api/state", &Value::Null)
            .expect("state");
        assert_eq!(state["stick"]["programs"][0]["name"], "VARA HF");
        assert_eq!(state["stick"]["choice"]["is"], "use");
        assert_eq!(state["stick"]["home"], false);
        away.api(&Method::Post, "/api/start", &json!({"program": 0}))
            .expect("started");
        let ini = std::fs::read_to_string(stick_root.join("Programs/VARA/VARA.ini")).expect("ini");
        assert_eq!(ini, "In=Microphone (USB Audio Device)\r\n");
        assert!(
            away.api(&Method::Post, "/api/release", &Value::Null)
                .is_err(),
            "VARA runs"
        );
        let asked = away
            .api(&Method::Post, "/api/eject", &Value::Null)
            .expect("asked");
        assert_eq!(asked["asked"], 1);
        away.api(&Method::Post, "/api/release", &Value::Null)
            .expect("released");
        assert!(away.released());
    }
}
