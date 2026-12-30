// SPDX-License-Identifier: MIT OR Apache-2.0
//! The client's panel and its API: the guards that keep other pages out, composing, and a call
//! carried from the panel to a station listening on the loopback adapter.

mod common;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use radiopost_client::panel::Panel;
use radiopost_client::session::{self, Options};
use serde_json::{Value, json};

use common::{
    loopback, loopback_dialled, loopback_named, loopback_with, message, scratch, store_for,
};

/// One HTTP exchange: the status and the body.
fn http(
    at: SocketAddr,
    method: &str,
    path: &str,
    host: &str,
    marked: bool,
    body: &Value,
) -> (u16, String) {
    let mut s = TcpStream::connect(at).expect("the panel");
    let body = if method == "POST" {
        body.to_string()
    } else {
        String::new()
    };
    let mark = if marked { "X-RadioPost: 1\r\n" } else { "" };
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{mark}Content-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("sent");
    let mut answer = Vec::new();
    s.read_to_end(&mut answer).expect("an answer");
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a head");
    let head = String::from_utf8_lossy(&answer[..split]).to_ascii_lowercase();
    let status = head[9..12].parse().expect("a status");
    let mut body = answer[split + 4..].to_vec();
    // a long answer (over 32 kB: the forms) comes in chunks
    if head.contains("transfer-encoding: chunked") {
        body = unchunked(&body);
    }
    (status, String::from_utf8(body).expect("UTF-8"))
}

/// A chunked body's bytes (RFC 9112 §7.1): each chunk's size in hex on a line, then the chunk.
fn unchunked(mut rest: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let eol = rest.windows(2).position(|w| w == b"\r\n").expect("a size");
        let size_text = String::from_utf8_lossy(&rest[..eol]);
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
            .expect("a size in hex");
        if size == 0 {
            return out;
        }
        out.extend_from_slice(&rest[eol + 2..eol + 2 + size]);
        rest = &rest[eol + 4 + size..];
    }
}

struct Client {
    at: SocketAddr,
}

impl Client {
    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.at.port())
    }

    fn get(&self, path: &str) -> Value {
        let (status, body) = http(self.at, "GET", path, &self.host(), false, &Value::Null);
        assert_eq!(status, 200, "{path}: {body}");
        serde_json::from_str(&body).expect("JSON")
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let (status, text) = http(self.at, "POST", path, &self.host(), true, body);
        let v: Value = serde_json::from_str(&text).map_err(|_| text.clone())?;
        if status == 200 {
            Ok(v)
        } else {
            Err(v["error"].as_str().unwrap_or("").to_owned())
        }
    }
}

#[test]
fn the_panel_keeps_other_pages_out() {
    let dir = scratch("panel-guards");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let at = Panel::new(&dir.join("facundo"), None)
        .start("127.0.0.1:0")
        .expect("a port");
    let host = format!("127.0.0.1:{}", at.port());
    let (status, page) = http(at, "GET", "/", &host, false, &Value::Null);
    assert_eq!(status, 200);
    assert!(page.contains("<title>RadioPost</title>"));
    let (status, icon) = http(at, "GET", "/icon.svg", &host, false, &Value::Null);
    assert_eq!((status, icon.starts_with("<svg")), (200, true), "the icon");
    // what the page marks hidden stays hidden whatever display a class gives it: the update notice
    // (`.update`, a flex box) showed empty with a blank button until this rule
    let (status, style) = http(at, "GET", "/style.css", &host, false, &Value::Null);
    assert_eq!(status, 200, "the stylesheet");
    assert!(
        style.contains("[hidden] { display: none !important; }"),
        "the stylesheet lets a class show what is hidden"
    );
    // a page that rebinds its own name to this address is refused
    let (status, _) = http(
        at,
        "GET",
        "/api/state",
        "evil.example:80",
        false,
        &Value::Null,
    );
    assert_eq!(status, 403, "another host");
    // a change without the panel's header is refused, so another site's form cannot make one
    let compose = json!({"to": "ana@hampost.org", "subject": "x", "body": "y"});
    let (status, _) = http(at, "POST", "/api/compose", &host, false, &compose);
    assert_eq!(status, 403, "no X-RadioPost");
    let c = Client { at };
    assert_eq!(
        c.get("/api/state")["counts"]["outbox"],
        0,
        "nothing was written"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Aether in the barn, RadioPost in the house: the Token box keeps the token an Aether on another
/// computer asks for, says it is kept, never sends it back, and removes it when sent empty. Aether
/// on this computer gets no Token box.
#[test]
fn a_token_is_kept_for_an_aether_on_another_computer() {
    let dir = scratch("panel-token");
    let base = dir.join("facundo");
    store_for(&base, "device:facundo", "facundo");
    let at = Panel::new(&base, None)
        .start("127.0.0.1:0")
        .expect("a port");
    let c = Client { at };
    let modem = |body: Value| c.post("/api/modem", &body);
    let here = "ws://127.0.0.1:8515/v1";
    assert_eq!(
        modem(json!({"adapter": here})).expect("taken")["token"],
        Value::Null,
        "no Token box for Aether on this computer"
    );
    // an address for documentation (RFC 5737, TEST-NET-1), standing for the barn computer
    let barn = "ws://192.0.2.20:8515/v1";
    assert_eq!(
        modem(json!({"adapter": barn})).expect("taken")["token"],
        false
    );
    let kept = modem(json!({"adapter": barn, "token": "s3cret"})).expect("kept");
    assert_eq!(kept["token"], true);
    assert!(!kept.to_string().contains("s3cret"), "never sent back");
    let tokens = radiopost_client::tokens::Tokens::in_dir(&base);
    assert_eq!(tokens.token_for(barn).as_deref(), Some("s3cret"));
    assert!(
        modem(json!({"adapter": here, "token": "x"}))
            .expect_err("refused")
            .contains("asks a program on its own computer for no token")
    );
    assert_eq!(
        modem(json!({"adapter": barn, "token": ""})).expect("removed")["token"],
        false
    );
    assert_eq!(tokens.token_for(barn), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a user types in To and Cc: a name with its address in angle brackets, a quoted name with
/// a comma in it, and semicolons between them; the message holds the addresses alone.
#[test]
fn addresses_typed_with_names_are_read_as_addresses() {
    let dir = scratch("panel-addresses");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let named = c
        .post(
            "/api/compose",
            &json!({"to": r#"Maria Perez <maria@Example.com>; "Lopez, Ana" <ana@hampost.org>"#,
                    "cc": "eoc@radiopost.org", "subject": "x", "body": "y"}),
        )
        .expect("composed")["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    let m = c.get(&format!("/api/message?id={named}"));
    assert_eq!(
        m["to"],
        json!(["maria@example.com", "ana@hampost.org"]),
        "{m}"
    );
    assert_eq!(m["cc"], json!(["eoc@radiopost.org"]), "{m}");
    assert_eq!(c.get("/api/state")["counts"]["outbox"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_message_written_and_carried_from_the_panel() {
    let dir = scratch("panel-call");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let mut ana = store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let state = c.get("/api/state");
    assert_eq!(state["me"]["address"], "facundo@radiopost.org");
    assert_eq!(state["trusted"], json!(["hampost.org", "radiopost.org"]));

    assert!(
        c.post("/api/compose", &json!({"subject": "no one"}))
            .is_err(),
        "no recipient"
    );
    // a mistyped address is refused where it can still be put right, and nothing is queued
    let refused = c
        .post(
            "/api/compose",
            &json!({"to": "ana@hampost.org, maria@example", "subject": "x", "body": "y"}),
        )
        .expect_err("refused");
    assert!(refused.contains("maria@example"), "{refused}");
    assert_eq!(c.get("/api/state")["counts"]["outbox"], 0);
    let id = c
        .post(
            "/api/compose",
            &json!({"to": "ana@hampost.org", "subject": "From the panel", "priority": 1,
                    "body": "Written in the panel.\r\n",
                    "files": [{"name": "grid.txt", "data": "RU03Mw=="}]}),
        )
        .expect("composed")["id"]
        .as_str()
        .expect("an ID")
        .to_owned();
    let outbox = c.get("/api/folder?name=outbox");
    assert_eq!(outbox[0]["id"], id.as_str());
    // the list's clip: the one file carried, its four bytes
    assert_eq!(outbox[0]["attachments"]["bytes"], 4);
    let m = c.get(&format!("/api/message?id={}", &id[..6]));
    assert_eq!(m["body"], "Written in the panel.\n");
    assert_eq!(
        m["files"],
        json!([{"name": "grid.txt", "type": "text/plain", "size": 4}])
    );

    let (_server, at_f, at_a) = loopback();
    let (tx, rx) = std::sync::mpsc::channel();
    let ana_runs = thread::spawn(move || {
        let mut say = |s: &str| {
            if s.starts_with("listening") {
                let _ = tx.send(());
            }
        };
        session::answer(&mut ana, &Options::new(&at_a.to_string()), &mut say).expect("answered");
        ana
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("Ana listens");
    c.post(
        "/api/call",
        &json!({"callsign": "n0call", "station": true, "adapter": at_f.to_string()}),
    )
    .expect("calling");
    assert!(
        c.post("/api/compose", &json!({"to": "x@y.z"})).is_err()
            || c.get("/api/state")["activity"]["state"] == "idle",
        "nothing is written while a session runs"
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the session never ended");
        thread::sleep(Duration::from_millis(50));
    }
    let state = c.get("/api/state");
    assert_eq!(state["activity"]["failed"], Value::Null, "{state}");
    assert_eq!(c.get("/api/folder?name=sent")[0]["id"], id.as_str());
    // what the session carried, as the progress rings show it: the one message, whole
    let sending = &state["progress"]["sending"];
    assert_eq!(
        (&sending["messages"], &sending["whole"]),
        (&json!(1), &json!(1)),
        "{state}"
    );
    assert!(
        sending["bytes"].as_u64().is_some_and(|b| b > 100),
        "{state}"
    );
    assert_eq!(sending["crossed"], sending["bytes"], "{state}");
    assert_eq!(state["progress"]["receiving"]["messages"], 0, "{state}");
    let log = c.get("/api/log?since=0");
    assert!(
        log["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .any(|l| l.as_str().is_some_and(|l| l.starts_with("delivered"))),
        "{log}"
    );
    let ana = ana_runs.join().expect("Ana's side");
    assert_eq!(ana.inbox.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A form's row as the panel gives it for a field that is neither a heading nor a table.
fn plain_row(n: u64, label: &str, value: &str, lines: bool) -> Value {
    json!({"n": n, "label": label, "value": value, "lines": lines, "heading": false, "table": null})
}

/// RP-2 §8 (the 40 m sessions of 2026-11-18): an ICS-213 with a file, sent P2P from the panel,
/// reaches the station called as a form. Its panel gives the form's name and each field filled in,
/// label and value, in the template's order, the subject, date and time the message's own; the
/// sender's note stays the message's text. The station called had shown the form's text in the
/// message's text box, the labels typed out like any other words.
#[test]
fn a_form_sent_p2p_reads_as_the_form() {
    let dir = scratch("panel-form-p2p");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let mut ana = store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let ics213 = c.get("/api/forms")[0].clone();
    assert_eq!(ics213["name"], "ICS-213 General Message");
    let id = c
        .post(
            "/api/compose",
            &json!({"to": "ana@hampost.org", "subject": "Cots and water", "priority": 1,
                    "body": "Sent from the mobile.",
                    "files": [{"name": "grid.txt", "data": "RU03Mw=="}],
                    "form": {"template": ics213["template"],
                             "values": {"1": "Shelter 3", "2": "Ana Lopez, EOC",
                                        "3": "Facundo, net control",
                                        "7": "Forty cots by 18:00.\nWater for 120.",
                                        "8": "J. Ortega"}}}),
        )
        .expect("composed")["id"]
        .as_str()
        .expect("an ID")
        .to_owned();

    let (_server, at_f, at_a) = loopback();
    let (tx, rx) = std::sync::mpsc::channel();
    let ana_runs = thread::spawn(move || {
        let mut say = |s: &str| {
            if s.starts_with("listening") {
                let _ = tx.send(());
            }
        };
        session::answer(&mut ana, &Options::new(&at_a.to_string()), &mut say).expect("answered");
        ana
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("Ana listens");
    c.post(
        "/api/call",
        &json!({"callsign": "n0call", "station": true, "adapter": at_f.to_string()}),
    )
    .expect("calling");
    let deadline = Instant::now() + Duration::from_secs(20);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the session never ended");
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(c.get("/api/folder?name=sent")[0]["id"], id.as_str());
    let ana = ana_runs.join().expect("Ana's side");
    assert_eq!(ana.inbox.len(), 1);
    drop(ana);

    // Ana's panel, after the session: the message received P2P is the one sent, form and all
    let a = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    assert_eq!(a.get("/api/folder?name=inbox")[0]["id"], id.as_str());
    let m = a.get(&format!("/api/message?id={}", &id[..6]));
    assert_eq!(m["subject"], "Cots and water", "{m}");
    assert_eq!(
        m["files"],
        json!([{"name": "grid.txt", "type": "text/plain", "size": 4}])
    );
    let form = &m["form"];
    assert_eq!(form["template"], ics213["template"], "{m}");
    assert_eq!(form["name"], "ICS-213 General Message", "{m}");
    assert_eq!(form["title"], "ICS-213 General Message", "{m}");
    assert_eq!(form["filled"], true, "{m}");
    // the date and time are the message's own, as the sender's panel stamped them, written as the
    // form's text writes them (RP-2 §8.4)
    let minutes = m["date"].as_u64().expect("a date") % 86_400 / 60;
    let time = format!("{:02}:{:02} UTC", minutes / 60, minutes % 60);
    let text = form["text"].as_str().expect("the form's text");
    let date = text
        .lines()
        .find_map(|l| l.strip_prefix("Date: "))
        .unwrap_or_else(|| panic!("no date in {text}"));
    assert_eq!(date.len(), "2026-11-18".len(), "{text}");
    assert!(text.contains(&format!("\nTime: {time}\n")), "{text}");
    assert_eq!(
        form["rows"],
        json!([
            plain_row(1, "Incident name", "Shelter 3", false),
            plain_row(2, "To (name and position)", "Ana Lopez, EOC", false),
            plain_row(3, "From (name and position)", "Facundo, net control", false),
            plain_row(4, "Subject", "Cots and water", false),
            plain_row(5, "Date", date, false),
            plain_row(6, "Time", &time, false),
            plain_row(7, "Message", "Forty cots by 18:00.\nWater for 120.", true),
            plain_row(8, "Approved by (name and position)", "J. Ortega", false),
        ]),
        "{m}"
    );
    // the note the sender added below the form is the message's text, apart from the form
    assert_eq!(m["body"], "Sent from the mobile.", "{m}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The reader's **Save** (the author's ask of 2026-11-18): a message's attachment saved as a file,
/// under a safe name whatever the other station called it, never over a file already there; and
/// a form's print layout, the paper form it comes from, given with its template.
#[test]
fn an_attachment_is_saved_and_a_form_prints_as_its_paper_form() {
    let dir = scratch("panel-save");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let saved = dir.join("Downloads");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .saving_in(&saved)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let id = c
        .post(
            "/api/compose",
            &json!({"to": "ana@hampost.org", "subject": "Two files", "body": "",
                    "files": [{"name": "grid.txt", "data": "RU03Mw=="},
                              {"name": "../../evil.txt", "data": "bm8="}]}),
        )
        .expect("composed")["id"]
        .as_str()
        .expect("an ID")
        .to_owned();
    let save = |n: u64| c.post("/api/save", &json!({"id": &id[..6], "n": n}));
    let first = save(0).expect("saved");
    assert_eq!(first["name"], "grid.txt", "{first}");
    assert_eq!(
        std::fs::read(saved.join("grid.txt")).expect("the file"),
        b"EM73"
    );
    // saved again, it goes beside the first, which stays as it was
    let second = save(0).expect("saved again");
    assert_eq!(second["name"], "grid (2).txt", "{second}");
    assert!(saved.join("grid (2).txt").is_file());
    // a name that would climb out of the folder stays in it
    let climbing = save(1).expect("saved");
    assert_eq!(climbing["name"], "evil.txt", "{climbing}");
    assert_eq!(
        std::fs::read(saved.join("evil.txt")).expect("the file"),
        b"no"
    );
    assert!(!dir.join("evil.txt").exists());
    assert!(
        save(2)
            .expect_err("no third")
            .contains("no such attachment")
    );

    // the published ICS-213 prints as FEMA's ICS 213, its layout named by the template's fingerprint
    let ics213 = &c.get("/api/forms")[0];
    let print = ics213["print"].as_str().expect("a print layout");
    assert!(
        print.contains(&format!(
            "data-template=\"{}\"",
            ics213["template"].as_str().expect("a fingerprint")
        )),
        "{print}"
    );
    assert!(print.contains("GENERAL MESSAGE (ICS 213)"), "{print}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// W14, RP-4 §4.1, §4.3 (the author's notes of 2026-11-17): a channel picked is tuned at once, so
/// the radio and the antenna tuner can be set before the call; the tuner tone keys and stops; a
/// station call carries its dial and bandwidth, finds the radio there and leaves it there. A modem
/// with no dial says plainly which dial to set by hand.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn a_channel_picked_is_tuned_at_once_and_a_station_call_keeps_it() {
    let dir = scratch("panel-tune");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let mut ana = store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (server, at_f, at_a) = loopback_dialled(Some(7_101_000));
    let modem = at_f.to_string();
    let picked = c
        .post(
            "/api/tune",
            &json!({"adapter": modem, "dial_hz": 3_591_500}),
        )
        .expect("tuned");
    assert_eq!(
        picked,
        json!({"tuned": "moved", "dial_hz": 3_591_500,
               "said": "tuned the radio to 3.5915 MHz", "tone": true})
    );
    assert_eq!(server.with_channel(|ch| ch.dial(0)), Some(3_591_500));
    let again = c
        .post(
            "/api/tune",
            &json!({"adapter": modem, "dial_hz": 3_591_500}),
        )
        .expect("there");
    assert_eq!(again["tuned"], "there");
    assert_eq!(
        c.post("/api/tone", &json!({"adapter": modem, "on": true})),
        Ok(json!({"on": true, "seconds": 10}))
    );
    assert_eq!(
        c.post("/api/tone", &json!({"adapter": modem, "on": false})),
        Ok(json!({"on": false, "seconds": 0}))
    );

    // a station call on that dial, at 500 Hz: the radio is there already, and stays
    let (tx, rx) = std::sync::mpsc::channel();
    let ana_runs = thread::spawn(move || {
        let mut say = |s: &str| {
            if s.starts_with("listening") {
                let _ = tx.send(());
            }
        };
        session::answer(&mut ana, &Options::new(&at_a.to_string()), &mut say).expect("answered");
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("Ana listens");
    let from = c.get("/api/log?since=0")["next"].as_u64().expect("next");
    assert_eq!(
        c.post(
            "/api/call",
            &json!({"callsign": "n0call", "station": true, "adapter": modem,
                    "dial_hz": 3_591_500, "bandwidth": 500}),
        ),
        Ok(json!({}))
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the session never ended");
        thread::sleep(Duration::from_millis(50));
    }
    ana_runs.join().expect("Ana's side");
    let state = c.get("/api/state");
    assert_eq!(state["activity"]["failed"], Value::Null, "{state}");
    let log: Vec<String> = c.get(&format!("/api/log?since={from}"))["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .filter_map(|l| l.as_str().map(str::to_owned))
        .collect();
    assert!(
        log.iter().any(|l| l == "calling N0CALL at 500 Hz"),
        "{log:?}"
    );
    assert!(
        log.iter().any(|l| l == "connected to N0CALL at 500 Hz"),
        "{log:?}"
    );
    assert!(
        !log.iter().any(|l| l.starts_with("tuned")),
        "not tuned again, nor back: {log:?}"
    );
    assert_eq!(server.with_channel(|ch| ch.dial(0)), Some(3_591_500));
    assert!(
        c.post(
            "/api/call",
            &json!({"callsign": "n0call", "station": true, "adapter": modem, "bandwidth": 1800}),
        )
        .is_err_and(|e| e.contains("500 or 2300")),
        "a bandwidth no one runs"
    );
    // a gateway call's bandwidth is its channel's, whatever its record says (a VARA channel's
    // 2750 Hz too), but a number of hertz
    assert!(
        c.post(
            "/api/call",
            &json!({"callsign": "kk4oda-1", "station": false, "adapter": modem,
                    "bandwidth": "wide"}),
        )
        .is_err_and(|e| e.contains("the channel's, in Hz")),
        "not a bandwidth"
    );

    // a modem with no dial: the operator is told which dial to set, by hand
    let (_plain, at_plain, _) = loopback();
    let picked = c
        .post(
            "/api/tune",
            &json!({"adapter": at_plain.to_string(), "dial_hz": 7_101_000}),
        )
        .expect("said");
    assert_eq!(
        picked,
        json!({"tuned": "by_hand", "dial_hz": 7_101_000,
               "said": "set the radio to 7.101 MHz USB by hand: your modem cannot change the frequency",
               "tone": false})
    );
    let refused = c
        .post(
            "/api/tone",
            &json!({"adapter": at_plain.to_string(), "on": true}),
        )
        .expect_err("no tone");
    assert!(refused.contains("cannot key a tuner tone"), "{refused}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The channel in the call box as the page opens is tuned as a pick is (the on-air sessions of
/// 2026-11-30: the client opened with KK4ODA-1's 7.101 MHz in the box and the radio on 7.268
/// MHz). A modem not running yet is `away`, said nowhere, for the page to ask again; a station
/// listening or in a call is `busy`, and nothing is done. A scanning station keeps its scan
/// (`presence.rs`, against a stand-in Aether).
#[test]
fn the_channel_in_the_box_is_tuned_as_the_page_opens() {
    let dir = scratch("panel-tune-at-start");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (server, at_f, _) = loopback_dialled(Some(7_268_000));
    let modem = at_f.to_string();
    let at_start = |adapter: &str| {
        c.post(
            "/api/tune",
            &json!({"adapter": adapter, "dial_hz": 7_101_000, "at_start": true}),
        )
    };
    assert_eq!(
        at_start(&modem),
        Ok(json!({"tuned": "moved", "dial_hz": 7_101_000,
                  "said": "tuned the radio to 7.101 MHz", "tone": true}))
    );
    assert_eq!(server.with_channel(|ch| ch.dial(0)), Some(7_101_000));
    assert_eq!(at_start(&modem).expect("there")["tuned"], "there");

    // no modem there yet: away, and the panel's log says nothing of it
    let from = c.get("/api/log?since=0")["next"].as_u64().expect("next");
    let away = at_start("127.0.0.1:9").expect("away");
    assert_eq!(away["tuned"], "away", "{away}");
    let lines = c.get(&format!("/api/log?since={from}"))["lines"].clone();
    assert_eq!(lines, json!([]), "said nothing");

    // listening: the station is not the page's to tune
    c.post("/api/listen", &json!({"adapter": modem}))
        .expect("listening");
    assert_eq!(
        at_start(&modem),
        Ok(json!({"tuned": "busy", "dial_hz": 7_101_000}))
    );
    c.post("/api/stop", &json!({})).expect("stopped");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "still listening");
        thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Listen is a switch that stays on (the 40 m sessions of 2026-11-18): after a session the
/// station is listening again, the switch still on, until it is pressed again.
#[test]
fn listening_from_the_panel_stays_on_until_pressed_again() {
    let dir = scratch("panel-stop");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let mut facundo = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    facundo
        .queue(&common::message("facundo-direct"))
        .expect("queued");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (_server, at_f, at_a) = loopback();
    c.post("/api/listen", &json!({"adapter": at_a.to_string()}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    let activity = || c.get("/api/state")["activity"].clone();
    while !c
        .get("/api/log?since=0")
        .to_string()
        .contains("listening as N0CALL")
    {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }
    let a = activity();
    assert_eq!(
        (&a["state"], &a["listen"]),
        (&json!("listening"), &json!(true))
    );
    assert!(c.post("/api/listen", &json!({})).is_err(), "one at a time");
    let called = session::call(
        &mut facundo,
        "N0CALL",
        session::Kind::Station,
        &Options::new(&at_f.to_string()),
        &mut |_| {},
    )
    .expect("called");
    assert_eq!(called.failed, None);
    while !c
        .get("/api/log?since=0")
        .to_string()
        .contains("listening again")
    {
        assert!(Instant::now() < deadline, "never listened again");
        thread::sleep(Duration::from_millis(20));
    }
    let a = activity();
    assert_eq!(
        (&a["state"], &a["listen"], &a["failed"]),
        (&json!("listening"), &json!(true), &Value::Null),
        "{a}"
    );
    assert_eq!(c.get("/api/state")["counts"]["inbox"], 1);
    c.post("/api/stop", &json!({})).expect("stopped");
    assert_eq!(activity()["listen"], false, "off at once");
    while activity()["state"] != "idle" {
        assert!(Instant::now() < deadline, "never stopped");
        thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The content ID the panel gave a message written.
fn written(v: &Value) -> String {
    v["id"].as_str().expect("an id").to_owned()
}

/// A house station may listen for P2P for days (the 40 m sessions of 2026-11-18), so mail is
/// written, edited and deleted while it waits; the modem stays the station's. The next station to
/// call takes what was written: the message written and the one edited go, the one deleted stays
/// in the trash. Messages written as the call comes in are carried or stay in the outbox, never
/// lost to the session's own save; during the session they are refused, saying why.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn mail_written_while_listening_goes_to_the_next_caller() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let dir = scratch("panel-listen-write");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let mut facundo = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (_server, at_f, at_a) = loopback();
    c.post("/api/listen", &json!({"adapter": at_a.to_string()}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    let said = |line: &str| c.get("/api/log?since=0").to_string().contains(line);
    while !said("listening as N0CALL") {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }

    // written, deleted and edited while the station waits for a call
    let write = |subject: &str| {
        written(
            &c.post(
                "/api/compose",
                &json!({"to": "facundo@radiopost.org", "subject": subject, "body": "73"}),
            )
            .expect("written while listening"),
        )
    };
    let kept = write("kept");
    let gone = write("gone");
    let draft = write("draft");
    c.post("/api/delete", &json!({"folder": "outbox", "id": gone}))
        .expect("deleted while listening");
    assert_eq!(c.get(&format!("/api/edit?id={draft}"))["subject"], "draft");
    let edited = written(
        &c.post(
            "/api/compose",
            &json!({"edit": draft, "to": "facundo@radiopost.org", "subject": "edited",
                    "body": "73 de N0CALL"}),
        )
        .expect("edited while listening"),
    );
    let a = c.get("/api/state")["activity"].clone();
    assert_eq!(
        (&a["state"], &a["listen"]),
        (&json!("listening"), &json!(true))
    );

    // the modem stays the station's: no call, no tuning, no tuner tone while it listens
    let modem = at_a.to_string();
    for (path, body) in [
        ("/api/call", json!({"callsign": "kk4oda", "adapter": modem})),
        ("/api/tune", json!({"adapter": modem, "dial_hz": 7_103_000})),
        ("/api/tone", json!({"adapter": modem, "on": true})),
    ] {
        let why = c.post(path, &body).expect_err("the modem is listening");
        assert!(why.contains("listening for P2P"), "{path}: {why}");
    }

    // a station calls while more is written
    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let (stop, at) = (Arc::clone(&stop), c.at);
        thread::spawn(move || {
            let c = Client { at };
            let (mut taken, mut refused) = (Vec::new(), Vec::new());
            for n in 0.. {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let body = json!({"to": "facundo@radiopost.org", "subject": format!("as it calls {n}"),
                                  "body": "73"});
                match c.post("/api/compose", &body) {
                    Ok(v) => taken.push(written(&v)),
                    Err(why) => refused.push(why),
                }
                thread::sleep(Duration::from_millis(10));
            }
            (taken, refused)
        })
    };
    thread::sleep(Duration::from_millis(100));
    let called = session::call(
        &mut facundo,
        "N0CALL",
        session::Kind::Station,
        &Options::new(&at_f.to_string()),
        &mut |_| {},
    )
    .expect("called");
    assert_eq!(called.failed, None);
    let deadline = Instant::now() + Duration::from_secs(20);
    while !said("listening again") {
        assert!(Instant::now() < deadline, "never listened again");
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(100));
    stop.store(true, Ordering::Relaxed);
    let (taken, refused) = writer.join().expect("the writer");
    for why in &refused {
        assert!(why.contains("a session is under way"), "{why}");
    }

    // nothing written is lost: each message is carried to Facundo or waits in the outbox
    let ana = radiopost_client::store::Store::open(&dir.join("ana")).expect("Ana's home");
    let sent: Vec<String> = ana.sent.iter().map(radiopost::ContentId::text).collect();
    let outbox: Vec<String> = ana.outbox.iter().map(|w| w.id.text()).collect();
    for id in [&kept, &edited] {
        assert!(
            sent.contains(id),
            "{id} was written before the call: {sent:?}"
        );
    }
    for id in &taken {
        assert!(
            sent.contains(id) || outbox.contains(id),
            "{id} is lost: sent {sent:?}, outbox {outbox:?}"
        );
        ana.message(&ana.find(id).expect("kept")).expect("its file");
    }
    let mut carried: Vec<String> = facundo.inbox.iter().map(|m| m.id.text()).collect();
    let mut went = sent.clone();
    carried.sort();
    went.sort();
    assert_eq!(carried, went, "what Ana sent is what Facundo has");
    assert!(!sent.contains(&gone) && !outbox.contains(&gone));
    assert_eq!(ana.trash.len(), 1, "the one deleted");
    assert!(
        !sent.contains(&draft) && !outbox.contains(&draft),
        "the edit took its place"
    );

    // and listening goes on, the switch still on, mail still written
    let a = c.get("/api/state")["activity"].clone();
    assert_eq!(
        (&a["state"], &a["listen"], &a["failed"]),
        (&json!("listening"), &json!(true), &Value::Null),
        "{a}"
    );
    write("after the call");
    c.post("/api/stop", &json!({})).expect("stopped");
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "never stopped");
        thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The address list: whom a message was written to is kept with the names typed, one is added
/// and renamed by hand, one is taken off and put back as it was, and the list changes while a
/// session runs (it is a file of its own, which the session never writes).
#[test]
fn the_address_list_learns_and_forgets() {
    let dir = scratch("panel-address-list");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    assert_eq!(c.get("/api/addresses")["entries"], json!([]));
    c.post(
        "/api/compose",
        &json!({"to": "Maria Perez <maria@example.com>, eoc@radiopost.org",
                "cc": "\"Lopez, Ana\" <ana@hampost.org>", "subject": "x", "body": "y"}),
    )
    .expect("composed");
    let book = c.get("/api/addresses")["entries"].clone();
    let names: Vec<(String, String)> = book
        .as_array()
        .expect("a list")
        .iter()
        .map(|e| {
            (
                e["name"].as_str().unwrap_or("").to_owned(),
                e["address"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            (String::new(), "eoc@radiopost.org".to_owned()),
            ("Lopez, Ana".to_owned(), "ana@hampost.org".to_owned()),
            ("Maria Perez".to_owned(), "maria@example.com".to_owned()),
        ],
        "{book}"
    );
    assert_eq!(book[2]["uses"], 1);
    assert!(
        c.post("/api/addresses", &json!({"add": "bob at example"}))
            .is_err(),
        "not an address"
    );
    let after = c
        .post("/api/addresses", &json!({"add": "EOC <eoc@radiopost.org>"}))
        .expect("renamed");
    assert_eq!(after["entries"][0]["name"], "EOC", "{after}");

    // during a session the list still changes
    let (_server, _, at_a) = loopback();
    c.post("/api/listen", &json!({"adapter": at_a.to_string()}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/state")["activity"]["state"] != "listening" {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }
    let gone = c
        .post("/api/addresses", &json!({"remove": "maria@Example.COM"}))
        .expect("removed");
    assert_eq!(gone["entries"].as_array().map(Vec::len), Some(2));
    assert_eq!(gone["removed"]["name"], "Maria Perez");
    let back = c
        .post("/api/addresses", &json!({"put_back": gone["removed"]}))
        .expect("put back");
    assert_eq!(back["entries"][2], book[2], "as it was, its count with it");
    c.post("/api/stop", &json!({})).expect("stopped");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The trash: a message deleted from the outbox is listed there with the folder it came from,
/// goes back, and goes for good; the trash is emptied; listening for P2P, the folders change
/// between calls; and nothing changes during a call, which keeps the folders until it ends.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn messages_go_to_the_trash_and_back() {
    let dir = scratch("panel-trash");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let write = |subject: &str| -> String {
        c.post(
            "/api/compose",
            &json!({"to": "maria@example.com", "subject": subject, "body": "73"}),
        )
        .expect("composed")["id"]
            .as_str()
            .expect("an id")
            .to_owned()
    };
    let (one, two) = (write("one"), write("two"));
    let count = |name: &str| {
        c.get("/api/state")["counts"][name]
            .as_u64()
            .expect("a count")
    };
    c.post("/api/delete", &json!({"folder": "outbox", "id": one}))
        .expect("deleted");
    assert_eq!((count("outbox"), count("trash")), (1, 1));
    let trash = c.get("/api/folder?name=trash");
    assert_eq!(trash[0]["id"], one.as_str(), "{trash}");
    assert_eq!(trash[0]["was"], "outbox");
    assert!(trash[0]["deleted"].as_u64().is_some_and(|t| t > 0));
    assert!(
        c.post("/api/delete", &json!({"folder": "inbox", "id": two}))
            .is_err(),
        "not in the inbox"
    );
    assert!(
        c.post("/api/purge", &json!({"id": two, "was": "outbox"}))
            .is_err(),
        "not in the trash"
    );
    c.post("/api/restore", &json!({"id": one, "was": "outbox"}))
        .expect("restored");
    let outbox: Vec<Value> = c
        .get("/api/folder?name=outbox")
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(outbox.len(), 2);
    assert_eq!(outbox[0]["id"], one.as_str(), "back first, where it was");
    c.post("/api/delete", &json!({"folder": "outbox", "id": one}))
        .expect("deleted");
    c.post("/api/purge", &json!({"id": one, "was": "outbox"}))
        .expect("deleted for good");
    let (status, said) = http(
        c.at,
        "GET",
        &format!("/api/message?id={one}"),
        &c.host(),
        false,
        &Value::Null,
    );
    assert_eq!(status, 400, "its file is gone with it: {said}");
    assert_eq!(count("trash"), 0);
    c.post("/api/delete", &json!({"folder": "outbox", "id": two}))
        .expect("deleted");
    assert_eq!(
        c.post("/api/empty-trash", &json!({})).expect("emptied")["deleted"],
        1
    );
    assert_eq!((count("outbox"), count("trash")), (0, 0));

    // listening for P2P, the folders change between calls
    let three = write("three");
    let (_server, _, at_a) = loopback();
    c.post("/api/listen", &json!({"adapter": at_a.to_string()}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/state")["activity"]["state"] != "listening" {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }
    c.post("/api/delete", &json!({"folder": "outbox", "id": three}))
        .expect("deleted while listening");
    assert_eq!((count("outbox"), count("trash")), (0, 1));
    c.post("/api/restore", &json!({"id": three, "was": "outbox"}))
        .expect("put back while listening");
    assert_eq!((count("outbox"), count("trash")), (1, 0));
    c.post("/api/stop", &json!({})).expect("stopped");
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "never stopped");
        thread::sleep(Duration::from_millis(20));
    }

    // a call keeps the folders until it ends: here one nobody answers, given up after 10 s
    c.post(
        "/api/call",
        &json!({"callsign": "kk4oda", "station": true, "adapter": at_a.to_string()}),
    )
    .expect("calling");
    let refused = c
        .post("/api/delete", &json!({"folder": "outbox", "id": three}))
        .expect_err("refused during a call");
    assert!(refused.contains("a session is under way"), "{refused}");
    assert_eq!(count("outbox"), 1);
    let deadline = Instant::now() + Duration::from_secs(30);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the call was never given up");
        thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An outbox message edited from the panel (the author's notes of 2026-11-18): the composer is
/// filled in with everything it holds, the ICS-213's values with it; the message saved takes the
/// old one's place, and the old one is gone. Listening for P2P, it is saved between calls. An
/// edit is refused, saying why, while a call may be carrying the message, and once it is queued
/// at a gateway or sent.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn an_outbox_message_is_edited_in_its_place() {
    let dir = scratch("panel-edit");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let mut ana = store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let ics = c.get("/api/forms")[0]["template"]
        .as_str()
        .expect("ICS-213")
        .to_owned();
    let id_of = |v: Value| v["id"].as_str().expect("an id").to_owned();
    let first = id_of(
        c.post(
            "/api/compose",
            &json!({"to": "maria@example.com", "subject": "first", "body": "1"}),
        )
        .expect("composed"),
    );
    let old = id_of(
        c.post(
            "/api/compose",
            &json!({"to": "Ana <ana@hampost.org>", "cc": "jim@hampost.org",
                    "subject": "Shelter count", "priority": 1, "body": "",
                    "files": [{"name": "a.txt", "data": "QQ=="}, {"name": "b.txt", "data": "Qg=="}],
                    "form": {"template": ics, "values": {"2": "EOC", "3": "Shelter 4",
                                                          "7": "40 cots."}}}),
        )
        .expect("composed"),
    );
    let last = id_of(
        c.post(
            "/api/compose",
            &json!({"to": "maria@example.com", "subject": "last", "body": "3"}),
        )
        .expect("composed"),
    );

    // the composer is filled in with what the message holds
    let e = c.get(&format!("/api/edit?id={old}"));
    assert_eq!(e["to"], json!(["ana@hampost.org"]), "{e}");
    assert_eq!(e["cc"], json!(["jim@hampost.org"]));
    assert_eq!(
        (&e["subject"], &e["priority"]),
        (&json!("Shelter count"), &json!(1))
    );
    assert_eq!(
        e["files"],
        json!([{"name": "a.txt", "type": "text/plain", "size": 1},
               {"name": "b.txt", "type": "text/plain", "size": 1}])
    );
    assert_eq!(e["form"]["template"], ics.as_str());
    assert_eq!(
        e["form"]["values"],
        json!({"2": "EOC", "3": "Shelter 4", "7": "40 cots."})
    );
    assert_eq!(e["reply_to"], Value::Null);

    // changed everywhere: addressees, subject, text, a file left out and one added, the form
    let saved = c
        .post(
            "/api/compose",
            &json!({"edit": old, "to": "eoc@radiopost.org", "cc": "", "subject": "Shelter count, corrected",
                    "priority": 0, "body": "Updated at noon.", "carry": [1],
                    "files": [{"name": "c.txt", "data": "Qw=="}],
                    "form": {"template": ics, "values": {"2": "EOC", "3": "Shelter 4",
                                                          "7": "42 cots."}}}),
        )
        .expect("saved");
    let mut new = id_of(saved.clone());
    assert_eq!(saved["replaced"], old.as_str());
    assert_ne!(new, old);
    let outbox: Vec<String> = c
        .get("/api/folder?name=outbox")
        .as_array()
        .expect("a list")
        .iter()
        .map(|m| m["id"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        outbox,
        [first.clone(), new.clone(), last.clone()],
        "in its place, once"
    );
    assert_eq!(c.get("/api/state")["counts"]["outbox"], 3);
    let (status, said) = http(
        c.at,
        "GET",
        &format!("/api/message?id={old}"),
        &c.host(),
        false,
        &Value::Null,
    );
    assert_eq!(status, 400, "the old message is gone: {said}");
    let m = c.get(&format!("/api/message?id={new}"));
    assert_eq!(m["to"], json!(["eoc@radiopost.org"]), "{m}");
    assert_eq!((&m["cc"], &m["priority"]), (&json!([]), &json!(0)));
    assert_eq!(m["subject"], "Shelter count, corrected");
    assert_eq!(m["body"], "Updated at noon.");
    let files: Vec<&str> = m["files"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(|f| f["name"].as_str())
        .collect();
    assert_eq!(files, ["b.txt", "c.txt"]);
    assert!(
        m["form"]["text"]
            .as_str()
            .is_some_and(|t| t.contains("42 cots.")),
        "{m}"
    );
    let e = c.get(&format!("/api/edit?id={new}"));
    assert_eq!(e["form"]["values"]["7"], "42 cots.");
    assert!(
        c.post("/api/compose", &json!({"edit": old, "to": "x@example.com"}))
            .expect_err("gone")
            .contains("no message"),
        "the old one cannot be saved again"
    );

    // queued at a cut-off gateway, it is that gateway's to pass on
    let mut store = radiopost_client::store::Store::open(&dir.join("facundo")).expect("the home");
    let first_id = radiopost::ContentId::from_text(&first).expect("an id");
    store.queued_at(&first_id, "N1CALL-10", 1);
    store.save().expect("saved");
    let why = c
        .post(
            "/api/compose",
            &json!({"edit": first, "to": "x@example.com"}),
        )
        .expect_err("queued");
    assert!(why.contains("queued at N1CALL-10"), "{why}");
    let (status, why) = http(
        c.at,
        "GET",
        &format!("/api/edit?id={first}"),
        &c.host(),
        false,
        &Value::Null,
    );
    assert_eq!(status, 400);
    assert!(why.contains("queued at N1CALL-10"), "{why}");

    // listening for P2P, it is changed between calls
    let (_quiet, at_l, _) = loopback();
    c.post("/api/listen", &json!({"adapter": at_l.to_string()}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/state")["activity"]["state"] != "listening" {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(c.get(&format!("/api/edit?id={last}"))["subject"], "last");
    let saved = c
        .post(
            "/api/compose",
            &json!({"edit": last, "to": "maria@example.com", "subject": "last, between calls"}),
        )
        .expect("saved while listening");
    assert_eq!(saved["replaced"], last.as_str());
    c.post("/api/stop", &json!({})).expect("stopped");
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "never stopped");
        thread::sleep(Duration::from_millis(20));
    }

    // a call carries the edited message to Ana: meanwhile it may be going out, and after, it is
    // sent; either way it is not changed
    let (_server, at_f, at_a) = loopback();
    let (tx, rx) = std::sync::mpsc::channel();
    let ana_runs = thread::spawn(move || {
        let mut say = |s: &str| {
            if s.starts_with("listening") {
                let _ = tx.send(());
            }
        };
        session::answer(&mut ana, &Options::new(&at_a.to_string()), &mut say).expect("answered");
        ana
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("Ana listens");
    new = id_of(
        c.post(
            "/api/compose",
            &json!({"edit": new, "to": "ana@hampost.org", "subject": "for Ana", "body": "73"}),
        )
        .expect("saved"),
    );
    c.post(
        "/api/call",
        &json!({"callsign": "n0call", "station": true, "adapter": at_f.to_string()}),
    )
    .expect("calling");
    let why = c
        .post("/api/compose", &json!({"edit": new, "to": "x@example.com"}))
        .expect_err("not while it may be going out");
    assert!(
        why.contains("while a session is under way") || why.contains("has been sent"),
        "{why}"
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the session never ended");
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(c.get("/api/folder?name=sent")[0]["id"], new.as_str());
    let why = c
        .post("/api/compose", &json!({"edit": new, "to": "x@example.com"}))
        .expect_err("sent");
    assert!(why.contains("has been sent"), "{why}");
    let ana = ana_runs.join().expect("Ana's side");
    assert_eq!(ana.inbox.len(), 1);
    assert_eq!(ana.inbox[0].id.text(), new);
    let _ = std::fs::remove_dir_all(&dir);
}

/// RP-3 §5.6: a received message's held attachments are shown, and one is asked for on the next
/// call to a gateway.
#[test]
fn a_held_attachment_is_asked_for_from_the_panel() {
    let dir = scratch("panel-held");
    let mut store = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let house = common::message("maria-house");
    store
        .received(&house, "N1CALL-10", 1_794_235_200, Some(422))
        .expect("kept");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let id = house.content_id().text();
    let m = c.get(&format!("/api/message?id={}", &id[..6]));
    let held: Vec<(&str, bool)> = m["held"]
        .as_array()
        .expect("held")
        .iter()
        .map(|f| (f["name"].as_str().expect("a name"), f["asked"] == true))
        .collect();
    assert_eq!(
        held,
        [
            ("house-1.jpg", false),
            ("house-2.jpg", false),
            ("house.mp4", false)
        ]
    );
    // the inbox's clip counts what the reader lists: the files carried and those held, with
    // their bytes
    let held_bytes: u64 = m["held"]
        .as_array()
        .expect("held")
        .iter()
        .filter_map(|f| f["size"].as_u64())
        .sum();
    let carried = m["files"].as_array().expect("files");
    let carried_bytes: u64 = carried.iter().filter_map(|f| f["size"].as_u64()).sum();
    assert_eq!(
        c.get("/api/folder?name=inbox")[0]["attachments"],
        json!({"carried": carried.len(), "bytes": carried_bytes, "held": 3,
               "held_bytes": held_bytes})
    );
    assert!(held_bytes > 0, "the held files have sizes");
    let asked = c
        .post(
            "/api/held",
            &json!({"id": &id[..6], "names": ["house-2.jpg"]}),
        )
        .expect("asked");
    assert_eq!(asked["asked"], json!(["house-2.jpg"]));
    let m = c.get(&format!("/api/message?id={}", &id[..6]));
    assert_eq!(m["held"][1]["asked"], true);
    assert_eq!(m["held"][0]["asked"], false);
    assert_eq!(c.get("/api/state")["counts"]["files"], 1);
    assert!(
        c.post(
            "/api/held",
            &json!({"id": &id[..6], "names": ["nothing.jpg"]})
        )
        .is_err(),
        "no such attachment"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// RP-2 §6, wishlist W4: a reply the post office trimmed shows the message it answers when this
/// computer holds it, and says so when it does not.
#[test]
fn a_trimmed_reply_shows_the_message_it_answers() {
    use radiopost::cbor::Value as Cbor;
    use radiopost::message::{Message, key};
    let dir = scratch("panel-trimmed");
    let mut store = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let mail = |subject: &str, body: &str, date: u64, answers: Option<[u8; 12]>| {
        let mut m = vec![
            (key::V, Cbor::Uint(1)),
            (key::FROM, Cbor::text("maria@example.com")),
            (
                key::TO,
                Cbor::Array(vec![Cbor::text("facundo@radiopost.org")]),
            ),
            (key::DATE, Cbor::Uint(date)),
            (key::SUBJECT, Cbor::text(subject)),
            (key::BODY, Cbor::text(body)),
        ];
        if let Some(id) = answers {
            m.push((key::REPLY_TO, Cbor::bytes(&id)));
            m.push((key::FLAGS, Cbor::Uint(1)));
        }
        Message::from_map(&Cbor::int_map(m)).expect("a message")
    };
    let first = mail(
        "Generator",
        "Can you bring the generator?\n",
        1_794_240_000,
        None,
    );
    let reply = mail(
        "Re: Generator",
        "Thanks!\n",
        1_794_250_000,
        Some(first.content_id().0),
    );
    let stray = mail("Re: Tent", "Fine.\n", 1_794_260_000, Some([7; 12]));
    for (n, m) in [&first, &reply, &stray].into_iter().enumerate() {
        store
            .received(m, "N1CALL-10", 1_794_270_000, Some(430 + n as u64))
            .expect("kept");
    }
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let m = c.get(&format!("/api/message?id={}", reply.content_id().text()));
    assert_eq!(m["trimmed"], true);
    assert_eq!(m["earlier"]["id"], first.content_id().text().as_str());
    assert_eq!(m["earlier"]["body"], "Can you bring the generator?\n");
    assert_eq!(m["earlier"]["folder"], "inbox");
    let m = c.get(&format!("/api/message?id={}", stray.content_id().text()));
    assert_eq!(m["earlier"]["held"], false);
    // one not trimmed shows nothing more
    let m = c.get(&format!("/api/message?id={}", first.content_id().text()));
    assert_eq!(
        (m["trimmed"].clone(), m["earlier"].clone()),
        (json!(false), Value::Null)
    );
}

/// Wishlist W5: mail written as `.eml` files, as the post office writes email (RP-6 §3.1), and
/// read back in another home: received mail to the Inbox, the account's own to Sent, a reply
/// still naming the message it answers, and nothing read in twice.
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one story: written out, read back twice"
)]
fn mail_goes_out_as_eml_files_and_comes_back_in() {
    use radiopost::cbor::Value as Cbor;
    use radiopost::message::{Message, key};
    let dir = scratch("panel-eml");
    let mut store = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let first = Message::from_map(&Cbor::int_map(vec![
        (key::V, Cbor::Uint(1)),
        (key::FROM, Cbor::text("maria@example.com")),
        (
            key::TO,
            Cbor::Array(vec![Cbor::text("facundo@radiopost.org")]),
        ),
        (key::DATE, Cbor::Uint(1_794_240_000)),
        (key::SUBJECT, Cbor::text("Generator")),
        (key::BODY, Cbor::text("Can you bring the generator?\n")),
    ]))
    .expect("a message");
    store
        .received(&first, "N1CALL-10", 1_794_240_100, Some(431))
        .expect("kept");
    let saved = dir.join("Downloads");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .saving_in(&saved)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let reply = c
        .post(
            "/api/compose",
            &json!({"to": "maria@example.com", "subject": "Re: Generator",
                    "body": "Yes, on Saturday.\n",
                    "reply_to": first.content_id().text(),
                    "files": [{"name": "grid.txt", "data": "RU03Mw=="}]}),
        )
        .expect("composed")["id"]
        .as_str()
        .expect("an ID")
        .to_owned();
    // one message from the reader
    let one = c
        .post(
            "/api/eml/save",
            &json!({"id": &first.content_id().text()[..6]}),
        )
        .expect("saved");
    let name = one["name"].as_str().expect("a name");
    assert!(
        name == format!(
            "2026-11-09 Generator {}.eml",
            &first.content_id().text()[..8]
        ),
        "{name}"
    );
    // all of it, a folder a box
    let all = c.post("/api/eml/export", &json!({})).expect("exported");
    assert_eq!(all["written"], 2);
    let folder = std::path::PathBuf::from(all["path"].as_str().expect("a path"));
    let only = |b: &str| {
        let mut files: Vec<_> = std::fs::read_dir(folder.join(b))
            .expect("the box's folder")
            .map(|e| e.expect("an entry").path())
            .collect();
        assert_eq!(files.len(), 1, "{b}");
        files.remove(0)
    };
    let (inbox, outbox) = (only("Inbox"), only("Outbox"));
    let text = String::from_utf8(std::fs::read(&outbox).expect("the file")).expect("text");
    assert!(text.contains("Subject: Re: Generator\r\n"), "{text}");
    assert!(text.contains("filename=\"grid.txt\""), "{text}");
    assert!(
        text.contains(&format!(
            "In-Reply-To: <{}@example.com>",
            first.content_id().text()
        )),
        "{text}"
    );
    let encode = |p: &std::path::Path| {
        json!({"name": p.file_name().expect("a name").to_string_lossy(),
               "data": radiopost::base64url::encode(&std::fs::read(p).expect("the file"))})
    };
    // read back here: both are already here
    let again = c
        .post(
            "/api/eml/import",
            &json!({"files": [encode(&inbox), encode(&outbox)]}),
        )
        .expect("read");
    assert_eq!(again["files"][0]["already"], true, "{again}");
    assert_eq!(again["files"][1]["already"], true, "{again}");
    // read into a home that holds neither, the reply first: Maria's to the Inbox, Facundo's own to
    // Sent, the reply still naming the message it answers (read in the oldest first), its file
    // with it
    store_for(&dir.join("other"), "device:facundo", "facundo");
    let d = Client {
        at: Panel::new(&dir.join("other"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let read = d
        .post(
            "/api/eml/import",
            &json!({"files": [encode(&outbox), encode(&inbox),
                              {"name": "junk.eml", "data": "bm8"}]}),
        )
        .expect("read");
    assert_eq!(read["files"][1]["to"], "inbox", "{read}");
    assert_eq!(read["files"][0]["to"], "sent", "{read}");
    assert!(read["files"][2]["error"].is_string(), "{read}");
    let back = read["files"][0]["id"].as_str().expect("an ID");
    let m = d.get(&format!("/api/message?id={back}"));
    assert_eq!(m["body"], "Yes, on Saturday.\n", "{m}");
    assert_eq!(m["files"][0]["name"], "grid.txt", "{m}");
    let state = d.get("/api/state");
    assert_eq!(
        (
            state["counts"]["inbox"].clone(),
            state["counts"]["sent"].clone()
        ),
        (json!(1), json!(1)),
        "{state}"
    );
    // the message read back answers the one read in before it
    let stored = radiopost_client::store::Store::open(&dir.join("other")).expect("the home");
    let replied = stored
        .message(&stored.find(back).expect("found"))
        .expect("kept");
    let reply_to = replied
        .map()
        .get(key::REPLY_TO)
        .and_then(Cbor::as_bytes)
        .map(<[u8]>::to_vec);
    let first_back = read["files"][1]["id"].as_str().expect("an ID");
    assert_eq!(
        reply_to,
        Some(stored.find(first_back).expect("found").0.to_vec())
    );
    let _ = reply;
    let _ = std::fs::remove_dir_all(&dir);
}

/// RP-6 §2.4 step 5: a held attachment the post office marked too large for radio is shown as
/// such and never asked for; the others still are.
#[test]
fn a_held_attachment_too_large_for_radio_is_not_asked_for() {
    use radiopost::cbor::Value as Cbor;
    use radiopost::message::{Message, key};
    let dir = scratch("panel-too-large");
    let mut store = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let held = |name: &str, size: u64, r: u8, too_large: bool| {
        let mut f = vec![
            (1, Cbor::text(name)),
            (2, Cbor::text("application/pdf")),
            (3, Cbor::Uint(size)),
            (4, Cbor::bytes(&[r; 8])),
        ];
        if too_large {
            f.push((5, Cbor::Bool(true)));
        }
        Cbor::int_map(f)
    };
    let deed = Message::from_map(&Cbor::int_map(vec![
        (key::V, Cbor::Uint(1)),
        (key::FROM, Cbor::text("maria@example.com")),
        (
            key::TO,
            Cbor::Array(vec![Cbor::text("facundo@radiopost.org")]),
        ),
        (key::DATE, Cbor::Uint(1_794_240_000)),
        (key::SUBJECT, Cbor::text("The deed")),
        (key::BODY, Cbor::text("Attached.\n")),
        (
            key::HELD,
            Cbor::Array(vec![
                held("deed.pdf", 450_000, 1, true),
                held("map.pdf", 30_000, 2, false),
            ]),
        ),
    ]))
    .expect("a message");
    store
        .received(&deed, "N1CALL-10", 1_794_240_100, Some(427))
        .expect("kept");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let id = deed.content_id().text();
    let m = c.get(&format!("/api/message?id={}", &id[..6]));
    let shown: Vec<(&str, bool)> = m["held"]
        .as_array()
        .expect("held")
        .iter()
        .map(|f| (f["name"].as_str().expect("a name"), f["too_large"] == true))
        .collect();
    assert_eq!(shown, [("deed.pdf", true), ("map.pdf", false)]);
    // named, it is refused with words that say why
    let refused = c
        .post("/api/held", &json!({"id": &id[..6], "names": ["deed.pdf"]}))
        .expect_err("too large");
    assert!(refused.contains("too large to send by radio"), "{refused}");
    // all of them: only the one that can travel
    let asked = c
        .post("/api/held", &json!({"id": &id[..6], "names": []}))
        .expect("asked");
    assert_eq!(asked["asked"], json!(["map.pdf"]));
    assert_eq!(c.get("/api/state")["counts"]["files"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// W1: a reply to a message received, a reply to all, and a forward, from the reader's buttons as
/// the page makes them: what each starts with, then the message the outbox gets.
#[test]
#[allow(clippy::too_many_lines, reason = "the three ways, told in order")]
fn a_reply_a_reply_to_all_and_a_forward_from_the_panel() {
    use radiopost::cbor::Value as Cbor;
    use radiopost::message::{Message, key};
    let dir = scratch("panel-answer");
    let mut store = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    // Maria's question to Facundo alone; the EOC's roster to Facundo, copied to shelter 3
    let maria = common::message("maria-419");
    let roster = common::message("eoc-420");
    // a message with a file carried and a file held at the post office, to Facundo and Ana, with
    // Facundo's own address written with capitals, as a sender may
    let both = Message::from_map(&Cbor::int_map(vec![
        (key::V, Cbor::Uint(1)),
        (key::FROM, Cbor::text("maria@example.com")),
        (
            key::TO,
            Cbor::Array(vec![
                Cbor::text("Facundo@radiopost.org"),
                Cbor::text("ana@hampost.org"),
            ]),
        ),
        (key::DATE, Cbor::Uint(1_794_240_000)),
        (key::SUBJECT, Cbor::text("RE: The house")),
        (key::BODY, Cbor::text("The roof held.\n")),
        (
            key::FILES,
            Cbor::Array(vec![Cbor::int_map(vec![
                (1, Cbor::text("roof.txt")),
                (2, Cbor::text("text/plain")),
                (3, Cbor::bytes(b"Tiles: 3 missing")),
            ])]),
        ),
        (key::PRIORITY, Cbor::Uint(2)),
        (key::FLAGS, Cbor::Uint(2)),
        (
            key::HELD,
            Cbor::Array(vec![Cbor::int_map(vec![
                (1, Cbor::text("roof.mp4")),
                (2, Cbor::text("video/mp4")),
                (3, Cbor::Uint(900_000)),
                (4, Cbor::bytes(&[7; 8])),
            ])]),
        ),
    ]))
    .expect("a message");
    for (m, serial) in [(&maria, 419), (&roster, 420), (&both, 423)] {
        store
            .received(m, "N1CALL-10", 1_794_240_100, Some(serial))
            .expect("kept");
    }
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let short = |m: &Message| m.content_id().text()[..6].to_owned();
    let answer = |m: &Message, how: &str| c.get(&format!("/api/answer?id={}&how={how}", short(m)));
    let composed = |body: Value| -> Message {
        let id = c.post("/api/compose", &body).expect("composed")["id"]
            .as_str()
            .expect("an ID")
            .to_owned();
        common::kept(&dir.join("facundo"), &id)
    };

    // a reply: to the sender, Re:, in the thread, nothing quoted, routine
    let a = answer(&maria, "reply");
    assert_eq!(a["to"], json!(["maria@example.com"]));
    assert_eq!(a["cc"], json!([]));
    assert_eq!(a["subject"], "Re: Are you safe?");
    assert_eq!(a["body"], "");
    assert_eq!(a["reply_to"], maria.content_id().text().as_str());
    assert_eq!(a["original"]["subject"], "Are you safe?");
    let reply = composed(
        json!({"to": a["to"], "cc": a["cc"], "subject": a["subject"],
                                "body": "All safe here.\n", "reply_to": a["reply_to"]}),
    );
    let map = reply.map();
    assert_eq!(
        map.get(key::REPLY_TO).and_then(Cbor::as_bytes),
        Some(maria.content_id().0.as_slice())
    );
    assert_eq!(reply.recipients(), ["maria@example.com"]);
    assert_eq!(
        map.get(key::SUBJECT).and_then(Cbor::as_text),
        Some("Re: Are you safe?")
    );
    assert_eq!(map.get(key::PRIORITY), None, "routine");
    // a subject that starts with Re: already, in any case, is kept as it is
    assert_eq!(answer(&both, "reply")["subject"], "RE: The house");

    // a reply to all: the others in Cc, less this account's own address and the sender
    let a = answer(&roster, "reply-all");
    assert_eq!(a["to"], json!(["eoc@radiopost.org"]));
    assert_eq!(a["cc"], json!(["shelter3@radiopost.org"]));
    assert_eq!(a["subject"], "Re: Shelter roster");
    let a = answer(&both, "reply-all");
    assert_eq!(a["to"], json!(["maria@example.com"]));
    assert_eq!(a["cc"], json!(["ana@hampost.org"]), "not Facundo@");
    let all = composed(
        json!({"to": a["to"], "cc": a["cc"], "subject": a["subject"],
                              "body": "", "reply_to": a["reply_to"]}),
    );
    assert_eq!(all.recipients(), ["maria@example.com", "ana@hampost.org"]);
    assert_eq!(
        all.map().get(key::REPLY_TO).and_then(Cbor::as_bytes),
        Some(both.content_id().0.as_slice())
    );

    // a forward: Fwd:, the original's text under a short header, its file carried, the held one
    // listed as not included, answering nothing, routine though the original was an emergency
    let a = answer(&both, "forward");
    assert_eq!(a["to"], json!([]));
    assert_eq!(a["subject"], "Fwd: RE: The house");
    assert_eq!(a["reply_to"], Value::Null);
    assert_eq!(
        a["body"],
        "Forwarded message\nFrom: maria@example.com\nDate: 2026-11-09 16:00Z\n\
         Subject: RE: The house\n\nThe roof held.\n"
    );
    assert_eq!(
        a["files"],
        json!([{"name": "roof.txt", "type": "text/plain", "size": 16}])
    );
    assert_eq!(
        a["held"],
        json!([{"name": "roof.mp4", "type": "video/mp4", "size": 900_000, "asked": false,
                "too_large": false}])
    );
    assert_eq!(a["can_ask"], true);
    let forward = composed(json!({"to": "jose@example.net", "subject": a["subject"],
                                  "body": format!("For you.\n\n{}", a["body"].as_str().unwrap_or("")),
                                  "forward": a["original"]["id"]}));
    let map = forward.map();
    assert_eq!(map.get(key::REPLY_TO), None, "a forward answers nothing");
    assert_eq!(map.get(key::PRIORITY), None, "routine");
    assert_eq!(map.get(key::HELD), None, "the held attachment is left out");
    assert_eq!(map.get(key::FLAGS), None);
    let files = map.get(key::FILES).and_then(Cbor::as_array).expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].get(1).and_then(Cbor::as_text), Some("roof.txt"));
    assert_eq!(
        files[0].get(3).and_then(Cbor::as_bytes),
        Some(b"Tiles: 3 missing".as_slice())
    );
    assert!(
        map.get(key::BODY)
            .and_then(Cbor::as_text)
            .is_some_and(|b| b.starts_with("For you.\n\nForwarded message\n")),
        "{map:?}"
    );
    // a file unticked stays behind
    let lighter = composed(json!({"to": "jose@example.net", "subject": "Fwd: light",
                                  "body": "", "forward": a["original"]["id"], "carry": []}));
    assert_eq!(lighter.map().get(key::FILES), None);

    // only a message received is replied to; a message sent is forwarded
    let sent = reply.content_id().text();
    let (status, body) = http(
        c.at,
        "GET",
        &format!("/api/answer?id={}&how=reply", &sent[..6]),
        &c.host(),
        false,
        &Value::Null,
    );
    assert_ne!(status, 200, "{body}");
    assert_eq!(
        answer(&reply, "forward")["subject"],
        "Fwd: Re: Are you safe?"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// W1, RP-2 §8 (found 2026-11-18, while a received form came to show as the form): a message that
/// carries a form is forwarded with the form's text (RP-2 §8.4), the sender's note below it, and a
/// reply shows that text under the composer. Both had taken the note alone, so the form's values
/// were lost. The forward is not the form again: its Subject, Date and Time are bound to the
/// message's own, and would have become the forward's.
#[test]
fn a_form_forwarded_or_answered_keeps_the_form() {
    use radiopost::cbor::Value as Cbor;
    use radiopost::message::key;
    use radiopost_client::compose::{Draft, form_from_args};
    let dir = scratch("panel-answer-form");
    let mut store = store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let fields = [
        "1=Shelter 3".to_owned(),
        "2=Facundo, net control".to_owned(),
        "3=J. Park, Shelter 3 manager".to_owned(),
        "7=Forty cots by 18:00.\\nWater for 120.".to_owned(),
    ];
    let ics213 = Draft {
        from: "shelter3@radiopost.org".into(),
        to: vec!["facundo@radiopost.org".into()],
        date: 1_794_233_400,
        subject: "Cots".into(),
        body: "Sent from the mobile.".into(),
        priority: 1,
        form: Some(
            form_from_args("ics-213", &fields, &radiopost::forms::Template::published())
                .expect("a form"),
        ),
        ..Draft::default()
    }
    .message()
    .expect("a message");
    store
        .received(&ics213, "N1CALL-10", 1_794_233_500, Some(431))
        .expect("kept");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let short = &ics213.content_id().text()[..6];
    let shown = "ICS-213 General Message\n\nIncident name: Shelter 3\n\
                 To (name and position): Facundo, net control\n\
                 From (name and position): J. Park, Shelter 3 manager\n\
                 Subject: Cots\nDate: 2026-11-09\nTime: 14:10 UTC\n\
                 Message:\nForty cots by 18:00.\nWater for 120.\n\n\
                 Sent from the mobile.";

    // a reply shows the form under the composer, for reference, the note below it
    let a = c.get(&format!("/api/answer?id={short}&how=reply"));
    assert_eq!(a["body"], "", "a reply quotes nothing");
    assert_eq!(a["original"]["text"], shown, "{a}");

    // a forward carries the form's text, the original's subject, date and time in it
    let a = c.get(&format!("/api/answer?id={short}&how=forward"));
    assert_eq!(a["subject"], "Fwd: Cots");
    assert_eq!(
        a["body"].as_str(),
        Some(
            format!(
                "Forwarded message\nFrom: shelter3@radiopost.org\nDate: 2026-11-09 14:10Z\n\
                 Subject: Cots\n\n{shown}"
            )
            .as_str()
        ),
        "{a}"
    );
    let id = c
        .post(
            "/api/compose",
            &json!({"to": "eoc@radiopost.org", "subject": a["subject"],
                    "body": format!("For the EOC.\n\n{}", a["body"].as_str().unwrap_or("")),
                    "forward": a["original"]["id"]}),
        )
        .expect("composed")["id"]
        .as_str()
        .expect("an ID")
        .to_owned();
    let forward = common::kept(&dir.join("facundo"), &id);
    let map = forward.map();
    assert_eq!(map.get(key::FORM), None, "the form goes as its text");
    let body = map.get(key::BODY).and_then(Cbor::as_text).unwrap_or("");
    assert!(
        body.starts_with("For the EOC.\n\nForwarded message\n") && body.ends_with(shown),
        "{body}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// D34: the panel says when a newer release is out, and its update runs the application's own
/// installer (here a stand-in that only says it ran).
#[test]
fn the_panel_says_a_newer_release_is_out_and_installs_it() {
    use radiopost_update::{Product, Watch};
    let server = tiny_http::Server::http("127.0.0.1:0").expect("a port");
    let base = format!(
        "http://{}",
        server.server_addr().to_ip().expect("an address")
    );
    let manifest = json!({"version": "0.1.0-beta.9", "notes": "Better.",
        "platforms": {radiopost_update::platform(): {"url": format!("{base}/x"), "signature": "s"}}})
    .to_string();
    thread::spawn(move || {
        for request in server.incoming_requests() {
            let _ = request.respond(tiny_http::Response::from_string(manifest.clone()));
        }
    });
    let dir = scratch("panel-update");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let watch = Watch::new(Product::Client, "0.1.0-beta.4", &base);
    watch.check();
    let (tx, rx) = std::sync::mpsc::channel();
    watch.set_install(std::sync::Arc::new(move || {
        let _ = tx.send(());
        Err("a stand-in installer".into())
    }));
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .with_updates(std::sync::Arc::clone(&watch))
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let update = &c.get("/api/state")["update"];
    assert_eq!(update["offer"]["version"], "0.1.0-beta.9");
    assert_eq!(update["can_install"], true);
    c.post("/api/update", &json!({})).expect("started");
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the application's installer ran");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A release out since the client last asked is found when the user presses Check for updates:
/// the channel is asked on a thread of its own (this panel answers one request at a time), and
/// the offer shows at the next look, without waiting six hours.
#[test]
fn check_for_updates_finds_a_release_out_since_the_last_check() {
    use radiopost_update::{Product, Watch};
    use std::sync::{Arc, Mutex};
    let server = tiny_http::Server::http("127.0.0.1:0").expect("a port");
    let base = format!(
        "http://{}",
        server.server_addr().to_ip().expect("an address")
    );
    let offered = Arc::new(Mutex::new("0.1.0-beta.27".to_owned()));
    let version = Arc::clone(&offered);
    thread::spawn(move || {
        for request in server.incoming_requests() {
            let v = version.lock().expect("lock").clone();
            let manifest = json!({"version": v, "notes": "",
                "platforms": {radiopost_update::platform(): {"url": "http://x/y", "signature": "s"}}});
            let _ = request.respond(tiny_http::Response::from_string(manifest.to_string()));
        }
    });
    let dir = scratch("panel-update-check");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let watch = Watch::new(Product::Client, "0.1.0-beta.27", &base);
    watch.check();
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .with_updates(Arc::clone(&watch))
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    assert_eq!(c.get("/api/state")["update"]["offer"], Value::Null);
    *offered.lock().expect("lock") = "0.1.0-beta.29".to_owned();
    c.post("/api/update/check", &json!({})).expect("asked");
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.get("/api/state")["update"]["offer"]["version"] != "0.1.0-beta.29" {
        assert!(
            Instant::now() < deadline,
            "the new release is never offered"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Stop calling from the panel (`/api/hang-up`): refused with nothing under way, then a call that
/// nobody answers ends at once, shown as stopped by the operator, not failed.
#[test]
fn a_call_is_stopped_from_the_panel() {
    let dir = scratch("panel-hang-up");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let (_server, at_f, _) = loopback_with(None, Duration::from_secs(60));
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    assert_eq!(
        c.post("/api/hang-up", &json!({"how": "abort"})),
        Err("no call or session is under way".into())
    );
    c.post(
        "/api/call",
        &json!({"callsign": "n0call", "station": true, "adapter": at_f.to_string()}),
    )
    .expect("calling");
    assert!(c.post("/api/hang-up", &json!({"how": "later"})).is_err());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !c.get("/api/log?since=0")["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .any(|l| l == "calling N0CALL")
    {
        assert!(Instant::now() < deadline, "the call never went out");
        thread::sleep(Duration::from_millis(20));
    }
    c.post("/api/hang-up", &json!({"how": "abort"}))
        .expect("stopping");
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the call never ended");
        thread::sleep(Duration::from_millis(20));
    }
    let a = &c.get("/api/state")["activity"];
    assert_eq!(a["failed"], "you stopped the call", "{a}");
    assert_eq!(a["stopped"], true, "{a}");
    assert_eq!(a["stopping"], Value::Null, "{a}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The forms design, §4.3: the forms received with a position are the reports, newest first, each
/// with its places and the choices made; written out, they are a CSV file and a `GeoJSON` file in
/// the Downloads folder, under new names. A form without a position is no report.
#[test]
fn forms_with_positions_are_reports_written_as_csv_and_geojson() {
    let dir = scratch("panel-reports");
    let mut store = store_for(&dir.join("ana"), "device:ana", "ana");
    for (name, at) in [
        ("shelter3-storm", 100),
        ("shelter3-206", 200),
        ("shelter3-213", 300),
    ] {
        store
            .received(&message(name), "N2CALL-5", at, None)
            .expect("received");
    }
    drop(store);
    let saved = dir.join("Downloads");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .saving_in(&saved)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let reports = c.get("/api/reports");
    let forms: Vec<&str> = reports
        .as_array()
        .expect("reports")
        .iter()
        .filter_map(|r| r["form"].as_str())
        .collect();
    // both written at 14:25; the ICS-213 has no position
    assert_eq!(forms.len(), 2, "{reports}");
    assert!(forms.contains(&"Storm Report") && forms.contains(&"ICS-206 Medical Plan"));
    let hail = reports
        .as_array()
        .expect("reports")
        .iter()
        .find(|r| r["form"] == "Storm Report")
        .expect("the storm report");
    assert_eq!(hail["folder"], "inbox");
    assert_eq!(hail["places"][0]["lat"], 33.78123);
    assert_eq!(hail["places"][0]["lon"], -84.38765);
    assert_eq!(hail["places"][0]["within"], 25);
    assert_eq!(
        hail["places"][0]["text"],
        "33.78123, -84.38765 (EM73ts) ±25 m"
    );
    assert_eq!(hail["choices"]["7"], 0);
    let ids: Vec<Value> = reports
        .as_array()
        .expect("reports")
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    let csv = c
        .post("/api/reports/export", &json!({"format": "csv", "ids": ids}))
        .expect("written");
    assert_eq!(csv["count"], 2, "{csv}");
    let name = csv["name"].as_str().expect("a name");
    assert!(
        name.starts_with("RadioPost reports ")
            && std::path::Path::new(name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("csv")),
        "{name}"
    );
    let text = std::fs::read_to_string(saved.join(name)).expect("the CSV");
    // a line for each place, and the head
    assert_eq!(text.trim_end().split("\r\n").count(), 3, "{text}");
    let geo = c
        .post(
            "/api/reports/export",
            &json!({"format": "geojson", "ids": [&ids[0]]}),
        )
        .expect("written");
    let file = std::fs::read_to_string(saved.join(geo["name"].as_str().expect("a name")))
        .expect("the GeoJSON");
    let g: Value = serde_json::from_str(&file).expect("JSON");
    assert_eq!(g["features"].as_array().expect("features").len(), 1);
    // written again, it goes beside the first
    let again = c
        .post("/api/reports/export", &json!({"format": "csv", "ids": ids}))
        .expect("written again");
    assert_ne!(again["name"], csv["name"]);
    assert!(
        c.post("/api/reports/export", &json!({"format": "kml", "ids": ids}))
            .is_err()
    );
    assert!(
        c.post(
            "/api/reports/export",
            &json!({"format": "csv", "ids": ["nothing"]})
        )
        .is_err()
    );
}

/// RP-2 §8.3: a group's form imported from its file is held beside the published ones, offered
/// in the composer, written to Downloads as its JSON, and removed; a published form is not.
#[test]
fn a_form_is_imported_exported_and_removed_from_setup() {
    let dir = scratch("panel-forms-kept");
    drop(store_for(&dir.join("ana"), "device:ana", "ana"));
    let saved = dir.join("Downloads");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .saving_in(&saved)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let published = c.get("/api/forms").as_array().expect("forms").len();
    let file = br#"{"name": "Shelter Roll", "fields": [
        {"n": 1, "label": "Shelter", "type": "line", "required": true},
        {"n": 2, "label": "Cots in use", "type": "number"}]}"#;
    let data = radiopost::base64url::encode(file);
    let t = c
        .post("/api/forms/import", &json!({"data": data}))
        .expect("imported");
    assert_eq!(t["name"], "Shelter Roll");
    assert_eq!(t["kept"], true);
    let forms = c.get("/api/forms");
    let forms = forms.as_array().expect("forms");
    assert_eq!(forms.len(), published + 1);
    assert_eq!(forms.iter().filter(|f| f["kept"] == true).count(), 1);
    // a line field with choices breaks RP-2 §8.1's rules: not kept
    let bad =
        br#"{"name": "T", "fields": [{"n": 1, "label": "A", "type": "line", "choices": ["x"]}]}"#;
    let why = c
        .post(
            "/api/forms/import",
            &json!({"data": radiopost::base64url::encode(bad)}),
        )
        .expect_err("refused");
    assert!(why.contains("choices"), "{why}");
    let out = c
        .post("/api/forms/export", &json!({"template": t["template"]}))
        .expect("written");
    let text = std::fs::read_to_string(saved.join(out["name"].as_str().expect("a name")))
        .expect("the JSON");
    let again = radiopost::forms::Template::from_json(&text).expect("a template");
    assert_eq!(radiopost::cbor::hex(&again.fingerprint()), t["template"]);
    let ics = forms
        .iter()
        .find(|f| f["name"] == "ICS-213 General Message")
        .expect("ICS-213");
    assert!(
        c.post("/api/forms/remove", &json!({"template": ics["template"]}))
            .is_err()
    );
    c.post("/api/forms/remove", &json!({"template": t["template"]}))
        .expect("removed");
    assert_eq!(
        c.get("/api/forms").as_array().expect("forms").len(),
        published
    );
}

/// The page lists only the channels its modem can call on, so the panel asks the modem in the
/// Modem box its name, by `hello` alone, when the page tells it the box (RP-4 §3), and gives it
/// in the state with the RP-0 §9.4 name a gateway's channels carry (RP-5 §4.4). A modem no name
/// fits is named all the same, with none: the page then lists every channel.
#[test]
fn the_panel_asks_the_modem_its_name() {
    let dir = scratch("panel-modem-name");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    assert_eq!(
        c.get("/api/state")["modem"],
        Value::Null,
        "no modem told yet"
    );
    // Aether's control API is Aether: its `status` names the air it runs. One that does not
    // answer is taken for no air at all: taken for HF, an FM radio restarting after a profile
    // switch had made its FM channels read as unreachable
    let aether = "ws://127.0.0.1:9/v1";
    c.post("/api/modem", &json!({"adapter": aether}))
        .expect("told");
    let named = |c: &Client, _adapter: &str| {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let m = c.get("/api/state")["modem"].clone();
            if m["said"].is_string() || Instant::now() > deadline {
                return m;
            }
            thread::sleep(Duration::from_millis(50));
        }
    };
    // the refused port answers at once; the ask runs on a thread of its own
    thread::sleep(Duration::from_secs(2));
    let m = c.get("/api/state")["modem"].clone();
    assert_eq!(
        (&m["adapter"], &m["said"], &m["kind"]),
        (&json!(aether), &Value::Null, &Value::Null)
    );
    assert!(m["radios"].is_array(), "{m}");
    // an Aether on its FM air (KK4ODA-1, 2026-12-16: an IC-9700 added beside the FTDX10) is
    // Aether FM, whose channels are FM's
    let fm = aether_status_answering(json!({"air": "fm", "version": "0.3.0-beta.6"}));
    c.post("/api/modem", &json!({"adapter": fm})).expect("told");
    let m = named(&c, &fm);
    assert_eq!(
        (&m["said"], &m["kind"]),
        (&json!("Aether FM 0.3.0-beta.6"), &json!("aether-fm"))
    );
    let (_mercury, at_m, _) = loopback_named("Mercury");
    let (_plain, at_p, _) = loopback();
    for (at, said, kind) in [
        (at_m, "Mercury", json!("mercury")),
        (at_p, "the loopback adapter", Value::Null),
    ] {
        c.post("/api/modem", &json!({"adapter": at.to_string()}))
            .expect("told");
        let deadline = Instant::now() + Duration::from_secs(10);
        let modem = loop {
            let m = c.get("/api/state")["modem"].clone();
            if m["said"].is_string() || Instant::now() > deadline {
                break m;
            }
            thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(
            modem,
            // `seen` is null: the app holds no connection between calls to a modem that
            // serves one program at a time
            json!({"adapter": at.to_string(), "said": said, "seen": null, "kind": kind,
                   "radios": [], "local_gateway": null})
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A stand-in for Aether's control API that answers every `POST /v1/status` with `result`, for
/// as long as the test runs; its `ws://` address.
fn aether_status_answering(result: Value) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut seen = Vec::new();
            let mut buf = [0u8; 4096];
            // the head, then the body its length names
            while let Ok(n) = stream.read(&mut buf) {
                if n == 0 {
                    break;
                }
                seen.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&seen);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|n| n.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if body.len() >= length {
                        break;
                    }
                }
            }
            let body = json!({"ok": true, "result": result}).to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    format!("ws://{at}/v1")
}

/// What the other station's host hears of a beacon: its next `heard` (RP-4 §4.4).
fn heard_at(at: SocketAddr) -> rpmi::tcp::Connection {
    let mut conn = rpmi::tcp::Connection::open(at.to_string()).expect("the adapter");
    conn.set_timeout(Some(Duration::from_millis(200)))
        .expect("a timeout");
    conn.send(&rpmi::host::Host::new().hello("a listener 1.0"))
        .expect("hello");
    conn
}

fn next_heard(conn: &mut rpmi::tcp::Connection) -> Value {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if let Ok(Some(m)) = conn.read_message()
            && m.get("op").and_then(Value::as_str) == Some("heard")
        {
            return Value::Object(m);
        }
    }
    panic!("no beacon was heard");
}

/// **Send a beacon now** (W59, design 07 §5.1): from an idle station on a connection of its own,
/// the activity `beaconing` until it has gone; from a listening one on the listening connection.
/// The other station hears it, and the panel says it went and when another may go.
#[test]
fn a_beacon_sent_now_from_the_panel_is_heard() {
    let dir = scratch("panel-beacon");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (_server, at_f, at_a) = common::loopback_beaconing();
    let mut other = heard_at(at_f);
    let adapter = at_a.to_string();
    let view = c.get("/api/beacon");
    assert_eq!(view["settings"]["position"], "exact", "the default");
    assert_eq!(view["waiting"], false);

    let asked = c
        .post("/api/beacon", &json!({"send": true, "adapter": adapter}))
        .expect("idle");
    assert_eq!(asked["waiting"], true);
    let heard = next_heard(&mut other);
    assert_eq!(heard["callsign"], "N0CALL");
    assert_eq!(heard["kind"], "beacon");
    assert_eq!(heard["dial_hz"], 7_101_000);
    assert!(heard.get("position").is_none(), "no position in use here");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/beacon")["last"]["sent"] != true {
        assert!(Instant::now() < deadline, "{}", c.get("/api/beacon"));
        thread::sleep(Duration::from_millis(20));
    }
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the station stayed beaconing");
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(c.get("/api/beacon")["last"]["dial_hz"], 7_101_000);
    assert!(
        c.get("/api/log?since=0")
            .to_string()
            .contains("beacon: sent on 7.101 MHz")
    );
    assert_eq!(
        c.post("/api/beacon", &json!({"send": true, "adapter": adapter})),
        Err("a beacon went less than a minute ago".into())
    );

    // the settings are the page's to change
    let set = c
        .post(
            "/api/beacon",
            &json!({"settings": {"every_min": 30, "only_while_listening": true,
                                 "position": "grid6"}}),
        )
        .expect("kept");
    assert_eq!(set["settings"]["every_min"], 30);
    assert!(
        c.post("/api/beacon", &json!({"settings": {"every_min": 7}}))
            .is_err()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// While the station listens for P2P, a beacon asked for goes on the listening connection, which
/// holds the station's callsign (design 07 §3.4): listening goes on.
#[test]
fn a_beacon_asked_while_listening_goes_on_the_listening_connection() {
    let dir = scratch("panel-beacon-listening");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (_server, at_f, at_a) = common::loopback_beaconing();
    let mut other = heard_at(at_f);
    let adapter = at_a.to_string();
    c.post("/api/listen", &json!({"adapter": adapter}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !c
        .get("/api/log?since=0")
        .to_string()
        .contains("listening as N0CALL")
    {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }
    c.post("/api/beacon", &json!({"send": true, "adapter": adapter}))
        .expect("listening carries it");
    assert_eq!(next_heard(&mut other)["callsign"], "N0CALL");
    while c.get("/api/beacon")["last"]["sent"] != true {
        assert!(Instant::now() < deadline, "{}", c.get("/api/beacon"));
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(c.get("/api/state")["activity"]["state"], "listening");
    c.post("/api/stop", &json!({})).expect("stopped");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **Beacon**'s latch (W59, design 07 §6): pressed in, the first beacon goes at once while the
/// station listens, and with *Only while listening* unticked a beacon goes from an idle station
/// on a connection of its own. Released, nothing more goes.
#[test]
fn a_repeating_beacon_goes_while_listening_and_from_an_idle_station() {
    let dir = scratch("panel-beacon-repeat");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (_server, at_f, at_a) = common::loopback_beaconing();
    let mut other = heard_at(at_f);
    let adapter = at_a.to_string();
    c.post("/api/modem", &json!({"adapter": adapter}))
        .expect("the modem");
    // pressed while idle, with Only while listening: nothing goes until the station listens
    let on = c
        .post("/api/beacon", &json!({"repeat": true}))
        .expect("repeating");
    assert!(on["repeating"].is_object(), "{on}");
    thread::sleep(Duration::from_secs(3));
    assert_eq!(
        c.get("/api/beacon")["last"],
        Value::Null,
        "it went while not listening"
    );
    c.post("/api/listen", &json!({"adapter": adapter}))
        .expect("listening");
    assert_eq!(next_heard(&mut other)["callsign"], "N0CALL");
    c.post("/api/stop", &json!({})).expect("stopped");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "never stopped listening");
        thread::sleep(Duration::from_millis(20));
    }
    // unticked, and started again: an idle station sends at once, on a connection of its own
    c.post("/api/beacon", &json!({"repeat": false}))
        .expect("stopped");
    c.post(
        "/api/beacon",
        &json!({"settings": {"every_min": 10, "only_while_listening": false,
                             "position": "exact"}}),
    )
    .expect("kept");
    let deadline = Instant::now() + Duration::from_secs(30);
    c.post("/api/beacon", &json!({"repeat": true}))
        .expect("repeating");
    assert_eq!(next_heard(&mut other)["callsign"], "N0CALL");
    while c.get("/api/state")["activity"]["state"] != "idle" {
        assert!(Instant::now() < deadline, "the station stayed beaconing");
        thread::sleep(Duration::from_millis(20));
    }
    let off = c
        .post("/api/beacon", &json!({"repeat": false}))
        .expect("stopped");
    assert_eq!(off["repeating"], Value::Null);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A beacon heard while the station listens moves `/api/state`'s `stations_changed` at once, so
/// the page reads **Call**'s list again then, and the list has the station (W59, design 07 §5.2).
/// The page had read it every 15 s only, while Aether's own list showed the station at once.
#[test]
fn a_beacon_heard_while_listening_moves_the_state_at_once() {
    let dir = scratch("panel-beacon-heard");
    store_for(&dir.join("ana"), "device:ana", "ana");
    let c = Client {
        at: Panel::new(&dir.join("ana"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let (_server, at_f, at_a) = common::loopback_beaconing();
    c.post("/api/listen", &json!({"adapter": at_a.to_string()}))
        .expect("listening");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !c
        .get("/api/log?since=0")
        .to_string()
        .contains("listening as N0CALL")
    {
        assert!(Instant::now() < deadline, "never listened");
        thread::sleep(Duration::from_millis(20));
    }
    let before = c.get("/api/state")["stations_changed"].clone();
    assert!(before.is_u64(), "{before}");
    let heard = |v: &Value| {
        v["stations"]
            .as_array()
            .is_some_and(|l| l.iter().any(|s| s["callsign"] == "KK4ODA"))
    };
    assert!(!heard(&c.get("/api/stations?dial_hz=7101000")));

    // the other station's program beacons
    let mut other = rpmi::tcp::Connection::open(at_f.to_string()).expect("the adapter");
    other
        .set_timeout(Some(Duration::from_millis(200)))
        .expect("a timeout");
    let mut host = rpmi::host::Host::new();
    for request in [
        host.hello("another program 1.0"),
        host.callsigns(&["KK4ODA"]),
        host.beacon(None, Some("b1"), None, None, None),
    ] {
        other.send(&request).expect("sent");
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.get("/api/state")["stations_changed"] == before {
        assert!(Instant::now() < deadline, "the state never moved");
        thread::sleep(Duration::from_millis(20));
    }
    let list = c.get("/api/stations?dial_hz=7101000");
    assert!(heard(&list), "{list}");
    let line = list["stations"]
        .as_array()
        .and_then(|l| l.iter().find(|s| s["callsign"] == "KK4ODA"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(line["kind"], "beacon", "{line}");
    assert_eq!(line["where"], "here", "{line}");
    c.post("/api/stop", &json!({})).expect("stopped");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A station heard under one of this client's own callsigns is in **Call**'s list, and a listed
/// gateway is not (D47, D53): the operator's other station beaconing as the same callsign is the
/// one the operator wants to call, and a modem never reports what its own station sent.
#[test]
fn a_station_heard_as_this_clients_callsign_is_listed_and_a_gateway_is_not() {
    let dir = scratch("panel-own-callsign");
    let home = dir.join("ana");
    let mut store = store_for(&home, "device:ana", "ana");
    let mine = store.me().expect("a callsign").operator;
    store.gateway_list = Some(
        json!({"domain": "radiopost.org", "fetched": 1, "gateways": [
            {"callsign": "N1CALL-10", "grid": "EM73", "post_office": "radiopost.org",
             "channels": [{"dial_hz": 3_583_000, "bandwidth_hz": 2300}]},
        ]}),
    );
    store.save().expect("saved");
    let now = radiopost_client::presence::unix_now();
    let line = |call: &str, ago: u64| {
        json!({"callsign": call, "band": "80m", "dial_hz": 3_583_000, "at": now - ago,
               "snr_db": 3.0, "readings": [], "kind": "beacon", "count": 1})
    };
    let stations = json!({"schema": 1, "seen": [line(&mine, 60), line("N1CALL-10", 30)]});
    std::fs::write(
        home.join(radiopost_client::stations::FILE),
        serde_json::to_vec(&stations).expect("JSON"),
    )
    .expect("written");
    let c = Client {
        at: Panel::new(&home, None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let list = c.get("/api/stations?dial_hz=3583000");
    let calls: Vec<&str> = list["stations"]
        .as_array()
        .expect("lines")
        .iter()
        .filter_map(|l| l["callsign"].as_str())
        .collect();
    assert_eq!(calls, [mine.as_str()], "{list}");
    assert_eq!(list["stations"][0]["where"], "here", "{list}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A station heard is pinned to the top of its group through the API, and kept (W59, the P2P
/// design §8).
#[test]
fn a_station_heard_is_pinned_and_unpinned() {
    let dir = scratch("panel-pin");
    let home = dir.join("ana");
    store_for(&home, "device:ana", "ana");
    let now = radiopost_client::presence::unix_now();
    let line = |call: &str, ago: u64| {
        json!({"callsign": call, "band": "40m", "dial_hz": 7_101_000, "at": now - ago,
               "snr_db": 3.0, "readings": [], "kind": "beacon", "count": 1})
    };
    let stations = json!({"schema": 1, "seen": [line("N2CALL", 900), line("N3CALL", 60)]});
    std::fs::write(
        home.join(radiopost_client::stations::FILE),
        serde_json::to_vec(&stations).expect("JSON"),
    )
    .expect("written");
    let c = Client {
        at: Panel::new(&home, None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let order = |v: &Value| -> Vec<String> {
        v["stations"]
            .as_array()
            .expect("lines")
            .iter()
            .filter_map(|l| l["callsign"].as_str().map(str::to_owned))
            .collect()
    };
    assert_eq!(
        order(&c.get("/api/stations?dial_hz=7101000")),
        ["N3CALL", "N2CALL"]
    );
    let pinned = c
        .post("/api/stations", &json!({"pin": "N2CALL", "on": true}))
        .expect("pinned");
    assert_eq!(pinned["stations"][0]["callsign"], "N2CALL");
    assert_eq!(pinned["stations"][0]["pinned"], true);
    let kept = std::fs::read_to_string(home.join(radiopost_client::stations::FILE)).expect("kept");
    assert!(kept.contains("\"pinned\""), "{kept}");
    c.post("/api/stations", &json!({"pin": "N2CALL", "on": false}))
        .expect("unpinned");
    assert_eq!(
        order(&c.get("/api/stations?dial_hz=7101000")),
        ["N3CALL", "N2CALL"]
    );
    assert!(
        c.post("/api/stations", &json!({"pin": "N2CALL"})).is_err(),
        "on: is needed"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A slow request holds no tune behind it (KK4ODA's switch from FM to HF of 2026-12-30: a
/// gateway, a channel and Call, clicked over 5 to 10 s, reached Aether 235 ms apart, all three
/// held behind one request). Here Getting started asks an "Aether" that takes the connection and
/// never answers (4 s, then the radios on this computer); a tune and the state answer meanwhile.
#[test]
fn a_slow_request_holds_no_tune_behind_it() {
    let dir = scratch("panel-slow");
    store_for(&dir.join("facundo"), "device:facundo", "facundo");
    let c = Client {
        at: Panel::new(&dir.join("facundo"), None)
            .start("127.0.0.1:0")
            .expect("a port"),
    };
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let silent_at = silent.local_addr().expect("an address");
    let held = thread::spawn(move || {
        let kept: Vec<_> = silent.incoming().take(1).collect();
        thread::sleep(Duration::from_secs(8));
        drop(kept);
    });
    let (at, host) = (c.at, c.host());
    let slow = thread::spawn(move || {
        let started = Instant::now();
        let _ = http(
            at,
            "POST",
            "/api/aether",
            &host,
            true,
            &json!({"adapter": format!("ws://{silent_at}/v1"), "air": "hf"}),
        );
        started.elapsed()
    });
    thread::sleep(Duration::from_millis(300));
    let (server, at_f, _) = loopback_dialled(Some(7_101_000));
    let started = Instant::now();
    let picked = c
        .post(
            "/api/tune",
            &json!({"adapter": at_f.to_string(), "dial_hz": 3_591_500}),
        )
        .expect("tuned");
    let tune_took = started.elapsed();
    assert_eq!(picked["tuned"], "moved", "{picked}");
    assert_eq!(server.with_channel(|ch| ch.dial(0)), Some(3_591_500));
    let started = Instant::now();
    c.get("/api/state");
    let state_took = started.elapsed();
    let slow_took = slow.join().expect("the slow request");
    assert!(
        slow_took >= Duration::from_secs(3),
        "the slow request took {slow_took:?}"
    );
    assert!(
        tune_took < Duration::from_secs(2) && state_took < Duration::from_secs(2),
        "held behind the slow request: the tune took {tune_took:?}, the state {state_took:?}"
    );
    held.join().expect("the silent modem");
    let _ = std::fs::remove_dir_all(&dir);
}
