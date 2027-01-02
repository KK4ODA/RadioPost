// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the gateway's tests share: a post office on a port of its own, clients' homes it issued
//! credentials for, the loopback adapter with a user's station and the gateway's, and messages.

#![allow(dead_code, reason = "each test file uses some of these")]

use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ed25519_dalek::SigningKey;
use radiopost::credential::{PostOfficeKey, flags};
use radiopost_client::compose::Draft;
use radiopost_client::store::Store;
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use rpmi::channel::{Channel, StationConfig};
use rpmi::tcp::Server;
use rpmi::wire::Caps;
use serde_json::json;

pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("radiopost-gw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    dir
}

pub fn key() -> SigningKey {
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).expect("random numbers");
    SigningKey::from_bytes(&seed)
}

/// The post office for `test.example`, serving on a port of its own, at a base URL that is that
/// port (what the gateway signs and the post office checks).
pub fn post_office(dir: &Path) -> (Arc<Running>, String, SigningKey) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let at = listener.local_addr().expect("an address");
    post_office_at(dir, listener, &format!("http://{at}"))
}

/// A link to the Internet that can be cut: a TCP proxy to `target`, which refuses connections and
/// breaks those open while it is cut.
pub struct Internet {
    /// Where it listens.
    pub at: SocketAddr,
    cut: Arc<AtomicBool>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

impl Internet {
    pub fn new(target: SocketAddr) -> Internet {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = listener.local_addr().expect("an address");
        let cut = Arc::new(AtomicBool::new(false));
        let open: Arc<Mutex<Vec<TcpStream>>> = Arc::default();
        let (c, o) = (cut.clone(), open.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if c.load(Ordering::Relaxed) {
                    let _ = stream.shutdown(Shutdown::Both);
                    continue;
                }
                let Ok(far) = TcpStream::connect(target) else {
                    continue;
                };
                let mut keep = o.lock().unwrap_or_else(PoisonError::into_inner);
                for s in [&stream, &far] {
                    if let Ok(clone) = s.try_clone() {
                        keep.push(clone);
                    }
                }
                drop(keep);
                for (mut from, mut to) in [
                    (
                        stream.try_clone().expect("a stream"),
                        far.try_clone().expect("a stream"),
                    ),
                    (far, stream),
                ] {
                    std::thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Write);
                    });
                }
            }
        });
        Internet { at, cut, open }
    }

    /// The Internet is down: connections refused, and those open broken.
    pub fn cut(&self) {
        self.cut.store(true, Ordering::Relaxed);
        for s in self
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
        {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    /// The Internet is back.
    pub fn restore(&self) {
        self.cut.store(false, Ordering::Relaxed);
    }
}

/// The post office for `test.example`, listening on `listener`, at the base URL `base` (a proxy in
/// front of it, when the tests cut the Internet). The test binds the port and keeps it: a port let
/// go and bound again later can be taken in between by a test running alongside.
pub fn post_office_at(
    dir: &Path,
    listener: TcpListener,
    base: &str,
) -> (Arc<Running>, String, SigningKey) {
    post_office_of(dir, listener, base, "test.example")
}

/// The post office for `domain`, on a port of its own: a second post office, for a gateway that
/// moves from one to another.
pub fn post_office_for(dir: &Path, domain: &str) -> (Arc<Running>, String, SigningKey) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let at = listener.local_addr().expect("an address");
    post_office_of(dir, listener, &format!("http://{at}"), domain)
}

fn post_office_of(
    dir: &Path,
    listener: TcpListener,
    base: &str,
    domain: &str,
) -> (Arc<Running>, String, SigningKey) {
    let base = base.to_owned();
    std::fs::create_dir_all(dir).expect("a directory");
    let files = Files::new(dir);
    let key = key();
    files
        .write("key.hex", &radiopost::cbor::hex(&key.to_bytes()))
        .expect("written");
    let settings = Settings {
        domains: vec![domain.into()],
        base_url: base.clone(),
        listen: listener.local_addr().expect("an address").to_string(),
        admin: "127.0.0.1:0".into(),
        info: Info {
            operator: "KK4ODA".into(),
            contact: format!("postmaster@{domain}"),
            country: "US".into(),
            max_air_bytes: 65_536,
            max_email_bytes: 10_485_760,
            gateways: "any".into(),
            mail: json!({}),
            updated: 0,
            not_before: 0,
            not_after: u64::MAX,
            post_offices: Vec::new(),
            applications: None,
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
        operators: Vec::new(),
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes: radiopost_postoffice::mailboxes::MailboxSettings::default(),
        health: radiopost_postoffice::serve::HealthSettings::default(),
        mail_server: true,
        compress: true,
    };
    files
        .write(
            "config.json",
            &serde_json::to_string(&settings).expect("JSON"),
        )
        .expect("written");
    let running = Arc::new(Running::load(dir, serve::system_draw()).expect("loaded"));
    serve::serve_on(running.clone(), listener, "127.0.0.1:0").expect("serving");
    (running, base, key)
}

/// A client's home with a fresh device key, a credential the post office issued for it, and
/// that post office's key trusted.
pub fn client(
    home: &Path,
    running: &Running,
    po_key: &SigningKey,
    address: &str,
    call: &str,
) -> Store {
    let store = Store::open(home).expect("a home");
    let device = key();
    store.set_device(&device).expect("kept");
    let credential = {
        let mut office = running.office();
        office.at(serve::now());
        office.issue(
            address,
            call,
            device.verifying_key().to_bytes(),
            flags::SEND | flags::RECEIVE,
        )
    };
    store
        .set_credential(&credential)
        .expect("a credential for this key");
    store
        .add_trust(
            "test.example",
            &PostOfficeKey {
                public: po_key.verifying_key().to_bytes(),
                not_before: 0,
                not_after: u64::MAX,
            },
        )
        .expect("trusted");
    store
}

/// The loopback adapter (RP-4 §9.4) with the user's station and the gateway's.
pub fn loopback() -> (Server, SocketAddr, SocketAddr) {
    loopback_dialled(None)
}

/// [`loopback`], the gateway's radio on `dial_hz` and able to tune (RP-4 §4.1) when it is given,
/// and its modem shared, so that a test can turn its knob as another program.
pub fn loopback_dialled(dial_hz: Option<u64>) -> (Server, SocketAddr, SocketAddr) {
    loopback_with(dial_hz, false)
}

/// [`loopback_dialled`], the gateway's modem able to scan (RP-4 §4.2) and both modems to keep a
/// call going as long as asked.
pub fn loopback_scanning(dial_hz: u64) -> (Server, SocketAddr, SocketAddr) {
    loopback_with(Some(dial_hz), true)
}

fn loopback_with(dial_hz: Option<u64>, scans: bool) -> (Server, SocketAddr, SocketAddr) {
    let caps = Caps {
        bandwidths: vec![2300],
        max_links: 1,
        delivery: true,
        broadcast: true,
        quality: false,
        busy: true,
        regulatory: false,
        max_queue: 65_536,
        shared: false,
        dial: false,
        scan: false,
        call_s: scans,
        tone: false,
        heard: false,
        beacon: false,
        position: false,
        arriving: false,
        via: 0,
        scan_bandwidths: false,
        check: false,
    };
    let station = |name: &str, prefix: &str| StationConfig {
        name: name.into(),
        modem: "the loopback adapter".into(),
        caps: caps.clone(),
        prefix: prefix.into(),
        frame_bytes: 128,
        dial_hz: None,
    };
    let mut ch = Channel::new();
    let user = ch.add_station(station("WD5EMA", "u"));
    let gateway = ch.add_station(StationConfig {
        caps: Caps {
            dial: dial_hz.is_some(),
            shared: dial_hz.is_some(),
            scan: scans,
            ..caps.clone()
        },
        dial_hz,
        ..station("KK4ODA-1", "g")
    });
    let server = Server::new(ch, Duration::from_secs(10));
    let at_user = server.listen(user, "127.0.0.1:0").expect("a port");
    let at_gateway = server.listen(gateway, "127.0.0.1:0").expect("a port");
    (server, at_user, at_gateway)
}

pub fn draft(from: &str, to: &str, subject: &str, body: &str) -> radiopost::message::Message {
    Draft {
        from: from.into(),
        to: vec![to.into()],
        cc: Vec::new(),
        date: serve::now(),
        subject: subject.into(),
        body: body.into(),
        files: Vec::new(),
        priority: 0,
        reply_to: None,
        form: None,
    }
    .message()
    .expect("a message")
}
