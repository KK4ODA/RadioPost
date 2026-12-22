// SPDX-License-Identifier: MIT OR Apache-2.0
//! Phase 0's spike: Aether FM's transmitter and receiver, called from the Android app.
//!
//! The app records and plays 48 kHz mono audio through the DigiRig and keys the radio itself;
//! this library turns a beacon into audio, finds and decodes Aether FM frames in what was heard,
//! and times both against real time. Audio crosses the boundary as little-endian 32-bit floats
//! in bytes: Kotlin gets them as one `ByteArray`, not a list of boxed numbers. It renders and reads frames as Aether's FM air does
//! (`aetherd`'s `air/fm.rs`), with none of the daemon: no link, no level calibration.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

use aether_link::frames::{
    BeaconBody, CONNECT_BODY_8_BYTES, DataHeader, DataKind, decode_data, encode_data,
};
use aether_phy_fm::{
    Complex64,
    coding::{Codeword, FRAME_BLOCKS, FrameWord, LADDER},
    control::ControlFrame,
    detect::{self, HOLD_SYMBOLS},
    ladder, level,
    params::VOICE_FRAMES,
    scfde::{Received, SEARCH_S, SPAN, ScFde},
};

uniffi::setup_scaffolding!();

pub mod aprs;
pub mod forms;
pub mod phone;
pub mod radio;
pub mod tnc;
pub mod winlink;

/// The audio rate every function takes and gives, samples a second.
pub const RATE: u32 = 48_000;

fn to_bytes(samples: impl IntoIterator<Item = f32>) -> Vec<u8> {
    samples.into_iter().flat_map(f32::to_le_bytes).collect()
}

fn from_bytes(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

/// What went wrong, in words for the screen.
#[derive(Debug, uniffi::Error)]
pub enum SpikeError {
    /// A beacon or frame that cannot be made.
    Refused { why: String },
}

impl std::fmt::Display for SpikeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused { why } => f.write_str(why),
        }
    }
}

impl std::error::Error for SpikeError {}

fn refused(why: impl ToString) -> SpikeError {
    SpikeError::Refused {
        why: why.to_string(),
    }
}

/// The modem's parts, made once: the SC-FDE numerology and a codeword a rung.
struct Modem {
    sc: ScFde,
    codes: Vec<Codeword>,
}

impl Modem {
    fn new() -> Result<Self, SpikeError> {
        let sc = ScFde::new(VOICE_FRAMES).map_err(refused)?;
        let codes = LADDER
            .iter()
            .map(|&r| Codeword::frame(r, VOICE_FRAMES.data()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(refused)?;
        Ok(Self { sc, codes })
    }

    fn frame_len(&self) -> usize {
        self.sc.length(FRAME_BLOCKS)
    }

    /// The rung a beacon goes at: the slowest that carries a connect frame, as the engine's
    /// `robust_mode` picks on FM.
    fn beacon_rung(&self) -> usize {
        let need = CONNECT_BODY_8_BYTES + 5;
        self.codes
            .iter()
            .position(|c| c.payload_bytes() >= need)
            .unwrap_or(0)
    }

    /// One data frame's audio at unit RMS.
    fn data_audio(&self, rung: usize, payload: &[u8], copy: u8) -> Result<Vec<f64>, SpikeError> {
        let code = &self.codes[rung];
        let mut payload = payload.to_vec();
        payload.resize(code.payload_bytes(), 0);
        let symbols = code.encode_copy(&payload, 0, copy).map_err(refused)?;
        let blocks: Vec<Vec<Complex64>> = symbols
            .chunks(VOICE_FRAMES.data())
            .map(<[_]>::to_vec)
            .collect();
        let word = FrameWord {
            rung: Some(rung),
            copy,
            following: 0,
            relay: false,
        };
        Ok(self.sc.audio(&blocks, Some(word.value())))
    }

    fn beacon_payload(&self, callsign: &str) -> Result<Vec<u8>, SpikeError> {
        let body = BeaconBody {
            callsign: callsign.to_uppercase(),
            bandwidth_hz: None,
            answers: Some(false),
            position: None,
            levels: None,
            chat: false,
        };
        let header = DataHeader {
            kind: DataKind::Beacon,
            seq: 0,
            session: 0,
            piece: None,
        };
        let bytes = body
            .encode()
            .map_err(|_| refused("that callsign will not pack"))?;
        let rung = self.beacon_rung();
        encode_data(&header, &bytes, self.codes[rung].payload_bytes()).map_err(refused)
    }
}

/// A level in dB of full scale as the RMS of the audio, as Aether's FM air sets it.
fn rms_of(level_db: f64) -> f64 {
    std::f64::consts::FRAC_1_SQRT_2 * 10f64.powf(level_db / 20.0)
}

/// The audio of one Aether FM beacon under `callsign`, its middle at `level_db` (0 is a sine at
/// full scale; Aether starts at -6). With `ladder`, the level ladder Aether puts ahead of a
/// beacon goes first, so the far station can judge this station's level.
///
/// # Errors
/// If the callsign cannot be packed.
#[uniffi::export]
pub fn beacon_audio(
    callsign: String,
    level_db: f64,
    with_ladder: bool,
) -> Result<Vec<u8>, SpikeError> {
    let modem = Modem::new()?;
    let payload = modem.beacon_payload(&callsign)?;
    let level_db = level_db.min(0.0);
    let mut audio = Vec::new();
    let mut mid = level_db;
    if with_ladder {
        let levels = level::ladder_levels(level_db, 0.0, level::STEP_DB);
        mid = levels[level::STEPS / 2];
        let offsets: Vec<f64> = levels.iter().map(|l| l - mid).collect();
        audio.extend(ladder::ladder_audio(&offsets, rms_of(mid)));
    }
    let gain = rms_of(mid);
    let frame = modem.data_audio(modem.beacon_rung(), &payload, 0)?;
    audio.extend(frame.iter().map(|s| s * gain));
    Ok(to_bytes(audio.iter().map(|&s| s as f32)))
}

/// A sine of `hz` for `seconds` at `level_db` (0 is full scale), with 10 ms ramps.
#[uniffi::export]
pub fn tone_audio(hz: f64, seconds: f64, level_db: f64) -> Vec<u8> {
    let n = (seconds.max(0.0) * f64::from(RATE)) as usize;
    let amp = 10f64.powf(level_db.min(0.0) / 20.0);
    let ramp = (0.01 * f64::from(RATE)) as usize;
    to_bytes((0..n).map(|i| {
        let edge = i.min(n - 1 - i).min(ramp) as f64 / ramp.max(1) as f64;
        let t = i as f64 / f64::from(RATE);
        (amp * edge * (2.0 * std::f64::consts::PI * hz * t).sin()) as f32
    }))
}

/// A frame the receiver found and read.
#[derive(Debug, Clone, uniffi::Record)]
pub struct HeardFrame {
    /// Seconds since the receiver started where the frame began.
    pub start_s: f64,
    /// Whether it is a control frame (a call's, a session's header or answer).
    pub control: bool,
    /// The rung of a data frame, 0 the most robust.
    pub rung: Option<u32>,
    /// The SNR the receiver read, dB.
    pub snr_db: f64,
    /// How far the preamble stood over the detector's threshold (1 is at it).
    pub confidence: f64,
    /// Whether its codeword decoded.
    pub decoded: bool,
    /// The callsign it names, when it decoded and names one.
    pub callsign: Option<String>,
    /// What it is, in words: "beacon", "data", "control", "probe", ...
    pub kind: String,
    /// Milliseconds the receiver spent reading it out.
    pub decode_ms: f64,
}

struct Found {
    start: usize,
    rho2: f64,
}

struct Inner {
    modem: Modem,
    buffer: Vec<f64>,
    buffer_start: usize,
    scanned_to: usize,
    found: Vec<Found>,
    received: VecDeque<usize>,
    busy_ms: f64,
    heard_s: f64,
}

/// Aether FM's receiver over a stream of 48 kHz audio, as the FM air runs it: find preambles,
/// wait for each frame to be whole, receive it, decode it.
#[derive(uniffi::Object)]
pub struct Receiver {
    inner: Mutex<Inner>,
}

/// The longest stretch of audio kept, samples: room for a frame and the detector's search.
const KEEP: usize = 8 * RATE as usize;

#[uniffi::export]
impl Receiver {
    /// A receiver that has heard nothing.
    ///
    /// # Errors
    /// If the modem's tables do not build (they always do).
    #[uniffi::constructor]
    pub fn new() -> Result<Self, SpikeError> {
        Ok(Self {
            inner: Mutex::new(Inner {
                modem: Modem::new()?,
                buffer: Vec::new(),
                buffer_start: 0,
                scanned_to: 0,
                found: Vec::new(),
                received: VecDeque::new(),
                busy_ms: 0.0,
                heard_s: 0.0,
            }),
        })
    }

    /// Hear the next stretch of audio (little-endian floats); returns every frame now whole and
    /// read.
    pub fn push(&self, samples: Vec<u8>) -> Vec<HeardFrame> {
        let samples = from_bytes(&samples);
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let t0 = Instant::now();
        let out = inner.push(&samples);
        inner.busy_ms += t0.elapsed().as_secs_f64() * 1e3;
        inner.heard_s += samples.len() as f64 / f64::from(RATE);
        out
    }

    /// The receiver's work as a share of the audio's time: 0.1 means it keeps up ten times
    /// over.
    pub fn load(&self) -> f64 {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if inner.heard_s > 0.0 {
            inner.busy_ms / 1e3 / inner.heard_s
        } else {
            0.0
        }
    }
}

impl Inner {
    fn push(&mut self, samples: &[f32]) -> Vec<HeardFrame> {
        self.buffer.extend(samples.iter().map(|&s| f64::from(s)));
        self.scan();
        let heard = self.receive_found();
        // keep the newest KEEP samples, never cutting into a frame still waiting
        if self.buffer.len() > KEEP {
            let mut cut = self.buffer.len() - KEEP;
            if let Some(f) = self.found.iter().map(|f| f.start).min() {
                cut = cut.min(f.saturating_sub(self.buffer_start + RATE as usize));
            }
            self.buffer.drain(..cut);
            self.buffer_start += cut;
        }
        heard
    }

    fn scan(&mut self) {
        let p = VOICE_FRAMES;
        let sc = &self.modem.sc;
        let sps = sc.audio_sps();
        let taps = 2 * SPAN * sps;
        let final_lag = (p.guard + 2 * p.sync + HOLD_SYMBOLS) * sps + taps + sps;
        let edge = HOLD_SYMBOLS * sps + taps;
        let end = self.buffer_start + self.buffer.len();
        let from = self
            .scanned_to
            .saturating_sub(final_lag + edge + sps)
            .max(self.buffer_start);
        if end <= from + final_lag + edge {
            return;
        }
        let window = &self.buffer[from - self.buffer_start..];
        let length = self.modem.frame_len() as f64;
        for d in detect::detect(sc, window, detect::THRESHOLD) {
            if d.start < edge as f64 {
                continue;
            }
            let start = from as f64 + d.start;
            if start + final_lag as f64 > end as f64 {
                continue;
            }
            let known = self
                .found
                .iter()
                .map(|f| f.start as f64)
                .chain(self.received.iter().map(|&s| s as f64))
                .any(|s| (s - start).abs() < length / 2.0);
            if !known {
                self.found.push(Found {
                    start: start.round() as usize,
                    rho2: d.rho2,
                });
            }
        }
        self.scanned_to = end.saturating_sub(final_lag);
    }

    fn receive_found(&mut self) -> Vec<HeardFrame> {
        let end = self.buffer_start + self.buffer.len();
        let length = self.modem.frame_len();
        let search = (SEARCH_S * f64::from(RATE)) as usize;
        let mut waiting = Vec::new();
        let mut heard = Vec::new();
        for f in std::mem::take(&mut self.found) {
            if f.start + length + RATE as usize / 100 > end {
                waiting.push(f);
                continue;
            }
            let t0 = Instant::now();
            let lo = f
                .start
                .saturating_sub(search + 2 * self.modem.sc.audio_sps())
                .max(self.buffer_start);
            let slice = &self.buffer[lo - self.buffer_start..];
            let received = self
                .modem
                .sc
                .receive(slice, (f.start - lo) as f64, FRAME_BLOCKS);
            match received {
                Some(r) => {
                    let at = lo + r.start.max(0.0) as usize;
                    self.received.push_back(at);
                    if let Some(mut frame) = read_out(&self.modem, &r, at, f.rho2) {
                        frame.decode_ms = t0.elapsed().as_secs_f64() * 1e3;
                        heard.push(frame);
                    }
                }
                None if f.start + length + search > end => waiting.push(f),
                None => {}
            }
        }
        self.found = waiting;
        while self.received.len() > 32 {
            self.received.pop_front();
        }
        heard
    }
}

fn read_out(modem: &Modem, r: &Received, at: usize, rho2: f64) -> Option<HeardFrame> {
    let word = FrameWord::of(r.word?)?;
    let control = word.rung.is_none();
    let rung = word.rung.unwrap_or(0);
    let copy = if control { 0 } else { word.copy };
    let data = VOICE_FRAMES.data();
    let symbols: Vec<Complex64> = r.symbols.concat();
    let noise: Vec<f64> = r
        .noise_var
        .iter()
        .flat_map(|&v| std::iter::repeat_n(v, data))
        .take(symbols.len())
        .collect();
    let code = &modem.codes[rung];
    let decoded = code
        .soft(&symbols, &noise, 0, copy, None)
        .ok()
        .and_then(|full| code.decode_soft(&full).ok().flatten());
    let (kind, callsign) = match (&decoded, control) {
        (None, true) => ("control".to_owned(), None),
        (None, false) => ("data".to_owned(), None),
        (Some(p), true) => match ControlFrame::decode(p) {
            Ok(c) => ("control".to_owned(), Some(c.callsign)),
            Err(_) => ("control (unreadable)".to_owned(), None),
        },
        (Some(p), false) => match decode_data(p) {
            Ok((header, body)) => match header.kind {
                DataKind::Beacon => (
                    "beacon".to_owned(),
                    BeaconBody::decode(&body).ok().map(|b| b.callsign),
                ),
                other => (format!("{other:?}").to_lowercase(), None),
            },
            Err(_) => ("data (unreadable)".to_owned(), None),
        },
    };
    Some(HeardFrame {
        start_s: at as f64 / f64::from(RATE),
        control,
        rung: (!control).then_some(rung as u32),
        snr_db: r.snr_db,
        confidence: rho2 / detect::THRESHOLD,
        decoded: decoded.is_some(),
        callsign,
        kind,
        decode_ms: 0.0,
    })
}

/// One rung's line in the benchmark.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BenchLine {
    /// The rung, 0 the most robust.
    pub rung: u32,
    /// Bytes a frame carries there.
    pub bytes: u32,
    /// Frames sent through the receiver.
    pub frames: u32,
    /// Frames decoded.
    pub decoded: u32,
    /// Milliseconds to render one frame.
    pub render_ms: f64,
    /// The receiver's time over the audio's: under 1 keeps up.
    pub load: f64,
}

/// The benchmark: for each rung, `frames` frames at `snr_db` (in the 48 kHz audio's whole
/// band) rendered, noised and fed through the receiver in 20 ms blocks, as the app's recorder
/// hands them over.
#[uniffi::export]
pub fn bench(frames: u32, snr_db: f64) -> Result<Vec<BenchLine>, SpikeError> {
    let modem = Modem::new()?;
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let sigma = rms_of(-6.0) * 10f64.powf(-snr_db / 20.0);
    let gap = vec![0.0f64; RATE as usize / 4];
    let mut lines = Vec::new();
    for rung in 0..modem.codes.len() {
        let bytes = modem.codes[rung].payload_bytes();
        let mut audio: Vec<f64> = gap.clone();
        let mut render_ms = 0.0;
        for k in 0..frames {
            let payload: Vec<u8> = (0..bytes)
                .map(|i| (i as u32 * 31 + k * 7 + 1) as u8)
                .collect();
            let t0 = Instant::now();
            let frame = modem.data_audio(rung, &payload, 0)?;
            render_ms += t0.elapsed().as_secs_f64() * 1e3;
            let gain = rms_of(-6.0);
            audio.extend(frame.iter().map(|s| s * gain));
            audio.extend(&gap);
        }
        audio.extend(vec![0.0; RATE as usize]);
        let samples: Vec<f32> = audio
            .iter()
            .map(|&s| (s + sigma * noise.gauss()) as f32)
            .collect();
        let receiver = Receiver::new()?;
        let mut decoded = 0;
        for block in samples.chunks(RATE as usize / 50) {
            decoded += receiver
                .push(to_bytes(block.iter().copied()))
                .iter()
                .filter(|f| f.decoded)
                .count() as u32;
        }
        lines.push(BenchLine {
            rung: rung as u32,
            bytes: bytes as u32,
            frames,
            decoded,
            render_ms: render_ms / f64::from(frames.max(1)),
            load: receiver.load(),
        });
    }
    Ok(lines)
}

/// The library's version and the Aether commit it is built from.
#[uniffi::export]
pub fn about() -> String {
    format!(
        "radiopost-android {} (Aether FM at a43246b6), frame {:.3} s",
        env!("CARGO_PKG_VERSION"),
        Modem::new()
            .map(|m| m.frame_len() as f64 / f64::from(RATE))
            .unwrap_or(0.0)
    )
}

/// White Gaussian noise from SplitMix64 and Box-Muller: the benchmark repeats.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    fn gauss(&mut self) -> f64 {
        let (u, v) = (self.next(), self.next());
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beacon_is_heard_back_with_its_callsign() {
        let mut audio = vec![0.0f32; RATE as usize];
        audio.extend(from_bytes(
            &beacon_audio("kk4oda-7".into(), -6.0, true).unwrap(),
        ));
        audio.extend(vec![0.0f32; RATE as usize]);
        let rx = Receiver::new().unwrap();
        let mut heard = Vec::new();
        for block in audio.chunks(960) {
            heard.extend(rx.push(to_bytes(block.iter().copied())));
        }
        let beacons: Vec<_> = heard.iter().filter(|f| f.kind == "beacon").collect();
        assert_eq!(beacons.len(), 1, "heard {heard:?}");
        assert_eq!(beacons[0].callsign.as_deref(), Some("KK4ODA-7"));
    }

    #[test]
    fn the_bench_decodes_every_frame_at_a_good_snr() {
        let lines = bench(3, 30.0).unwrap();
        assert_eq!(lines.len(), LADDER.len());
        for line in lines {
            assert_eq!(line.decoded, 3, "{line:?}");
        }
    }
}
