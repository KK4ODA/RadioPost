// SPDX-License-Identifier: MIT OR Apache-2.0
//! The app's Winlink account and mailbox, beside RadioPost's and apart from it (design D58).
//!
//! The mailbox is `radiopost-winlink`'s, under `<home>/winlink/`; the account's callsign and grid
//! square are kept in `<home>/winlink/account.json`. The password is never kept here: the app
//! holds it in the Android Keystore and hands it to [`Winlink::check`] for each exchange.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use radiopost_winlink::b2f::Event;
use radiopost_winlink::exchange::{self, Account};
use radiopost_winlink::mailbox::{Folder, Mailbox};
use radiopost_winlink::message::{self, Draft, Message};
use radiopost_winlink::packet::{self, Config as PacketConfig};
use serde::{Deserialize, Serialize};

use crate::radio::Radio;

/// What went wrong, in words for the screen.
#[derive(Debug, uniffi::Error)]
pub enum WinlinkError {
    /// Anything refused or unreachable.
    Failed { why: String },
}

impl std::fmt::Display for WinlinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed { why } => f.write_str(why),
        }
    }
}

impl std::error::Error for WinlinkError {}

fn failed(why: impl ToString) -> WinlinkError {
    WinlinkError::Failed {
        why: why.to_string(),
    }
}

/// The Winlink account as kept.
#[derive(Debug, Clone, Default, uniffi::Record, Serialize, Deserialize)]
pub struct WinlinkAccount {
    /// The Winlink callsign; empty until set.
    pub callsign: String,
    /// The grid square sent to Winlink.
    pub locator: String,
    /// When mail was last checked, Unix seconds.
    pub last_check: Option<i64>,
    /// What the last check said, in words.
    pub last_said: Option<String>,
}

/// A message as a list shows it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WinlinkSummary {
    /// Its ID.
    pub mid: String,
    /// Its sender.
    pub from: String,
    /// Its recipients.
    pub to: Vec<String>,
    /// Its subject.
    pub subject: String,
    /// When it was written, `YYYY/MM/DD HH:MM` UTC.
    pub date: String,
    /// Its size in bytes.
    pub size: u64,
    /// How many files it carries.
    pub files: u32,
    /// Whether it has been opened.
    pub read: bool,
}

/// A file a message carries.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WinlinkFile {
    /// Its name.
    pub name: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// A whole message.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WinlinkMessage {
    /// Its ID.
    pub mid: String,
    /// Its sender.
    pub from: String,
    /// Its recipients.
    pub to: Vec<String>,
    /// Its copies.
    pub cc: Vec<String>,
    /// Its subject.
    pub subject: String,
    /// When it was written.
    pub date: String,
    /// Its text.
    pub body: String,
    /// Its files.
    pub files: Vec<WinlinkFile>,
}

/// What a check of the mail did.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WinlinkReport {
    /// Messages received.
    pub received: u32,
    /// Messages sent.
    pub sent: u32,
    /// Messages Winlink asked for later.
    pub deferred: u32,
    /// The password Winlink gave a new account: the app keeps it at once.
    pub new_password: Option<String>,
    /// What to tell the user.
    pub said: String,
}

/// The app's Winlink side.
#[derive(uniffi::Object)]
pub struct Winlink {
    dir: PathBuf,
    lock: Mutex<()>,
    progress: Mutex<String>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn folder(name: &str) -> Result<Folder, WinlinkError> {
    Folder::named(name).ok_or_else(|| failed(format!("no folder {name}")))
}

fn load(dir: &Path) -> WinlinkAccount {
    std::fs::read(dir.join("account.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(dir: &Path, a: &WinlinkAccount) -> Result<(), WinlinkError> {
    let tmp = dir.join("account.json.part");
    std::fs::write(&tmp, serde_json::to_vec_pretty(a).map_err(failed)?).map_err(failed)?;
    std::fs::rename(tmp, dir.join("account.json")).map_err(failed)
}

/// `YYYY/MM/DD HH:MM` in UTC for Unix seconds (civil from days, Howard Hinnant's method).
fn b2_date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}/{m:02}/{d:02} {:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60
    )
}

fn summary(s: radiopost_winlink::mailbox::Summary) -> WinlinkSummary {
    WinlinkSummary {
        mid: s.mid,
        from: s.from,
        to: s.to,
        subject: s.subject,
        date: s.date,
        size: s.size,
        files: u32::try_from(s.files).unwrap_or(u32::MAX),
        read: s.read,
    }
}

fn whole(m: &Message) -> WinlinkMessage {
    WinlinkMessage {
        mid: m.mid().to_string(),
        from: m
            .get("From")
            .map(message::shown_address)
            .unwrap_or_default(),
        to: m.all("To").map(message::shown_address).collect(),
        cc: m.all("Cc").map(message::shown_address).collect(),
        subject: m.subject(),
        date: m.get("Date").unwrap_or("").to_string(),
        body: m.body_text(),
        files: m
            .files
            .iter()
            .map(|(name, bytes)| WinlinkFile {
                name: name.clone(),
                bytes: bytes.clone(),
            })
            .collect(),
    }
}

impl Winlink {
    fn mailbox(&self) -> Result<Mailbox, WinlinkError> {
        let a = load(&self.dir);
        if a.callsign.is_empty() {
            return Err(failed("set the Winlink callsign in Settings first"));
        }
        Mailbox::open(&self.dir, &a.callsign).map_err(failed)
    }

    fn say(&self, what: impl Into<String>) {
        if let Ok(mut p) = self.progress.lock() {
            *p = what.into();
        }
    }
}

#[uniffi::export]
impl Winlink {
    /// The Winlink side kept under `home`.
    #[uniffi::constructor]
    pub fn new(home: String) -> Result<Self, WinlinkError> {
        let dir = PathBuf::from(home).join("winlink");
        std::fs::create_dir_all(&dir).map_err(failed)?;
        Ok(Self {
            dir,
            lock: Mutex::new(()),
            progress: Mutex::new(String::new()),
        })
    }

    /// The account as kept.
    pub fn account(&self) -> WinlinkAccount {
        load(&self.dir)
    }

    /// Sets the Winlink callsign and grid square. A callsign is letters, digits and at most one
    /// SSID.
    pub fn set_account(
        &self,
        callsign: String,
        locator: String,
    ) -> Result<WinlinkAccount, WinlinkError> {
        let _g = self.lock.lock().map_err(failed)?;
        let call = callsign.trim().to_ascii_uppercase();
        let ok = (3..=12).contains(&call.len())
            && call.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && call.bytes().filter(|&b| b == b'-').count() <= 1;
        if !ok {
            return Err(failed(format!("{callsign} is not a callsign")));
        }
        let mut a = load(&self.dir);
        if a.callsign != call {
            a.last_check = None;
            a.last_said = None;
        }
        a.callsign = call;
        a.locator = locator.trim().to_string();
        save(&self.dir, &a)?;
        Mailbox::open(&self.dir, &a.callsign).map_err(failed)?;
        Ok(a)
    }

    /// The messages of a folder (`in`, `out`, `sent`, `archive`), newest first.
    pub fn list(&self, folder_name: String) -> Result<Vec<WinlinkSummary>, WinlinkError> {
        let b = self.mailbox()?;
        Ok(b.list(folder(&folder_name)?)
            .map_err(failed)?
            .into_iter()
            .map(summary)
            .collect())
    }

    /// How many received messages are not yet opened.
    pub fn unread(&self) -> u32 {
        let Ok(b) = self.mailbox() else { return 0 };
        let n = b
            .list(Folder::In)
            .map(|l| l.iter().filter(|s| !s.read).count())
            .unwrap_or(0);
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// Opens a message, marking a received one read.
    pub fn open(&self, folder_name: String, mid: String) -> Result<WinlinkMessage, WinlinkError> {
        let b = self.mailbox()?;
        let f = folder(&folder_name)?;
        let m = b.get(f, &mid).map_err(failed)?;
        if f == Folder::In {
            b.mark_read(&mid, true).map_err(failed)?;
        }
        Ok(whole(&m))
    }

    /// Marks a received message read or not.
    pub fn mark_read(&self, mid: String, read: bool) -> Result<(), WinlinkError> {
        self.mailbox()?.mark_read(&mid, read).map_err(failed)
    }

    /// Writes a message into the outbox; it goes at the next check. Returns its ID.
    pub fn write(
        &self,
        to: Vec<String>,
        cc: Vec<String>,
        subject: String,
        body: String,
        files: Vec<WinlinkFile>,
    ) -> Result<String, WinlinkError> {
        let _g = self.lock.lock().map_err(failed)?;
        let a = load(&self.dir);
        let b = self.mailbox()?;
        let clean = |v: Vec<String>| -> Vec<String> {
            v.into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        let t = now();
        let mid = message::new_mid(&a.callsign, &format!("{t}-{}", b.known().len()));
        let m = Message::from_draft(&Draft {
            mid: mid.clone(),
            from: a.callsign.clone(),
            to: clean(to),
            cc: clean(cc),
            subject: subject.trim().to_string(),
            body: body.replace("\r\n", "\n").replace('\n', "\r\n"),
            date: b2_date(t),
            files: files.into_iter().map(|f| (f.name, f.bytes)).collect(),
        })
        .map_err(failed)?;
        b.put(Folder::Out, &m).map_err(failed)?;
        Ok(mid)
    }

    /// Deletes a message.
    pub fn delete(&self, folder_name: String, mid: String) -> Result<(), WinlinkError> {
        self.mailbox()?
            .delete(folder(&folder_name)?, &mid)
            .map_err(failed)
    }

    /// Moves a message to another folder.
    pub fn move_to(&self, from: String, to: String, mid: String) -> Result<(), WinlinkError> {
        self.mailbox()?
            .move_to(folder(&from)?, folder(&to)?, &mid)
            .map_err(failed)
    }

    /// What the check under way is doing, in words.
    pub fn progress(&self) -> String {
        self.progress.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Connects to Winlink's servers over the Internet, sends the outbox and fetches new mail.
    /// `password` is the account's, from the Keystore, or `None` for an account Winlink has not
    /// yet given one. Blocks until done: call it off the main thread.
    pub fn check(
        &self,
        password: Option<String>,
        app_version: String,
    ) -> Result<WinlinkReport, WinlinkError> {
        self.check_at(exchange::CMS_ADDRESS.to_string(), password, app_version)
    }

    /// As [`Winlink::check`], on Winlink's test server, which takes programs not yet on
    /// Winlink's list. Mail there does not reach the Winlink network.
    pub fn check_on_test_server(
        &self,
        password: Option<String>,
        app_version: String,
    ) -> Result<WinlinkReport, WinlinkError> {
        self.check_at(exchange::CMS_TEST_ADDRESS.to_string(), password, app_version)
    }

    /// As [`Winlink::check`], at another address (tests and stand-ins).
    pub fn check_at(
        &self,
        address: String,
        password: Option<String>,
        app_version: String,
    ) -> Result<WinlinkReport, WinlinkError> {
        self.say("Connecting to Winlink");
        self.check_with(password, app_version, |b, account, progress| {
            exchange::with_cms(&address, b, account, progress)
        })
    }

    /// Calls an RMS Packet gateway through the radio's own TNC (KISS over Bluetooth), sends
    /// the outbox and fetches new mail. `gateway` is its callsign with SSID (WD5EMA-10), `via`
    /// the digipeaters, if any. Blocks until done: call it off the main thread.
    pub fn check_by_packet(
        &self,
        radio: Arc<Radio>,
        gateway: String,
        via: Vec<String>,
        password: Option<String>,
        app_version: String,
    ) -> Result<WinlinkReport, WinlinkError> {
        let gateway = gateway.trim().to_ascii_uppercase();
        let via: Vec<String> = via
            .iter()
            .map(|v| v.trim().to_ascii_uppercase())
            .filter(|v| !v.is_empty())
            .collect();
        if gateway.is_empty() {
            return Err(failed("name the gateway to call, such as WD5EMA-10"));
        }
        let tnc = radio.packet_tnc().map_err(failed)?;
        self.say(format!("Calling {gateway} by packet"));
        self.check_with(password, app_version, move |b, account, progress| {
            let via: Vec<&str> = via.iter().map(String::as_str).collect();
            packet::with_rms_packet(tnc, b, account, &gateway, &via, packet_config(), progress)
        })
    }
}

/// The link's settings for a 1200 Bd FM channel through a radio's own TNC.
fn packet_config() -> PacketConfig {
    PacketConfig {
        // the TNC keys and sends; frames are handed to it whole, so its TXDELAY is ours to
        // allow for in T1
        t1_s: 4.0,
        ..PacketConfig::default()
    }
}

impl Winlink {
    /// One exchange by `go`, with the account and the report kept as every way of checking
    /// keeps them.
    fn check_with(
        &self,
        password: Option<String>,
        app_version: String,
        go: impl FnOnce(
            &Mailbox,
            &Account,
            &mut dyn FnMut(&Event),
        ) -> Result<exchange::Report, exchange::Error>,
    ) -> Result<WinlinkReport, WinlinkError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut a = load(&self.dir);
        let b = self.mailbox()?;
        let account = Account {
            callsign: a.callsign.clone(),
            password: password.filter(|p| !p.trim().is_empty()),
            locator: if a.locator.is_empty() {
                "JJ00".into()
            } else {
                a.locator.clone()
            },
            agent: ("RadioPost".into(), app_version),
        };
        let mut progress = |e: &Event| match e {
            Event::Remote(_) => self.say("Signed in"),
            Event::Receiving {
                received, total, ..
            } => {
                self.say(format!("Receiving, {received} of {total} bytes"));
            }
            Event::Received { .. } => self.say("Message received"),
            Event::Sent { .. } | Event::AlreadyThere { .. } => self.say("Message sent"),
            _ => {}
        };
        let result = go(&b, &account, &mut progress);
        self.say("");
        a.last_check = Some(now());
        let report = match result {
            Ok(r) => r,
            Err(e) => {
                a.last_said = Some(e.to_string());
                save(&self.dir, &a)?;
                return Err(failed(e));
            }
        };
        let said = match (report.received.len(), report.sent.len()) {
            (0, 0) => "No new mail".to_string(),
            (r, 0) => format!("{r} received"),
            (0, s) => format!("{s} sent"),
            (r, s) => format!("{r} received, {s} sent"),
        };
        a.last_said = Some(said.clone());
        save(&self.dir, &a)?;
        let count = |v: &Vec<String>| u32::try_from(v.len()).unwrap_or(u32::MAX);
        Ok(WinlinkReport {
            received: count(&report.received),
            sent: count(&report.sent),
            deferred: count(&report.deferred),
            new_password: report.new_password,
            said,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};

    use aetherd::kiss::framing::{Decoded, Decoder};
    use radiopost_winlink::packet::{PacketStream, Tnc as LinkTnc};

    use crate::radio::Tnc;

    /// The phone's TNC: KISS bytes the app would write over Bluetooth go to the gateway.
    struct Bluetooth(Mutex<(Decoder, Sender<Vec<u8>>)>);

    impl Tnc for Bluetooth {
        fn write(&self, bytes: Vec<u8>) -> Option<String> {
            let mut g = self.0.lock().unwrap();
            let (decoder, to) = &mut *g;
            for d in decoder.push(&bytes) {
                if let Decoded::Frame(f) = d {
                    assert_eq!(f.command, 0, "only data frames go to the TNC");
                    let _ = to.send(f.data);
                }
            }
            None
        }
        fn describe(&self) -> String {
            "a stand-in TNC".into()
        }
    }

    /// The gateway's radio: frames from the phone, and its own handed to the phone's TNC.
    struct Gateway {
        heard: Receiver<Vec<u8>>,
        radio: Arc<Radio>,
        start: Instant,
    }

    impl LinkTnc for Gateway {
        fn send(&mut self, frame: &[u8]) -> std::io::Result<()> {
            self.radio.tnc_heard(crate::tnc::kiss_of(frame));
            Ok(())
        }
        fn receive(&mut self, until: f64) -> std::io::Result<Option<Vec<u8>>> {
            let wait = (until - self.now()).max(0.0);
            Ok(self.heard.recv_timeout(Duration::from_secs_f64(wait)).ok())
        }
        fn now(&self) -> f64 {
            self.start.elapsed().as_secs_f64()
        }
    }

    fn line(s: &mut impl std::io::Read, buf: &mut Vec<u8>, tail: &[u8]) -> String {
        let mut chunk = [0u8; 256];
        loop {
            if let Some(i) = buf.windows(tail.len()).position(|w| w == tail) {
                let got: Vec<u8> = buf.drain(..i + tail.len()).collect();
                return String::from_utf8_lossy(&got).into_owned();
            }
            let n = s.read(&mut chunk).unwrap();
            assert!(n > 0, "the phone ended the link early");
            buf.extend_from_slice(&chunk[..n]);
        }
    }

    #[test]
    fn a_packet_check_goes_through_the_radios_tnc() {
        let home = std::env::temp_dir().join(format!("rp-android-wlp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let w = Winlink::new(home.to_string_lossy().into_owned()).unwrap();
        w.set_account("KK4ODA".into(), "EM73WT".into()).unwrap();
        w.write(
            vec!["w1aw@example.org".into()],
            vec![],
            "By packet".into(),
            "Through the radio's TNC.".into(),
            vec![],
        )
        .unwrap();
        let radio = Radio::new(home.join("radio").to_string_lossy().into_owned());
        let refused = w.check_by_packet(
            Arc::clone(&radio),
            "WD5EMA-10".into(),
            vec![],
            Some("FOOBAR".into()),
            "0.5.1".into(),
        );
        assert!(refused.is_err(), "checked with no TNC");

        let (to_gateway, heard) = channel();
        radio
            .tnc_attach(Arc::new(Bluetooth(Mutex::new((
                Decoder::new(1024),
                to_gateway,
            )))))
            .unwrap();
        let theirs = Gateway {
            heard,
            radio: Arc::clone(&radio),
            start: Instant::now(),
        };
        let gateway = std::thread::spawn(move || {
            let mut s = PacketStream::accept(theirs, "WD5EMA-10", PacketConfig::default()).unwrap();
            let mut buf = Vec::new();
            s.write_all(b"[WL2K-5.0-B2FWIHJM$]\r;PQ: 23753528\rWD5EMA-10 >\r")
                .unwrap();
            let hello = line(&mut s, &mut buf, b"F> ");
            assert!(hello.contains(";PR: 72768415\r"), "{hello}");
            assert!(hello.contains("FC EM "), "{hello}");
            let _check = line(&mut s, &mut buf, b"\r");
            // refuse the message: the exchange still ends cleanly
            s.write_all(b"FS -\r").unwrap();
            s.write_all(b"FF\r").unwrap();
            let fq = line(&mut s, &mut buf, b"\r");
            assert_eq!(fq, "FQ\r");
            let mut rest = Vec::new();
            let _ = s.read_to_end(&mut rest);
            s.peer()
        });
        let report = w
            .check_by_packet(
                Arc::clone(&radio),
                "wd5ema-10".into(),
                vec![" ".into()],
                Some("FOOBAR".into()),
                "0.5.1".into(),
            )
            .unwrap();
        assert_eq!(gateway.join().unwrap().as_deref(), Some("KK4ODA"));
        assert_eq!(report.received, 0);
        assert!(radio.packet_tnc().is_ok(), "the TNC was not given back");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn dates_are_b2s() {
        assert_eq!(b2_date(0), "1970/01/01 00:00");
        assert_eq!(b2_date(1_797_940_800), "2026/12/22 12:00");
    }

    #[test]
    fn writes_into_the_outbox_and_lists_it() {
        let home = std::env::temp_dir().join(format!("rp-android-wl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let w = Winlink::new(home.to_string_lossy().into_owned()).unwrap();
        assert!(w.list("in".into()).is_err());
        assert!(w.set_account("bad call!".into(), String::new()).is_err());
        w.set_account("kk4oda".into(), "EM73WT".into()).unwrap();
        let mid = w
            .write(
                vec!["w1aw@example.org".into(), " ".into()],
                vec![],
                "Test".into(),
                "Line one\nLine two".into(),
                vec![],
            )
            .unwrap();
        let out = w.list("out".into()).unwrap();
        assert_eq!(out[0].mid, mid);
        assert_eq!(out[0].to, ["w1aw@example.org"]);
        let m = w.open("out".into(), mid.clone()).unwrap();
        assert_eq!(m.body, "Line one\r\nLine two");
        assert_eq!(m.from, "KK4ODA");
        w.delete("out".into(), mid).unwrap();
        let out = w.list("out".into()).unwrap();
        assert!(out.is_empty(), "left in the outbox: {}", out.len());
        std::fs::remove_dir_all(home).unwrap();
    }
}
