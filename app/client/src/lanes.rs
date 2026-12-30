// SPDX-License-Identifier: MIT OR Apache-2.0
//! The panel's requests in lanes. The panel had answered one request at a time, so a request that
//! took seconds (the Gateways page's list, worked out over the terrain and the HF predictions)
//! held every click behind it: on 2026-12-30 KK4ODA picked a gateway, a channel and Call, and the
//! three reached Aether together, 235 ms apart, after the window had looked dead for 5 to 10 s.
//!
//! Each request now runs on a thread of its own. Those that were safe only because nothing ran
//! beside them take a turn in a lane, in the order the panel received them: what uses the modem
//! (a tune then a call keep their order), the other changes (two writes of the store never
//! interleave), and the views worked out from files (two writes of the learning cache never
//! interleave). The lanes do not wait for each other, and the other reads wait for nothing.

use std::sync::{Condvar, Mutex, PoisonError};

use tiny_http::Method;

/// Which lane a request takes its turn in, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// What uses the modem or the station: a tune, the tuner tone, a call, listening, a beacon.
    Radio,
    /// Every other change (a `POST`).
    Changes,
    /// The reads worked out from files and kept in caches: the gateway list, the terrain, the
    /// chance of a P2P path, what the call records taught.
    Views,
}

/// The `POST`s that use the modem or the station.
const RADIO: &[&str] = &[
    "/api/tune",
    "/api/tone",
    "/api/call",
    "/api/listen",
    "/api/stop",
    "/api/hang-up",
    "/api/beacon",
    "/api/apply-by-radio",
    "/api/asked",
];

/// The `GET`s worked out from files, some of which keep a cache.
const VIEWS: &[&str] = &[
    "/api/gateways",
    "/api/terrain",
    "/api/terrain/path",
    "/api/terrain/hillshade",
    "/api/p2p-chance",
    "/api/learned",
    "/api/attempts",
];

/// The lane of a request to `url` (its path, and any query after `?`).
#[must_use]
pub fn of(method: &Method, url: &str) -> Option<Lane> {
    let path = url.split_once('?').map_or(url, |(p, _)| p);
    if !path.starts_with("/api/") {
        return None;
    }
    match method {
        // a wait the page reports is said at once, whatever the page waits for
        Method::Post if path == "/api/slow" => None,
        Method::Post if RADIO.contains(&path) => Some(Lane::Radio),
        Method::Post => Some(Lane::Changes),
        Method::Get if VIEWS.contains(&path) => Some(Lane::Views),
        _ => None,
    }
}

/// One lane's turns: tickets handed out as requests arrive, served in that order.
#[derive(Default)]
struct Turns {
    /// The next ticket to hand out, and the ticket being served.
    at: Mutex<(u64, u64)>,
    moved: Condvar,
}

/// The three lanes.
#[derive(Default)]
pub struct Lanes {
    radio: Turns,
    changes: Turns,
    views: Turns,
}

/// A place in a lane, taken as the request arrives: [`Lanes::wait`] waits for it.
#[derive(Debug)]
pub struct Ticket {
    lane: Lane,
    n: u64,
}

/// The turn, held while the request runs; the next ticket's when dropped, even by a panic.
pub struct Turn<'a> {
    turns: &'a Turns,
}

impl Lanes {
    fn turns(&self, lane: Lane) -> &Turns {
        match lane {
            Lane::Radio => &self.radio,
            Lane::Changes => &self.changes,
            Lane::Views => &self.views,
        }
    }

    /// A place in `lane`, after every one taken before it.
    pub fn take(&self, lane: Lane) -> Ticket {
        let mut at = self
            .turns(lane)
            .at
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let n = at.0;
        at.0 += 1;
        Ticket { lane, n }
    }

    /// Waits until every ticket before `ticket` has been served.
    pub fn wait(&self, ticket: &Ticket) -> Turn<'_> {
        let turns = self.turns(ticket.lane);
        let mut at = turns.at.lock().unwrap_or_else(PoisonError::into_inner);
        while at.1 != ticket.n {
            at = turns.moved.wait(at).unwrap_or_else(PoisonError::into_inner);
        }
        Turn { turns }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut at = self.turns.at.lock().unwrap_or_else(PoisonError::into_inner);
        at.1 += 1;
        self.turns.moved.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn requests_are_sorted_into_lanes() {
        assert_eq!(of(&Method::Post, "/api/tune"), Some(Lane::Radio));
        assert_eq!(of(&Method::Post, "/api/call"), Some(Lane::Radio));
        assert_eq!(of(&Method::Post, "/api/compose"), Some(Lane::Changes));
        assert_eq!(of(&Method::Get, "/api/gateways?at=5"), Some(Lane::Views));
        assert_eq!(of(&Method::Get, "/api/state"), None);
        assert_eq!(of(&Method::Post, "/api/slow"), None);
        assert_eq!(of(&Method::Get, "/app.js"), None);
    }

    /// A tune taken first and a call taken after run in that order, whichever thread starts
    /// first, and a lane's slow request holds no other lane.
    #[test]
    fn a_lane_keeps_its_order_and_holds_no_other() {
        let lanes = Arc::new(Lanes::default());
        let tune = lanes.take(Lane::Radio);
        let call = lanes.take(Lane::Radio);
        let ran = Arc::new(Mutex::new(Vec::new()));
        let call_runs = {
            let (lanes, ran) = (Arc::clone(&lanes), Arc::clone(&ran));
            std::thread::spawn(move || {
                let _turn = lanes.wait(&call);
                ran.lock().expect("a list").push("call");
            })
        };
        std::thread::sleep(Duration::from_millis(50));
        // a view taken now runs while the tune has not even started
        let view = lanes.take(Lane::Views);
        drop(lanes.wait(&view));
        {
            let _turn = lanes.wait(&tune);
            ran.lock().expect("a list").push("tune");
        }
        call_runs.join().expect("the call");
        assert_eq!(*ran.lock().expect("a list"), ["tune", "call"]);
    }
}
