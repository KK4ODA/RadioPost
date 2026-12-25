// SPDX-License-Identifier: MIT OR Apache-2.0
//! RadioPost's conformance tester (`docs/design/01-conformance.md`): it plays the other side of the
//! protocols against a program and says, test by test, whether the program did what the
//! specifications require, and where it did not.
//!
//! It holds the client's tests C-01 to C-08, C-11 and C-12 ([`client`]), run through the
//! tester's own RPMI adapter ([`harness::TestAdapter`]); the gateway's G-01 to G-05 and G-07 to
//! G-09 ([`gateway`]), with the tester's own post office behind ([`office`]); the post office's
//! P-01 to P-10 ([`postoffice`]); and the modem adapter's A-01 to A-04 ([`adapter`]).

pub mod adapter;
pub mod applications;
pub mod client;
pub mod forwarding;
pub mod gateway;
pub mod harness;
pub mod mailserver;
pub mod office;
pub mod postoffice;

use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value as Json, json};

/// The test post office keys of `vectors/keys.json`, built in: their private halves are published,
/// so they are never real keys.
pub const KEYS_JSON: &str = include_str!("../../../vectors/keys.json");

/// The RPMI lines an adapter reads, and its answers (`vectors/rpmi-lines.json`).
pub const RPMI_LINES_JSON: &str = include_str!("../../../vectors/rpmi-lines.json");
/// The door's cases (`vectors/email-door.json`), for P-08.
pub const EMAIL_DOOR_JSON: &str = include_str!("../../../vectors/email-door.json");
/// Emails and the messages they make (`vectors/email-in.json`), for P-09.
pub const EMAIL_IN_JSON: &str = include_str!("../../../vectors/email-in.json");
/// `session-01`, which A-04 carries between two instances of an adapter.
pub const SESSION_01_JSON: &str = include_str!("../../../vectors/session-01.json");

/// One test's verdict.
pub struct Verdict {
    /// Its ID (`C-01`).
    pub id: &'static str,
    /// What it checks, with its sections.
    pub checks: &'static str,
    /// `Some(true)` passed, `Some(false)` failed, `None` skipped.
    pub passed: Option<bool>,
    /// Why it failed or was skipped, in a sentence or two.
    pub why: String,
    /// What crossed between the tester and the program.
    pub transcript: Vec<String>,
    /// How long it took.
    pub seconds: f64,
}

/// A test of the client role.
pub struct ClientTest {
    /// Its ID.
    pub id: &'static str,
    /// What it checks.
    pub checks: &'static str,
    /// It takes minutes: run only when asked.
    pub slow: bool,
    run: fn(&mut client::Run<'_>, &mut Vec<String>) -> harness::Outcome,
}

/// The client's tests, in order.
pub const CLIENT_TESTS: &[ClientTest] = &[
    ClientTest {
        id: "C-01",
        checks: "An ordinary session: HELLO signed, offers, MSG pieces, RECEIPT, REQUEST, DONE, the hang-up (RP-3 §3, §5, §8)",
        slow: false,
        run: |r, t| r.c01(t),
    },
    ClientTest {
        id: "C-02",
        checks: "A challenge answered with AUTH (RP-3 §5.3, RP-1 §6.1)",
        slow: false,
        run: |r, t| r.c02(t),
    },
    ClientTest {
        id: "C-03",
        checks: "The credential by hash, then in full when asked (RP-3 §5.1, §5.8)",
        slow: false,
        run: |r, t| r.c03(t),
    },
    ClientTest {
        id: "C-04",
        checks: "An upload and a download broken and resumed, through the same gateway and another (RP-3 §7)",
        slow: false,
        run: |r, t| r.c04(t),
    },
    ClientTest {
        id: "C-05",
        checks: "Offers declined and messages failed: nothing sent that was not accepted (RP-3 §5.2, §5.4, §5.9)",
        slow: false,
        run: |r, t| r.c05(t),
    },
    ClientTest {
        id: "C-06",
        checks: "Bad frames answered ERROR malformed or too-large, and the session ended (RP-3 §2, §4)",
        slow: false,
        run: |r, t| r.c06(t),
    },
    ClientTest {
        id: "C-07",
        checks: "Calling a station: its proof checked first, a bad one refused (RP-3 §10, RP-1 §6.5)",
        slow: false,
        run: |r, t| r.c07(t),
    },
    ClientTest {
        id: "C-08",
        checks: "Called by a station: its own proof given, only mail for its account taken (RP-3 §10)",
        slow: false,
        run: |r, t| r.c08(t),
    },
    ClientTest {
        id: "C-09",
        checks: "Mail a cut-off gateway took: kept as queued, offered again, sent once an online gateway confirms it (RP-7 §3.6)",
        slow: false,
        run: |r, t| r.c09(t),
    },
    ClientTest {
        id: "C-10",
        checks: "Local mail at a cut-off gateway: listed with serial 0, asked for by content ID, taken without a serial (RP-3 §5.6, RP-7 §4.4)",
        slow: false,
        run: |r, t| r.c10(t),
    },
    ClientTest {
        id: "C-12",
        checks: "A station-to-station session reported to the post office with both proofs (RP-5 §6.6)",
        slow: false,
        run: |r, t| r.c12(t),
    },
    ClientTest {
        id: "C-11",
        checks: "300 seconds of nothing end the session, and the caller hangs up (RP-3 §8)",
        slow: true,
        run: |r, t| r.c11(t),
    },
];

/// A test of the gateway role.
pub struct GatewayTest {
    /// Its ID.
    pub id: &'static str,
    /// What it checks.
    pub checks: &'static str,
    run: fn(&mut gateway::Run<'_>, &mut Vec<String>, bool) -> harness::Outcome,
    /// It waits for windows: run with `--slow`, or when named.
    pub slow: bool,
}

/// The gateway's tests, in order (Phase 2: a gateway online; Phase 3: G-03, G-05 and G-06;
/// Phase 4: F-01 to F-06, a forwarding gateway).
pub const GATEWAY_TESTS: &[GatewayTest] = &[
    GatewayTest {
        id: "G-01",
        checks: "An online session: the post office asked while the link turns around, WELCOME, mail both ways, pickups reported, the session closed (RP-3 §9, RP-5 §5.2–§5.7)",
        run: |r, t, _| r.g01(t),
        slow: false,
    },
    GatewayTest {
        id: "G-02",
        checks: "Credentials and statements refused in order, each with its code; a skewed clock or a replay answered with a challenge (RP-1 §5, §6.3, RP-3 §5.9)",
        run: |r, t, _| r.g02(t),
        slow: false,
    },
    GatewayTest {
        id: "G-03",
        checks: "Offline: callers checked with the keys and revocation lists it holds, copies served, the queue kept, the session reported when the Internet returns (RP-1 §7.3, RP-3 §9, RP-5 §5.6, §5.8, RP-7 §3.6)",
        run: |r, t, _| r.g03(t),
        slow: false,
    },
    GatewayTest {
        id: "G-04",
        checks: "A download resumed at another gateway, an upload at the same one (RP-3 §7)",
        run: |r, t, _| r.g04(t),
        slow: false,
    },
    GatewayTest {
        id: "G-05",
        checks: "Third-party mail held back from a station abroad, with a NOTICE (RP-6 §5.1)",
        run: |r, t, _| r.g05(t),
        slow: false,
    },
    GatewayTest {
        id: "G-06",
        checks: "Local delivery while cut off: mail for a local user listed with serial 0, sent by content ID without a serial, the pickup reported (RP-7 §4.4, RP-5 §5.6)",
        run: |r, t, _| r.g06(t),
        slow: false,
    },
    GatewayTest {
        id: "G-07",
        checks: "A misbehaving caller: a frame over the limit, an unknown type, a message not accepted, and (--slow) a caller that never hangs up (RP-3 §2, §4, §5.4, §8)",
        run: |r, t, slow| r.g07(t, slow),
        slow: false,
    },
    GatewayTest {
        id: "G-08",
        checks: "A credential renewed by radio (RP-3 §5.8, RP-5 §6.2)",
        run: |r, t, _| r.g08(t),
        slow: false,
    },
    GatewayTest {
        id: "G-09",
        checks: "Post offices found in the DNS it is given, and a blocked one unknown (RP-1 §7.1, §7.3)",
        run: |r, t, _| r.g09(t),
        slow: false,
    },
    GatewayTest {
        id: "G-11",
        checks: "Applications by radio: a code's tag approved at once and asked after, a spent code, a malformed APPLY, a signature for another gateway, and the fifth application within an hour (RP-3 §5.11, §5.12)",
        run: |r, t, _| r.g11(t),
        slow: false,
    },
    GatewayTest {
        id: "G-12",
        checks: "A credential signed by a revoked post office key: refused online, and the new key's welcomed; refused cut off, with what the gateway kept (RP-1 §5, §7.4, §8)",
        run: |r, t, _| r.g12(t),
        slow: false,
    },
    GatewayTest {
        id: "F-01",
        checks: "Cut off, it calls a partner only inside the partner's window, at most three tries a minute apart, not on a busy channel (RP-7 §5)",
        run: |r, t, _| r.f01(t),
        slow: true,
    },
    GatewayTest {
        id: "F-02",
        checks: "Records sent as PROOF and checked: refusals in order with their codes, the record's statement, session and path, the credential by hash once the partner holds it, a taken record forwarded on (RP-7 §3.2–§3.5)",
        run: |r, t, _| r.f02(t),
        slow: false,
    },
    GatewayTest {
        id: "F-03",
        checks: "Placements checked in order, each failure with its code; the good one served as a copy placed ahead; the next call's cursor (RP-7 §2, §4.3)",
        run: |r, t, _| r.f03(t),
        slow: false,
    },
    GatewayTest {
        id: "F-04",
        checks: "Records kept for a partner that reaches the post offices, and sent to one that does not when none opens a window within the hour (RP-7 §6.2)",
        run: |r, t, _| r.f04(t),
        slow: false,
    },
    GatewayTest {
        id: "F-05",
        checks: "Windows published only inside the country's segments, with the channel and occupied band; and (--slow) a partner's window outside them never called in (RP-7 §5, §5.1)",
        run: |r, t, slow| r.f05(t, slow),
        slow: false,
    },
    GatewayTest {
        id: "F-06",
        checks: "Mail offered again at a cut-off gateway: already-have while queued and once passed on, a new message taken (RP-7 §3.5, §3.6)",
        run: |r, t, _| r.f06(t),
        slow: false,
    },
];

/// Runs the gateway's tests, telling `progress` of each verdict as it comes.
///
/// # Errors
///
/// The driver or the test keys cannot be read.
pub fn run_gateway(
    plan: &ClientPlan,
    mut progress: impl FnMut(&Verdict),
) -> Result<Vec<Verdict>, String> {
    let driver = harness::Driver::new(&plan.driver, &plan.bin)?;
    let mut run = gateway::Run {
        driver: &driver,
        offices: harness::PostOffices::from_json(KEYS_JSON)?,
        scratch: plan.scratch.clone(),
    };
    let mut verdicts = Vec::new();
    for t in GATEWAY_TESTS {
        if !wanted(t.id, &plan.only) {
            continue;
        }
        let started = Instant::now();
        let mut transcript = Vec::new();
        let slow = plan.slow || plan.only.iter().any(|o| o.eq_ignore_ascii_case(t.id));
        let (passed, why) = if t.slow && !plan.slow && plan.only.is_empty() {
            (None, "slow: run with --slow".to_owned())
        } else {
            match (t.run)(&mut run, &mut transcript, slow && plan.slow) {
                Ok(()) => (Some(true), String::new()),
                Err(e) => (Some(false), e),
            }
        };
        let v = Verdict {
            id: t.id,
            checks: t.checks,
            passed,
            why,
            transcript,
            seconds: started.elapsed().as_secs_f64(),
        };
        progress(&v);
        verdicts.push(v);
    }
    Ok(verdicts)
}

/// A test of the post office role.
pub struct PostOfficeTest {
    /// Its ID.
    pub id: &'static str,
    /// What it checks.
    pub checks: &'static str,
    run: fn(&mut postoffice::Run<'_>, &mut Vec<String>, bool) -> harness::Outcome,
}

/// The post office's tests, in order (Phase 2; P-05 and P-06, Phase 3).
pub const POST_OFFICE_TESTS: &[PostOfficeTest] = &[
    PostOfficeTest {
        id: "P-01",
        checks: "Its public documents as JWS under its key, and its DNS records (RP-1 §7, RP-5 §4)",
        run: |r, t, _| r.p01(t),
    },
    PostOfficeTest {
        id: "P-02",
        checks: "Logging in and tokens; 401 against 403 (RP-5 §2, §3)",
        run: |r, t, _| r.p02(t),
    },
    PostOfficeTest {
        id: "P-03",
        checks: "Enrollment with a code, and renewal (RP-5 §6.1, §6.2)",
        run: |r, t, _| r.p03(t),
    },
    PostOfficeTest {
        id: "P-04",
        checks: "Sessions: the checks in order, messages taken and refused, pickups, a challenge taken once (RP-5 §5.2–§5.7)",
        run: |r, t, _| r.p04(t),
    },
    PostOfficeTest {
        id: "P-05",
        checks: "Reports of sessions carried offline, checked at their start, one answer each; pickups, local pickups and messages taken (RP-5 §5.6, RP-7 §4.4)",
        run: |r, t, _| r.p05(t),
    },
    PostOfficeTest {
        id: "P-06",
        checks: "Copies placed ahead at a usual gateway that holds them, served once, dropped when picked up; and (--slow) forward items for a cut-off gateway at its route's via, with a placement, dropped when it polls again (RP-5 §5.8, RP-7 §4.1, §4.2)",
        run: |r, t, slow| r.p06(t, slow),
    },
    PostOfficeTest {
        id: "P-07",
        checks: "Station-to-station sessions reported (RP-5 §6.6)",
        run: |r, t, _| r.p07(t),
    },
    PostOfficeTest {
        id: "P-08",
        checks: "The door: each refusal in order, and the accept list (RP-6 §2.1, §2.2)",
        run: |r, t, _| r.p08(t),
    },
    PostOfficeTest {
        id: "P-09",
        checks: "Email to message and back, Radio-Path, the part between post offices, a bounce (RP-6 §2.4, §3, §4)",
        run: |r, t, _| r.p09(t),
    },
    PostOfficeTest {
        id: "P-10",
        checks: "Third-party mail flagged (RP-6 §5.1, RP-5 §5.2)",
        run: |r, t, _| r.p10(t),
    },
];

/// Runs the post office's tests, telling `progress` of each verdict as it comes.
///
/// # Errors
///
/// The driver or the test keys cannot be read.
pub fn run_post_office(
    plan: &ClientPlan,
    mut progress: impl FnMut(&Verdict),
) -> Result<Vec<Verdict>, String> {
    let driver = harness::Driver::new(&plan.driver, &plan.bin)?;
    let mut run = postoffice::Run {
        driver: &driver,
        offices: harness::PostOffices::from_json(KEYS_JSON)?,
        scratch: plan.scratch.clone(),
    };
    let mut verdicts = Vec::new();
    for t in POST_OFFICE_TESTS {
        if !wanted(t.id, &plan.only) {
            continue;
        }
        let started = Instant::now();
        let mut transcript = Vec::new();
        let slow = plan.slow || plan.only.iter().any(|o| o.eq_ignore_ascii_case(t.id));
        let (passed, why) = match (t.run)(&mut run, &mut transcript, slow && plan.slow) {
            Ok(()) => (Some(true), String::new()),
            Err(e) => (Some(false), e),
        };
        let v = Verdict {
            id: t.id,
            checks: t.checks,
            passed,
            why,
            transcript,
            seconds: started.elapsed().as_secs_f64(),
        };
        progress(&v);
        verdicts.push(v);
    }
    Ok(verdicts)
}

/// What to run against a client.
pub struct ClientPlan {
    /// The program's driver file, read.
    pub driver: Json,
    /// The program.
    pub bin: String,
    /// Where each test's home goes.
    pub scratch: PathBuf,
    /// Only these tests, when not empty.
    pub only: Vec<String>,
    /// Run the slow tests too.
    pub slow: bool,
}

fn wanted(id: &str, only: &[String]) -> bool {
    only.is_empty() || only.iter().any(|o| o.eq_ignore_ascii_case(id))
}

/// Runs the client's tests, telling `progress` of each verdict as it comes.
///
/// # Errors
///
/// The driver or the test keys cannot be read.
pub fn run_client(
    plan: &ClientPlan,
    mut progress: impl FnMut(&Verdict),
) -> Result<Vec<Verdict>, String> {
    let driver = harness::Driver::new(&plan.driver, &plan.bin)?;
    let mut run = client::Run {
        driver: &driver,
        offices: harness::PostOffices::from_json(KEYS_JSON)?,
        scratch: plan.scratch.clone(),
    };
    let mut verdicts = Vec::new();
    for t in CLIENT_TESTS {
        if !wanted(t.id, &plan.only) {
            continue;
        }
        let started = Instant::now();
        let mut transcript = Vec::new();
        let (passed, why) = if t.slow && !plan.slow && plan.only.is_empty() {
            (None, "slow: run with --slow".to_owned())
        } else {
            match (t.run)(&mut run, &mut transcript) {
                Ok(()) => (Some(true), String::new()),
                Err(e) => (Some(false), e),
            }
        };
        let v = Verdict {
            id: t.id,
            checks: t.checks,
            passed,
            why,
            transcript,
            seconds: started.elapsed().as_secs_f64(),
        };
        progress(&v);
        verdicts.push(v);
    }
    Ok(verdicts)
}

/// The summary in JSON (the outline's §4).
#[must_use]
pub fn summary(role: &str, program: &str, verdicts: &[Verdict]) -> Json {
    let tests: Vec<Json> = verdicts
        .iter()
        .map(|v| {
            json!({
                "id": v.id,
                "checks": v.checks,
                "result": match v.passed {
                    Some(true) => "pass",
                    Some(false) => "fail",
                    None => "skipped",
                },
                "why": v.why,
                "seconds": (v.seconds * 10.0).round() / 10.0,
                "transcript": v.transcript,
            })
        })
        .collect();
    json!({
        "tester": format!("radiopost-tester {}", env!("CARGO_PKG_VERSION")),
        "role": role,
        "program": program,
        "passed": verdicts.iter().all(|v| v.passed != Some(false)),
        "tests": tests,
    })
}
