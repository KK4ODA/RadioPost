// SPDX-License-Identifier: MIT OR Apache-2.0
//! A trace of a host's RPMI lines, for reading a trial on the air afterwards.
//!
//! Off unless `RADIOPOST_RPMI_TRACE` names a directory. Each [`Connection`](crate::tcp::Connection)
//! then writes `rpmi-<start ms>-<pid>-<n>.log` there: one line a message, the time in Unix
//! milliseconds, `>` for what the host wrote and `<` for what the adapter wrote, then the message.
//! A `data` member is never written as it is: it becomes its length, the SHA-256 of its bytes
//! (16 hex digits, so a PDU sent twice shows as the same hash) and its first byte, which is not
//! what anyone said. A trace that cannot be written is given up with one line on standard error.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::base64;
use crate::wire::Message;

/// The environment variable naming the trace's directory.
pub const ENV: &str = "RADIOPOST_RPMI_TRACE";

static NEXT: AtomicU64 = AtomicU64::new(1);

/// One connection's trace file.
pub struct Trace {
    out: BufWriter<File>,
    path: PathBuf,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Trace {
    /// A trace for a new connection when [`ENV`] names a directory; `None` otherwise, or when
    /// the file cannot be made (said once on standard error).
    #[must_use]
    pub fn from_env() -> Option<Trace> {
        let dir = std::env::var_os(ENV)?;
        Trace::in_dir(Path::new(&dir))
    }

    /// A trace file in this directory, made if need be.
    #[must_use]
    pub fn in_dir(dir: &Path) -> Option<Trace> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("rpmi-{}-{}-{n}.log", now_ms(), std::process::id()));
        let made = std::fs::create_dir_all(dir).and_then(|()| File::create(&path));
        match made {
            Ok(f) => Some(Trace {
                out: BufWriter::new(f),
                path,
            }),
            Err(e) => {
                eprintln!("rpmi trace: cannot write {}: {e}", path.display());
                None
            }
        }
    }

    /// Where it writes.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Notes a message the host wrote (`sent`) or read.
    pub fn note(&mut self, sent: bool, m: &Message) {
        let shown = Value::Object(masked(m)).to_string();
        let dir = if sent { '>' } else { '<' };
        let ok = writeln!(self.out, "{} {dir} {shown}", now_ms()).and_then(|()| self.out.flush());
        if let Err(e) = ok {
            eprintln!("rpmi trace: {} no longer written: {e}", self.path.display());
        }
    }

    /// Notes a line that was not a message, by its length only.
    pub fn note_unread(&mut self, len: usize) {
        let _ = writeln!(
            self.out,
            "{} < (a line of {len} bytes that is not a JSON object)",
            now_ms()
        )
        .and_then(|()| self.out.flush());
    }
}

/// The message with `data` replaced by what tells PDUs apart without saying what they hold.
#[must_use]
pub fn masked(m: &Message) -> Message {
    let mut m = m.clone();
    if let Some(Value::String(text)) = m.get("data") {
        let bytes = base64::decode(text).unwrap_or_else(|| text.as_bytes().to_vec());
        let hash = Sha256::digest(&bytes);
        let hex: String = hash.iter().take(8).fold(String::new(), |mut h, b| {
            let _ = write!(h, "{b:02x}");
            h
        });
        let mut d = Message::new();
        d.insert("bytes".into(), bytes.len().into());
        d.insert("sha256".into(), hex.into());
        if let Some(first) = bytes.first() {
            d.insert("first".into(), (*first).into());
        }
        m.insert("data".into(), Value::Object(d));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_is_never_written_and_the_same_bytes_hash_alike() {
        let line = r#"{"op":"send","id":1,"link":"c1","data":"aGVsbG8gd29ybGQ="}"#;
        let m: Message = serde_json::from_str(line).expect("json");
        let shown = Value::Object(masked(&m)).to_string();
        assert!(!shown.contains("aGVsbG8"), "{shown}");
        assert!(shown.contains(r#""bytes":11"#), "{shown}");
        assert_eq!(masked(&m), masked(&m.clone()));
        assert_eq!(masked(&m).get("op"), m.get("op"));
    }

    #[test]
    fn a_trace_writes_one_line_a_message() {
        let dir = std::env::temp_dir().join(format!("rpmi-trace-test-{}", std::process::id()));
        let mut t = Trace::in_dir(&dir).expect("trace");
        let m: Message = serde_json::from_str(r#"{"op":"hello","id":1}"#).expect("json");
        t.note(true, &m);
        t.note(false, &m);
        let text = std::fs::read_to_string(t.path()).expect("read");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].contains(" > {"), "{text}");
        assert!(lines[1].contains(" < {"), "{text}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
