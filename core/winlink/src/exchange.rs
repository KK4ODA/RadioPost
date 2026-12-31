// SPDX-License-Identifier: MIT OR Apache-2.0
//! A mail exchange with Winlink: the mailbox's outbox offered, what arrives kept in its inbox.
//!
//! [`over`] runs a B2F session over any connection that reads and writes bytes; [`connect_cms`]
//! opens one to Winlink's servers over the Internet, as Pat and Winlink Express do: a plain TCP
//! connection to `server.winlink.org:8772` that asks for a callsign and a fixed password
//! (`CMSTelnet`) before the B2F session. The account's own password never crosses it: only the
//! answer to the session's login challenge does.

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::b2f::{self, Config, Event, Outgoing, Session};
use crate::mailbox::{Folder, Mailbox};
use crate::message::Message;

/// Winlink's servers.
pub const CMS_ADDRESS: &str = "server.winlink.org:8772";
/// Winlink's test server, which takes programs that are not yet on Winlink's list.
pub const CMS_TEST_ADDRESS: &str = "cms-z.winlink.org:8772";
/// The B2F session's target callsign for Winlink's servers.
pub const CMS_TARGET: &str = "wl2k";
/// The fixed password of the connection's own login (not the account's).
const CMS_TELNET_PASSWORD: &str = "CMSTelnet";
/// How long a connection may stay silent before the exchange gives up.
pub const QUIET_LIMIT: Duration = Duration::from_secs(120);

/// The account and program taking part.
#[derive(Debug, Clone)]
pub struct Account {
    /// The Winlink callsign.
    pub callsign: String,
    /// The account's password; `None` for an account not yet given one.
    pub password: Option<String>,
    /// The station's grid square.
    pub locator: String,
    /// The program's name and version, for the SID.
    pub agent: (String, String),
}

/// What an exchange did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// IDs of the messages received and kept.
    pub received: Vec<String>,
    /// IDs of the messages sent.
    pub sent: Vec<String>,
    /// IDs the server asked for later.
    pub deferred: Vec<String>,
    /// The server's program.
    pub remote: String,
    /// Lines the server said that are not protocol: its banner and its notices.
    pub said: Vec<String>,
    /// The password Winlink gave a new account, read from its welcome message: the app must
    /// keep it, or the account is locked out at its next connection.
    pub new_password: Option<String>,
}

/// Why an exchange failed.
#[derive(Debug)]
pub enum Error {
    /// The connection failed or went silent.
    Link(io::Error),
    /// The session failed.
    Session(b2f::Error),
    /// The mailbox could not be read or written.
    Mailbox(io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Link(e)
                if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut =>
            {
                write!(f, "Winlink's server went silent")
            }
            Error::Link(e) => write!(f, "the connection failed: {e}"),
            Error::Session(e) => write!(f, "{e}"),
            Error::Mailbox(e) => write!(f, "the Winlink mailbox: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Opens a connection to Winlink's servers at `address` (normally [`CMS_ADDRESS`]) and passes
/// its login; returns it with whatever the server sent after the login, which belongs to the
/// B2F session. Tries up to four times, as Pat does.
///
/// # Errors
///
/// When no connection can be made or the login does not come.
pub fn connect_cms(address: &str, callsign: &str) -> io::Result<(TcpStream, Vec<u8>)> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    for _ in 0..4 {
        for addr in address.to_socket_addrs()? {
            match login(addr, callsign) {
                Ok(done) => return Ok(done),
                Err(e) => last = e,
            }
        }
    }
    Err(last)
}

fn login(addr: std::net::SocketAddr, callsign: &str) -> io::Result<(TcpStream, Vec<u8>)> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(15))?;
    // A one-shot conversation: a read that times out ends it.
    s.set_read_timeout(Some(QUIET_LIMIT))?;
    s.set_nodelay(true)?;
    let mut pending = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        while let Some(end) = pending.iter().position(|&b| b == b'\r' || b == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line).trim().to_ascii_lowercase();
            if line.starts_with("callsign") {
                s.write_all(format!("{}\r", callsign.to_ascii_uppercase()).as_bytes())?;
            } else if line.starts_with("password") {
                s.write_all(format!("{CMS_TELNET_PASSWORD}\r").as_bytes())?;
                return Ok((s, pending));
            }
        }
        // A prompt may not end its line: look at what is there.
        let text = String::from_utf8_lossy(&pending)
            .trim()
            .to_ascii_lowercase();
        if text.starts_with("callsign") && text.ends_with(':') {
            pending.clear();
            s.write_all(format!("{}\r", callsign.to_ascii_uppercase()).as_bytes())?;
        } else if text.starts_with("password") && text.ends_with(':') {
            s.write_all(format!("{CMS_TELNET_PASSWORD}\r").as_bytes())?;
            return Ok((s, Vec::new()));
        }
        let n = s.read(&mut buf)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "closed before the login",
            ));
        }
        pending.extend_from_slice(&buf[..n]);
    }
}

/// Runs one exchange over `link`: offers every message of the outbox, keeps what arrives in the
/// inbox and moves what went to `sent`. `first` is what already arrived before the session.
/// `progress` hears every event as it happens.
///
/// # Errors
///
/// When the link fails, the session fails or the mailbox cannot be written. Messages received
/// before the failure are kept; messages sent stay in the outbox unless the server went on
/// after them.
pub fn over<L: Read + Write>(
    link: &mut L,
    first: &[u8],
    mailbox: &Mailbox,
    account: &Account,
    target: &str,
    mut progress: impl FnMut(&Event),
) -> Result<Report, Error> {
    let mut outbound = Vec::new();
    for s in mailbox.list(Folder::Out).map_err(Error::Mailbox)? {
        let Ok(m) = mailbox.get(Folder::Out, &s.mid) else {
            continue;
        };
        outbound.push(Outgoing {
            mid: s.mid,
            subject: m.subject(),
            data: m.to_bytes(),
        });
    }
    // Oldest first, as they were written.
    outbound.reverse();
    let mut session = Session::new(Config {
        mycall: account.callsign.clone(),
        targetcall: target.to_string(),
        locator: account.locator.clone(),
        password: account.password.clone(),
        agent: account.agent.clone(),
        outbound,
        have: mailbox.known(),
    });
    let mut report = Report::default();
    let mut buf = vec![0u8; 4096];
    let mut input = first.to_vec();
    loop {
        let fed = session.feed(&input);
        input.clear();
        while let Some(e) = session.next_event() {
            progress(&e);
            take(&e, mailbox, &mut report)?;
        }
        fed.map_err(Error::Session)?;
        let out = session.take_output();
        if !out.is_empty() {
            link.write_all(&out).map_err(Error::Link)?;
            link.flush().map_err(Error::Link)?;
        }
        if session.is_done() {
            return Ok(report);
        }
        let n = link.read(&mut buf).map_err(Error::Link)?;
        if n == 0 {
            return Err(Error::Link(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the server closed the connection",
            )));
        }
        input.extend_from_slice(&buf[..n]);
    }
}

fn take(e: &Event, mailbox: &Mailbox, report: &mut Report) -> Result<(), Error> {
    match e {
        Event::Received { mid, data } => {
            let m = Message::parse(data).map_err(|err| {
                Error::Session(b2f::Error::Protocol(format!("{mid} does not read: {err}")))
            })?;
            mailbox.put(Folder::In, &m).map_err(Error::Mailbox)?;
            if let Some(p) = new_account_password(&m) {
                report.new_password = Some(p);
            }
            report.received.push(mid.clone());
        }
        Event::Sent { mid } | Event::AlreadyThere { mid } => {
            mailbox
                .move_to(Folder::Out, Folder::Sent, mid)
                .map_err(Error::Mailbox)?;
            report.sent.push(mid.clone());
        }
        Event::Deferred { mid } => report.deferred.push(mid.clone()),
        Event::Remote(r) => report.remote.clone_from(r),
        Event::Said(s) => report.said.push(s.clone()),
        Event::Pending { .. } | Event::Receiving { .. } | Event::Done => {}
    }
    Ok(())
}

/// Connects to Winlink's servers and runs one exchange.
///
/// # Errors
///
/// As [`connect_cms`] and [`over`].
pub fn with_cms(
    address: &str,
    mailbox: &Mailbox,
    account: &Account,
    progress: impl FnMut(&Event),
) -> Result<Report, Error> {
    let (mut link, first) = connect_cms(address, &account.callsign).map_err(Error::Link)?;
    let result = over(&mut link, &first, mailbox, account, CMS_TARGET, progress);
    let _ = link.shutdown(std::net::Shutdown::Both);
    result
}

/// The password in Winlink's welcome to a new account (from `SERVICE`, subject "Your New
/// Winlink Account"): the quoted word of 6 to 12 letters and digits in a sentence that speaks of
/// the password, and is not the callsign. Pat reads it the same way.
#[must_use]
pub fn new_account_password(m: &Message) -> Option<String> {
    let from = m.get("From").unwrap_or("").trim();
    if !from.eq_ignore_ascii_case("SERVICE")
        || !m
            .subject()
            .trim()
            .eq_ignore_ascii_case("Your New Winlink Account")
    {
        return None;
    }
    let to = m.get("To").unwrap_or("").trim().to_ascii_uppercase();
    let body = m.body_text();
    for sentence in body.split(['.', '!', '?']) {
        if !sentence.to_ascii_lowercase().contains("password") {
            continue;
        }
        let bytes: Vec<char> = sentence.chars().collect();
        for (i, &q) in bytes.iter().enumerate() {
            if !matches!(q, '\'' | '"' | '`') {
                continue;
            }
            let word: String = bytes[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            let closed = bytes
                .get(i + 1 + word.chars().count())
                .is_some_and(|c| matches!(c, '\'' | '"' | '`'));
            if closed && (6..=12).contains(&word.len()) && word.to_ascii_uppercase() != to {
                return Some(word);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Draft;

    #[test]
    fn reads_the_new_accounts_password_as_pat_does() {
        // Pat's own example of the welcome (app/account_activation.go).
        let m = Message::from_draft(&Draft {
            mid: "ACT000000001".into(),
            from: "SERVICE".into(),
            to: vec!["LA5NTA".into()],
            subject: "Your New Winlink Account".into(),
            body: "A new Winlink account for 'LA5NTA' has been activated. The next time you connect to a Winlink server or gateway you will be required to use 'K1CHN7' as your account password (no quotes).".into(),
            date: "2026/12/22 12:00".into(),
            ..Draft::default()
        })
        .unwrap();
        assert_eq!(new_account_password(&m).as_deref(), Some("K1CHN7"));
        let mut other = m.clone();
        other.headers.retain(|(k, _)| k != "From");
        other.headers.push(("From".into(), "W1AW".into()));
        assert_eq!(new_account_password(&other), None);
    }
}
