// SPDX-License-Identifier: MIT OR Apache-2.0
//! A whole exchange with a stand-in RMS Packet gateway over AX.25 connected mode, on a simulated
//! 1200 bit/s channel that loses frames. The channel keeps its own clock, which moves only when
//! both stations wait, so a session of minutes on the air runs in a moment.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use aether_packet::afsk;
use aether_packet::connected::Config;
use radiopost_winlink::exchange::Account;
use radiopost_winlink::lzhuf;
use radiopost_winlink::mailbox::{Folder, Mailbox};
use radiopost_winlink::message::{Draft, Message};
use radiopost_winlink::packet::{self, PacketStream, Tnc};

const BIT_RATE: f64 = 1200.0;
const TXDELAY_S: f64 = 0.3;

struct Station {
    inbox: VecDeque<(f64, Vec<u8>)>,
    waiting: Option<f64>,
    gone: bool,
}

struct World {
    now: f64,
    busy_until: f64,
    stations: [Station; 2],
    loss: f64,
    /// With a value, every frame crosses the phone's own 1200 Bd AFSK modem through white
    /// noise at this SNR in 3 kHz, and arrives only if the receiver decodes it.
    snr_db: Option<f64>,
    draws: u64,
    sent: usize,
    lost: usize,
}

impl World {
    fn draw(&mut self) -> f64 {
        self.draws = self.draws.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.draws;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        #[allow(clippy::cast_precision_loss, reason = "a fraction from 53 bits")]
        let f = (z >> 11) as f64 / (1u64 << 53) as f64;
        f
    }

    /// One normal draw (Box–Muller).
    fn normal(&mut self) -> f64 {
        let u = self.draw().max(f64::MIN_POSITIVE);
        let v = self.draw();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }

    /// Whether `frame` crosses the air: drawn against the loss, or through the AFSK modem.
    fn crosses(&mut self, frame: &[u8]) -> bool {
        let Some(snr_db) = self.snr_db else {
            return self.draw() >= self.loss;
        };
        let rate = afsk::DEMOD_RATE;
        // a unit sine carries 1/2; white noise of variance σ² puts half of it in 3 kHz of 6
        let sigma = 10f64.powf(-snr_db / 20.0);
        let mut audio = vec![0.0; rate as usize / 4];
        audio.extend(afsk::modulate(&[frame.to_vec()], rate, 32, 4, 1.0));
        audio.extend(vec![0.0; rate as usize / 4]);
        for x in &mut audio {
            *x += sigma * self.normal();
        }
        afsk::demodulate(&audio, rate)
            .unwrap()
            .iter()
            .any(|h| h.frame == frame)
    }

    /// Move the clock once every station still here waits.
    fn advance(&mut self) {
        let mut next = f64::INFINITY;
        for s in &self.stations {
            if s.gone {
                continue;
            }
            let Some(until) = s.waiting else { return };
            next = next.min(until);
            if let Some((t, _)) = s.inbox.front() {
                next = next.min(*t);
            }
        }
        if next.is_finite() && next > self.now {
            self.now = next;
        }
    }
}

#[derive(Clone)]
struct Air(Arc<(Mutex<World>, Condvar)>);

struct SimTnc {
    air: Air,
    me: usize,
}

impl Tnc for SimTnc {
    fn send(&mut self, frame: &[u8]) -> io::Result<()> {
        let (lock, cv) = &*self.air.0;
        let mut w = lock.lock().unwrap();
        #[allow(clippy::cast_precision_loss, reason = "a frame's length")]
        let air_s = (frame.len() + 4) as f64 * 8.0 / BIT_RATE;
        let start = w.now.max(w.busy_until) + TXDELAY_S;
        let end = start + air_s;
        w.busy_until = end;
        w.sent += 1;
        if w.crosses(frame) {
            let other = 1 - self.me;
            w.stations[other].inbox.push_back((end, frame.to_vec()));
        } else {
            w.lost += 1;
        }
        cv.notify_all();
        Ok(())
    }

    fn receive(&mut self, until: f64) -> io::Result<Option<Vec<u8>>> {
        let (lock, cv) = &*self.air.0;
        let mut w = lock.lock().unwrap();
        loop {
            let now = w.now;
            let me = &mut w.stations[self.me];
            if me.inbox.front().is_some_and(|(t, _)| *t <= now) {
                me.waiting = None;
                return Ok(me.inbox.pop_front().map(|(_, f)| f));
            }
            if now >= until {
                me.waiting = None;
                return Ok(None);
            }
            me.waiting = Some(until);
            w.advance();
            if w.now > now {
                cv.notify_all();
                continue;
            }
            w = cv.wait(w).unwrap();
        }
    }

    fn now(&self) -> f64 {
        self.air.0.0.lock().unwrap().now
    }
}

impl Drop for SimTnc {
    fn drop(&mut self) {
        let (lock, cv) = &*self.air.0;
        let mut w = lock.lock().unwrap();
        w.stations[self.me].gone = true;
        w.stations[self.me].waiting = None;
        w.advance();
        cv.notify_all();
    }
}

fn air(loss: f64, snr_db: Option<f64>, seed: u64) -> Air {
    let station = || Station {
        inbox: VecDeque::new(),
        waiting: None,
        gone: false,
    };
    Air(Arc::new((
        Mutex::new(World {
            now: 0.0,
            busy_until: 0.0,
            stations: [station(), station()],
            loss,
            snr_db,
            draws: seed,
            sent: 0,
            lost: 0,
        }),
        Condvar::new(),
    )))
}

fn read_until(
    s: &mut impl Read,
    buf: &mut Vec<u8>,
    done: impl Fn(&[u8]) -> Option<usize>,
) -> Vec<u8> {
    let mut chunk = [0u8; 512];
    loop {
        if let Some(end) = done(buf) {
            return buf.drain(..end).collect();
        }
        let n = s.read(&mut chunk).unwrap();
        assert!(n > 0, "the client closed early");
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn line_ending_with(tail: &'static [u8]) -> impl Fn(&[u8]) -> Option<usize> {
    move |b: &[u8]| {
        b.windows(tail.len())
            .position(|w| w == tail)
            .map(|i| i + tail.len())
    }
}

fn transfer_end(b: &[u8]) -> Option<usize> {
    if b.len() < 2 {
        return None;
    }
    let mut at = 2 + usize::from(b[1]);
    loop {
        match b.get(at)? {
            2 => at += 2 + usize::from(*b.get(at + 1)?),
            4 => return (b.len() >= at + 2).then_some(at + 2),
            x => panic!("unexpected byte {x}"),
        }
    }
}

fn transfer(title: &str, packed: &[u8]) -> Vec<u8> {
    let mut out = vec![1, u8::try_from(title.len() + 3).unwrap()];
    out.extend_from_slice(title.as_bytes());
    out.extend_from_slice(b"\x000\x00");
    let mut sum: u32 = 0;
    for c in packed.chunks(125) {
        out.push(2);
        out.push(u8::try_from(c.len()).unwrap());
        out.extend_from_slice(c);
        sum = c.iter().fold(sum, |s, &b| s.wrapping_add(u32::from(b)));
    }
    out.push(4);
    out.push(sum.wrapping_neg().to_le_bytes()[0]);
    out
}

fn draft(mid: &str, from: &str, to: &str, subject: &str, body: &str) -> Message {
    Message::from_draft(&Draft {
        mid: mid.into(),
        from: from.into(),
        to: vec![to.into()],
        subject: subject.into(),
        body: body.into(),
        date: "2026/12/22 12:00".into(),
        ..Draft::default()
    })
    .unwrap()
}

/// Lines of words that compress about as ordinary mail does.
fn text(seed: u64, lines: usize) -> String {
    const WORDS: [&str; 16] = [
        "net", "shelter", "water", "radio", "county", "report", "road", "power", "north",
        "station", "needs", "open", "closed", "supplies", "team", "hospital",
    ];
    let mut x = seed;
    let mut out = String::new();
    for i in 0..lines {
        write!(out, "{i:03}").unwrap();
        for _ in 0..8 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            out.push(' ');
            out.push_str(WORDS[usize::try_from(x >> 60).unwrap()]);
        }
        out.push_str("\r\n");
    }
    out
}

/// The gateway's side: greet, take the client's message, offer one, and end.
fn gateway(tnc: SimTnc, incoming: &[u8]) -> Vec<u8> {
    let mut s = PacketStream::accept(tnc, "WD5EMA-10", Config::default()).unwrap();
    assert_eq!(s.peer().as_deref(), Some("KK4ODA"));
    let mut buf = Vec::new();
    s.write_all(b"[WL2K-5.0-B2FWIHJM$]\r;PQ: 23753528\rWD5EMA-10 >\r")
        .unwrap();
    let hello = read_until(&mut s, &mut buf, line_ending_with(b"F> "));
    let hello = String::from_utf8(hello).unwrap();
    assert!(hello.contains(";PR: 72768415\r"), "{hello}");
    assert!(hello.contains("FC EM OUT000000001 "), "{hello}");
    let _check = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
    s.write_all(b"FS +\r").unwrap();
    let sent = read_until(&mut s, &mut buf, transfer_end);
    let mut packed = Vec::new();
    let mut at = 2 + usize::from(sent[1]);
    while sent[at] == 2 {
        let n = usize::from(sent[at + 1]);
        packed.extend_from_slice(&sent[at + 2..at + 2 + n]);
        at += 2 + n;
    }
    let got = lzhuf::decompress(&packed, 1 << 20).unwrap();
    let packed = lzhuf::compress(incoming);
    let offer = format!("FC EM IN0000000001 {} {} 0\r", incoming.len(), packed.len());
    let sum = offer
        .bytes()
        .fold(0u32, |a, b| a.wrapping_add(u32::from(b)));
    s.write_all(offer.as_bytes()).unwrap();
    s.write_all(format!("F> {:02X}\r", sum.wrapping_neg() & 0xff).as_bytes())
        .unwrap();
    let answer = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
    assert_eq!(answer, b"FS +\r");
    s.write_all(&transfer("Coming in", &packed)).unwrap();
    let ff = read_until(&mut s, &mut buf, line_ending_with(b"\r"));
    assert_eq!(ff, b"FF\r");
    s.write_all(b"FQ\r").unwrap();
    s.close().unwrap();
    got
}

/// One exchange; the air's clock at its end and the frames sent and lost.
fn exchange(loss_percent: u32, snr_db: Option<f64>, seed: u64) -> (f64, usize, usize) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "rp-winlink-packet-{}-{seed}-{}-{}",
        std::process::id(),
        loss_percent,
        snr_db.map_or(0, f64::to_bits)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mailbox = Mailbox::open(&dir, "KK4ODA").unwrap();
    let body = text(1, 60);
    let outgoing = draft(
        "OUT000000001",
        "KK4ODA",
        "w1aw@example.org",
        "Going out",
        &body,
    );
    mailbox.put(Folder::Out, &outgoing).unwrap();
    let body = text(2, 60);
    let incoming = draft("IN0000000001", "W1AW", "KK4ODA", "Coming in", &body);
    let incoming_bytes = incoming.to_bytes();

    let air = air(f64::from(loss_percent) / 100.0, snr_db, seed);
    let theirs = SimTnc {
        air: air.clone(),
        me: 1,
    };
    let server = thread::spawn(move || gateway(theirs, &incoming_bytes));
    let account = Account {
        callsign: "KK4ODA".into(),
        password: Some("FOOBAR".into()),
        locator: "EM73WT".into(),
        agent: ("RadioPost".into(), "0.5.0".into()),
    };
    let mine = SimTnc {
        air: air.clone(),
        me: 0,
    };
    let report = packet::with_rms_packet(
        mine,
        &mailbox,
        &account,
        "WD5EMA-10",
        &[],
        Config::default(),
        |_| {},
    )
    .unwrap();
    let delivered = server.join().unwrap();
    assert_eq!(delivered, outgoing.to_bytes());
    assert_eq!(report.sent, ["OUT000000001"]);
    assert_eq!(report.received, ["IN0000000001"]);
    let out = mailbox.list(Folder::Out).unwrap();
    assert!(out.is_empty(), "left in the outbox: {out:?}");
    assert_eq!(mailbox.get(Folder::In, "IN0000000001").unwrap(), incoming);
    std::fs::remove_dir_all(dir).unwrap();
    let w = air.0.0.lock().unwrap();
    (w.now, w.sent, w.lost)
}

#[test]
fn an_exchange_crosses_a_clean_channel() {
    let (t, sent, _) = exchange(0, None, 1);
    eprintln!("clean: {t:.0} s, {sent} frames");
    assert!(t < 200.0, "took {t:.0} s");
}

#[test]
fn an_exchange_crosses_a_channel_that_loses_frames() {
    let mut lost_all = 0;
    for seed in 1..=6 {
        let (t, sent, lost) = exchange(15, None, seed);
        eprintln!("15 % loss, seed {seed}: {t:.0} s, {lost} of {sent} frames lost");
        lost_all += lost;
    }
    assert!(lost_all > 10, "{lost_all} frames lost in all");
}

#[test]
fn a_call_nobody_answers_fails_plainly() {
    let air = air(0.0, None, 1);
    drop(SimTnc {
        air: air.clone(),
        me: 1,
    });
    let mine = SimTnc { air, me: 0 };
    let Err(e) = PacketStream::connect(mine, "KK4ODA", "WD5EMA-10", &[], Config::default()) else {
        panic!("connected to nobody");
    };
    assert_eq!(e.kind(), io::ErrorKind::TimedOut, "{e}");
}

/// The phone's own AFSK modem (W4) carries a whole check: at 8 dB a 128-byte frame is lost now
/// and then, and the link sends it again.
#[test]
fn an_exchange_crosses_the_phones_afsk_modem() {
    let (t, sent, lost) = exchange(0, Some(8.0), 1);
    eprintln!("AFSK at 8 dB: {t:.0} s, {lost} of {sent} frames lost");
    assert!(t < 120.0, "took {t:.0} s");
}

/// 1200 Bd AFSK falls off a cliff: on 2026-12-22, 0 frames of 34 lost at 10 dB, 0–1 of 34–41
/// at 8, 181–216 of 375–448 at 6 (523–697 s), and the link gave up at 5.
#[test]
#[ignore = "a bench: prints each SNR's time and frames lost"]
fn bench_the_afsk_modem() {
    for snr in [12.0, 10.0, 8.0, 7.0, 6.0] {
        for seed in 1..=3 {
            let (t, sent, lost) = exchange(0, Some(snr), seed);
            eprintln!("{snr} dB, seed {seed}: {t:.0} s, {lost} of {sent} frames lost");
        }
    }
}
