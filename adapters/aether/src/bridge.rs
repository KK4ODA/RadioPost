// SPDX-License-Identifier: MIT OR Apache-2.0
//! One RPMI host on one connection to Aether's control API: RP-4 §9.1's table, with no input or
//! output of its own.
//!
//! The program gives the bridge each line the host writes ([`Bridge::from_host`]) and each
//! WebSocket message Aether sends ([`Bridge::from_aether`]), and does what it answers: lines to the
//! host, requests to Aether, or closing the host's connection.
//!
//! The host's callsigns are a claim on Aether (ADR-0106), so its calls, its answering and its
//! sessions are its own, and every `state` event says whose session it is (`owner`). An Aether
//! without claims has no `status.claims`: the host has the modem to itself, `callsigns` sets the
//! station's list, and `listen` off is refused.
//!
//! The host's `hello` names it to Aether too (`hello {app}`, Aether's ADR-0114), claiming nothing:
//! a host that holds its connection open between calls, with no callsigns, is named on Aether's
//! panel all the same.
//!
//! A host's scan is Aether's `scan.start` on this connection, so it is the host's and ends with
//! the connection (Aether's ADR-0129): the bridge tells the host when Aether ends it for another
//! reason, and passes `connect`'s `call_s` on.
//!
//! A call in a bandwidth the station is not running moves the station there first
//! (`bandwidth.set`) and back once the call or its link has ended, or the host has left: the
//! bandwidth, like the dial, is the whole station's (RP-4 §1.1). While the host listens, the
//! station runs the widest bandwidth, which answers calls in the narrower too (`bandwidth.set`
//! with `listening`, which Aether holds below any program's own and drops with the connection).
//! `status` is the host's own with the station's dial, the bandwidths a call is answered in, and
//! the dials scanned, read from Aether's. A tuner tone is Aether's `tune`.
//!
//! The stations Aether hears are RPMI's `heard` (RP-4 §4.4): Aether's `heard` events, each its
//! entry for the station, and `stations` is its `heard.list`. A frame of another program's session
//! is that program's link, and its station is not told to this host (§1.1).

use std::collections::HashMap;

use rpmi::base64;
use rpmi::wire::{
    Caps, Message, Request, VERSION, admit, answer, answer_with, error, parse_line, speaks,
};
use serde_json::{Value, json};

/// What the bridge asks of the program that drives it.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// A line to the host.
    Host(Message),
    /// A request to Aether, one WebSocket message.
    Aether(Value),
    /// Close the host's connection.
    CloseHost,
}

/// What a request to Aether is waiting to answer.
#[derive(Debug)]
enum Waiting {
    HelloStatus {
        rid: Option<Value>,
    },
    HelloCaps {
        rid: Option<Value>,
        status: Value,
    },
    Claim {
        rid: Option<Value>,
        wanted: Vec<String>,
    },
    CallsignsSet {
        rid: Option<Value>,
        wanted: Vec<String>,
    },
    Listen {
        rid: Option<Value>,
        on: bool,
    },
    Connect {
        rid: Option<Value>,
    },
    Send {
        rid: Option<Value>,
        aether_ref: Option<String>,
    },
    Plain {
        rid: Option<Value>,
    },
    Broadcast {
        rid: Option<Value>,
        aether_ref: Option<String>,
    },
    Dial {
        rid: Option<Value>,
    },
    TuneStatus {
        rid: Option<Value>,
        hz: u64,
    },
    Tune {
        rid: Option<Value>,
    },
    /// RP-4 §4.5 `check`: Aether's `regulatory.check` for an answer at the dial and bandwidth.
    Check {
        rid: Option<Value>,
        dial_hz: u64,
        bandwidth: i64,
    },
    Scan {
        rid: Option<Value>,
    },
    ScanStop {
        rid: Option<Value>,
    },
    /// A call in another bandwidth: the station's state and bandwidth first, then the move.
    BandwidthStatus {
        rid: Option<Value>,
        hz: i64,
        params: Value,
    },
    BandwidthSet {
        rid: Option<Value>,
        params: Value,
        before: Value,
    },
    Tone {
        rid: Option<Value>,
    },
    /// RP-4 §4 `status`: the host's own, with the station's from Aether's.
    Status {
        rid: Option<Value>,
    },
    /// Aether's station changed (its `bandwidth` or `profile` event): its `status`, told to the
    /// host without an `id` when the station's members moved (RP-4 §4).
    Changed,
    /// RP-4 §4.4 `stations`: Aether's `heard.list`.
    Stations {
        rid: Option<Value>,
    },
    /// RP-4 §4.4 `beacon`: Aether's `beacon` (its ADR-0139), with the reference made for it.
    Beacon {
        rid: Option<Value>,
        aether_ref: String,
    },
    Nothing,
}

/// A call the host placed, not yet connected or failed.
#[derive(Debug)]
struct Call {
    id: Option<Value>,
    aborted: bool,
    /// The station called; whether a frame decoded from it was heard during the call, and the
    /// strongest SNR one was heard at (RP-4 §5 `failed`'s `heard` and `snr_db`).
    remote: String,
    heard: bool,
    heard_snr_db: Option<f64>,
}

/// The host's link while it is up.
#[derive(Debug)]
struct Link {
    id: String,
    remote: String,
    direction: &'static str,
    queued_told: Option<u64>,
    quality_told: Option<Message>,
}

/// One host's side of the adapter.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the host's state and the channel's, each its own flag"
)]
pub struct Bridge {
    hello: bool,
    modem_lost: bool,
    /// Why Aether could not be reached when the host connected, as its `no-modem` says it.
    unreached: Option<String>,
    shared: bool,
    app: String,
    bandwidth_hz: Option<i64>,
    /// The bandwidths Aether runs (`capabilities.bandwidths_hz`): what a call may ask for.
    bandwidths: Vec<i64>,
    /// Aether's rungs (`capabilities.modes`): each one's name, and from 0.2.0-beta.184 the width
    /// a frame of it takes on the air, for what a heard beacon went as (RP-4 1.9.0).
    rungs: Vec<(String, Option<u64>)>,
    /// The bandwidth a host program had asked of the station (`status.bandwidth.host_hz`, null
    /// for none) before this host's call moved it: set back once the call or its link ends.
    restore_bandwidth: Option<Value>,
    /// Aether holds each connection's bandwidth request apart and takes one for listening
    /// (`status.bandwidth.listening`, from 0.2.0-beta.174): while the host listens it runs the
    /// widest bandwidth, which answers calls in the narrower too (RP-4 §1.1).
    listen_wide: bool,
    asked: u64,
    waiting: HashMap<String, Waiting>,
    callsigns: Vec<String>,
    listening: bool,
    claim: Option<u64>,
    call: Option<Call>,
    link: Option<Link>,
    links_made: u64,
    refs_made: u64,
    refs: HashMap<String, Value>,
    datagram_refs: HashMap<String, Value>,
    /// The host's beacon Aether has taken and not ended, by the reference made for it, with the
    /// host's own `ref` (null for none): one at a time (RP-4 §4.4).
    beacon_refs: HashMap<String, Value>,
    /// Aether takes a program's beacon (`capabilities.beacon.program`, its ADR-0139) and sends a
    /// position given (`capabilities.beacon.position`, ADR-0142).
    beacons: bool,
    positions: bool,
    others: bool,
    channel_busy: bool,
    session_on_air: bool,
    busy_told: bool,
    dial: bool,
    /// Aether scans (`caps.scan`) and keeps a call going as long as asked (`caps.call_s`).
    scans: bool,
    /// Each of a scan's dials may run a bandwidth of its own (`capabilities.scan_bandwidths`).
    scan_bandwidths: bool,
    /// Aether judges a dial at any bandwidth it runs (`regulatory.check`'s `bandwidth_hz`, read
    /// from 0.3.0-beta.47, which says `capabilities.scan_bandwidths`): RP-4 §4.5 `check`.
    checks: bool,
    lasts: bool,
    /// The digipeaters a call may go through (`caps.via`): one on Aether's FM air (its ADR-0152),
    /// none on HF.
    relays: u64,
    /// The host's scan as it was told it (§4.2), and Aether's `owner` for it: this connection.
    scan: Option<Vec<u64>>,
    scan_owner: Option<u64>,
    /// Scan requests not yet answered: Aether's `scan` events meanwhile are their own echo.
    scan_asking: u32,
    /// The station's members of the last `status` the host was given (§4): a change Aether
    /// reports is told again, without an `id`, only when it changes them.
    station_told: Option<Value>,
    log: Option<String>,
}

/// RP-4 §9.1: what an entry of Aether's stations heard (`heard.list`, a `heard` event's data)
/// says in RPMI's `heard` (§4.4), `op` aside. `own_link` says whether the station is the far end
/// of this host's own link: an entry heard last in a session that is not the host's has no `kind`,
/// since the session is another program's (§1.1). `None` for an entry with no callsign.
#[must_use]
pub fn sighting(entry: &Value, own_link: bool) -> Option<Message> {
    let callsign = entry["callsign"].as_str().filter(|c| !c.is_empty())?;
    let mut m = Message::new();
    m.insert("callsign".into(), callsign.into());
    let kind = match entry["activity"].as_str() {
        Some("beacon") => Some("beacon"),
        Some("calling") => Some("call"),
        Some("answering") => Some("answer"),
        Some("probing") => Some("probe"),
        Some("connected") if own_link => Some("session"),
        Some("datagram") => Some("datagram"),
        Some("identified") => Some("id"),
        _ => None,
    };
    if let Some(kind) = kind {
        m.insert("kind".into(), kind.into());
        if matches!(kind, "call" | "answer" | "probe")
            && let Some(to) = entry["detail"].as_str().filter(|t| !t.is_empty())
        {
            m.insert("to".into(), to.into());
        }
    }
    if let Some(snr) = entry["snr_db"].as_f64() {
        m.insert("snr_db".into(), json!(snr));
    }
    if let Some(hz) = entry["bandwidth_hz"].as_i64() {
        m.insert("bandwidth".into(), hz.into());
    }
    if let Some(hz) = entry["frequency_hz"].as_u64().filter(|&hz| hz > 0) {
        m.insert("dial_hz".into(), hz.into());
    }
    if let Some(ms) = entry["last_heard_ms"].as_u64() {
        m.insert("at".into(), (ms / 1000).into());
    }
    // what a beacon says of itself, from the Aether whose beacons carry it (its ADR-0140, 0142)
    if kind == Some("beacon") {
        if let Some(answers) = entry["answering"].as_bool() {
            m.insert("answers".into(), answers.into());
        }
        if let Some(position) = rpmi::position::Position::from_json(&entry["position"]) {
            m.insert("position".into(), position.to_json());
        }
    }
    Some(m)
}

/// Aether's rungs from `capabilities.modes`, in order: each one's name and width on the air.
fn rungs_of(modes: &Value) -> Vec<(String, Option<u64>)> {
    modes
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| {
                    let name = m["name"].as_str().unwrap_or_default().to_owned();
                    (name, width_of(&m["width_hz"]))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A width in hertz as Aether writes it (`400.0`), whole: none for nothing or nonsense.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a width checked to lie between 1 Hz and 1 MHz"
)]
fn width_of(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| {
            v.as_f64()
                .filter(|hz| hz.is_finite() && (1.0..1e6).contains(hz))
                .map(|hz| hz.round() as u64)
        })
        .filter(|&hz| hz > 0)
}

/// RP-4 §9.1: why Aether ended a scan, in RPMI's words.
#[must_use]
pub fn scan_end(aether: &str) -> &'static str {
    match aether {
        "connection closed" => "left",
        "tuned by another program" => "tuned",
        "knob" => "knob",
        "operator" => "operator",
        "radio" => "radio",
        _ => "asked",
    }
}

/// A scan's `scan_s` as RPMI carries it: whole seconds, rounded up, so a call that keeps trying
/// that long is heard.
fn whole_seconds(s: &Value) -> Value {
    s.as_f64().map_or(Value::Null, |s| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a scan's few minutes, above 0"
        )]
        let whole = s.max(0.0).ceil() as u64;
        whole.into()
    })
}

/// The station's members of an RPMI `status` (§4): what a change of Aether's moves.
fn station_part(m: &Message) -> Value {
    let pick = |k: &str| m.get(k).cloned().unwrap_or(Value::Null);
    json!([
        pick("dial_hz"),
        pick("answers"),
        pick("scanning"),
        pick("beaconing")
    ])
}

/// RP-4 §4.5: the `check` answer from Aether's `regulatory.check`: allowed unless it blocks, its
/// summary as the text, and the dial ranges in the dial's band where the same bandwidth fits,
/// each end rounded inward to the hertz.
fn check_answer(rid: Option<&Value>, dial_hz: u64, bandwidth: i64, result: &Value) -> Message {
    let decision = &result["decision"];
    let band = &decision["band"];
    let fits: Vec<Value> = result["safe_dials"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| band.is_string() && d["band"] == *band)
        .filter_map(|d| {
            let low = d["dial_low_hz"].as_f64()?.ceil();
            let high = d["dial_high_hz"].as_f64()?.floor();
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a dial in hertz, checked above 0 and far under 2^53"
            )]
            let (low, high) = (low as u64, high as u64);
            (low > 0 && low <= high).then(|| json!([low, high]))
        })
        .collect();
    let mut members: Vec<(&str, Value)> = vec![
        ("dial_hz", dial_hz.into()),
        ("bandwidth", bandwidth.into()),
        ("allowed", (decision["verdict"] != "blocked").into()),
        ("fits", fits.into()),
    ];
    if let Some(summary) = decision["summary"].as_str() {
        members.push(("text", summary.into()));
    }
    answer_with("check", rid, &members)
}

fn dials_of(scan: &Value) -> Vec<u64> {
    scan["dials"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

/// RP-4 §9.1: how a session that came up ends, in RPMI's words.
#[must_use]
pub fn disconnect_reason(detail: &str) -> &'static str {
    match detail {
        "peer disconnected" => "remote",
        "closed" | "aborted" | "closed (no DISC_ACK)" => "local",
        "link timeout" | "no response" => "timeout",
        _ => "failure",
    }
}

/// RP-4 §9.1: how a call that never came up ends, as `failed`'s code.
#[must_use]
pub fn failure_code(detail: &str, aborted: bool) -> &'static str {
    match detail {
        "no answer" => "timeout",
        "aborted" if aborted => "aborted",
        _ => "refused",
    }
}

/// RP-4 §9.1: an Aether refusal of `connect` as RPMI's code.
#[must_use]
pub fn connect_code(aether: &str) -> &'static str {
    match aether {
        "claimed" | "bad_params" => "not-authorized",
        "already_connected" | "not_idle" => "busy",
        _ => "refused",
    }
}

fn aether_error(answer: &Value) -> (String, String) {
    let e = &answer["error"];
    (
        e["code"].as_str().unwrap_or("").to_owned(),
        e["message"].as_str().unwrap_or("").to_owned(),
    )
}

impl Bridge {
    /// A host just connected; Aether reachable.
    #[must_use]
    pub fn new() -> Bridge {
        Bridge::default()
    }

    /// A host connected while Aether cannot be reached: every request after `hello` is answered
    /// `no-modem`.
    #[must_use]
    pub fn without_modem() -> Bridge {
        Bridge {
            modem_lost: true,
            ..Bridge::default()
        }
    }

    /// [`Bridge::without_modem`], its `no-modem` saying `why`: an Aether on another computer that
    /// asks for a token is no Aether that is not running, and the host's user is told which.
    #[must_use]
    pub fn without_modem_because(why: &str) -> Bridge {
        Bridge {
            unreached: Some(why.to_owned()),
            ..Bridge::without_modem()
        }
    }

    /// The program's own log file, offered to Aether once the host has said hello, for the files
    /// a station shares when something went wrong (Aether's `share.include`, from 0.2.0-beta.150;
    /// an earlier Aether says it has no such method, and the answer is not awaited). The log is
    /// where a program says why its connection to the modem ended, which the modem cannot see.
    #[must_use]
    pub fn offering_log(mut self, log: Option<String>) -> Bridge {
        self.log = log;
        self
    }

    fn ask(&mut self, method: &str, params: Value, waiting: Waiting) -> Out {
        self.asked += 1;
        let id = format!("rp{}", self.asked);
        self.waiting.insert(id.clone(), waiting);
        let mut m = serde_json::Map::new();
        m.insert("id".into(), id.into());
        m.insert("method".into(), method.into());
        m.insert("params".into(), params);
        Out::Aether(Value::Object(m))
    }

    fn ok(rid: Option<&Value>, out: &mut Vec<Out>) {
        if rid.is_some() {
            out.push(Out::Host(answer("ok", rid)));
        }
    }

    /// The busy state RPMI reports: another's session on the channel, or, while the host has no
    /// link of its own, the channel heard in use (RP-4 §1.1, §5).
    fn busy_now(&self) -> bool {
        if self.link.is_some() {
            self.others
        } else {
            self.others || self.channel_busy || self.session_on_air
        }
    }

    fn update_busy(&mut self, out: &mut Vec<Out>) {
        let now = self.busy_now();
        if self.hello && now != self.busy_told {
            self.busy_told = now;
            out.push(Out::Host(answer_with(
                "busy",
                None,
                &[("busy", now.into())],
            )));
        }
    }

    /// A line the host wrote, without its LF.
    #[allow(clippy::too_many_lines, reason = "one arm for each RPMI request")]
    pub fn from_host(&mut self, line: &str) -> Vec<Out> {
        let mut out = Vec::new();
        let m = match parse_line(line) {
            Ok(m) => m,
            Err(refusal) => return vec![Out::Host(refusal)],
        };
        let rid = m.get("id").cloned();
        let request = match admit(&m, self.hello) {
            Ok(r) => r,
            Err(refusal) => return vec![Out::Host(refusal)],
        };
        let rid_ref = rid.as_ref();
        let speaking = match &request {
            Request::Hello { low, high, .. } => speaks(*low, *high),
            _ => true,
        };
        if !speaking {
            let text = format!("this adapter speaks {VERSION}");
            return vec![
                Out::Host(error(rid_ref, "unsupported-version", &text)),
                Out::CloseHost,
            ];
        }
        if self.modem_lost {
            let text = self
                .unreached
                .as_deref()
                .unwrap_or("Aether cannot be reached");
            return vec![Out::Host(error(rid_ref, "no-modem", text))];
        }
        match request {
            Request::Hello { app, .. } => {
                self.app = app;
                out.push(self.ask("status", json!({}), Waiting::HelloStatus { rid }));
            }
            Request::Callsigns(wanted) => {
                if self.shared {
                    let params = json!({"callsigns": wanted, "app": self.app});
                    out.push(self.ask("claim", params, Waiting::Claim { rid, wanted }));
                } else {
                    let params = json!({"callsigns": wanted});
                    out.push(self.ask(
                        "callsigns.set",
                        params,
                        Waiting::CallsignsSet { rid, wanted },
                    ));
                }
            }
            Request::Listen(on) => {
                if self.callsigns.is_empty() {
                    out.push(Out::Host(error(rid_ref, "refused", "no callsigns yet")));
                } else if self.shared {
                    let params = json!({"enabled": on});
                    out.push(self.ask("listen", params, Waiting::Listen { rid, on }));
                } else if on {
                    self.listening = true;
                    Self::ok(rid_ref, &mut out);
                } else {
                    let text = "this Aether answers its callsigns whatever the host says";
                    out.push(Out::Host(error(rid_ref, "unsupported", text)));
                }
            }
            Request::Connect {
                remote,
                as_call,
                bandwidth,
                call_s,
                via,
            } => self.on_connect(&remote, as_call, bandwidth, (call_s, via), rid, &mut out),
            Request::Send {
                link,
                data,
                reference,
            } => self.on_send(&link, &data, reference, rid, &mut out),
            Request::Disconnect { link } => {
                if self.link.as_ref().is_some_and(|l| l.id == link) {
                    out.push(self.ask("disconnect", json!({}), Waiting::Plain { rid }));
                } else {
                    let text = "no such link of this host's";
                    out.push(Out::Host(error(rid_ref, "not-connected", text)));
                }
            }
            Request::Abort { link } => self.on_abort(link.as_deref(), rid, &mut out),
            Request::Broadcast {
                data,
                reference,
                dial_hz,
            } => {
                self.on_broadcast(&data, reference, dial_hz, rid, &mut out);
            }
            Request::Status => out.push(self.ask("status", json!({}), Waiting::Status { rid })),
            radio @ (Request::Dial | Request::Tune(_) | Request::Scan { .. }) => {
                self.on_radio(radio, rid, &mut out);
            }
            Request::Check { dial_hz, bandwidth } => {
                self.on_check(dial_hz, bandwidth, rid, &mut out);
            }
            Request::Tone(seconds) => self.on_tone(seconds, rid, &mut out),
            heard @ (Request::Stations | Request::Beacon { .. }) => {
                self.on_heard_request(heard, rid, &mut out);
            }
        }
        out
    }

    /// RP-4 §4.4: the stations heard are Aether's `heard.list`; a beacon is Aether's `beacon`
    /// from the Aether that takes one from a program (its ADR-0139).
    fn on_heard_request(&mut self, request: Request, rid: Option<Value>, out: &mut Vec<Out>) {
        match request {
            Request::Beacon {
                as_call,
                reference,
                within_s,
                dial_hz,
                position,
                modem_position,
            } => {
                // given none, Aether puts its own Setup grid square in (its ADR-0142); told the
                // station's position goes in no form, it is given none to put in
                let position = match (position, modem_position) {
                    (Some(p), _) => Some(p),
                    (None, Some(false)) => Some(Value::Null),
                    (None, _) => None,
                };
                self.on_beacon(as_call, reference, within_s, dial_hz, position, rid, out);
            }
            _ => out.push(self.ask("heard.list", json!({}), Waiting::Stations { rid })),
        }
    }

    /// RP-4 §4.4 `beacon`, as RP-4 §9.1 maps it: the host's callsign, Aether's own reference for
    /// the host's, the window (120 s when not given), the dial when Aether reads one, and the
    /// position: an object, `null` for none at all, or none given (Aether's own grid square goes).
    #[allow(
        clippy::too_many_arguments,
        reason = "the request's members, each its own"
    )]
    fn on_beacon(
        &mut self,
        as_call: Option<String>,
        reference: Option<Value>,
        within_s: Option<u64>,
        dial_hz: Option<u64>,
        position: Option<Value>,
        rid: Option<Value>,
        out: &mut Vec<Out>,
    ) {
        let rid_ref = rid.as_ref();
        if !self.beacons {
            let text = "this Aether takes no beacon from a program";
            out.push(Out::Host(error(rid_ref, "unsupported", text)));
            return;
        }
        let Some(first) = self.callsigns.first() else {
            out.push(Out::Host(error(rid_ref, "refused", "no callsigns yet")));
            return;
        };
        let callsign = as_call.unwrap_or_else(|| first.clone());
        if !self.callsigns.contains(&callsign) {
            let text = format!("{callsign} is not this host's");
            out.push(Out::Host(error(rid_ref, "not-authorized", &text)));
            return;
        }
        if self.call.is_some() || self.link.is_some() || self.others {
            let text = "a link or a call is up on the station";
            out.push(Out::Host(error(rid_ref, "busy", text)));
            return;
        }
        if !self.beacon_refs.is_empty() {
            let text = "a beacon of this host's is still waiting";
            out.push(Out::Host(error(rid_ref, "busy", text)));
            return;
        }
        self.refs_made += 1;
        let aether_ref = format!("rp{}", self.refs_made);
        let mut params = json!({
            "callsign": callsign,
            "ref": aether_ref,
            "within_s": within_s.unwrap_or(rpmi::wire::WITHIN_DEFAULT_S),
        });
        if let Some(hz) = dial_hz.filter(|_| self.dial) {
            params["dial_hz"] = hz.into();
        }
        match position {
            // a position given goes when Aether sends one (`caps.position`)
            Some(p) if p.is_object() && self.positions => params["position"] = p,
            Some(p) if p.is_object() => {}
            // none at all: Aether is told, or it would send its own grid square
            Some(p) => params["position"] = p,
            None => {}
        }
        self.beacon_refs
            .insert(aether_ref.clone(), reference.unwrap_or(Value::Null));
        out.push(self.ask("beacon", params, Waiting::Beacon { rid, aether_ref }));
    }

    /// RP-4 §4.1, §4.2: the radio's dial, read and set through Aether, and its scan.
    fn on_radio(&mut self, request: Request, rid: Option<Value>, out: &mut Vec<Out>) {
        let rid_ref = rid.as_ref();
        match request {
            Request::Scan {
                dials,
                stay,
                bandwidths,
            } => self.on_scan_request(&dials, stay, &bandwidths, rid, out),
            Request::Dial | Request::Tune(_) if !self.dial => {
                let text = "this Aether has no way to ask the radio";
                out.push(Out::Host(error(rid_ref, "unsupported", text)));
            }
            Request::Dial => out.push(self.ask("status", json!({}), Waiting::Dial { rid })),
            Request::Tune(hz) => {
                if self.call.is_some() || self.link.is_some() || self.others {
                    let text = "a link or a call is up on the station";
                    out.push(Out::Host(error(rid_ref, "busy", text)));
                } else {
                    // another program's call is no event of Aether's: its state says so
                    out.push(self.ask("status", json!({}), Waiting::TuneStatus { rid, hz }));
                }
            }
            _ => {}
        }
    }

    /// RP-4 §4.5: a dial's check is Aether's `regulatory.check` for an answer (`direction`
    /// `respond`) at that dial and bandwidth, which tunes nothing. A bandwidth Aether does not run
    /// is refused here: Aether has nothing measured for it.
    fn on_check(
        &mut self,
        dial_hz: u64,
        bandwidth: Option<u64>,
        rid: Option<Value>,
        out: &mut Vec<Out>,
    ) {
        if !self.checks {
            let text = "this Aether is older than 0.3.0-beta.47: it judges a dial at its own \
                        bandwidth only, as it transmits";
            out.push(Out::Host(error(rid.as_ref(), "unsupported", text)));
            return;
        }
        let bandwidth = match bandwidth.and_then(|b| i64::try_from(b).ok()) {
            // 2 750 Hz, which VARA's hosts ask for, is Aether's 2 300 Hz air
            Some(2750) if self.bandwidths.contains(&2300) => 2300,
            Some(b) if self.bandwidths.contains(&b) => b,
            Some(b) => {
                let text = format!("Aether runs no {b} Hz bandwidth");
                out.push(Out::Host(error(rid.as_ref(), "unsupported", &text)));
                return;
            }
            None => {
                let Some(b) = self.bandwidth_hz else {
                    let text = "Aether did not say its bandwidth";
                    out.push(Out::Host(error(rid.as_ref(), "refused", text)));
                    return;
                };
                b
            }
        };
        let params = json!({"dial_hz": dial_hz, "bandwidth_hz": bandwidth, "direction": "respond"});
        out.push(self.ask(
            "regulatory.check",
            params,
            Waiting::Check {
                rid,
                dial_hz,
                bandwidth,
            },
        ));
    }

    /// RP-4 §4.3: a tuner tone is Aether's `tune`, `duration_s` the seconds, 0 to stop it. It is
    /// the station's transmitter, so it is refused while a link or a call is up on the station;
    /// a stop is always passed on.
    fn on_tone(&mut self, seconds: u64, rid: Option<Value>, out: &mut Vec<Out>) {
        if seconds > 0 && (self.call.is_some() || self.link.is_some() || self.others) {
            let text = "a link or a call is up on the station";
            out.push(Out::Host(error(rid.as_ref(), "busy", text)));
            return;
        }
        out.push(self.ask(
            "tune",
            json!({"duration_s": seconds}),
            Waiting::Tone { rid },
        ));
    }

    /// The bandwidth this host's call moved the station from is set back (RP-4 §1.1): withdrawing
    /// the request always succeeds, and Aether goes back once it is idle. An Aether that holds
    /// each connection's request apart is asked for this connection's again: none, or the one
    /// for listening.
    fn restore_bandwidth(&mut self, out: &mut Vec<Out>) {
        if let Some(before) = self.restore_bandwidth.take() {
            if self.listen_wide {
                self.listen_bandwidth(out);
            } else {
                out.push(self.ask("bandwidth.set", json!({"hz": before}), Waiting::Nothing));
            }
        }
    }

    /// RP-4 §1.1: while the host listens, the station runs the widest bandwidth Aether runs,
    /// which answers calls in every narrower one too; otherwise this connection asks for none. A
    /// profile had left KK4ODA-1 at 500 Hz while its `RadioPost` client listened, and a 2300 Hz
    /// call to it went unanswered (2026-11-23). Aether holds the request below any program's
    /// own, waits for the station to be idle, and drops it when this connection closes.
    fn listen_bandwidth(&mut self, out: &mut Vec<Out>) {
        if !self.listen_wide || self.bandwidths.len() < 2 {
            return;
        }
        let params = match self.bandwidths.last() {
            Some(&widest) if self.listening => json!({"hz": widest, "listening": true}),
            _ => json!({"hz": null}),
        };
        out.push(self.ask("bandwidth.set", params, Waiting::Nothing));
    }

    /// RP-4 §4.2: a scan is Aether's `scan.start` on this connection, and no dials its
    /// `scan.stop`.
    fn on_scan_request(
        &mut self,
        dials: &[u64],
        stay: bool,
        bandwidths: &[u64],
        rid: Option<Value>,
        out: &mut Vec<Out>,
    ) {
        if !self.scans {
            let text = "this Aether does not scan: it cannot set the radio's dial, or is older \
                        than 0.2.0-beta.162";
            out.push(Out::Host(error(rid.as_ref(), "unsupported", text)));
        } else if !dials.is_empty() {
            self.scan_asking += 1;
            // each dial's bandwidth, from Aether 0.3.0-beta.47 (its ADR-0129 §22); to an older
            // one the host sends none, since it has no `caps.scan_bandwidths`
            let params = if bandwidths.is_empty() || !self.scan_bandwidths {
                json!({"dials": dials})
            } else {
                json!({"dials": dials, "bandwidths": bandwidths})
            };
            out.push(self.ask("scan.start", params, Waiting::Scan { rid }));
        } else if self.scan.take().is_some() {
            self.scan_asking += 1;
            // `stay` leaves the radio where it is (Aether's ADR-0129 §18); an Aether older than
            // that reads no such member and sends the radio home
            let params = if stay {
                json!({"stay": true})
            } else {
                json!({})
            };
            out.push(self.ask("scan.stop", params, Waiting::ScanStop { rid }));
        } else {
            // a scan.stop from a connection with no scan of its own and no claim would stop
            // another program's scan as the operator's: nothing to stop is said here
            let none: Vec<Value> = Vec::new();
            out.push(Out::Host(answer_with(
                "scan",
                rid.as_ref(),
                &[("dials", none.into())],
            )));
        }
    }

    fn on_send(
        &mut self,
        link: &str,
        data: &[u8],
        reference: Option<Value>,
        rid: Option<Value>,
        out: &mut Vec<Out>,
    ) {
        let Some(l) = self.link.as_mut().filter(|l| l.id == link) else {
            let text = "no such link of this host's";
            out.push(Out::Host(error(rid.as_ref(), "not-connected", text)));
            return;
        };
        l.queued_told = None; // the next reading is told, whatever it is
        let mut params = json!({"data": base64::encode(data)});
        let aether_ref = reference.map(|r| {
            self.refs_made += 1;
            let ours = format!("rp{}", self.refs_made);
            self.refs.insert(ours.clone(), r);
            params["ref"] = ours.clone().into();
            ours
        });
        out.push(self.ask("send", params, Waiting::Send { rid, aether_ref }));
    }

    fn on_abort(&mut self, link: Option<&str>, rid: Option<Value>, out: &mut Vec<Out>) {
        let under_way = match link {
            Some(l) => self.link.as_ref().is_some_and(|x| x.id == l),
            None => self.call.as_mut().is_some_and(|c| {
                c.aborted = true;
                true
            }),
        };
        let moving = link.is_none()
            && self.waiting.values().any(|w| {
                matches!(
                    w,
                    Waiting::BandwidthStatus { .. } | Waiting::BandwidthSet { .. }
                )
            });
        if under_way && moving {
            // nothing is out at Aether yet: the call ends once the station has moved
            Self::ok(rid.as_ref(), out);
        } else if under_way {
            out.push(self.ask("abort", json!({}), Waiting::Plain { rid }));
        } else {
            let text = if link.is_some() {
                "no such link of this host's"
            } else {
                "no call under way"
            };
            out.push(Out::Host(error(rid.as_ref(), "not-connected", text)));
        }
    }

    fn on_broadcast(
        &mut self,
        data: &[u8],
        reference: Option<Value>,
        dial_hz: Option<u64>,
        rid: Option<Value>,
        out: &mut Vec<Out>,
    ) {
        if self.callsigns.is_empty() {
            out.push(Out::Host(error(
                rid.as_ref(),
                "refused",
                "no callsigns yet",
            )));
            return;
        }
        // RadioPost's frames are Aether's unformatted datagrams (type 2)
        let mut params = json!({"data": base64::encode(data), "frame_type": 2});
        // the dial it belongs on: Aether takes its scan there to send it (its ADR-0129 §15)
        if let Some(hz) = dial_hz {
            params["dial_hz"] = hz.into();
        }
        let aether_ref = reference.map(|r| {
            self.refs_made += 1;
            let ours = format!("rp{}", self.refs_made);
            self.datagram_refs.insert(ours.clone(), r);
            params["ref"] = ours.clone().into();
            ours
        });
        out.push(self.ask(
            "datagram.send",
            params,
            Waiting::Broadcast { rid, aether_ref },
        ));
    }

    /// Aether's station changed: its `status` asked, to tell the host what moved (RP-4 §4), once
    /// the host has said hello.
    fn ask_changed(&mut self, out: &mut Vec<Out>) {
        if self.hello {
            out.push(self.ask("status", json!({}), Waiting::Changed));
        }
    }

    /// RP-4 §4 `status`: the host's callsigns, listening and links, and the station's dial,
    /// the bandwidths a call to the host is answered in, and the dials scanned, from Aether's
    /// `status` (`station`; null when it could not be read).
    fn status(&self, rid: Option<&Value>, station: &Value) -> Message {
        let mut m = self.host_status(rid);
        if let Some(hz) = station["frequency_hz"].as_u64().filter(|&hz| hz > 0) {
            m.insert("dial_hz".into(), hz.into());
        }
        // a station running a bandwidth answers calls in it and in every narrower one it runs
        // (Aether's ADR-0026: a 2300 Hz station moves to 500 Hz to answer a 500 Hz call)
        if let Some(running) = station["bandwidth"]["bandwidth_hz"].as_i64() {
            let answers: Vec<Value> = self
                .bandwidths
                .iter()
                .filter(|&&hz| hz <= running)
                .map(|&hz| hz.into())
                .collect();
            if !answers.is_empty() {
                m.insert("answers".into(), answers.into());
            }
        }
        let scanning = dials_of(&station["scan"]);
        if !scanning.is_empty() {
            m.insert("scanning".into(), scanning.into());
        }
        // Aether's own repeating beacon, its panel's Repeat (RP-4 §4.4)
        if let Some(every) = station["beacon"]["every_s"].as_f64().filter(|s| *s > 0.0) {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "an interval of minutes, above 0"
            )]
            let whole = every.round() as u64;
            m.insert("beaconing".into(), whole.into());
        }
        m
    }

    /// A station heard (RP-4 §4.4): to every host that has said hello, but never a frame of
    /// another program's session, which is that program's link (§1.1).
    fn on_heard(&self, data: &Value, out: &mut Vec<Out>) {
        let callsign = data["callsign"].as_str().unwrap_or("");
        let own = self.own_link_with(callsign);
        let theirs = data["activity"] == "connected" && !own;
        if self.hello
            && !theirs
            && let Some(mut m) = sighting(data, own)
        {
            self.beacon_form(&mut m, data);
            m.insert("op".into(), "heard".into());
            out.push(Out::Host(m));
        }
    }

    /// Whether `callsign` is the far end of this host's own link.
    fn own_link_with(&self, callsign: &str) -> bool {
        self.link
            .as_ref()
            .is_some_and(|l| l.remote.eq_ignore_ascii_case(callsign))
    }

    fn host_status(&self, rid: Option<&Value>) -> Message {
        let links: Vec<Value> = self
            .link
            .iter()
            .map(|l| {
                json!({"link": l.id, "remote": l.remote, "direction": l.direction,
                       "queued": l.queued_told.unwrap_or(0)})
            })
            .collect();
        answer_with(
            "status",
            rid,
            &[
                ("listening", self.listening.into()),
                ("callsigns", self.callsigns.clone().into()),
                ("busy", self.busy_told.into()),
                ("links", links.into()),
            ],
        )
    }

    fn on_connect(
        &mut self,
        remote: &str,
        as_call: Option<String>,
        bandwidth: Option<i128>,
        (call_s, via): (Option<u64>, Vec<String>),
        rid: Option<Value>,
        out: &mut Vec<Out>,
    ) {
        let rid_ref = rid.as_ref();
        if u64::try_from(via.len()).unwrap_or(u64::MAX) > self.relays {
            let text = if self.relays == 0 {
                "Aether relays only on its FM air".to_owned()
            } else {
                format!(
                    "Aether's calls go through {} digipeater at most",
                    self.relays
                )
            };
            out.push(Out::Host(error(rid_ref, "unsupported", &text)));
            return;
        }
        let Some(first) = self.callsigns.first() else {
            out.push(Out::Host(error(rid_ref, "refused", "no callsigns yet")));
            return;
        };
        let local = as_call.unwrap_or_else(|| first.clone());
        if !self.callsigns.contains(&local) {
            let text = format!("{local} is not this host's");
            out.push(Out::Host(error(rid_ref, "not-authorized", &text)));
            return;
        }
        let bandwidth = match bandwidth.map(i64::try_from) {
            None => None,
            Some(Ok(bw)) if self.bandwidths.contains(&bw) => Some(bw),
            Some(_) => {
                let text = "Aether does not run that bandwidth";
                out.push(Out::Host(error(rid_ref, "unsupported", text)));
                return;
            }
        };
        if self.call.is_some() || self.link.is_some() {
            out.push(Out::Host(error(rid_ref, "busy", "a link or a call is up")));
            return;
        }
        // the station's bandwidth is the whole station's, as its dial is (RP-4 §1.1)
        let moving = bandwidth.filter(|&bw| Some(bw) != self.bandwidth_hz);
        if moving.is_some() && self.others {
            let text = "another program's session is up on the station";
            out.push(Out::Host(error(rid_ref, "busy", text)));
            return;
        }
        self.call = Some(Call {
            id: rid.clone(),
            aborted: false,
            remote: remote.to_owned(),
            heard: false,
            heard_snr_db: None,
        });
        let mut params = json!({"remote": remote, "callsign": local,
                                "keep_bandwidth": bandwidth.is_some()});
        // without `caps.call_s` the call is the modem's own length (§4)
        if let Some(s) = call_s.filter(|_| self.lasts) {
            params["call_s"] = s.into();
        }
        // through a digipeater: Aether takes a list of one (its ADR-0152)
        if !via.is_empty() {
            params["via"] = via.into();
        }
        match moving {
            // another program's call is no event of Aether's: its state says so, and what a host
            // program asked of the bandwidth is what goes back after
            Some(hz) => out.push(self.ask(
                "status",
                json!({}),
                Waiting::BandwidthStatus { rid, hz, params },
            )),
            None => out.push(self.ask("connect", params, Waiting::Connect { rid })),
        }
    }

    /// The station's state, read before a call in another bandwidth moves it: idle, it moves.
    fn on_bandwidth_status(
        &mut self,
        (rid, hz, params): (Option<Value>, i64, Value),
        (ok, result, message): (bool, &Value, &str),
        out: &mut Vec<Out>,
    ) {
        let refusal = if !ok {
            Some(("refused", message.to_owned()))
        } else if result["state"].as_str().is_some_and(|s| s != "idle") {
            Some((
                "busy",
                "a call or a session is up on the station".to_owned(),
            ))
        } else {
            None
        };
        if let Some((code, text)) = refusal {
            self.call = None;
            out.push(Out::Host(error(rid.as_ref(), code, &text)));
            return;
        }
        if self.call.as_ref().is_some_and(|c| c.aborted) {
            // the host's `abort` came first: nothing moves, and the call ends here
            self.call = None;
            Self::ok(rid.as_ref(), out);
            out.push(Out::Host(answer_with(
                "failed",
                rid.as_ref(),
                &[("code", "aborted".into()), ("text", "aborted".into())],
            )));
            return;
        }
        let before = result["bandwidth"]["host_hz"].clone();
        out.push(self.ask(
            "bandwidth.set",
            json!({"hz": hz}),
            Waiting::BandwidthSet {
                rid,
                params,
                before,
            },
        ));
    }

    /// The station moved for the call, or would not: the call goes out, or is refused `busy`.
    fn on_bandwidth_set(
        &mut self,
        (rid, params, before): (Option<Value>, Value, Value),
        (ok, message): (bool, &str),
        out: &mut Vec<Out>,
    ) {
        if !ok {
            // Aether stays where it is while anything is under way on the air
            self.call = None;
            out.push(Out::Host(error(rid.as_ref(), "busy", message)));
            return;
        }
        self.restore_bandwidth = Some(before);
        if self.call.as_ref().is_some_and(|c| c.aborted) {
            // the host's `abort` came while the station moved: the call ends before it went out
            self.call = None;
            Self::ok(rid.as_ref(), out);
            out.push(Out::Host(answer_with(
                "failed",
                rid.as_ref(),
                &[("code", "aborted".into()), ("text", "aborted".into())],
            )));
            self.restore_bandwidth(out);
            return;
        }
        out.push(self.ask("connect", params, Waiting::Connect { rid }));
    }

    /// A WebSocket message from Aether.
    pub fn from_aether(&mut self, text: &str) -> Vec<Out> {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return Vec::new();
        };
        if let Some(event) = message.get("event").and_then(Value::as_str) {
            let data = message.get("data").cloned().unwrap_or(Value::Null);
            return self.on_event(event, &data);
        }
        let Some(id) = message.get("id").and_then(Value::as_str) else {
            return Vec::new();
        };
        match self.waiting.remove(id) {
            Some(waiting) => self.on_answer(waiting, &message),
            None => Vec::new(),
        }
    }

    #[allow(clippy::too_many_lines, reason = "RP-4 §9.1's table, one arm a row")]
    fn on_answer(&mut self, waiting: Waiting, answer_msg: &Value) -> Vec<Out> {
        let mut out = Vec::new();
        let ok = answer_msg["ok"].as_bool() == Some(true);
        let result = &answer_msg["result"];
        let (code, message) = aether_error(answer_msg);
        match waiting {
            Waiting::HelloStatus { rid } => {
                if ok {
                    let status = result.clone();
                    out.push(self.ask(
                        "capabilities",
                        json!({}),
                        Waiting::HelloCaps { rid, status },
                    ));
                } else {
                    out.push(Out::Host(error(rid.as_ref(), "no-modem", &message)));
                }
            }
            Waiting::HelloCaps { rid, status } => {
                if !ok {
                    out.push(Out::Host(error(rid.as_ref(), "no-modem", &message)));
                    return out;
                }
                self.bandwidth_hz = result["bandwidth_hz"].as_i64();
                // a program's beacon, from 0.2.0-beta.183 (its ADR-0139 and ADR-0142)
                self.beacons = result["beacon"]["program"].as_bool() == Some(true);
                self.positions = result["beacon"]["position"].as_bool() == Some(true);
                // every bandwidth Aether runs: a call in another moves the station for it
                self.bandwidths = result["bandwidths_hz"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default();
                if self.bandwidths.is_empty() {
                    self.bandwidths.extend(self.bandwidth_hz);
                }
                self.bandwidths.sort_unstable();
                self.bandwidths.dedup();
                self.rungs = rungs_of(&result["modes"]);
                self.shared = status["claims"].is_array();
                self.listen_wide = status["bandwidth"]
                    .as_object()
                    .is_some_and(|b| b.contains_key("listening"));
                self.channel_busy = status["channel_busy"].as_bool().unwrap_or(false);
                self.others = status["state"].as_str().is_some_and(|s| s != "idle");
                self.dial = status["can_tune"].as_bool() == Some(true);
                // `status.scan` is there, null or not, from 0.2.0-beta.162 (its ADR-0129)
                self.lasts = status.as_object().is_some_and(|s| s.contains_key("scan"));
                self.scans = self.lasts && self.dial;
                self.checks = result["scan_bandwidths"].as_bool() == Some(true);
                self.scan_bandwidths = self.scans && self.checks;
                // the air Aether runs: `capabilities.phy` names it (`aether-fm` on its FM air)
                let air = if result["phy"] == "aether-fm" {
                    "FM"
                } else {
                    "HF"
                };
                // a call through one digipeater, on the FM air only (Aether's ADR-0152)
                self.relays = u64::from(air == "FM");
                self.hello = true;
                let caps = Caps {
                    bandwidths: self.bandwidths.clone(),
                    max_links: 1,
                    delivery: true,
                    broadcast: true,
                    quality: true,
                    busy: true,
                    regulatory: true,
                    max_queue: 65536,
                    shared: self.shared,
                    dial: self.dial,
                    scan: self.scans,
                    call_s: self.lasts,
                    tone: true,
                    // every Aether keeps the stations it hears (`heard.list`, `heard` events)
                    heard: true,
                    beacon: self.beacons,
                    position: self.positions,
                    arriving: false,
                    via: self.relays,
                    scan_bandwidths: self.scan_bandwidths,
                    check: self.checks,
                };
                let modem = format!(
                    "Aether {air} {}",
                    status["version"].as_str().unwrap_or("(version unknown)")
                );
                out.push(Out::Host(answer_with(
                    "hello",
                    rid.as_ref(),
                    &[
                        ("version", VERSION.into()),
                        ("modem", modem.into()),
                        ("caps", caps.to_json()),
                    ],
                )));
                self.update_busy(&mut out);
                if self.shared {
                    // Aether names the program among those using the station for as long as this
                    // connection lasts, and claims nothing for it (its ADR-0114, 0.2.0-beta.159):
                    // a host between calls, which says hello and nothing more, is seen too. An
                    // earlier Aether answers `unknown_method`, and nothing waits on the answer.
                    if !self.app.trim().is_empty() {
                        let params = json!({"app": self.app});
                        out.push(self.ask("hello", params, Waiting::Nothing));
                    }
                    if let Some(path) = self.log.clone() {
                        let params = json!({"path": path, "app": self.app});
                        out.push(self.ask("share.include", params, Waiting::Nothing));
                    }
                }
            }
            Waiting::Claim { rid, wanted } => {
                if !ok {
                    out.push(Out::Host(error(rid.as_ref(), "refused", &message)));
                    return out;
                }
                let refused: Vec<String> = result["refused"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|r| r["callsign"].as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                self.claim = result["id"].as_u64().or(self.claim);
                if refused.is_empty() {
                    self.callsigns = wanted;
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    // RPMI keeps the host's list whole: Aether took the rest, so take it back
                    let text = format!("{} is held by another program", refused.join(", "));
                    out.push(Out::Host(error(rid.as_ref(), "claimed", &text)));
                    let params = json!({"callsigns": self.callsigns, "app": self.app});
                    out.push(self.ask("claim", params, Waiting::Nothing));
                }
            }
            Waiting::CallsignsSet { rid, wanted } => {
                if ok {
                    self.callsigns = wanted;
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    out.push(Out::Host(error(rid.as_ref(), "refused", &message)));
                }
            }
            Waiting::Listen { rid, on } => {
                if ok {
                    self.listening = on;
                    Self::ok(rid.as_ref(), &mut out);
                    // a call of this connection's holds its own request until it ends
                    if self.restore_bandwidth.is_none() {
                        self.listen_bandwidth(&mut out);
                    }
                } else {
                    out.push(Out::Host(error(rid.as_ref(), "refused", &message)));
                }
            }
            Waiting::Connect { rid } => {
                if ok {
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    self.call = None;
                    out.push(Out::Host(error(
                        rid.as_ref(),
                        connect_code(&code),
                        &message,
                    )));
                    self.restore_bandwidth(&mut out);
                }
            }
            Waiting::BandwidthStatus { rid, hz, params } => {
                self.on_bandwidth_status((rid, hz, params), (ok, result, &message), &mut out);
            }
            Waiting::BandwidthSet {
                rid,
                params,
                before,
            } => self.on_bandwidth_set((rid, params, before), (ok, &message), &mut out),
            Waiting::Send { rid, aether_ref } => {
                if ok {
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    if let Some(r) = aether_ref {
                        self.refs.remove(&r);
                    }
                    out.push(Out::Host(error(
                        rid.as_ref(),
                        Self::link_code(&code),
                        &message,
                    )));
                }
            }
            Waiting::Plain { rid } => {
                if ok {
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    out.push(Out::Host(error(
                        rid.as_ref(),
                        Self::link_code(&code),
                        &message,
                    )));
                }
            }
            Waiting::Broadcast { rid, aether_ref } => {
                if ok {
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    if let Some(r) = aether_ref {
                        self.datagram_refs.remove(&r);
                    }
                    let rpmi = if code == "queue_full" {
                        "busy"
                    } else {
                        "refused"
                    };
                    out.push(Out::Host(error(rid.as_ref(), rpmi, &message)));
                }
            }
            Waiting::Beacon { rid, aether_ref } => {
                if ok {
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    self.beacon_refs.remove(&aether_ref);
                    let rpmi = match code.as_str() {
                        "claimed" => "not-authorized",
                        "not_idle" => "busy",
                        _ => "refused",
                    };
                    out.push(Out::Host(error(rid.as_ref(), rpmi, &message)));
                }
            }
            Waiting::Dial { rid } => match result["frequency_hz"].as_u64() {
                Some(hz) if ok => out.push(Out::Host(answer_with(
                    "dial",
                    rid.as_ref(),
                    &[("dial_hz", hz.into())],
                ))),
                _ if ok => {
                    let text = "the radio has not said where its dial is";
                    out.push(Out::Host(error(rid.as_ref(), "refused", text)));
                }
                _ => out.push(Out::Host(error(rid.as_ref(), "refused", &message))),
            },
            Waiting::TuneStatus { rid, hz } => {
                if !ok {
                    out.push(Out::Host(error(rid.as_ref(), "refused", &message)));
                } else if result["state"].as_str().is_some_and(|s| s != "idle") {
                    let text = "a link or a call is up on the station";
                    out.push(Out::Host(error(rid.as_ref(), "busy", text)));
                } else {
                    let params = json!({"hz": hz});
                    out.push(self.ask("frequency.set", params, Waiting::Tune { rid }));
                }
            }
            // the dial set, or the tuner tone keyed or stopped
            Waiting::Status { rid } => {
                // Aether's own unread: the host's part still answers
                let station = if ok { result.clone() } else { Value::Null };
                let m = self.status(rid.as_ref(), &station);
                self.station_told = Some(station_part(&m));
                out.push(Out::Host(m));
            }
            Waiting::Changed => {
                if ok && self.hello {
                    let m = self.status(None, result);
                    let part = station_part(&m);
                    if self.station_told.as_ref() != Some(&part) {
                        self.station_told = Some(part);
                        out.push(Out::Host(m));
                    }
                }
            }
            Waiting::Stations { rid } => {
                let stations: Vec<Value> = result["stations"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|e| {
                                let own = e["callsign"]
                                    .as_str()
                                    .is_some_and(|c| self.own_link_with(c));
                                let mut m = sighting(e, own)?;
                                self.beacon_form(&mut m, e);
                                Some(m)
                            })
                            .map(Value::Object)
                            .collect()
                    })
                    .unwrap_or_default();
                if ok {
                    let m = answer_with("stations", rid.as_ref(), &[("stations", stations.into())]);
                    out.push(Out::Host(m));
                } else {
                    out.push(Out::Host(error(rid.as_ref(), "refused", &message)));
                }
            }
            Waiting::Check {
                rid,
                dial_hz,
                bandwidth,
            } => {
                if ok && result["decision"]["verdict"].is_string() {
                    let answer = check_answer(rid.as_ref(), dial_hz, bandwidth, result);
                    out.push(Out::Host(answer));
                } else {
                    let text = result["error"].as_str().unwrap_or(&message);
                    out.push(Out::Host(error(rid.as_ref(), "refused", text)));
                }
            }
            Waiting::Tune { rid } | Waiting::Tone { rid } => {
                if ok {
                    Self::ok(rid.as_ref(), &mut out);
                } else {
                    out.push(Out::Host(error(rid.as_ref(), "refused", &message)));
                }
            }
            Waiting::Scan { rid } => {
                self.scan_asking = self.scan_asking.saturating_sub(1);
                if ok {
                    let dials = dials_of(result);
                    self.scan = Some(dials.clone());
                    self.scan_owner = result["owner"].as_u64();
                    out.push(Out::Host(answer_with(
                        "scan",
                        rid.as_ref(),
                        &[
                            ("dials", dials.into()),
                            ("scan_s", whole_seconds(&result["scan_s"])),
                        ],
                    )));
                } else {
                    let rpmi = match code.as_str() {
                        "claimed" => "busy",
                        "unsupported" => "unsupported",
                        _ => "refused",
                    };
                    out.push(Out::Host(error(rid.as_ref(), rpmi, &message)));
                }
            }
            Waiting::ScanStop { rid } => {
                self.scan_asking = self.scan_asking.saturating_sub(1);
                // stopped, or ended already: either way the host has no scan now
                let none: Vec<Value> = Vec::new();
                out.push(Out::Host(answer_with(
                    "scan",
                    rid.as_ref(),
                    &[("dials", none.into())],
                )));
            }
            Waiting::Nothing => {}
        }
        out
    }

    fn link_code(aether: &str) -> &'static str {
        match aether {
            "not_owner" | "not_connected" => "not-connected",
            _ => "refused",
        }
    }

    fn mine(&self, data: &Value) -> bool {
        if !self.shared {
            return true; // the host has the modem to itself
        }
        self.claim.is_some() && data["owner"].as_u64() == self.claim
    }

    /// Aether's `beacon-sent`: RPMI's, with the host's own `ref`, when the beacon was this
    /// host's (RP-4 §4.4).
    fn on_beacon_sent(&mut self, data: &Value, out: &mut Vec<Out>) {
        let theirs = data["ref"].as_str().unwrap_or("");
        let Some(ours) = self.beacon_refs.remove(theirs) else {
            return;
        };
        let sent = data["sent"].as_bool().unwrap_or(false);
        let mut m = answer_with("beacon-sent", None, &[("sent", sent.into())]);
        if !ours.is_null() {
            m.insert("ref".into(), ours);
        }
        if let Some(hz) = data["dial_hz"].as_u64().filter(|&hz| hz > 0 && self.dial) {
            m.insert("dial_hz".into(), hz.into());
        }
        if let Some(why) = data["reason"].as_str() {
            m.insert("text".into(), why.into());
        }
        // how it went, from the Aether that says (0.2.0-beta.184): a rung of its tone floor,
        // 400 Hz wide whatever bandwidth the station runs (RP-4 1.9.0)
        if let (Some(rung), Some(kind)) = (data["rung"].as_u64(), data["kind"].as_str()) {
            m.insert("form".into(), format!("rung {rung}, {kind}").into());
        }
        if let Some(hz) = width_of(&data["width_hz"]) {
            m.insert("width_hz".into(), hz.into());
        }
        out.push(Out::Host(m));
    }

    /// A heard beacon's own mode and width (RP-4 1.9.0), from the entry's `mode` and Aether's
    /// rungs: the beacon's, not the station's bandwidth, which the entry gives as `bandwidth`.
    fn beacon_form(&self, m: &mut Message, entry: &Value) {
        if m.get("kind").and_then(Value::as_str) != Some("beacon") {
            return;
        }
        let Some(rung) = entry["mode"].as_u64() else {
            return;
        };
        let Some((name, width)) = usize::try_from(rung).ok().and_then(|r| self.rungs.get(r)) else {
            return;
        };
        m.insert("form".into(), format!("rung {rung}, {name}").into());
        if let Some(hz) = width {
            m.insert("width_hz".into(), (*hz).into());
        }
    }

    fn on_event(&mut self, event: &str, data: &Value) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            "state" => self.on_state(data, &mut out),
            "data" => {
                if let (Some(l), Some(bytes)) =
                    (&self.link, data["data"].as_str().and_then(base64::decode))
                {
                    out.push(Out::Host(answer_with(
                        "received",
                        None,
                        &[
                            ("link", l.id.clone().into()),
                            ("data", base64::encode(&bytes).into()),
                        ],
                    )));
                }
            }
            "sent" => {
                let theirs = data["ref"].as_str().unwrap_or("");
                if let Some(ours) = self.refs.remove(theirs)
                    && data["delivered"].as_bool() == Some(true)
                    && let Some(l) = &self.link
                {
                    out.push(Out::Host(answer_with(
                        "delivered",
                        None,
                        &[("link", l.id.clone().into()), ("ref", ours)],
                    )));
                }
            }
            "metrics" => self.on_metrics(data, &mut out),
            "frame" => self.on_frame(data),
            "datagram" => {
                if let (Some(source), Some(bytes)) = (
                    data["source"].as_str(),
                    data["data"].as_str().and_then(base64::decode),
                ) {
                    let mut m = answer_with(
                        "broadcast",
                        None,
                        &[
                            ("source", source.into()),
                            ("data", base64::encode(&bytes).into()),
                        ],
                    );
                    if let Some(snr) = data["snr_db"].as_f64() {
                        m.insert("snr_db".into(), snr.into());
                    }
                    // where Aether heard it whole, when it reads the dial (RP-4 §6)
                    if let Some(hz) = data["dial_hz"].as_u64().filter(|&hz| hz > 0) {
                        m.insert("dial_hz".into(), hz.into());
                    }
                    out.push(Out::Host(m));
                }
            }
            "beacon-sent" => self.on_beacon_sent(data, &mut out),
            "datagram-sent" => {
                let theirs = data["ref"].as_str().unwrap_or("");
                if let Some(ours) = self.datagram_refs.remove(theirs) {
                    let sent = data["sent"].as_bool().unwrap_or(false);
                    let mut m = answer_with(
                        "broadcast-sent",
                        None,
                        &[("ref", ours), ("sent", sent.into())],
                    );
                    if let Some(why) = data["reason"].as_str() {
                        m.insert("text".into(), why.into());
                    }
                    out.push(Out::Host(m));
                }
            }
            "bandwidth" => {
                if let Some(hz) = data["bandwidth_hz"].as_i64() {
                    self.bandwidth_hz = Some(hz);
                }
                self.ask_changed(&mut out);
            }
            // a profile loaded or saved in Aether's own window may change what calls it answers
            "profile" => self.ask_changed(&mut out),
            "scan" => self.on_scan(data, &mut out),
            "heard" => self.on_heard(data, &mut out),
            // every change of the radio's dial, a tune or the knob, is told to every host (§4.1)
            "dial" => {
                if self.hello
                    && self.dial
                    && let Some(hz) = data["frequency_hz"].as_u64()
                {
                    out.push(Out::Host(answer_with(
                        "dial",
                        None,
                        &[("dial_hz", hz.into())],
                    )));
                }
            }
            _ => {}
        }
        out
    }

    /// Aether's `scan` event (§4.2): the host hears that its scan ended, and why, or that a dial
    /// the radio would not take was dropped from it. Another program's scan is not its business,
    /// and while a scan request of its own is unanswered the event is that request's echo.
    fn on_scan(&mut self, data: &Value, out: &mut Vec<Out>) {
        if self.scan_asking > 0 || self.scan.is_none() {
            return;
        }
        let scan = &data["scan"];
        if scan.is_null() {
            self.scan = None;
            let why = scan_end(data["why"].as_str().unwrap_or(""));
            let none: Vec<Value> = Vec::new();
            out.push(Out::Host(answer_with(
                "scan",
                None,
                &[("dials", none.into()), ("why", why.into())],
            )));
            return;
        }
        let dials = dials_of(scan);
        if scan["owner"].as_u64() == self.scan_owner && self.scan.as_ref() != Some(&dials) {
            self.scan = Some(dials.clone());
            out.push(Out::Host(answer_with(
                "scan",
                None,
                &[
                    ("dials", dials.into()),
                    ("scan_s", whole_seconds(&scan["scan_s"])),
                ],
            )));
        }
    }

    fn on_state(&mut self, data: &Value, out: &mut Vec<Out>) {
        let name = data["name"].as_str().unwrap_or("");
        let detail = data["detail"].as_str().unwrap_or("");
        if !self.mine(data) {
            match name {
                "connected" => self.others = true,
                "disconnected" => self.others = false,
                _ => return,
            }
            self.update_busy(out);
            return;
        }
        match name {
            "connected" if self.link.is_none() => {
                let remote = data["remote"].as_str().unwrap_or("").to_owned();
                let local = data["callsign"].as_str().unwrap_or("").to_owned();
                let answered = detail.ends_with("(slave)");
                let id = if answered {
                    out.push(Out::Host(answer_with(
                        "incoming",
                        None,
                        &[
                            ("remote", remote.clone().into()),
                            ("local", local.clone().into()),
                        ],
                    )));
                    None
                } else {
                    self.call.take().and_then(|c| c.id)
                };
                self.links_made += 1;
                let link = format!("a{}", self.links_made);
                let direction = if answered { "in" } else { "out" };
                let mut m = answer_with(
                    "connected",
                    id.as_ref(),
                    &[
                        ("link", link.clone().into()),
                        ("remote", remote.clone().into()),
                        ("local", local.into()),
                        ("direction", direction.into()),
                    ],
                );
                if let Some(hz) = self.bandwidth_hz {
                    m.insert("bandwidth".into(), hz.into());
                }
                out.push(Out::Host(m));
                self.link = Some(Link {
                    id: link,
                    remote,
                    direction,
                    queued_told: Some(0),
                    quality_told: None,
                });
                self.update_busy(out);
            }
            "disconnected" => {
                if let Some(l) = self.link.take() {
                    self.refs.clear();
                    // the readings taken in the host's own session say nothing of others':
                    // the next `metrics` says how the channel stands
                    self.channel_busy = false;
                    self.session_on_air = false;
                    out.push(Out::Host(answer_with(
                        "disconnected",
                        None,
                        &[
                            ("link", l.id.into()),
                            ("reason", disconnect_reason(detail).into()),
                            ("text", detail.into()),
                        ],
                    )));
                    self.update_busy(out);
                    self.restore_bandwidth(out);
                } else if let Some(call) = self.call.take() {
                    let mut m = answer_with(
                        "failed",
                        call.id.as_ref(),
                        &[
                            ("code", failure_code(detail, call.aborted).into()),
                            ("text", detail.into()),
                            ("heard", call.heard.into()),
                        ],
                    );
                    if let Some(snr) = call.heard_snr_db {
                        m.insert("snr_db".into(), snr.into());
                    }
                    out.push(Out::Host(m));
                    self.restore_bandwidth(out);
                }
            }
            _ => {}
        }
    }

    /// A frame the receiver found: one decoded from the station called, during the call, says it
    /// was heard (RP-4 §5 `failed`'s `heard`), however the call ends.
    fn on_frame(&mut self, data: &Value) {
        let Some(call) = self.call.as_mut() else {
            return;
        };
        let from = data["from"].as_str().unwrap_or("");
        if data["decoded"] == true && from.eq_ignore_ascii_case(&call.remote) {
            call.heard = true;
            if let Some(snr) = data["snr_db"].as_f64() {
                call.heard_snr_db = Some(call.heard_snr_db.map_or(snr, |s| s.max(snr)));
            }
        }
    }

    fn on_metrics(&mut self, data: &Value, out: &mut Vec<Out>) {
        self.channel_busy = data["channel_busy"].as_bool().unwrap_or(false);
        // a session up that is not the host's, though no `state` event said so: one that began
        // before this connection did
        self.session_on_air = !data["link"].is_null();
        if let Some(l) = self.link.as_mut() {
            let queued = data["queued_bytes"].as_u64().unwrap_or(0);
            if l.queued_told != Some(queued) {
                l.queued_told = Some(queued);
                out.push(Out::Host(answer_with(
                    "queued",
                    None,
                    &[("link", l.id.clone().into()), ("bytes", queued.into())],
                )));
            }
            let mut q = answer_with("quality", None, &[("link", l.id.clone().into())]);
            for (theirs, ours) in [
                ("snr_db", "snr_db"),
                ("peer_snr_db", "peer_snr_db"),
                ("throughput_bps", "rate_bps"),
                ("receiving", "receiving"),
            ] {
                if !data[theirs].is_null() {
                    q.insert(ours.into(), data[theirs].clone());
                }
            }
            if q.len() > 2 && l.quality_told.as_ref() != Some(&q) {
                l.quality_told = Some(q.clone());
                out.push(Out::Host(q));
            }
        }
        self.update_busy(out);
    }

    /// The host's connection closed (RP-4 §1.1): its link and its call under way end as `abort`
    /// would end them, so the station is not left in a session nobody holds. What to ask Aether.
    pub fn host_left(&mut self) -> Vec<Out> {
        let link = self.link.take().is_some();
        let call = self.call.take().is_some();
        let mut out = Vec::new();
        if self.modem_lost {
            return out;
        }
        if link || call {
            out.push(self.ask("abort", json!({}), Waiting::Nothing));
        }
        // a call it moved the station for: the station goes back once the abort has ended it,
        // and it no longer listens (Aether drops the connection's request with it too)
        self.listening = false;
        self.restore_bandwidth(&mut out);
        out
    }

    /// Whether a request to Aether is still unanswered.
    #[must_use]
    pub fn awaiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Aether's connection closed, for the reason `why`: the host's link or call goes with it,
    /// told why, and every request from now on is answered `no-modem`.
    pub fn modem_lost(&mut self, why: &str) -> Vec<Out> {
        let text = format!("Aether went away: {why}");
        let mut out = Vec::new();
        self.modem_lost = true;
        // an Aether that comes back starts from its own settings
        self.restore_bandwidth = None;
        if let Some(l) = self.link.take() {
            out.push(Out::Host(answer_with(
                "disconnected",
                None,
                &[
                    ("link", l.id.into()),
                    ("reason", "failure".into()),
                    ("text", text.clone().into()),
                ],
            )));
        }
        if let Some(call) = self.call.take() {
            out.push(Out::Host(answer_with(
                "failed",
                call.id.as_ref(),
                &[("code", "refused".into()), ("text", text.clone().into())],
            )));
        }
        for (_, waiting) in self.waiting.drain() {
            let rid = match waiting {
                Waiting::HelloStatus { rid }
                | Waiting::HelloCaps { rid, .. }
                | Waiting::Claim { rid, .. }
                | Waiting::CallsignsSet { rid, .. }
                | Waiting::Listen { rid, .. }
                | Waiting::Connect { rid }
                | Waiting::Send { rid, .. }
                | Waiting::Plain { rid }
                | Waiting::Broadcast { rid, .. }
                | Waiting::Dial { rid }
                | Waiting::TuneStatus { rid, .. }
                | Waiting::Tune { rid }
                | Waiting::Scan { rid }
                | Waiting::ScanStop { rid }
                | Waiting::BandwidthStatus { rid, .. }
                | Waiting::BandwidthSet { rid, .. }
                | Waiting::Tone { rid }
                | Waiting::Status { rid }
                | Waiting::Stations { rid }
                | Waiting::Beacon { rid, .. }
                | Waiting::Check { rid, .. } => rid,
                Waiting::Changed | Waiting::Nothing => None,
            };
            if rid.is_some() {
                out.push(Out::Host(error(
                    rid.as_ref(),
                    "no-modem",
                    "Aether went away",
                )));
            }
        }
        // a beacon taken will not go now (RP-4 §4.4: `beacon-sent` once it will not)
        for (_, ours) in self.beacon_refs.drain() {
            let mut m = answer_with("beacon-sent", None, &[("sent", false.into())]);
            if !ours.is_null() {
                m.insert("ref".into(), ours);
            }
            m.insert("text".into(), "Aether went away".into());
            out.push(Out::Host(m));
        }
        out
    }
}
