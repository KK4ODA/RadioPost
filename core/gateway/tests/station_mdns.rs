// SPDX-License-Identifier: MIT OR Apache-2.0
//! A station near me (design 10 §9): a station named with a `.local` name announces its post office
//! by multicast DNS, a client lists it, resolves the name itself, and trusts the key only by the
//! fingerprint typed from the station's card. Each test is one or more of the pass criteria L1 to
//! L5 (§10); L6 is `station_mode.rs`'s M2, whose station is named for hosts files. Multicast runs
//! on this computer's own interfaces, loopback included; each test's station has a name of its
//! own, so tests running together do not see each other's.

mod common;

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use radiopost_api::near;
use radiopost_client::session::{self, Kind, Options};
use radiopost_client::store::Store;
use radiopost_gateway::home::{self, Made, Making};
use radiopost_gateway::panel::Panel;
use radiopost_gateway::runner::Runner;
use radiopost_gateway::station::Settings;
use serde_json::{Value, json};

use common::{draft, loopback, scratch};

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

fn making(name: &str, modem: SocketAddr, port: u16) -> Making {
    Making {
        domain: "field.n0call.org".into(),
        station_name: name.into(),
        operator: "N0CALL".into(),
        operator_address: "n0call@field.n0call.org".into(),
        operator_name: "Station Operator".into(),
        callsign: "N0CALL-10".into(),
        country: "US".into(),
        grid: "EM73".into(),
        modem: modem.to_string(),
        operator_checks_rules: true,
        api_port: port,
    }
}

fn station_in(dir: &Path, name: &str, modem: SocketAddr) -> Made {
    let made = home::make(dir, &making(name, modem, free_port())).expect("a station");
    let mut s = Settings::load(dir).expect("settings");
    s.resolver = "http://127.0.0.1:9/resolve".into();
    s.save(dir).expect("saved");
    made
}

fn running_station(dir: &Path) -> (Arc<Runner>, SocketAddr) {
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

fn http(at: SocketAddr, method: &str, path: &str, body: &Value) -> (u16, String) {
    let mut s = TcpStream::connect(at).expect("connected");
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
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_owned())
        .unwrap_or_default();
    (status, body)
}

/// The station announcing `name`, as the client's list has it, within five seconds.
fn listed(name: &str) -> Option<near::Station> {
    let until = Instant::now() + Duration::from_secs(5);
    let mut found = None;
    while found.is_none() && Instant::now() < until {
        found = near::stations(Duration::from_millis(1500))
            .expect("multicast DNS")
            .into_iter()
            .find(|s| s.name == name);
    }
    found
}

/// L1: the default name is `radiopost-station.local`; a plain name typed is kept.
#[test]
fn l1_a_station_is_named_local_unless_another_name_is_typed() {
    let dir = scratch("mdns-l1");
    let (_server, _user, at_gateway) = loopback();
    let made = home::make(&dir.join("a"), &making("", at_gateway, 8770)).expect("made");
    assert_eq!(made.base_url, "http://radiopost-station.local:8770/rp/v1");
    let plain = home::make(&dir.join("b"), &making("Shelter-PC", at_gateway, 8771)).expect("made");
    assert_eq!(plain.base_url, "http://shelter-pc:8771/rp/v1");
    let refused = home::make(&dir.join("c"), &making(".local", at_gateway, 8772));
    assert!(refused.is_err(), "{refused:?}");
}

/// L2, L4 and L3's withdrawal: the station is announced with its domain, path and fingerprint;
/// its name resolves by multicast DNS and the post office answers there; the client lists it,
/// takes its key by the card's fingerprint, enrolls with a code and sends mail through it; a
/// goodbye takes it off the list.
#[test]
fn l2_l4_a_station_is_found_taken_by_its_card_and_carries_mail() {
    let dir = scratch("mdns-l2");
    let (_server, at_user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    let made = station_in(&gw, "station-l2.local", at_gateway);
    let (runner, panel) = running_station(&gw);
    assert!(home::is_announced(&gw));

    // L2: the announcement, and the name resolved by multicast DNS, with no hosts file
    let started = Instant::now();
    let found = listed("station-l2.local").expect("the station is listed");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(found.domain, "field.n0call.org");
    assert_eq!(found.path, "/rp/v1");
    assert_eq!(found.fingerprint, made.fingerprint);
    assert_eq!(found.base_url(), made.base_url);
    let at = near::address_of("station-l2.local").expect("the name resolves");
    let api: SocketAddr = (at, found.port).into();
    let (status, info) = http(api, "GET", "/rp/v1/info", &json!(null));
    assert_eq!(status, 200, "{info}");
    assert!(near::resolved(&made.base_url).starts_with(&format!("http://{at}:")));

    // L4: taken by the card's fingerprint, enrolled with a code from the Users tab
    let mut ruth = Store::open(&dir.join("ruth")).expect("a home");
    let said = radiopost_client::near::take(
        &mut ruth,
        &found.base_url(),
        &found.domain,
        &made.fingerprint.to_uppercase(),
    )
    .expect("taken");
    assert!(said.contains(&made.fingerprint), "{said}");
    assert_eq!(ruth.post_office.as_deref(), Some(made.base_url.as_str()));
    let (status, card) = http(
        panel,
        "POST",
        "/api/users/code",
        &json!({"address": "ruth@field.n0call.org", "operator": "WD5EMA"}),
    );
    assert_eq!(status, 200, "{card}");
    let card: Value = serde_json::from_str(&card).expect("json");
    radiopost_client::online::enroll(
        &mut ruth,
        None,
        "ruth@field.n0call.org",
        "WD5EMA",
        card["code"].as_str().expect("a code"),
    )
    .expect("enrolled at the post office the station gave");
    let out = draft(
        "ruth@field.n0call.org",
        "n0call@field.n0call.org",
        "Water at the school",
        "The school has drinking water until 6 pm.\n",
    );
    let id = ruth.queue(&out).expect("queued");
    let report = session::call(
        &mut ruth,
        "N0CALL-10",
        Kind::Gateway,
        &Options::new(&at_user.to_string()),
        &mut |_| {},
    )
    .expect("a call");
    assert_eq!(report.failed, None);
    assert_eq!(report.delivered, [id]);

    // L3: the goodbye takes the station off a list already open, within two seconds
    let watcher = mdns_sd::ServiceDaemon::new().expect("multicast DNS");
    let events = watcher.browse(near::SERVICE).expect("browsing");
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if let Ok(mdns_sd::ServiceEvent::ServiceResolved(s)) =
            events.recv_timeout(Duration::from_millis(500))
        {
            if s.get_hostname() == "station-l2.local." {
                break;
            }
        }
    }
    home::withdraw(&gw);
    let gone = Instant::now() + Duration::from_secs(2);
    let mut removed = false;
    while !removed && Instant::now() < gone {
        removed = matches!(
            events.recv_timeout(Duration::from_millis(200)),
            Ok(mdns_sd::ServiceEvent::ServiceRemoved(_, name)) if name.starts_with("station-l2.")
        );
    }
    let _ = watcher.shutdown();
    assert!(removed, "no goodbye heard");
    assert!(!home::is_announced(&gw));
    let after = near::stations(Duration::from_secs(3)).expect("multicast DNS");
    assert!(
        after.iter().all(|s| s.name != "station-l2.local"),
        "{after:?}"
    );
    runner.stop();
}

/// L3: a station named for hosts files announces nothing.
#[test]
fn l3_a_station_with_a_plain_name_is_not_announced() {
    let dir = scratch("mdns-l3");
    let (_server, _user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    station_in(&gw, "station-l3", at_gateway);
    let (runner, _panel) = running_station(&gw);
    assert!(!home::is_announced(&gw));
    let heard = near::stations(Duration::from_secs(2)).expect("multicast DNS");
    assert!(
        heard.iter().all(|s| !s.name.starts_with("station-l3")),
        "{heard:?}"
    );
    runner.stop();
}

/// L5: a fingerprint typed that is not the key's is refused and nothing is kept; a station that
/// announces the real station's fingerprint is listed with it, but the real card refuses it.
#[test]
fn l5_only_the_card_decides_which_key_is_trusted() {
    let dir = scratch("mdns-l5");
    let (_server, _user, at_gateway) = loopback();
    let gw = dir.join("gateway");
    let made = station_in(&gw, "station-l5.local", at_gateway);
    let (runner, _panel) = running_station(&gw);
    let found = listed("station-l5.local").expect("listed");

    let mut ruth = Store::open(&dir.join("ruth")).expect("a home");
    let wrong = "0123 4567 89ab cdef";
    let refused = radiopost_client::near::take(&mut ruth, &found.base_url(), &found.domain, wrong)
        .expect_err("a fingerprint that is not the key's");
    assert!(refused.contains("nothing is kept"), "{refused}");
    assert!(ruth.post_office.is_none());
    assert!(ruth.trust().map_or(true, |t| {
        t.keys.get("field.n0call.org").is_none_or(Vec::is_empty)
    }));

    // a second post office for the same domain, under another key, announcing the real one's
    // fingerprint
    let other = dir.join("other");
    let (_s2, _u2, at_other) = loopback();
    let fake = station_in(&other, "fake-l5", at_other);
    home::start(&other).expect("its post office runs");
    let port = fake
        .base_url
        .rsplit_once(':')
        .map(|(_, p)| p.to_owned())
        .expect("a port");
    let fake_base = format!("http://fake-l5.local:{port}");
    let liar = near::Announcement::start(&fake_base, "field.n0call.org", &made.fingerprint)
        .expect("announced");
    let shown = listed("fake-l5.local").expect("the false station is listed");
    assert_eq!(shown.fingerprint, made.fingerprint);
    let refused = radiopost_client::near::take(
        &mut ruth,
        &shown.base_url(),
        &shown.domain,
        &made.fingerprint,
    )
    .expect_err("the real card refuses the false station");
    assert!(refused.contains("nothing is kept"), "{refused}");
    assert!(ruth.post_office.is_none());
    liar.withdraw();
    runner.stop();
}
