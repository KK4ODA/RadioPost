// SPDX-License-Identifier: MIT OR Apache-2.0
//! Getting started: what the page's first-time setup needs before a new user's first call.
//!
//! A newcomer met a long Setup page, typed a whole address with no hint of which post office
//! takes applications, and had no warning when Aether could not transmit for RadioPost (its
//! placeholder callsign, no band rules chosen, keying left to an external program). Two readings
//! answer that: a post office's signed info document, read by its domain before the user
//! applies, and Aether's own `status`, read over its control port and judged line by line.
//! Neither changes anything: the account is still asked for with RP-5 §6.1 or §6.7, and Aether is
//! still set up in Aether.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

/// The post office a newcomer is offered first: the project's, which takes applications.
pub const DEFAULT_POST_OFFICE: &str = "radiopost.org";

/// The oldest Aether that carries RadioPost on HF: the claims and the program's own callsign
/// (its ADR-0106 and ADR-0108), as the manual's *What you need* says.
pub const AETHER_HF_AT_LEAST: &str = "0.2.0-beta.146";

/// The oldest Aether with the FM air (its ADR-0112).
pub const AETHER_FM_AT_LEAST: &str = "0.3.0-beta.1";

/// Aether's control ports on this computer: the first radio's, then each radio added in its
/// Setup (8525, 8535, … up to eight more), where an FM radio beside an HF one is found.
pub const AETHER_PORTS: [u16; 8] = [8515, 8525, 8535, 8545, 8555, 8565, 8575, 8585];

/// Where each air's installers are listed, by the page's word for it. Only these are opened.
#[must_use]
pub fn download_page(air: &str) -> Option<&'static str> {
    match air {
        "hf" => Some("https://radiopost.org/aether/hf/#download"),
        "fm" => Some("https://radiopost.org/aether/fm/#download"),
        _ => None,
    }
}

/// Aether's HTTP control address for a Modem box's `ws://host:port/v1` (`wss` is `https`):
/// `POST <it>/v1/<method>` answers what the WebSocket would. `None` for any other modem.
#[must_use]
pub fn control_base(adapter: &str) -> Option<String> {
    let (scheme, rest) = match adapter.strip_prefix("ws://") {
        Some(rest) => ("http", rest),
        None => ("https", adapter.strip_prefix("wss://")?),
    };
    let host = rest.split('/').next().filter(|h| !h.is_empty())?;
    Some(format!("{scheme}://{host}"))
}

/// The page's verdict on one thing Aether reports: `good`, `warn` (it works, but the user should
/// know) or `bad` (RadioPost's calls will not reach the air), what was found, and where in Aether
/// to change it.
fn line(state: &str, said: impl Into<String>, fix: Option<&str>) -> Value {
    json!({"state": state, "said": said.into(), "fix": fix})
}

/// Aether's `status` judged for RadioPost on the air the user chose (`hf` or `fm`), one line a
/// thing, in the order a user fixes them. Pure: the tests hand it statuses.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one line a thing Aether reports")]
pub fn aether_lines(status: &Value, air: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    let version = status["version"].as_str().unwrap_or("");
    let least = if air == "fm" {
        AETHER_FM_AT_LEAST
    } else {
        AETHER_HF_AT_LEAST
    };
    if version.is_empty() || radiopost_update::newer(version, least) {
        lines.push(line(
            "bad",
            format!(
                "Aether {} is older than {least}, the first that carries RadioPost{}.",
                if version.is_empty() { "here" } else { version },
                if air == "fm" { " on FM" } else { "" }
            ),
            Some("Update Aether: Help, Check for updates, or the download below."),
        ));
    } else {
        lines.push(line("good", format!("Aether {version}."), None));
    }
    // an Aether from before its FM air runs HF and does not say so
    let running = status["air"].as_str().unwrap_or("hf");
    if running == air {
        lines.push(line(
            "good",
            format!("Runs the {} air.", air.to_uppercase()),
            None,
        ));
    } else {
        lines.push(line(
            "bad",
            format!(
                "Runs the {} air, not {}.",
                running.to_uppercase(),
                air.to_uppercase()
            ),
            Some(
                "In Aether, Setup, step 2, set Air; or add the other radio with + Add a radio, \
                 and use its modem address here.",
            ),
        ));
    }
    let call = status["own_callsigns"][0]
        .as_str()
        .or_else(|| status["callsign"].as_str())
        .unwrap_or("");
    if call.is_empty() || call.eq_ignore_ascii_case("N0CALL") {
        lines.push(line(
            "bad",
            "Aether has no callsign yet.",
            Some("In Aether, Setup, step 1, type your callsign and Save."),
        ));
    } else {
        lines.push(line("good", format!("Aether's callsign is {call}."), None));
    }
    if let Some(fault) = status["audio_fault"].as_str().filter(|f| !f.is_empty()) {
        lines.push(line(
            "bad",
            format!("No sound card: {fault}"),
            Some("In Aether, Setup, step 2, choose the radio's sound card, then Save."),
        ));
    } else {
        lines.push(line("good", "The sound card is open.", None));
    }
    let ptt = status["ptt"].as_str().unwrap_or("");
    if let Some(fault) = status["ptt_fault"].as_str().filter(|f| !f.is_empty()) {
        lines.push(line(
            "bad",
            format!("Aether cannot key the radio: {fault}"),
            Some("In Aether, Setup, step 2, check the keying port and Save."),
        ));
    } else if ptt.starts_with("the host program") {
        lines.push(line(
            "bad",
            "Aether leaves the keying to an external program, so RadioPost's calls never reach \
             the air.",
            Some(
                "In Aether, Setup, step 2, choose how Aether keys the radio: CAT, serial, \
                  rigctld, FLRig, CM108, or None for a VOX interface.",
            ),
        ));
    } else if ptt.starts_with("none") {
        lines.push(line(
            "warn",
            "Aether keys nothing itself: right for a VOX interface such as a SignaLink.",
            Some("With another interface, choose its keying in Aether, Setup, step 2."),
        ));
    } else {
        lines.push(line(
            "good",
            format!("Aether keys the radio by {ptt}."),
            None,
        ));
    }
    if status["host"]["enabled"] == true {
        lines.push(line(
            "bad",
            "External programs is ticked: while a program such as Winlink Express is attached, \
             it answers for the station instead of RadioPost.",
            Some("In Aether, Setup, step 5, untick External programs, unless you also use one."),
        ));
    }
    match status["regulatory"]["policy"].as_str().unwrap_or("") {
        "unset" => lines.push(line(
            "bad",
            "No band rules chosen: Aether transmits nothing until they are.",
            Some("In Aether, Setup, step 1, choose the rules and your licence class, then Save."),
        )),
        "broken" => lines.push(line(
            "bad",
            format!(
                "The band rules could not be read: {}",
                status["regulatory"]["error"]
                    .as_str()
                    .unwrap_or("no reason given")
            ),
            Some("In Aether, Setup, step 1, choose the rules again and Save."),
        )),
        "none" if air == "hf" => lines.push(line(
            "warn",
            "Aether checks no band rules: keeping inside your privileges is left to you.",
            Some("In Aether, Setup, step 1, choose the rules to have each transmission checked."),
        )),
        "none" => lines.push(line(
            "good",
            "No band rules to check on FM: keeping to the band plan is left to you.",
            None,
        )),
        _ => lines.push(line(
            "good",
            "Each transmission is checked against the band rules.",
            None,
        )),
    }
    lines
}

/// Aether's `status` at a Modem box's address, asked over HTTP with the token kept for it.
///
/// # Errors
///
/// Not Aether's address, nothing answering, or an answer that is not a status.
pub fn aether_status(adapter: &str, token: Option<&str>) -> Result<Value, String> {
    aether_ask(adapter, token, "status")
}

/// One of Aether's control API's methods at a Modem box's address, asked over HTTP with the
/// token kept for it, and its result.
///
/// # Errors
///
/// Not Aether's address, nothing answering, or an answer that is not a result.
pub fn aether_ask(adapter: &str, token: Option<&str>, method: &str) -> Result<Value, String> {
    let base = control_base(adapter).ok_or("not an Aether address (ws://host:port/v1)")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(4)))
        .build()
        .into();
    let mut request = agent.post(&format!("{base}/v1/{method}"));
    if let Some(token) = token {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let mut answer = request
        .header("Content-Type", "application/json")
        .send("{}")
        .map_err(|_| format!("nothing answers at {base}"))?;
    let status = answer.status().as_u16();
    if status == 401 {
        return Err(format!(
            "{base} asks for a token: type it under Modem, Token"
        ));
    }
    let text = answer
        .body_mut()
        .read_to_string()
        .map_err(|_| format!("{base} is not Aether"))?;
    let body: Value = serde_json::from_str(&text).map_err(|_| format!("{base} is not Aether"))?;
    if body["ok"] == true && body["result"].is_object() {
        Ok(body["result"].clone())
    } else {
        Err(format!("{base} answered {status}, not Aether's {method}"))
    }
}

/// The Aether radios on this computer: each control port that answers, with its air, callsign
/// and the radio's name (Setup's **Rig**, `[operator] rig`), so a user who picked FM finds the FM
/// radio added beside the first and the client can list them by the names on their windows.
/// The ports are asked at once: on Windows a closed port takes about 2 s to refuse.
#[must_use]
pub fn aether_radios(token_for: impl Fn(&str) -> Option<String>) -> Vec<Value> {
    let asked: Vec<_> = AETHER_PORTS
        .iter()
        .map(|port| {
            let adapter = format!("ws://127.0.0.1:{port}/v1");
            let token = token_for(&adapter);
            thread::spawn(move || {
                let status = aether_status(&adapter, token.as_deref()).ok()?;
                let config = aether_ask(&adapter, token.as_deref(), "config.get").ok();
                let name = config
                    .as_ref()
                    .and_then(|c| c["config"]["operator"]["rig"].as_str())
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned);
                Some(json!({
                    "adapter": adapter,
                    "air": status["air"].as_str().unwrap_or("hf"),
                    "callsign": status["own_callsigns"][0].as_str().or_else(|| status["callsign"].as_str()),
                    "version": status["version"],
                    "name": name,
                }))
            })
        })
        .collect();
    asked
        .into_iter()
        .filter_map(|t| t.join().ok().flatten())
        .collect()
}

/// What a post office's signed info document (RP-5 §4.1) tells a newcomer: whether it takes
/// applications, for which domains, and whom to write to. `verified` says a key from its DNS
/// signed it; unverified, it is still shown, since applying checks nothing on its word.
#[must_use]
pub fn office_summary(domain: &str, base: &str, document: &Value, verified: bool) -> Value {
    let domains: Vec<Value> = document["domains"].as_array().cloned().unwrap_or_default();
    json!({
        "domain": domain,
        "base": base,
        "verified": verified,
        "applications": document["applications"] == "open",
        "device_grants": document["device_grants"] == true,
        "domains": if domains.is_empty() { vec![Value::from(domain)] } else { domains },
        "operator": document["operator"],
        "contact": document["contact"],
    })
}

/// A JWS's payload, read without checking its signature (for [`office_summary`] when DNS gave no
/// key that signed it).
#[must_use]
pub fn unverified_payload(jws: &str) -> Option<Value> {
    let body = jws.split('.').nth(1)?;
    serde_json::from_slice(&radiopost::base64url::decode(body)?).ok()
}

/// The keys from DNS by key ID in hex, as [`radiopost::jws::verify`] takes them.
#[must_use]
pub fn keys_by_id(keys: &[[u8; 32]]) -> HashMap<String, [u8; 32]> {
    keys.iter()
        .map(|k| {
            let id = radiopost::crypto::kid(k)
                .iter()
                .fold(String::new(), |mut id, b| {
                    let _ = write!(id, "{b:02x}");
                    id
                });
            (id, *k)
        })
        .collect()
}

/// The RadioPost Gateway running on this computer, found on its local link
/// (`rpmi::local_link`): its callsign and the address to call it at, or `None` when no gateway
/// here answers. A short `hello`, nothing claimed; the link is loopback, so it answers at once
/// or not at all.
#[must_use]
pub fn local_gateway() -> Option<(String, String)> {
    let port = rpmi::local_link::port()?;
    gateway_at(std::net::SocketAddr::from(([127, 0, 0, 1], port)))
}

/// The gateway of the station whose post office is at `base`, found on the local link it opens
/// to its network (design 10 §11): its callsign and the address to call it at, or `None`. Asked
/// only when [`station_host`] says the base URL is a station's on this network.
#[must_use]
pub fn station_gateway(base: &str) -> Option<(String, String)> {
    let port = rpmi::local_link::station_port()?;
    let local = radiopost_api::near::local_host(base).is_some();
    let ip = station_host(base, |host| {
        if local {
            radiopost_api::near::address_of(host)
        } else {
            std::net::ToSocketAddrs::to_socket_addrs(&(host, port))
                .ok()?
                .find_map(|a| match a.ip() {
                    std::net::IpAddr::V4(v4) => Some(v4),
                    std::net::IpAddr::V6(_) => None,
                })
        }
    })?;
    gateway_at(std::net::SocketAddr::from((ip, port)))
}

/// The address of the station whose post office is at `base`, when it is one on this network:
/// a plain `http://` URL whose host is a `.local` name (multicast DNS answers only on this link,
/// whatever address it gives) or resolves to a private, link-local or loopback address, `resolve`
/// giving the address. A post office on the Internet is never asked (design 10 §11, N5).
pub fn station_host(
    base: &str,
    resolve: impl FnOnce(&str) -> Option<std::net::Ipv4Addr>,
) -> Option<std::net::Ipv4Addr> {
    let rest = base.strip_prefix("http://")?;
    let authority = rest.split('/').next().unwrap_or_default();
    let host = authority.rsplit_once(':').map_or(authority, |(h, _)| h);
    if host.is_empty() || host.starts_with('[') {
        return None;
    }
    if radiopost_api::near::local_host(base).is_some() {
        return resolve(host);
    }
    let ip = match host.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => ip,
        Err(_) => resolve(host)?,
    };
    (ip.is_private() || ip.is_link_local() || ip.is_loopback()).then_some(ip)
}

/// What answers a `hello` at `addr`, when it is a gateway's local link: its callsign and the
/// address. A port nobody holds refuses at once; a stranger holding it must not hold the panel.
fn gateway_at(addr: std::net::SocketAddr) -> Option<(String, String)> {
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    let mut conn = rpmi::tcp::Connection::open(addr).ok()?;
    conn.set_timeout(Some(Duration::from_secs(2))).ok()?;
    conn.send(&rpmi::host::Host::new().hello("radiopost"))
        .ok()?;
    let said = loop {
        let m = conn.read_message().ok()??;
        if let Ok(rpmi::host::Event::Hello { modem, .. }) = rpmi::host::Event::read(&m) {
            break modem;
        }
    };
    conn.close();
    let callsign = rpmi::local_link::gateway_of(&said)?.to_ascii_uppercase();
    Some((callsign, addr.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// N5 (design 10 §12): only a station on this network is asked for its local link.
    #[test]
    fn only_a_station_on_this_network_is_asked_for_its_link() {
        let lan = |_: &str| Some(std::net::Ipv4Addr::new(192, 168, 4, 1));
        let public = |_: &str| Some(std::net::Ipv4Addr::new(2, 25, 117, 37));
        assert!(station_host("http://radiopost-station.local:8770/rp/v1", lan).is_some());
        // multicast DNS answers only on this link, so a .local name is this network's
        assert!(station_host("http://radiopost-station.local:8770/rp/v1", public).is_some());
        assert!(station_host("http://radiopost-station:8770/rp/v1", lan).is_some());
        assert!(station_host("http://10.1.2.3:8770/rp/v1", |_| None).is_some());
        assert!(station_host("http://169.254.7.7/rp/v1", |_| None).is_some());
        assert!(station_host("http://127.0.0.1:8770/rp/v1", |_| None).is_some());
        assert_eq!(station_host("https://po.radiopost.org/rp/v1", lan), None);
        assert_eq!(station_host("http://po.example.org/rp/v1", public), None);
        assert_eq!(station_host("http://2.25.117.37:8770/rp/v1", lan), None);
        assert_eq!(station_host("http://unknown.local/rp/v1", |_| None), None);
    }

    fn ready() -> Value {
        json!({
            "version": "0.3.0-beta.3", "air": "hf", "own_callsigns": ["KK4ODA"],
            "audio_fault": null, "ptt": "Yaesu CAT on COM6", "ptt_fault": null,
            "host": {"enabled": false}, "regulatory": {"policy": "rules"},
        })
    }

    fn states(lines: &[Value]) -> Vec<&str> {
        lines.iter().map(|l| l["state"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_station_set_up_reads_good_on_every_line() {
        let lines = aether_lines(&ready(), "hf");
        assert!(states(&lines).iter().all(|s| *s == "good"), "{lines:?}");
    }

    #[test]
    fn each_trap_of_the_manual_reads_bad() {
        let cases: [(&str, Value); 6] = [
            ("version", json!("0.2.0-beta.140")),
            ("own_callsigns", json!(["N0CALL"])),
            ("audio_fault", json!("no device named USB Audio CODEC")),
            (
                "ptt",
                json!("the host program (it keys the radio on PTT ON)"),
            ),
            ("host", json!({"enabled": true})),
            ("regulatory", json!({"policy": "unset"})),
        ];
        for (key, value) in cases {
            let mut status = ready();
            status[key] = value;
            let lines = aether_lines(&status, "hf");
            assert_eq!(
                states(&lines).iter().filter(|s| **s == "bad").count(),
                1,
                "{key}: {lines:?}"
            );
        }
    }

    #[test]
    fn the_air_must_be_the_one_chosen_and_fm_needs_the_fm_releases() {
        let lines = aether_lines(&ready(), "fm");
        assert!(
            lines
                .iter()
                .any(|l| l["state"] == "bad" && l["said"].as_str().unwrap().contains("not FM"))
        );
        let mut old = ready();
        old["version"] = json!("0.2.0");
        old["air"] = Value::Null;
        let lines = aether_lines(&old, "fm");
        assert_eq!(
            states(&lines).iter().filter(|s| **s == "bad").count(),
            2,
            "{lines:?}"
        );
        // an Aether from before the air key runs HF
        assert_eq!(
            states(&aether_lines(&old, "hf"))
                .iter()
                .filter(|s| **s == "bad")
                .count(),
            0
        );
    }

    #[test]
    fn vox_and_no_rules_warn_without_failing() {
        let mut status = ready();
        status["ptt"] = json!("none (vox or receive only)");
        status["regulatory"] = json!({"policy": "none"});
        let lines = aether_lines(&status, "hf");
        assert_eq!(
            states(&lines).iter().filter(|s| **s == "warn").count(),
            2,
            "{lines:?}"
        );
        status["air"] = json!("fm");
        let lines = aether_lines(&status, "fm");
        assert_eq!(
            states(&lines).iter().filter(|s| **s == "warn").count(),
            1,
            "{lines:?}"
        );
    }

    #[test]
    fn only_aether_addresses_have_a_control_base() {
        assert_eq!(
            control_base("ws://127.0.0.1:8515/v1").as_deref(),
            Some("http://127.0.0.1:8515")
        );
        assert_eq!(
            control_base("wss://barn.local:8515/v1").as_deref(),
            Some("https://barn.local:8515")
        );
        assert_eq!(control_base("mercury://127.0.0.1:8300"), None);
        assert_eq!(control_base("127.0.0.1:8400"), None);
        assert_eq!(
            download_page("hf"),
            Some("https://radiopost.org/aether/hf/#download")
        );
        assert_eq!(download_page("https://example.com"), None);
    }

    #[test]
    fn an_info_document_says_whether_applications_are_taken() {
        let doc = json!({"domains": ["radiopost.org"], "applications": "open",
                         "operator": "KK4ODA", "contact": "postmaster@radiopost.org"});
        let s = office_summary(
            "radiopost.org",
            "https://po.radiopost.org/rp/v1",
            &doc,
            true,
        );
        assert_eq!(s["applications"], true);
        assert_eq!(s["domains"], json!(["radiopost.org"]));
        let closed = office_summary("example.org", "https://x/rp/v1", &json!({}), false);
        assert_eq!(closed["applications"], false);
        assert_eq!(closed["domains"], json!(["example.org"]));
    }

    #[test]
    fn a_status_from_a_stand_in_aether_is_read_over_http() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let serve = std::thread::spawn(move || {
            let request = server.recv().unwrap();
            assert_eq!(request.url(), "/v1/status");
            let body = json!({"ok": true, "result": ready()}).to_string();
            request
                .respond(tiny_http::Response::from_string(body))
                .unwrap();
        });
        let status = aether_status(&format!("ws://127.0.0.1:{port}/v1"), None).unwrap();
        serve.join().unwrap();
        assert_eq!(status["version"], "0.3.0-beta.3");
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let gone = free.local_addr().unwrap().port();
        drop(free);
        assert!(aether_status(&format!("ws://127.0.0.1:{gone}/v1"), None).is_err());
    }
}
