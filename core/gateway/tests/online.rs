// SPDX-License-Identifier: MIT OR Apache-2.0
//! The gateway online, end to end: a user's client calls the gateway program through the loopback
//! adapter, and the gateway carries the session to the post office service over HTTP — the
//! client's message goes on, the mail waiting for it comes down, and the post office marks it
//! picked up. The gateway was registered by its operator's own client home (RP-5 §6.4).

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use ed25519_dalek::SigningKey;
use radiopost::message::Compression;
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::{operator, station};
use radiopost_postoffice::serve::{self, Running};
use serde_json::json;

use common::{
    client, draft, key, loopback, loopback_dialled, loopback_scanning, post_office, scratch,
};

/// A registered gateway, KK4ODA-1, answering calls, and its directory; it says the lines it
/// writes on `lines`.
fn gateway(
    dir: &Path,
    running: &Running,
    base: &str,
    po_key: &SigningKey,
    at_gateway: SocketAddr,
) -> (PathBuf, std::sync::mpsc::Receiver<String>) {
    let (gw, rx, first) = gateway_checking(dir, running, base, po_key, at_gateway, true);
    assert!(first.starts_with("listening as KK4ODA-1"), "{first}");
    (gw, rx)
}

/// [`gateway`], its operator saying they check the band rules or not, and the first line it says.
fn gateway_checking(
    dir: &Path,
    running: &Running,
    base: &str,
    po_key: &SigningKey,
    at_gateway: SocketAddr,
    operator_checks_rules: bool,
) -> (PathBuf, std::sync::mpsc::Receiver<String>, String) {
    let gw = set_up_gateway(
        dir,
        running,
        base,
        po_key,
        at_gateway,
        operator_checks_rules,
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let gw_dir = gw.clone();
    thread::spawn(move || {
        let _ = station::serve(&gw_dir, &mut |line| {
            let _ = tx.send(line.to_owned());
        });
    });
    let first = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the gateway says something");
    (gw, rx, first)
}

/// The gateway KK4ODA-1 set up and registered by its operator, not yet running: its directory.
fn set_up_gateway(
    dir: &Path,
    running: &Running,
    base: &str,
    po_key: &SigningKey,
    at_gateway: SocketAddr,
    operator_checks_rules: bool,
) -> PathBuf {
    // the gateway's operator, KK4ODA, registers it from their own client's home
    let _operator = client(
        &dir.join("kk4oda"),
        running,
        po_key,
        "facundo@test.example",
        "KK4ODA",
    );
    let gw = dir.join("gateway");
    std::fs::create_dir_all(&gw).expect("a directory");
    station::write(&gw, "key.hex", &radiopost::cbor::hex(&key().to_bytes())).expect("written");
    station::Settings {
        callsign: "KK4ODA-1".into(),
        modem: at_gateway.to_string(),
        more_modems: Vec::new(),
        country: "US".into(),
        post_offices: BTreeMap::from([("test.example".into(), base.to_owned())]),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
        operator_checks_rules,
        answer_at_start: true,
        report_status: false,
        copies: None,
        partners: Vec::new(),
        windows: Vec::new(),
        scan: Vec::new(),
        station: None,
    }
    .save(&gw)
    .expect("saved");
    let said = operator::register(
        &gw,
        &dir.join("kk4oda"),
        json!({"channels": [{"dial_hz": 7_101_000, "mode": "USB", "modem": "tcp", "bandwidth_hz": 2300}],
               "hours": "always", "internet": true}),
    )
    .expect("registered");
    assert!(said.starts_with("KK4ODA-1 registered"), "{said}");
    assert!(running.office().state.gateways.contains_key("KK4ODA-1"));
    gw
}

/// Lines the gateway writes until a session ends.
fn session_lines(rx: &std::sync::mpsc::Receiver<String>) -> Vec<String> {
    let mut lines = Vec::new();
    while let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) {
        let over = line.contains("is over") || line.contains("ended");
        lines.push(line);
        if over {
            break;
        }
    }
    lines
}

#[test]
fn a_user_calls_the_gateway_and_mail_moves_both_ways() {
    let dir = scratch("online");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);

    // the user, WD5EMA: one message out, and one waiting at the post office
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let out = draft(
        "club@test.example",
        "maria@example.com",
        "Net tonight",
        "Check-ins start at 8 pm on 3.590.\n",
    );
    let out_id = user.queue(&out).expect("queued");
    let waiting = draft(
        "maria@example.com",
        "club@test.example",
        "Re: Net tonight",
        "Count me in.\n",
    );
    {
        let mut office = running.office();
        let serial = office.next_mailbox_serial("club@test.example");
        office.deliver(
            "club@test.example",
            serial,
            &waiting.air_form(Compression::Deflate),
            "maria@example.com",
            "Re: Net tonight",
            0,
            false,
        );
    }

    let mut said = Vec::new();
    let report = session::call(
        &mut user,
        "KK4ODA-1",
        Kind::Gateway,
        &Options::new(&at_user.to_string()),
        &mut |s| said.push(s.to_owned()),
    )
    .expect("called");
    assert_eq!(report.failed, None, "{said:?}");
    assert_eq!(report.delivered, [out_id], "{said:?}");
    assert_eq!(report.received, [waiting.content_id()], "{said:?}");
    assert_eq!(user.sent, [out_id]);
    assert_eq!(user.outbox.iter().map(|w| w.id).collect::<Vec<_>>(), []);

    // the gateway's own account of it
    let lines = session_lines(&rx);
    assert!(
        lines.iter().any(|l| l == "the session with WD5EMA is over"),
        "{lines:?}"
    );

    // the post office: the message waits to go on by email, and the one picked up is marked
    let office = running.office();
    let outgoing: Vec<&str> = office
        .state
        .outgoing
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(outgoing, [out_id.text().as_str()]);
    let mailbox = &office.state.mailboxes["club@test.example"];
    assert!(mailbox.iter().all(|w| w.picked), "{mailbox:?}");
    // and the gateway kept the caller's credential, to be named by hash next time (RP-3 §5.1)
    let held = std::fs::read_to_string(gw.join("held.json")).expect("held");
    assert!(held.contains("credentials"), "{held}");
}

/// RP-4 §8, wishlist W40: a modem that checks no band rules but says where the radio's dial is
/// leaves the rules to the gateway. Outside the segments where an unattended station may answer it
/// does not answer, and once the radio is turned into one it does.
#[test]
fn the_gateway_answers_only_with_its_radio_in_an_automatic_segment() {
    let dir = scratch("rules");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (server, at_user, at_gateway) = loopback_dialled(Some(14_074_000));
    let (_gw, rx, first) = gateway_checking(&dir, &running, &base, &po_key, at_gateway, false);
    assert!(
        first.starts_with("the radio is at 14.074 MHz, outside the segments")
            && first.contains("answers again once the radio is back inside one"),
        "{first}"
    );
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let call = |user: &mut Store| {
        let mut said = Vec::new();
        let report = session::call(
            user,
            "KK4ODA-1",
            Kind::Gateway,
            &Options::new(&at_user.to_string()),
            &mut |s| said.push(s.to_owned()),
        )
        .expect("the call placed");
        (report.failed, said)
    };
    let (failed, said) = call(&mut user);
    assert!(failed.is_some(), "not answered on 20 m: {said:?}");

    // another program on the station turns the radio to 40 m's segment: the gateway answers
    let knob = server.attach(1, "operator");
    let mut host = rpmi::host::Host::new();
    knob.send(&host.hello("the operator"));
    knob.send(&host.tune(7_101_000));
    let mut heard = Vec::new();
    while let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) {
        let inside = line.starts_with("the radio is at 7.101 MHz, inside");
        heard.push(line);
        if inside {
            break;
        }
    }
    assert!(
        heard.last().is_some_and(|l| l.contains("inside")),
        "{heard:?}"
    );
    let (failed, said) = call(&mut user);
    assert_eq!(failed, None, "answered on 40 m: {said:?}");
    drop(knob);
}

/// W50, RP-4 §4.2, RP-5 §4.4: a gateway set to scan two channels asks its modem to scan them
/// at start, judging both dials itself (W40), updates its record from its operator's enrollment
/// so that it says how long a call must keep trying, and answers a call. Another program's tune
/// ends the scan: the operator wins, and the gateway does not start it again by itself. Its record
/// is updated to the one channel it now listens on, the radio's, with no `scan_s`: on 2026-11-17
/// Aether ended a gateway's scan and the post office went on offering both channels and a 49 s
/// call. Started again, it scans both, and its record lists both again. Each update keeps the
/// credential it was registered with (RP-5 1.10.0 §6.4): registering again had added one at each
/// change, sixteen for KK4ODA-1 at radiopost.org in two weeks.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn a_gateway_that_scans_publishes_how_long_a_call_must_last() {
    let dir = scratch("scanning");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (server, at_user, at_gateway) = loopback_scanning(14_074_000);
    let _operator = client(
        &dir.join("kk4oda"),
        &running,
        &po_key,
        "facundo@test.example",
        "KK4ODA",
    );
    let gw = dir.join("gateway");
    std::fs::create_dir_all(&gw).expect("a directory");
    station::write(&gw, "key.hex", &radiopost::cbor::hex(&key().to_bytes())).expect("written");
    station::Settings {
        callsign: "KK4ODA-1".into(),
        modem: at_gateway.to_string(),
        more_modems: Vec::new(),
        country: "US".into(),
        post_offices: BTreeMap::from([("test.example".into(), base.clone())]),
        resolver: String::new(),
        blocked: Vec::new(),
        only: None,
        operator_checks_rules: false,
        answer_at_start: true,
        report_status: false,
        copies: None,
        partners: Vec::new(),
        windows: Vec::new(),
        scan: vec![3_590_000, 7_101_000],
        station: None,
    }
    .save(&gw)
    .expect("saved");
    let channel =
        |hz: u64| json!({"dial_hz": hz, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300});
    // registered before it ever ran: its modem has not said how long a call must last
    operator::register(
        &gw,
        &dir.join("kk4oda"),
        json!({"channels": [channel(3_590_000), channel(7_101_000)], "hours": "always",
               "internet": true}),
    )
    .expect("registered");
    let published = || {
        running.office().state.gateways["KK4ODA-1"]["channels"]
            .as_array()
            .expect("channels")
            .iter()
            .map(|c| c.get("scan_s").and_then(serde_json::Value::as_u64))
            .collect::<Vec<_>>()
    };
    assert_eq!(published(), [None, None]);

    let credentials = || {
        let office = running.office();
        let mut serials: Vec<u64> = office
            .state
            .credentials
            .iter()
            .filter(|(_, c)| c.operator == "KK4ODA-1")
            .map(|(serial, _)| *serial)
            .collect();
        serials.sort_unstable();
        serials
    };
    let registered = credentials();
    assert_eq!(registered.len(), 1, "{registered:?}");
    // its operator registered it from this computer: the gateway updates its record from there
    let (monitor, running_gw, rx) = answering(&gw);
    let mut heard = Vec::new();
    while let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) {
        let done = line.starts_with("registration updated");
        heard.push(line);
        if done {
            break;
        }
    }
    assert!(
        heard.iter().any(|l| l
            .starts_with("scanning 2 channels, 3.590, 7.101 MHz: a call must keep trying 10 s")),
        "{heard:?}"
    );
    assert!(
        heard
            .last()
            .is_some_and(|l| l.starts_with("registration updated")),
        "{heard:?}"
    );
    assert_eq!(published(), [Some(10), Some(10)]);
    // the modem's simulated radio went to the first dial, the gateway's home
    let scanning = |server: &rpmi::tcp::Server| server.with_channel(|c| c.scanning(1).to_vec());
    assert_eq!(scanning(&server), [3_590_000, 7_101_000]);
    assert_eq!(server.with_channel(|c| c.dial(1)), Some(3_590_000));

    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let mut said = Vec::new();
    let report = session::call(
        &mut user,
        "KK4ODA-1",
        Kind::Gateway,
        &Options::new(&at_user.to_string()),
        &mut |s| said.push(s.to_owned()),
    )
    .expect("the call placed");
    assert_eq!(report.failed, None, "{said:?}");
    session_lines(&rx);

    // another program on the station tunes the radio: the scan ends, and stays ended
    let knob = server.attach(1, "operator");
    let mut host = rpmi::host::Host::new();
    knob.send(&host.hello("the operator"));
    knob.send(&host.tune(7_101_000));
    let mut heard = Vec::new();
    while let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) {
        let ended = line.starts_with("the scan ended");
        heard.push(line);
        if ended {
            break;
        }
    }
    assert_eq!(
        heard.last().map(String::as_str),
        Some("the scan ended: another program tuned the radio; the radio stays where it is"),
        "{heard:?}"
    );
    assert_eq!(scanning(&server), Vec::<u64>::new());
    assert_eq!(server.with_channel(|c| c.dial(1)), Some(7_101_000));
    let mut heard = Vec::new();
    while let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) {
        let done = line.starts_with("registration updated");
        heard.push(line);
        if done {
            break;
        }
    }
    assert_eq!(
        heard.first().map(String::as_str),
        Some("listening on 7.101 MHz only, until the scan runs again"),
        "{heard:?}"
    );
    assert!(
        heard.last().is_some_and(
            |l| l.starts_with("registration updated, since what it listens on changed")
        ),
        "{heard:?}"
    );
    let listed = || {
        running.office().state.gateways["KK4ODA-1"]["channels"]
            .as_array()
            .expect("channels")
            .iter()
            .map(|c| {
                (
                    c["dial_hz"].as_u64().expect("a dial"),
                    c.get("scan_s").and_then(serde_json::Value::as_u64),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(), [(7_101_000, None)], "only where it listens now");
    drop(knob);

    // started again, it scans both channels again, and its record lists both
    monitor.stop();
    running_gw
        .join()
        .expect("the answering loop")
        .expect("stopped");
    let (monitor, running_gw, rx) = answering(&gw);
    let mut heard = Vec::new();
    while let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) {
        let done = line.starts_with("registration updated");
        heard.push(line);
        if done {
            break;
        }
    }
    assert!(
        heard
            .last()
            .is_some_and(|l| l.starts_with("registration updated")),
        "{heard:?}"
    );
    assert_eq!(listed(), [(3_590_000, Some(10)), (7_101_000, Some(10))]);
    // three updates, and still the one credential, the one the gateway holds
    assert_eq!(credentials(), registered);
    let held = std::fs::read_to_string(gw.join("credential.hex")).expect("a credential");
    let held =
        radiopost::credential::Credential::decode(&station::unhex(held.trim()).expect("hex"))
            .expect("a credential");
    assert_eq!([held.body.serial], registered[..]);
    monitor.stop();
    running_gw
        .join()
        .expect("the answering loop")
        .expect("stopped");
}

/// RP-3 §10 (2026-11-17, the mobile's P2P calls to the home station): a client that calls a
/// gateway's callsign for station-to-station mail reaches the gateway, whose welcome carries no
/// client's proof. The client hangs up and says so in plain words; the gateway's log says why the
/// client left, from the `ERROR` it sent.
#[test]
fn a_station_call_that_meets_a_gateway_is_said_plainly_at_both_ends() {
    let dir = scratch("p2p-gateway");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let gw = set_up_gateway(&dir, &running, &base, &po_key, at_gateway, true);
    let (monitor, running_gw, rx) = answering(&gw);
    let first = rx.recv_timeout(Duration::from_secs(10)).expect("a line");
    assert!(first.starts_with("listening as KK4ODA-1"), "{first}");
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let mut said = Vec::new();
    let report = session::call(
        &mut user,
        "KK4ODA-1",
        Kind::Station,
        &Options::new(&at_user.to_string()),
        &mut |s| said.push(s.to_owned()),
    )
    .expect("the call placed");
    let plain = "KK4ODA-1 is a gateway: for P2P, call the other operator's own callsign while \
                 their client listens";
    assert_eq!(report.failed.as_deref(), Some(plain), "{said:?}");
    assert!(said.iter().any(|l| l == plain), "{said:?}");
    assert!(
        !said
            .iter()
            .any(|l| l.starts_with("refused the other station")),
        "said once, plainly: {said:?}"
    );
    session_lines(&rx);
    // the gateway's own log, as its panel shows it
    let (logged, _) = monitor.log_since(0);
    assert!(
        logged.iter().any(|(_, l)| l
            == "WD5EMA sent ERROR not-authorized: called for station-to-station mail, and a \
                gateway answered: the client hung up"),
        "{logged:?}"
    );
    monitor.stop();
    running_gw
        .join()
        .expect("the answering loop")
        .expect("stopped");
}

/// The gateway in `dir` answering on a thread, with a monitor to stop it, and what it says.
fn answering(
    dir: &Path,
) -> (
    std::sync::Arc<radiopost_gateway::monitor::Monitor>,
    thread::JoinHandle<Result<(), String>>,
    std::sync::mpsc::Receiver<String>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let monitor = std::sync::Arc::new(radiopost_gateway::monitor::Monitor::new());
    let running = {
        let monitor = std::sync::Arc::clone(&monitor);
        let dir = dir.to_owned();
        thread::spawn(move || {
            station::run(&dir, &monitor, &mut |line| {
                let _ = tx.send(line.to_owned());
            })
        })
    };
    (monitor, running, rx)
}

/// RP-1 §6.3 step 5, RP-3 §5.2, RP-5 §5.2: a laptop whose clock is an hour off signs the
/// gateway's challenge instead, and the post office takes it.
#[test]
fn a_client_whose_clock_is_off_signs_the_challenge_and_gets_through() {
    let dir = scratch("skewed");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (_gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);

    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let out = draft(
        "club@test.example",
        "maria@example.com",
        "Clock",
        "My clock is wrong.\n",
    );
    let out_id = user.queue(&out).expect("queued");
    let mut opts = Options::new(&at_user.to_string());
    opts.clock = Some(serve::now() - 3600);
    let mut said = Vec::new();
    let report = session::call(&mut user, "KK4ODA-1", Kind::Gateway, &opts, &mut |s| {
        said.push(s.to_owned());
    })
    .expect("called");
    assert_eq!(report.failed, None, "{said:?}");
    assert_eq!(report.delivered, [out_id], "{said:?}");
    let lines = session_lines(&rx);
    assert!(
        lines.iter().any(|l| l == "the session with WD5EMA is over"),
        "{lines:?}"
    );
    let office = running.office();
    assert_eq!(office.state.outgoing.len(), 1);
    // the challenge is in the post office's replay cache: the same statement cannot open another
    assert!(
        office
            .state
            .replay
            .iter()
            .any(|(a, n, _)| a == "club@test.example" && n.len() == 32),
        "{:?}",
        office.state.replay
    );
}

/// Bytes that do not compress, as a photo's or a video's do not: the post office judges the air
/// form it will serve, compressed when smaller (RP-5 §5.3).
fn random_bytes(n: usize, seed: u64) -> Vec<u8> {
    let mut x = 0x9E37_79B9_7F4A_7C15 ^ seed;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()[0]
        })
        .collect()
}

/// An email whose two attachments together are over the post office's `max_air_bytes`: both are
/// held (RP-6 §2.4 step 5).
fn email_with_large_attachments(photo: &[u8], video: &[u8]) -> Vec<u8> {
    let b64 = |data: &[u8]| {
        let mut t = radiopost::base64url::encode(data)
            .replace('-', "+")
            .replace('_', "/");
        while t.len() % 4 != 0 {
            t.push('=');
        }
        t.as_bytes()
            .chunks(76)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join("\r\n")
    };
    format!(
        "From: Maria <maria@example.com>\r\n\
         To: club@test.example\r\n\
         Subject: The house\r\n\
         Message-ID: <house@example.com>\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"b\"\r\n\
         \r\n\
         --b\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         \r\n\
         Here is the house, a photo and a walk round.\r\n\
         --b\r\n\
         Content-Type: image/jpeg\r\n\
         Content-Disposition: attachment; filename=\"house.jpg\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         {}\r\n\
         --b\r\n\
         Content-Type: video/mp4\r\n\
         Content-Disposition: attachment; filename=\"house.mp4\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         {}\r\n\
         --b--\r\n",
        b64(photo),
        b64(video)
    )
    .into_bytes()
}

/// RP-3 §5.6, RP-5 §5.3, RP-6 §2.5: an email's attachments too large for the radio are held; the
/// user picks the message up, asks for one attachment by name, and on the next call receives it,
/// in a new message from the post office.
#[test]
fn a_held_attachment_is_asked_for_by_radio_and_comes_on_the_next_call() {
    let dir = scratch("held");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (_gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let photo = random_bytes(30_000, 7);
    let video = random_bytes(50_000, 13);
    running
        .email_in(
            "maria@example.com",
            &["club@test.example".into()],
            &email_with_large_attachments(&photo, &video),
        )
        .expect("taken");

    let call = |user: &mut Store| {
        let mut said = Vec::new();
        let report = session::call(
            user,
            "KK4ODA-1",
            Kind::Gateway,
            &Options::new(&at_user.to_string()),
            &mut |s| said.push(s.to_owned()),
        )
        .expect("called");
        assert_eq!(report.failed, None, "{said:?}");
        let lines = session_lines(&rx);
        assert!(
            lines.iter().any(|l| l == "the session with WD5EMA is over"),
            "{lines:?}"
        );
        (report, said)
    };

    // the first call: the message, its attachments held
    let (report, said) = call(&mut user);
    assert_eq!(report.received.len(), 1, "{said:?}");
    let original = user.message(&report.received[0]).expect("kept");
    let held = Store::held(&original);
    let names: Vec<&str> = held.iter().map(|(n, ..)| n.as_str()).collect();
    assert_eq!(names, ["house.jpg", "house.mp4"]);
    assert_eq!(held[0].2, 30_000);

    // the user asks for the photo
    let asked = user
        .ask_for_held(&report.received[0], &["house.jpg".into()])
        .expect("asked");
    assert_eq!(asked, ["house.jpg"]);
    assert_eq!(user.files.len(), 1);
    // kept in the home, with the serial it is asked by
    let reopened = Store::open(&dir.join("wd5ema")).expect("the home");
    assert_eq!(reopened.files, user.files);
    assert_eq!(reopened.inbox[0].serial, Some(user.files[0].0));
    assert_eq!(
        reopened.files_asked_for(),
        [format!(
            "house.jpg, 30000 bytes, of {}",
            &report.received[0].text()[..6]
        )]
    );
    let unknown = user.ask_for_held(&report.received[0], &["house.png".into()]);
    assert!(unknown.is_err(), "{unknown:?}");

    // the second call asks; the gateway says how the post office took it
    let (report, said) = call(&mut user);
    assert_eq!(report.received, [], "{said:?}");
    assert!(
        said.iter()
            .any(|s| s
                == "notice: Your attachments are in a new message, waiting for your next call."),
        "{said:?}"
    );
    assert_eq!(user.files, [], "{said:?}");

    // the third call brings the photo, in a message from the post office
    let (report, said) = call(&mut user);
    assert_eq!(report.received.len(), 1, "{said:?}");
    let came = user.message(&report.received[0]).expect("kept");
    assert_eq!(came.from(), Some("postmaster@test.example"));
    let map = came.map();
    assert_eq!(
        map.get(radiopost::message::key::SUBJECT)
            .and_then(radiopost::cbor::Value::as_text),
        Some("Attachments: The house")
    );
    let files = map
        .get(radiopost::message::key::FILES)
        .and_then(radiopost::cbor::Value::as_array)
        .expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0].get(1).and_then(radiopost::cbor::Value::as_text),
        Some("house.jpg")
    );
    assert_eq!(
        files[0].get(3).and_then(radiopost::cbor::Value::as_bytes),
        Some(photo.as_slice())
    );
}

/// W1, RP-2 §2 key 10, RP-6 §2.4 step 8 and §3.1: an email comes down by radio, the user replies
/// by radio, and the email the post office sends answers it: `In-Reply-To` and `References` name
/// the original's `Message-ID`, so the sender's mail program keeps the thread.
#[test]
fn a_reply_by_radio_keeps_the_email_thread() {
    use radiopost_client::compose::{self, Answer, Draft};
    let dir = scratch("reply");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (_gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    running
        .email_in(
            "maria@example.com",
            &["club@test.example".into()],
            b"From: Maria <maria@example.com>\r\n\
              To: club@test.example\r\n\
              Subject: Net tonight\r\n\
              Message-ID: <net-41@example.com>\r\n\
              \r\n\
              Are you on the net tonight?\r\n",
        )
        .expect("taken");
    let call = |user: &mut Store| {
        let mut said = Vec::new();
        let report = session::call(
            user,
            "KK4ODA-1",
            Kind::Gateway,
            &Options::new(&at_user.to_string()),
            &mut |s| said.push(s.to_owned()),
        )
        .expect("called");
        assert_eq!(report.failed, None, "{said:?}");
        let lines = session_lines(&rx);
        assert!(
            lines.iter().any(|l| l == "the session with WD5EMA is over"),
            "{lines:?}"
        );
        report
    };

    // the email comes down; the user answers it, as the panel's Reply does
    let report = call(&mut user);
    assert_eq!(report.received.len(), 1);
    let original = user.message(&report.received[0]).expect("kept");
    let started = compose::answer(
        &original,
        "club@test.example",
        Answer::Reply,
        &radiopost::forms::Template::published(),
        &[],
    );
    assert_eq!(started.to, ["maria@example.com"]);
    assert_eq!(started.subject, "Re: Net tonight");
    let reply = Draft {
        from: "club@test.example".into(),
        to: started.to,
        cc: started.cc,
        date: serve::now(),
        subject: started.subject,
        body: "Yes, from the shelter.\n".into(),
        files: started.files,
        priority: 0,
        reply_to: started.reply_to,
        form: None,
    }
    .message()
    .expect("a message");
    let reply_id = user.queue(&reply).expect("queued");
    let report = call(&mut user);
    assert_eq!(report.delivered, [reply_id]);

    // the email the post office sends is in the thread
    let sent = std::sync::Mutex::new(Vec::new());
    let said = running.send_waiting(&|_from, _to, email| {
        sent.lock()
            .expect("the emails")
            .push(String::from_utf8_lossy(email).into_owned());
        Ok(())
    });
    assert_eq!(
        said,
        [format!("{}: sent to maria@example.com", reply_id.text())]
    );
    let sent = sent.into_inner().expect("the emails");
    assert_eq!(sent.len(), 1);
    for header in [
        "In-Reply-To: <net-41@example.com>\r\n",
        "References: <net-41@example.com>\r\n",
        "Subject: Re: Net tonight\r\n",
    ] {
        assert!(sent[0].contains(header), "{header}{}", sent[0]);
    }
}

/// The gateway's token at the post office: as its station logs in (RP-5 §3).
fn gateway_token(running: &Running, base: &str, gw: &Path) -> String {
    use radiopost::{base64url, crypto};
    let api = |path: &str, body: &serde_json::Value| {
        let bytes = if body.is_null() {
            Vec::new()
        } else {
            body.to_string().into_bytes()
        };
        let (status, _, text) = running.api("POST", path, None, &bytes);
        assert_eq!(status, 200, "{path}: {text}");
        serde_json::from_str::<serde_json::Value>(&text).expect("JSON")
    };
    let nonce = api("/auth/challenge", &serde_json::Value::Null)["nonce"]
        .as_str()
        .expect("a nonce")
        .to_owned();
    let mut signed = base64url::decode(&nonce).expect("base64url");
    signed.extend_from_slice(base.as_bytes());
    let credential = std::fs::read_to_string(gw.join("credential.hex")).expect("the credential");
    let credential = radiopost_client::store::unhex(credential.trim()).expect("hex");
    let seed = std::fs::read_to_string(gw.join("key.hex")).expect("the gateway's key");
    let seed: [u8; 32] = radiopost_client::store::unhex(seed.trim())
        .and_then(|b| b.try_into().ok())
        .expect("32 bytes");
    let signature = crypto::sign(
        crypto::context::API_LOGIN,
        &signed,
        &SigningKey::from_bytes(&seed),
    );
    api(
        "/auth/token",
        &json!({"credential": base64url::encode(&credential), "nonce": nonce,
                "signature": base64url::encode(&signature)}),
    )["token"]
        .as_str()
        .expect("a token")
        .to_owned()
}

/// W18, RP-5 §5.3: mail from the Internet comes down compressed when that is smaller. A long
/// text email's air form is DEFLATE and smaller than uncompressed; the post office serves those
/// bytes every time, and in the copy placed ahead at the user's usual gateway; the client
/// decodes it, carried by radio through the gateway. A photo that does not compress stays
/// uncompressed.
#[test]
#[allow(clippy::too_many_lines, reason = "one story, told in order")]
fn mail_comes_down_compressed_when_that_is_smaller() {
    use radiopost::base64url;
    use radiopost::message::{Message, key as field};
    let dir = scratch("compressed");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    {
        // KK4ODA-1 takes copies placed ahead, and is the club's usual gateway (RP-5 §5.8)
        let mut office = running.office();
        let record = office
            .state
            .gateways
            .get_mut("KK4ODA-1")
            .expect("registered");
        record["copies"] = json!({"users": 20, "days": 7, "max_air_bytes": 65_536});
        office.state.settings.insert(
            "club@test.example".into(),
            json!({"usual_gateways": ["KK4ODA-1"]}),
        );
    }
    let mut roster = String::new();
    for n in 1..=40 {
        let _ = write!(
            roster,
            "Bed {n:02}: occupied, adult, no medical needs, meals at 07:00 and 18:00.\r\n"
        );
    }
    running
        .email_in(
            "eoc@example.org",
            &["club@test.example".into()],
            format!(
                "From: EOC <eoc@example.org>\r\nTo: club@test.example\r\n\
                 Subject: Shelter roster\r\nMessage-ID: <roster@example.org>\r\n\r\n{roster}"
            )
            .as_bytes(),
        )
        .expect("taken");
    let photo = random_bytes(20_000, 3);
    let b64 = {
        let mut t = base64url::encode(&photo)
            .replace('-', "+")
            .replace('_', "/");
        while t.len() % 4 != 0 {
            t.push('=');
        }
        t
    };
    running
        .email_in(
            "maria@example.com",
            &["club@test.example".into()],
            format!(
                "From: maria@example.com\r\nTo: club@test.example\r\nSubject: Roof\r\n\
                 Message-ID: <roof@example.com>\r\nMIME-Version: 1.0\r\n\
                 Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\n\
                 Content-Type: text/plain\r\n\r\nThe roof.\r\n--b\r\n\
                 Content-Type: image/jpeg\r\n\
                 Content-Disposition: attachment; filename=\"roof.jpg\"\r\n\
                 Content-Transfer-Encoding: base64\r\n\r\n{b64}\r\n--b--\r\n"
            )
            .as_bytes(),
        )
        .expect("taken");

    // as the post office keeps them: the roster DEFLATE and smaller, the photo uncompressed
    let (roster_air, photo_air) = {
        let office = running.office();
        let mailbox = &office.state.mailboxes["club@test.example"];
        let air = |subject: &str| {
            base64url::decode(
                &mailbox
                    .iter()
                    .find(|w| w.subject == subject)
                    .expect("waiting")
                    .air,
            )
            .expect("base64url")
        };
        (air("Shelter roster"), air("Roof"))
    };
    let roster_message = Message::from_air(&roster_air).expect("a message");
    let plain = roster_message.air_form(Compression::None);
    assert_eq!(roster_air[0], 1, "DEFLATE");
    assert!(
        roster_air.len() * 2 < plain.len(),
        "{} bytes against {} uncompressed",
        roster_air.len(),
        plain.len()
    );
    assert_eq!(
        photo_air[0], 0,
        "a photo that does not compress goes as it is"
    );
    let photo_message = Message::from_air(&photo_air).expect("a message");
    assert!(
        photo_message.air_form(Compression::Deflate).len() >= photo_air.len(),
        "DEFLATE would be no smaller"
    );
    assert_eq!(
        photo_message
            .map()
            .get(field::FILES)
            .and_then(radiopost::cbor::Value::as_array)
            .map(<[radiopost::cbor::Value]>::len),
        Some(1),
        "the photo is carried, not held"
    );

    // the same bytes on each request, and in the copy placed ahead
    let token = gateway_token(&running, &base, &gw);
    for _ in 0..2 {
        let (status, _, text) = running.api("GET", "/copies?after=&wait=0", Some(&token), &[]);
        assert_eq!(status, 200, "{text}");
        let polled: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let copy = polled["items"]
            .as_array()
            .expect("items")
            .iter()
            .find(|i| i["subject"] == "Shelter roster")
            .expect("the roster's copy");
        assert_eq!(copy["air"], base64url::encode(&roster_air));
    }

    // the user calls: both come down by radio, and the client decodes them
    let mut said = Vec::new();
    let report = session::call(
        &mut user,
        "KK4ODA-1",
        Kind::Gateway,
        &Options::new(&at_user.to_string()),
        &mut |s| said.push(s.to_owned()),
    )
    .expect("called");
    assert_eq!(report.failed, None, "{said:?}");
    let lines = session_lines(&rx);
    assert!(
        lines.iter().any(|l| l == "the session with WD5EMA is over"),
        "{lines:?}"
    );
    assert_eq!(report.received.len(), 2, "{said:?}");
    assert!(report.received.contains(&roster_message.content_id()));
    let came = user.message(&roster_message.content_id()).expect("kept");
    assert_eq!(came, roster_message);
    assert!(
        came.map()
            .get(field::BODY)
            .and_then(radiopost::cbor::Value::as_text)
            .is_some_and(|b| b.starts_with("Bed 01: occupied") && b.contains("Bed 40: occupied")),
        "the text, whole"
    );
    // the same bytes again, once picked up: the post office kept what it made
    let office = running.office();
    let kept = office.state.mailboxes["club@test.example"]
        .iter()
        .find(|w| w.subject == "Shelter roster")
        .expect("kept");
    assert!(kept.picked);
    assert_eq!(kept.air, base64url::encode(&roster_air));
}

/// One HTTP exchange with a panel on loopback, as its page makes one: the status and the JSON.
fn panel_http(
    at: SocketAddr,
    method: &str,
    path: &str,
    body: &serde_json::Value,
) -> (u16, serde_json::Value) {
    use std::io::{Read as _, Write as _};
    let mut s = std::net::TcpStream::connect(at).expect("the panel");
    let body = if method == "POST" {
        body.to_string()
    } else {
        String::new()
    };
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-RadioPost: 1\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        at.port(),
        body.len()
    )
    .expect("sent");
    let mut text = String::new();
    s.read_to_string(&mut text).expect("an answer");
    let status = text[9..12].parse().expect("a status");
    let json = text
        .split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b).ok())
        .unwrap_or_default();
    (status, json)
}

/// Text that does not shrink much under DEFLATE: `n` hex digits of a fixed stream.
fn noise(n: usize) -> String {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            char::from_digit(u32::try_from(x % 16).expect("a digit"), 16).expect("hex")
        })
        .collect()
}

/// A call to KK4ODA-1 made from the client's panel, fetching `fetch`: the panel's state once it
/// is over, the call having succeeded.
fn call_from_panel(
    panel: SocketAddr,
    at_user: SocketAddr,
    fetch: &serde_json::Value,
) -> serde_json::Value {
    let (status, said) = panel_http(
        panel,
        "POST",
        "/api/call",
        &json!({"callsign": "KK4ODA-1", "station": false, "adapter": at_user.to_string(),
                "fetch": fetch}),
    );
    assert_eq!(status, 200, "{said}");
    let until = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let (_, state) = panel_http(panel, "GET", "/api/state", &json!(null));
        if state["activity"]["state"] == "idle" {
            assert_eq!(
                state["activity"]["failed"],
                serde_json::Value::Null,
                "{state}"
            );
            return state;
        }
        assert!(
            std::time::Instant::now() < until,
            "the call never ends: {state}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

/// The client's panel, as a user finds a gateway and chooses what to fetch: the post office's
/// gateway list fetched and checked against its key (RP-5 §4.4); a call that fetches only the
/// list of what waits (RP-3 §6.2); one message marked; the next call fetches it alone.
#[test]
fn a_user_finds_the_gateway_and_fetches_what_they_chose() {
    use radiopost_client::panel::Panel;

    let dir = scratch("choose");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (_gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    user.post_office = Some(base.clone());
    user.save().expect("saved");
    let mut serials = Vec::new();
    for subject in ["Antenna plans", "Net minutes", "Field day"] {
        let m = draft(
            "maria@example.com",
            "club@test.example",
            subject,
            &noise(3000),
        );
        assert!(
            m.air_form(Compression::Deflate).len() > 1000,
            "more than comes unasked"
        );
        let mut office = running.office();
        let serial = office.next_mailbox_serial("club@test.example");
        office.deliver(
            "club@test.example",
            serial,
            &m.air_form(Compression::Deflate),
            "maria@example.com",
            subject,
            0,
            false,
        );
        serials.push(serial);
    }
    let panel = Panel::new(&dir.join("wd5ema"), None)
        .start("127.0.0.1:0")
        .expect("a port");
    let call = |fetch: serde_json::Value| call_from_panel(panel, at_user, &fetch);

    // the gateway list, from the post office over the Internet, kept in the home
    let (status, list) = panel_http(panel, "POST", "/api/gateways", &json!({}));
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["domain"], "test.example");
    assert_eq!(list["gateways"][0]["callsign"], "KK4ODA-1");
    assert_eq!(list["gateways"][0]["channels"][0]["dial_hz"], 7_101_000);
    let (status, ranked) = panel_http(panel, "POST", "/api/grid", &json!({"grid": "em73"}));
    assert_eq!(status, 200, "{ranked}");
    assert_eq!(ranked["grid"], "EM73");
    let (status, _) = panel_http(panel, "POST", "/api/grid", &json!({"grid": "nowhere"}));
    assert_eq!(status, 400, "not a grid square");

    // the first call fetches only the list of what waits
    let state = call(json!("none"));
    assert_eq!(state["counts"]["inbox"], 0, "{state}");
    assert_eq!(state["counts"]["waiting"], 3, "{state}");
    session_lines(&rx);
    let (_, waiting) = panel_http(panel, "GET", "/api/waiting", &json!(null));
    assert_eq!(waiting["via"], "KK4ODA-1");
    let listed: Vec<u64> = waiting["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| e["serial"].as_u64().expect("a serial"))
        .collect();
    assert_eq!(listed, serials);

    // the user marks the second; a serial that did not wait is refused
    let (status, marked) = panel_http(panel, "POST", "/api/fetch", &json!({"serial": serials[1]}));
    assert_eq!(status, 200, "{marked}");
    assert_eq!(marked["entries"][1]["fetch"], true);
    assert_eq!(marked["entries"][0]["fetch"], false);
    let (status, _) = panel_http(panel, "POST", "/api/fetch", &json!({"serial": 9999}));
    assert_eq!(status, 400);

    // the next call, still fetching only the list, brings the one marked
    let state = call(json!("none"));
    assert_eq!(state["counts"]["inbox"], 1, "{state}");
    session_lines(&rx);
    let (_, inbox) = panel_http(panel, "GET", "/api/folder?name=inbox", &json!(null));
    assert_eq!(inbox[0]["subject"], "Net minutes");
    let (_, waiting) = panel_http(panel, "GET", "/api/waiting", &json!(null));
    let left: Vec<(u64, bool)> = waiting["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e["serial"].as_u64().expect("a serial"), e["fetch"] == true))
        .collect();
    assert_eq!(left, [(serials[0], false), (serials[2], false)]);
    let home = Store::open(&dir.join("wd5ema")).expect("the home");
    assert!(
        home.fetch_next.is_empty(),
        "a mark goes once its message came: {:?}",
        home.fetch_next
    );
}

/// RP-5 §4: a home whose user chose to trust another key for its post office (`radiopost trust`,
/// so not replaced by following, RP-1 §7.3) refuses the post office's gateway list, and keeps none.
#[test]
fn a_gateway_list_signed_by_another_key_is_refused() {
    let dir = scratch("stranger");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, _at_user, at_gateway) = loopback();
    let (_gw, _rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut stranger = client(
        &dir.join("n0call"),
        &running,
        &po_key,
        "n0call@test.example",
        "N0CALL",
    );
    stranger.post_office = Some(base);
    std::fs::write(
        dir.join("n0call/trust.json"),
        json!({"test.example": [{"public": radiopost::cbor::hex(&key().verifying_key().to_bytes()),
                                 "not_before": 0, "not_after": u64::MAX, "how": "pinned"}]})
        .to_string(),
    )
    .expect("another key trusted");
    let refused = radiopost_client::online::gateways(&mut stranger).expect_err("refused");
    assert!(refused.contains("not signed"), "{refused}");
    assert!(stranger.gateway_list.is_none());
}

/// RP-1 §4.2, RP-3 §5.8: a client asks for a renewed credential in `HELLO` only in the
/// credential's last month, and keeps what the post office issues through the gateway.
#[test]
fn a_client_renews_its_credential_on_a_gateway_call_when_it_is_due() {
    let dir = scratch("renew-by-radio");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (_gw, _rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let before = user.me().expect("a credential");
    let mut opts = Options::new(&at_user.to_string());
    let call = |user: &mut radiopost_client::store::Store, opts: &Options| {
        let mut said = Vec::new();
        let report = session::call(user, "KK4ODA-1", Kind::Gateway, opts, &mut |s| {
            said.push(s.to_owned());
        })
        .expect("called");
        assert_eq!(report.failed, None, "{said:?}");
        said
    };

    // ninety days to run: nothing asked, nothing changed
    let said = call(&mut user, &opts);
    assert!(
        !said.iter().any(|l| l.starts_with("asking for a renewed")),
        "{said:?}"
    );
    assert_eq!(user.me().expect("a credential").serial, before.serial);

    // renewing in the last hundred days: asked, and the new one kept
    opts.renew_within = 100 * 86_400;
    let said = call(&mut user, &opts);
    assert!(
        said.iter().any(|l| l
            .starts_with("asking for a renewed credential: this one runs out in ")
            && l.ends_with(" days")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|l| l == "a renewed credential, kept for the next session"),
        "{said:?}"
    );
    let after = user.me().expect("a credential");
    assert_ne!(after.serial, before.serial);
    assert_eq!(
        (
            after.address.as_str(),
            after.operator.as_str(),
            after.device
        ),
        (
            before.address.as_str(),
            before.operator.as_str(),
            before.device
        )
    );
    assert!(after.expires >= before.expires);
}

/// A post office out of reach that says so at once: a port that takes each connection and closes
/// it, which the HTTP client reports as the post office unreachable. Not a closed port: Windows
/// refuses a connection to one only after about two seconds of retries (Linux at once), longer
/// than the tests that count failures wait.
fn out_of_reach() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            drop(stream);
        }
    });
    format!("http://{at}")
}

/// RP-5 §6.2: in its credential's last month the gateway renews its own credential with its
/// account's post office, and the gateway already answering takes it up at its next session; with
/// the post office out of reach it says why once, not at every try.
#[test]
fn the_gateway_renews_its_own_credential_and_answers_with_it() {
    let dir = scratch("gateway-renewal");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (gw, rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let credential = || {
        station::Station::load(&gw)
            .expect("the gateway")
            .credential()
            .expect("a credential")
    };
    let before = credential();

    // ninety days to run: not due
    assert_eq!(
        station::renew_if_due(&gw, station::now(), radiopost::credential::RENEW_WITHIN),
        Ok(None)
    );

    // the answering loop's renewal, with a hundred days' notice: its first try is at once, and
    // the next an hour on (with every try at once, a credential just renewed would be due again)
    let mut renewal = station::Renewal::new(&gw, Duration::from_secs(3600), 100 * 86_400);
    let mut said = Vec::new();
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while said.is_empty() {
        assert!(std::time::Instant::now() < until, "no renewal");
        renewal.tick(&mut |l: &str| said.push(l.to_owned()));
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        said[0].starts_with("renewed the gateway's credential: serial "),
        "{said:?}"
    );
    let after = credential();
    assert_ne!(after.serial, before.serial);
    assert_eq!(
        (
            after.address.as_str(),
            after.operator.as_str(),
            after.device,
            after.flags
        ),
        (
            before.address.as_str(),
            before.operator.as_str(),
            before.device,
            before.flags
        )
    );

    // the gateway already answering uses it from its next session
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let opts = Options::new(&at_user.to_string());
    let report =
        session::call(&mut user, "KK4ODA-1", Kind::Gateway, &opts, &mut |_| {}).expect("called");
    assert_eq!(report.failed, None);
    let lines = session_lines(&rx);
    assert!(
        lines
            .iter()
            .any(|l| l == "this session uses the gateway's renewed credential"),
        "{lines:?}"
    );

    // its account's post office out of reach: said once, however many tries
    let mut settings = station::Settings::load(&gw).expect("settings");
    settings
        .post_offices
        .insert("test.example".into(), out_of_reach());
    settings.save(&gw).expect("saved");
    let mut renewal = station::Renewal::new(&gw, Duration::ZERO, 100 * 86_400);
    let mut said = Vec::new();
    let until = std::time::Instant::now() + Duration::from_millis(1500);
    while std::time::Instant::now() < until {
        renewal.tick(&mut |l: &str| said.push(l.to_owned()));
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("could not renew the gateway's credential: test.example's post office"),
        "{said:?}"
    );
    assert_eq!(credential().serial, after.serial, "nothing kept");
}

/// Wishlist W24: a caller the gateway's operator refuses, by callsign (every SSID of it) or by
/// address, is answered with `refused-by-policy` and a line saying so, from its next call on while
/// the gateway answers; taken off the list, it is carried again.
#[test]
fn a_caller_the_operator_refuses_is_told_so_and_carried_again_once_taken_off() {
    let dir = scratch("refused-caller");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, at_user, at_gateway) = loopback();
    let (gw, _rx) = gateway(&dir, &running, &base, &po_key, at_gateway);
    let mut user = client(
        &dir.join("wd5ema"),
        &running,
        &po_key,
        "club@test.example",
        "WD5EMA",
    );
    let opts = Options::new(&at_user.to_string());
    let call = |user: &mut Store| {
        let mut said = Vec::new();
        let report = session::call(user, "KK4ODA-1", Kind::Gateway, &opts, &mut |s| {
            said.push(s.to_owned());
        })
        .expect("called");
        (report.failed, said)
    };

    // refused by its callsign without an SSID, while the gateway answers
    let added = radiopost_gateway::refused::add(&gw, "wd5ema", "testing W24", 1).expect("added");
    assert!(added.contains("every SSID"), "{added}");
    let (failed, said) = call(&mut user);
    let failed = failed.expect("refused");
    assert!(
        failed.contains("refused-by-policy")
            && failed.contains("KK4ODA-1's operator does not carry sessions for WD5EMA"),
        "{failed} {said:?}"
    );
    assert!(
        !failed.contains("testing W24"),
        "the note stays with the operator"
    );

    // by its address, whatever its case
    assert!(radiopost_gateway::refused::remove(&gw, "WD5EMA").expect("removed"));
    radiopost_gateway::refused::add(&gw, "Club@Test.Example", "", 2).expect("added");
    let (failed, said) = call(&mut user);
    let failed = failed.expect("refused");
    assert!(
        failed.contains("does not carry sessions for club@test.example"),
        "{failed} {said:?}"
    );

    // another station's SSID refuses only that one
    assert!(radiopost_gateway::refused::remove(&gw, "club@test.example").expect("removed"));
    radiopost_gateway::refused::add(&gw, "WD5EMA-7", "", 3).expect("added");
    let (failed, said) = call(&mut user);
    assert_eq!(failed, None, "{said:?}");

    // and off the list, carried again
    assert!(radiopost_gateway::refused::remove(&gw, "wd5ema-7").expect("removed"));
    let (failed, said) = call(&mut user);
    assert_eq!(failed, None, "{said:?}");
}

/// The post office's status list (RP-5 §4.6), polled until `wanted` says it holds, for up to
/// `secs` seconds: the last list read.
fn status_until(
    running: &Running,
    secs: u64,
    wanted: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    let until = std::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let list = running.office().status_list(now);
        if wanted(&list) || std::time::Instant::now() > until {
            return list;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn the_gateway_reports_whether_it_is_on_the_air_unless_turned_off() {
    let dir = scratch("status");
    let (running, base, po_key) = post_office(&dir.join("po"));
    let (_server, _at_user, at_gateway) = loopback();
    let gw = set_up_gateway(&dir, &running, &base, &po_key, at_gateway, true);
    // on, as a gateway's settings are unless its operator turns it off (D45)
    let mut settings = station::Settings::load(&gw).expect("settings");
    settings.report_status = true;
    settings.save(&gw).expect("saved");
    let gw_dir = gw.clone();
    thread::spawn(move || {
        let _ = station::serve(&gw_dir, &mut |_| {});
    });
    // opening, then listening on its one channel (RP-5 §5.9): no more often than every 10 s
    let listening = |l: &serde_json::Value| l["status"][0]["report"]["state"] == "listening";
    let list = status_until(&running, 30, listening);
    assert!(listening(&list), "{list}");
    let entry = &list["status"][0];
    assert_eq!(entry["callsign"], "KK4ODA-1");
    assert_eq!(
        entry["report"],
        json!({"state": "listening",
               "channels": [{"dial_hz": 7_101_000, "modem": "tcp", "up": true}]})
    );
    // to the minute, and the report reached the post office: `seen` (RP-5 §4.4)
    let reported = entry["reported"].as_u64().expect("reported");
    assert_eq!(reported % 60, 0);
    assert!(entry["seen"].as_u64().expect("seen") >= reported);

    // the operator turns it off: the report is withdrawn
    let mut settings = station::Settings::load(&gw).expect("settings");
    settings.report_status = false;
    settings.save(&gw).expect("saved");
    let gone = |l: &serde_json::Value| l["status"] == json!([]);
    let list = status_until(&running, 30, gone);
    assert!(gone(&list), "{list}");
}
