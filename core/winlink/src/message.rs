// SPDX-License-Identifier: MIT OR Apache-2.0
//! A Winlink message in B2's form.
//!
//! A message is header lines (`Key: value`, CR LF), a blank line, the body, and then each
//! attachment, every part after the first ending in CR LF. The header says how long each part is:
//! `Body: <bytes>`, and one `File: <bytes> <name>` per attachment, in order. `Mid` comes first;
//! the other keys follow in alphabetical order, as Pat and Winlink Express write them. Addresses
//! are callsigns (Winlink accounts) or `SMTP:` and an email address.

use std::fmt;
use std::fmt::Write as _;

/// The longest message ID B2F allows.
pub const MAX_MID: usize = 12;

/// Why a message could not be read or made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A header line without a colon, or the headers end before a blank line.
    Header(String),
    /// A part is shorter than its header says, or not followed by CR LF.
    Section(&'static str),
    /// A required field is missing or too long.
    Invalid(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Header(line) => write!(f, "malformed header line {line:?}"),
            Error::Section(what) => write!(f, "the {what} is cut short"),
            Error::Invalid(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for Error {}

/// A message: its headers in order, its body's bytes and its attachments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Header fields as they appear, `Mid` first.
    pub headers: Vec<(String, String)>,
    /// The body's bytes, in the charset its `Content-Type` names.
    pub body: Vec<u8>,
    /// Attachments: name and bytes.
    pub files: Vec<(String, Vec<u8>)>,
}

/// What is needed to write a new message.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    /// Message ID, at most 12 characters ([`new_mid`]).
    pub mid: String,
    /// The sender's callsign.
    pub from: String,
    /// Recipients: callsigns or email addresses.
    pub to: Vec<String>,
    /// Copies: callsigns or email addresses.
    pub cc: Vec<String>,
    /// The subject.
    pub subject: String,
    /// The body.
    pub body: String,
    /// When it was written, UTC, as `YYYY/MM/DD HH:MM`.
    pub date: String,
    /// Attachments: name and bytes.
    pub files: Vec<(String, Vec<u8>)>,
}

impl Message {
    /// Writes a new message from a draft: the body in ISO-8859-1 when every character fits, as
    /// Winlink's own programs write it, else in UTF-8 and said so.
    ///
    /// # Errors
    ///
    /// When the MID is empty or too long, there is no recipient, no sender, no subject, or the
    /// subject is over 128 characters.
    pub fn from_draft(d: &Draft) -> Result<Message, Error> {
        if d.mid.is_empty() || d.mid.len() > MAX_MID {
            return Err(Error::Invalid(
                "the message ID is empty or longer than 12 characters",
            ));
        }
        if d.to.is_empty() && d.cc.is_empty() {
            return Err(Error::Invalid("no recipient"));
        }
        if d.from.trim().is_empty() {
            return Err(Error::Invalid("no sender"));
        }
        let subject = d.subject.trim();
        if subject.is_empty() {
            return Err(Error::Invalid("no subject"));
        }
        if subject.chars().count() > 128 {
            return Err(Error::Invalid("the subject is longer than 128 characters"));
        }
        let text = crlf(&d.body);
        let (body, charset) = match latin1(&text) {
            Some(bytes) => (bytes, "ISO-8859-1"),
            None => (text.into_bytes(), "UTF-8"),
        };
        let mut headers = vec![("Mid".to_string(), d.mid.clone())];
        let mut rest: Vec<(String, String)> = Vec::new();
        rest.push(("Body".into(), body.len().to_string()));
        for c in &d.cc {
            rest.push(("Cc".into(), address(c)));
        }
        rest.push(("Content-Transfer-Encoding".into(), "8bit".into()));
        rest.push((
            "Content-Type".into(),
            format!("text/plain; charset={charset}"),
        ));
        rest.push(("Date".into(), d.date.clone()));
        for (name, data) in &d.files {
            rest.push((
                "File".into(),
                format!("{} {}", data.len(), encode_word(name)),
            ));
        }
        rest.push(("From".into(), address(&d.from)));
        rest.push(("Mbo".into(), address(&d.from)));
        rest.push(("Subject".into(), encode_word(subject)));
        for t in &d.to {
            rest.push(("To".into(), address(t)));
        }
        rest.push(("Type".into(), "Private".into()));
        // Sorted by key, keeping the order of a key's values, as Pat writes them.
        rest.sort_by(|a, b| a.0.cmp(&b.0));
        headers.extend(rest);
        Ok(Message {
            headers,
            body,
            files: d.files.clone(),
        })
    }

    /// Reads a message in B2's form.
    ///
    /// # Errors
    ///
    /// When a header line is malformed or a part is shorter than its header says.
    pub fn parse(data: &[u8]) -> Result<Message, Error> {
        let mut at = data
            .iter()
            .position(|b| !b.is_ascii_whitespace())
            .unwrap_or(data.len());
        let mut headers = Vec::new();
        loop {
            let end = data[at..]
                .iter()
                .position(|&b| b == b'\n')
                .map(|i| at + i)
                .ok_or_else(|| Error::Header("(the headers do not end)".into()))?;
            let line = String::from_utf8_lossy(&data[at..end]);
            let line = line.trim_end_matches('\r');
            at = end + 1;
            if line.is_empty() {
                break;
            }
            if line.starts_with([' ', '\t']) {
                // A folded line continues the field before it.
                if let Some(last) = headers.last_mut() {
                    let (_, v): &mut (String, String) = last;
                    v.push(' ');
                    v.push_str(line.trim());
                    continue;
                }
            }
            let (k, v) = line
                .split_once(':')
                .ok_or_else(|| Error::Header(line.to_string()))?;
            headers.push((canonical(k.trim()), v.trim().to_string()));
        }
        let mut m = Message {
            headers,
            body: Vec::new(),
            files: Vec::new(),
        };
        let body_len: usize = m
            .get("Body")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let (body, next) = section(data, at, body_len, "body")?;
        m.body = body;
        at = next;
        let files: Vec<String> = m.all("File").map(str::to_string).collect();
        for value in files {
            let (size, name) = value
                .split_once(' ')
                .ok_or(Error::Section("attachment header"))?;
            let size: usize = size
                .parse()
                .map_err(|_| Error::Section("attachment header"))?;
            let (bytes, next) = section(data, at, size, "attachment")?;
            m.files.push((decode_words(name), bytes));
            at = next;
        }
        Ok(m)
    }

    /// The message in B2's form.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, v) in &self.headers {
            out.extend_from_slice(k.as_bytes());
            out.extend_from_slice(b": ");
            out.extend_from_slice(v.trim().as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(&self.body);
        if !self.files.is_empty() {
            out.extend_from_slice(b"\r\n");
        }
        for (_, data) in &self.files {
            out.extend_from_slice(data);
            out.extend_from_slice(b"\r\n");
        }
        out
    }

    /// The first value of a header field, compared without regard to case.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Every value of a header field, in order.
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.headers
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// The message ID.
    #[must_use]
    pub fn mid(&self) -> &str {
        self.get("Mid").unwrap_or("")
    }

    /// The subject, its encoded words decoded.
    #[must_use]
    pub fn subject(&self) -> String {
        decode_words(self.get("Subject").unwrap_or(""))
    }

    /// The body as text, in the charset its `Content-Type` names.
    #[must_use]
    pub fn body_text(&self) -> String {
        let charset = self.get("Content-Type").map(str::to_ascii_lowercase);
        let utf8 = match charset {
            Some(t) if t.contains("utf-8") => Some(true),
            Some(t) if t.contains("iso-8859-1") || t.contains("latin1") => Some(false),
            _ => None,
        };
        text_of(&self.body, utf8)
    }
}

/// A new message ID: 12 characters of base32 from a digest of the callsign, the time and a
/// counter, so two messages written in one second differ.
#[must_use]
pub fn new_mid(callsign: &str, unique: &str) -> String {
    use md5::{Digest, Md5};
    let sum = Md5::digest(format!("{unique}-{callsign}").as_bytes());
    base32(&sum)[..MAX_MID].to_string()
}

fn base32(data: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for &b in data {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(ALPHABET[((buf >> bits) & 31) as usize]));
        }
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[((buf << (5 - bits)) & 31) as usize]));
    }
    out
}

/// A callsign in capitals; an email address marked `SMTP:`, as B2 writes it.
#[must_use]
pub fn address(a: &str) -> String {
    let a = a.trim();
    if let Some((proto, rest)) = a.split_once(':') {
        return format!("{}:{}", proto.to_ascii_uppercase(), rest);
    }
    match a.split_once('@') {
        None => a.to_ascii_uppercase(),
        Some((user, domain)) if domain.eq_ignore_ascii_case("winlink.org") => {
            user.to_ascii_uppercase()
        }
        Some(_) => format!("SMTP:{a}"),
    }
}

/// How an address reads to a person: `SMTP:` taken off.
#[must_use]
pub fn shown_address(a: &str) -> String {
    match a.split_once(':') {
        Some((proto, rest)) if proto.eq_ignore_ascii_case("smtp") => rest.to_string(),
        _ => a.to_string(),
    }
}

fn canonical(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    let mut upper = true;
    for c in key.chars() {
        if upper {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        upper = c == '-';
    }
    out
}

fn section(
    data: &[u8],
    at: usize,
    len: usize,
    what: &'static str,
) -> Result<(Vec<u8>, usize), Error> {
    let end = at.checked_add(len).ok_or(Error::Section(what))?;
    if end > data.len() {
        return Err(Error::Section(what));
    }
    let bytes = data[at..end].to_vec();
    // The part ends with CR LF, or the message ends.
    let rest = &data[end..];
    let next = match rest.iter().position(|&b| b == b'\n') {
        None => data.len(),
        Some(i) if &rest[..=i] == b"\r\n" => end + i + 1,
        Some(_) => return Err(Error::Section(what)),
    };
    Ok((bytes, next))
}

fn crlf(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

fn latin1(text: &str) -> Option<Vec<u8>> {
    text.chars()
        .map(|c| u8::try_from(u32::from(c)).ok())
        .collect()
}

/// Text in a charset: UTF-8, ISO-8859-1, or (`None`, undeclared) UTF-8 when it is valid UTF-8 and
/// ISO-8859-1 otherwise.
fn text_of(bytes: &[u8], utf8: Option<bool>) -> String {
    let latin1 = || bytes.iter().map(|&b| char::from(b)).collect();
    match utf8 {
        Some(true) => String::from_utf8_lossy(bytes).into_owned(),
        Some(false) => latin1(),
        None => std::str::from_utf8(bytes).map_or_else(|_| latin1(), str::to_string),
    }
}

/// A header value in ASCII: as it is when it is printable ASCII, else one RFC 2047 encoded word
/// in UTF-8, Q-encoded.
#[must_use]
pub fn encode_word(s: &str) -> String {
    if s.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return s.to_string();
    }
    let mut out = String::from("=?utf-8?q?");
    for &b in s.as_bytes() {
        match b {
            b' ' => out.push('_'),
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'!' | b'*' | b'+' | b'-' | b'/' => {
                out.push(char::from(b));
            }
            _ => {
                let _ = write!(out, "={b:02X}");
            }
        }
    }
    out.push_str("?=");
    out
}

/// Decodes RFC 2047 encoded words (Q and B, UTF-8 and ISO-8859-1); a value with none is read as
/// UTF-8 when it is valid UTF-8, else as ISO-8859-1.
#[must_use]
pub fn decode_words(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    let mut last_was_word = false;
    while let Some(start) = rest.find("=?") {
        let before = &rest[..start];
        if !(last_was_word && before.trim().is_empty()) {
            out.push_str(before);
        }
        let Some(word) = decode_word(&rest[start..]) else {
            out.push_str("=?");
            rest = &rest[start + 2..];
            last_was_word = false;
            continue;
        };
        out.push_str(&word.0);
        rest = &rest[start + word.1..];
        last_was_word = true;
    }
    out.push_str(rest);
    out
}

#[allow(clippy::many_single_char_names)]
fn decode_word(s: &str) -> Option<(String, usize)> {
    let inner = s.strip_prefix("=?")?;
    let (charset, inner) = inner.split_once('?')?;
    let (enc, inner) = inner.split_once('?')?;
    let end = inner.find("?=")?;
    let text = &inner[..end];
    let used = 2 + charset.len() + 1 + enc.len() + 1 + end + 2;
    let bytes = match enc {
        "q" | "Q" => {
            let mut v = Vec::new();
            let b = text.as_bytes();
            let mut i = 0;
            while i < b.len() {
                match b[i] {
                    b'_' => v.push(b' '),
                    b'=' if i + 2 < b.len() => {
                        let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok()?;
                        v.push(u8::from_str_radix(hex, 16).ok()?);
                        i += 2;
                    }
                    c => v.push(c),
                }
                i += 1;
            }
            v
        }
        "b" | "B" => base64_decode(text)?,
        _ => return None,
    };
    let utf8 = if charset.eq_ignore_ascii_case("utf-8") {
        Some(true)
    } else if charset.to_ascii_lowercase().starts_with("iso-8859") {
        Some(false)
    } else {
        None
    };
    Some((text_of(&bytes, utf8), used))
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            #[allow(clippy::cast_possible_truncation)]
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Draft {
        Draft {
            mid: "ABCDEFGHIJKL".into(),
            from: "kk4oda".into(),
            to: vec!["n0call".into(), "someone@example.org".into()],
            cc: vec![],
            subject: "Test".into(),
            body: "Line one\nLine two".into(),
            date: "2026/12/22 14:05".into(),
            files: vec![("a.txt".into(), b"hello".to_vec())],
        }
    }

    #[test]
    fn writes_the_b2_form() {
        let m = Message::from_draft(&draft()).unwrap();
        let text = String::from_utf8(m.to_bytes()).unwrap();
        assert_eq!(
            text,
            "Mid: ABCDEFGHIJKL\r\nBody: 18\r\nContent-Transfer-Encoding: 8bit\r\n\
             Content-Type: text/plain; charset=ISO-8859-1\r\nDate: 2026/12/22 14:05\r\n\
             File: 5 a.txt\r\nFrom: KK4ODA\r\nMbo: KK4ODA\r\nSubject: Test\r\nTo: N0CALL\r\n\
             To: SMTP:someone@example.org\r\nType: Private\r\n\r\nLine one\r\nLine two\r\n\
             hello\r\n"
        );
    }

    #[test]
    fn reads_back_what_it_writes() {
        let m = Message::from_draft(&draft()).unwrap();
        let again = Message::parse(&m.to_bytes()).unwrap();
        assert_eq!(again, m);
        assert_eq!(again.body_text(), "Line one\r\nLine two");
        assert_eq!(again.files, vec![("a.txt".to_string(), b"hello".to_vec())]);
    }

    #[test]
    fn keeps_text_that_latin1_cannot_hold() {
        let mut d = draft();
        d.subject = "Señal ✓".into();
        d.body = "73 ✓".into();
        let m = Message::from_draft(&d).unwrap();
        assert!(m.get("Content-Type").unwrap().contains("UTF-8"));
        let again = Message::parse(&m.to_bytes()).unwrap();
        assert_eq!(again.subject(), "Señal ✓");
        assert_eq!(again.body_text(), "73 ✓");
    }

    #[test]
    fn reads_latin1_and_encoded_words() {
        assert_eq!(decode_words("=?ISO-8859-1?Q?Se=F1al?="), "Señal");
        assert_eq!(decode_words("=?utf-8?b?U2XDsWFs?="), "Señal");
        assert_eq!(decode_words("plain"), "plain");
        let raw = b"Mid: X\r\nBody: 2\r\n\r\n\xe9a";
        assert_eq!(Message::parse(raw).unwrap().body_text(), "éa");
    }

    #[test]
    fn refuses_a_short_body() {
        assert_eq!(
            Message::parse(b"Mid: X\r\nBody: 20\r\n\r\nshort"),
            Err(Error::Section("body"))
        );
    }

    #[test]
    fn addresses_take_b2s_form() {
        assert_eq!(address("kk4oda"), "KK4ODA");
        assert_eq!(address("kk4oda@winlink.org"), "KK4ODA");
        assert_eq!(address("a@b.org"), "SMTP:a@b.org");
        assert_eq!(shown_address("SMTP:a@b.org"), "a@b.org");
    }

    #[test]
    fn mids_are_twelve_base32_characters() {
        let a = new_mid("KK4ODA", "1");
        let b = new_mid("KK4ODA", "2");
        assert_eq!(a.len(), 12);
        assert_ne!(a, b);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_uppercase() || (b'2'..=b'7').contains(&c))
        );
    }
}
