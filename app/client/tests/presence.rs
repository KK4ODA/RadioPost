// SPDX-License-Identifier: MIT OR Apache-2.0
//! The app's connection to Aether between calls (`presence`), against a stand-in for Aether's
//! control API on a real socket: the panel names the app there once the page says its modem is
//! Aether, claims nothing, comes back after Aether restarts, finds an Aether started late, leaves
//! other modems alone, and closes when the program leaves.
//!
//! Asked for on 2026-11-13: with the app open and idle, Aether's header said "calls to KK4ODA-1 not
//! answered", since the app held no connection between calls.

mod common;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use radiopost_client::panel::Panel;
use radiopost_client::presence::Presence;
use radiopost_client::session;
use serde_json::{Value, json};
use socket2::{Domain, Socket, Type};
use tungstenite::Message;

use common::scratch;

/// A port of this machine that refuses every connection, as one with no Aether on it does, and
/// that nothing else can take while the socket is kept: bound, not listening. A port that is only
/// freed (a listener bound and dropped) can be given to another test's listener in between.
fn refusing_port() -> (Socket, SocketAddr) {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).expect("a socket");
    socket
        .bind(&SocketAddr::from(([127, 0, 0, 1], 0)).into())
        .expect("a port");
    let at = socket
        .local_addr()
        .expect("bound")
        .as_socket()
        .expect("an IP address");
    (socket, at)
}

/// What the stand-in Aether saw: a request on a connection, or the connection's end.
#[derive(Debug)]
enum Seen {
    Asked {
        connection: usize,
        method: String,
        params: Value,
    },
    Closed(usize),
}

/// A stand-in Aether: it answers what the adapter asks as Aether's control API does, and its
/// connections can be cut, as a restart cuts them.
struct Aether {
    url: String,
    seen: Receiver<Seen>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

fn answer(request: &Value) -> Value {
    let id = request["id"].clone();
    let result = match request["method"].as_str().unwrap_or("") {
        "status" => json!({"version": "0.2.0-beta.159", "state": "idle", "owner": null,
                           "channel_busy": false, "claims": [], "programs": []}),
        "capabilities" => json!({"bandwidth_hz": 2300, "bandwidths_hz": [2300, 500]}),
        "hello" => json!({"id": 1, "app": request["params"]["app"]}),
        _ => json!({}),
    };
    json!({"id": id, "ok": true, "result": result})
}

/// As [`answer`], from an Aether whose station scans 7.101 and 3.583 MHz for a gateway on the
/// same station, its radio on the first (its `status.scan`, ADR-0129).
fn answer_scanning(request: &Value) -> Value {
    let mut a = answer(request);
    if request["method"] == "status" {
        let r = &mut a["result"];
        r["can_tune"] = json!(true);
        r["frequency_hz"] = json!(7_101_000);
        r["scan"] = json!({"dials": [7_101_000, 3_583_000]});
    }
    a
}

/// As [`answer`], from an Aether HF station whose keying can tune its radio, on 7.101 MHz.
fn answer_tunable(request: &Value) -> Value {
    let mut a = answer(request);
    if request["method"] == "status" {
        let r = &mut a["result"];
        r["can_tune"] = json!(true);
        r["frequency_hz"] = json!(7_101_000);
    }
    a
}

/// The stand-in of [`answering_until_hung`] answers nothing while this is set.
static HUNG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// As [`answer`], from an Aether that answers nothing while [`HUNG`] is set: its run loop stuck,
/// its sockets open.
fn answering_until_hung(request: &Value) -> Value {
    if HUNG.load(std::sync::atomic::Ordering::SeqCst) {
        Value::Null
    } else {
        answer(request)
    }
}

fn serve(stream: TcpStream, connection: usize, seen: &Sender<Seen>, answer: fn(&Value) -> Value) {
    let Ok(mut ws) = tungstenite::accept(stream) else {
        return;
    };
    loop {
        match ws.read() {
            Ok(Message::Text(text)) => {
                let request: Value = serde_json::from_str(&text).expect("JSON");
                let _ = seen.send(Seen::Asked {
                    connection,
                    method: request["method"].as_str().unwrap_or("").to_owned(),
                    params: request["params"].clone(),
                });
                let answered = answer(&request);
                // a stand-in that hangs answers nothing, and closes nothing
                if !answered.is_null() && ws.send(Message::text(answered.to_string())).is_err() {
                    break;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }
    let _ = seen.send(Seen::Closed(connection));
}

impl Aether {
    fn on(listener: TcpListener) -> Aether {
        Aether::answering(listener, answer)
    }

    /// A stand-in whose answers are `answer`'s.
    fn answering(listener: TcpListener, answer: fn(&Value) -> Value) -> Aether {
        let url = format!("ws://{}/v1", listener.local_addr().expect("bound"));
        let (tx, seen) = mpsc::channel();
        let open = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&open);
        thread::spawn(move || {
            for (n, stream) in listener.incoming().flatten().enumerate() {
                if let Ok(copy) = stream.try_clone() {
                    kept.lock().expect("open").push(copy);
                }
                let tx = tx.clone();
                thread::spawn(move || serve(stream, n + 1, &tx, answer));
            }
        });
        Aether { url, seen, open }
    }

    fn start() -> Aether {
        Aether::on(TcpListener::bind("127.0.0.1:0").expect("a port"))
    }

    /// Cuts every connection, as Aether does when it restarts (its Setup saved).
    fn restart(&self) {
        for s in self.open.lock().expect("open").drain(..) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }

    /// The next thing seen that `wanted` picks, within `wait`; what was seen before it is dropped
    /// into `before`.
    fn until(
        &self,
        wait: Duration,
        before: &mut Vec<Seen>,
        wanted: impl Fn(&Seen) -> bool,
    ) -> Option<Seen> {
        let deadline = Instant::now() + wait;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match self.seen.recv_timeout(left) {
                Ok(s) if wanted(&s) => return Some(s),
                Ok(s) => before.push(s),
                Err(_) => break,
            }
        }
        None
    }

    /// The next `hello`: its connection and the name it gave.
    fn hello(&self, wait: Duration, before: &mut Vec<Seen>) -> Option<(usize, String)> {
        match self.until(
            wait,
            before,
            |s| matches!(s, Seen::Asked { method, .. } if method == "hello"),
        )? {
            Seen::Asked {
                connection, params, ..
            } => Some((connection, params["app"].as_str().unwrap_or("").to_owned())),
            Seen::Closed(_) => None,
        }
    }
}

fn claims(seen: &[Seen]) -> usize {
    seen.iter()
        .filter(|s| matches!(s, Seen::Asked { method, .. } if method == "claim"))
        .count()
}

/// The panel's `POST /api/modem`, as the page sends it from its Modem box.
fn tell_modem(at: SocketAddr, adapter: &str) {
    let body = json!({"adapter": adapter}).to_string();
    let mut s = TcpStream::connect(at).expect("the panel");
    write!(
        s,
        "POST /api/modem HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-RadioPost: 1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        at.port(),
        body.len()
    )
    .expect("sent");
    let mut text = String::new();
    s.read_to_string(&mut text).expect("an answer");
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
}

#[test]
fn the_app_is_named_on_aether_between_calls_and_claims_nothing() {
    let dir = scratch("presence-named");
    let aether = Aether::start();
    let panel =
        Panel::new(&dir.join("facundo"), None).retrying_aether_every(Duration::from_millis(200));
    let at = panel.clone().start("127.0.0.1:0").expect("a port");
    let mut seen = Vec::new();
    // nothing until the page says which modem
    assert_eq!(aether.hello(Duration::from_millis(600), &mut seen), None);
    tell_modem(at, &aether.url);
    let (first, app) = aether
        .hello(Duration::from_secs(5), &mut seen)
        .expect("the app says hello");
    assert_eq!(app, session::app_name(), "the name its calls claim under");

    // held, with nothing claimed
    assert!(
        aether
            .until(Duration::from_millis(800), &mut seen, |s| matches!(
                s,
                Seen::Closed(_)
            ))
            .is_none(),
        "the connection is held: {seen:?}"
    );
    assert_eq!(claims(&seen), 0, "{seen:?}");

    // Aether restarts: the app says hello again on a new connection
    aether.restart();
    let (second, app) = aether
        .hello(Duration::from_secs(5), &mut seen)
        .expect("again after a restart");
    assert!(second > first);
    assert_eq!(app, session::app_name());

    // the program leaves: the connection closes, and Aether hears it
    panel.leave();
    assert!(
        aether
            .until(
                Duration::from_secs(5),
                &mut seen,
                |s| matches!(s, Seen::Closed(c) if *c == second)
            )
            .is_some(),
        "the connection closed when the app left: {seen:?}"
    );
    assert_eq!(claims(&seen), 0, "{seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_aether_started_after_the_app_is_found() {
    let dir = scratch("presence-late");
    // Aether's port, held until it starts
    let (held, port) = refusing_port();
    let presence = Presence::new(&dir.join("facundo")).retrying_every(Duration::from_millis(200));
    presence.start();
    presence.set_modem(&format!("ws://{port}/v1"));
    thread::sleep(Duration::from_millis(700));
    // Aether starts on it: the socket that held it listens
    held.listen(128).expect("listening on the same port");
    let aether = Aether::on(TcpListener::from(held));
    let mut seen = Vec::new();
    assert!(
        aether.hello(Duration::from_secs(5), &mut seen).is_some(),
        "found once it runs"
    );
    presence.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_modem_or_conformance_mode_holds_no_connection() {
    let dir = scratch("presence-other");
    let home = dir.join("facundo");
    std::fs::create_dir_all(&home).expect("a home");
    // an RPMI adapter that is not Aether: it may serve one host at a time (RP-4 §3)
    let adapter = TcpListener::bind("127.0.0.1:0").expect("a port");
    adapter.set_nonblocking(true).expect("non-blocking");
    let presence = Presence::new(&home).retrying_every(Duration::from_millis(200));
    presence.start();
    presence.set_modem(&adapter.local_addr().expect("bound").to_string());
    thread::sleep(Duration::from_millis(800));
    assert!(
        adapter.accept().is_err(),
        "a connection to a modem that is not Aether"
    );

    // Aether, in conformance mode: the client reaches only the test adapter
    let aether = Aether::start();
    std::fs::write(home.join("conformance"), "127.0.0.1:9").expect("conformance mode");
    presence.set_modem(&aether.url);
    let mut seen = Vec::new();
    assert_eq!(aether.hello(Duration::from_millis(800), &mut seen), None);
    // and out of it, Aether names the app
    std::fs::remove_file(home.join("conformance")).expect("out of it");
    assert!(aether.hello(Duration::from_secs(5), &mut seen).is_some());
    // a call to another modem moves the app off Aether
    presence.set_modem("127.0.0.1:9");
    assert!(
        aether
            .until(Duration::from_secs(3), &mut seen, |s| matches!(
                s,
                Seen::Closed(_)
            ))
            .is_some(),
        "left Aether: {seen:?}"
    );
    presence.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The page's `POST` of `body` to `path`: the status line's code and the body as JSON.
fn post(at: SocketAddr, path: &str, body: &Value) -> (u16, Value) {
    let body = body.to_string();
    let mut s = TcpStream::connect(at).expect("the panel");
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-RadioPost: 1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        at.port(),
        body.len()
    )
    .expect("sent");
    let mut text = String::new();
    s.read_to_string(&mut text).expect("an answer");
    let status = text[9..12].parse().expect("a status");
    let json = text.split("\r\n\r\n").nth(1).unwrap_or("");
    (status, serde_json::from_str(json).expect("JSON"))
}

/// The channel in the call box as the page opens (2026-11-30) is not tuned on a station whose
/// gateway scans: the tune would end the scan (RP-4 §4.2), and the operator did not ask for it.
/// The page is told `with_scan` and why; Aether is asked for no `frequency.set`. A channel the
/// operator picks is tuned as before.
#[test]
fn a_tune_as_the_page_opens_leaves_a_gateways_scan_alone() {
    let dir = scratch("presence-scan");
    std::fs::create_dir_all(dir.join("facundo")).expect("a home");
    let aether = Aether::answering(
        TcpListener::bind("127.0.0.1:0").expect("a port"),
        answer_scanning,
    );
    let at = Panel::new(&dir.join("facundo"), None)
        .start("127.0.0.1:0")
        .expect("a port");
    let (status, said) = post(
        at,
        "/api/tune",
        &json!({"adapter": aether.url, "dial_hz": 7_083_000, "at_start": true}),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        said,
        json!({"tuned": "with_scan", "dial_hz": 7_083_000, "tone": true,
               "said": "the station scans 7.101, 3.583 MHz for its gateway: the radio stays \
                        with the scan, not on 7.083 MHz"})
    );
    let mut seen = Vec::new();
    let set = aether.until(
        Duration::from_millis(500),
        &mut seen,
        |s| matches!(s, Seen::Asked { method, .. } if method == "frequency.set"),
    );
    assert!(set.is_none(), "the scan was ended: {seen:?}");

    // picked by the operator, the channel is tuned all the same
    let (_, picked) = post(
        at,
        "/api/tune",
        &json!({"adapter": aether.url, "dial_hz": 7_083_000}),
    );
    let set = aether.until(
        Duration::from_secs(5),
        &mut seen,
        |s| matches!(s, Seen::Asked { method, .. } if method == "frequency.set"),
    );
    assert!(set.is_some(), "a pick tunes: {picked} {seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An FM channel's dial never goes to an HF modem (2027-01-01: the client tuned for a
/// 145.530 MHz Aether FM channel through the Aether HF radio, and its FTDX10 refused it twice).
/// The page is told why, in words that name the modem the channel needs; Aether is asked for no
/// `frequency.set`. An HF dial is tuned as before.
#[test]
fn an_fm_channel_is_not_tuned_on_an_hf_modem() {
    let dir = scratch("presence-air");
    std::fs::create_dir_all(dir.join("facundo")).expect("a home");
    let aether = Aether::answering(
        TcpListener::bind("127.0.0.1:0").expect("a port"),
        answer_tunable,
    );
    let at = Panel::new(&dir.join("facundo"), None)
        .start("127.0.0.1:0")
        .expect("a port");
    for at_start in [true, false] {
        let (status, said) = post(
            at,
            "/api/tune",
            &json!({"adapter": aether.url, "dial_hz": 145_530_000, "at_start": at_start}),
        );
        assert_ne!(status, 200, "{said}");
        let why = said.to_string();
        assert!(
            why.contains("145.530 MHz is not an HF dial, and the modem is Aether HF"),
            "{why}"
        );
    }
    let mut seen = Vec::new();
    let set = aether.until(
        Duration::from_millis(500),
        &mut seen,
        |s| matches!(s, Seen::Asked { method, .. } if method == "frequency.set"),
    );
    assert!(set.is_none(), "the FM dial reached the radio: {seen:?}");

    let (_, picked) = post(
        at,
        "/api/tune",
        &json!({"adapter": aether.url, "dial_hz": 7_083_000}),
    );
    let set = aether.until(
        Duration::from_secs(5),
        &mut seen,
        |s| matches!(s, Seen::Asked { method, .. } if method == "frequency.set"),
    );
    assert!(set.is_some(), "an HF dial tunes: {picked} {seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the app's connection between calls sees of the modem (2026-12-29: the client did not
/// know what went on with the modem): an Aether that is not there does not answer, with why; one
/// that answers does; one that stops answering with its socket open is found within the next
/// `status` ask and its 10 s, and answers again once it comes back.
#[test]
fn the_connection_between_calls_says_whether_the_modem_answers() {
    let dir = scratch("presence-seen");
    let (_held, port) = refusing_port();
    let presence = Presence::new(&dir.join("facundo")).retrying_every(Duration::from_millis(200));
    presence.start();
    assert_eq!(
        presence.seen(),
        None,
        "nothing known before a modem is named"
    );

    let wait_for = |what: &str, ok: &dyn Fn(&radiopost_client::presence::Seen) -> bool, secs| {
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            let seen = presence.seen();
            if seen.as_ref().is_some_and(ok) {
                return seen.expect("seen");
            }
            assert!(Instant::now() < deadline, "never {what}: {seen:?}");
            thread::sleep(Duration::from_millis(50));
        }
    };

    let nobody = format!("ws://{port}/v1");
    presence.set_modem(&nobody);
    let down = wait_for("not answering", &|s| !s.answers, 5);
    assert_eq!(down.modem, nobody);
    assert!(down.why.is_some(), "{down:?}");
    assert!(!down.busy);

    let aether = Aether::answering(
        TcpListener::bind("127.0.0.1:0").expect("a port"),
        answering_until_hung,
    );
    presence.set_modem(&aether.url);
    let up = wait_for("answering", &|s| s.answers && s.modem == aether.url, 5);
    assert!(!up.busy, "{up:?}");

    HUNG.store(true, std::sync::atomic::Ordering::SeqCst);
    let hung = wait_for("not answering after the hang", &|s| !s.answers, 50);
    assert!(
        hung.why
            .as_deref()
            .is_some_and(|w| w.contains("does not answer")),
        "{hung:?}"
    );
    HUNG.store(false, std::sync::atomic::Ordering::SeqCst);
    wait_for("answering again", &|s| s.answers, 15);
    presence.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
