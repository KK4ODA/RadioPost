// SPDX-License-Identifier: MIT OR Apache-2.0
//! Phase 2: Aether FM inside the app, and RadioPost mail over it.
//!
//! The station is Aether's own daemon (`aetherd`), run as a library on a thread of its own
//! ([`aetherd::daemon::run_embedded`]). Its sound card is the app's: Kotlin records and plays the
//! USB interface with Android's audio classes and moves the samples through [`Radio::captured`]
//! and [`Radio::fill`]. Its keying is the app's too: the station asks [`Keyer`], which Kotlin
//! answers by raising RTS on the interface's CP210x. Everything else talks to the station as any
//! program on a computer does, through its control API on the phone's loopback
//! (`ws://127.0.0.1:8515/v1`): the RadioPost client's calls and listening, and the screens'
//! readings.
//!
//! Audio crosses the boundary as little-endian 32-bit floats in bytes, at 48 kHz mono.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aetherd::audio::{AudioConfig, ExternalCard, ExternalFeed};
use aetherd::daemon::{Embedded, Ended, run_embedded};
use aetherd::ptt::{Ptt, PttError};
use radiopost::message::key;
use radiopost_client::session::{self, HangUp, Kind, Listening, Options, Stop};
use radiopost_client::store::Store;
use serde_json::{Value, json};

use crate::aprs::{self, AprsMessage, AprsStation, Book, Precision};
use crate::phone::{Draft, PhoneError};

/// The station's control port on the phone's loopback.
pub const CONTROL_PORT: u16 = 8515;

/// Lines of what happened kept for the screen.
const LINES_KEPT: usize = 300;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn failed(why: impl ToString) -> PhoneError {
    PhoneError::Failed {
        why: why.to_string(),
    }
}

/// The radio's keying, done by the app: RTS on the interface's serial chip, or nothing for VOX.
/// Each call answers `None` when done, or why not.
#[uniffi::export(with_foreign)]
pub trait Keyer: Send + Sync {
    /// Key the transmitter.
    fn key(&self) -> Option<String>;
    /// Release it.
    fn unkey(&self) -> Option<String>;
    /// What keys the radio, for the station's log: "DigiRig RTS".
    fn describe(&self) -> String;
}

/// [`Keyer`] as the station's [`Ptt`].
struct AppPtt(Arc<dyn Keyer>);

impl Ptt for AppPtt {
    fn key(&mut self) -> Result<(), PttError> {
        self.0
            .key()
            .map_or(Ok(()), |why| Err(PttError::Backend(why)))
    }

    fn unkey(&mut self) -> Result<(), PttError> {
        self.0
            .unkey()
            .map_or(Ok(()), |why| Err(PttError::Backend(why)))
    }

    fn describe(&self) -> String {
        self.0.describe()
    }
}

/// The radio's CAT port, done by the app: the serial data of the interface's CP210x (the
/// DigiRig Mobile's), which the app holds since Android gives USB devices to apps only.
/// A radio's own TNC, reached by the app over Bluetooth: KISS bytes out to it.
#[uniffi::export(with_foreign)]
pub trait Tnc: Send + Sync {
    /// Send these bytes to the radio; `None` when sent, or why not.
    fn write(&self, bytes: Vec<u8>) -> Option<String>;
    /// The radio, in a few words, for the log.
    fn describe(&self) -> String;
}

/// A radio's TNC in use: where the bytes go and the stream read from it.
struct TncLink {
    port: Arc<dyn Tnc>,
    link: crate::tnc::Link,
}

#[uniffi::export(with_foreign)]
pub trait CatPort: Send + Sync {
    /// Send these bytes; `None` when sent, or why not.
    fn write(&self, bytes: Vec<u8>) -> Option<String>;
    /// Up to `max` bytes the radio sent, waiting up to `wait_ms` for the first; empty when
    /// nothing came.
    fn read(&self, max: u32, wait_ms: u32) -> Vec<u8>;
    /// Drop what the radio sent and nobody read.
    fn clear(&self);
    /// What the port is, for the station's log: "CP2102N at 38400 Bd".
    fn describe(&self) -> String;
}

/// [`CatPort`] as the byte stream Aether's CAT keying speaks over.
struct AppLink(Arc<dyn CatPort>);

impl std::io::Read for AppLink {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let max = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let got = self.0.read(max, 300);
        if got.is_empty() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let n = got.len().min(buffer.len());
        buffer[..n].copy_from_slice(&got[..n]);
        Ok(n)
    }
}

impl std::io::Write for AppLink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        match self.0.write(bytes.to_vec()) {
            None => Ok(bytes.len()),
            Some(why) => Err(std::io::Error::other(why)),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl aetherd::ptt::CatLink for AppLink {
    fn clear_input(&mut self) {
        self.0.clear();
    }
}

/// Keying by the interface's RTS, everything else (the dial, the mode, the meter) by CAT: a
/// radio whose CAT is on the DigiRig's serial data and whose PTT is on its RTS line.
struct RtsAndCat {
    rts: AppPtt,
    cat: Box<dyn Ptt>,
}

impl Ptt for RtsAndCat {
    fn key(&mut self) -> Result<(), PttError> {
        self.rts.key()
    }
    fn unkey(&mut self) -> Result<(), PttError> {
        self.rts.unkey()
    }
    fn describe(&self) -> String {
        format!(
            "{}; the dial by {}",
            self.rts.describe(),
            self.cat.describe()
        )
    }
    fn frequency_hz(&mut self) -> Option<u64> {
        self.cat.frequency_hz()
    }
    fn fault(&self) -> Option<String> {
        self.cat.fault()
    }
    fn can_tune(&self) -> bool {
        self.cat.can_tune()
    }
    fn set_frequency_hz(&mut self, hz: u64) -> Result<(), PttError> {
        self.cat.set_frequency_hz(hz)
    }
    fn s_meter(&mut self) -> Option<aetherd::ptt::SMeter> {
        self.cat.s_meter()
    }
    fn reads_meter(&self) -> bool {
        self.cat.reads_meter()
    }
    fn settings(&mut self) -> Vec<(&'static str, String)> {
        self.cat.settings()
    }
    fn radio_transmitting(&mut self) -> Option<bool> {
        self.cat.radio_transmitting()
    }
    fn reads_transmit(&self) -> bool {
        self.cat.reads_transmit()
    }
    fn power_w(&mut self) -> Option<f64> {
        self.cat.power_w()
    }
    fn reads_power(&self) -> bool {
        self.cat.reads_power()
    }
    fn take_notes(&mut self) -> Vec<String> {
        self.cat.take_notes()
    }
    fn rig_mode(&mut self) -> Option<aetherd::ptt::RigMode> {
        self.cat.rig_mode()
    }
    fn reads_mode(&self) -> bool {
        self.cat.reads_mode()
    }
    fn set_rig_mode(
        &mut self,
        want: aetherd::ptt::ModeWant,
    ) -> Result<aetherd::ptt::RigMode, PttError> {
        self.cat.set_rig_mode(want)
    }
    fn request_readings(&mut self, asked: aetherd::ptt::Asked) {
        self.cat.request_readings(asked);
    }
    fn take_readings(&mut self) -> Vec<aetherd::ptt::Readings> {
        self.cat.take_readings()
    }
}

/// How the station is set up: the air, and on HF the radio's CAT and the rules. The app keeps
/// it (Account, Station) and hands it over at each start.
#[derive(Debug, Clone, uniffi::Record)]
pub struct StationSetup {
    /// `fm` (a handheld or an FM mobile) or `hf`.
    pub air: String,
    /// On HF: 2300 or 500 Hz.
    pub bandwidth_hz: u32,
    /// The rules Aether checks on HF: `us-fcc-part97`, or `none` (another administration's,
    /// which the operator keeps).
    pub rules: String,
    /// The operator's licence class under the US rules: `technician`, `general`, `advanced`,
    /// `extra`.
    pub license_class: String,
    /// The radio's CAT commands: `none`, `yaesu`, `kenwood` or `icom`.
    pub cat: String,
    /// An Icom's CI-V address (0x94 for an IC-7300).
    pub civ_address: u8,
    /// Key the radio by a CAT command; else by the interface's RTS.
    pub key_by_cat: bool,
}

impl StationSetup {
    fn hf(&self) -> bool {
        self.air == "hf"
    }

    fn protocol(&self) -> Option<aetherd::ptt::CatProtocol> {
        use aetherd::ptt::CatProtocol;
        match self.cat.as_str() {
            "yaesu" => Some(CatProtocol::Yaesu),
            "kenwood" => Some(CatProtocol::Kenwood),
            "icom" => Some(CatProtocol::Icom {
                address: self.civ_address,
            }),
            _ => None,
        }
    }
}

/// The station's keying for one run: the app's RTS (or VOX, or the CM108), CAT over the app's
/// port, or RTS with CAT beside it.
fn keying_for(
    setup: &StationSetup,
    keyer: &Arc<dyn Keyer>,
    cat: Option<&Arc<dyn CatPort>>,
) -> Result<Box<dyn Ptt>, String> {
    let rts = AppPtt(Arc::clone(keyer));
    let (Some(protocol), Some(port), true) = (setup.protocol(), cat, setup.hf()) else {
        return Ok(Box::new(rts));
    };
    let name = port.describe();
    let ptt = aetherd::ptt::CatPtt::over(
        &name,
        Box::new(AppLink(Arc::clone(port))),
        protocol,
        aetherd::ptt::CatInput::Data,
    )
    .map_err(|e| e.to_string())?;
    // on a thread of its own, as on a computer: a radio that stops answering must not stop
    // the modem
    let cat: Box<dyn Ptt> = Box::new(aetherd::ptt::ThreadedPtt::spawn(ptt));
    if setup.key_by_cat {
        Ok(cat)
    } else {
        Ok(Box::new(RtsAndCat { rts, cat }))
    }
}

/// The setup's settings in the station's file: the air, the HF bandwidth and the rules. `None`
/// when the file has them already, or does not read as TOML.
fn with_setup(text: &str, setup: &StationSetup) -> Option<String> {
    use toml_edit::{DocumentMut, Item, Table, value};
    let mut doc: DocumentMut = text.parse().ok()?;
    let before = doc.to_string();
    for section in ["radio", "regulatory"] {
        if !doc.contains_table(section) {
            doc.insert(section, Item::Table(Table::new()));
        }
    }
    let hf = setup.hf();
    doc["radio"]["air"] = value(if hf { "hf" } else { "fm" });
    if hf {
        let hz = if setup.bandwidth_hz == 500 { 500 } else { 2300 };
        doc["radio"]["bandwidth"] = value(i64::from(hz));
        let rules = if setup.rules == "none" {
            "none"
        } else {
            "us-fcc-part97"
        };
        doc["regulatory"]["profile"] = value(rules);
        doc["regulatory"]["control"] = value("local");
        doc["regulatory"]["sideband"] = value("usb");
        if !setup.license_class.is_empty() {
            doc["regulatory"]["license_class"] = value(setup.license_class.as_str());
        }
    } else {
        doc["regulatory"]["profile"] = value("none");
    }
    let after = doc.to_string();
    (after != before).then_some(after)
}

/// What the station is doing, for the screen.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RadioState {
    /// The station runs.
    pub running: bool,
    /// Why it stopped, when it stopped by itself.
    pub stopped_because: Option<String>,
    /// A call or session under way, and with whom.
    pub calling: Option<String>,
    /// Listening for P2P calls.
    pub listening: bool,
    /// Where the station listens, as the modem says: "145.530 MHz", or why it cannot.
    pub listen_note: Option<String>,
}

/// One message of the radio mailbox.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RadioMessage {
    /// Its content ID.
    pub id: String,
    /// Who sent it.
    pub from: String,
    /// Who it is for.
    pub to: String,
    /// Its subject.
    pub subject: String,
    /// When it was written, Unix seconds.
    pub date: u64,
    /// Its text.
    pub text: String,
    /// The folder it is in; for a message in the trash, the folder it was deleted from.
    pub was: RadioFolder,
    /// Read on this phone (always true outside the inbox).
    pub seen: bool,
    /// The files it carries.
    pub files: Vec<RadioFile>,
    /// For an outbox message already handed to a gateway: the gateway, which passes it on as it is.
    pub queued_at: Option<String>,
    /// Its form, as the screens fill it in, when it carries one this phone holds the template of.
    pub form: Option<crate::forms::FormFill>,
    /// The note written below a form (with no form, the same as `text`).
    pub note: String,
}

/// A file a radio message carries.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RadioFile {
    /// Its name.
    pub name: String,
    /// Its media type.
    pub mime: String,
    /// Its size in bytes.
    pub size: u64,
}

/// The radio mailbox's folders.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum RadioFolder {
    /// Mail that came over the radio.
    Inbox,
    /// Mail waiting for the next call.
    Outbox,
    /// Mail that went.
    Sent,
    /// Mail deleted on this phone, until the trash is emptied.
    Trash,
}

impl RadioFolder {
    fn of(folder: radiopost_client::store::Folder) -> Self {
        use radiopost_client::store::Folder as F;
        match folder {
            F::Inbox => Self::Inbox,
            F::Outbox => Self::Outbox,
            F::Sent => Self::Sent,
        }
    }

    fn store(self) -> Option<radiopost_client::store::Folder> {
        use radiopost_client::store::Folder as F;
        match self {
            Self::Inbox => Some(F::Inbox),
            Self::Outbox => Some(F::Outbox),
            Self::Sent => Some(F::Sent),
            Self::Trash => None,
        }
    }
}

/// The radio inbox messages read on this phone, by content ID, in `radio-read.json`.
const READ: &str = "radio-read.json";

/// A gateway's FM channel, from the gateway list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FmChannel {
    /// The gateway's callsign.
    pub callsign: String,
    /// The channel, Hz.
    pub dial_hz: u64,
    /// The channel's width, Hz (12 500 or 25 000).
    pub width_hz: Option<u64>,
    /// How long a call must keep trying when the gateway scans, seconds.
    pub scan_s: Option<u64>,
    /// How far it is, km, from the grid square.
    pub km: Option<f64>,
}

#[derive(Default)]
struct Shared {
    lines: VecDeque<String>,
    stopped_because: Option<String>,
    calling: Option<String>,
    listening: bool,
    listen_note: Option<String>,
}

impl Shared {
    fn say(&mut self, line: &str) {
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(line.to_owned());
    }
}

/// Aether FM in the app, and the radio mailbox.
#[derive(uniffi::Object)]
pub struct Radio {
    home: PathBuf,
    feed: Arc<Mutex<Option<ExternalFeed>>>,
    stop: Mutex<Option<Arc<AtomicBool>>>,
    station: Mutex<Option<JoinHandle<()>>>,
    listen_stop: Mutex<Option<Arc<AtomicBool>>>,
    hang_up: HangUp,
    shared: Arc<Mutex<Shared>>,
    /// Held while a call runs or the mailbox is changed: the client's home is written by both.
    mailbox: Mutex<()>,
    /// APRS heard and sent (phase 3).
    aprs: Arc<Mutex<Book>>,
    /// The setup the station runs on.
    setup: Mutex<Option<StationSetup>>,
    /// A radio's own TNC, when one is connected: APRS then goes through it, not the station.
    tnc: Arc<Mutex<Option<TncLink>>>,
    /// Where frames heard go while a packet Winlink session runs.
    packet: Arc<Mutex<Option<PacketSlot>>>,
}

/// A packet Winlink session's ear: frames heard through the outlet it was lent are sent on.
struct PacketSlot {
    to: Sender<Vec<u8>>,
    station: bool,
}

/// What a packet session's frames go out through.
enum Outlet {
    /// The radio's own KISS TNC, over Bluetooth.
    Tnc(Arc<dyn Tnc>),
    /// The station's own 1200 Bd AFSK, through the radio interface (a DigiRig): the frames
    /// as `datagram.send` takes them, waiting for a clear channel.
    Station,
}

/// A radio's TNC, or the station's own packet modem, lent to one AX.25 connected-mode link
/// (packet Winlink): frames heard passed on by [`Radio::tnc_heard`] or the station's `packet`
/// events. The loan ends when it is dropped.
pub struct PacketTnc {
    outlet: Outlet,
    heard: Receiver<Vec<u8>>,
    slot: Arc<Mutex<Option<PacketSlot>>>,
    start: Instant,
}

impl radiopost_winlink::packet::Tnc for PacketTnc {
    fn send(&mut self, frame: &[u8]) -> std::io::Result<()> {
        let broken = |why: String| std::io::Error::new(std::io::ErrorKind::BrokenPipe, why);
        match &self.outlet {
            Outlet::Tnc(port) => match port.write(crate::tnc::kiss_of(frame)) {
                None => Ok(()),
                Some(why) => Err(broken(format!("the radio's TNC: {why}"))),
            },
            Outlet::Station => {
                use base64::Engine as _;
                let data = base64::engine::general_purpose::STANDARD.encode(frame);
                ask_station(
                    "datagram.send",
                    &json!({"data": data, "frame_type": 0, "wait_for_clear": true}),
                )
                .map(|_| ())
                .map_err(|why| broken(format!("the station: {why}")))
            }
        }
    }

    fn receive(&mut self, until: f64) -> std::io::Result<Option<Vec<u8>>> {
        let wait = (until - self.now()).max(0.0);
        match self.heard.recv_timeout(Duration::from_secs_f64(wait)) {
            Ok(f) => Ok(Some(f)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "the radio's TNC was disconnected, or the station stopped",
            )),
        }
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}

impl Drop for PacketTnc {
    fn drop(&mut self) {
        if let Ok(mut s) = self.slot.lock() {
            *s = None;
        }
    }
}

fn station_dir(home: &Path) -> PathBuf {
    home.join("aether")
}

/// What the app needs in a station file whatever wrote it last (an earlier version, or Aether's
/// own `config.set`, which writes every section with its defaults): sessions recorded, a log
/// file, and packet (APRS) sent as plain AX.25 rather than FX.25. `None` when it has them all,
/// or when the file does not read as TOML (Aether then says why at start).
fn newer_sections(text: &str, dir: &Path) -> Option<String> {
    use toml_edit::{DocumentMut, Item, Table, value};
    let mut doc: DocumentMut = text.parse().ok()?;
    let mut changed = false;
    let mut set = |section: &str, key: &str, wanted: Item, keep: &dyn Fn(&Item) -> bool| {
        if !doc.contains_table(section) {
            doc.insert(section, Item::Table(Table::new()));
        }
        let Some(table) = doc[section].as_table_mut() else {
            return;
        };
        if table.get(key).is_some_and(keep) {
            return;
        }
        table.insert(key, wanted);
        changed = true;
    };
    set("record", "auto", value(true), &|i| {
        i.as_bool() == Some(true)
    });
    set("kiss", "packet_format", value("hdlc"), &|i| {
        i.as_str().is_some_and(|f| f != "fx25")
    });
    let log = dir.join("aetherd.log").to_string_lossy().into_owned();
    set("log", "file", value(log), &|i| {
        i.as_str().is_some_and(|f| !f.is_empty())
    });
    changed.then(|| doc.to_string())
}

/// The station's file: written whole the first time, its callsign and grid kept up to date
/// after, every other setting as the station's own `config.set` left it.
fn write_station(dir: &Path, callsign: &str, grid: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("station.toml");
    let callsign_line = format!("callsign = {}", toml_string(callsign));
    if let Ok(text) = std::fs::read_to_string(&path) {
        let mut changed = false;
        let lines: Vec<String> = text
            .lines()
            .map(|l| {
                if l.starts_with("callsign = ") && l != callsign_line {
                    changed = true;
                    callsign_line.clone()
                } else {
                    l.to_owned()
                }
            })
            .collect();
        let mut text = lines.join("\n") + "\n";
        // 0.3.1: files written before keep a log, record sessions and send APRS as plain AX.25
        if let Some(added) = newer_sections(&text, dir) {
            text = added;
            changed = true;
        }
        if changed {
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
        }
        return Ok(path);
    }
    let text = format!(
        "# Aether FM inside RadioPost for Android. The app writes this file once; the station's\n\
         # settings change it after.\n\
         schema_version = {schema}\n\
         {callsign_line}\n\
         \n\
         [operator]\n\
         grid = {grid}\n\
         rig = \"handheld\"\n\
         \n\
         [radio]\n\
         air = \"fm\"\n\
         \n\
         [control]\n\
         bind = \"127.0.0.1:{CONTROL_PORT}\"\n\
         \n\
         [host]\n\
         enabled = false\n\
         \n\
         [regulatory]\n\
         profile = \"none\"\n\
         control = \"local\"\n\
         \n\
         [record]\n\
         auto = true\n\
         send_to_project = false\n\
         \n\
         [kiss]\n\
         packet_format = \"hdlc\"\n\
         \n\
         [log]\n\
         file = {log}\n",
        schema = aetherd::config::SCHEMA_VERSION,
        grid = toml_string(grid),
        log = toml_string(&dir.join("aetherd.log").to_string_lossy()),
    );
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

fn toml_string(s: &str) -> String {
    let escaped: String = s
        .chars()
        .filter(|c| !c.is_control())
        .flat_map(|c| match c {
            '"' => vec!['\\', '"'],
            '\\' => vec!['\\', '\\'],
            c => vec![c],
        })
        .collect();
    format!("\"{escaped}\"")
}

fn to_bytes(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

fn from_bytes(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

fn adapter() -> String {
    format!("ws://127.0.0.1:{CONTROL_PORT}/v1")
}

fn options(hang_up: &HangUp) -> Options {
    let mut opts = Options::new(&adapter());
    opts.app = format!("RadioPost for Android {}", env!("CARGO_PKG_VERSION"));
    opts.hang_up = Some(hang_up.clone());
    opts
}

/// The inbox messages read. Where no list was kept yet (an older version), every message then
/// in the inbox counts as read, so an update does not mark old mail new.
fn read_ids(home: &Path, store: &Store) -> Vec<String> {
    match std::fs::read(home.join(READ)) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => {
            let all: Vec<String> = store.inbox.iter().map(|a| a.id.text()).collect();
            let _ = keep_read(home, &all);
            all
        }
    }
}

fn keep_read(home: &Path, read: &[String]) -> Result<(), PhoneError> {
    let bytes = serde_json::to_vec(read).map_err(failed)?;
    std::fs::write(home.join(READ), bytes).map_err(failed)
}

/// A draft as a RadioPost message from the account.
fn message_of(
    store: &Store,
    home: &Path,
    draft: &Draft,
) -> Result<radiopost::message::Message, PhoneError> {
    let me = store.me().map_err(failed)?;
    let split = |s: &str| -> Vec<String> {
        s.split([',', ';'])
            .map(|a| radiopost::address::lowercase(a.trim()))
            .filter(|a| !a.is_empty())
            .collect()
    };
    let to = split(&draft.to);
    if to.is_empty() {
        return Err(failed("say who it is for"));
    }
    let form = match &draft.form {
        Some(fill) => Some(
            crate::forms::form_of(&radiopost_client::templates::held(home), fill)
                .map_err(failed)?,
        ),
        None => None,
    };
    radiopost_client::compose::Draft {
        from: me.address.clone(),
        to,
        cc: split(&draft.cc),
        date: now(),
        subject: draft.subject.clone(),
        body: radiopost_client::compose::normalise(&draft.text),
        files: draft
            .attachments
            .iter()
            .map(|a| radiopost_client::compose::File {
                name: a.name.clone(),
                media_type: a.mime.clone(),
                data: a.bytes.clone(),
            })
            .collect(),
        priority: 0,
        reply_to: None,
        form,
    }
    .message()
    .map_err(failed)
}

/// A content ID from its text, as the screens hand it back.
fn content_id(text: &str) -> Result<radiopost::crypto::ContentId, PhoneError> {
    radiopost::crypto::ContentId::from_text(text)
        .ok_or_else(|| failed("that is not a message's ID"))
}

fn text_of(map: &radiopost::cbor::Value, k: i64) -> String {
    map.get(k)
        .and_then(radiopost::cbor::Value::as_text)
        .unwrap_or("")
        .to_owned()
}

#[uniffi::export]
impl Radio {
    /// The radio of the phone whose home is `home` (the same as [`crate::phone::Phone`]'s).
    #[uniffi::constructor]
    pub fn new(home: String) -> Arc<Self> {
        Arc::new(Self {
            home: PathBuf::from(&home),
            feed: Arc::new(Mutex::new(None)),
            stop: Mutex::new(None),
            station: Mutex::new(None),
            listen_stop: Mutex::new(None),
            hang_up: HangUp::new(),
            shared: Arc::new(Mutex::new(Shared::default())),
            mailbox: Mutex::new(()),
            aprs: Arc::new(Mutex::new(Book::open(Path::new(&home)))),
            tnc: Arc::new(Mutex::new(None)),
            packet: Arc::new(Mutex::new(None)),
            setup: Mutex::new(None),
        })
    }

    /// Starts the station with the enrolled callsign, `grid` (four or six characters, or
    /// empty) and the app's keying. A station already running is left as it is.
    ///
    /// `setup` says the air and, on HF, the radio's CAT, which goes over `cat` when the app
    /// has the interface's serial data.
    pub fn start(
        &self,
        grid: String,
        keyer: Arc<dyn Keyer>,
        setup: StationSetup,
        cat: Option<Arc<dyn CatPort>>,
    ) -> Result<(), PhoneError> {
        if self.running() {
            return Ok(());
        }
        let callsign = {
            let store = Store::open(&self.home).map_err(failed)?;
            store
                .me()
                .map_err(|_| failed("enroll the phone first: the station needs its callsign"))?
                .operator
        };
        let path = write_station(&station_dir(&self.home), &callsign, &grid).map_err(failed)?;
        if let Some(text) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| with_setup(&t, &setup))
        {
            std::fs::write(&path, text).map_err(failed)?;
        }
        *self.setup.lock().map_err(failed)? = Some(setup.clone());
        let stop = Arc::new(AtomicBool::new(false));
        *self.stop.lock().map_err(failed)? = Some(Arc::clone(&stop));
        let shared = Arc::clone(&self.shared);
        let feeds = Arc::clone(&self.feed);
        let aprs_stop = Arc::clone(&stop);
        if let Ok(mut s) = shared.lock() {
            s.stopped_because = None;
            s.say(&format!(
                "station starting as {callsign} on {}",
                if setup.hf() {
                    format!("HF at {} Hz", setup.bandwidth_hz)
                } else {
                    "FM".to_owned()
                }
            ));
        }
        let thread = std::thread::Builder::new()
            .name("aether".into())
            .spawn(move || {
                let why = loop {
                    let ptt = match keying_for(&setup, &keyer, cat.as_ref()) {
                        Ok(ptt) => ptt,
                        Err(why) => break Some(format!("the radio's CAT: {why}")),
                    };
                    // a card a run: a setting that needs a restart starts the station again
                    let (card, feed) =
                        ExternalCard::new(&AudioConfig::default(), "the radio interface (USB)");
                    if let Ok(mut f) = feeds.lock() {
                        *f = Some(feed);
                    }
                    let ended = run_embedded(Embedded {
                        config: path.clone(),
                        audio: Box::new(card),
                        ptt,
                        stop: Arc::clone(&stop),
                    });
                    match ended {
                        Ok(Ended::Restart) if !stop.load(Ordering::SeqCst) => {
                            if let Ok(mut s) = shared.lock() {
                                s.say("station restarting for a setting");
                            }
                        }
                        Ok(_) => break None,
                        Err(why) => break Some(why),
                    }
                };
                if let Ok(mut f) = feeds.lock() {
                    *f = None;
                }
                if let Ok(mut s) = shared.lock() {
                    match &why {
                        Some(w) => s.say(&format!("station stopped: {w}")),
                        None => s.say("station stopped"),
                    }
                    s.stopped_because = why;
                }
            })
            .map_err(failed)?;
        *self.station.lock().map_err(failed)? = Some(thread);
        let (book, shared, me) = (Arc::clone(&self.aprs), Arc::clone(&self.shared), callsign);
        let (tnc, packet) = (Arc::clone(&self.tnc), Arc::clone(&self.packet));
        let _ = std::thread::Builder::new()
            .name("aprs".into())
            .spawn(move || hear_aprs(&aprs_stop, &book, &shared, &tnc, &packet, &me));
        Ok(())
    }

    /// Stops the station: a session under way is ended on the air first.
    pub fn stop(&self) {
        self.listen(false);
        if let Ok(stop) = self.stop.lock() {
            if let Some(s) = stop.as_ref() {
                s.store(true, Ordering::SeqCst);
            }
        }
        let thread = self.station.lock().ok().and_then(|mut t| t.take());
        if let Some(t) = thread {
            let _ = t.join();
        }
        if let Ok(mut f) = self.feed.lock() {
            *f = None;
        }
    }

    /// Whether the station runs.
    pub fn running(&self) -> bool {
        self.station
            .lock()
            .ok()
            .and_then(|t| t.as_ref().map(|t| !t.is_finished()))
            .unwrap_or(false)
    }

    /// Audio the interface captured: 48 kHz mono floats; `lost` frames it skipped before them.
    pub fn captured(&self, audio: Vec<u8>, lost: u32) {
        if let Ok(f) = self.feed.lock() {
            if let Some(feed) = f.as_ref() {
                feed.captured(&from_bytes(&audio), lost as usize);
            }
        }
    }

    /// What the interface plays next: `frames` 48 kHz mono floats, silence where nothing is
    /// queued. `delay_s` is how long after now the first of them leaves the device.
    pub fn fill(&self, frames: u32, delay_s: f64) -> Vec<u8> {
        let mut out = vec![0.0f32; frames as usize];
        if let Ok(f) = self.feed.lock() {
            if let Some(feed) = f.as_ref() {
                feed.fill(&mut out, delay_s);
            }
        }
        to_bytes(&out)
    }

    /// The interface went away (`Some`, why) or came back (`None`): the station keys nothing
    /// while it is gone.
    pub fn set_fault(&self, fault: Option<String>) {
        if let Ok(f) = self.feed.lock() {
            if let Some(feed) = f.as_ref() {
                feed.set_fault(fault);
            }
        }
    }

    /// Asks the station `method` with `params` (JSON), as its control API takes them, and
    /// answers its result's JSON (a refusal is the error, in the station's words): `status`, `beacon`, `tune`, `config.set`, `heard.list` and the rest.
    pub fn ask(&self, method: String, params: String) -> Result<String, PhoneError> {
        let body: Value = if params.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params).map_err(failed)?
        };
        ask_station(&method, &body)
            .map(|v| v.to_string())
            .map_err(failed)
    }

    /// Starts (`on`) or stops a recording of everything the station hears and sends, for
    /// tests such as APRS that are no session (sessions are recorded by themselves). Answers
    /// the recording's file name, or what the station said.
    pub fn record(&self, on: bool) -> Result<String, PhoneError> {
        if on {
            ask_station("record.start", &json!({"notes": "RadioPost for Android"}))
                .map(|v| v["path"].as_str().unwrap_or_default().to_owned())
                .map_err(failed)
        } else {
            ask_station("record.stop", &json!({}))
                .map(|_| String::new())
                .map_err(failed)
        }
    }

    /// Sends the station's log, settings and recordings of the last `hours` (audio included)
    /// to the Aether project's upload folder, as Aether's own Send files does. Answers the zip's
    /// name; how the upload ends is said in the station's lines.
    pub fn send_to_project(&self, hours: f64, note: String) -> Result<String, PhoneError> {
        let prepared = ask_station(
            "share.prepare",
            &json!({"hours": hours.clamp(0.25, 48.0), "audio": true}),
        )
        .map_err(failed)?;
        let name = prepared["name"].as_str().unwrap_or_default().to_owned();
        ask_station(
            "share.upload",
            &json!({
                "name": name,
                "endpoint": aetherd::upload::PROJECT_ENDPOINT,
                "note": format!("RadioPost for Android. {note}"),
            }),
        )
        .map_err(failed)?;
        let shared = Arc::clone(&self.shared);
        let bytes = prepared["bytes"].as_u64().unwrap_or(0);
        if let Ok(mut s) = shared.lock() {
            s.say(&format!(
                "Sending {name} ({} kB) to the project…",
                bytes / 1000
            ));
        }
        let zip = name.clone();
        std::thread::spawn(move || {
            let name = zip;
            for _ in 0..600 {
                std::thread::sleep(Duration::from_secs(2));
                let Ok(status) = ask_station("status", &json!({})) else {
                    continue;
                };
                let up = &status["upload"];
                let line = match up["state"].as_str() {
                    Some("done") => format!("Sent {name} to the project."),
                    Some("failed") => format!(
                        "{name} was not sent: {}",
                        up["error"].as_str().unwrap_or("no reason given")
                    ),
                    _ => continue,
                };
                if let Ok(mut s) = shared.lock() {
                    s.say(&line);
                }
                return;
            }
        });
        Ok(name)
    }

    /// What the station and the mailbox have said, oldest first.
    pub fn lines(&self) -> Vec<String> {
        self.shared
            .lock()
            .map(|s| s.lines.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// What the station is doing.
    pub fn state(&self) -> RadioState {
        let running = self.running();
        let s = self.shared.lock();
        match s {
            Ok(s) => RadioState {
                running,
                stopped_because: s.stopped_because.clone(),
                calling: s.calling.clone(),
                listening: s.listening,
                listen_note: s.listen_note.clone(),
            },
            Err(_) => RadioState {
                running,
                stopped_because: None,
                calling: None,
                listening: false,
                listen_note: None,
            },
        }
    }

    /// The gateways' FM channels, nearest first: from `lat`, `lon` when given (the phone's
    /// position), else from the grid square kept.
    pub fn fm_channels(
        &self,
        lat: Option<f64>,
        lon: Option<f64>,
    ) -> Result<Vec<FmChannel>, PhoneError> {
        let store = Store::open(&self.home).map_err(failed)?;
        let mut out = Vec::new();
        for g in store.gateways_ranked_from(lat.zip(lon)) {
            let Some(callsign) = g["callsign"].as_str() else {
                continue;
            };
            for c in g["channels"].as_array().into_iter().flatten() {
                if c["modem"].as_str() != Some("aether-fm") {
                    continue;
                }
                let Some(dial_hz) = c["dial_hz"].as_u64() else {
                    continue;
                };
                out.push(FmChannel {
                    callsign: callsign.to_owned(),
                    dial_hz,
                    width_hz: c["bandwidth_hz"].as_u64(),
                    scan_s: c["scan_s"].as_u64(),
                    km: g["km"].as_f64(),
                });
            }
        }
        Ok(out)
    }

    /// The gateways' HF channels (Aether's), with each one's chance of a call connecting now,
    /// best first: from `lat`, `lon` when given (the phone's position), else from the grid
    /// square kept. Without the engine ([`set_engine`]) they come nearest first, unpredicted.
    pub fn hf_channels(
        &self,
        lat: Option<f64>,
        lon: Option<f64>,
    ) -> Result<Vec<HfChannel>, PhoneError> {
        let store = Store::open(&self.home).map_err(failed)?;
        let from = lat.zip(lon);
        let mut gateways: Vec<Value> = store
            .gateways_ranked_from(from)
            .into_iter()
            .filter_map(|mut g| {
                let channels: Vec<Value> = g["channels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["modem"].as_str() == Some("aether"))
                    .filter(|c| c["dial_hz"].as_u64().is_some_and(|h| h < 30_000_000))
                    .cloned()
                    .collect();
                (!channels.is_empty()).then(|| {
                    g["channels"] = Value::Array(channels);
                    g
                })
            })
            .collect();
        if let Some(hf) = ENGINE.get() {
            let position = radiopost_client::selection::position::Position::open(&self.home);
            position.adopt_grid(store.grid.as_deref());
            let (kept, station, bands) = position.for_hf();
            let here = from
                .map(|(lat, lon)| radioprop_geo::LatLon { lat, lon })
                .or(kept);
            let when = i64::try_from(now()).unwrap_or(i64::MAX);
            hf.judge(here, &station, &bands, &mut gateways, (when, true), None);
        }
        let mut out = Vec::new();
        for g in &gateways {
            let Some(callsign) = g["callsign"].as_str() else {
                continue;
            };
            for c in g["channels"].as_array().into_iter().flatten() {
                let Some(dial_hz) = c["dial_hz"].as_u64() else {
                    continue;
                };
                let hf = &c["hf"];
                out.push(HfChannel {
                    callsign: callsign.to_owned(),
                    dial_hz,
                    bandwidth_hz: c["bandwidth_hz"].as_u64(),
                    scan_s: c["scan_s"].as_u64(),
                    km: g["km"].as_f64(),
                    band: hf["band"].as_str().map(str::to_owned),
                    chance: hf["chance"].as_f64(),
                    words: hf["words"]
                        .as_str()
                        .unwrap_or("No HF prediction: the engine is not set up")
                        .to_owned(),
                });
            }
        }
        // best chance first; unpredicted ones after, nearest first as listed
        out.sort_by(|a, b| {
            b.chance
                .unwrap_or(-1.0)
                .total_cmp(&a.chance.unwrap_or(-1.0))
        });
        Ok(out)
    }

    /// Whether the station runs on HF with no CAT, so its dial must be said for the rules.
    fn hf_without_cat(&self) -> bool {
        self.setup
            .lock()
            .ok()
            .and_then(|s| s.clone())
            .is_some_and(|s| s.hf() && s.protocol().is_none())
    }

    /// The forms this phone holds: the published ones, then any kept.
    pub fn forms(&self) -> Vec<crate::forms::FormTemplate> {
        crate::forms::templates(&self.home)
    }

    /// Why a form filled in is not ready to go, or `None` when it is.
    pub fn form_problem(&self, fill: crate::forms::FormFill) -> Option<String> {
        crate::forms::problem(&self.home, &fill)
    }

    /// Puts a message in the radio outbox, for the next call to a gateway or a station.
    pub fn queue(&self, draft: Draft) -> Result<String, PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let message = message_of(&store, &self.home, &draft)?;
        let id = store.queue(&message).map_err(failed)?;
        Ok(id.text())
    }

    /// Puts an edited message in the place of outbox message `id`; refused once it is queued
    /// at a gateway or has gone.
    pub fn replace(&self, id: String, draft: Draft) -> Result<String, PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let old = content_id(&id)?;
        let message = message_of(&store, &self.home, &draft)?;
        let new = store.replace(&old, &message).map_err(failed)?;
        Ok(new.text())
    }

    /// Moves a message of a folder to the trash. It is deleted on this phone only: the post
    /// office, a gateway and other stations keep what they hold.
    pub fn delete(&self, folder: RadioFolder, id: String) -> Result<(), PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let f = folder
            .store()
            .ok_or_else(|| failed("use Delete for good in the trash"))?;
        store.delete(f, &content_id(&id)?, now()).map_err(failed)
    }

    /// Puts a message of the trash back in `was`, the folder it was deleted from.
    pub fn restore(&self, was: RadioFolder, id: String) -> Result<(), PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let f = was
            .store()
            .ok_or_else(|| failed("that message was not in a folder"))?;
        store.restore(&content_id(&id)?, f).map_err(failed)
    }

    /// Deletes a message of the trash for good.
    pub fn purge(&self, was: RadioFolder, id: String) -> Result<(), PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let f = was
            .store()
            .ok_or_else(|| failed("that message was not in a folder"))?;
        store.purge(&content_id(&id)?, f).map_err(failed)
    }

    /// Empties the trash. Returns how many messages went.
    pub fn empty_trash(&self) -> Result<u32, PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        Ok(store.empty_trash().map_err(failed)? as u32)
    }

    /// File `index` of message `id`, its bytes.
    pub fn file(&self, id: String, index: u32) -> Result<Vec<u8>, PhoneError> {
        let store = Store::open(&self.home).map_err(failed)?;
        let m = store.message(&content_id(&id)?).map_err(failed)?;
        radiopost_client::compose::files_of(&m)
            .into_iter()
            .nth(index as usize)
            .map(|f| f.data)
            .ok_or_else(|| failed("that file is not in the message"))
    }

    /// Marks a radio inbox message read or unread on this phone.
    pub fn set_seen(&self, id: String, seen: bool) -> Result<(), PhoneError> {
        let _g = self.mailbox.lock().map_err(failed)?;
        let store = Store::open(&self.home).map_err(failed)?;
        let mut read = read_ids(&self.home, &store);
        read.retain(|r| *r != id);
        if seen {
            read.push(id);
        }
        keep_read(&self.home, &read)
    }

    /// The radio mailbox's folder, newest first.
    pub fn folder(&self, folder: RadioFolder) -> Result<Vec<RadioMessage>, PhoneError> {
        let store = Store::open(&self.home).map_err(failed)?;
        let ids: Vec<(radiopost::ContentId, RadioFolder)> = match folder {
            RadioFolder::Inbox => store.inbox.iter().map(|a| (a.id, folder)).collect(),
            RadioFolder::Outbox => store.outbox.iter().map(|w| (w.id, folder)).collect(),
            RadioFolder::Sent => store.sent.iter().map(|id| (*id, folder)).collect(),
            RadioFolder::Trash => store
                .trash
                .iter()
                .map(|t| (t.was.id(), RadioFolder::of(t.was.folder())))
                .collect(),
        };
        let read = if matches!(folder, RadioFolder::Inbox | RadioFolder::Trash) {
            read_ids(&self.home, &store)
        } else {
            Vec::new()
        };
        let templates = radiopost_client::templates::held(&self.home);
        let mut out: Vec<RadioMessage> = ids
            .iter()
            .filter_map(|(id, was)| store.message(id).ok().map(|m| (id, *was, m)))
            .map(|(id, was, m)| {
                let map = m.map();
                let text = id.text();
                RadioMessage {
                    from: m.from().unwrap_or("").to_owned(),
                    to: m.recipients().join(", "),
                    subject: text_of(map, key::SUBJECT),
                    date: map
                        .get(key::DATE)
                        .and_then(radiopost::cbor::Value::as_u64)
                        .unwrap_or(0),
                    text: radiopost_client::compose::text_of(&m, &templates),
                    seen: !matches!(was, RadioFolder::Inbox) || read.contains(&text),
                    was,
                    files: radiopost_client::compose::files_of(&m)
                        .into_iter()
                        .map(|f| RadioFile {
                            size: f.data.len() as u64,
                            name: f.name,
                            mime: f.media_type,
                        })
                        .collect(),
                    queued_at: store.queued_for(id).map(|q| q.gateway.clone()),
                    form: radiopost::forms::Form::of(&m)
                        .and_then(|f| crate::forms::fill_of(&f, &templates)),
                    note: text_of(map, key::BODY),
                    id: text,
                }
            })
            .collect();
        out.sort_by_key(|m| std::cmp::Reverse(m.date));
        Ok(out)
    }

    /// Calls the gateway `callsign` on its FM channel `dial_hz` and carries a session: what
    /// waits goes, mail for the account comes. Blocks until the session is over; returns what
    /// it did, in words.
    pub fn call_gateway(
        &self,
        callsign: String,
        dial_hz: u64,
        scan_s: Option<u64>,
    ) -> Result<String, PhoneError> {
        self.call(&callsign, Kind::Gateway, Some(dial_hz), scan_s, None)
    }

    /// Calls the station `callsign` (P2P) on `dial_hz`, or where the radio is, through the
    /// digipeater `via` when one is named (Aether FM's, its ADR-0152).
    pub fn call_station(
        &self,
        callsign: String,
        dial_hz: Option<u64>,
        via: Option<String>,
    ) -> Result<String, PhoneError> {
        let via = via
            .map(|v| v.trim().to_ascii_uppercase())
            .filter(|v| !v.is_empty());
        self.call(&callsign, Kind::Station, dial_hz, None, via)
    }

    /// Ends the call or session under way: `now` aborts, else it closes when what is under way
    /// has gone.
    pub fn hang_up(&self, now: bool) {
        self.hang_up
            .ask(if now { Stop::Abort } else { Stop::Disconnect });
    }

    /// Keeps the operator's grid square (four or six characters, or empty to clear it), for
    /// ranking gateways and for the station's beacons; tells a running station at once.
    pub fn set_grid(&self, grid: String) -> Result<(), PhoneError> {
        {
            let _g = self.mailbox.lock().map_err(failed)?;
            let mut store = Store::open(&self.home).map_err(failed)?;
            store
                .set_grid(Some(grid.as_str()).filter(|g| !g.trim().is_empty()))
                .map_err(failed)?;
        }
        if self.running() {
            ask_station("config.set", &json!({"operator.grid": grid.trim()})).map_err(failed)?;
        }
        Ok(())
    }

    /// Sends an APRS position beacon now, on the radio's frequency (which must be 144.390 MHz):
    /// `precision` is `exact`, `grid6` or `grid4`; `comment` follows the position.
    pub fn aprs_beacon(
        &self,
        lat: f64,
        lon: f64,
        precision: String,
        comment: String,
    ) -> Result<(), PhoneError> {
        let precision = Precision::of(&precision)
            .ok_or_else(|| failed("precision is exact, grid6 or grid4"))?;
        let me = self.callsign()?;
        send_routed(
            &self.tnc,
            &me,
            &aprs::position_info(lat, lon, precision, &comment),
        )
        .map_err(failed)?;
        if let Ok(mut s) = self.shared.lock() {
            s.say("APRS position sent");
        }
        Ok(())
    }

    /// Sends an APRS message to `to`; it goes again until acknowledged, four times in all.
    pub fn aprs_send(&self, to: String, text: String) -> Result<(), PhoneError> {
        let to = to.trim().to_ascii_uppercase();
        if to.is_empty() || to.len() > 9 {
            return Err(failed("an APRS callsign is 1 to 9 characters"));
        }
        if text.trim().is_empty() {
            return Err(failed("say something"));
        }
        let me = self.callsign()?;
        let (_, info) = self
            .aprs
            .lock()
            .map_err(failed)?
            .outgoing(&me, &to, text.trim(), now());
        send_routed(&self.tnc, &me, &info).map_err(failed)
    }

    /// The APRS stations heard, newest first, with distance and bearing from `lat`, `lon`.
    pub fn aprs_heard(&self, lat: Option<f64>, lon: Option<f64>) -> Vec<AprsStation> {
        self.aprs
            .lock()
            .map(|b| aprs::heard_from(&b.heard, lat.zip(lon)))
            .unwrap_or_default()
    }

    /// The APRS messages, oldest first.
    pub fn aprs_messages(&self) -> Vec<AprsMessage> {
        self.aprs
            .lock()
            .map(|b| b.messages.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Sends APRS through a radio's own TNC from now on (its KISS mode, over Bluetooth), the
    /// station or no station, and lends it to packet Winlink ([`Radio::packet_tnc`]). APRS
    /// needs the phone enrolled: its frames go as its callsign.
    pub fn tnc_attach(&self, port: Arc<dyn Tnc>) -> Result<(), PhoneError> {
        let name = port.describe();
        *self.tnc.lock().map_err(failed)? = Some(TncLink {
            port,
            link: crate::tnc::Link::default(),
        });
        if let Ok(mut s) = self.shared.lock() {
            s.say(&format!("APRS through {name}"));
        }
        Ok(())
    }

    /// Stops using the radio's TNC: APRS goes through the station again.
    pub fn tnc_detach(&self, why: Option<String>) {
        let gone = self.tnc.lock().ok().and_then(|mut t| t.take());
        if let Ok(mut p) = self.packet.lock() {
            // a packet session reading the TNC hears it gone
            if p.as_ref().is_some_and(|s| !s.station) {
                *p = None;
            }
        }
        if let (Some(t), Ok(mut s)) = (gone, self.shared.lock()) {
            s.say(&match why {
                Some(w) => format!("{} disconnected: {w}", t.port.describe()),
                None => format!("{} disconnected", t.port.describe()),
            });
        }
    }

    /// Bytes the radio's TNC sent (empty on a tick, about every two seconds): frames heard go
    /// into the APRS book, messages to this station are acknowledged, and messages not yet
    /// acknowledged go again when due.
    pub fn tnc_heard(&self, bytes: Vec<u8>) {
        // a phone not enrolled at a post office still reads its TNC for packet Winlink; it
        // sends and acknowledges no APRS without a callsign
        let me = self.callsign().unwrap_or_default();
        let (heard, port) = {
            let Ok(mut t) = self.tnc.lock() else { return };
            let Some(t) = t.as_mut() else { return };
            let Ok(mut book) = self.aprs.lock() else {
                return;
            };
            (
                t.link.heard(&bytes, &mut book, &me, now()),
                Arc::clone(&t.port),
            )
        };
        if !heard.frames.is_empty() {
            if let Ok(p) = self.packet.lock() {
                if let Some(slot) = p.as_ref().filter(|s| !s.station) {
                    for f in &heard.frames {
                        let _ = slot.to.send(f.clone());
                    }
                }
            }
        }
        let mut said = heard.said;
        for frame in heard.replies {
            if let Some(why) = port.write(frame) {
                said.push(format!("APRS frame not sent to the radio's TNC: {why}"));
            }
        }
        if let Ok(mut s) = self.shared.lock() {
            for line in &said {
                s.say(line);
            }
        }
    }

    /// Turns P2P listening on or off: while on, calls to this callsign are answered, one after
    /// another, until it is turned off.
    pub fn listen(&self, on: bool) {
        let mut slot = match self.listen_stop.lock() {
            Ok(s) => s,
            Err(_) => return,
        };
        if !on {
            if let Some(stop) = slot.take() {
                stop.store(true, Ordering::SeqCst);
            }
            return;
        }
        if slot.is_some() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        *slot = Some(Arc::clone(&stop));
        let home = self.home.clone();
        let shared = Arc::clone(&self.shared);
        let mut opts = options(&self.hang_up);
        opts.stop = Some(Arc::clone(&stop));
        if let Ok(mut s) = shared.lock() {
            s.listening = true;
            s.say("listening for P2P calls");
        }
        let _ = std::thread::Builder::new()
            .name("p2p-listen".into())
            .spawn(move || {
                let said = Arc::clone(&shared);
                let mut say = move |line: &str| {
                    if let Ok(mut s) = said.lock() {
                        s.say(line);
                    }
                };
                let told_to = Arc::clone(&shared);
                let mut told = move |event: Listening| {
                    let Ok(mut s) = told_to.lock() else { return };
                    match event {
                        Listening::Waiting(at) => {
                            s.listen_note = Some(match at.dial_hz {
                                Some(hz) => format!("answering on {}", mhz(hz)),
                                None => "answering where the radio is".to_owned(),
                            });
                        }
                        Listening::Called(who) => {
                            s.say(&format!("{who} called"));
                            s.calling = Some(who);
                        }
                        Listening::Ended(result) => {
                            s.calling = None;
                            s.say(&ended_words(&result));
                        }
                        Listening::Held(why) => {
                            s.listen_note = Some(format!("cannot listen: {why}"));
                        }
                    }
                };
                session::keep_listening(&home, &opts, &mut say, &mut told);
                if let Ok(mut s) = shared.lock() {
                    s.listening = false;
                    s.listen_note = None;
                    s.say("stopped listening");
                }
            });
    }
}

impl Radio {
    fn callsign(&self) -> Result<String, PhoneError> {
        let store = Store::open(&self.home).map_err(failed)?;
        Ok(store
            .me()
            .map_err(|_| failed("enroll the phone first"))?
            .operator)
    }

    fn call(
        &self,
        remote: &str,
        kind: Kind,
        dial_hz: Option<u64>,
        scan_s: Option<u64>,
        via: Option<String>,
    ) -> Result<String, PhoneError> {
        if !self.running() {
            return Err(failed("start the radio first"));
        }
        let was_listening = self.state().listening;
        if was_listening {
            self.listen(false);
            // the listening connection lets go of the station before the call takes it
            std::thread::sleep(Duration::from_millis(500));
        }
        let remote = remote.trim().to_ascii_uppercase();
        // a radio Aether cannot read: the dial the operator set it to is the one the rules check
        if let (Some(hz), true) = (dial_hz, self.hf_without_cat()) {
            let _ = ask_station("config.set", &json!({"regulatory": {"dial_hz": hz}}));
        }
        let result = {
            let _g = self.mailbox.lock().map_err(failed)?;
            let mut store = Store::open(&self.home).map_err(failed)?;
            let mut opts = options(&self.hang_up);
            opts.dial_hz = dial_hz;
            opts.tune_back = false;
            opts.call_s = scan_s;
            opts.via = via.iter().cloned().collect();
            self.hang_up.clear();
            if let Ok(mut s) = self.shared.lock() {
                s.calling = Some(remote.clone());
                s.say(&format!(
                    "calling {remote}{}{}",
                    via.as_ref()
                        .map(|v| format!(" via {v}"))
                        .unwrap_or_default(),
                    dial_hz
                        .map(|h| format!(" on {}", mhz(h)))
                        .unwrap_or_default()
                ));
            }
            let shared = Arc::clone(&self.shared);
            let mut say = move |line: &str| {
                if let Ok(mut s) = shared.lock() {
                    s.say(line);
                }
            };
            session::call(&mut store, &remote, kind, &opts, &mut say)
        };
        let words = ended_words(&result);
        if let Ok(mut s) = self.shared.lock() {
            s.calling = None;
            s.say(&words);
        }
        if was_listening {
            self.listen(true);
        }
        result.map(|_| words).map_err(failed)
    }
}

/// Asks the station `method` with `body` through its control API, and answers its result.
fn ask_station(method: &str, body: &Value) -> Result<Value, String> {
    let url = format!("http://127.0.0.1:{CONTROL_PORT}/v1/{method}");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut answer = agent
        .post(&url)
        .send_json(body)
        .map_err(|e| format!("the station does not answer: {e}"))?;
    let text = answer
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if v["ok"] == true {
        Ok(v["result"].clone())
    } else {
        Err(v["error"]["message"]
            .as_str()
            .map_or_else(|| v["error"].to_string(), str::to_owned))
    }
}

/// A gateway's HF channel, from the gateway list, with its prediction now.
#[derive(Debug, Clone, uniffi::Record)]
pub struct HfChannel {
    /// The gateway's callsign.
    pub callsign: String,
    /// The channel's dial, Hz (USB).
    pub dial_hz: u64,
    /// Its bandwidth, Hz (2300 or 500).
    pub bandwidth_hz: Option<u64>,
    /// How long a call must keep trying when the gateway scans, seconds.
    pub scan_s: Option<u64>,
    /// How far it is, km.
    pub km: Option<f64>,
    /// The band ("40m"), when predicted.
    pub band: Option<String>,
    /// The chance a call connects now, 0 to 1, when predicted.
    pub chance: Option<f64>,
    /// The prediction in words, or why there is none.
    pub words: String,
}

/// The VOACAP engine the app unpacked (`bin/voacapl` and `itshfbc` under it), set once.
static ENGINE: std::sync::OnceLock<radiopost_client::selection::hf::Hf> =
    std::sync::OnceLock::new();

/// Says where the app put the VOACAP engine: a folder holding `bin/voacapl` (a link to the
/// app's own `libvoacapl.so`) and `itshfbc`. Answers why the engine cannot run, or `None`.
#[uniffi::export]
pub fn set_engine(dir: String) -> Option<String> {
    let dir = PathBuf::from(dir);
    let hf = radiopost_client::selection::hf::Hf::bundled(Some(&dir))
        .with_evidence(radiopost_client::selection::evidence::Evidence::off());
    let why = hf.status()["why"].as_str().map(str::to_owned);
    let _ = ENGINE.set(hf);
    why
}

impl Radio {
    /// Lends the radio's TNC to one connected-mode link until the loan is dropped, or with no
    /// TNC the station's own packet modem while it runs on FM.
    ///
    /// # Errors
    /// When neither is there, or another link holds it.
    pub fn packet_tnc(&self) -> Result<PacketTnc, String> {
        let port = self
            .tnc
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .map(|t| Arc::clone(&t.port));
        let outlet = match port {
            Some(p) => Outlet::Tnc(p),
            None if self.running()
                && !self
                    .setup
                    .lock()
                    .is_ok_and(|s| s.as_ref().is_some_and(StationSetup::hf)) =>
            {
                Outlet::Station
            }
            None if self.running() => {
                return Err(
                    "packet goes on FM: start the station on FM, or connect the radio's TNC".into(),
                );
            }
            None => {
                return Err(
                    "start the station on FM (the radio interface), or connect the radio's TNC, on the Radio tab"
                        .into(),
                );
            }
        };
        let mut slot = self.packet.lock().map_err(|e| e.to_string())?;
        if slot.is_some() {
            return Err("a packet session is already running".into());
        }
        let (to, heard) = channel();
        *slot = Some(PacketSlot {
            to,
            station: matches!(outlet, Outlet::Station),
        });
        Ok(PacketTnc {
            outlet,
            heard,
            slot: Arc::clone(&self.packet),
            start: Instant::now(),
        })
    }
}

/// Puts an APRS frame with `info` on the air as `me`: through the radio's TNC when one is
/// connected, else through the station.
fn send_routed(tnc: &Mutex<Option<TncLink>>, me: &str, info: &str) -> Result<(), String> {
    let port = tnc
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|t| Arc::clone(&t.port));
    match port {
        Some(p) => match p.write(crate::tnc::frame_of(me, info)?) {
            None => Ok(()),
            Some(why) => Err(format!("the radio's TNC: {why}")),
        },
        None => send_aprs(me, info),
    }
}

/// Puts an APRS frame with `info` on the air as `me`: plain AX.25 as 1200 Bd packet.
fn send_aprs(me: &str, info: &str) -> Result<(), String> {
    let frame = aether_packet::ax25::ui_frame(me, aprs::TOCALL, info.as_bytes(), &aprs::PATH)
        .map_err(|e| format!("{me} cannot be an APRS source: {e:?}"))?;
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(&frame);
    ask_station("datagram.send", &json!({"data": data, "frame_type": 0})).map(|_| ())
}

/// Hears the station's `packet` events while it runs: APRS frames into the book, an
/// acknowledgement for each message to `me`, and messages not yet acknowledged sent again.
fn hear_aprs(
    stop: &AtomicBool,
    book: &Mutex<Book>,
    shared: &Mutex<Shared>,
    tnc: &Mutex<Option<TncLink>>,
    packet: &Mutex<Option<PacketSlot>>,
    me: &str,
) {
    use base64::Engine as _;
    use std::net::TcpStream;
    let say = |line: &str| {
        if let Ok(mut s) = shared.lock() {
            s.say(line);
        }
    };
    while !stop.load(Ordering::SeqCst) {
        let Ok(tcp) = TcpStream::connect(("127.0.0.1", CONTROL_PORT)) else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        let _ = tcp.set_read_timeout(Some(Duration::from_millis(500)));
        let url = format!("ws://127.0.0.1:{CONTROL_PORT}/v1");
        let Ok((mut ws, _)) = tungstenite::client(url.as_str(), tcp) else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        while !stop.load(Ordering::SeqCst) {
            // with a radio's TNC connected, its own ticks send the messages due
            let through_tnc = tnc.lock().is_ok_and(|t| t.is_some());
            let due = if through_tnc {
                Vec::new()
            } else {
                book.lock().map(|mut b| b.due(now())).unwrap_or_default()
            };
            for info in due {
                if let Err(e) = send_aprs(me, &info) {
                    say(&format!("APRS message not sent again: {e}"));
                }
            }
            let text = match ws.read() {
                Ok(tungstenite::Message::Text(t)) => t.to_string(),
                Ok(_) => continue,
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(_) => break,
            };
            let Ok(v) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            if v["event"] != "packet" {
                continue;
            }
            // an event is `{"event": …, "data": {…}}`: the frame is the detail's `data`
            let detail = &v["data"];
            let Some(frame) = detail["data"]
                .as_str()
                .and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok())
            else {
                continue;
            };
            if let Ok(p) = packet.lock() {
                if let Some(slot) = p.as_ref().filter(|s| s.station) {
                    let _ = slot.to.send(frame.clone());
                }
            }
            let reply = book.lock().ok().and_then(|mut b| b.take(&frame, me, now()));
            if let Some(m) = detail["monitor"].as_str() {
                say(&format!("Packet heard: {m}"));
            } else {
                say(&format!(
                    "Packet heard: {} bytes, not read as AX.25",
                    frame.len()
                ));
            }
            if let Some((to, ack)) = reply {
                let info = format!(":{:<9}:{ack}", to.to_ascii_uppercase());
                if let Err(e) = send_aprs(me, &info) {
                    say(&format!("APRS acknowledgement not sent: {e}"));
                }
            }
        }
    }
}

/// The Maidenhead grid square of a position, `chars` 4 or 6 characters.
#[uniffi::export]
pub fn grid_square(lat: f64, lon: f64, chars: u32) -> String {
    aprs::grid_of(lat, lon, chars as usize)
}

/// RadioPost's tag for an APRS comment: the FM channel this station takes P2P calls on, as
/// `RP1 145.530`, with `/12.5` or `/25` when the channel's width is known.
#[uniffi::export]
pub fn aprs_tag(dial_hz: u64, width_hz: Option<u64>) -> String {
    aprs::tag(dial_hz, width_hz)
}

fn mhz(hz: u64) -> String {
    format!("{:.4} MHz", hz as f64 / 1e6)
}

fn ended_words(result: &Result<session::Report, String>) -> String {
    match result {
        Err(why) => format!("the call failed: {why}"),
        Ok(r) => {
            let mut words = match &r.failed {
                Some(why) => format!("session with {} ended: {why}", r.remote),
                None => format!("session with {} done", r.remote),
            };
            words.push_str(&format!(
                "; {} sent, {} received",
                r.delivered.len(),
                r.received.len()
            ));
            words
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoKey;

    impl Keyer for NoKey {
        fn key(&self) -> Option<String> {
            None
        }
        fn unkey(&self) -> Option<String> {
            None
        }
        fn describe(&self) -> String {
            "nothing (test)".into()
        }
    }

    /// A station file 0.3.0 wrote gains a log, recorded sessions and plain AX.25 packet, and
    /// still reads; a file that has them is left alone.
    #[test]
    fn an_older_station_file_gains_the_newer_sections() {
        let dir = std::env::temp_dir().join(format!("rp-android-older-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let older = format!(
            "schema_version = {}\ncallsign = \"KK4ODA\"\n\n[radio]\nair = \"fm\"\n\n\
             [record]\nsend_to_project = false\n",
            aetherd::config::SCHEMA_VERSION
        );
        std::fs::write(dir.join("station.toml"), older).expect("written");
        let path = write_station(&dir, "KK4ODA", "").expect("updated");
        let text = std::fs::read_to_string(&path).expect("read");
        let config = aetherd::config::Config::parse(&text).expect("reads");
        assert!(config.record.auto, "{text}");
        assert_eq!(
            config.kiss.packet_format,
            aetherd::config::PacketFormat::Hdlc
        );
        assert!(config.log.file.is_some(), "{text}");
        assert!(newer_sections(&text, &dir).is_none());
        let fresh = std::env::temp_dir().join(format!("rp-android-fresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fresh);
        let path = write_station(&fresh, "KK4ODA", "EM73").expect("written");
        let text = std::fs::read_to_string(&path).expect("read");
        aetherd::config::Config::parse(&text).expect("a new file reads");
        assert!(newer_sections(&text, &fresh).is_none(), "{text}");
        // As Aether's own config.set leaves it: every section, with its defaults (0.3.1 missed
        // this: `[panel.waterfall] auto` read as the recording's, and [kiss] and [log] were there).
        let whole = dir.join("whole.toml");
        let mut config = aetherd::config::Config::parse(&older_text()).expect("reads");
        config.record.auto = false;
        config.log.file = None;
        config.save(&whole).expect("saved");
        let text = std::fs::read_to_string(&whole).expect("read");
        let updated = newer_sections(&text, &dir).expect("changed");
        let config = aetherd::config::Config::parse(&updated).expect("reads");
        assert!(config.record.auto, "{updated}");
        assert_eq!(
            config.kiss.packet_format,
            aetherd::config::PacketFormat::Hdlc
        );
        assert!(config.log.file.is_some(), "{updated}");
        assert!(config.panel.waterfall.auto, "{updated}");
        assert!(newer_sections(&updated, &dir).is_none());
    }

    fn older_text() -> String {
        format!(
            "schema_version = {}\ncallsign = \"KK4ODA\"\n\n[radio]\nair = \"fm\"\n",
            aetherd::config::SCHEMA_VERSION
        )
    }

    /// The station the app writes starts on the FM air, answers its control API on the
    /// loopback, and stops when told.
    #[test]
    fn the_station_runs_on_the_fm_air_and_stops() {
        let dir = std::env::temp_dir().join(format!("rp-android-radio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = write_station(&dir, "KK4ODA", "EM73").expect("written");
        // written again with another callsign, only its line changes
        write_station(&dir, "N0CALL", "").expect("rewritten");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("callsign = \"N0CALL\""), "{text}");
        assert!(text.contains("grid = \"EM73\""), "{text}");

        let (card, feed) = ExternalCard::new(&AudioConfig::default(), "test");
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let station = std::thread::spawn(move || {
            run_embedded(Embedded {
                config: path,
                audio: Box::new(card),
                ptt: Box::new(AppPtt(Arc::new(NoKey))),
                stop: stopping,
            })
        });
        let radio = Radio::new(dir.display().to_string());
        let mut status = None;
        for _ in 0..100 {
            feed.captured(&[0.0; 960], 0);
            let mut out = [0.0f32; 960];
            feed.fill(&mut out, 0.02);
            if let Ok(s) = radio.ask("status".into(), String::new()) {
                status = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let status: Value =
            serde_json::from_str(&status.expect("the station answered")).expect("json");
        assert_eq!(status["air"], "fm", "{status}");
        stop.store(true, Ordering::SeqCst);
        let ended = station.join().expect("joined");
        assert!(matches!(ended, Ok(Ended::Done)), "{ended:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
