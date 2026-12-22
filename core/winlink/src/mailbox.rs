// SPDX-License-Identifier: MIT OR Apache-2.0
//! The Winlink mailbox: one folder per callsign, each message a `<MID>.b2f` file in `in`, `out`,
//! `sent` or `archive`, as Pat keeps it. It is kept apart from RadioPost's mail: a message never
//! moves between the two systems.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::message::{self, Message};

/// A folder of the mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// Messages received.
    In,
    /// Messages waiting to go.
    Out,
    /// Messages sent.
    Sent,
    /// Messages put away.
    Archive,
}

impl Folder {
    /// Every folder, in the order a reader lists them.
    pub const ALL: [Folder; 4] = [Folder::In, Folder::Out, Folder::Sent, Folder::Archive];

    /// The folder's directory name.
    #[must_use]
    pub fn dir(self) -> &'static str {
        match self {
            Folder::In => "in",
            Folder::Out => "out",
            Folder::Sent => "sent",
            Folder::Archive => "archive",
        }
    }

    /// The folder named `name` (`in`, `out`, `sent`, `archive`).
    #[must_use]
    pub fn named(name: &str) -> Option<Folder> {
        Folder::ALL.into_iter().find(|f| f.dir() == name)
    }
}

/// What a list shows of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Its ID.
    pub mid: String,
    /// Its sender, as shown.
    pub from: String,
    /// Its recipients, as shown.
    pub to: Vec<String>,
    /// Its subject.
    pub subject: String,
    /// Its date as written, `YYYY/MM/DD HH:MM` UTC.
    pub date: String,
    /// Its size in bytes.
    pub size: u64,
    /// How many files it carries.
    pub files: usize,
    /// Whether it has been opened.
    pub read: bool,
}

/// One callsign's Winlink mailbox.
#[derive(Debug, Clone)]
pub struct Mailbox {
    root: PathBuf,
}

const READ_FILE: &str = "read.txt";

impl Mailbox {
    /// The mailbox of `callsign` under `dir` (`dir/<CALLSIGN>/…`), made if missing.
    ///
    /// # Errors
    ///
    /// When the folders cannot be made.
    pub fn open(dir: &Path, callsign: &str) -> io::Result<Mailbox> {
        let call = callsign.trim().to_ascii_uppercase();
        if call.is_empty() || call.contains(['/', '\\', '.']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a callsign",
            ));
        }
        let root = dir.join(call);
        for f in Folder::ALL {
            fs::create_dir_all(root.join(f.dir()))?;
        }
        Ok(Mailbox { root })
    }

    fn path(&self, folder: Folder, mid: &str) -> io::Result<PathBuf> {
        let ok = !mid.is_empty()
            && mid.len() <= message::MAX_MID
            && mid
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !ok {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a message ID",
            ));
        }
        Ok(self.root.join(folder.dir()).join(format!("{mid}.b2f")))
    }

    /// Keeps a message in a folder, over one of the same ID there.
    ///
    /// # Errors
    ///
    /// When its ID is not a file name or it cannot be written.
    pub fn put(&self, folder: Folder, msg: &Message) -> io::Result<()> {
        let path = self.path(folder, msg.mid())?;
        let tmp = path.with_extension("b2f.part");
        fs::write(&tmp, msg.to_bytes())?;
        fs::rename(tmp, path)
    }

    /// Reads a message.
    ///
    /// # Errors
    ///
    /// When it is not there or does not read as a message.
    pub fn get(&self, folder: Folder, mid: &str) -> io::Result<Message> {
        let data = fs::read(self.path(folder, mid)?)?;
        Message::parse(&data).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// The raw bytes of a message as kept.
    ///
    /// # Errors
    ///
    /// When it is not there.
    pub fn raw(&self, folder: Folder, mid: &str) -> io::Result<Vec<u8>> {
        fs::read(self.path(folder, mid)?)
    }

    /// Moves a message to another folder.
    ///
    /// # Errors
    ///
    /// When it is not there.
    pub fn move_to(&self, from: Folder, to: Folder, mid: &str) -> io::Result<()> {
        fs::rename(self.path(from, mid)?, self.path(to, mid)?)
    }

    /// Deletes a message.
    ///
    /// # Errors
    ///
    /// When it is not there.
    pub fn delete(&self, folder: Folder, mid: &str) -> io::Result<()> {
        fs::remove_file(self.path(folder, mid)?)
    }

    /// The messages of a folder, newest first.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read. A file that does not read as a message is left out.
    pub fn list(&self, folder: Folder) -> io::Result<Vec<Summary>> {
        let read = self.read_set();
        let mut out = Vec::new();
        for entry in fs::read_dir(self.root.join(folder.dir()))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(mid) = name.strip_suffix(".b2f") else {
                continue;
            };
            let Ok(data) = fs::read(entry.path()) else {
                continue;
            };
            let Ok(m) = Message::parse(&data) else {
                continue;
            };
            out.push(Summary {
                mid: mid.to_string(),
                from: m
                    .get("From")
                    .map(message::shown_address)
                    .unwrap_or_default(),
                to: m.all("To").map(message::shown_address).collect(),
                subject: m.subject(),
                date: m.get("Date").unwrap_or("").to_string(),
                size: data.len() as u64,
                files: m.files.len(),
                read: folder != Folder::In || read.contains(mid),
            });
        }
        out.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.mid.cmp(&b.mid)));
        Ok(out)
    }

    /// Every message ID held in any folder: a message offered again is refused.
    #[must_use]
    pub fn known(&self) -> HashSet<String> {
        let mut out = HashSet::new();
        for f in Folder::ALL {
            let Ok(dir) = fs::read_dir(self.root.join(f.dir())) else {
                continue;
            };
            for e in dir.flatten() {
                if let Some(mid) = e.file_name().to_string_lossy().strip_suffix(".b2f") {
                    out.insert(mid.to_string());
                }
            }
        }
        out
    }

    fn read_set(&self) -> HashSet<String> {
        fs::read_to_string(self.root.join(READ_FILE))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Marks a received message opened, or not.
    ///
    /// # Errors
    ///
    /// When the list cannot be written.
    pub fn mark_read(&self, mid: &str, read: bool) -> io::Result<()> {
        let mut set = self.read_set();
        if read {
            set.insert(mid.to_string());
        } else {
            set.remove(mid);
        }
        let held: HashSet<String> = self.known();
        let mut lines: Vec<&String> = set.iter().filter(|m| held.contains(*m)).collect();
        lines.sort();
        let mut text = String::new();
        for m in lines {
            text.push_str(m);
            text.push('\n');
        }
        fs::write(self.root.join(READ_FILE), text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Draft;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rp-winlink-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn msg(mid: &str, date: &str) -> Message {
        Message::from_draft(&Draft {
            mid: mid.into(),
            from: "KK4ODA".into(),
            to: vec!["w1aw@example.org".into()],
            subject: format!("About {mid}"),
            body: "Hello".into(),
            date: date.into(),
            ..Draft::default()
        })
        .unwrap()
    }

    #[test]
    fn keeps_lists_moves_and_marks() {
        let dir = scratch("box");
        let b = Mailbox::open(&dir, "kk4oda").unwrap();
        assert!(dir.join("KK4ODA/in").is_dir());
        b.put(Folder::In, &msg("AAAA", "2026/12/22 10:00")).unwrap();
        b.put(Folder::In, &msg("BBBB", "2026/12/22 11:00")).unwrap();
        let l = b.list(Folder::In).unwrap();
        assert_eq!(
            l.iter().map(|s| s.mid.as_str()).collect::<Vec<_>>(),
            ["BBBB", "AAAA"]
        );
        assert_eq!(l[0].to, ["w1aw@example.org"]);
        assert!(!l[0].read);
        b.mark_read("BBBB", true).unwrap();
        assert!(b.list(Folder::In).unwrap()[0].read);
        b.move_to(Folder::In, Folder::Archive, "AAAA").unwrap();
        assert_eq!(b.known(), HashSet::from(["AAAA".into(), "BBBB".into()]));
        assert_eq!(
            b.get(Folder::Archive, "AAAA").unwrap().subject(),
            "About AAAA"
        );
        b.delete(Folder::In, "BBBB").unwrap();
        let inbox = b.list(Folder::In).unwrap();
        assert!(inbox.is_empty(), "inbox not empty: {inbox:?}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refuses_names_that_leave_the_mailbox() {
        let dir = scratch("names");
        assert!(Mailbox::open(&dir, "../x").is_err());
        let b = Mailbox::open(&dir, "KK4ODA").unwrap();
        assert!(b.get(Folder::In, "../../etc").is_err());
        assert!(b.delete(Folder::In, "").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
