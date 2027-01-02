// SPDX-License-Identifier: MIT OR Apache-2.0
//! The radio link between two post offices (RP-5 §7.10, RP-7 §4.5): two stations, each a post
//! office and its gateway in one process (design 10), with no Internet. Each knows the other by
//! the fingerprint its operator typed (RP-1 §7.6). Station A's gateway calls station B's in B's
//! window; one session carries the mail both ways, each message filed in the other post office.
//!
//! Run as the test binary's child under `unshare -rn` when the system allows it: a network
//! namespace of its own, with only the loopback interface up. When it does not (a CI runner that
//! refuses user namespaces), the test runs as it is and says so; the stations still reach no
//! address but the loopback's, since each one's resolver is an address that does not answer.

mod common;

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use radiopost::credential::PostOfficeKey;
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::home::{self, Made, Making};
use radiopost_gateway::panel::Panel;
use radiopost_gateway::runner::Runner;
use radiopost_gateway::station::Settings;
use rpmi::channel::{Channel, StationConfig};
use rpmi::tcp::Server;
use rpmi::wire::Caps;
use serde_json::{Value, json};

use common::{draft, scratch};

const A: &str = "field.n0call.org";
const B: &str = "camp.n1call.org";
const GATEWAY_A: &str = "N0CALL-10";
const GATEWAY_B: &str = "N1CALL-10";

/// Set in the child that runs inside the network namespace.
const INSIDE: &str = "RADIOPOST_OFFICE_LINK_INSIDE";

/// Brings the loopback interface up in a new network namespace, then runs the command given.
const LOOPBACK_UP: &str = r#"
import fcntl, os, socket, struct, sys
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
ifr = struct.pack("16sH14s", b"lo", 0, b"")
flags = struct.unpack("16sH14s", fcntl.ioctl(s, 0x8913, ifr))[1]
fcntl.ioctl(s, 0x8914, struct.pack("16sH14s", b"lo", flags | 1, b""))
os.execvp(sys.argv[1], sys.argv[1:])
"#;

/// Runs `test` in a network namespace with the network off, as a child of this test binary.
/// Returns false when the system has no such namespace to give: the caller runs it in place.
fn in_a_namespace(test: &str) -> bool {
    if std::env::var_os(INSIDE).is_some() {
        return false;
    }
    let me = std::env::current_exe().expect("the test binary");
    let probe = std::process::Command::new("unshare")
        .args(["-rn", "python3", "-c", LOOPBACK_UP, "true"])
        .output();
    if !probe.is_ok_and(|o| o.status.success()) {
        println!("unshare -rn is refused here: {test} runs with the network as it is");
        return false;
    }
    let status = std::process::Command::new("unshare")
        .args(["-rn", "python3", "-c", LOOPBACK_UP])
        .arg(&me)
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(INSIDE, "1")
        .status()
        .expect("the child");
    assert!(status.success(), "{test} failed with the network off");
    true
}

/// A simulated channel of four stations: each post office's gateway and one user of each.
fn channel() -> (Server, [SocketAddr; 4]) {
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
        call_s: false,
        tone: false,
        heard: false,
        beacon: false,
        position: false,
        arriving: false,
        via: 0,
        scan_bandwidths: false,
        check: false,
    };
    let mut ch = Channel::new();
    let ids: Vec<usize> = ["N0CALL-10", "N1CALL-10", "WD5EMA", "KG9NI"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            ch.add_station(StationConfig {
                name: (*name).into(),
                modem: "the loopback adapter".into(),
                caps: caps.clone(),
                prefix: ["a", "b", "u", "v"][i].into(),
                frame_bytes: 128,
                dial_hz: None,
            })
        })
        .collect();
    let server = Server::new(ch, Duration::from_secs(10));
    let at = |i: usize| server.listen(ids[i], "127.0.0.1:0").expect("a port");
    let ports = [at(0), at(1), at(2), at(3)];
    (server, ports)
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

/// A station for `domain` in `dir`, answering as `callsign` on `modem`, its resolver an address
/// that does not answer.
fn station(dir: &Path, domain: &str, callsign: &str, name: &str, modem: SocketAddr) -> Made {
    let operator = callsign.split('-').next().unwrap_or(callsign).to_owned();
    let made = home::make(
        dir,
        &Making {
            domain: domain.into(),
            station_name: name.into(),
            operator: operator.clone(),
            operator_address: format!("{}@{domain}", operator.to_lowercase()),
            operator_name: "Station Operator".into(),
            callsign: callsign.into(),
            country: "US".into(),
            grid: "EM73".into(),
            modem: modem.to_string(),
            operator_checks_rules: true,
            api_port: free_port(),
        },
    )
    .expect("a station");
    let mut s = Settings::load(dir).expect("settings");
    s.resolver = "http://127.0.0.1:9/resolve".into();
    s.save(dir).expect("saved");
    made
}

fn running(dir: &Path) -> (Arc<Runner>, SocketAddr) {
    let runner = Arc::new(Runner::new(dir));
    runner.start().expect("answering");
    let panel = Panel::new(runner.clone(), None)
        .start("127.0.0.1:0")
        .expect("a panel");
    let until = Instant::now() + Duration::from_secs(20);
    while runner.monitor().status().state != "listening" {
        assert!(Instant::now() < until, "never listening");
        thread::sleep(Duration::from_millis(50));
    }
    (runner, panel)
}

fn panel_post(at: SocketAddr, path: &str, body: &Value) -> Value {
    use std::io::Read as _;
    let mut s = TcpStream::connect(at).expect("the panel");
    let body = body.to_string();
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
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    text.split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b).ok())
        .unwrap_or_default()
}

/// A user enrolled at the station in `dir` with a code from its Users tab, trusting the key its
/// card names.
fn user(home_dir: &Path, dir: &Path, panel: SocketAddr, address: &str, call: &str) -> Store {
    let card = panel_post(
        panel,
        "/api/users/code",
        &json!({"address": address, "operator": call}),
    );
    let mut store = Store::open(home_dir).expect("a home");
    let domain = address.split('@').nth(1).expect("a domain");
    store
        .add_trust(
            domain,
            &PostOfficeKey {
                public: office_key(dir),
                not_before: 0,
                not_after: u64::MAX,
            },
        )
        .expect("trusted");
    radiopost_client::online::enroll(
        &mut store,
        card["base_url"].as_str(),
        address,
        call,
        card["code"].as_str().expect("a code"),
    )
    .expect("enrolled");
    store
}

fn office_key(dir: &Path) -> [u8; 32] {
    home::running(dir)
        .expect("running")
        .office()
        .config
        .key
        .verifying_key()
        .to_bytes()
}

/// Mail queued `ago` seconds earlier: past decision D4's fifteen minutes, it goes by radio.
fn queued_long_ago(dir: &Path, id: &str) {
    let po = home::running(dir).expect("running");
    let mut office = po.office();
    for item in office.state.outgoing.iter_mut().filter(|o| o.id == id) {
        item.queued = item.queued.saturating_sub(1_000);
    }
}

/// The radio link from the station in `dir` to `domain`, through `partner`, listening in
/// `window`.
fn link(dir: &Path, domain: &str, gateway: &str, partner: &str, window: (u64, u64, u64)) {
    let po = home::running(dir).expect("running");
    let (every_s, at_s, length_s) = window;
    let said = po
        .office()
        .set_radio_link(&json!({"domain": domain, "partner": partner,
        "gateway": gateway, "dial_hz": 7_101_000, "every_s": every_s, "at_s": at_s,
        "length_s": length_s}));
    assert!(said.is_ok(), "{said:?}");
}

/// How many times `address`'s mailbox at the station in `dir` holds message `id`.
fn filed(dir: &Path, address: &str, id: &str) -> usize {
    let po = home::running(dir).expect("running");
    let office = po.office();
    office
        .state
        .mailboxes
        .get(address)
        .map_or(0, |b| b.iter().filter(|w| w.id == id).count())
}

fn wait_for(what: &str, seconds: u64, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while !done() {
        assert!(Instant::now() < until, "never: {what}");
        thread::sleep(Duration::from_millis(200));
    }
}

/// The two stations, each knowing the other by the fingerprint on its card, a user enrolled at
/// each, and one message each way queued in Mail out past fifteen minutes.
struct Two {
    dir: std::path::PathBuf,
    a: std::path::PathBuf,
    b: std::path::PathBuf,
    runner_a: Arc<Runner>,
    runner_b: Arc<Runner>,
    ruth: Store,
    lena: Store,
    at_ruth: SocketAddr,
    at_lena: SocketAddr,
    to_b: radiopost::message::Message,
    to_a: radiopost::message::Message,
}

fn two(name: &str, modem_b: impl FnOnce(SocketAddr) -> SocketAddr) -> (Server, Two) {
    let dir = scratch(name);
    let (server, [gw_a, gw_b, at_ruth, at_lena]) = channel();
    let (a, b) = (dir.join("a"), dir.join("b"));
    let made_a = station(&a, A, GATEWAY_A, "station-a", gw_a);
    let made_b = station(&b, B, GATEWAY_B, "station-b", modem_b(gw_b));
    let (runner_a, panel_a) = running(&a);
    let (runner_b, panel_b) = running(&b);
    let po_a = home::running(&a).expect("running");
    let po_b = home::running(&b).expect("running");
    po_a.know_by_fingerprint(B, std::slice::from_ref(&made_b.fingerprint))
        .expect("A knows B by fingerprint");
    po_b.know_by_fingerprint(A, std::slice::from_ref(&made_a.fingerprint))
        .expect("B knows A by fingerprint");

    let mut ruth = user(
        &dir.join("ruth"),
        &a,
        panel_a,
        "ruth@field.n0call.org",
        "WD5EMA",
    );
    let mut lena = user(
        &dir.join("lena"),
        &b,
        panel_b,
        "lena@camp.n1call.org",
        "KG9NI",
    );
    let to_b = draft(
        "ruth@field.n0call.org",
        "lena@camp.n1call.org",
        "Road to the camp",
        "The bridge on the county road is open again.\n",
    );
    let to_a = draft(
        "lena@camp.n1call.org",
        "ruth@field.n0call.org",
        "Water at the camp",
        "The camp has drinking water for forty.\n",
    );
    ruth.queue(&to_b).expect("queued");
    lena.queue(&to_a).expect("queued");
    for (store, at, gateway, id) in [
        (&mut ruth, at_ruth, GATEWAY_A, to_b.content_id()),
        (&mut lena, at_lena, GATEWAY_B, to_a.content_id()),
    ] {
        let report = session::call(
            store,
            gateway,
            Kind::Gateway,
            &Options::new(&at.to_string()),
            &mut |_| {},
        )
        .expect("a call");
        assert_eq!(report.failed, None);
        assert_eq!(report.delivered, [id]);
    }
    queued_long_ago(&a, &to_b.content_id().text());
    queued_long_ago(&b, &to_a.content_id().text());
    (
        server,
        Two {
            dir,
            a,
            b,
            runner_a,
            runner_b,
            ruth,
            lena,
            at_ruth,
            at_lena,
            to_b,
            to_a,
        },
    )
}

/// B listens at a time that is not now, so it never calls; A's window for B is always open.
fn links(t: &Two) {
    let now = radiopost_gateway::station::now();
    link(
        &t.b,
        A,
        GATEWAY_B,
        GATEWAY_A,
        (86_400, (now + 43_200) % 86_400, 60),
    );
    // Open all day, one window: a call that went through is not made again today, so a
    // second session can only be a call the cut one left owed.
    link(&t.a, B, GATEWAY_A, GATEWAY_B, (86_400, 0, 86_400));
}

/// Each message filed once in the other post office and out of its own Mail out.
fn passed_both_ways(t: &Two, seconds: u64) {
    let (to_b, to_a) = (t.to_b.content_id().text(), t.to_a.content_id().text());
    wait_for("both messages filed", seconds, || {
        filed(&t.b, "lena@camp.n1call.org", &to_b) > 0
            && filed(&t.a, "ruth@field.n0call.org", &to_a) > 0
    });
    let out = |dir: &Path, id: &str| {
        home::running(dir)
            .expect("running")
            .office()
            .state
            .outgoing
            .iter()
            .any(|o| o.id == id)
    };
    wait_for("both out of Mail out", seconds, || {
        !out(&t.a, &to_b) && !out(&t.b, &to_a)
    });
    assert_eq!(filed(&t.b, "lena@camp.n1call.org", &to_b), 1);
    assert_eq!(filed(&t.a, "ruth@field.n0call.org", &to_a), 1);
}

/// Each user's own gateway hands them the message from the other post office.
fn picked_up(t: &mut Two) {
    for (store, at, gateway, id) in [
        (&mut t.lena, t.at_lena, GATEWAY_B, t.to_b.content_id()),
        (&mut t.ruth, t.at_ruth, GATEWAY_A, t.to_a.content_id()),
    ] {
        let report = session::call(
            store,
            gateway,
            Kind::Gateway,
            &Options::new(&at.to_string()),
            &mut |_| {},
        )
        .expect("a call");
        assert_eq!(report.failed, None);
        assert_eq!(report.received, [id]);
    }
}

/// L1 and L3: mail goes both ways in one session, and with the Internet back the same message
/// handed in by the other road, `POST /relayed` signed by A's key, is filed once.
#[test]
fn l1_l3_two_cut_off_stations_pass_mail_both_ways_and_file_it_once() {
    if in_a_namespace("l1_l3_two_cut_off_stations_pass_mail_both_ways_and_file_it_once") {
        return;
    }
    let (_server, mut t) = two("office-link-l1", |at| at);
    links(&t);
    // the relay item A's post office placed, with the sender's proof, for the other road
    let relay = {
        let mut found = None;
        wait_for("A's relay item", 30, || {
            let po = home::running(&t.a).expect("running");
            let office = po.office();
            found = office
                .state
                .copies
                .get(GATEWAY_A)
                .into_iter()
                .flatten()
                .find(|i| i["kind"] == "relay")
                .cloned();
            found.is_some()
                || office
                    .state
                    .relayed
                    .iter()
                    .any(|r| r.id == t.to_b.content_id().text())
        });
        found
    };
    passed_both_ways(&t, 120);
    let log = t.runner_a.monitor().log_since(0);
    assert!(
        log.0
            .iter()
            .any(|(_, l)| l.contains("link with camp.n1call.org through N1CALL-10: 1 message")),
        "{log:?}"
    );
    picked_up(&mut t);

    // the other road: A's post office hands the same message to B's over HTTPS (RP-5 §5.10)
    if let Some(relay) = relay {
        let body = json!({"messages": [{"air": relay["air"], "proof": relay["proof"]}]});
        let raw = body.to_string();
        let key = home::running(&t.a)
            .expect("running")
            .office()
            .config
            .key
            .clone();
        let payload = json!({"sha256": radiopost::cbor::hex(&radiopost::crypto::sha256(raw.as_bytes())),
                             "time": radiopost_gateway::station::now()});
        let jws = radiopost::jws::sign(payload.to_string().as_bytes(), &key);
        let answer = home::running(&t.b)
            .expect("running")
            .office()
            .relayed_signed(radiopost_gateway::station::now(), &jws, raw.as_bytes());
        let said = answer.body.clone().unwrap_or_default();
        assert_eq!(said["results"][0]["status"], "duplicate", "{said}");
    } else {
        panic!("A's relay item went before the test saw it");
    }
    assert_eq!(
        filed(&t.b, "lena@camp.n1call.org", &t.to_b.content_id().text()),
        1
    );
    t.runner_a.stop();
    t.runner_b.stop();
    let _ = std::fs::remove_dir_all(&t.dir);
}

/// Passes station B's modem connection through, and the first time B sends its second
/// transmission of a session (its answer to A's mail), drops it and the connection: B stops as
/// a program that restarts does, in the middle of the session.
fn cutting_proxy(modem: SocketAddr, armed: Arc<AtomicBool>, cut: Arc<AtomicBool>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("an address");
    thread::spawn(move || {
        for host in listener.incoming().flatten() {
            let Ok(adapter) = TcpStream::connect(modem) else {
                continue;
            };
            let (cut, armed) = (cut.clone(), armed.clone());
            let sends = Arc::new(AtomicU32::new(0));
            let (h2, a2) = (
                host.try_clone().expect("a clone"),
                adapter.try_clone().expect("a clone"),
            );
            let closers = Arc::new(Mutex::new((
                host.try_clone().expect("a clone"),
                adapter.try_clone().expect("a clone"),
            )));
            let c2 = closers.clone();
            // the adapter's lines go to the host as they are
            thread::spawn(move || {
                let _ = std::io::copy(&mut &a2, &mut &h2);
                let pair = c2.lock().expect("lock");
                let _ = pair.0.shutdown(std::net::Shutdown::Both);
            });
            thread::spawn(move || {
                let mut adapter = adapter;
                for line in BufReader::new(host).lines() {
                    let Ok(line) = line else { break };
                    // counted only once the link is set: the users' own calls go through
                    let send = line.contains(r#""op":"send""#) && armed.load(Ordering::SeqCst);
                    if send
                        && sends.fetch_add(1, Ordering::SeqCst) + 1 == 2
                        && !cut.swap(true, Ordering::SeqCst)
                    {
                        break;
                    }
                    if adapter.write_all(format!("{line}\n").as_bytes()).is_err() {
                        break;
                    }
                }
                let pair = closers.lock().expect("lock");
                let _ = pair.0.shutdown(std::net::Shutdown::Both);
                let _ = pair.1.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    at
}

/// L2: station B stops in the middle of the session, after A's mail reached it and before its
/// answer went; it starts again, and A's next try in the window finishes the work. Nothing is
/// filed twice and nothing is left in Mail out.
#[test]
fn l2_a_station_restarted_in_the_middle_of_the_session_finishes_the_next_time() {
    if in_a_namespace("l2_a_station_restarted_in_the_middle_of_the_session_finishes_the_next_time")
    {
        return;
    }
    let (armed, cut) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let (arming, cutting) = (armed.clone(), cut.clone());
    let (_server, mut t) = two("office-link-l2", move |at| {
        cutting_proxy(at, arming, cutting)
    });
    armed.store(true, Ordering::SeqCst);
    links(&t);
    wait_for("B cut in the middle of the session", 60, || {
        cut.load(Ordering::SeqCst)
    });
    // the program stops and starts again, as after a crash
    t.runner_b.stop();
    t.runner_b = running(&t.b).0;
    // A's next try comes a minute after the first (three tries a window, a minute apart)
    passed_both_ways(&t, 150);
    let log: Vec<String> = t
        .runner_a
        .monitor()
        .log_since(0)
        .0
        .into_iter()
        .map(|(_, l)| l)
        .collect();
    let cut_short = log
        .iter()
        .position(|l| l.starts_with("link with camp.n1call.org") && l.ends_with("cut short"));
    let finished = log
        .iter()
        .rposition(|l| l.starts_with("link with camp.n1call.org through N1CALL-10: 1 message"));
    assert!(
        cut_short.zip(finished).is_some_and(|(c, f)| c < f),
        "a session cut short, then one that finished: {log:?}"
    );
    picked_up(&mut t);
    t.runner_a.stop();
    t.runner_b.stop();
    let _ = std::fs::remove_dir_all(&t.dir);
}
