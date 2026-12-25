// SPDX-License-Identifier: MIT OR Apache-2.0
//! A post office's API (RP-5): one domain's mailboxes, accounts, gateways and sessions.
//!
//! [`PostOffice::handle`] takes a request at the post office's clock and returns the status and
//! JSON body RP-5 says. It does no input or output and draws its random values through
//! [`Draw`], so the vectors' published randomness replays it exactly; the service (`serve`) brings
//! the clock, real random numbers and the network, and saves [`State`] after each change.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use ed25519_dalek::SigningKey;
use radiopost::ErrorCode;
use radiopost::address;
use radiopost::base64url;
use radiopost::cbor;
use radiopost::credential::{self, Body, Credential, Refused, Trust, flags};
use radiopost::crypto::{self, ContentId, context};
use radiopost::grant::Grant;
use radiopost::message::{Message, key};
use radiopost::statement::{self, Freshness, REPLAY_S, Statement, TIME_WINDOW_S};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};

/// How long a session lasts (RP-5 §5.2).
pub const SESSION_S: u64 = 3600;
/// How long a token lasts, at most (RP-5 §3.2).
pub const TOKEN_S: u64 = 3600;
/// How long after its end a credential still renews (design 13 §4).
pub use radiopost::credential::LAPSE_GRACE_S;
/// How long a login nonce is good for (RP-5 §3.1).
pub const NONCE_S: u64 = 300;
/// How long a credential lasts (RP-1 §4.2).
pub const CREDENTIAL_S: u64 = 90 * 86_400;
/// How long an enrollment code is good for (RP-5 §8: within days).
pub const CODE_S: u64 = 7 * 86_400;
/// The largest template a client may hand in, in bytes (RP-5 §6.8).
pub const TEMPLATE_MAX: usize = 65_536;
/// How many templates one account may hand in (RP-5 §6.8's `quota-exceeded`): a group's own forms
/// are a handful, and every one is kept in the state the post office writes after each request.
pub const TEMPLATES_PER_ACCOUNT: usize = 100;

/// RP-5 §4.7: a fingerprint as a path writes it, 16 lowercase hex digits.
fn fingerprint_of(text: &str) -> Option<[u8; 8]> {
    if text.len() != 16 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0u8; 8];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// A published template's deterministic CBOR, by its fingerprint (RP-2 §8.1).
fn published_template(fingerprint: [u8; 8]) -> Option<&'static [u8]> {
    static PUBLISHED: std::sync::OnceLock<Vec<([u8; 8], Vec<u8>)>> = std::sync::OnceLock::new();
    PUBLISHED
        .get_or_init(|| {
            radiopost::forms::Template::published()
                .iter()
                .filter_map(|t| Some((t.fingerprint(), t.to_cbor().encode().ok()?)))
                .collect()
        })
        .iter()
        .find(|(f, _)| *f == fingerprint)
        .map(|(_, bytes)| bytes.as_slice())
}

/// Where a post office's random values come from: `(what, n)` gives `n` bytes for the named use.
/// The service draws from the system; the vectors' replay from their published stream.
pub type Draw = Box<dyn FnMut(&str, usize) -> Vec<u8> + Send>;

/// Where a held attachment's data is found, by its `ref` (RP-6 §2.5).
pub type Held = Box<dyn Fn(&[u8]) -> Option<Vec<u8>> + Send>;

/// What a post office is: its domains, its address on the Internet, its key, and the post offices
/// whose credentials it accepts.
#[allow(
    clippy::struct_excessive_bools,
    reason = "four settings, each its own switch"
)]
pub struct Config {
    /// The domains it serves.
    pub domains: Vec<String>,
    /// Its API's base URL (RP-5 §1), which logins, enrollments and registrations sign.
    pub base_url: String,
    /// The key that signs its credentials and documents.
    pub key: SigningKey,
    /// The post offices it knows, itself included: their keys and revocations (RP-1 §5, §7.3).
    pub trust: Trust,
    /// The callsigns that operate it (RP-5 §7.1); none, it offers no operator endpoints.
    pub operators: Vec<String>,
    /// Whether it takes applications for accounts (RP-5 §6.7).
    pub applications_open: bool,
    /// Whether it takes enrollments with a device grant (RP-5 §6.10).
    pub device_grants: bool,
    /// Whether it approves each application as it comes: a test post office (RP-5 §6.7).
    pub automatic_approval: bool,
    /// Whether the air forms it makes are DEFLATE when that is fewer bytes (RP-5 §5.3,
    /// [`crate::air_form`]); off, every one is uncompressed, as the test vectors' are.
    pub compress: bool,
    /// Whether a mail server keeps its accounts' mailboxes (RP-6 §2.6); off at a station with no
    /// Internet, whose users read their mail only by radio, so their copies are not queued for
    /// email.
    pub mail_server: bool,
}

/// A request: method, path under the base URL with its query, bearer token and JSON body.
#[derive(Clone, Debug)]
pub struct Request {
    /// `GET`, `POST`, `PUT` or `DELETE`.
    pub method: String,
    /// The path under the base URL, with its query.
    pub path: String,
    /// The bearer token, when the request has one.
    pub token: Option<String>,
    /// The JSON body.
    pub body: Option<Json>,
}

/// An answer: its HTTP status and JSON body.
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    /// The HTTP status.
    pub status: u16,
    /// The JSON body; a problem (RFC 9457) when the status says one.
    pub body: Option<Json>,
}

impl Response {
    pub(crate) fn ok(status: u16, body: Json) -> Response {
        Response {
            status,
            body: Some(body),
        }
    }

    pub(crate) fn empty() -> Response {
        Response {
            status: 204,
            body: None,
        }
    }
}

/// RP-5 §1: the HTTP status of each RP-0 §9.3 code. `not-authorized` is 401 when the request has
/// no valid token (which the caller says), and 403 when the token may not do what is asked.
#[must_use]
pub fn status_of(code: ErrorCode) -> u16 {
    match code {
        ErrorCode::UnsupportedVersion | ErrorCode::Malformed => 400,
        ErrorCode::NotAuthorized | ErrorCode::RefusedByPolicy => 403,
        ErrorCode::UnknownMessage => 404,
        ErrorCode::AlreadyHave => 409,
        ErrorCode::TooLarge => 413,
        ErrorCode::Busy => 429,
        ErrorCode::Internal => 500,
        ErrorCode::PostOfficeUnreachable => 502,
        ErrorCode::Timeout => 504,
        ErrorCode::QuotaExceeded => 507,
        _ => 422,
    }
}

/// RFC 9457 problem details with RP-5 §1's `code` and `name`, at the status given or the code's.
#[must_use]
pub fn problem(code: ErrorCode, status: Option<u16>) -> Response {
    let status = status.unwrap_or_else(|| status_of(code));
    let name = code.to_string();
    let mut title = name.replace('-', " ");
    if let Some(first) = title.get(..1) {
        title = first.to_uppercase() + &title[1..];
    }
    Response::ok(
        status,
        json!({"type": "about:blank", "title": title, "status": status,
               "code": code.code(), "name": name}),
    )
}

pub(crate) fn refused(id: &str, code: ErrorCode, text: &str) -> Json {
    json!({"id": id, "status": "refused", "code": code.code(), "name": code.to_string(),
           "text": text})
}

fn coded(code: ErrorCode) -> Json {
    json!({"code": code.code(), "name": code.to_string()})
}

/// A message in a mailbox, with the air form the post office made for it once (RP-5 §5.3).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Waiting {
    /// Its serial in the mailbox (RP-3 §6.2).
    pub serial: u64,
    /// Its air form, base64url: the same bytes every time (RP-5 §5.3).
    pub air: String,
    /// Its content ID.
    pub id: String,
    /// The sender's address.
    pub from: String,
    /// The subject.
    pub subject: String,
    /// The priority.
    pub priority: u64,
    /// Picked up (RP-5 §5.5).
    #[serde(default)]
    pub picked: bool,
    /// Its sender is not shown to be licensed (RP-6 §5.1).
    #[serde(default)]
    pub third_party: bool,
    /// When the post office learned it was picked up, for a list's senders (RP-5 §6.9).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub picked_at: u64,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if"
)]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Waiting {
    fn size(&self) -> usize {
        base64url::decode(&self.air).map_or(0, |a| a.len())
    }

    /// The message, from its air form.
    fn message(&self) -> Option<Message> {
        base64url::decode(&self.air).and_then(|a| Message::from_air(&a).ok())
    }

    /// RP-2 `flags` 2: it lists attachments held at the post office.
    fn held(&self) -> bool {
        self.message()
            .and_then(|m| m.map().get(key::FLAGS).and_then(cbor::Value::as_u64))
            .is_some_and(|f| f & 2 != 0)
    }

    fn entry(&self) -> Json {
        json!({"serial": self.serial, "id": self.id, "from": self.from, "subject": self.subject,
               "size": self.size(), "priority": self.priority, "held": self.held(),
               "third_party": self.third_party})
    }
}

/// A one-time enrollment code (RP-5 §6.1).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Code {
    /// The account it is for.
    pub address: String,
    /// The callsign it is for.
    pub operator: String,
    /// The credential's flags (RP-1 §4.1).
    pub flags: u64,
    /// Good until.
    #[serde(default = "never")]
    pub expires: u64,
}

fn never() -> u64 {
    u64::MAX
}

/// Who a token speaks for: the credential it was given for (RP-5 §3.2).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Holder {
    /// The account.
    pub address: String,
    /// The callsign.
    pub operator: String,
    /// The device key, hex.
    pub device: String,
    /// The credential's flags.
    pub flags: u64,
    /// The credential's serial.
    pub serial: u64,
    /// The token's end.
    pub expires: u64,
    /// The credential was revoked only with the post office key that signed it, and this post
    /// office issued it: the token serves `POST /credentials` alone (RP-5 §3.2, §6.2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub renew_only: bool,
}

impl Holder {
    fn gateway(&self) -> bool {
        self.flags & flags::GATEWAY != 0
    }

    fn device(&self) -> [u8; 32] {
        let bytes: Vec<u8> = (0..self.device.len())
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(self.device.get(i..i + 2)?, 16).ok())
            .collect();
        bytes.try_into().unwrap_or([0; 32])
    }
}

/// A session a gateway opened for a user (RP-5 §5.2).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    /// The gateway's callsign.
    pub gateway: String,
    /// The user's account.
    pub address: String,
    /// The content IDs the user's statement offers.
    pub offers: Vec<String>,
    /// The serials its `waiting` listed.
    pub waiting: Vec<u64>,
    /// Its end.
    pub expires: u64,
    /// The gateway's RP-3 session ID, for `Radio-Path` (RP-6 §3.2).
    pub gateway_session: String,
    /// How the session came, for the mail it hands in (RP-6 §3.2, §4).
    #[serde(default)]
    pub route: Route,
}

/// How mail handed in by radio came: for its `Radio-Path` (RP-6 §3.2) and the message part
/// between post offices (RP-6 §4).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Route {
    /// The operator's callsign from the session statement.
    pub operator: String,
    /// The gateways, the one called first.
    pub gateways: Vec<String>,
    /// The session's start (`started`).
    pub started: u64,
    /// The gateway's session ID, hex.
    pub session: String,
    /// The proof (RP-1 §6.4): the credential, the statement and its signature, base64url.
    pub credential: String,
    /// The statement.
    pub statement: String,
    /// Its signature.
    pub signature: String,
}

impl Route {
    fn of(body: &Json, operator: &str, gateways: Vec<String>) -> Route {
        Route {
            operator: operator.to_owned(),
            gateways,
            started: body.get("started").and_then(Json::as_u64).unwrap_or(0),
            session: text(body, "gateway_session").to_owned(),
            credential: text(body, "credential").to_owned(),
            statement: text(body, "statement").to_owned(),
            signature: text(body, "signature").to_owned(),
        }
    }
}

/// Mail a user sent that goes on to addresses this post office does not serve (RP-6).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outgoing {
    /// Its content ID.
    pub id: String,
    /// Its air form, uncompressed, base64url.
    pub air: String,
    /// The recipients it goes to.
    pub to: Vec<String>,
    /// How it came by radio, when it did (RP-6 §3.2, §4).
    #[serde(default)]
    pub route: Option<Route>,
    /// When it was queued, Unix seconds.
    #[serde(default)]
    pub queued: u64,
    /// A list's copy of an email (RP-6 §2.7), base64url: sent as it is, in the place of the
    /// email RP-6 §3.1 makes of `air`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The envelope sender of `email`: `postmaster@` the list's domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope_from: Option<String>,
    /// Held by an operator: not tried until retried (the desk's **Mail out**).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
}

impl Outgoing {
    /// What an operator sees of it (`/office/outgoing`, the operator's `/outgoing`): all but a
    /// list's copy, which may be megabytes.
    #[must_use]
    pub fn shown(&self) -> Json {
        let mut item = serde_json::to_value(self).unwrap_or_default();
        if let Some(o) = item.as_object_mut() {
            o.remove("email");
        }
        item
    }
}

/// What the mail server is still to be told so that a mail program shows what the radio did
/// (RP-6 §2.6): a message sent by radio, for its sender's Sent folder, or one picked up by radio,
/// to mark read. Done in the background by `crate::mirror`, retried until the mail server has the
/// message, for at most [`MIRROR_KEPT_S`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxTask {
    /// `sent` or `read`.
    pub kind: String,
    /// The account whose mailbox it is.
    pub account: String,
    /// The message's `Message-ID` in the mail server, angle brackets kept.
    pub message_id: String,
    /// For `sent`: the message's air form, base64url, the email made of it as RP-6 §3.1 makes it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub air: String,
    /// When it was queued, Unix seconds.
    pub queued: u64,
}

/// How long a task for the mail server is tried (RP-6 §2.6): two days.
pub const MIRROR_KEPT_S: u64 = 2 * 86_400;

/// Everything a post office keeps between requests.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The serial of the next credential it issues.
    pub next_serial: u64,
    /// How many random values it has drawn, so each draw is new.
    pub issued: u64,
    /// Each account's mail.
    pub mailboxes: BTreeMap<String, Vec<Waiting>>,
    /// The content IDs of every message users sent that it holds.
    pub had: BTreeSet<String>,
    /// Each account's settings (RP-5 §6.3).
    pub settings: BTreeMap<String, Json>,
    /// Each account's accept list (RP-5 §6.5).
    pub accept: BTreeMap<String, Vec<String>>,
    /// Registered gateways' records, by callsign (RP-5 §6.4).
    pub gateways: BTreeMap<String, Json>,
    /// Copies placed ahead, and drops, by gateway (RP-5 §5.8).
    pub copies: BTreeMap<String, Vec<Json>>,
    /// When each gateway last polled for copies (RP-7 §4.1).
    pub last_poll: BTreeMap<String, u64>,
    /// When each registered gateway last reached this post office with its own credential, by
    /// logging in, polling for copies or reporting its status: the list's `seen` (RP-5 §4.4).
    pub gateways_seen: BTreeMap<String, u64>,
    /// Each registered gateway's last status report, as kept (RP-5 §5.9), for the status list
    /// (§4.6).
    pub gateways_status: BTreeMap<String, crate::status::GatewayStatus>,
    /// Enrollment codes not yet used.
    pub codes: BTreeMap<String, Code>,
    /// Device grants used (RP-5 §6.10): each grant's ID in hex, and when it ends. Kept until then,
    /// so a grant enrolls one device.
    pub grants_used: BTreeMap<String, u64>,
    /// Login nonces issued, base64url, and when each ends.
    pub challenges: BTreeMap<String, u64>,
    /// Tokens issued.
    pub tokens: BTreeMap<String, Holder>,
    /// Sessions open.
    pub sessions: BTreeMap<String, Session>,
    /// The replay cache: (address, nonce hex, `started`) of each statement taken (RP-1 §6.3).
    pub replay: Vec<(String, String, u64)>,
    /// Content IDs users picked up from a cut-off gateway's local delivery (RP-5 §5.6).
    pub picked_locally: BTreeMap<String, BTreeSet<String>>,
    /// Its own credentials it has revoked, by serial (RP-1 §8).
    pub revoked: Vec<u64>,
    /// Every credential serial issued for each device key, hex (RP-5 §6.2).
    pub serials_of: BTreeMap<String, Vec<u64>>,
    /// Mail waiting to go on by email (RP-6).
    pub outgoing: Vec<Outgoing>,
    /// Every account it has made (RP-6 §2.1: the recipient exists).
    pub accounts: BTreeSet<String>,
    /// Each account's display name, for the email it sends (RP-6 §3.1).
    pub names: BTreeMap<String, String>,
    /// The content ID, hex, of each email it sent from RadioPost, by `Message-ID` (RP-6 §3.1).
    pub sent_ids: BTreeMap<String, String>,
    /// The `Message-ID` of each email it made a message of, by content ID, hex (RP-6 §2.4 step 8).
    pub email_ids: BTreeMap<String, String>,
    /// Applications for accounts, in the order received (RP-5 §6.7).
    pub applications: Vec<crate::operator::Application>,
    /// What it issued under each serial, for its operators' list of accounts (RP-5 §7.4).
    pub credentials: BTreeMap<u64, crate::operator::Issued>,
    /// What it last fetched of each post office its operators accepted (RP-1 §7.5).
    pub post_offices: BTreeMap<String, crate::known::Fetched>,
    /// The post offices it met and does not know, for its operators (RP-1 §7.5).
    pub seen: BTreeMap<String, crate::known::Seen>,
    /// The gateway lists of the post offices it knows, as fetched and checked, by domain
    /// (RP-5 §4.4): for its users' usual gateways registered there (§5.8).
    pub listed: BTreeMap<String, Listed>,
    /// How many of each gateway's items it has acknowledged (RP-5 §5.8).
    pub acked: BTreeMap<String, usize>,
    /// Its radio routes (RP-7 §6.1): when the gateways of `users_at` are cut off, their users'
    /// mail goes to `via`.
    pub routes: Vec<RadioRoute>,
    /// The gateways it counts cut off (RP-7 §4.1).
    pub cut: BTreeSet<String>,
    /// Its backup mail servers (wishlist W38): the token each fetches the door's snapshot with,
    /// as a hash, and the key it seals its verdicts with.
    pub backup_mx: Vec<crate::backup_mx::BackupMx>,
    /// For each cut-off gateway, the forward items placed for it: (`via`, address, serial), to
    /// drop when it polls again (RP-7 §4.1).
    pub forwarded: BTreeMap<String, Vec<(String, String, u64)>>,
    /// What the mail server is still to be told of mail sent and picked up by radio (RP-6 §2.6).
    pub to_mailboxes: Vec<MailboxTask>,
    /// The templates its users' clients handed in (RP-5 §6.8): each one's deterministic CBOR in
    /// base64url, by its fingerprint in hex. The published ones are the programs' own, not here.
    pub templates: BTreeMap<String, String>,
    /// The fingerprints each account handed in, for its quota (RP-5 §6.8).
    pub templates_of: BTreeMap<String, BTreeSet<String>>,
    /// Its lists, by address (RP-5 §6.9).
    pub lists: BTreeMap<String, crate::lists::MailList>,
    /// The messages its lists took in the last 30 days, oldest first (RP-5 §6.9).
    pub list_messages: Vec<crate::lists::ListMessage>,
    /// The last `list` item placed at each gateway for each list (RP-5 §5.8).
    pub list_placed: BTreeMap<String, BTreeMap<String, crate::lists::Placed>>,
    /// Its radio links to other post offices (RP-5 §7.10), by domain.
    pub radio_links: Vec<crate::links::RadioLink>,
    /// Recipients placed at a link's gateway, waiting for the session (RP-7 §4.5).
    pub relayed: Vec<crate::links::Relayed>,
    /// The last `link` item placed at each gateway for each domain (RP-5 §5.8).
    pub links_placed: BTreeMap<String, BTreeMap<String, Json>>,
    /// Each role mailbox's trustees, in lowercase, as the operators named them (RP-5 §7.9).
    pub trustees: BTreeMap<String, Vec<String>>,
}

impl State {
    /// Every account's address in lowercase (RP-0 §6.2). A post office before 0.1.0-beta.37 kept
    /// a credential's address as issued, and a code typed with capitals gave one: its mail went
    /// under one key and was looked for under another. What two spellings kept apart becomes
    /// one account's: its mailboxes joined (a serial taken twice renumbered past the last), its
    /// lists joined, its settings and name those of the spelling in lowercase if it had any.
    pub fn lowercase_addresses(&mut self) {
        fn fold<V>(map: &mut BTreeMap<String, V>, join: impl Fn(&mut V, V)) {
            let mixed: Vec<String> = map
                .keys()
                .filter(|k| k.bytes().any(|b| b.is_ascii_uppercase()))
                .cloned()
                .collect();
            for key in mixed {
                let Some(v) = map.remove(&key) else { continue };
                match map.entry(address::lowercase(&key)) {
                    std::collections::btree_map::Entry::Occupied(mut kept) => {
                        join(kept.get_mut(), v);
                    }
                    std::collections::btree_map::Entry::Vacant(free) => {
                        free.insert(v);
                    }
                }
            }
        }
        fold(&mut self.mailboxes, |kept, more| {
            for mut w in more {
                if kept.iter().any(|k| k.serial == w.serial) {
                    w.serial = kept.iter().map(|k| k.serial).max().unwrap_or(0) + 1;
                }
                if !kept.iter().any(|k| k.id == w.id) {
                    kept.push(w);
                }
            }
        });
        fold(&mut self.settings, |_, _| {});
        fold(&mut self.accept, |kept, more| {
            for e in more {
                if !kept.contains(&e) {
                    kept.push(e);
                }
            }
        });
        fold(&mut self.picked_locally, Extend::extend);
        fold(&mut self.names, |_, _| {});
        self.accounts = self
            .accounts
            .iter()
            .map(|a| address::lowercase(a))
            .collect();
        for h in self.tokens.values_mut() {
            h.address = address::lowercase(&h.address);
        }
        for s in self.sessions.values_mut() {
            s.address = address::lowercase(&s.address);
        }
        for c in self.codes.values_mut() {
            c.address = address::lowercase(&c.address);
        }
        for c in self.credentials.values_mut() {
            c.address = address::lowercase(&c.address);
        }
        for task in &mut self.to_mailboxes {
            task.account = address::lowercase(&task.account);
        }
    }
}

/// A radio route (RP-7 §6.1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioRoute {
    /// The gateways whose users' mail it carries when they are cut off.
    pub users_at: Vec<String>,
    /// The gateway that holds it for them.
    pub via: String,
}

/// How long a gateway may stop polling before it is counted cut off (RP-7 §4.1): 15 minutes.
pub const CUT_OFF_S: u64 = 900;

/// A known post office's gateway list, as fetched and checked (RP-5 §4.4).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Listed {
    /// Its API, which one post office's several domains share.
    pub api: String,
    /// Its gateways' records.
    pub gateways: Vec<Json>,
    /// When it was fetched.
    pub fetched: u64,
}

/// A post office: what it is, what it keeps, and where its random values come from.
pub struct PostOffice {
    /// What it is.
    pub config: Config,
    /// What it keeps.
    pub state: State,
    draw: Draw,
    held: Held,
    max_air_bytes: u64,
    now: u64,
    /// Domains of credentials it was shown and could not check: post offices it does not know
    /// (RP-1 §7.5), for the service to look up.
    met: RefCell<Vec<String>>,
    /// The fingerprints its operators typed for each post office known by fingerprint (RP-1
    /// §7.6): a radio link's gateway checks that post office's keys on the air with them.
    fingerprints: BTreeMap<String, Vec<String>>,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    cbor::hex(bytes)
}

pub(crate) fn text<'a>(body: &'a Json, k: &str) -> &'a str {
    body.get(k).and_then(Json::as_str).unwrap_or("")
}

pub(crate) fn unb64(body: &Json, k: &str) -> Option<Vec<u8>> {
    base64url::decode(body.get(k)?.as_str()?)
}

/// The domain of an address, after its last `@`.
#[must_use]
pub fn domain_of(address: &str) -> &str {
    address.rsplit_once('@').map_or("", |(_, d)| d)
}

/// RP-6 §2.2: an address entry matches ignoring case; `@domain` matches that domain exactly.
#[must_use]
pub fn on_list(address: &str, entries: &[String]) -> bool {
    let address = address.to_lowercase();
    entries.iter().any(|e| {
        let e = e.to_lowercase();
        e == address || e.strip_prefix('@') == Some(domain_of(&address))
    })
}

/// RP-5 §6.5: an accept list entry, in lowercase: an address, or `@domain`.
pub(crate) fn is_entry(e: &str) -> bool {
    let Some((local, domain)) = e.split_once('@') else {
        return false;
    };
    let labels: Vec<&str> = domain.split('.').collect();
    !local.contains(char::is_whitespace)
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

impl PostOffice {
    /// A post office with this configuration and state, drawing random values from `draw`.
    #[must_use]
    pub fn new(config: Config, mut state: State, draw: Draw) -> PostOffice {
        state.lowercase_addresses();
        PostOffice {
            config,
            state,
            draw,
            held: Box::new(|_| None),
            max_air_bytes: 65_536,
            now: 0,
            met: RefCell::new(Vec::new()),
            fingerprints: BTreeMap::new(),
        }
    }

    /// The fingerprints typed for each post office known by fingerprint (RP-1 §7.6), from its
    /// settings: a radio link's `link` item carries them to its gateway (RP-5 §5.8).
    pub fn know_fingerprints(&mut self, fingerprints: BTreeMap<String, Vec<String>>) {
        self.fingerprints = fingerprints;
    }

    /// The fingerprints typed for `domain`.
    #[must_use]
    pub fn fingerprints_of(&self, domain: &str) -> Vec<String> {
        self.fingerprints.get(domain).cloned().unwrap_or_default()
    }

    /// Where it finds the attachments it held (RP-6 §2.5), and its `max_air_bytes` (RP-5 §4.1).
    pub fn keep_held(&mut self, held: Held, max_air_bytes: u64) {
        self.held = held;
        self.max_air_bytes = max_air_bytes;
    }

    pub(crate) fn fresh(&mut self, what: &str, n: usize) -> Vec<u8> {
        self.state.issued += 1;
        let label = format!("post office {what} {}", self.state.issued);
        (self.draw)(&label, n)
    }

    /// The post offices it knows (RP-1 §5, §7.5): its own, with its own revocations, and those
    /// its operators accepted, with the keys and revocation list last fetched of each, or the
    /// keys typed for it when nothing has been fetched.
    #[must_use]
    pub fn trust(&self) -> Trust {
        let mut trust = self.config.trust.clone();
        for (domain, fetched) in &self.state.post_offices {
            if !trust.keys.contains_key(domain) || self.config.domains.contains(domain) {
                continue; // no longer known, or its own
            }
            if fetched.dns.as_deref() == Some("differs") {
                // RP-1 §7.6: known by fingerprint, and DNS gives other keys: nothing is checked
                // with its keys until its operators decide
                trust.keys.insert(domain.clone(), Vec::new());
                continue;
            }
            let Some(found) = fetched.found.as_ref() else {
                continue;
            };
            trust.keys.insert(domain.clone(), found.trust_keys());
            trust.revoked.insert(domain.clone(), found.revocations());
        }
        for domain in &self.config.domains {
            let r = trust.revoked.entry(domain.clone()).or_default();
            r.serials.extend(self.state.revoked.iter().copied());
        }
        trust
    }

    /// RP-1 §5, noting the domain of a credential from a post office it does not know.
    fn verify_credential(
        &self,
        credential: &[u8],
        trust: &Trust,
        clock: u64,
        need: u64,
    ) -> Result<Body, Refused> {
        credential::verify(credential, trust, clock, need).inspect_err(|r| {
            if r.code == ErrorCode::UnknownPostOffice
                && let Some(body) = &r.body
            {
                self.met.borrow_mut().push(body.domain());
            }
        })
    }

    /// RP-5 §3.2: the body of a credential that fails RP-1 §5 only because the post office
    /// revoked the key that signed it (RP-1 §8 `kids`), or because it ran out less than
    /// [`LAPSE_GRACE_S`] ago (design 13 §4), when this post office's own record of what it issued
    /// (§7.4) names the same account, callsign, device key, flags and end. A credential the
    /// revoked key signed elsewhere, a thief's, is in no record. One revoked by its serial or its
    /// device, or expired longer ago, is refused as before.
    fn renewable(&self, credential: &[u8], refused: ErrorCode) -> Option<Body> {
        let c = Credential::decode(credential)?;
        let expires = c.body.expires;
        let lapsed = refused == ErrorCode::CredentialExpired
            && self.now >= expires
            && self.now - expires <= LAPSE_GRACE_S;
        let withdrawn = self.revoked_kids().contains(&c.sign1.kid);
        let renewal_alone = lapsed || (withdrawn && refused == ErrorCode::CredentialRevoked);
        if !renewal_alone {
            return None;
        }
        let mut trust = self.trust();
        if withdrawn {
            for d in &self.config.domains {
                if let Some(r) = trust.revoked.get_mut(d) {
                    r.kids.clear();
                }
            }
        }
        // a lapsed credential is checked as it stood in its last second
        let clock = if lapsed { expires - 1 } else { self.now };
        let body = credential::verify(credential, &trust, clock, 0).ok()?;
        let issued = self.state.credentials.get(&body.serial)?;
        (self.ours(&body.address)
            && address::same(&issued.address, &body.address)
            && issued.operator == body.operator
            && issued.device == hex(&body.device)
            && issued.flags == body.flags
            && issued.expires == body.expires)
            .then_some(body)
    }

    /// The domains of credentials from post offices it does not know, met since last asked.
    pub fn take_met(&mut self) -> Vec<String> {
        std::mem::take(self.met.get_mut())
    }

    fn ours(&self, address: &str) -> bool {
        // RP-0 §6.2: a domain compares without regard to case
        self.config
            .domains
            .iter()
            .any(|d| d.eq_ignore_ascii_case(domain_of(address)))
    }

    // -- what happens outside the API ---------------------------------------------------------

    /// Sets the clock, for what happens outside a request.
    pub fn at(&mut self, now: u64) {
        self.now = now;
    }

    /// Mail arrives for a user (RP-6); copies go to the user's usual gateways (RP-5 §5.8), and a
    /// forward item for each that is cut off to its routes' `via` (RP-7 §4.1).
    #[allow(clippy::too_many_arguments, reason = "a mailbox entry's fields")]
    pub fn deliver(
        &mut self,
        address: &str,
        serial: u64,
        air: &[u8],
        from: &str,
        subject: &str,
        priority: u64,
        third_party: bool,
    ) {
        self.deliver_placing(
            address,
            serial,
            air,
            from,
            subject,
            priority,
            third_party,
            &[],
        );
    }

    /// [`PostOffice::deliver`], with copies at `also` too: the gateways of the lists the message
    /// came through (RP-5 §5.8, §6.9), each gateway once.
    #[allow(clippy::too_many_arguments, reason = "a mailbox entry's fields")]
    pub fn deliver_placing(
        &mut self,
        address: &str,
        serial: u64,
        air: &[u8],
        from: &str,
        subject: &str,
        priority: u64,
        third_party: bool,
        also: &[String],
    ) {
        // in lowercase, whatever case it came in (RP-0 §6.2)
        let address: &str = &address::lowercase(address);
        self.sweep();
        let id = Message::from_air(air).map_or_else(|_| String::new(), |m| m.content_id().text());
        let waiting = Waiting {
            serial,
            air: base64url::encode(air),
            id,
            from: from.to_owned(),
            subject: subject.to_owned(),
            priority,
            picked: false,
            third_party,
            picked_at: 0,
        };
        let mut usual: Vec<String> = self
            .state
            .settings
            .get(address)
            .and_then(|s| s.get("usual_gateways"))
            .and_then(Json::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|g| g.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        for g in also {
            if !usual.contains(g) {
                usual.push(g.clone());
            }
        }
        for callsign in usual {
            // RP-5 §5.8: registered here or with a post office it knows, and not ambiguous
            let Some((record, _)) = self.record_of(&callsign) else {
                continue;
            };
            let Some(copies) = record
                .get("copies")
                .filter(|c| c.as_object().is_some_and(|o| !o.is_empty()))
            else {
                continue;
            };
            let max = copies
                .get("max_air_bytes")
                .and_then(Json::as_u64)
                .unwrap_or(0);
            let days = copies.get("days").and_then(Json::as_u64).unwrap_or(0);
            let mut item = Map::new();
            item.insert("kind".into(), "copy".into());
            item.insert("address".into(), address.into());
            if let Json::Object(entry) = waiting.entry() {
                for (k, v) in entry {
                    if k != "held" {
                        item.insert(k, v);
                    }
                }
            }
            if waiting.size() as u64 <= max {
                item.insert("air".into(), waiting.air.clone().into());
            }
            item.insert("expires".into(), (self.now + days * 86_400).into());
            let item = Json::Object(item);
            if self.cut_off(&callsign) {
                self.place_forward(&callsign, &item);
            }
            self.state.copies.entry(callsign).or_default().push(item);
        }
        self.state
            .mailboxes
            .entry(address.to_owned())
            .or_default()
            .push(waiting);
    }

    /// RP-7 §4.1: a gateway that has polled, while this post office placed items at it, but not
    /// for 15 minutes.
    fn cut_off(&self, callsign: &str) -> bool {
        self.state
            .last_poll
            .get(callsign)
            .is_some_and(|last| self.now.saturating_sub(*last) >= CUT_OFF_S)
    }

    /// RP-7 §4.1: each gateway counted cut off for the first time has the copies it never
    /// acknowledged forwarded, as it may not hold them; those it acknowledged it holds.
    pub(crate) fn sweep(&mut self) {
        let newly: Vec<String> = self
            .state
            .last_poll
            .keys()
            .filter(|c| !self.state.cut.contains(*c) && self.cut_off(c))
            .cloned()
            .collect();
        for callsign in newly {
            self.state.cut.insert(callsign.clone());
            let acked = self.state.acked.get(&callsign).copied().unwrap_or(0);
            let unacked: Vec<Json> = self
                .state
                .copies
                .get(&callsign)
                .map(|items| items.iter().skip(acked).cloned().collect())
                .unwrap_or_default();
            for item in unacked {
                let address = item["address"].as_str().unwrap_or("");
                let serial = item["serial"].as_u64().unwrap_or(0);
                let waiting = self
                    .state
                    .mailboxes
                    .get(address)
                    .is_some_and(|b| b.iter().any(|w| w.serial == serial && !w.picked));
                if item["kind"] == "copy" && waiting {
                    self.place_forward(&callsign, &item);
                }
            }
        }
        // RP-5 §5.8: the gateways in each list's reach told who is on it
        self.place_lists();
        // RP-5 §7.10: the links' gateways told of them, and mail waiting for a link placed
        self.place_links();
        self.place_relays();
    }

    /// RP-7 §4.1, §4.2: a copy for the cut-off gateway `cut`, placed as a forward item with the
    /// post office's signed placement at each of its routes' `via`. A `via` no list names, or an
    /// ambiguous one, places nothing (RP-7 §6.1).
    fn place_forward(&mut self, cut: &str, copy: &Json) {
        let routes: Vec<RadioRoute> = self
            .state
            .routes
            .iter()
            .filter(|r| r.users_at.iter().any(|u| u == cut))
            .cloned()
            .collect();
        let address = copy["address"].as_str().unwrap_or("").to_owned();
        let serial = copy["serial"].as_u64().unwrap_or(0);
        let Some(id) = copy["id"].as_str().and_then(ContentId::from_text) else {
            return;
        };
        let placed = radiopost::forwarding::Placed {
            address: address.clone(),
            serial,
            id,
            gateway: cut.to_owned(),
            expires: copy["expires"].as_u64().unwrap_or(0),
        };
        for route in routes {
            if self.record_of(&route.via).is_none() {
                continue;
            }
            let mut item = copy.clone();
            item["kind"] = "forward".into();
            item["gateway"] = cut.into();
            item["placement"] = base64url::encode(&placed.sign(&self.config.key)).into();
            self.state
                .copies
                .entry(route.via.clone())
                .or_default()
                .push(item);
            self.state
                .forwarded
                .entry(cut.to_owned())
                .or_default()
                .push((route.via, address.clone(), serial));
        }
    }

    /// The next serial of an account's mailbox.
    #[must_use]
    pub fn next_mailbox_serial(&self, address: &str) -> u64 {
        let address: &str = &address::lowercase(address);
        self.state
            .mailboxes
            .get(address)
            .and_then(|b| b.iter().map(|w| w.serial).max())
            .unwrap_or(0)
            + 1
    }

    /// A new enrollment code for an account (RP-5 §6.1), good for a week.
    pub fn add_code(&mut self, code: &str, address: &str, operator: &str, flags: u64) {
        self.add_code_for(code, address, operator, flags, CODE_S);
    }

    /// A new enrollment code good for `life` seconds: a week, or a month by post (RP-5 §7.3).
    /// The account exists from now, so that its mail can arrive.
    pub fn add_code_for(
        &mut self,
        code: &str,
        address: &str,
        operator: &str,
        flags: u64,
        life: u64,
    ) {
        // in lowercase, whatever case it came in (RP-0 §6.2)
        let address: &str = &address::lowercase(address);
        self.state.accounts.insert(address.to_lowercase());
        self.state.codes.insert(
            code.to_owned(),
            Code {
                address: address.to_owned(),
                operator: operator.to_owned(),
                flags,
                expires: self.now.saturating_add(life),
            },
        );
    }

    /// The post office's clock, as last set.
    #[must_use]
    pub fn now(&self) -> u64 {
        self.now
    }

    // -- email (RP-6) -------------------------------------------------------------------------

    /// Each account's accept list, by address in lowercase, for the door (RP-6 §2.1): every
    /// account it has made.
    #[must_use]
    pub fn door_accounts(&self) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        let made = self
            .state
            .accounts
            .iter()
            .chain(self.state.mailboxes.keys())
            .chain(self.state.accept.keys())
            .chain(self.state.codes.values().map(|c| &c.address));
        for a in made {
            let list = self
                .state
                .accept
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(a))
                .map(|(_, l)| l.clone())
                .unwrap_or_default();
            out.insert(a.to_lowercase(), list);
        }
        out
    }

    /// The RadioPost post offices it knows (RP-1 §7.3): its own domains and those whose
    /// credentials it accepts.
    #[must_use]
    pub fn known_post_offices(&self) -> Vec<String> {
        let mut out: Vec<String> = self.config.domains.clone();
        out.extend(self.config.trust.keys.keys().cloned());
        out.sort();
        out.dedup();
        out
    }

    /// The content ID of an email it sent from RadioPost, by its `Message-ID` (RP-6 §3.1).
    #[must_use]
    pub fn sent_content_id(&self, message_id: &str) -> Option<[u8; 12]> {
        let text = self.state.sent_ids.get(message_id)?;
        let bytes: Vec<u8> = (0..text.len())
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
            .collect();
        bytes.try_into().ok()
    }

    /// The `Message-ID` a reply restores its thread from, by the content ID it answers (RP-6
    /// §3.1): the email the message was made of (§2.4 step 8), or the email this post office sent
    /// for it.
    #[must_use]
    pub fn thread_ids(&self) -> BTreeMap<String, String> {
        let mut ids: BTreeMap<String, String> = self
            .state
            .sent_ids
            .iter()
            .map(|(message_id, cid)| (cid.clone(), message_id.clone()))
            .collect();
        ids.extend(self.state.email_ids.clone());
        ids
    }

    /// The `Message-ID` of the email a message was made of, by its content ID (RP-6 §2.4 step 8).
    #[must_use]
    pub fn email_message_id(&self, content_id: &[u8]) -> Option<String> {
        self.state.email_ids.get(&hex(content_id)).cloned()
    }

    /// Takes the tasks for the mail server done or given up (RP-6 §2.6): those in `done`, and those
    /// queued more than [`MIRROR_KEPT_S`] ago. How many were given up.
    pub fn mailbox_tasks_done(&mut self, done: &[MailboxTask]) -> usize {
        let now = self.now;
        self.state.to_mailboxes.retain(|t| !done.contains(t));
        let before = self.state.to_mailboxes.len();
        self.state
            .to_mailboxes
            .retain(|t| now.saturating_sub(t.queued) <= MIRROR_KEPT_S);
        before - self.state.to_mailboxes.len()
    }

    /// The `Message-ID` a message has in the mail server: the email's it was made of (RP-6 §2.4
    /// step 8), or, for a RadioPost message, the one RP-6 §3.1 gives its email (`id` is its
    /// content ID's text, `from` its sender).
    #[must_use]
    pub fn mail_message_id(&self, id: &str, from: &str) -> Option<String> {
        let cid = ContentId::from_text(id)?;
        if let Some(m) = self.email_message_id(&cid.0) {
            return Some(m);
        }
        let domain = domain_of(from);
        (!domain.is_empty()).then(|| format!("<{}@{domain}>", cid.text()))
    }

    /// An email left: it keeps the `Message-ID` it was sent under (RP-6 §3.1).
    pub fn email_sent(&mut self, message_id: &str, content_id: &ContentId) {
        self.state
            .sent_ids
            .insert(message_id.to_owned(), hex(&content_id.0));
    }

    /// An account's `attach_bytes` (RP-5 §6.3), or the post office's own.
    #[must_use]
    pub fn attach_bytes(&self, address: &str, max_air_bytes: u64) -> u64 {
        let address: &str = &address::lowercase(address);
        self.state
            .settings
            .get(address)
            .and_then(|s| s.get("attach_bytes"))
            .and_then(Json::as_u64)
            .unwrap_or(max_air_bytes)
            .min(max_air_bytes)
    }

    /// A message made from an email (RP-6 §2.4, §3.3, §4) arrives for an account: it gets the
    /// next serial, and the email's `Message-ID` is kept. Returns the serial. A message the
    /// account's mailbox holds already, as when it came by a radio link first (RP-5 §5.10), is
    /// filed once: its serial is the one it has.
    pub fn email_arrived(
        &mut self,
        address: &str,
        message: &Message,
        third_party: bool,
        message_id: Option<&str>,
    ) -> u64 {
        let id = message.content_id().text();
        if let Some(held) = self
            .state
            .mailboxes
            .get(&address::lowercase(address))
            .and_then(|b| b.iter().find(|w| w.id == id))
        {
            return held.serial;
        }
        let air = crate::air_form(message, self.config.compress);
        let field = |k| message.map().get(k);
        let subject = field(key::SUBJECT)
            .and_then(cbor::Value::as_text)
            .unwrap_or("")
            .to_owned();
        let priority = field(key::PRIORITY)
            .and_then(cbor::Value::as_u64)
            .unwrap_or(0);
        let from = message.from().unwrap_or("").to_owned();
        let serial = self.next_mailbox_serial(address);
        self.deliver(
            address,
            serial,
            &air,
            &from,
            &subject,
            priority,
            third_party,
        );
        if let Some(id) = message_id {
            self.state
                .email_ids
                .insert(hex(&message.content_id().0), id.to_owned());
        }
        serial
    }

    /// Revokes every credential issued for a device key (RP-1 §8, RP-5 §6.2).
    pub fn revoke_device(&mut self, device: &[u8; 32]) -> Vec<u64> {
        let serials = self
            .state
            .serials_of
            .get(&hex(device))
            .cloned()
            .unwrap_or_default();
        for s in &serials {
            if !self.state.revoked.contains(s) {
                self.state.revoked.push(*s);
            }
        }
        self.state
            .tokens
            .retain(|_, h| !serials.contains(&h.serial));
        serials
    }

    /// RP-5 §6.4's result for a gateway in the same program as its post office (design 10 §2): the
    /// record kept and the gateway's credential issued, with `operator_address` as its account.
    /// The operator's authority over their own post office takes the place of a login, so it is
    /// called only by the station that runs this post office.
    pub fn register_own_gateway(
        &mut self,
        operator_address: &str,
        mut record: Json,
        device: [u8; 32],
    ) -> Vec<u8> {
        let callsign = text(&record, "callsign").to_owned();
        record["updated"] = self.now.into();
        if let Some(m) = record.as_object_mut() {
            m.remove("seen");
        }
        self.state.gateways.insert(callsign.clone(), record);
        self.issue(
            operator_address,
            &callsign,
            device,
            flags::SEND | flags::GATEWAY,
        )
    }

    /// Issues a credential (RP-1 §4) for 90 days from now.
    pub fn issue(
        &mut self,
        address: &str,
        operator: &str,
        device: [u8; 32],
        flags: u64,
    ) -> Vec<u8> {
        // the account in lowercase (RP-0 §6.2), however the code or request gave it
        let address: &str = &address::lowercase(address);
        let serial = self.state.next_serial;
        self.state.next_serial += 1;
        self.state.accounts.insert(address.to_lowercase());
        self.state
            .serials_of
            .entry(hex(&device))
            .or_default()
            .push(serial);
        self.state.credentials.insert(
            serial,
            crate::operator::Issued {
                address: address.to_owned(),
                operator: operator.to_owned(),
                device: hex(&device),
                flags,
                expires: self.now + CREDENTIAL_S,
                granted_by: None,
            },
        );
        let body = Body {
            v: 1,
            serial,
            address: address.to_owned(),
            operator: operator.to_owned(),
            device,
            issued: self.now,
            expires: self.now + CREDENTIAL_S,
            flags,
        };
        Credential::issue(&body, &self.config.key).encode()
    }

    // -- requests -----------------------------------------------------------------------------

    /// Answers a request at `now` (RP-5).
    pub fn handle(&mut self, now: u64, request: &Request) -> Response {
        self.now = now;
        self.sweep();
        let empty = json!({});
        let body = request.body.as_ref().unwrap_or(&empty);
        let (route, query) = request.path.split_once('?').unwrap_or((&request.path, ""));
        let parts: Vec<&str> = route.trim_matches('/').split('/').collect();
        let method = request.method.as_str();
        match (method, route) {
            ("POST", "/auth/challenge") => return self.challenge(),
            ("POST", "/auth/token") => return self.login(body),
            ("POST", "/enroll") => return self.enroll(body),
            ("POST", "/applications") => return self.apply(body),
            ("GET", _) if parts.len() == 2 && parts[0] == "applications" => {
                return self.application(parts[1]);
            }
            ("GET", _) if parts.len() == 2 && parts[0] == "forms" => return self.form(parts[1]),
            _ => {}
        }
        if parts[0] == "office" && self.config.operators.is_empty() {
            return problem(ErrorCode::UnknownMessage, Some(404)); // RP-5 §7.1: not offered
        }
        let Some(user) = self.authorise(request.token.as_deref()) else {
            return problem(ErrorCode::NotAuthorized, Some(401));
        };
        if user.renew_only && (method, route) != ("POST", "/credentials") {
            return problem(ErrorCode::CredentialRevoked, None);
        }
        if parts[0] == "office" {
            if !self.is_operator(&user.address, &user.operator, user.flags) {
                return problem(ErrorCode::NotAuthorized, None);
            }
            let asking = (user.address.as_str(), user.operator.as_str());
            return self.office(method, &parts[1..], body, Some(asking));
        }
        let gateway_route = matches!(
            parts[0],
            "sessions" | "reports" | "copies" | "status" | "radio-applications" | "relayed"
        );
        if route != "/credentials" && gateway_route != user.gateway() {
            return problem(ErrorCode::NotAuthorized, None);
        }
        match (method, route) {
            ("POST", "/sessions") => return self.open_session(&user, body),
            ("POST", "/radio-applications") => {
                let gateway = user.operator.clone();
                return self.apply_by_radio(&gateway, body);
            }
            ("POST", "/reports") => return self.reports(&user, body),
            ("POST", "/relayed") => return self.relayed(body),
            ("GET", "/copies") => return self.poll(&user, query),
            ("POST", "/copies/ack") => return self.ack(&user, body),
            ("POST", "/copies/relayed") => return self.copies_relayed(&user.operator, body),
            (m @ ("PUT" | "DELETE"), "/status") => return self.status_report(&user, m, body),
            ("PUT", "/settings") => {
                self.state
                    .settings
                    .insert(user.address.clone(), body.clone());
                return Response::empty();
            }
            ("GET", "/settings") => {
                let s = self.state.settings.get(&user.address).cloned();
                return Response::ok(200, s.unwrap_or_else(|| json!({})));
            }
            ("POST", "/gateways") => return self.register(&user, body),
            ("PUT", _) if parts.len() == 2 && parts[0] == "gateways" => {
                return self.update_own(&user, parts[1], body);
            }
            ("DELETE", _) if parts.len() == 2 && parts[0] == "gateways" => {
                return self.withdraw_own(&user, parts[1]);
            }
            ("POST", "/credentials") => {
                let credential = self.renewed(&user);
                return Response::ok(200, json!({"credential": base64url::encode(&credential)}));
            }
            ("POST", "/direct") => return self.direct(&user, body),
            (_, "/accept-list") => return self.accept_list(&user.address, method, body),
            ("PUT", _) if parts.len() == 2 && parts[0] == "forms" => {
                return self.hand_in(&user.address, parts[1], body);
            }
            _ if parts[0] == "lists" => {
                return self.lists_endpoint(&user.address, method, &parts[1..], body);
            }
            _ if parts[0] == "roles" => {
                return self.roles_endpoint(&user.address, method, &parts[1..], body);
            }
            _ => {}
        }
        if parts[0] == "sessions" && parts.len() >= 2 {
            return self.in_session(&user, method, parts[1], &parts[2..], body);
        }
        problem(ErrorCode::UnknownMessage, Some(404))
    }

    /// RP-5 §4.7: a template by its fingerprint, published or handed in.
    fn form(&self, text: &str) -> Response {
        let Some(fingerprint) = fingerprint_of(text) else {
            return problem(ErrorCode::Malformed, None);
        };
        let held = published_template(fingerprint)
            .map(base64url::encode)
            .or_else(|| self.state.templates.get(text).cloned());
        match held {
            Some(template) => Response::ok(200, json!({"template": template})),
            None => problem(ErrorCode::UnknownMessage, Some(404)),
        }
    }

    /// RP-5 §6.8: a template handed in, kept when it is one and is the one the path names.
    fn hand_in(&mut self, account: &str, text: &str, body: &Json) -> Response {
        let fingerprint = fingerprint_of(text);
        let given = body.get("template").and_then(Json::as_str);
        let (Some(fingerprint), Some(data)) = (fingerprint, given.and_then(base64url::decode))
        else {
            return problem(ErrorCode::Malformed, None);
        };
        if data.len() > TEMPLATE_MAX {
            return problem(ErrorCode::TooLarge, None);
        }
        let its_own = crypto::sha256(&data)[..8] == fingerprint;
        if !its_own || radiopost::forms::Template::from_cbor(&data).is_err() {
            return problem(ErrorCode::Malformed, None);
        }
        let answer = Response::ok(200, json!({"fingerprint": text}));
        if published_template(fingerprint).is_some() || self.state.templates.contains_key(text) {
            return answer;
        }
        let own = self
            .state
            .templates_of
            .entry(account.to_owned())
            .or_default();
        if own.len() >= TEMPLATES_PER_ACCOUNT {
            return problem(ErrorCode::QuotaExceeded, None);
        }
        own.insert(text.to_owned());
        self.state
            .templates
            .insert(text.to_owned(), base64url::encode(&data));
        answer
    }

    /// The templates its users handed in (RP-5 §6.8), for the email their forms become (RP-6
    /// §3.1); the published ones are the programs' own.
    #[must_use]
    pub fn held_templates(&self) -> Vec<radiopost::forms::Template> {
        self.state
            .templates
            .values()
            .filter_map(|t| base64url::decode(t))
            .filter_map(|t| radiopost::forms::Template::from_cbor(&t).ok())
            .collect()
    }

    /// The holder of a valid bearer token that serves more than renewal (RP-5 §2, §3.2).
    #[must_use]
    pub fn token_holder(&self, token: Option<&str>) -> Option<Holder> {
        self.authorise(token).filter(|h| !h.renew_only)
    }

    /// The device keys of `account`'s credentials that are neither expired nor revoked, each
    /// once, in the order they were issued: what its held copies are sealed to (RP-5 §6.12).
    #[must_use]
    pub fn devices_of(&self, account: &str) -> Vec<[u8; 32]> {
        let mut out: Vec<[u8; 32]> = Vec::new();
        for (serial, issued) in &self.state.credentials {
            if !radiopost::address::same(&issued.address, account)
                || issued.expires <= self.now
                || issued.flags & flags::GATEWAY != 0
                || self.state.revoked.contains(serial)
            {
                continue;
            }
            let bytes: Vec<u8> = (0..issued.device.len())
                .step_by(2)
                .filter_map(|i| u8::from_str_radix(issued.device.get(i..i + 2)?, 16).ok())
                .collect();
            let Ok(key) = <[u8; 32]>::try_from(bytes) else {
                continue;
            };
            if !out.contains(&key) {
                out.push(key);
            }
        }
        out
    }

    /// RP-5 §2: the holder of a valid bearer token.
    fn authorise(&self, token: Option<&str>) -> Option<Holder> {
        let held = self.state.tokens.get(token?)?;
        (held.expires > self.now && !self.state.revoked.contains(&held.serial))
            .then(|| held.clone())
    }

    fn challenge(&mut self) -> Response {
        let nonce = base64url::encode(&self.fresh("nonce", 32));
        self.state
            .challenges
            .insert(nonce.clone(), self.now + NONCE_S);
        Response::ok(200, json!({"nonce": nonce, "expires": self.now + NONCE_S}))
    }

    fn login(&mut self, body: &Json) -> Response {
        let nonce_text = text(body, "nonce").to_owned();
        let nonce = base64url::decode(&nonce_text);
        let good = self.state.challenges.remove(&nonce_text).unwrap_or(0) > self.now;
        let Some(nonce) = nonce.filter(|_| good) else {
            return problem(ErrorCode::NotAuthorized, Some(401));
        };
        let (Some(credential), Some(signature)) =
            (unb64(body, "credential"), unb64(body, "signature"))
        else {
            return problem(ErrorCode::Malformed, None);
        };
        let (cbody, renew_only) =
            match self.verify_credential(&credential, &self.trust(), self.now, 0) {
                Ok(b) => (b, false),
                Err(r) => match self.renewable(&credential, r.code) {
                    Some(b) => (b, true),
                    None => return problem(r.code, None),
                },
            };
        let mut signed = nonce;
        signed.extend_from_slice(self.config.base_url.as_bytes());
        if !crypto::verify(context::API_LOGIN, &signed, &signature, &cbody.device) {
            return problem(ErrorCode::SignatureInvalid, None);
        }
        let token = format!("tok_{}", base64url::encode(&self.fresh("token", 18)));
        // a renewal-only token outlives a lapsed credential: it serves only the renewal
        let expires = if renew_only {
            self.now + TOKEN_S
        } else {
            (self.now + TOKEN_S).min(cbody.expires)
        };
        // the account by its address in lowercase (RP-0 §6.2), which every map here is keyed by,
        // whatever case an older post office issued the credential in
        let account = address::lowercase(&cbody.address);
        self.state.tokens.insert(
            token.clone(),
            Holder {
                address: account.clone(),
                operator: cbody.operator.clone(),
                device: hex(&cbody.device),
                flags: cbody.flags,
                serial: cbody.serial,
                expires,
                renew_only,
            },
        );
        if renew_only {
            // nothing else of the account's until the new credential is in use (RP-5 §3.2)
            return Response::ok(
                200,
                json!({"token": token, "expires": expires, "address": account,
                       "operator": cbody.operator, "flags": cbody.flags, "renew_only": true}),
            );
        }
        if cbody.flags & flags::GATEWAY != 0 {
            self.saw(&cbody.address, &cbody.operator);
        }
        let mut answer = json!({"token": token, "expires": expires, "address": account,
                                "operator": cbody.operator, "flags": cbody.flags});
        if !self.config.operators.is_empty()
            && self.is_operator(&cbody.address, &cbody.operator, cbody.flags)
        {
            answer["office"] = json!(true); // RP-5 §3.2
        }
        Response::ok(200, answer)
    }

    /// RP-5 §5.2, §5.6: the credential at `clock` and the statement (RP-1 §5, §6.3), with
    /// `called` as the station the statement must name.
    fn check_session(
        &self,
        body: &Json,
        called: &str,
        clock: u64,
    ) -> Result<(Statement, Body), ErrorCode> {
        let (Some(raw), Some(signature), Some(credential)) = (
            unb64(body, "statement"),
            unb64(body, "signature"),
            unb64(body, "credential"),
        ) else {
            return Err(ErrorCode::Malformed);
        };
        let stmt = Statement::decode(&raw).ok_or(ErrorCode::Malformed)?;
        let started = body
            .get("started")
            .and_then(Json::as_u64)
            .ok_or(ErrorCode::Malformed)?;
        let need = flags::RECEIVE
            | if stmt.messages.is_empty() {
                0
            } else {
                flags::SEND
            };
        let cbody = self
            .verify_credential(&credential, &self.trust(), clock, need)
            .map_err(|r| r.code)?;
        let seen: Vec<(String, [u8; 8])> = self
            .state
            .replay
            .iter()
            .filter(|(_, _, t)| started.saturating_sub(*t) < REPLAY_S)
            .filter_map(|(a, n, _)| {
                let bytes: Vec<u8> = (0..n.len())
                    .step_by(2)
                    .filter_map(|i| u8::from_str_radix(n.get(i..i + 2)?, 16).ok())
                    .collect();
                Some((a.clone(), bytes.try_into().ok()?))
            })
            .collect();
        // RP-5 §5.2: the gateway issued a challenge-form statement's challenge and checked it
        // (RP-1 §6.3 step 6); the post office takes it as issued, once.
        let challenge = stmt.challenge().filter(|c| {
            let c = hex(c);
            !self.state.replay.iter().any(|(a, n, t)| {
                a == &stmt.address && n == &c && started.saturating_sub(*t) < REPLAY_S
            })
        });
        let fresh = Freshness {
            now: started,
            seen: &seen,
            challenge,
            sent_nonce: None,
        };
        statement::verify(
            &stmt,
            &signature,
            &cbody,
            statement::Verifier::Gateway(called),
            &fresh,
        )?;
        Ok((stmt, cbody))
    }

    fn open_session(&mut self, gateway: &Holder, body: &Json) -> Response {
        let (stmt, cbody) = match self.check_session(body, &gateway.operator, self.now) {
            Ok(x) => x,
            Err(code) => return problem(code, None),
        };
        let started = body.get("started").and_then(Json::as_u64).unwrap_or(0);
        if started.abs_diff(self.now) > TIME_WINDOW_S {
            return problem(ErrorCode::TimeSkew, None);
        }
        let once = stmt
            .nonce()
            .map(|n| hex(&n))
            .or_else(|| stmt.challenge().map(|c| hex(&c)));
        if let Some(once) = once {
            let key = (stmt.address.clone(), once);
            self.state
                .replay
                .retain(|(a, n, _)| (a, n) != (&key.0, &key.1));
            self.state.replay.push((key.0, key.1, started));
        }
        let account = address::lowercase(&stmt.address);
        let mut waiting: Vec<Waiting> = self
            .state
            .mailboxes
            .get(&account)
            .map(|b| b.iter().filter(|w| !w.picked).cloned().collect())
            .unwrap_or_default();
        waiting.sort_by_key(|w| (std::cmp::Reverse(w.priority), w.serial));
        let mut accept = Vec::new();
        let mut decline = Vec::new();
        for id in &stmt.messages {
            if self.state.had.contains(&id.text()) {
                decline.push(json!({"id": id.text(), "code": 14, "name": "already-have"}));
            } else {
                accept.push(json!({"id": id.text(), "offset": 0}));
            }
        }
        let sid = format!("s_{}", base64url::encode(&self.fresh("session", 12)));
        let session = Session {
            gateway: gateway.operator.clone(),
            address: account,
            offers: stmt.messages.iter().map(ContentId::text).collect(),
            waiting: waiting.iter().map(|w| w.serial).collect(),
            expires: self.now + SESSION_S,
            gateway_session: text(body, "gateway_session").to_owned(),
            route: Route::of(body, &stmt.operator, vec![gateway.operator.clone()]),
        };
        let expires = session.expires;
        self.state.sessions.insert(sid.clone(), session);
        let mut answer = json!({
            "session": sid, "expires": expires,
            "waiting": waiting.iter().map(Waiting::entry).collect::<Vec<_>>(),
            "more": 0, "accept": accept, "decline": decline,
        });
        if body.get("renew").and_then(Json::as_bool) == Some(true) {
            let holder = Holder {
                address: address::lowercase(&cbody.address),
                operator: cbody.operator.clone(),
                device: hex(&cbody.device),
                flags: cbody.flags,
                serial: cbody.serial,
                expires: 0,
                renew_only: false,
            };
            answer["credential"] = base64url::encode(&self.renewed(&holder)).into();
        }
        Response::ok(201, answer)
    }

    fn in_session(
        &mut self,
        gateway: &Holder,
        method: &str,
        sid: &str,
        rest: &[&str],
        body: &Json,
    ) -> Response {
        let Some(session) = self
            .state
            .sessions
            .get(sid)
            .filter(|s| s.gateway == gateway.operator && s.expires > self.now)
            .cloned()
        else {
            return problem(ErrorCode::UnknownMessage, Some(404));
        };
        match (method, rest) {
            ("DELETE", []) => {
                self.state.sessions.remove(sid);
                Response::empty()
            }
            ("GET", ["messages", serial]) => {
                let serial = serial.parse::<u64>().ok();
                let Some(serial) = serial.filter(|s| session.waiting.contains(s)) else {
                    return problem(ErrorCode::UnknownMessage, None);
                };
                let w = self
                    .state
                    .mailboxes
                    .get(&session.address)
                    .and_then(|b| b.iter().find(|w| w.serial == serial));
                match w {
                    Some(w) => {
                        Response::ok(200, json!({"serial": serial, "id": w.id, "air": w.air}))
                    }
                    None => problem(ErrorCode::UnknownMessage, None),
                }
            }
            ("GET", ["waiting"]) => {
                let waiting: Vec<Json> = self
                    .state
                    .mailboxes
                    .get(&session.address)
                    .map(|b| {
                        b.iter()
                            .filter(|w| session.waiting.contains(&w.serial))
                            .map(Waiting::entry)
                            .collect()
                    })
                    .unwrap_or_default();
                Response::ok(200, json!({"waiting": waiting, "more": 0}))
            }
            ("POST", ["messages"]) => {
                let messages = body
                    .get("messages")
                    .and_then(Json::as_array)
                    .cloned()
                    .unwrap_or_default();
                let results = self.take(
                    &session.address,
                    &session.offers,
                    &messages,
                    Some(&session.route),
                );
                Response::ok(200, json!({"results": results}))
            }
            ("POST", ["pickups"]) => {
                let serials: Vec<u64> = body
                    .get("serials")
                    .and_then(Json::as_array)
                    .map(|a| a.iter().filter_map(Json::as_u64).collect())
                    .unwrap_or_default();
                if serials.iter().any(|s| !session.waiting.contains(s)) {
                    return problem(ErrorCode::UnknownMessage, None);
                }
                self.picked_up(&session.address, &serials, true);
                Response::empty()
            }
            ("POST", ["files"]) => self.files(&session.address, body),
            _ => problem(ErrorCode::UnknownMessage, Some(404)),
        }
    }

    /// RP-5 §5.3, RP-6 §2.5: held attachments asked for, sent in new messages.
    fn files(&mut self, address: &str, body: &Json) -> Response {
        let address: &str = &address::lowercase(address);
        let Some(asked) = body
            .get("files")
            .and_then(Json::as_array)
            .filter(|a| !a.is_empty())
        else {
            return problem(ErrorCode::Malformed, None);
        };
        // the held entries asked for, by message, in the order first asked
        let mut by_message: Vec<(Waiting, Message, Vec<cbor::Value>)> = Vec::new();
        for entry in asked {
            let serial = entry.get("serial").and_then(Json::as_u64);
            let r = unb64(entry, "ref").filter(|r| !r.is_empty());
            let (Some(serial), Some(r)) = (serial, r) else {
                return problem(ErrorCode::Malformed, None);
            };
            // picked up or not: the user reads the held list once the message has come
            let w = self
                .state
                .mailboxes
                .get(address)
                .and_then(|b| b.iter().find(|w| w.serial == serial))
                .cloned();
            let Some((w, original)) = w.and_then(|w| w.message().map(|m| (w, m))) else {
                return problem(ErrorCode::UnknownMessage, None);
            };
            let listed = original
                .map()
                .get(key::HELD)
                .and_then(cbor::Value::as_array)
                .and_then(|h| {
                    h.iter()
                        .find(|f| f.get(4).and_then(cbor::Value::as_bytes) == Some(&r[..]))
                })
                .cloned();
            let Some(listed) = listed.filter(|_| (self.held)(&r).is_some()) else {
                return problem(ErrorCode::UnknownMessage, None);
            };
            match by_message.iter_mut().find(|(x, _, _)| x.serial == serial) {
                Some((_, _, chosen)) => {
                    if !chosen.contains(&listed) {
                        chosen.push(listed);
                    }
                }
                None => by_message.push((w, original, vec![listed])),
            }
        }
        let mut made: Vec<(bool, Vec<u8>)> = Vec::new();
        for (w, original, entries) in &by_message {
            let mut group: Vec<cbor::Value> = Vec::new();
            for listed in entries {
                let mut more = group.clone();
                more.push(listed.clone());
                if self.held_air(address, original, &more).is_some() {
                    group = more;
                    continue;
                }
                let one = vec![listed.clone()];
                let (Some(air), Some(_)) = (
                    self.held_air(address, original, &group),
                    self.held_air(address, original, &one),
                ) else {
                    return problem(ErrorCode::TooLarge, None);
                };
                made.push((w.third_party, air));
                group = one;
            }
            match self.held_air(address, original, &group) {
                Some(air) => made.push((w.third_party, air)),
                None => return problem(ErrorCode::TooLarge, None),
            }
        }
        for (third_party, air) in made {
            let Ok(m) = Message::from_air(&air) else {
                continue;
            };
            let field = |k| m.map().get(k);
            let subject = field(key::SUBJECT)
                .and_then(cbor::Value::as_text)
                .unwrap_or("")
                .to_owned();
            let priority = field(key::PRIORITY)
                .and_then(cbor::Value::as_u64)
                .unwrap_or(0);
            let from = m.from().unwrap_or("").to_owned();
            let serial = self.next_mailbox_serial(address);
            self.deliver(
                address,
                serial,
                &air,
                &from,
                &subject,
                priority,
                third_party,
            );
        }
        Response {
            status: 202,
            body: None,
        }
    }

    /// RP-6 §2.5: the air form of the message bringing these held attachments of `original`,
    /// or `None` when it is over `max_air_bytes` (or one's data is gone).
    fn held_air(
        &self,
        address: &str,
        original: &Message,
        listed: &[cbor::Value],
    ) -> Option<Vec<u8>> {
        let mut files = Vec::new();
        let mut body = String::new();
        for f in listed {
            let name = f.get(1).and_then(cbor::Value::as_text).unwrap_or("");
            let kind = f.get(2).and_then(cbor::Value::as_text).unwrap_or("");
            let data = (self.held)(f.get(4).and_then(cbor::Value::as_bytes)?)?;
            let _ = writeln!(body, "{name}, {} bytes", data.len());
            files.push(cbor::Value::int_map(vec![
                (1, cbor::Value::text(name)),
                (2, cbor::Value::text(kind)),
                (3, cbor::Value::Bytes(data)),
            ]));
        }
        let subject = original
            .map()
            .get(key::SUBJECT)
            .and_then(cbor::Value::as_text)
            .unwrap_or("");
        let mut fields = vec![
            (key::V, cbor::Value::Uint(1)),
            (
                key::FROM,
                cbor::Value::text(&format!("postmaster@{}", domain_of(address))),
            ),
            (
                key::TO,
                cbor::Value::Array(vec![cbor::Value::text(address)]),
            ),
            (key::DATE, cbor::Value::Uint(self.now)),
            (
                key::SUBJECT,
                cbor::Value::text(&format!("Attachments: {subject}")),
            ),
            (key::BODY, cbor::Value::text(&body)),
            (key::FILES, cbor::Value::Array(files)),
            (
                key::REPLY_TO,
                cbor::Value::Bytes(original.content_id().0.to_vec()),
            ),
        ];
        if let Some(p) = original
            .map()
            .get(key::PRIORITY)
            .and_then(cbor::Value::as_u64)
            .filter(|p| *p != 0)
        {
            fields.push((key::PRIORITY, cbor::Value::Uint(p)));
        }
        let message = Message::from_map(&cbor::Value::int_map(fields)).ok()?;
        // judged on the air form it will be served as (RP-5 §5.3)
        let air = crate::air_form(&message, self.config.compress);
        (air.len() as u64 <= self.max_air_bytes).then_some(air)
    }

    /// RP-5 §5.4, in its order: in the statement, decodes to its ID, from the address.
    fn take(
        &mut self,
        address: &str,
        offers: &[String],
        messages: &[Json],
        route: Option<&Route>,
    ) -> Vec<Json> {
        let mut results = Vec::new();
        for m in messages {
            let id = text(m, "id");
            let cid = ContentId::from_text(id);
            let offered =
                cid.is_some_and(|c| offers.iter().any(|o| ContentId::from_text(o) == Some(c)));
            let Some(cid) = cid.filter(|_| offered) else {
                results.push(refused(
                    id,
                    ErrorCode::NotAuthorized,
                    "not in the session's statement",
                ));
                continue;
            };
            let message = unb64(m, "air").and_then(|a| Message::from_air(&a).ok());
            let Some(message) = message.filter(|msg| msg.content_id() == cid) else {
                results.push(refused(
                    id,
                    ErrorCode::Malformed,
                    "the air form is not this message",
                ));
                continue;
            };
            if !message.from().is_some_and(|f| address::same(f, address)) {
                results.push(refused(
                    id,
                    ErrorCode::NotAuthorized,
                    "not from the statement's address",
                ));
                continue;
            }
            // RP-5 §5.4: a list it names takes mail from its senders alone
            if let Some(list) = self.barred_list(&message) {
                let why = format!("only its senders write to {list}");
                results.push(refused(id, ErrorCode::NotAuthorized, &why));
                continue;
            }
            let fresh = self.state.had.insert(cid.text());
            if fresh {
                self.written_to(address, &message);
                self.deliver_here(&message, "");
                self.send_on(&message, "", route.cloned());
            }
            let status = if fresh { "accepted" } else { "duplicate" };
            results.push(json!({"id": id, "status": status}));
        }
        results
    }

    /// Whether an address is one of this post office's accounts: made, or named by a code.
    /// Another address at its domains (`postmaster@`, an email-only member, concept §3.1) has
    /// no radio mailbox.
    #[must_use]
    pub fn is_account(&self, address: &str) -> bool {
        let address = address.to_lowercase();
        self.state.accounts.contains(&address)
            || self.state.mailboxes.contains_key(&address)
            || self
                .state
                .codes
                .values()
                .any(|c| c.address.eq_ignore_ascii_case(&address))
    }

    /// Mail between this post office's own accounts goes to their radio mailboxes at once; its
    /// mail-server copy goes with what [`PostOffice::send_on`] sends (RP-6 §2.6).
    fn deliver_here(&mut self, message: &Message, has_it: &str) {
        let air = crate::air_form(message, self.config.compress);
        let subject = message
            .map()
            .get(key::SUBJECT)
            .and_then(cbor::Value::as_text)
            .unwrap_or("")
            .to_owned();
        let priority = message
            .map()
            .get(key::PRIORITY)
            .and_then(cbor::Value::as_u64)
            .unwrap_or(0);
        let from = message.from().unwrap_or("").to_owned();
        // accounts are kept in lowercase (RP-0 §6.2)
        let mut recipients: Vec<String> = message
            .recipients()
            .iter()
            .map(|r| r.to_ascii_lowercase())
            .collect();
        // RP-5 §6.9: the members of the lists it names, after its own addresses
        let (members, gateways) = self.list_expansion(message);
        recipients.extend(members);
        for address in recipients {
            if !self.ours(&address) || address::same(&address, has_it) || !self.is_account(&address)
            {
                continue;
            }
            let serial = self.next_mailbox_serial(&address);
            let also = gateways.get(&address).cloned().unwrap_or_default();
            // a user's own mail: its sender is licensed (RP-6 §5.1)
            self.deliver_placing(
                &address, serial, &air, &from, &subject, priority, false, &also,
            );
            self.picked_locally_here(&address);
        }
        self.lists_took(message);
    }

    /// What goes on by email: every recipient but the one that has it already (RP-6). Those
    /// at this post office's own domains get it in their mail-server mailboxes too, for their
    /// mail programs (RP-6 §2.6): one mailbox, whichever way it is read.
    fn send_on(&mut self, message: &Message, has_it: &str, route: Option<Route>) {
        // the sender's mail program shows it in its Sent folder too (RP-6 §2.6)
        let from = message.from().unwrap_or("").to_owned();
        if self.config.mail_server
            && self.is_account(&from)
            && let Some(message_id) = self.mail_message_id(&message.content_id().text(), &from)
        {
            self.state.to_mailboxes.push(MailboxTask {
                kind: "sent".into(),
                account: from,
                message_id,
                air: base64url::encode(&crate::air_form(message, false)),
                queued: self.now,
            });
        }
        // a list's address goes nowhere: its members go in its place (RP-5 §6.9)
        let lists = self.named_lists(message);
        let (members, _) = self.list_expansion(message);
        let to: Vec<String> = message
            .recipients()
            .iter()
            .map(|r| (*r).to_owned())
            .filter(|r| !lists.contains(&address::lowercase(r)))
            .chain(members)
            .filter(|r| !address::same(r, has_it))
            // with no mail server, a user here has no mailbox to copy it to
            .filter(|r| self.config.mail_server || !self.ours(r))
            .collect();
        if !to.is_empty() {
            self.state.outgoing.push(Outgoing {
                id: message.content_id().text(),
                air: base64url::encode(&crate::air_form(message, self.config.compress)),
                to,
                route,
                queued: self.now,
                email: None,
                envelope_from: None,
                held: false,
            });
        }
    }

    /// RP-5 §5.6 `local_pickups`: mark what the user already picked up at a gateway.
    fn picked_locally_here(&mut self, address: &str) {
        let address: &str = &address::lowercase(address);
        let ids = self
            .state
            .picked_locally
            .get(address)
            .cloned()
            .unwrap_or_default();
        let serials: Vec<u64> = self
            .state
            .mailboxes
            .get(address)
            .map(|b| {
                b.iter()
                    .filter(|w| ids.contains(&w.id))
                    .map(|w| w.serial)
                    .collect()
            })
            .unwrap_or_default();
        self.picked_up(address, &serials, true);
    }

    /// RP-5 §6.5: the recipients of mail a user sent join the user's accept list.
    fn written_to(&mut self, address: &str, message: &Message) {
        let address: &str = &address::lowercase(address);
        self.add_written(address, &message.recipients());
    }

    /// RP-5 §6.5, RP-6 §2.6: the recipients of mail the user sent from a mail program, signed in
    /// to the mail server (the submission's envelope: `To`, `Cc` and `Bcc` alike), join the
    /// user's accept list.
    pub fn written_from_mail_program(&mut self, address: &str, recipients: &[String]) {
        let address: &str = &address::lowercase(address);
        let recipients: Vec<&str> = recipients.iter().map(String::as_str).collect();
        self.add_written(address, &recipients);
    }

    fn add_written(&mut self, address: &str, recipients: &[&str]) {
        let address: &str = &address::lowercase(address);
        let on = self
            .state
            .settings
            .get(address)
            .and_then(|s| s.get("accept_on_send"))
            .and_then(Json::as_bool)
            .unwrap_or(true);
        if !on {
            return;
        }
        let entries = self.state.accept.entry(address.to_owned()).or_default();
        for r in recipients {
            if is_entry(&r.to_lowercase()) && !on_list(r, entries) {
                entries.push(r.to_lowercase());
            }
        }
    }

    fn renewed(&mut self, held: &Holder) -> Vec<u8> {
        self.issue(&held.address, &held.operator, held.device(), held.flags)
    }

    fn accept_list(&mut self, address: &str, method: &str, body: &Json) -> Response {
        let address: &str = &address::lowercase(address);
        if method == "POST" {
            let list = |k| -> Option<Vec<String>> {
                body.get(k).map_or(Some(Vec::new()), |v| {
                    v.as_array()?
                        .iter()
                        .map(|e| e.as_str().map(str::to_lowercase).filter(|e| is_entry(e)))
                        .collect()
                })
            };
            let (Some(add), Some(remove)) = (list("add"), list("remove")) else {
                return problem(ErrorCode::Malformed, None);
            };
            let entries = self.state.accept.entry(address.to_owned()).or_default();
            for e in add {
                if !entries.contains(&e) {
                    entries.push(e);
                }
            }
            entries.retain(|e| !remove.contains(e));
        } else if method != "GET" {
            return problem(ErrorCode::UnknownMessage, Some(404));
        }
        let entries = self.state.accept.get(address).cloned().unwrap_or_default();
        Response::ok(200, json!({"entries": entries}))
    }

    /// RP-5 §6.3 `radio_skips_read`: messages the user read in a mail program are taken as
    /// picked up, and their copies placed ahead dropped. Returns how many were not already.
    pub fn read_in_mail_program(&mut self, address: &str, serials: &[u64]) -> usize {
        let address: &str = &address::lowercase(address);
        let before = self.unpicked(address);
        self.picked_up(address, serials, false);
        before - self.unpicked(address)
    }

    fn unpicked(&self, address: &str) -> usize {
        let address: &str = &address::lowercase(address);
        self.state
            .mailboxes
            .get(address)
            .map_or(0, |b| b.iter().filter(|w| !w.picked).count())
    }

    /// RP-5 §5.5: mark them, and have every copy placed ahead dropped (§5.8). Picked up by radio,
    /// they are marked read in the mail program too (RP-6 §2.6); read there already, they are not
    /// marked again.
    fn picked_up(&mut self, address: &str, serials: &[u64], by_radio: bool) {
        let address: &str = &address::lowercase(address);
        let mut newly = Vec::new();
        let mut read = Vec::new();
        if let Some(b) = self.state.mailboxes.get_mut(address) {
            for w in b
                .iter_mut()
                .filter(|w| serials.contains(&w.serial) && !w.picked)
            {
                w.picked = true;
                w.picked_at = self.now;
                newly.push(w.serial);
                read.push((w.id.clone(), w.from.clone()));
            }
        }
        if by_radio && self.is_account(address) {
            for (id, from) in read {
                if let Some(message_id) = self.mail_message_id(&id, &from) {
                    self.state.to_mailboxes.push(MailboxTask {
                        kind: "read".into(),
                        account: address.to_owned(),
                        message_id,
                        air: String::new(),
                        queued: self.now,
                    });
                }
            }
        }
        for serial in newly {
            for items in self.state.copies.values_mut() {
                let held = items.iter().any(|i| {
                    i.get("address").and_then(Json::as_str) == Some(address)
                        && i.get("serial").and_then(Json::as_u64) == Some(serial)
                });
                if held {
                    items.push(json!({"kind": "drop", "address": address, "serial": serial}));
                }
            }
        }
    }

    /// RP-5 §5.6: each session checked at its own `started`, one answer each, in order.
    fn reports(&mut self, gateway: &Holder, body: &Json) -> Response {
        let mut out = Vec::new();
        for s in body
            .get("sessions")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let path: Vec<String> = s
                .get("path")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let called = path
                .first()
                .cloned()
                .unwrap_or_else(|| gateway.operator.clone());
            if path.last().is_some_and(|l| *l != gateway.operator) {
                out.push(coded(ErrorCode::NotAuthorized));
                continue;
            }
            let started = s.get("started").and_then(Json::as_u64).unwrap_or(0);
            let stmt = match self.check_session(&s, &called, started) {
                Ok((stmt, _)) => stmt,
                Err(code) => {
                    out.push(coded(code));
                    continue;
                }
            };
            let offers: Vec<String> = stmt.messages.iter().map(ContentId::text).collect();
            let messages = s
                .get("messages")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default();
            let gateways = if path.is_empty() {
                vec![gateway.operator.clone()]
            } else {
                path.clone()
            };
            let route = Route::of(&s, &stmt.operator, gateways);
            let results = self.take(&stmt.address, &offers, &messages, Some(&route));
            let pickups: Vec<u64> = s
                .get("pickups")
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_u64).collect())
                .unwrap_or_default();
            self.picked_up(&stmt.address, &pickups, true);
            let local: Vec<String> = s
                .get("local_pickups")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .filter(|t| ContentId::from_text(t).is_some())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            self.state
                .picked_locally
                .entry(stmt.address.clone())
                .or_default()
                .extend(local);
            self.picked_locally_here(&stmt.address);
            out.push(json!({"results": results}));
        }
        Response::ok(200, json!({"sessions": out}))
    }

    /// RP-5 §4.4, §5.8: a gateway's record, from this post office's registry or the lists of the
    /// post offices it knows, and the domains of the post office that listed it. `None` for a
    /// callsign no list names, or an ambiguous one.
    #[must_use]
    pub fn record_of(&self, callsign: &str) -> Option<(Json, Vec<String>)> {
        let mut by_api: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (domain, listed) in &self.state.listed {
            if self.config.trust.keys.contains_key(domain) && !self.config.domains.contains(domain)
            {
                by_api.entry(&listed.api).or_default().push(domain.clone());
            }
        }
        let others: Vec<(String, Vec<Json>)> = by_api
            .values()
            .map(|ds| (ds[0].clone(), self.state.listed[&ds[0]].gateways.clone()))
            .collect();
        let home = self.config.domains.first().cloned().unwrap_or_default();
        let ours: Vec<Json> = self.state.gateways.values().cloned().collect();
        let merged = radiopost::gateway_list::merge(&home, &ours, &others);
        if merged.ambiguous.iter().any(|c| c == callsign) {
            return None;
        }
        let mut record = merged
            .gateways
            .into_iter()
            .find(|r| r["callsign"].as_str() == Some(callsign))?;
        let by = record["post_office"].as_str().unwrap_or("").to_owned();
        if let Some(o) = record.as_object_mut() {
            o.remove("post_office");
        }
        let domains = if by == home {
            self.config.domains.clone()
        } else {
            let api = &self.state.listed[&by].api;
            by_api.get(api.as_str()).cloned().unwrap_or_default()
        };
        Some((record, domains))
    }

    /// RP-5 §5.8: a gateway's items go only to a credential with its callsign as `operator`,
    /// issued by the post office whose list gave its record.
    fn theirs(&self, gateway: &Holder) -> bool {
        self.record_of(&gateway.operator)
            .is_some_and(|(_, domains)| domains.contains(&domain_of(&gateway.address).to_owned()))
    }

    /// RP-5 §5.8: whether this post office places items at the gateway, or may.
    fn placing(&self, callsign: &str) -> bool {
        if let Some((record, _)) = self.record_of(callsign) {
            let usual = self.state.settings.values().any(|s| {
                s["usual_gateways"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|g| g.as_str() == Some(callsign)))
            });
            let copies = record["copies"].as_object().is_some_and(|o| !o.is_empty());
            if usual && copies {
                return true;
            }
            // a list of it names the gateway (RP-5 §6.9)
            if copies && self.named_by_a_list(callsign) {
                return true;
            }
            // a route names it as `via` (RP-7 §6.1)
            if self.state.routes.iter().any(|r| r.via == callsign) {
                return true;
            }
            // a radio link names it as this post office's gateway (RP-5 §7.10)
            if self.links_place_at(callsign) {
                return true;
            }
        }
        let held = self.state.copies.get(callsign).map_or(0, Vec::len);
        held > self.state.acked.get(callsign).copied().unwrap_or(0)
    }

    /// RP-5 §5.8: the items for this gateway after the cursor. Cursors here are `c_<count>`. A
    /// poll answered `placing` false is not counted (RP-7 §4.1), and a credential from a post
    /// office that did not list the gateway gets nothing, uncounted.
    fn poll(&mut self, gateway: &Holder, query: &str) -> Response {
        self.saw(&gateway.address, &gateway.operator);
        if !self.theirs(gateway) {
            return Response::ok(200, json!({"cursor": "c_0", "placing": false, "items": []}));
        }
        // back from being cut off: its forward items are dropped where they wait (RP-7 §4.1)
        self.state.cut.remove(&gateway.operator);
        for (via, address, serial) in self
            .state
            .forwarded
            .remove(&gateway.operator)
            .unwrap_or_default()
        {
            self.state
                .copies
                .entry(via)
                .or_default()
                .push(json!({"kind": "drop", "address": address, "serial": serial}));
        }
        let after = query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| *k == "after")
            .map_or("", |(_, v)| v);
        let start = after
            .strip_prefix("c_")
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or(0);
        let items = self
            .state
            .copies
            .get(&gateway.operator)
            .cloned()
            .unwrap_or_default();
        let placing = self.placing(&gateway.operator);
        if placing {
            self.state
                .last_poll
                .insert(gateway.operator.clone(), self.now);
        } else {
            self.state.last_poll.remove(&gateway.operator);
        }
        let rest: Vec<Json> = items.iter().skip(start).cloned().collect();
        Response::ok(
            200,
            json!({"cursor": format!("c_{}", items.len()), "placing": placing, "items": rest}),
        )
    }

    /// RP-5 §5.8: the gateway holds everything up to the cursor; another's ack counts not.
    fn ack(&mut self, gateway: &Holder, body: &Json) -> Response {
        let held = text(body, "cursor")
            .strip_prefix("c_")
            .and_then(|n| n.parse::<usize>().ok());
        if let Some(n) = held
            && self.theirs(gateway)
        {
            let all = self.state.copies.get(&gateway.operator).map_or(0, Vec::len);
            let acked = self
                .state
                .acked
                .entry(gateway.operator.clone())
                .or_default();
            *acked = (*acked).max(n.min(all));
        }
        Response::empty()
    }

    /// RP-5 §6.1: a one-time code, and a signature that proves the new device holds its key.
    fn enroll(&mut self, body: &Json) -> Response {
        if body.get("grant").is_some() {
            return self.enroll_granted(body);
        }
        let code_text = text(body, "code").to_owned();
        let code = self.state.codes.get(&code_text).cloned();
        let Some(code) = code.filter(|c| {
            c.expires > self.now
                && address::same(&c.address, text(body, "address"))
                && c.operator == text(body, "operator")
        }) else {
            return problem(ErrorCode::NotAuthorized, None);
        };
        let device = unb64(body, "device").and_then(|d| <[u8; 32]>::try_from(d).ok());
        let (Some(device), Some(signature)) = (device, unb64(body, "signature")) else {
            return problem(ErrorCode::Malformed, None);
        };
        let mut signed = code_text.into_bytes();
        signed.extend_from_slice(self.config.base_url.as_bytes());
        if !crypto::verify(context::API_ENROLL, &signed, &signature, &device) {
            return problem(ErrorCode::SignatureInvalid, None);
        }
        // used: only by an enrollment that succeeds (RP-5 §6.1)
        self.state.codes.remove(text(body, "code"));
        let credential = self.issue(&code.address, &code.operator, device, code.flags);
        Response::ok(200, json!({"credential": base64url::encode(&credential)}))
    }

    /// RP-5 §6.1 with a device grant (§6.10): its eight checks, in their order.
    fn enroll_granted(&mut self, body: &Json) -> Response {
        let grant_text = body.get("grant").and_then(Json::as_str);
        let grant = grant_text.and_then(Grant::from_text);
        let device = unb64(body, "device").and_then(|d| <[u8; 32]>::try_from(d).ok());
        let signature = unb64(body, "signature");
        // 1: the request's form; a code and a grant together are malformed
        let (Some(grant_text), Some(grant), Some(device), Some(signature), None) =
            (grant_text, grant, device, signature, body.get("code"))
        else {
            return problem(ErrorCode::Malformed, None);
        };
        // 2: its operators may turn grants off
        if !self.config.device_grants {
            return problem(ErrorCode::RefusedByPolicy, None);
        }
        // 3: the granting device's credential, checked as RP-1 §5 says
        let cbody = match self.verify_credential(&grant.credential, &self.trust(), self.now, 0) {
            Ok(b) => b,
            Err(r) => return problem(r.code, None),
        };
        // 4: one of this post office's own user accounts, and a grant for this post office
        if !self.ours(&cbody.address)
            || cbody.flags & flags::GATEWAY != 0
            || grant.base_url != self.config.base_url
        {
            return problem(ErrorCode::NotAuthorized, None);
        }
        // 5: signed by the granting device
        if !grant.signed_by(&cbody.device) {
            return problem(ErrorCode::SignatureInvalid, None);
        }
        // 6: in its time, and not used before
        self.state.grants_used.retain(|_, ends| *ends > self.now);
        let id = hex(&grant.id);
        if grant.expires <= self.now
            || grant.expires > self.now + radiopost::grant::MOST_S
            || self.state.grants_used.contains_key(&id)
        {
            return problem(ErrorCode::NotAuthorized, None);
        }
        // 7: an address or operator the request names is the grant's
        let address_differs = body
            .get("address")
            .is_some_and(|a| !a.as_str().is_some_and(|a| address::same(a, &cbody.address)));
        let operator_differs = body
            .get("operator")
            .is_some_and(|o| o.as_str() != Some(cbody.operator.as_str()));
        if address_differs || operator_differs {
            return problem(ErrorCode::NotAuthorized, None);
        }
        // 8: the new device holds its key
        let mut signed = grant_text.as_bytes().to_vec();
        signed.extend_from_slice(self.config.base_url.as_bytes());
        if !crypto::verify(context::API_ENROLL, &signed, &signature, &device) {
            return problem(ErrorCode::SignatureInvalid, None);
        }
        // used: only by an enrollment that succeeds (RP-5 §6.10)
        self.state.grants_used.insert(id, grant.expires);
        let credential = self.issue(&cbody.address, &cbody.operator, device, cbody.flags);
        let serial = self.state.next_serial - 1;
        if let Some(issued) = self.state.credentials.get_mut(&serial) {
            issued.granted_by = Some(cbody.serial);
        }
        Response::ok(200, json!({"credential": base64url::encode(&credential)}))
    }

    /// RP-5 §6.4: a user registers a gateway they operate, and gets its credential.
    fn register(&mut self, user: &Holder, body: &Json) -> Response {
        let mut record = body.get("record").cloned().unwrap_or_else(|| json!({}));
        if record.get("operator").and_then(Json::as_str) != Some(user.operator.as_str()) {
            return problem(ErrorCode::NotAuthorized, None);
        }
        let device = unb64(body, "device").and_then(|d| <[u8; 32]>::try_from(d).ok());
        let callsign = text(&record, "callsign").to_owned();
        let (Some(device), Some(signature)) = (device, unb64(body, "signature")) else {
            return problem(ErrorCode::Malformed, None);
        };
        let mut signed = callsign.clone().into_bytes();
        signed.extend_from_slice(self.config.base_url.as_bytes());
        if callsign.is_empty()
            || !crypto::verify(context::API_GATEWAY, &signed, &signature, &device)
        {
            return problem(ErrorCode::SignatureInvalid, None);
        }
        record["updated"] = self.now.into();
        // `seen` is the post office's to say (RP-5 §6.4)
        if let Some(m) = record.as_object_mut() {
            m.remove("seen");
        }
        self.state.gateways.insert(callsign.clone(), record);
        let credential = self.issue(
            &user.address,
            &callsign,
            device,
            flags::SEND | flags::GATEWAY,
        );
        Response::ok(201, json!({"credential": base64url::encode(&credential)}))
    }

    /// A registered gateway reached this post office now with its own credential, one this post
    /// office issued (RP-5 §4.4, `seen`): another post office's credential for its callsign does
    /// not say the gateway is on.
    pub(crate) fn saw(&mut self, address: &str, callsign: &str) {
        if !self.own_credential(address) {
            return;
        }
        if let Some(found) = self.registered(callsign) {
            self.state.gateways_seen.insert(found, self.now);
        }
    }

    /// Whether a credential naming `address` is this post office's own: its address at one of its
    /// domains (RP-5 §5.8, §5.9).
    pub(crate) fn own_credential(&self, address: &str) -> bool {
        let domain = domain_of(address).to_lowercase();
        self.config
            .domains
            .iter()
            .any(|d| d.eq_ignore_ascii_case(&domain))
    }

    /// The callsign a gateway's record is kept under, compared without regard to case (RP-0 §6.1).
    pub(crate) fn registered(&self, callsign: &str) -> Option<String> {
        self.state
            .gateways
            .keys()
            .find(|c| c.eq_ignore_ascii_case(callsign))
            .cloned()
    }

    /// RP-5 §6.4: the user whose callsign is the record's `operator` replaces it, checked in
    /// §6.4's order. No credential is issued: a gateway whose scan changed had registered again
    /// with `POST`, and each time added a credential (sixteen for one gateway in two weeks).
    fn update_own(&mut self, user: &Holder, callsign: &str, body: &Json) -> Response {
        let Some(found) = self.registered(callsign) else {
            return problem(ErrorCode::UnknownMessage, Some(404));
        };
        let Some(mut record) = body
            .get("record")
            .filter(|r| r.is_object())
            .filter(|r| {
                r.get("callsign")
                    .and_then(Json::as_str)
                    .is_some_and(|c| c.eq_ignore_ascii_case(&found))
            })
            .cloned()
        else {
            return problem(ErrorCode::Malformed, None);
        };
        let held = self.state.gateways[&found]
            .get("operator")
            .and_then(Json::as_str);
        let new = record.get("operator").and_then(Json::as_str);
        if held != Some(user.operator.as_str()) || new != Some(user.operator.as_str()) {
            return problem(ErrorCode::NotAuthorized, None);
        }
        if let Some(m) = record.as_object_mut() {
            m.remove("seen"); // the post office's to say (RP-5 §6.4)
        }
        record["callsign"] = found.clone().into(); // the spelling first registered
        record["updated"] = self.now.into();
        self.state.gateways.insert(found, record);
        Response::empty()
    }

    /// RP-5 §6.4: the user whose callsign is the record's `operator` withdraws it.
    fn withdraw_own(&mut self, user: &Holder, callsign: &str) -> Response {
        let Some(found) = self.registered(callsign) else {
            return problem(ErrorCode::UnknownMessage, Some(404));
        };
        let operator = self.state.gateways[&found]
            .get("operator")
            .and_then(Json::as_str);
        if operator != Some(user.operator.as_str()) {
            return problem(ErrorCode::NotAuthorized, None);
        }
        self.withdrawal(&found)
    }

    /// RP-5 §6.4, §7.7: a withdrawal's answer, the callsign as registered and the serials
    /// revoked.
    pub(crate) fn withdrawal(&mut self, callsign: &str) -> Response {
        match self.withdraw_gateway(callsign) {
            Some((callsign, revoked)) => {
                Response::ok(200, json!({"callsign": callsign, "revoked": revoked}))
            }
            None => problem(ErrorCode::UnknownMessage, Some(404)),
        }
    }

    /// Withdraws a gateway's registration (RP-5 §6.4, §7.7): its record leaves the gateway list,
    /// every credential issued with its callsign as `operator` and the `gateway` flag is revoked
    /// with its tokens, the items placed there are dropped and nothing more is placed, and the
    /// forward items placed for it at other gateways are dropped as when it polls again (RP-7
    /// §4.1). Returns the callsign as registered and every serial revoked; `None` when no record
    /// has the callsign.
    pub fn withdraw_gateway(&mut self, callsign: &str) -> Option<(String, Vec<u64>)> {
        let found = self.registered(callsign)?;
        self.state.gateways.remove(&found);
        let serials: Vec<u64> = self
            .state
            .credentials
            .iter()
            .filter(|(_, c)| c.operator == found && c.flags & flags::GATEWAY != 0)
            .map(|(s, _)| *s)
            .collect();
        for s in &serials {
            if !self.state.revoked.contains(s) {
                self.state.revoked.push(*s);
            }
        }
        self.state
            .tokens
            .retain(|_, h| !serials.contains(&h.serial));
        self.state.copies.remove(&found);
        self.state.acked.remove(&found);
        // what it was told of the lists goes with its copies (RP-5 §5.8)
        self.state.list_placed.remove(&found);
        self.state.last_poll.remove(&found);
        self.state.gateways_seen.remove(&found);
        self.state.gateways_status.remove(&found); // RP-5 §6.4: its report goes with it
        self.state.cut.remove(&found);
        for (via, address, serial) in self.state.forwarded.remove(&found).unwrap_or_default() {
            self.state
                .copies
                .entry(via)
                .or_default()
                .push(json!({"kind": "drop", "address": address, "serial": serial}));
        }
        Some((found, serials))
    }

    /// The gateways registered here, for its operators (the desk's `/office/gateways`,
    /// `radiopost-po gateways`): each record; the account its newest gateway credential names,
    /// which is who registered it; each such credential's serial, end and whether it is revoked;
    /// how many items placed there it has not yet acknowledged (RP-5 §5.8); when it last polled;
    /// and whether it is counted cut off (RP-7 §4.1).
    #[must_use]
    pub fn registrations(&self) -> Vec<Json> {
        self.state
            .gateways
            .iter()
            .map(|(callsign, record)| {
                let issued: Vec<(&u64, &crate::operator::Issued)> = self
                    .state
                    .credentials
                    .iter()
                    .filter(|(_, c)| c.operator == *callsign && c.flags & flags::GATEWAY != 0)
                    .collect();
                let credentials: Vec<Json> = issued
                    .iter()
                    .map(|(s, c)| {
                        json!({"serial": s, "expires": c.expires,
                               "revoked": self.state.revoked.contains(s)})
                    })
                    .collect();
                let placed = self
                    .state
                    .copies
                    .get(callsign)
                    .map_or(0, Vec::len)
                    .saturating_sub(self.state.acked.get(callsign).copied().unwrap_or(0));
                json!({
                    "callsign": callsign,
                    "operator": record["operator"],
                    "address": issued.last().map(|(_, c)| c.address.clone()),
                    "record": record,
                    "credentials": credentials,
                    "placed": placed,
                    "last_poll": self.state.last_poll.get(callsign),
                    "cut_off": self.state.cut.contains(callsign),
                })
            })
            .collect()
    }

    // -- station-to-station reports (RP-5 §6.6) -----------------------------------------------

    fn direct(&mut self, user: &Holder, body: &Json) -> Response {
        let mut out = Vec::new();
        for s in body
            .get("sessions")
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default()
        {
            match self.check_direct(user, &s) {
                Err(code) => out.push(coded(code)),
                Ok((mine, theirs)) => {
                    let mut results = Vec::new();
                    for m in s.get("sent").and_then(Json::as_array).into_iter().flatten() {
                        results.push(self.sent_direct(&mine, &theirs, m));
                    }
                    for m in s
                        .get("received")
                        .and_then(Json::as_array)
                        .into_iter()
                        .flatten()
                    {
                        results.push(self.received_direct(&mine, &theirs, m));
                    }
                    out.push(json!({"results": results}));
                }
            }
        }
        Response::ok(200, json!({"sessions": out}))
    }

    /// RP-5 §6.6's checks, in order: the two statements, or the first failure.
    fn check_direct(&self, user: &Holder, s: &Json) -> Result<(Statement, Statement), ErrorCode> {
        let started = s.get("started").and_then(Json::as_u64).unwrap_or(0);
        let role = s.get("role").and_then(Json::as_str);
        let proof = |side: &str| -> Option<(Vec<u8>, Statement, Vec<u8>)> {
            let p = s.get(side)?;
            Some((
                unb64(p, "credential")?,
                Statement::decode(&unb64(p, "statement")?)?,
                unb64(p, "signature")?,
            ))
        };
        let (Some(mine), Some(theirs)) = (proof("mine"), proof("theirs")) else {
            return Err(ErrorCode::Malformed);
        };
        if !matches!(role, Some("caller" | "called")) {
            return Err(ErrorCode::Malformed);
        }
        // A caller's statement in challenge form holds no nonce: the report gives its HELLO's,
        // which the station called's statement carries.
        let caller_statement = if role == Some("caller") {
            &mine.1
        } else {
            &theirs.1
        };
        let caller_nonce = match caller_statement.challenge() {
            None => caller_statement.nonce(),
            Some(_) => Some(
                unb64(s, "nonce")
                    .and_then(|n| <[u8; 8]>::try_from(n.as_slice()).ok())
                    .ok_or(ErrorCode::Malformed)?,
            ),
        };
        let any = |k: &str| {
            s.get(k)
                .and_then(Json::as_array)
                .is_some_and(|a| !a.is_empty())
        };
        let mine_need = if any("sent") { flags::SEND } else { 0 }
            | if any("received") { flags::RECEIVE } else { 0 };
        let theirs_need = if any("received") { flags::SEND } else { 0 };
        let trust = self.trust();
        let mine_body = self
            .verify_credential(&mine.0, &trust, started, mine_need)
            .map_err(|r| r.code)?;
        let theirs_body = self
            .verify_credential(&theirs.0, &trust, started, theirs_need)
            .map_err(|r| r.code)?;
        if !address::same(&mine_body.address, &user.address) || !self.ours(&user.address) {
            return Err(ErrorCode::NotAuthorized);
        }
        let (calling, answering) = if role == Some("caller") {
            ((&mine, &mine_body), (&theirs, &theirs_body))
        } else {
            ((&theirs, &theirs_body), (&mine, &mine_body))
        };
        // RP-1 §6.3 as for a statement relayed later: its time against `started`, or, in
        // challenge form, the challenge taken as the station called's, which checked it.
        let relayed = Freshness {
            now: started,
            seen: &[],
            challenge: calling.0.1.challenge(),
            sent_nonce: None,
        };
        statement::verify(
            &calling.0.1,
            &calling.0.2,
            calling.1,
            statement::Verifier::Client(&answering.1.operator),
            &relayed,
        )?;
        let answered = Freshness {
            sent_nonce: caller_nonce,
            ..relayed
        };
        statement::verify(
            &answering.0.1,
            &answering.0.2,
            answering.1,
            statement::Verifier::Client(&calling.1.operator),
            &answered,
        )?;
        Ok((mine.1, theirs.1))
    }

    /// The message, if its statement lists it and it is it, from the statement's address.
    fn direct_message(stmt: &Statement, m: &Json) -> Option<Message> {
        let id = ContentId::from_text(text(m, "id"))?;
        let message = Message::from_air(&unb64(m, "air")?).ok()?;
        (stmt.messages.contains(&id)
            && message.content_id() == id
            && message
                .from()
                .is_some_and(|f| address::same(f, &stmt.address)))
        .then_some(message)
    }

    fn sent_direct(&mut self, mine: &Statement, theirs: &Statement, m: &Json) -> Json {
        let id = text(m, "id");
        let Some(message) = Self::direct_message(mine, m) else {
            return refused(
                id,
                ErrorCode::NotAuthorized,
                "not this user's, in its statement",
            );
        };
        if let Some(list) = self.barred_list(&message) {
            let why = format!("only its senders write to {list}");
            return refused(id, ErrorCode::NotAuthorized, &why);
        }
        if !self.state.had.insert(message.content_id().text()) {
            return json!({"id": id, "status": "duplicate"});
        }
        self.written_to(&mine.address, &message);
        self.deliver_here(&message, &theirs.address);
        self.send_on(&message, &theirs.address, None);
        let others: Vec<&str> = message
            .recipients()
            .into_iter()
            .filter(|r| !address::same(r, &theirs.address))
            .collect();
        json!({"id": id, "status": "accepted", "sent_on": others})
    }

    fn received_direct(&mut self, mine: &Statement, theirs: &Statement, m: &Json) -> Json {
        let id = text(m, "id");
        let Some(message) = Self::direct_message(theirs, m) else {
            return refused(
                id,
                ErrorCode::NotAuthorized,
                "not the other station's, signed",
            );
        };
        if !address::among(&mine.address, &message.recipients()) {
            return refused(id, ErrorCode::NotAuthorized, "not addressed to this user");
        }
        let account = address::lowercase(&mine.address);
        let box_has = self
            .state
            .mailboxes
            .get(&account)
            .is_some_and(|b| b.iter().any(|w| w.id == message.content_id().text()));
        if box_has {
            return json!({"id": id, "status": "duplicate"});
        }
        let serial = self.next_mailbox_serial(&account);
        let subject = message
            .map()
            .get(key::SUBJECT)
            .and_then(cbor::Value::as_text)
            .unwrap_or("")
            .to_owned();
        let priority = message
            .map()
            .get(key::PRIORITY)
            .and_then(cbor::Value::as_u64)
            .unwrap_or(0);
        self.state
            .mailboxes
            .entry(account)
            .or_default()
            .push(Waiting {
                serial,
                air: base64url::encode(&crate::air_form(&message, self.config.compress)),
                id: id.to_owned(),
                from: message.from().unwrap_or("").to_owned(),
                subject,
                priority,
                picked: true,
                third_party: false,
                picked_at: self.now,
            });
        json!({"id": id, "status": "accepted", "serial": serial})
    }
}
