// SPDX-License-Identifier: MIT OR Apache-2.0
//! The RadioPost client: the user's device key and credential, their mail, and RP-3 sessions
//! over any modem that has an RPMI adapter (RP-4).
//!
//! * [`store`]: the client's home directory: identity, trusted post offices, messages, folders,
//!   and what is kept between sessions.
//! * [`callsigns`]: the callsigns this computer works, each a home of its own, and the one chosen.
//! * [`compose`]: writing a message (RP-2).
//! * [`addresses`]: the address list, offered as To and Cc are typed.
//! * [`alerts`]: alerts between stations that share a keyword (RP-8), and the page's sound and
//!   notification settings.
//! * [`backups`]: the post office's backups, fetched by its operator's computer by itself.
//! * [`downloads`]: a received message's attachments saved as files, under safe names.
//! * [`session`]: calling a gateway or a station, or answering a station, over RPMI.
//! * [`by_radio`]: enrolling by radio: an application sent to a gateway with no credential, and
//!   the credential kept once the user has compared the post office's key (RP-3 §5.11).
//! * [`online`]: the post office over the Internet: enrollment, renewal, settings, the accept
//!   list, station-to-station sessions reported (RP-5 §6), and the gateways it lists (§4.4).
//! * [`renewal`]: renewing the credential by itself in its last month, over the Internet or by
//!   radio.
//! * [`grid`]: Maidenhead grid squares, to rank gateways by distance.
//! * [`panel`]: the page in `app/ui/` and its JSON API, served on the loopback interface.
//! * [`presence`]: the panel's connection to Aether between calls, which names the app there and
//!   claims nothing.
//! * [`selection`]: the record of every call placed, and why each failed, to choose gateways by.
//! * [`stations`]: the stations the modem has heard, by band, for **Call**'s list in P2P.
//! * [`terminal`]: a terminal on the post office's server, over SSH, for its operators.
//! * [`portable`]: a copy run from a USB stick, everything kept in a `data` folder beside it.
//!
//! `radiopost` is its command-line program; the desktop application (Tauri, D27) is built on the
//! same library. Both keep what they say in [`LOG_FILE`] in the home ([`logfile`]): the first
//! callsign's, which is the computer's.

/// The client's log file, in its home (the first callsign's, for them all): what the program and
/// its window say, dated, and any panic.
pub const LOG_FILE: &str = "radiopost.log";

pub mod accounts;
pub mod addresses;
pub mod alerts;
pub mod backups;
pub mod beacons;
pub mod by_radio;
pub mod callsigns;
pub mod compose;
pub mod contacts;
pub mod downloads;
#[cfg(feature = "eml")]
pub mod eml;
pub mod grid;
pub mod held;
pub mod issue;
pub mod lanes;
pub use radiopost::logfile;
/// The token an Aether on another computer asks for, kept in the first home
/// ([`radiopost_aether::tokens`]): a program names the home at its start, as it names its log.
pub use radiopost_aether::tokens;
pub mod near;
pub mod online;
pub mod panel;
pub mod photos;
pub mod portable;
pub mod presence;
pub mod renewal;
pub mod reports;
pub mod selection;
pub mod session;
pub mod ssids;
pub mod start;
pub mod stations;
pub mod store;
pub mod templates;
pub mod terminal;
