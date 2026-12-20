// SPDX-License-Identifier: MIT OR Apache-2.0
//! APRS on the FM radio (phase 3): position beacons, messages both ways, the stations heard,
//! and RadioPost's tag in a beacon's comment (RadioPost's `docs/design/07-p2p-stations.md`
//! §11, a draft). Frames go on the air through Aether FM's `datagram.send` as plain AX.25 UI
//! frames (1200 Bd AFSK) and come back as its `packet` events. Everything here is sans-IO but
//! the file it keeps; `radio.rs` carries the frames.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The APRS destination ("tocall") RadioPost's app sends from: APZ is the experimental block.
pub const TOCALL: &str = "APZRPA";
/// The path a beacon and a message take: one fill-in hop, then one wide hop.
pub const PATH: [&str; 2] = ["WIDE1-1", "WIDE2-1"];
/// The North American APRS frequency, in hertz.
pub const APRS_HZ: u64 = 144_390_000;
/// Stations kept, newest first.
const HEARD_KEPT: usize = 200;
/// Messages kept.
const MESSAGES_KEPT: usize = 300;
/// A message not acknowledged goes again after this many seconds, up to `TRIES` times.
pub const RETRY_S: u64 = 30;
/// How many times a message goes in all.
pub const TRIES: u32 = 4;

/// A station heard on APRS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AprsStation {
    /// Its callsign, as it sent it.
    pub callsign: String,
    /// When it was last heard, seconds since 1970.
    pub heard_at: u64,
    /// Where its last position said it is.
    pub lat: Option<f64>,
    /// Where its last position said it is.
    pub lon: Option<f64>,
    /// Its comment or status text.
    pub comment: String,
    /// Heard straight from it, with no digipeater between.
    pub direct: bool,
    /// The path it came by, as a monitor prints it.
    pub path: String,
    /// RadioPost's tag: the FM channel it takes P2P calls on, in hertz.
    pub p2p_hz: Option<u64>,
    /// RadioPost's tag: the channel's width, in hertz, when it says one.
    pub p2p_width_hz: Option<u64>,
    /// Kilometres from the position given to [`heard_from`]; filled on the way out.
    pub km: Option<f64>,
    /// Degrees true from the position given to [`heard_from`]; filled on the way out.
    pub bearing: Option<f64>,
}

/// An APRS message, either way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AprsMessage {
    /// Its message number (the `{id`), empty when it carried none.
    pub id: String,
    /// Who sent it.
    pub from: String,
    /// Who it is for.
    pub to: String,
    /// What it says.
    pub text: String,
    /// When it was sent or heard, seconds since 1970.
    pub at: u64,
    /// Sent by this station.
    pub outgoing: bool,
    /// For an outgoing message: the other station acknowledged it.
    pub acked: bool,
    /// For an outgoing message: how many times it went.
    pub tries: u32,
    /// For an outgoing message: when it last went.
    pub last_try: u64,
}

/// What an APRS frame said, read.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// A position, with the comment after it.
    Position { lat: f64, lon: f64, comment: String },
    /// A status text.
    Status(String),
    /// A message to `to`; `id` empty when it asks no acknowledgement.
    Message {
        to: String,
        text: String,
        id: String,
    },
    /// An acknowledgement of message `id` sent to `to`.
    Ack { to: String, id: String },
    /// Anything else.
    Other,
}

/// What the app keeps of APRS: the stations heard and the messages.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Book {
    pub heard: VecDeque<AprsStation>,
    pub messages: VecDeque<AprsMessage>,
    pub next_id: u32,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Book {
    /// The book kept in `home`, empty when there is none.
    #[must_use]
    pub fn open(home: &Path) -> Self {
        let path = home.join("aprs.json");
        let mut book: Self = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        book.path = Some(path);
        book
    }

    fn save(&self) {
        if let Some(p) = &self.path {
            if let Ok(b) = serde_json::to_vec(self) {
                let tmp = p.with_extension("json.new");
                if std::fs::write(&tmp, b).is_ok() {
                    let _ = std::fs::rename(&tmp, p);
                }
            }
        }
    }

    /// Takes a frame heard; `me` is this station's callsign. Answers the acknowledgement to
    /// send, when a message to `me` asked for one.
    pub fn take(&mut self, frame: &[u8], me: &str, now: u64) -> Option<(String, String)> {
        let f = aether_packet::ax25::decode(frame).ok()?;
        if f.control & 0xEF != 0x03 {
            return None;
        }
        let source = f.source.to_string();
        let direct = f.via.iter().all(|a| !a.flag);
        let mut path = f.dest.to_string();
        for a in &f.via {
            path.push(',');
            path.push_str(&a.to_string());
            if a.flag {
                path.push('*');
            }
        }
        let dest_call = f.dest.call.clone();
        let read = read_info(&f.info, &dest_call);
        let mut reply = None;
        match read {
            Heard::Position { lat, lon, comment } => {
                self.station(&source, now, direct, &path, |s| {
                    s.lat = Some(lat);
                    s.lon = Some(lon);
                    s.comment = comment.clone();
                    let tag = tag_of(&comment);
                    s.p2p_hz = tag.map(|t| t.0);
                    s.p2p_width_hz = tag.and_then(|t| t.1);
                });
            }
            Heard::Status(text) => {
                self.station(&source, now, direct, &path, |s| {
                    let tag = tag_of(&text);
                    if tag.is_some() {
                        s.p2p_hz = tag.map(|t| t.0);
                        s.p2p_width_hz = tag.and_then(|t| t.1);
                    }
                    s.comment = text.clone();
                });
            }
            Heard::Message { to, text, id } => {
                self.station(&source, now, direct, &path, |_| {});
                if to.eq_ignore_ascii_case(me) {
                    let again = !id.is_empty()
                        && self
                            .messages
                            .iter()
                            .any(|m| !m.outgoing && m.id == id && m.from == source);
                    if !again {
                        self.messages.push_back(AprsMessage {
                            id: id.clone(),
                            from: source.clone(),
                            to: me.to_owned(),
                            text,
                            at: now,
                            outgoing: false,
                            acked: false,
                            tries: 0,
                            last_try: 0,
                        });
                    }
                    if !id.is_empty() {
                        reply = Some((source.clone(), format!("ack{id}")));
                    }
                }
            }
            Heard::Ack { to, id } => {
                self.station(&source, now, direct, &path, |_| {});
                if to.eq_ignore_ascii_case(me) {
                    for m in &mut self.messages {
                        if m.outgoing && m.id == id && m.to.eq_ignore_ascii_case(&source) {
                            m.acked = true;
                        }
                    }
                }
            }
            Heard::Other => {
                self.station(&source, now, direct, &path, |_| {});
            }
        }
        while self.messages.len() > MESSAGES_KEPT {
            self.messages.pop_front();
        }
        self.save();
        reply
    }

    fn station(
        &mut self,
        callsign: &str,
        now: u64,
        direct: bool,
        path: &str,
        change: impl FnOnce(&mut AprsStation),
    ) {
        let mut s = match self.heard.iter().position(|s| s.callsign == callsign) {
            Some(i) => self.heard.remove(i).unwrap_or_else(|| blank(callsign)),
            None => blank(callsign),
        };
        s.heard_at = now;
        s.direct = direct;
        s.path = path.to_owned();
        change(&mut s);
        self.heard.push_front(s);
        self.heard.truncate(HEARD_KEPT);
    }

    /// A new outgoing message, its number given; answers its information field.
    pub fn outgoing(&mut self, me: &str, to: &str, text: &str, now: u64) -> (String, String) {
        self.next_id = self.next_id % 99_999 + 1;
        let id = self.next_id.to_string();
        self.messages.push_back(AprsMessage {
            id: id.clone(),
            from: me.to_owned(),
            to: to.to_ascii_uppercase(),
            text: text.to_owned(),
            at: now,
            outgoing: true,
            acked: false,
            tries: 1,
            last_try: now,
        });
        self.save();
        (id.clone(), message_info(to, text, &id))
    }

    /// Messages due to go again: their information fields.
    pub fn due(&mut self, now: u64) -> Vec<String> {
        let mut out = Vec::new();
        for m in &mut self.messages {
            if m.outgoing && !m.acked && m.tries < TRIES && now >= m.last_try + RETRY_S {
                m.tries += 1;
                m.last_try = now;
                out.push(message_info(&m.to, &m.text, &m.id));
            }
        }
        if !out.is_empty() {
            self.save();
        }
        out
    }
}

fn blank(callsign: &str) -> AprsStation {
    AprsStation {
        callsign: callsign.to_owned(),
        heard_at: 0,
        lat: None,
        lon: None,
        comment: String::new(),
        direct: false,
        path: String::new(),
        p2p_hz: None,
        p2p_width_hz: None,
        km: None,
        bearing: None,
    }
}

/// The stations heard with distance and bearing from `from` when given.
#[must_use]
pub fn heard_from(heard: &VecDeque<AprsStation>, from: Option<(f64, f64)>) -> Vec<AprsStation> {
    heard
        .iter()
        .map(|s| {
            let mut s = s.clone();
            if let (Some(here), Some(lat), Some(lon)) = (from, s.lat, s.lon) {
                s.km = Some(radiopost_client::grid::km_between(here, (lat, lon)));
                s.bearing = Some(radiopost_client::grid::bearing(here, (lat, lon)));
            }
            s
        })
        .collect()
}

/// A message's information field: `:ADDRESSEE:text{id`.
#[must_use]
pub fn message_info(to: &str, text: &str, id: &str) -> String {
    let text: String = text
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control() && !"|~{".contains(*c))
        .take(67)
        .collect();
    let to = to.to_ascii_uppercase();
    if id.is_empty() {
        format!(":{to:<9}:{text}")
    } else {
        format!(":{to:<9}:{text}{{{id}")
    }
}

/// How precisely a beacon says where the station is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// To the hundredth of a minute (about 18 m).
    Exact,
    /// To the minute, about a six-character grid square's size.
    Grid6,
    /// To the degree, about a four-character grid square's size.
    Grid4,
}

impl Precision {
    /// `exact`, `grid6` or `grid4`.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "exact" => Some(Self::Exact),
            "grid6" => Some(Self::Grid6),
            "grid4" => Some(Self::Grid4),
            _ => None,
        }
    }
}

/// A position report's information field: `=DDMM.mmN/DDDMM.mmW[comment` (messaging capable;
/// the person symbol), its digits blanked as APRS's position ambiguity says for `precision`.
#[must_use]
pub fn position_info(lat: f64, lon: f64, precision: Precision, comment: &str) -> String {
    let lat_c = if lat < 0.0 { 'S' } else { 'N' };
    let lon_c = if lon < 0.0 { 'W' } else { 'E' };
    let (lat, lon) = (lat.abs().min(89.9999), lon.abs().min(179.9999));
    let la = format!("{:02}{:05.2}", lat.trunc() as u32, lat.fract() * 60.0);
    let lo = format!("{:03}{:05.2}", lon.trunc() as u32, lon.fract() * 60.0);
    // ambiguity: digits from the right replaced by spaces (the dot kept)
    let blank = match precision {
        Precision::Exact => 0,
        Precision::Grid6 => 2,
        Precision::Grid4 => 4,
    };
    let fuzz = |s: String| -> String {
        let mut chars: Vec<char> = s.chars().collect();
        let mut left = blank;
        for c in chars.iter_mut().rev() {
            if left == 0 {
                break;
            }
            if c.is_ascii_digit() {
                *c = ' ';
                left -= 1;
            }
        }
        chars.into_iter().collect()
    };
    let comment: String = comment
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .take(43)
        .collect();
    format!("={}{lat_c}/{}{lon_c}[{comment}", fuzz(la), fuzz(lo))
}

/// RadioPost's tag for a comment: `RP1 145.530`, `/12.5` or `/25` after it when the channel's
/// width is known.
#[must_use]
pub fn tag(dial_hz: u64, width_hz: Option<u64>) -> String {
    let mhz = format!("{:.3}", dial_hz as f64 / 1e6);
    match width_hz {
        Some(w) if w > 0 => {
            let khz = w as f64 / 1000.0;
            if (khz - khz.round()).abs() < 1e-6 {
                format!("RP1 {mhz}/{}", khz.round() as u64)
            } else {
                format!("RP1 {mhz}/{khz}")
            }
        }
        _ => format!("RP1 {mhz}"),
    }
}

/// The tag in a comment, when there is one: the channel and its width, in hertz.
#[must_use]
pub fn tag_of(comment: &str) -> Option<(u64, Option<u64>)> {
    let mut words = comment.split_whitespace();
    while let Some(w) = words.next() {
        if w != "RP1" {
            continue;
        }
        let next = words.next()?;
        let (mhz, width) = match next.split_once('/') {
            Some((m, w)) => (m, Some(w)),
            None => (next, None),
        };
        let mhz: f64 = mhz.parse().ok()?;
        if !(1.0..10_000.0).contains(&mhz) || !mhz.is_finite() {
            return None;
        }
        let width = width
            .and_then(|w| w.parse::<f64>().ok())
            .filter(|w| *w > 0.0 && *w < 1000.0);
        return Some((
            (mhz * 1e6).round() as u64,
            width.map(|w| (w * 1000.0).round() as u64),
        ));
    }
    None
}

/// Reads an APRS information field; `dest` is the frame's destination callsign (Mic-E keeps
/// the latitude there).
#[must_use]
pub fn read_info(info: &[u8], dest: &str) -> Heard {
    let text: String = info.iter().map(|&b| char::from(b)).collect();
    let Some(kind) = text.chars().next() else {
        return Heard::Other;
    };
    match kind {
        '!' | '=' => position(&text[1..]),
        '/' | '@' => text.get(8..).map_or(Heard::Other, position),
        '>' => Heard::Status(text[1..].trim().to_owned()),
        ':' => message(&text[1..]),
        '`' | '\'' => mic_e(info, dest),
        _ => Heard::Other,
    }
}

fn message(rest: &str) -> Heard {
    let Some((to, body)) = rest.get(..9).zip(rest.get(9..)) else {
        return Heard::Other;
    };
    let Some(body) = body.strip_prefix(':') else {
        return Heard::Other;
    };
    let to = to.trim().to_owned();
    if let Some(id) = body.strip_prefix("ack") {
        return Heard::Ack {
            to,
            id: id.trim().trim_end_matches('}').to_owned(),
        };
    }
    if body.starts_with("rej") {
        return Heard::Other;
    }
    let (text, id) = match body.rsplit_once('{') {
        Some((t, i)) => (t, i.trim().trim_end_matches('}').to_owned()),
        None => (body, String::new()),
    };
    Heard::Message {
        to,
        text: text.to_owned(),
        id,
    }
}

/// An uncompressed or compressed position, from just after its kind (and time).
fn position(s: &str) -> Heard {
    let b = s.as_bytes();
    if b.first().is_some_and(u8::is_ascii_digit) || b.first() == Some(&b' ') {
        // DDMM.mmN/DDDMM.mmW$
        if b.len() < 19 {
            return Heard::Other;
        }
        let num = |t: &str| -> Option<f64> { t.replace(' ', "0").parse().ok() };
        let (Some(ld), Some(lm), Some(od), Some(om)) = (
            num(&s[0..2]),
            num(&s[2..7]),
            num(&s[9..12]),
            num(&s[12..17]),
        ) else {
            return Heard::Other;
        };
        let mut lat = ld + lm / 60.0;
        let mut lon = od + om / 60.0;
        if b[7] == b'S' {
            lat = -lat;
        }
        if b[17] == b'W' {
            lon = -lon;
        }
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Heard::Other;
        }
        Heard::Position {
            lat,
            lon,
            comment: s.get(19..).unwrap_or("").trim().to_owned(),
        }
    } else {
        // compressed: table, 4 lat, 4 lon, symbol, cs, type
        if b.len() < 13 {
            return Heard::Other;
        }
        let b91 = |x: &[u8]| -> Option<f64> {
            x.iter().try_fold(0.0f64, |acc, &c| {
                (33..=124)
                    .contains(&c)
                    .then(|| acc * 91.0 + f64::from(c - 33))
            })
        };
        let (Some(y), Some(x)) = (b91(&b[1..5]), b91(&b[5..9])) else {
            return Heard::Other;
        };
        Heard::Position {
            lat: 90.0 - y / 380_926.0,
            lon: -180.0 + x / 190_463.0,
            comment: s.get(13..).unwrap_or("").trim().to_owned(),
        }
    }
}

/// A Mic-E position: the latitude in the destination callsign, the longitude in the field.
fn mic_e(info: &[u8], dest: &str) -> Heard {
    let d = dest.as_bytes();
    if d.len() < 6 || info.len() < 9 {
        return Heard::Other;
    }
    let digit = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'A'..=b'J' => Some(c - b'A'),
            b'P'..=b'Y' => Some(c - b'P'),
            b'K' | b'L' | b'Z' => Some(0),
            _ => None,
        }
    };
    let Some(ds) = d[..6]
        .iter()
        .map(|&c| digit(c))
        .collect::<Option<Vec<u8>>>()
    else {
        return Heard::Other;
    };
    let mut lat = f64::from(ds[0] * 10 + ds[1])
        + (f64::from(ds[2] * 10 + ds[3]) + f64::from(ds[4] * 10 + ds[5]) / 100.0) / 60.0;
    let north = (b'P'..=b'Z').contains(&d[3]);
    let offset = (b'P'..=b'Z').contains(&d[4]);
    let west = (b'P'..=b'Z').contains(&d[5]);
    if !north {
        lat = -lat;
    }
    let mut deg = i32::from(info[1]) - 28;
    if offset {
        deg += 100;
    }
    if (180..=189).contains(&deg) {
        deg -= 80;
    } else if (190..=199).contains(&deg) {
        deg -= 190;
    }
    let mut min = i32::from(info[2]) - 28;
    if min >= 60 {
        min -= 60;
    }
    let hun = i32::from(info[3]) - 28;
    let mut lon = f64::from(deg) + (f64::from(min) + f64::from(hun) / 100.0) / 60.0;
    if west {
        lon = -lon;
    }
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Heard::Other;
    }
    let comment: String = info[9..]
        .iter()
        .map(|&b| char::from(b))
        .collect::<String>()
        .trim()
        .to_owned();
    Heard::Position { lat, lon, comment }
}

/// The Maidenhead grid square of a position: 4 or 6 characters.
#[must_use]
pub fn grid_of(lat: f64, lon: f64, chars: usize) -> String {
    let lon = (lon + 180.0).clamp(0.0, 359.999_999);
    let lat = (lat + 90.0).clamp(0.0, 179.999_999);
    let mut out = String::new();
    out.push(char::from(b'A' + (lon / 20.0) as u8));
    out.push(char::from(b'A' + (lat / 10.0) as u8));
    out.push(char::from(b'0' + ((lon % 20.0) / 2.0) as u8));
    out.push(char::from(b'0' + (lat % 10.0) as u8));
    if chars >= 6 {
        out.push(char::from(b'a' + ((lon % 2.0) * 12.0) as u8));
        out.push(char::from(b'a' + ((lat % 1.0) * 24.0) as u8));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_square_of_a_position() {
        // Atlanta: EM73
        assert_eq!(grid_of(33.75, -84.39, 6), "EM73ts");
        assert_eq!(grid_of(33.75, -84.39, 4), "EM73");
        // the centre of a square reads back as it
        let (lat, lon) = radiopost_client::grid::centre("FN31pr").expect("centre");
        assert_eq!(grid_of(lat, lon, 6), "FN31pr");
    }

    #[test]
    fn a_position_reads_back_as_it_was_sent() {
        let info = position_info(
            33.7512,
            -84.3880,
            Precision::Exact,
            "RadioPost RP1 145.530/25",
        );
        assert_eq!(info, "=3345.07N/08423.28W[RadioPost RP1 145.530/25");
        match read_info(info.as_bytes(), TOCALL) {
            Heard::Position { lat, lon, comment } => {
                assert!((lat - 33.7512).abs() < 0.001);
                assert!((lon + 84.388).abs() < 0.001);
                assert_eq!(tag_of(&comment), Some((145_530_000, Some(25_000))));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn ambiguity_blanks_digits() {
        let info = position_info(33.7512, -84.3880, Precision::Grid6, "");
        assert_eq!(info, "=3345.  N/08423.  W[");
        let info = position_info(33.7512, -84.3880, Precision::Grid4, "");
        assert_eq!(info, "=33  .  N/084  .  W[");
        match read_info(info.as_bytes(), TOCALL) {
            Heard::Position { lat, lon, .. } => {
                assert!((lat - 33.0).abs() < 1e-9);
                assert!((lon + 84.0).abs() < 1e-9);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn tags_with_and_without_a_width() {
        assert_eq!(tag(145_530_000, None), "RP1 145.530");
        assert_eq!(tag(145_530_000, Some(12_500)), "RP1 145.530/12.5");
        assert_eq!(
            tag_of("hello RP1 145.530/12.5 73"),
            Some((145_530_000, Some(12_500)))
        );
        assert_eq!(tag_of("RP1 145.530"), Some((145_530_000, None)));
        assert_eq!(tag_of("RP2 145.530"), None);
        assert_eq!(tag_of("RP1 junk"), None);
    }

    #[test]
    fn a_compressed_position() {
        // APRS 1.01's example: 49°30'N 72°45'W -> "/5L!!<*e7>7P["
        match read_info(b"!/5L!!<*e7>7P[", TOCALL) {
            Heard::Position { lat, lon, .. } => {
                assert!((lat - 49.5).abs() < 0.001, "{lat}");
                assert!((lon + 72.75).abs() < 0.001, "{lon}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_mic_e_position() {
        // destination S32UVT: 33°25.64'N, the longitude offset, west; the field 112°07.74'
        // longitude 112: the offset bit set (dest[4] 'V' in P..Z), so the byte is 12 + 28
        let info = [b'`', 28 + 12, 28 + 7, 28 + 74, 0x20, 0x20, 0x20, b'>', b'/'];
        match read_info(&info, "S32UVT") {
            Heard::Position { lat, lon, .. } => {
                assert!((lat - (33.0 + 25.64 / 60.0)).abs() < 1e-6, "{lat}");
                assert!((lon + (112.0 + 7.74 / 60.0)).abs() < 1e-6, "{lon}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn messages_and_acks() {
        let info = message_info("kk4oda-7", "Hello there", "12");
        assert_eq!(info, ":KK4ODA-7 :Hello there{12");
        assert_eq!(
            read_info(info.as_bytes(), TOCALL),
            Heard::Message {
                to: "KK4ODA-7".into(),
                text: "Hello there".into(),
                id: "12".into()
            }
        );
        assert_eq!(
            read_info(b":KK4ODA-7 :ack12", TOCALL),
            Heard::Ack {
                to: "KK4ODA-7".into(),
                id: "12".into()
            }
        );
    }

    #[test]
    fn the_book_answers_a_message_and_takes_an_ack() {
        let dir = std::env::temp_dir().join(format!("aprs-book-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let mut book = Book::open(&dir);
        let me = "KK4ODA-7";
        let frame = aether_packet::ax25::ui_frame(
            "N0CALL",
            TOCALL,
            message_info(me, "test", "5").as_bytes(),
            &["WIDE1-1"],
        )
        .expect("frame");
        let reply = book.take(&frame, me, 100);
        assert_eq!(reply, Some(("N0CALL".to_owned(), "ack5".to_owned())));
        // heard again: answered again, kept once
        assert!(book.take(&frame, me, 110).is_some());
        assert_eq!(book.messages.iter().filter(|m| !m.outgoing).count(), 1);
        assert!(book.heard[0].direct);

        let (id, _) = book.outgoing(me, "N0CALL", "back", 200);
        assert!(book.due(210).is_empty());
        assert_eq!(book.due(231).len(), 1);
        let ack = aether_packet::ax25::ui_frame(
            "N0CALL",
            TOCALL,
            format!(":{me:<9}:ack{id}").as_bytes(),
            &[],
        )
        .expect("frame");
        book.take(&ack, me, 240);
        assert!(book.messages.iter().any(|m| m.outgoing && m.acked));
        assert!(book.due(400).is_empty());
        // kept on disk
        let again = Book::open(&dir);
        assert_eq!(again.messages.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
