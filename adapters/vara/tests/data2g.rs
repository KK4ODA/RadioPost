// SPDX-License-Identifier: MIT OR Apache-2.0
//! The bridge speaking Data2G (RP-4 §9.7): what differs from VARA's table, against the lines of
//! Data2G's own host interface (its `docs/arq.md` §9), given by hand as Data2G 1.0.0-beta1's
//! `data2g-host` writes them.

use radiopost_mercury::bridge::{Bridge, Dialect, Out};
use serde_json::{Value, json};

/// The host's lines among `outs`, without their `text`.
fn told(outs: &[Out]) -> Vec<Value> {
    outs.iter()
        .filter_map(|o| match o {
            Out::Host(m) => {
                let mut m = m.clone();
                m.remove("text");
                Some(Value::Object(m))
            }
            _ => None,
        })
        .collect()
}

/// The commands for Data2G among `outs`.
fn asked(outs: &[Out]) -> Vec<String> {
    outs.iter()
        .filter_map(|o| match o {
            Out::Command(c) => Some(c.clone()),
            _ => None,
        })
        .collect()
}

struct Rig {
    bridge: Bridge,
    now: u64,
}

impl Rig {
    fn host(&mut self, line: &Value) -> Vec<Out> {
        self.bridge.from_host(&line.to_string())
    }

    fn modem(&mut self, line: &str) -> Vec<Out> {
        self.bridge.from_modem(line)
    }

    fn later(&mut self, ms: u64) -> Vec<Out> {
        self.now += ms;
        self.bridge.tick(self.now)
    }

    /// `hello` said, `DATA2G ON` answered with `probe`: the commands that followed, and what the
    /// host was told once they were answered.
    fn hello(probe: &str) -> (Rig, Vec<String>, Vec<Value>) {
        let mut rig = Rig {
            bridge: Bridge::speaking(Dialect::Data2G),
            now: 0,
        };
        let outs = rig.host(&json!({"op": "hello", "id": "h", "version": [1, 1], "app": "test"}));
        assert_eq!(asked(&outs), ["DATA2G ON"], "Data2G's own command");
        assert_eq!(
            told(&outs),
            Vec::<Value>::new(),
            "no answer before Data2G's"
        );
        let mut outs = rig.modem(probe);
        let then = asked(&outs);
        if probe == "OK" {
            outs.extend(rig.modem("OK")); // LISTEN OFF
            outs.extend(rig.modem("OK")); // CHAT OFF
            outs.extend(rig.modem("VERSION 1.0.0-beta1"));
        }
        let mut said = told(&outs);
        for m in &mut said {
            if let Some(o) = m.as_object_mut() {
                o.remove("text");
            }
        }
        (rig, then, said)
    }

    /// A Data2G that answered, its host with these callsigns.
    fn with(callsigns: &[&str]) -> Rig {
        let (mut rig, _, _) = Rig::hello("OK");
        rig.later(5000);
        let outs = rig.host(&json!({"op": "callsigns", "id": 2, "callsigns": callsigns}));
        assert_eq!(asked(&outs), [format!("MYCALL {}", callsigns.join(" "))]);
        let mut outs = rig.modem("OK");
        for c in callsigns {
            // Data2G tells each callsign it holds, after its OK
            outs.extend(rig.modem(&format!("REGISTERED {c}")));
        }
        assert_eq!(told(&outs), [json!({"op": "ok", "id": 2})]);
        rig
    }

    /// KK4ODA's call to N1CALL-10, answered: the link is `m1`.
    fn connected() -> Rig {
        let mut rig = Rig::with(&["KK4ODA"]);
        let outs = rig.host(&json!({"op": "connect", "id": 10, "remote": "N1CALL-10"}));
        assert_eq!(asked(&outs), ["CONNECT KK4ODA N1CALL-10"]);
        rig.modem("OK");
        let outs = rig.modem("CONNECTED KK4ODA N1CALL-10 2300");
        assert_eq!(told(&outs)[0]["op"], "connected");
        rig
    }
}

#[test]
fn hello_asks_data2g_on_then_its_version_and_says_it_reports_delivery() {
    let (_, then, said) = Rig::hello("OK");
    assert_eq!(then, ["LISTEN OFF", "CHAT OFF", "VERSION"]);
    assert_eq!(
        said,
        [
            json!({"op": "hello", "id": "h", "version": 1, "modem": "Data2G 1.0.0-beta1",
           "caps": {"bandwidths": [500, 1200, 2300, 2750], "max_links": 1, "delivery": true,
                    "broadcast": false, "quality": true, "busy": true,
                    "regulatory": false, "max_queue": 65536, "shared": false,
                    "call_s": true, "heard": true, "beacon": true, "arriving": true}})
        ]
    );
}

#[test]
fn a_modem_that_refuses_data2g_on_is_not_data2g() {
    // VARA, and Data2G before its extensions, answer WRONG
    let (mut rig, then, said) = Rig::hello("WRONG");
    assert_eq!(then, Vec::<String>::new());
    assert_eq!(
        said,
        [json!({"op": "error", "id": "h", "code": "no-modem"})]
    );
    let outs = rig.host(&json!({"op": "hello", "id": 2, "version": [1, 1], "app": "test"}));
    let whole: Vec<Value> = outs
        .iter()
        .filter_map(|o| match o {
            Out::Host(m) => Some(Value::Object(m.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        whole,
        [json!({"op": "error", "id": 2, "code": "no-modem",
                "text": "the modem there did not answer DATA2G ON as Data2G does"})]
    );
}

#[test]
fn callsigns_keep_to_what_data2g_packs() {
    let mut rig = Rig::with(&["KK4ODA"]);
    for bad in ["KK4ODA-10-T", "KK4ODA_1", "", "KK4ODA 1"] {
        let outs = rig.host(&json!({"op": "callsigns", "id": 5, "callsigns": [bad]}));
        assert_eq!(asked(&outs), Vec::<String>::new(), "{bad:?}");
        assert_eq!(told(&outs)[0]["code"], "refused", "{bad:?}");
    }
    // a portable's suffix and VarAC's SSID with -T, which VARA's grammar refuses
    for good in ["KK4ODA/P", "KK4ODA-1-T", "K1A"] {
        let outs = rig.host(&json!({"op": "callsigns", "id": 7, "callsigns": [good]}));
        assert_eq!(asked(&outs), [format!("MYCALL {good}")], "{good}");
        rig.modem("OK");
    }
}

#[test]
fn a_call_may_ask_data2gs_1200_hz() {
    let mut rig = Rig::with(&["KK4ODA"]);
    let outs =
        rig.host(&json!({"op": "connect", "id": 3, "remote": "N1CALL-10", "bandwidth": 1200}));
    assert_eq!(asked(&outs), ["BW1200"]);
    let outs = rig.modem("OK");
    assert_eq!(asked(&outs), ["CONNECT KK4ODA N1CALL-10"]);
    rig.modem("OK");
    let outs = rig.modem("CONNECTED KK4ODA N1CALL-10 1200");
    assert_eq!(told(&outs)[0]["bandwidth"], 1200);
}

#[test]
fn buffer_says_what_the_other_station_holds_so_delivery_is_reported() {
    let mut rig = Rig::connected();
    let data = rpmi::base64::encode(&[7; 100]);
    rig.host(&json!({"op": "send", "link": "m1", "data": data, "ref": "t1"}));
    rig.modem("BUFFER 100");
    rig.later(3000);
    let outs = rig.modem("BUFFER 0");
    assert_eq!(
        told(&outs),
        [
            json!({"op": "delivered", "link": "m1", "ref": "t1"}),
            json!({"op": "queued", "link": "m1", "bytes": 0})
        ],
        "under DATA2G ON, BUFFER counts what is not acknowledged"
    );
}

#[test]
fn a_link_ends_as_data2g_says_why() {
    for (why, reason) in [
        ("PEER", "remote"),
        ("PEER_RECONNECTED", "remote"),
        ("LINK_LOST", "timeout"),
        ("IDLE", "timeout"),
        ("LINK_FAILED protocol", "failure"),
        ("ABORT", "failure"),
    ] {
        let mut rig = Rig::connected();
        let outs = rig.modem(&format!("DISCONNECTED {why}"));
        assert_eq!(
            told(&outs),
            [json!({"op": "disconnected", "link": "m1", "reason": reason})],
            "{why}"
        );
    }
    // the host's own disconnect is the host's, whatever Data2G calls it
    let mut rig = Rig::connected();
    rig.host(&json!({"op": "disconnect", "id": 1, "link": "m1"}));
    rig.modem("OK");
    let outs = rig.modem("DISCONNECTED CLIENT");
    assert_eq!(
        told(&outs),
        [json!({"op": "disconnected", "link": "m1", "reason": "local"})]
    );
}

#[test]
fn a_call_ends_as_data2g_says_why_and_whether_the_station_called_was_heard() {
    for (why, code, heard) in [
        ("NO_ANSWER", "timeout", None),
        ("BUSY", "busy", Some(true)),
        ("NOT_LISTENING", "refused", Some(true)),
        ("REFUSED", "refused", Some(true)),
        ("VERSION 4-5", "refused", Some(true)),
        ("CAPS 0x02", "refused", Some(true)),
    ] {
        let mut rig = Rig::with(&["KK4ODA"]);
        rig.host(&json!({"op": "connect", "id": 4, "remote": "N1CALL-10"}));
        rig.modem("OK");
        let outs = rig.modem(&format!("DISCONNECTED {why}"));
        let mut want = json!({"op": "failed", "id": 4, "code": code});
        if let Some(h) = heard {
            want["heard"] = h.into();
        }
        assert_eq!(told(&outs), [want], "{why}");
    }
}

#[test]
fn the_next_call_waits_for_data2gs_own_identification() {
    let mut rig = Rig::connected();
    rig.host(&json!({"op": "disconnect", "id": 1, "link": "m1"}));
    rig.modem("OK");
    rig.modem("DISCONNECTED CLIENT");
    let outs = rig.host(&json!({"op": "connect", "id": 2, "remote": "N1CALL-10"}));
    assert_eq!(told(&outs), [json!({"op": "ok", "id": 2})]);
    assert_eq!(
        asked(&outs),
        Vec::<String>::new(),
        "Data2G's ID frame, 2.5 s after the close, would key over the answer"
    );
    assert_eq!(asked(&rig.later(4000)), Vec::<String>::new());
    assert_eq!(asked(&rig.modem("PTT ON")), Vec::<String>::new());
    assert_eq!(asked(&rig.later(2000)), Vec::<String>::new());
    assert_eq!(asked(&rig.modem("PTT OFF")), ["CONNECT KK4ODA N1CALL-10"]);
}

#[test]
fn a_call_goes_when_no_identification_comes() {
    let mut rig = Rig::connected();
    rig.modem("DISCONNECTED PEER");
    rig.host(&json!({"op": "connect", "id": 2, "remote": "N1CALL-10"}));
    assert_eq!(asked(&rig.later(14_000)), Vec::<String>::new());
    assert_eq!(asked(&rig.later(1000)), ["CONNECT KK4ODA N1CALL-10"]);
}

#[test]
fn an_aborted_link_ends_with_a_disc_the_other_station_hears() {
    let mut rig = Rig::connected();
    let data = rpmi::base64::encode(&[7; 100]);
    rig.host(&json!({"op": "send", "link": "m1", "data": data}));
    let outs = rig.host(&json!({"op": "abort", "id": 1, "link": "m1"}));
    // Data2G's ABORT sends nothing: the other station would wait out its link timeout
    assert_eq!(asked(&outs), ["CLEANTXBUFFER", "DISCONNECT"]);
    assert_eq!(
        told(&outs),
        [
            json!({"op": "ok", "id": 1}),
            json!({"op": "disconnected", "link": "m1", "reason": "local"})
        ],
        "the host's link ends now"
    );
    assert_eq!(rig.modem("CLEANTXBUFFER OK 0 100 0 0"), Vec::<Out>::new());
    assert_eq!(rig.modem("OK"), Vec::<Out>::new());
    // no call until Data2G has ended the session and identified after it
    let outs = rig.host(&json!({"op": "connect", "id": 2, "remote": "N1CALL-10"}));
    assert_eq!(asked(&outs), Vec::<String>::new());
    assert_eq!(told(&rig.modem("PTT ON")), Vec::<Value>::new());
    assert_eq!(
        asked(&rig.modem("PTT OFF")),
        Vec::<String>::new(),
        "that was the DISC"
    );
    assert_eq!(told(&rig.modem("DISCONNECTED CLIENT")), Vec::<Value>::new());
    assert_eq!(asked(&rig.later(2500)), Vec::<String>::new());
    rig.modem("PTT ON");
    assert_eq!(asked(&rig.modem("PTT OFF")), ["CONNECT KK4ODA N1CALL-10"]);
}

#[test]
fn a_disc_never_answered_is_let_go_with_abort() {
    let mut rig = Rig::connected();
    rig.host(&json!({"op": "abort", "id": 1, "link": "m1"}));
    rig.modem("CLEANTXBUFFER BUFFEREMPTY");
    rig.modem("OK");
    assert_eq!(asked(&rig.later(59_000)), Vec::<String>::new());
    assert_eq!(asked(&rig.later(1000)), ["ABORT"]);
}

#[test]
fn a_host_that_leaves_mid_link_is_settled_once_the_session_has_ended() {
    let mut rig = Rig::connected();
    let outs = rig.bridge.host_left();
    assert_eq!(asked(&outs), ["CLEANTXBUFFER", "DISCONNECT"]);
    rig.modem("CLEANTXBUFFER BUFFEREMPTY");
    rig.modem("OK");
    assert!(!rig.bridge.settled(), "the session is still ending");
    rig.modem("DISCONNECTED CLIENT");
    assert!(!rig.bridge.settled(), "Data2G identifies after it");
    rig.modem("PTT ON");
    rig.modem("PTT OFF");
    assert!(rig.bridge.settled());
}

#[test]
fn an_aborted_call_is_data2gs_abort() {
    let mut rig = Rig::with(&["KK4ODA"]);
    rig.host(&json!({"op": "connect", "id": 3, "remote": "N1CALL-10"}));
    rig.modem("OK");
    let outs = rig.host(&json!({"op": "abort", "id": 4}));
    assert_eq!(asked(&outs), ["ABORT"]);
    let outs = rig.modem("DISCONNECTED ABORT");
    assert_eq!(
        told(&outs),
        [json!({"op": "failed", "id": 3, "code": "aborted"})]
    );
    rig.modem("OK");
    // nothing was on the air to identify for
    let outs = rig.host(&json!({"op": "connect", "id": 5, "remote": "N1CALL-10"}));
    assert_eq!(
        [asked(&outs), asked(&rig.later(1500))].concat(),
        ["CONNECT KK4ODA N1CALL-10"],
        "after the second in which a late DISCONNECTED may come"
    );
}

#[test]
fn the_strength_heard_is_asked_every_ten_seconds_of_a_link() {
    let mut rig = Rig::connected();
    assert_eq!(asked(&rig.later(9000)), Vec::<String>::new());
    assert_eq!(asked(&rig.later(1000)), ["SN"]);
    // no frame of the session's heard yet: nothing to tell, and the next command is still answered
    assert_eq!(rig.modem("WRONG"), Vec::<Out>::new());
    assert_eq!(asked(&rig.later(5000)), Vec::<String>::new());
    assert_eq!(asked(&rig.later(5000)), ["SN"]);
    let outs = rig.modem("SN 12.4");
    assert_eq!(
        told(&outs),
        [json!({"op": "quality", "link": "m1", "snr_db": 12.4})]
    );
    rig.host(&json!({"op": "disconnect", "id": 1, "link": "m1"}));
    let outs = rig.modem("OK");
    assert_eq!(told(&outs), Vec::<Value>::new(), "the OK is DISCONNECT's");
    rig.modem("DISCONNECTED CLIENT");
    assert_eq!(
        asked(&rig.later(20_000)),
        Vec::<String>::new(),
        "no link, no SN"
    );
}

#[test]
fn a_beacon_is_a_cq_frame_known_by_its_keying() {
    let mut rig = Rig::with(&["KK4ODA"]);
    let outs = rig.host(&json!({"op": "beacon", "id": 3, "ref": "b1"}));
    assert_eq!(asked(&outs), ["CQFRAME KK4ODA 2300"]);
    rig.modem("OK");
    assert_eq!(told(&rig.modem("PTT ON")), Vec::<Value>::new());
    assert_eq!(
        told(&rig.modem("PTT OFF")),
        [json!({"op": "beacon-sent", "sent": true, "ref": "b1"})]
    );
}

#[test]
fn a_cq_frame_heard_is_a_station_heard() {
    let mut rig = Rig::with(&["KK4ODA"]);
    let outs = rig.modem("CQFRAME W1AW 500");
    assert_eq!(
        told(&outs),
        [json!({"op": "heard", "callsign": "W1AW", "kind": "beacon", "bandwidth": 500})]
    );
    let outs = rig.host(&json!({"op": "stations", "id": 9}));
    assert_eq!(
        told(&outs)[0]["stations"],
        json!([{"callsign": "W1AW", "kind": "beacon", "bandwidth": 500}])
    );
}

#[test]
fn a_call_lasts_as_long_as_the_host_asks_through_retries() {
    // RP-4 1.11.0 §9.7: a scanning gateway asks callers to keep trying `scan_s` seconds. Data2G's
    // own six tries last 63 s (1.0.0-beta1), so 49 s needs nothing said
    let mut rig = Rig::with(&["KK4ODA"]);
    let outs = rig.host(&json!({"op": "connect", "id": 10, "remote": "N1CALL-10", "call_s": 49}));
    assert_eq!(asked(&outs), ["CONNECT KK4ODA N1CALL-10"]);

    // 90 s: eight retries, the last starting at least 98 s after the first
    let mut rig = Rig::with(&["KK4ODA"]);
    let outs = rig.host(&json!({"op": "connect", "id": 10, "remote": "N1CALL-10", "call_s": 90}));
    assert_eq!(asked(&outs), ["RETRIES 8"]);
    assert_eq!(told(&outs), [json!({"op": "ok", "id": 10})]);
    assert_eq!(asked(&rig.modem("OK")), ["CONNECT KK4ODA N1CALL-10"]);
    rig.modem("OK");
    rig.modem("DISCONNECTED NO_ANSWER");
    // the next call, with no `call_s`, goes back to Data2G's own; then the same is not said again
    let outs = rig.later(2000);
    assert!(asked(&outs).is_empty(), "{outs:?}");
    let outs = rig.host(&json!({"op": "connect", "id": 11, "remote": "N1CALL-10"}));
    assert_eq!(asked(&outs), ["RETRIES 5"]);
    assert_eq!(asked(&rig.modem("OK")), ["CONNECT KK4ODA N1CALL-10"]);
    rig.modem("OK");
    rig.modem("DISCONNECTED NO_ANSWER");
    rig.later(2000);
    let outs = rig.host(&json!({"op": "connect", "id": 12, "remote": "N1CALL-10"}));
    assert_eq!(asked(&outs), ["CONNECT KK4ODA N1CALL-10"]);

    // a Data2G without RETRIES: the call goes on with its own tries
    let mut rig = Rig::with(&["KK4ODA"]);
    let outs = rig.host(&json!({"op": "connect", "id": 10, "remote": "N1CALL-10", "call_s": 300}));
    assert_eq!(asked(&outs), ["RETRIES 20"]);
    assert_eq!(asked(&rig.modem("WRONG")), ["CONNECT KK4ODA N1CALL-10"]);
}
