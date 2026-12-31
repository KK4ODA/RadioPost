// SPDX-License-Identifier: MIT OR Apache-2.0
//! B2F, Winlink's mail exchange, as the calling station speaks it.
//!
//! The station called (a Winlink server or a gateway) speaks first: its banner, its SID (the
//! bracketed line that names its program and the protocol features it has), a login challenge
//! (`;PQ:`) when the account has a password, and a prompt ending in `>`. The caller answers with
//! its own SID, the login answer (`;PR:`) and then takes the first turn. In a turn a station
//! offers up to five messages (`FC EM <mid> <size> <compressed size> 0`, then `F>` and a
//! checksum of the lines), the other answers each (`FS` with `+` take, `-` have it, `=` later),
//! and the messages taken follow as binary blocks of LZHUF data. A station with nothing to offer
//! says `FF`; when both have said so, the one whose turn it is says `FQ` and the session ends.
//!
//! [`Session`] is that conversation with no input or output of its own: the caller hands it what
//! arrives ([`Session::feed`]), sends what it asks ([`Session::take_output`]) and reads what
//! happened ([`Session::next_event`]). The same session runs over the Internet, over packet and
//! over any other link that carries bytes. Written from Winlink's published B2F description and
//! wl2k-go's implementation (MIT, Martin Hebnes Pedersen, LA5NTA), which Pat uses.

use std::collections::{HashSet, VecDeque};
use std::fmt;

use crate::lzhuf;

/// At most this many messages are offered in one turn.
pub const MAX_BLOCK: usize = 5;
/// A message larger than this, uncompressed, is refused when offered.
pub const MAX_MESSAGE: u32 = 16 * 1024 * 1024;

const SOH: u8 = 1;
const STX: u8 = 2;
const EOT: u8 = 4;
/// Data blocks carry at most this many bytes, as Winlink's programs send them.
const BLOCK: usize = 125;

/// The constant Winlink's secure login adds to the challenge and the password before hashing.
const SECURE_SALT: [u8; 64] = [
    77, 197, 101, 206, 190, 249, 93, 200, 51, 243, 93, 237, 71, 94, 239, 138, 68, 108, 70, 185,
    225, 137, 217, 16, 51, 122, 193, 48, 194, 195, 198, 175, 172, 169, 70, 84, 61, 62, 104, 186,
    114, 52, 61, 168, 66, 129, 192, 208, 187, 249, 232, 193, 41, 113, 41, 45, 240, 16, 29, 228,
    208, 228, 61, 20,
];

/// The answer to a login challenge: eight digits from an MD5 digest of the challenge, the
/// password and Winlink's constant. The password itself never goes on the link.
#[must_use]
pub fn secure_login_response(challenge: &str, password: &str) -> String {
    use md5::{Digest, Md5};
    let mut h = Md5::new();
    h.update(challenge.as_bytes());
    h.update(password.as_bytes());
    h.update(SECURE_SALT);
    let sum = h.finalize();
    let mut pr = u32::from(sum[3] & 0x3f);
    for i in (0..3).rev() {
        pr = (pr << 8) | u32::from(sum[i]);
    }
    let digits = format!("{pr:08}");
    digits[digits.len() - 8..].to_string()
}

/// A message to offer: its ID, its subject and its bytes in B2's form.
#[derive(Debug, Clone)]
pub struct Outgoing {
    /// The message ID.
    pub mid: String,
    /// The subject, sent in the data block's header.
    pub subject: String,
    /// The message ([`crate::message::Message::to_bytes`]).
    pub data: Vec<u8>,
}

/// What a session needs to know.
#[derive(Debug, Clone)]
pub struct Config {
    /// The Winlink account's callsign.
    pub mycall: String,
    /// The station called: `wl2k` for Winlink's servers, else the gateway's callsign.
    pub targetcall: String,
    /// The caller's grid square.
    pub locator: String,
    /// The account's password, when it has one.
    pub password: Option<String>,
    /// The program's name and version, for the SID.
    pub agent: (String, String),
    /// Messages to send.
    pub outbound: Vec<Outgoing>,
    /// IDs of messages already held, refused when offered again.
    pub have: HashSet<String>,
}

/// What happened in a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A line the other station said that is not protocol: its banner, a comment.
    Said(String),
    /// The other station's program, from its SID.
    Remote(String),
    /// The other station holds a message for this account (a `;PM:` line).
    Pending {
        /// Its ID.
        mid: String,
        /// Its size in bytes.
        size: u32,
        /// Its sender.
        from: String,
        /// Its subject.
        subject: String,
    },
    /// A message arrives: `received` of `total` compressed bytes so far.
    Receiving {
        /// Its ID.
        mid: String,
        /// Bytes so far.
        received: usize,
        /// Bytes in all.
        total: usize,
    },
    /// A message arrived whole.
    Received {
        /// Its ID.
        mid: String,
        /// The message in B2's form.
        data: Vec<u8>,
    },
    /// A message went, and the other station went on without complaint.
    Sent {
        /// Its ID.
        mid: String,
    },
    /// The other station already has this message: it counts as sent.
    AlreadyThere {
        /// Its ID.
        mid: String,
    },
    /// The other station asked for this message later.
    Deferred {
        /// Its ID.
        mid: String,
    },
    /// The session ended normally.
    Done,
}

/// Why a session failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The other station refused the login: the password is wrong.
    LoginFailed(String),
    /// The other station asks for a password and none is set.
    PasswordNeeded,
    /// The other station reported an error (`***` line).
    Remote(String),
    /// Winlink's server refused the program itself: it lets in only the client programs on
    /// its list, and this one is not on it (its words: "Unknown client types are not allowed
    /// on production servers").
    ClientNotListed(String),
    /// The other station does not speak B2F.
    NotB2f(String),
    /// Something the protocol does not allow at this point.
    Protocol(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::LoginFailed(s) => write!(f, "login refused: {s}"),
            Error::PasswordNeeded => {
                write!(f, "the Winlink server asks for this account's password")
            }
            Error::Remote(s) => write!(f, "the other station says: {s}"),
            Error::ClientNotListed(s) => write!(
                f,
                "Winlink does not accept RadioPost yet. Winlink's servers let in only the \
                 programs on Winlink's own list, and RadioPost is not on it. Until it is, use \
                 Winlink Express or Pat for Winlink mail. (The server said: {s})"
            ),
            Error::NotB2f(s) => write!(f, "the other station does not speak B2F ({s})"),
            Error::Protocol(s) => write!(f, "protocol error: {s}"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone)]
struct Offer {
    mid: String,
    size: u32,
    compressed: usize,
    take: bool,
}

#[derive(Debug)]
enum State {
    /// Reading the called station's banner up to its prompt.
    Handshake {
        challenge: Option<String>,
        sid: bool,
    },
    /// Our proposals sent; waiting for `FS`.
    Answer { offered: Vec<usize> },
    /// Reading the other station's proposals.
    Inbound { offers: Vec<Offer>, sum: u32 },
    /// Reading the messages taken, in order.
    Receiving {
        offers: Vec<Offer>,
        at: usize,
        data: Vec<u8>,
        sum: u32,
        header: bool,
    },
    /// Ended.
    Done,
}

/// A B2F session, as the calling station.
pub struct Session {
    config: Config,
    compressed: Vec<Option<Vec<u8>>>,
    /// Outbound messages not offered again this session: sent, there already, or deferred.
    settled: Vec<bool>,
    state: State,
    input: Vec<u8>,
    output: Vec<u8>,
    events: VecDeque<Event>,
    remote_has_none: bool,
    unconfirmed: Vec<usize>,
}

impl Session {
    /// A session about to begin: the caller has just connected.
    #[must_use]
    pub fn new(config: Config) -> Session {
        let n = config.outbound.len();
        Session {
            config,
            compressed: vec![None; n],
            settled: vec![false; n],
            state: State::Handshake {
                challenge: None,
                sid: false,
            },
            input: Vec::new(),
            output: Vec::new(),
            events: VecDeque::new(),
            remote_has_none: false,
            unconfirmed: Vec::new(),
        }
    }

    /// Hands the session bytes from the other station.
    ///
    /// # Errors
    ///
    /// When the other station refuses the login, reports an error or breaks the protocol. The
    /// session is then over: close the link.
    pub fn feed(&mut self, data: &[u8]) -> Result<(), Error> {
        self.input.extend_from_slice(data);
        let result = self.run();
        if result.is_err() {
            self.state = State::Done;
        }
        result
    }

    /// The bytes to send to the other station now.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// The next thing that happened, in order.
    pub fn next_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// Whether the session has ended; the link may close.
    #[must_use]
    pub fn is_done(&self) -> bool {
        matches!(self.state, State::Done)
    }

    fn run(&mut self) -> Result<(), Error> {
        loop {
            let progressed = match self.state {
                State::Receiving { .. } => self.receive()?,
                State::Done => return Ok(()),
                _ => match self.line() {
                    Some(line) => {
                        self.on_line(&line)?;
                        true
                    }
                    None => false,
                },
            };
            if !progressed {
                return Ok(());
            }
        }
    }

    /// The next whole line, without its ending, NUL padding or surrounding white space.
    fn line(&mut self) -> Option<String> {
        let end = self.input.iter().position(|&b| b == b'\r' || b == b'\n')?;
        let raw: Vec<u8> = self.input.drain(..=end).collect();
        let text: String = raw.iter().map(|&b| char::from(b)).collect();
        Some(
            text.trim_matches(|c: char| c.is_whitespace() || c == '\0')
                .to_string(),
        )
    }

    fn on_line(&mut self, line: &str) -> Result<(), Error> {
        if line.is_empty() {
            return Ok(());
        }
        if line.starts_with('*') {
            return Err(remote_error(line));
        }
        if let Some(pm) = line.strip_prefix(";PM:") {
            if let Some(event) = pending(pm) {
                self.events.push_back(event);
            }
            return Ok(());
        }
        match &mut self.state {
            State::Handshake { challenge, sid } => {
                if line.starts_with('[') && line.ends_with(']') {
                    let flags = line.rsplit('-').next().unwrap_or("");
                    if !flags.contains("B2") {
                        return Err(Error::NotB2f(line.to_string()));
                    }
                    *sid = true;
                    self.events.push_back(Event::Remote(line.to_string()));
                } else if let Some(c) = line.strip_prefix(";PQ:") {
                    *challenge = Some(c.trim().to_string());
                } else if line.ends_with('>') {
                    if !*sid {
                        return Err(Error::NotB2f("no SID before the prompt".into()));
                    }
                    let challenge = challenge.take();
                    self.send_handshake(challenge.as_deref())?;
                    self.our_turn();
                } else if !line.starts_with(";FW") {
                    self.events.push_back(Event::Said(line.to_string()));
                }
                Ok(())
            }
            State::Answer { offered } => {
                let Some(answers) = line.strip_prefix("FS ") else {
                    if line.starts_with(';') {
                        return Ok(());
                    }
                    return Err(Error::Protocol(format!("expected an answer, got {line:?}")));
                };
                let offered = std::mem::take(offered);
                self.answered(answers.trim(), &offered)?;
                self.state = State::Inbound {
                    offers: Vec::new(),
                    sum: 0,
                };
                Ok(())
            }
            State::Inbound { .. } => self.inbound_line(line),
            State::Receiving { .. } | State::Done => Ok(()),
        }
    }

    fn send_handshake(&mut self, challenge: Option<&str>) -> Result<(), Error> {
        let c = &self.config;
        let call = c.mycall.to_ascii_uppercase();
        let login = match challenge {
            None => String::new(),
            Some(challenge) => {
                let password = c.password.as_deref().filter(|p| !p.is_empty());
                let Some(password) = password else {
                    return Err(Error::PasswordNeeded);
                };
                format!(";PR: {}\r", secure_login_response(challenge, password))
            }
        };
        let (name, version) = &c.agent;
        let out = format!(
            ";FW: {call}\r[{name}-{version}-B2FHM$]\r{login}; {} DE {call} ({})\r",
            c.targetcall, c.locator
        );
        self.output.extend_from_slice(out.as_bytes());
        Ok(())
    }

    /// Our turn: offer up to five messages, or say there is nothing (and end, when the other
    /// station said so too).
    fn our_turn(&mut self) {
        let batch: Vec<usize> = (0..self.config.outbound.len())
            .filter(|&i| !self.settled[i])
            .take(MAX_BLOCK)
            .collect();
        if batch.is_empty() {
            if self.remote_has_none {
                self.output.extend_from_slice(b"FQ\r");
                self.confirm();
                self.events.push_back(Event::Done);
                self.state = State::Done;
            } else {
                self.output.extend_from_slice(b"FF\r");
                self.state = State::Inbound {
                    offers: Vec::new(),
                    sum: 0,
                };
            }
            return;
        }
        let mut sum: u32 = 0;
        for &i in &batch {
            let m = &self.config.outbound[i];
            let packed = self.compressed[i].get_or_insert_with(|| lzhuf::compress(&m.data));
            let line = format!("FC EM {} {} {} 0\r", m.mid, m.data.len(), packed.len());
            sum = line.bytes().fold(sum, |s, b| s.wrapping_add(u32::from(b)));
            self.output.extend_from_slice(line.as_bytes());
        }
        let check = sum.wrapping_neg() & 0xff;
        self.output
            .extend_from_slice(format!("F> {check:02X}\r").as_bytes());
        self.state = State::Answer { offered: batch };
    }

    fn answered(&mut self, answers: &str, offered: &[usize]) -> Result<(), Error> {
        let mut chars = answers.chars().peekable();
        for &i in offered {
            let Some(c) = chars.next() else {
                return Err(Error::Protocol(format!("too few answers in FS {answers}")));
            };
            let mid = self.config.outbound[i].mid.clone();
            let mut offset = 0usize;
            match c {
                'Y' | 'y' | '+' => {}
                'N' | 'n' | 'R' | 'r' | '-' => {
                    self.settled[i] = true;
                    self.events.push_back(Event::AlreadyThere { mid });
                    continue;
                }
                'L' | 'l' | '=' | 'H' | 'h' => {
                    self.settled[i] = true;
                    self.events.push_back(Event::Deferred { mid });
                    continue;
                }
                'A' | 'a' | '!' => {
                    let mut digits = String::new();
                    while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                        digits.push(*d);
                        chars.next();
                    }
                    offset = digits.parse().unwrap_or(0);
                }
                other => return Err(Error::Protocol(format!("unknown answer {other:?}"))),
            }
            self.send_message(i, offset);
            self.settled[i] = true;
            self.unconfirmed.push(i);
        }
        Ok(())
    }

    fn send_message(&mut self, i: usize, offset: usize) {
        let packed = self.compressed[i].as_deref().unwrap_or_default();
        let offset = if offset < packed.len() { offset } else { 0 };
        let title = ascii_title(&self.config.outbound[i].subject);
        let offset_text = offset.to_string();
        let header_len = title.len() + offset_text.len() + 2;
        self.output.push(SOH);
        #[allow(clippy::cast_possible_truncation)]
        self.output.push(header_len as u8);
        self.output.extend_from_slice(title.as_bytes());
        self.output.push(0);
        self.output.extend_from_slice(offset_text.as_bytes());
        self.output.push(0);
        let mut sum: u32 = 0;
        for chunk in packed[offset..].chunks(BLOCK) {
            self.output.push(STX);
            #[allow(clippy::cast_possible_truncation)]
            self.output.push(chunk.len() as u8);
            self.output.extend_from_slice(chunk);
            sum = chunk.iter().fold(sum, |s, &b| s.wrapping_add(u32::from(b)));
        }
        self.output.push(EOT);
        #[allow(clippy::cast_possible_truncation)]
        self.output.push((sum.wrapping_neg() & 0xff) as u8);
    }

    /// The other station went on after our messages: they arrived.
    fn confirm(&mut self) {
        for i in self.unconfirmed.drain(..) {
            let mid = self.config.outbound[i].mid.clone();
            self.events.push_back(Event::Sent { mid });
        }
    }

    fn inbound_line(&mut self, line: &str) -> Result<(), Error> {
        self.confirm();
        if line.starts_with(';') {
            self.events.push_back(Event::Said(line.to_string()));
            return Ok(());
        }
        let State::Inbound { offers, sum } = &mut self.state else {
            return Ok(());
        };
        let code = line.get(..2).unwrap_or(line);
        match code {
            "FA" | "FB" | "FC" | "FD" => {
                *sum = line
                    .bytes()
                    .chain(*b"\r")
                    .fold(*sum, |s, b| s.wrapping_add(u32::from(b)));
                offers.push(parse_offer(line)?);
                Ok(())
            }
            "FF" => {
                self.remote_has_none = true;
                self.our_turn();
                Ok(())
            }
            "FQ" => {
                self.events.push_back(Event::Done);
                self.state = State::Done;
                Ok(())
            }
            "F>" => {
                let theirs = u32::from_str_radix(line[2..].trim(), 16)
                    .map_err(|_| Error::Protocol(format!("bad checksum line {line:?}")))?;
                if sum.wrapping_neg() & 0xff != theirs {
                    return Err(Error::Protocol(
                        "the proposals' checksum does not match".into(),
                    ));
                }
                let mut offers = std::mem::take(offers);
                if offers.is_empty() {
                    self.remote_has_none = true;
                    self.our_turn();
                    return Ok(());
                }
                self.remote_has_none = false;
                let mut seen = HashSet::new();
                let mut answer = String::from("FS ");
                for o in &mut offers {
                    let fresh = seen.insert(o.mid.clone());
                    let c = if !fresh || o.compressed == 0 {
                        '='
                    } else if self.config.have.contains(&o.mid) {
                        '-'
                    } else if o.size > MAX_MESSAGE {
                        '='
                    } else {
                        o.take = true;
                        '+'
                    };
                    answer.push(c);
                }
                answer.push('\r');
                self.output.extend_from_slice(answer.as_bytes());
                if offers.iter().any(|o| o.take) {
                    self.state = State::Receiving {
                        offers,
                        at: 0,
                        data: Vec::new(),
                        sum: 0,
                        header: false,
                    };
                    self.skip_untaken();
                } else {
                    self.our_turn();
                }
                Ok(())
            }
            _ => Err(Error::Protocol(format!("unexpected line {line:?}"))),
        }
    }

    /// Moves past offers not taken; when none is left, the turn is ours.
    fn skip_untaken(&mut self) {
        if let State::Receiving { offers, at, .. } = &mut self.state {
            while *at < offers.len() && !offers[*at].take {
                *at += 1;
            }
            if *at >= offers.len() {
                self.our_turn();
            }
        }
    }

    /// Reads as much of the current message's binary blocks as has arrived; true once a
    /// message ends, false when more bytes are needed.
    fn receive(&mut self) -> Result<bool, Error> {
        let State::Receiving {
            offers,
            at,
            data,
            sum,
            header,
        } = &mut self.state
        else {
            return Ok(false);
        };
        if !*header {
            if !take_header(&mut self.input)? {
                return Ok(false);
            }
            *header = true;
            data.clear();
            *sum = 0;
        }
        loop {
            match self.input.first() {
                None => return Ok(false),
                Some(&STX) => {
                    let Some(&n) = self.input.get(1) else {
                        return Ok(false);
                    };
                    let n = if n == 0 { 256 } else { usize::from(n) };
                    if self.input.len() < 2 + n {
                        return Ok(false);
                    }
                    let block: Vec<u8> = self.input.drain(..2 + n).skip(2).collect();
                    *sum = block
                        .iter()
                        .fold(*sum, |s, &b| s.wrapping_add(u32::from(b)));
                    data.extend_from_slice(&block);
                    let offer = &offers[*at];
                    if data.len() > offer.compressed {
                        return Err(Error::Protocol(format!(
                            "{} is longer than offered",
                            offer.mid
                        )));
                    }
                    self.events.push_back(Event::Receiving {
                        mid: offer.mid.clone(),
                        received: data.len(),
                        total: offer.compressed,
                    });
                }
                Some(&EOT) => {
                    let Some(&check) = self.input.get(1) else {
                        return Ok(false);
                    };
                    self.input.drain(..2);
                    let offer = &offers[*at];
                    if (*sum + u32::from(check)) & 0xff != 0 {
                        return Err(Error::Protocol(format!("{}: bad checksum", offer.mid)));
                    }
                    if data.len() != offer.compressed {
                        return Err(Error::Protocol(format!(
                            "{}: length differs from the offer",
                            offer.mid
                        )));
                    }
                    let plain = lzhuf::decompress(data, MAX_MESSAGE)
                        .map_err(|e| Error::Protocol(format!("{}: {e}", offer.mid)))?;
                    self.events.push_back(Event::Received {
                        mid: offer.mid.clone(),
                        data: plain,
                    });
                    *at += 1;
                    *header = false;
                    self.skip_untaken();
                    return Ok(true);
                }
                Some(&b) => {
                    return Err(Error::Protocol(format!("unexpected byte {b} in a message")));
                }
            }
        }
    }
}

/// Takes a message's header (SOH, length, title NUL, offset NUL) off the input: false when it
/// has not all arrived. A line starting `*` in its place is the other station's error.
fn take_header(input: &mut Vec<u8>) -> Result<bool, Error> {
    while input.first().is_some_and(|&b| b == b'\r' || b == b'\n') {
        input.remove(0);
    }
    match input.first() {
        None => return Ok(false),
        Some(&b'*') => {
            let Some(end) = input.iter().position(|&b| b == b'\r') else {
                return Ok(false);
            };
            let line: String = input[..end].iter().map(|&b| char::from(b)).collect();
            return Err(remote_error(&line));
        }
        Some(&SOH) => {}
        Some(&b) => return Err(Error::Protocol(format!("expected a message, got byte {b}"))),
    }
    let Some(&len) = input.get(1) else {
        return Ok(false);
    };
    let len = usize::from(len);
    if input.len() < 2 + len {
        return Ok(false);
    }
    let fields = &input[2..2 + len];
    if fields.last() != Some(&0) || !fields[..len - 1].contains(&0) {
        return Err(Error::Protocol("malformed message header".into()));
    }
    input.drain(..2 + len);
    Ok(true)
}

fn parse_offer(line: &str) -> Result<Offer, Error> {
    let bad = || Error::Protocol(format!("malformed proposal {line:?}"));
    if !line.starts_with("FC") && !line.starts_with("FD") {
        // A kind this client does not read: deferred by its zero length.
        let mid = line.split_whitespace().nth(2).unwrap_or("").to_string();
        return Ok(Offer {
            mid,
            size: 0,
            compressed: 0,
            take: false,
        });
    }
    let parts: Vec<&str> = line[2..].split_whitespace().collect();
    if parts.len() < 4 || !matches!(parts[0], "EM" | "CM") {
        return Err(bad());
    }
    let compressed = if line.starts_with("FC") {
        parts[3].parse().map_err(|_| bad())?
    } else {
        0
    };
    Ok(Offer {
        mid: parts[1].to_string(),
        size: parts[2].parse().map_err(|_| bad())?,
        compressed,
        take: false,
    })
}

fn pending(rest: &str) -> Option<Event> {
    let mut parts = rest.trim().splitn(5, ' ');
    let _to = parts.next()?;
    let mid = parts.next()?.to_string();
    let size = parts.next()?.parse().ok()?;
    let from = parts.next()?.to_string();
    let subject = parts.next().unwrap_or("").to_string();
    Some(Event::Pending {
        mid,
        size,
        from,
        subject,
    })
}

fn remote_error(line: &str) -> Error {
    let text = line.trim_start_matches('*').trim().to_string();
    let lower = text.to_ascii_lowercase();
    if lower.contains("secure login failed") {
        Error::LoginFailed(text)
    } else if lower.contains("unknown client type") {
        Error::ClientNotListed(text)
    } else {
        Error::Remote(text)
    }
}

/// The subject as the data block's header carries it: ASCII, at most 80 bytes.
fn ascii_title(subject: &str) -> String {
    let mut t = crate::message::encode_word(subject.trim());
    if t.is_empty() {
        t = "No title".into();
    }
    while t.len() > 80 {
        t.pop();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_login_matches_wl2k_go() {
        // wl2k-go's secure_test.go case.
        assert_eq!(secure_login_response("23753528", "FOOBAR"), "72768415");
    }
}
