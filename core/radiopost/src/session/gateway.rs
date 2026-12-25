// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-3, the gateway's side, online: the user's session carried to the user's post office
//! (RP-3 §9, RP-5 §5).
//!
//! The engine does no input or output of its own. The post office is an [`Upstream`] the program
//! gives it, which it calls when the session needs it: on `HELLO` to open the session, for each
//! message it sends, when the caller hands mail in, and when the caller's `RECEIPT` says what it
//! picked up. Tests give it the post office itself, in process; the gateway program gives it the
//! post office's API over HTTPS.
//!
//! The same engine answers a forwarding session (RP-7 §2) once given a partner
//! ([`Gateway::with_partner`]): a cut-off gateway calling with `HELLO` role 1. The partner's own
//! store is then the [`Upstream`]: it checks the caller's gateway credential, lists the forward
//! items it holds for it, gives their placements, and keeps the records the engine took
//! ([`Upstream::take_records`]). The engine checks each `PROOF` (RP-7 §3.3) and each forwarded
//! message against the records it took.

use std::collections::HashMap;

use serde_json::{Value as Json, json};

use super::{
    Caps, Event, Inbound, Outgoing, Receipts, VERSION, WaitingEntry, done, error_pdu,
    error_pdu_saying, flags, listed_ids, listed_pairs, msg_pdus, piece_for, transmission,
};
use crate::address;
use crate::base64url;
use crate::cbor::Value;
use crate::credential::{self, Credential, Trust};
use crate::crypto::ContentId;
use crate::error::ErrorCode;
use crate::forwarding::{self, Checked, Forwarded, Proof};
use crate::message::Message;
use crate::pdu::{Deframer, kind};
use crate::statement::{Form, Statement, TIME_WINDOW_S};

/// A user's post office, as a gateway reaches it for one session (RP-5 §5).
pub trait Upstream {
    /// `POST /sessions` with this body: the post office's answer (RP-5 §5.2).
    ///
    /// # Errors
    /// The code the post office refused the session with.
    fn open(&mut self, body: &Json) -> Result<Json, ErrorCode>;
    /// A waiting message's air form (RP-5 §5.3).
    ///
    /// # Errors
    /// The code the post office answered with.
    fn fetch(&mut self, serial: u64) -> Result<Vec<u8>, ErrorCode>;
    /// The messages the user sent, handed in (RP-5 §5.4): for each, `Ok` when the post office has
    /// it (`accepted` or `duplicate`), or the code it refused it with.
    ///
    /// # Errors
    /// The post office could not be reached: every message fails with this code.
    fn hand_in(
        &mut self,
        messages: &[(ContentId, Vec<u8>)],
    ) -> Result<Vec<Result<(), ErrorCode>>, ErrorCode>;
    /// Messages the user picked up (RP-5 §5.5).
    ///
    /// # Errors
    /// The code the post office answered with.
    fn picked_up(&mut self, serials: &[u64]) -> Result<(), ErrorCode>;
    /// A local message's air form, by content ID (RP-7 §4.4): only a cut-off gateway holds any.
    ///
    /// # Errors
    /// `unknown-message` when it holds no such message.
    fn fetch_local(&mut self, _id: &ContentId) -> Result<Vec<u8>, ErrorCode> {
        Err(ErrorCode::UnknownMessage)
    }
    /// Local messages the user picked up, by content ID (RP-7 §4.4): kept in the user's session
    /// record as its local pickups.
    ///
    /// # Errors
    /// The pickups could not be kept.
    fn picked_up_local(&mut self, _ids: &[ContentId]) -> Result<(), ErrorCode> {
        Ok(())
    }
    /// Held attachments the user asked for, each by its message's serial and its `ref`
    /// (RP-5 §5.3): the post office puts them in the mailbox as new messages (RP-6 §2.5).
    ///
    /// # Errors
    /// The code the post office answered with.
    fn files(&mut self, asked: &[(u64, Vec<u8>)]) -> Result<(), ErrorCode>;
    /// The session is over (RP-5 §5.7).
    fn close(&mut self);
    /// Whether this is the caller's post office itself, or the gateway answering from what it
    /// holds because the post office cannot be reached (`WELCOME` `online`, RP-3 §5.2, §9).
    fn online(&self) -> bool {
        true
    }
    /// In a forwarding session: the placement of the forward item with this forwarding serial
    /// (RP-7 §4.3), sent with it as `MSG` key 6. An item without one is not sent.
    fn placement(&mut self, _serial: u64) -> Option<Vec<u8>> {
        None
    }
    /// In a post office link (RP-7 §4.5): the session record of the message with this serial,
    /// which goes in its `MSG` key 7; without one the message is not sent.
    fn link_proof(&mut self, _serial: u64) -> Option<Proof> {
        None
    }
    /// In a forwarding session: the post office keys and revocation lists the partner holds, which
    /// each `PROOF`'s credential is checked with (RP-7 §3.3).
    fn trust(&mut self) -> Trust {
        Trust::default()
    }
    /// In a forwarding session: the records taken whole, to store with the partner's callsign
    /// added to each path and report or forward (RP-7 §3.4), before the `RECEIPT` lists them.
    /// For each, `Ok` once it is stored, or the code that refuses it.
    ///
    /// # Errors
    /// None could be stored: every record fails with this code.
    fn take_records(
        &mut self,
        _records: &[Forwarded],
    ) -> Result<Vec<Result<(), ErrorCode>>, ErrorCode> {
        Err(ErrorCode::RefusedByPolicy)
    }

    /// `POST /radio-applications` with this body: the post office's answer (RP-5 §6.11).
    ///
    /// # Errors
    /// The post office's refusal, with its text.
    fn radio_apply(&mut self, _body: &Json) -> Result<Json, Refusal> {
        Err(ErrorCode::RefusedByPolicy.into())
    }

    /// `GET /applications/{id}`: the post office's answer (RP-5 §6.7).
    ///
    /// # Errors
    /// The post office's refusal, with its text.
    fn application(&mut self, _id: &str) -> Result<Json, Refusal> {
        Err(ErrorCode::RefusedByPolicy.into())
    }
}

/// The post office of a domain, or why there is none to reach.
pub type Upstreams = Box<dyn FnMut(&str) -> Result<Box<dyn Upstream + Send>, ErrorCode> + Send>;

/// A partner's own store for a forwarding session from the gateway with this callsign (RP-7 §2),
/// or why it does not take one from that gateway.
pub type Partners = Box<dyn FnMut(&str) -> Result<Box<dyn Upstream + Send>, ErrorCode> + Send>;

/// Whether third-party mail may be listed for a station with this callsign (RP-6 §5.1).
pub type ThirdParty = Box<dyn Fn(&str) -> bool + Send>;

/// A post office's refusal: its code and, when it gave one, its text for the user (RP-5 §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The code.
    pub code: ErrorCode,
    /// The post office's text.
    pub text: Option<String>,
}

impl From<ErrorCode> for Refusal {
    fn from(code: ErrorCode) -> Self {
        Refusal { code, text: None }
    }
}

/// How many new applications one base callsign may send through a gateway in an hour
/// (RP-3 §5.11): the next is answered `busy`.
pub const APPLICATIONS_AN_HOUR: usize = 4;

/// What a gateway that takes applications by radio brings (RP-3 §5.11): the one post office it
/// passes them to, which it also asks after them.
#[derive(Clone, Debug, Default)]
pub struct Applications {
    /// The post office's domain: an application for an account elsewhere is refused.
    pub domain: String,
    /// The post office's current public keys, as the gateway holds them (`APPLIED` key 6).
    pub keys: Vec<[u8; 32]>,
    /// Its base URL, for the client once it reaches the Internet (`APPLIED` key 7).
    pub api: Option<String>,
    /// New applications passed on in the last hour: each base callsign and when. The program
    /// keeps them between sessions from [`Note::Applied`].
    pub recent: Vec<(String, u64)>,
}

/// What a gateway brings to a session.
pub struct GatewayConfig {
    /// Its callsign, which the caller's statement must name.
    pub callsign: String,
    /// Its clock.
    pub time: u64,
    /// A random session ID (`WELCOME` key 2).
    pub session_id: [u8; 8],
    /// A random challenge, for a caller that did not sign (RP-3 §5.3).
    pub challenge: [u8; 16],
    /// What it accepts.
    pub caps: Caps,
    /// The most data bytes it puts in one `MSG`, below what the caller accepts.
    pub piece: usize,
    /// Credentials it holds from earlier visits, which a caller may name by hash (RP-3 §5.1).
    pub credentials: Vec<Vec<u8>>,
    /// Pieces of uploads broken in earlier sessions, by account and content ID, with the air
    /// form's whole length (RP-3 §7).
    pub uploads: HashMap<(String, ContentId), (Vec<u8>, u64)>,
    /// Callers its operator refuses: addresses, and callsigns, a callsign without an SSID
    /// refusing every SSID of it ([`refused_caller`]).
    pub refused: Vec<String>,
}

/// How long a copy placed ahead makes its user local at a cut-off gateway (RP-7 §4.4): 30 days.
pub const LOCAL_FOR_S: u64 = 30 * 86_400;

/// Whether `address` is a local user of a cut-off gateway at `now` (RP-7 §4.4): a copy placed
/// ahead for it arrived there in the last 30 days, `seen` giving when the last one did, by
/// address in lowercase.
#[must_use]
pub fn is_local(seen: &std::collections::BTreeMap<String, u64>, address: &str, now: u64) -> bool {
    seen.get(&address.to_lowercase())
        .is_some_and(|at| now.saturating_sub(*at) < LOCAL_FOR_S)
}

/// The local users a message handed to a cut-off gateway is kept for (RP-7 §4.4): its `to` and
/// `cc` that are local, in that order, each once, in lowercase.
#[must_use]
pub fn local_recipients(
    message: &Message,
    seen: &std::collections::BTreeMap<String, u64>,
    now: u64,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in message.recipients() {
        let r = r.to_lowercase();
        if is_local(seen, &r, now) && !out.contains(&r) {
            out.push(r);
        }
    }
    out
}

/// A list a cut-off gateway holds (RP-7 §4.4): its senders and members, from the last `list`
/// item a post office placed at it (RP-5 §5.8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldList {
    /// Addresses that may write to it.
    pub senders: Vec<String>,
    /// Addresses its mail goes to.
    pub members: Vec<String>,
}

/// RP-7 §4.4: a polled item taken into the lists a gateway holds (RP-5 §5.8): a `list` item
/// replaces what it held for the address, and one with no members drops it. Any other item
/// changes nothing; it says whether it changed anything.
pub fn hold_list(
    held: &mut std::collections::BTreeMap<String, HeldList>,
    item: &serde_json::Value,
) -> bool {
    if item.get("kind").and_then(serde_json::Value::as_str) != Some("list") {
        return false;
    }
    let Some(address) = item.get("address").and_then(serde_json::Value::as_str) else {
        return false;
    };
    let set = |k: &str| -> Vec<String> {
        item.get(k)
            .and_then(serde_json::Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(crate::address::lowercase)
                    .collect()
            })
            .unwrap_or_default()
    };
    let (senders, members) = (set("senders"), set("members"));
    let address = crate::address::lowercase(address);
    if members.is_empty() {
        held.remove(&address);
    } else {
        held.insert(address, HeldList { senders, members });
    }
    true
}

/// The local users a cut-off gateway keeps a message for (RP-7 §4.4): its own `to` and `cc` that
/// are local, then the local members of each list it holds that the message names, each user
/// once, in lowercase, the sender left out of the lists' members.
///
/// # Errors
/// `not-authorized` when the message names a list the gateway holds whose senders leave out its
/// `from`: the gateway refuses it, as the post office would (RP-5 §5.4).
pub fn local_kept(
    message: &Message,
    seen: &std::collections::BTreeMap<String, u64>,
    now: u64,
    lists: &std::collections::BTreeMap<String, HeldList>,
) -> Result<Vec<String>, crate::ErrorCode> {
    let from = message.from().unwrap_or("");
    let mut held: Vec<&HeldList> = Vec::new();
    let mut addresses: Vec<String> = Vec::new();
    for r in message.recipients() {
        let r = crate::address::lowercase(r);
        if let Some(list) = lists.get(&r).filter(|_| !addresses.contains(&r)) {
            if !list.senders.iter().any(|s| crate::address::same(s, from)) {
                return Err(crate::ErrorCode::NotAuthorized);
            }
            held.push(list);
            addresses.push(r);
        }
    }
    let mut out = local_recipients(message, seen, now);
    for list in held {
        for m in &list.members {
            if is_local(seen, m, now) && !out.contains(m) && !crate::address::same(m, from) {
                out.push(m.clone());
            }
        }
    }
    Ok(out)
}

/// The entry of `refused` that refuses a caller with this address and this callsign, if any: an
/// address matches whatever its case, and a callsign without an SSID every SSID of it
/// (`N0CALL` refuses `N0CALL-5`; `N0CALL-5` refuses that one alone).
#[must_use]
pub fn refused_caller<'a>(refused: &'a [String], address: &str, callsign: &str) -> Option<&'a str> {
    let callsign = callsign.trim().to_ascii_uppercase();
    let base = callsign.split('-').next().unwrap_or("");
    refused
        .iter()
        .find(|entry| {
            let entry = entry.trim();
            if entry.contains('@') {
                !address.is_empty() && entry.eq_ignore_ascii_case(address.trim())
            } else {
                let entry = entry.to_ascii_uppercase();
                !callsign.is_empty()
                    && (entry == callsign || (!entry.contains('-') && entry == base))
            }
        })
        .map(String::as_str)
}

/// What the gateway's engine tells the program besides RP-3's events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// A credential to keep, so the caller may send its hash next time.
    Credential(Vec<u8>),
    /// The caller was refused because the operator refuses this entry of
    /// [`GatewayConfig::refused`].
    Refused(String),
    /// Pieces of an upload to keep for at least 24 hours (RP-3 §7); none held when it completed.
    Upload {
        /// The account.
        address: String,
        /// The message.
        id: ContentId,
        /// The bytes held, from the start.
        held: Vec<u8>,
        /// The air form's whole length.
        total: u64,
    },
    /// The session at the post office failed: the caller was told so.
    PostOffice(ErrorCode),
    /// An application by radio was passed on (RP-3 §5.11): to count against
    /// [`APPLICATIONS_AN_HOUR`] in later sessions.
    Applied {
        /// The applicant's base callsign.
        operator: String,
        /// When.
        at: u64,
        /// The application's ID, as the post office gave it.
        application: String,
    },
    /// A forwarding session's `PROOF` was refused (RP-7 §3.3): its record, when it decoded that
    /// far, and the code. The caller sends it again in a later window.
    RecordRefused {
        /// The record's ID.
        id: Option<[u8; 12]>,
        /// Why.
        code: ErrorCode,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Hello,
    Credential,
    Challenged,
    Exchange,
    Over,
}

/// A message the post office listed for the caller: its serial and content ID, and whether it
/// is local (RP-7 §4.4: serial 0, sent and picked up by content ID).
#[derive(Clone, Debug)]
struct Listed {
    serial: u64,
    id: ContentId,
    local: bool,
}

/// What a forwarding session keeps (RP-7 §3.2, §3.3).
#[derive(Default)]
struct Forwarding {
    /// The caller's callsign, its credential's `operator`: the last of each record's path.
    caller: String,
    /// The messages the caller offered in `HELLO`.
    offered: Vec<ContentId>,
    /// The offers declined `already-have`: the partner holds them.
    have: Vec<ContentId>,
    /// The records whose `PROOF` passed, in order.
    taken: Vec<Checked>,
    /// The messages of records refused, with the code (when the statement decoded).
    refused: Vec<(Vec<ContentId>, ErrorCode)>,
    /// Credentials that verified in this session's `PROOF`s, found by hash after.
    credentials: Vec<Vec<u8>>,
    /// A post office link (RP-7 §4.5, `HELLO` role 2): the caller is another post office's
    /// gateway, whose messages must name a recipient at one of `domains`.
    link: bool,
    /// The domains of the post office behind this gateway, from its store's answer.
    domains: Vec<String>,
}

/// The gateway's side of one session.
pub struct Gateway {
    cfg: GatewayConfig,
    upstreams: Upstreams,
    partners: Option<Partners>,
    applications: Option<Applications>,
    /// A forwarding session (RP-7 §2): the caller is a gateway, `HELLO` role 1; or a post office
    /// link (RP-7 §4.5), role 2.
    forwarding: Option<Forwarding>,
    /// The store a post office link is answered from, by the caller's callsign (RP-7 §4.5).
    links: Option<Partners>,
    third_party: ThirdParty,
    upstream: Option<Box<dyn Upstream + Send>>,
    stream: Deframer,
    inbound: Inbound,
    state: State,
    hello: Option<Value>,
    address: String,
    caller_caps: Caps,
    listed: Vec<Listed>,
    /// The content IDs of the listed messages sent.
    sent: Vec<ContentId>,
    finished: Vec<(ContentId, Vec<u8>)>,
    receipts: Receipts,
    events: Vec<Event>,
    notes: Vec<Note>,
    queued: Vec<Vec<u8>>,
}

fn entry_of(e: &Json) -> Option<(WaitingEntry, bool)> {
    let held = e.get("held").and_then(Json::as_bool).unwrap_or(false);
    let third = e
        .get("third_party")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let mut f = 0;
    if held {
        f |= flags::HELD;
    }
    if e.get("copy").and_then(Json::as_bool) == Some(true) {
        f |= flags::COPY;
    }
    let local = e.get("local").and_then(Json::as_bool) == Some(true);
    if local {
        f |= flags::LOCAL;
    }
    if third {
        f |= flags::THIRD_PARTY;
    }
    let id = ContentId::from_text(e.get("id")?.as_str()?)?;
    Some((
        WaitingEntry {
            // a local message has no serial (RP-7 §4.4)
            serial: if local { 0 } else { e.get("serial")?.as_u64()? },
            id,
            from: e.get("from")?.as_str()?.to_owned(),
            subject: super::subject40(e.get("subject").and_then(Json::as_str).unwrap_or("")),
            size: e.get("size")?.as_u64()?,
            priority: e.get("priority").and_then(Json::as_u64).unwrap_or(0),
            flags: f,
        },
        third,
    ))
}

/// The caller's post office keys from `HELLO` keys 16 and 17, for the store to keep by
/// fingerprint (RP-3 §5.1).
fn offered_keys(hello: &Value, request: &mut Json) {
    let keys: Vec<Json> = hello
        .get(16)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_bytes)
        .map(|k| Json::String(base64url::encode(k)))
        .collect();
    request["keys"] = Json::Array(keys);
    request["keys_held"] = Json::Bool(hello.get(17) == Some(&Value::Bool(true)));
}

impl Gateway {
    /// A gateway ready for a caller's `HELLO`. `upstreams` finds a domain's post office;
    /// `third_party` says whether a callsign may be offered third-party mail (RP-6 §5.1).
    #[must_use]
    pub fn new(cfg: GatewayConfig, upstreams: Upstreams, third_party: ThirdParty) -> Gateway {
        Gateway {
            cfg,
            upstreams,
            partners: None,
            links: None,
            applications: None,
            forwarding: None,
            third_party,
            upstream: None,
            stream: Deframer::new(),
            inbound: Inbound::default(),
            state: State::Hello,
            hello: None,
            address: String::new(),
            caller_caps: Caps::from_value(None),
            listed: Vec::new(),
            sent: Vec::new(),
            finished: Vec::new(),
            receipts: Receipts::default(),
            events: Vec::new(),
            notes: Vec::new(),
            queued: Vec::new(),
        }
    }

    /// The same gateway answering forwarding sessions too (RP-7 §2): `partners` gives its own store
    /// for a caller's callsign. Without it, `HELLO` role 1 is refused `refused-by-policy`.
    #[must_use]
    pub fn with_partner(mut self, partners: Partners) -> Gateway {
        self.partners = Some(partners);
        self
    }

    /// The same gateway answering post office links too (RP-7 §4.5): `links` gives the store of
    /// its own post office's links, by the calling gateway's callsign. That store checks the
    /// caller's credential with the keys it keeps by fingerprint (RP-1 §7.6), answers `keys`,
    /// `keys_held` and `domains`, and takes the records whole as its post office's `POST
    /// /relayed` (RP-5 §5.10).
    #[must_use]
    pub fn with_office_links(mut self, links: Partners) -> Gateway {
        self.links = Some(links);
        self
    }

    /// The same gateway taking applications by radio for one post office (RP-3 §5.11). Without
    /// it, `APPLY` is refused `refused-by-policy`.
    #[must_use]
    pub fn taking_applications(mut self, applications: Applications) -> Gateway {
        self.applications = Some(applications);
        self
    }

    /// Bytes the link delivered. Returns what happened.
    pub fn receive(&mut self, bytes: &[u8]) -> Vec<Event> {
        self.stream.push(bytes);
        let max = usize::try_from(self.cfg.caps.max_pdu).unwrap_or(usize::MAX);
        while self.state != State::Over {
            match self.stream.next(max) {
                None => break,
                Some(Ok(pdu)) => self.handle(&pdu),
                Some(Err(code)) => self.fail(code),
            }
        }
        std::mem::take(&mut self.events)
    }

    /// The next transmission to write to the link, when one is due.
    pub fn transmit(&mut self) -> Option<Vec<u8>> {
        (!self.queued.is_empty()).then(|| self.queued.remove(0))
    }

    /// The account the caller's credential names, once read (RP-3 §5.1): whether the post office
    /// let the session open is what the session's events and notes say.
    #[must_use]
    pub fn account(&self) -> Option<&str> {
        (!self.address.is_empty()).then_some(self.address.as_str())
    }

    /// What to keep beyond the session: credentials seen, pieces of uploads.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    /// The caller hung up, or the link broke: uploads held in part are kept (RP-3 §7), and the
    /// session at the post office ends (RP-5 §5.7).
    pub fn link_closed(&mut self) -> Vec<Event> {
        let inbound = std::mem::take(&mut self.inbound);
        for p in inbound.held() {
            self.notes.push(Note::Upload {
                address: self.address.clone(),
                id: p.id,
                held: p.held,
                total: p.total,
            });
        }
        if let Some(mut up) = self.upstream.take() {
            up.close();
        }
        self.state = State::Over;
        self.events.push(Event::End);
        std::mem::take(&mut self.events)
    }

    /// The caller refused by its operator's choice (wishlist W24): `refused-by-policy`, saying so.
    fn refuse(&mut self, entry: &str) {
        let text = format!(
            "{}'s operator does not carry sessions for {entry}",
            self.cfg.callsign
        );
        self.queued.push(transmission(&[error_pdu_saying(
            ErrorCode::RefusedByPolicy,
            &text,
        )]));
        self.events.push(Event::Refused(ErrorCode::RefusedByPolicy));
        self.notes.push(Note::Refused(entry.to_owned()));
        self.state = State::Over;
        if let Some(mut up) = self.upstream.take() {
            up.close();
        }
    }

    /// Whether the caller is one its operator refuses, by the address and callsign it gave; if so,
    /// it is refused.
    fn refuses(&mut self, address: &str, callsign: &str) -> bool {
        match refused_caller(&self.cfg.refused, address, callsign).map(str::to_owned) {
            Some(entry) => {
                self.refuse(&entry);
                true
            }
            None => false,
        }
    }

    fn fail(&mut self, code: ErrorCode) {
        self.queued.push(transmission(&[error_pdu(code)]));
        self.events.push(Event::Refused(code));
        self.state = State::Over;
        if let Some(mut up) = self.upstream.take() {
            up.close();
        }
    }

    fn handle(&mut self, pdu: &Value) {
        match (self.state, pdu.get(0).and_then(Value::as_u64)) {
            (State::Hello, Some(kind::HELLO)) => self.hello(pdu),
            (State::Hello, Some(kind::APPLY)) => self.apply(pdu),
            (State::Credential, Some(kind::CREDENTIAL)) => self.credential_sent(pdu),
            (State::Challenged, Some(kind::AUTH)) => {
                let signature = pdu.get(1).and_then(Value::as_bytes).map(<[u8]>::to_vec);
                self.open(signature.as_deref(), Some(self.cfg.challenge));
            }
            (State::Exchange, Some(kind::MSG)) => self.msg(pdu),
            (State::Exchange, Some(kind::PROOF)) if self.forwarding.is_some() => self.proof(pdu),
            (State::Exchange, Some(kind::RECEIPT)) => self.picked(pdu),
            (State::Exchange, Some(kind::REQUEST)) => {
                let asked: Vec<u64> = pdu
                    .get(1)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_u64)
                    .collect();
                let files: Vec<(u64, Vec<u8>)> = pdu
                    .get(2)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|f| match f.as_array()? {
                        [serial, r] => Some((serial.as_u64()?, r.as_bytes()?.to_vec())),
                        _ => None,
                    })
                    .collect();
                // RP-3 §5.6 key 4: local messages, by content ID (RP-7 §4.4)
                let ids = listed_ids(pdu.get(4));
                self.answer(&asked, &ids, &files, true);
            }
            (State::Exchange, Some(kind::DONE)) => self.answer(&[], &[], &[], false),
            (_, Some(kind::ERROR)) => {
                let code = pdu
                    .get(1)
                    .and_then(Value::as_u64)
                    .and_then(ErrorCode::from_code);
                let text = pdu.get(2).and_then(Value::as_text).map(str::to_owned);
                self.events.push(Event::Error {
                    code: code.unwrap_or(ErrorCode::Internal),
                    text,
                });
            }
            _ => self.fail(ErrorCode::Malformed),
        }
    }

    /// RP-3 §5.11: an application by radio, or a question after one, answered with `APPLIED`
    /// or `ERROR`, after which the caller hangs up.
    fn apply(&mut self, pdu: &Value) {
        let speaks = pdu
            .get(1)
            .and_then(Value::as_array)
            .is_some_and(|v| match v {
                [lo, hi] => lo.as_u64() <= Some(VERSION) && Some(VERSION) <= hi.as_u64(),
                _ => false,
            });
        if !speaks {
            return self.fail(ErrorCode::UnsupportedVersion);
        }
        let Some(body) = apply_body(pdu) else {
            return self.fail(ErrorCode::Malformed);
        };
        let said = |k| pdu.get(k).and_then(Value::as_text).unwrap_or("").to_owned();
        if self.refuses(&said(4), &said(3)) {
            return;
        }
        let Some(taking) = self.applications.clone() else {
            return self.refuse_saying(
                ErrorCode::RefusedByPolicy,
                &format!("{} does not take applications by radio", self.cfg.callsign),
            );
        };
        let asked = match &body {
            ApplyBody::After(id) => Some(id.clone()),
            ApplyBody::New(_) => None,
        };
        if let ApplyBody::New(request) = &body {
            let address = request["address"].as_str().unwrap_or("");
            let domain = address
                .rsplit_once('@')
                .map(|(_, d)| d.to_ascii_lowercase());
            if domain.as_deref() != Some(taking.domain.as_str()) {
                return self.refuse_saying(
                    ErrorCode::RefusedByPolicy,
                    &format!(
                        "{} passes on applications for {} only",
                        self.cfg.callsign, taking.domain
                    ),
                );
            }
            let operator = request["operator"].as_str().unwrap_or("");
            let lately = taking
                .recent
                .iter()
                .filter(|(o, at)| o == operator && self.cfg.time.saturating_sub(*at) < 3600)
                .count();
            if lately >= APPLICATIONS_AN_HOUR {
                return self.fail(ErrorCode::Busy);
            }
        }
        let answer = (self.upstreams)(&taking.domain)
            .map_err(Refusal::from)
            .and_then(|mut up| {
                let a = match (&body, &asked) {
                    (ApplyBody::New(request), _) => up.radio_apply(request),
                    (_, Some(id)) => up.application(id),
                    _ => Err(ErrorCode::Malformed.into()),
                };
                up.close();
                a
            });
        match answer {
            Ok(a) => {
                let Some(applied) = applied_pdu(&a, &taking, self.cfg.time) else {
                    return self.fail(ErrorCode::Internal);
                };
                if let ApplyBody::New(request) = &body {
                    self.notes.push(Note::Applied {
                        operator: request["operator"].as_str().unwrap_or("").to_owned(),
                        at: self.cfg.time,
                        application: a["application"].as_str().unwrap_or("").to_owned(),
                    });
                }
                self.queued.push(transmission(&[applied]));
                self.state = State::Over;
            }
            Err(Refusal { code, text }) => {
                self.notes.push(Note::PostOffice(code));
                match text {
                    Some(text) => self.refuse_saying(code, &text),
                    None => self.fail(code),
                }
            }
        }
    }

    /// Ends the session with `ERROR` carrying a text for the caller's user.
    fn refuse_saying(&mut self, code: ErrorCode, text: &str) {
        self.queued
            .push(transmission(&[error_pdu_saying(code, text)]));
        self.events.push(Event::Refused(code));
        self.state = State::Over;
        if let Some(mut up) = self.upstream.take() {
            up.close();
        }
    }

    fn hello(&mut self, pdu: &Value) {
        let speaks = pdu
            .get(1)
            .and_then(Value::as_array)
            .is_some_and(|v| match v {
                [lo, hi] => lo.as_u64() <= Some(VERSION) && Some(VERSION) <= hi.as_u64(),
                _ => false,
            });
        if !speaks {
            return self.fail(ErrorCode::UnsupportedVersion);
        }
        match pdu.get(2).and_then(Value::as_u64) {
            Some(0) => {}
            // a forwarding session (RP-7 §2), answered by a gateway with partners
            Some(1) if self.partners.is_some() => self.forwarding = Some(Forwarding::default()),
            // a post office link (RP-7 §4.5), answered by a gateway with links
            Some(2) if self.links.is_some() => {
                self.forwarding = Some(Forwarding {
                    link: true,
                    ..Forwarding::default()
                });
            }
            _ => return self.fail(ErrorCode::RefusedByPolicy),
        }
        // the operator's refusals, by what the statement says (RP-3 §5.1 keys 3 and 4)
        let said = |k| pdu.get(k).and_then(Value::as_text).unwrap_or("").to_owned();
        if self.refuses(&said(3), &said(4)) {
            return;
        }
        self.caller_caps = Caps::from_value(pdu.get(12));
        let mut hello = pdu.clone();
        if hello.get(13).is_none() {
            let hash = hello.get(14).and_then(Value::as_bytes).map(<[u8]>::to_vec);
            let held = self
                .cfg
                .credentials
                .iter()
                .find(|c| hash.as_deref() == Some(credential::hash(c).as_slice()))
                .cloned();
            let Some(cred) = held else {
                // It does not hold the credential the caller named: ask for it (RP-3 §5.8).
                self.hello = Some(hello);
                self.state = State::Credential;
                self.queued
                    .push(transmission(&[self.welcome_waiting(2, None)]));
                return;
            };
            hello = with_credential(&hello, cred);
        }
        self.hello = Some(hello);
        let signature = pdu.get(15).and_then(Value::as_bytes).map(<[u8]>::to_vec);
        if signature.is_none() {
            return self.challenge();
        }
        self.open(signature.as_deref(), None);
    }

    fn credential_sent(&mut self, pdu: &Value) {
        let (Some(hello), Some(cred)) = (
            self.hello.take(),
            pdu.get(1).and_then(Value::as_bytes).map(<[u8]>::to_vec),
        ) else {
            return self.fail(ErrorCode::Malformed);
        };
        let hello = with_credential(&hello, cred);
        let signature = hello.get(15).and_then(Value::as_bytes).map(<[u8]>::to_vec);
        self.hello = Some(hello);
        if signature.is_none() {
            return self.challenge();
        }
        self.open(signature.as_deref(), None);
    }

    /// RP-5 §5.2's request to open the session, with a link's offered keys (RP-3 §5.1).
    fn open_request(
        &self,
        hello: &Value,
        stmt: &Statement,
        signature: Option<&[u8]>,
        cred: &[u8],
        link: bool,
    ) -> Json {
        let partials: Vec<Json> = listed_pairs(hello.get(11))
            .iter()
            .map(|(id, offset)| json!({"id": id.text(), "offset": offset}))
            .collect();
        let mut request = json!({
            "statement": base64url::encode(&stmt.encode()),
            "signature": base64url::encode(signature.unwrap_or_default()),
            "credential": base64url::encode(cred),
            "started": self.cfg.time,
            "gateway_session": crate::cbor::hex(&self.cfg.session_id),
            "cursor": hello.get(9).and_then(Value::as_u64).unwrap_or(0),
        });
        if !partials.is_empty() {
            request["partials"] = Json::Array(partials);
        }
        if self.caller_caps.renew {
            request["renew"] = Json::Bool(true);
        }
        if link {
            offered_keys(hello, &mut request);
        }
        request
    }

    /// RP-5 §5.2: the session opened at the user's post office, which checks the credential and
    /// the statement; then `WELCOME` with what it said.
    fn open(&mut self, signature: Option<&[u8]>, challenge: Option<[u8; 16]>) {
        let Some(hello) = self.hello.clone() else {
            return self.fail(ErrorCode::Malformed);
        };
        let Some(cred) = hello.get(13).and_then(Value::as_bytes).map(<[u8]>::to_vec) else {
            return self.fail(ErrorCode::CredentialRequired);
        };
        let Some(body) = Credential::decode(&cred).map(|c| c.body) else {
            return self.fail(ErrorCode::CredentialInvalid);
        };
        // and by what the credential says, which the post office holds the statement to
        if self.refuses(&body.address, &body.operator) {
            return;
        }
        // kept in lowercase (RP-0 §6.2): it is what the gateway's store and the post office key by
        self.address = address::lowercase(&body.address);
        let text = |k| {
            hello
                .get(k)
                .and_then(Value::as_text)
                .unwrap_or("")
                .to_owned()
        };
        let offers: Vec<ContentId> = hello
            .get(8)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|o| ContentId::from_slice(o.as_array()?.first()?.as_bytes()?))
            .collect();
        let form = if let Some(c) = challenge {
            Form::Challenge(c)
        } else {
            let nonce = hello
                .get(7)
                .and_then(Value::as_bytes)
                .and_then(|n| <[u8; 8]>::try_from(n).ok());
            let time = hello.get(6).and_then(Value::as_u64);
            let (Some(nonce), Some(time)) = (nonce, time) else {
                return self.fail(ErrorCode::Malformed);
            };
            Form::Time { time, nonce }
        };
        // RP-1 §6.3 step 5: a clock more than 600 s off is answered with a challenge (RP-3 §5.2)
        if let Form::Time { time, .. } = form
            && time.abs_diff(self.cfg.time) > TIME_WINDOW_S
        {
            return self.challenge();
        }
        let stmt = Statement {
            address: text(3),
            operator: text(4),
            gateway: text(5),
            messages: offers.clone(),
            form,
        };
        let link = self.forwarding.as_ref().is_some_and(|f| f.link);
        let request = self.open_request(&hello, &stmt, signature, &cred, link);
        let domain = body.domain();
        // a forwarding session is answered from the partner's own store (RP-7 §2)
        let partners = if link {
            self.links.as_mut()
        } else {
            self.partners.as_mut()
        };
        let found = match (self.forwarding.as_mut(), partners) {
            (Some(f), Some(partners)) => {
                f.caller.clone_from(&body.operator);
                f.offered.clone_from(&offers);
                partners(&body.operator)
            }
            _ => (self.upstreams)(&domain),
        };
        let answer = found.and_then(|mut up| {
            let a = up.open(&request)?;
            self.upstream = Some(up);
            Ok(a)
        });
        match answer {
            Ok(a) => {
                self.notes.push(Note::Credential(cred));
                self.welcome_ready(&hello, &a);
            }
            // the post office's replay cache saw the nonce, or its clock disagrees: a challenge
            Err(ErrorCode::TimeSkew) if challenge.is_none() => self.challenge(),
            Err(code) => {
                self.notes.push(Note::PostOffice(code));
                self.fail(code);
            }
        }
    }

    /// `WELCOME` `sign`: the caller signs the gateway's challenge (RP-3 §5.2, §5.3).
    fn challenge(&mut self) {
        self.state = State::Challenged;
        self.queued.push(transmission(&[
            self.welcome_waiting(1, Some(self.cfg.challenge))
        ]));
    }

    /// A `WELCOME` that is not `ready`: `sign` (1) or `credential` (2).
    fn welcome_waiting(&self, status: u64, challenge: Option<[u8; 16]>) -> Value {
        let mut entries = vec![
            (0, Value::Uint(kind::WELCOME)),
            (1, Value::Uint(VERSION)),
            (2, Value::bytes(&self.cfg.session_id)),
            (3, Value::Uint(status)),
            (10, Value::Uint(self.cfg.time)),
            (11, Value::Bool(true)),
            (12, Value::Bool(false)),
        ];
        if let Some(c) = challenge {
            entries.push((4, Value::bytes(&c)));
        }
        Value::int_map(entries)
    }

    /// The waiting entries the post office (or the gateway's own store) gave that this caller may
    /// be handed, kept as listed; and how many third-party ones were held back (RP-6 §5.1).
    fn list(&mut self, hello: &Value, answer: &Json) -> (Vec<WaitingEntry>, usize) {
        let operator = hello
            .get(4)
            .and_then(Value::as_text)
            .unwrap_or("")
            .to_owned();
        let may_list_third_party = (self.third_party)(&operator);
        let mut held_back = 0;
        let mut entries = Vec::new();
        for e in answer
            .get("waiting")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            let Some((entry, third)) = entry_of(e) else {
                continue;
            };
            if third && !may_list_third_party {
                held_back += 1;
                continue; // RP-6 §5.1: not listed for this station
            }
            self.listed.push(Listed {
                serial: entry.serial,
                id: entry.id,
                local: entry.flags & flags::LOCAL != 0,
            });
            entries.push(entry);
        }
        (entries, held_back)
    }

    fn welcome_ready(&mut self, hello: &Value, answer: &Json) {
        let online = self.upstream.as_ref().is_none_or(|u| u.online());
        let (entries, held_back) = self.list(hello, answer);
        // An upload broken in an earlier session resumes from what this gateway holds (RP-3 §7).
        let accept: Vec<Value> = answer
            .get("accept")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| {
                let id = ContentId::from_text(a.get("id")?.as_str()?)?;
                let (held, total) = self
                    .cfg
                    .uploads
                    .get(&(self.address.clone(), id))
                    .cloned()
                    .unwrap_or_default();
                if !held.is_empty() {
                    self.inbound.resume_one(id, held.clone(), total);
                }
                Some(Value::Array(vec![
                    Value::bytes(id.as_bytes()),
                    Value::Uint(held.len() as u64),
                ]))
            })
            .collect();
        let decline: Vec<Value> = answer
            .get("decline")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(|d| {
                let id = ContentId::from_text(d.get("id")?.as_str()?)?;
                let code = d.get("code")?.as_u64()?;
                if code == u64::from(ErrorCode::AlreadyHave.code())
                    && let Some(f) = self.forwarding.as_mut()
                {
                    f.have.push(id);
                }
                Some(Value::Array(vec![
                    Value::bytes(id.as_bytes()),
                    Value::Uint(code),
                ]))
            })
            .collect();
        let more = answer.get("more").and_then(Json::as_u64).unwrap_or(0);
        let welcome = Value::int_map(vec![
            (0, Value::Uint(kind::WELCOME)),
            (1, Value::Uint(VERSION)),
            (2, Value::bytes(&self.cfg.session_id)),
            (3, Value::Uint(0)),
            (5, Value::Array(accept)),
            (6, Value::Array(decline)),
            (
                7,
                Value::Array(entries.iter().map(WaitingEntry::to_value).collect()),
            ),
            (8, Value::Uint(more)),
            (9, self.cfg.caps.to_value()),
            (10, Value::Uint(self.cfg.time)),
            (11, Value::Bool(online)),
            (12, Value::Bool(true)),
        ]);
        let welcome = match self.forwarding.as_mut() {
            Some(f) if f.link => {
                f.domains = answer
                    .get("domains")
                    .and_then(Json::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect();
                link_keys(&welcome, answer)
            }
            _ => welcome,
        };
        let mut pdus = vec![welcome];
        if let Some(renewed) = answer
            .get("credential")
            .and_then(Json::as_str)
            .and_then(base64url::decode)
        {
            pdus.push(Value::int_map(vec![
                (0, Value::Uint(kind::CREDENTIAL)),
                (1, Value::bytes(&renewed)),
            ]));
        }
        pdus.extend(self.notices(answer, held_back));
        // Unasked: what fits the caller's `auto`, and the rest of what it holds in part (§5.2).
        let auto = hello.get(10).and_then(Value::as_u64).unwrap_or(0);
        let partials = listed_pairs(hello.get(11));
        for e in &entries {
            let resume = partials.iter().find(|(id, _)| *id == e.id).map(|(_, o)| *o);
            if e.size <= auto || resume.is_some() {
                pdus.extend(self.message_pdus(&e.id, resume.unwrap_or(0)));
            }
        }
        pdus.push(done());
        self.queued.push(transmission(&pdus));
        self.state = State::Exchange;
    }

    /// Why the gateway answers from what it holds (RP-3 §9), and the third-party mail it held back
    /// (RP-6 §5.1), as `NOTICE`s: said before the mail, so the caller reads them first.
    fn notices(&mut self, answer: &Json, held_back: usize) -> Vec<Value> {
        let mut texts: Vec<String> = answer
            .get("notice")
            .and_then(Json::as_str)
            .map(str::to_owned)
            .into_iter()
            .collect();
        if held_back > 0 {
            texts.push(third_party_notice(held_back));
        }
        texts
            .into_iter()
            .map(|text| {
                self.events.push(Event::Notice(text.clone()));
                Value::int_map(vec![(0, Value::Uint(kind::NOTICE)), (1, Value::Text(text))])
            })
            .collect()
    }

    /// A listed message's `MSG` pieces from `offset`, fetched from the post office, or, for a
    /// local message, from the gateway's own store and sent without a serial (RP-7 §4.4).
    fn message_pdus(&mut self, id: &ContentId, offset: u64) -> Vec<Value> {
        let Some(listed) = self.listed.iter().find(|l| l.id == *id).cloned() else {
            return Vec::new();
        };
        let Some(up) = self.upstream.as_mut() else {
            return Vec::new();
        };
        let fetched = if listed.local {
            up.fetch_local(id)
        } else {
            up.fetch(listed.serial)
        };
        let Ok(air) = fetched else {
            return Vec::new();
        };
        let Ok(message) = Message::from_air(&air) else {
            return Vec::new();
        };
        // a forward item goes with its placement, or not at all (RP-7 §4.3); a message in a
        // post office link with its session record (RP-7 §4.5)
        let extra = match &self.forwarding {
            Some(f) if f.link => {
                let Some(record) = up.link_proof(listed.serial) else {
                    return Vec::new();
                };
                Some((7, forwarding::link_proof_value(&record)))
            }
            Some(_) => {
                let Some(p) = up.placement(listed.serial) else {
                    return Vec::new();
                };
                Some((6, Value::Bytes(p)))
            }
            None => None,
        };
        // the post office's air form, as it made it once (RP-5 §5.3)
        let out = Outgoing { message, air };
        self.sent.push(*id);
        let piece = piece_for(self.caller_caps.max_pdu, self.cfg.piece);
        let pdus = msg_pdus(
            &out,
            offset,
            piece,
            (!listed.local).then_some(listed.serial),
        );
        match extra {
            Some((key, value)) => pdus
                .into_iter()
                .map(|m| with_key(&m, key, value.clone()))
                .collect(),
            None => pdus,
        }
    }

    /// A forwarding session's `PROOF` (RP-7 §3.3): its record taken, or refused with its code.
    fn proof(&mut self, pdu: &Value) {
        let trust = self
            .upstream
            .as_mut()
            .map_or_else(Trust::default, |up| up.trust());
        let Some(f) = self.forwarding.as_mut() else {
            return;
        };
        let held: Vec<Vec<u8>> = self
            .cfg
            .credentials
            .iter()
            .chain(&f.credentials)
            .cloned()
            .collect();
        let checked = if f.link {
            forwarding::check_link_proof(pdu, &f.caller, &self.cfg.callsign, &trust, false)
        } else {
            forwarding::check_proof(pdu, &f.caller, &self.cfg.callsign, &held, &trust)
        };
        match checked {
            Ok(checked) => {
                // kept, so that a later PROOF may send its hash (RP-7 §3.2)
                if !held.contains(&checked.credential) {
                    f.credentials.push(checked.credential.clone());
                    self.notes
                        .push(Note::Credential(checked.credential.clone()));
                }
                f.taken.push(checked);
            }
            Err(code) => {
                let proof = Proof::from_value(pdu).ok();
                let messages = proof
                    .as_ref()
                    .and_then(|p| Statement::decode(&p.statement))
                    .map(|s| s.messages)
                    .unwrap_or_default();
                f.refused.push((messages, code));
                self.notes.push(Note::RecordRefused {
                    id: proof.map(|p| p.id()),
                    code,
                });
            }
        }
    }

    /// RP-7 §3.3: a forwarded message belongs to a record taken, and is from that record's
    /// address; otherwise it fails with the refused record's code, or `not-authorized`.
    fn forwarded_from(&self, message: &Message) -> Result<(), ErrorCode> {
        let Some(f) = &self.forwarding else {
            return Ok(());
        };
        let id = message.content_id();
        let from = message.from().unwrap_or_default();
        if let Some(r) = f.taken.iter().find(|r| {
            r.statement.messages.contains(&id) && address::same(&r.statement.address, from)
        }) {
            // a post office link carries mail for this post office's users only (RP-7 §4.5)
            return if f.link {
                forwarding::check_link_message(message, &r.statement, &f.domains)
            } else {
                Ok(())
            };
        }
        Err(f
            .refused
            .iter()
            .find(|(messages, _)| messages.contains(&id))
            .map_or(ErrorCode::NotAuthorized, |(_, code)| *code))
    }

    /// The caller's turn is over in a forwarding session: each record taken whose messages all
    /// came (those it offered and the partner did not already hold) is stored, then listed in
    /// `records` with its messages `complete` (RP-7 §3.3, §3.4). A record one of whose messages
    /// failed is not taken, and the rest of its messages are listed failed with that code: the
    /// caller offers them again in a later window.
    fn take_forwarded(&mut self, finished: &[(ContentId, Vec<u8>)]) {
        let Some(f) = self.forwarding.as_mut() else {
            return;
        };
        let mut whole = Vec::new();
        for record in std::mem::take(&mut f.taken) {
            let messages: Vec<(ContentId, Vec<u8>)> = finished
                .iter()
                .filter(|(id, _)| record.statement.messages.contains(id))
                .cloned()
                .collect();
            let missing = record
                .statement
                .messages
                .iter()
                .find(|m| {
                    f.offered.contains(m)
                        && !f.have.contains(m)
                        && !messages.iter().any(|(id, _)| id == *m)
                })
                .copied();
            let Some(missing) = missing else {
                whole.push(Forwarded { record, messages });
                continue;
            };
            let code = self
                .receipts
                .failed
                .iter()
                .find(|(id, _)| *id == missing)
                .map_or(ErrorCode::Malformed, |(_, code)| *code);
            for (id, _) in &messages {
                self.receipts.failed.push((*id, code));
                self.events.push(Event::Failed { id: *id, code });
            }
        }
        if whole.is_empty() {
            return;
        }
        let results = match self.upstream.as_mut() {
            Some(up) => up.take_records(&whole),
            None => Err(ErrorCode::Internal),
        };
        for (i, f) in whole.iter().enumerate() {
            let result = match &results {
                Ok(r) => r.get(i).copied().unwrap_or(Err(ErrorCode::Internal)),
                Err(code) => Err(*code),
            };
            match result {
                Ok(()) => {
                    self.receipts.records.push(f.record.proof.id());
                    for (id, air) in &f.messages {
                        self.receipts.complete.push(*id);
                        if let Ok(message) = Message::from_air(air) {
                            self.events.push(Event::Received {
                                serial: None,
                                message,
                                air: air.clone(),
                            });
                        }
                    }
                }
                Err(code) => {
                    for (id, _) in &f.messages {
                        self.receipts.failed.push((*id, code));
                        self.events.push(Event::Failed { id: *id, code });
                    }
                }
            }
        }
    }

    fn msg(&mut self, pdu: &Value) {
        match self.inbound.take(pdu) {
            Some(Ok((_, message, air))) => {
                let id = message.content_id();
                self.notes.push(Note::Upload {
                    address: self.address.clone(),
                    id,
                    held: Vec::new(),
                    total: 0,
                });
                if let Err(code) = self.forwarded_from(&message) {
                    self.receipts.failed.push((id, code));
                    self.events.push(Event::Failed { id, code });
                    return;
                }
                self.finished.push((id, air));
            }
            Some(Err((id, code))) => {
                self.receipts.failed.push((id, code));
                self.events.push(Event::Failed { id, code });
            }
            None => {}
        }
    }

    /// The caller's `RECEIPT`: what it picked up, reported to the post office (RP-5 §5.5); local
    /// messages kept as local pickups (RP-7 §4.4).
    fn picked(&mut self, pdu: &Value) {
        let complete = listed_ids(pdu.get(1));
        let picked: Vec<Listed> = complete
            .iter()
            .filter_map(|id| self.listed.iter().find(|l| l.id == *id))
            .cloned()
            .collect();
        let serials: Vec<u64> = picked
            .iter()
            .filter(|l| !l.local)
            .map(|l| l.serial)
            .collect();
        let local: Vec<ContentId> = picked.iter().filter(|l| l.local).map(|l| l.id).collect();
        for id in complete {
            self.events.push(Event::Delivered(id));
        }
        if let Some(up) = self.upstream.as_mut() {
            if !serials.is_empty() {
                let _ = up.picked_up(&serials);
            }
            if !local.is_empty() {
                let _ = up.picked_up_local(&local);
            }
        }
    }

    /// The caller's turn ended with `DONE` or `REQUEST`: its mail handed in and receipted, then
    /// what it asked for, a `NOTICE` saying how its held attachments were asked for, and `DONE`.
    fn answer(
        &mut self,
        asked: &[u64],
        asked_ids: &[ContentId],
        files: &[(u64, Vec<u8>)],
        requested: bool,
    ) {
        let finished = std::mem::take(&mut self.finished);
        if self.forwarding.is_some() {
            self.take_forwarded(&finished);
        } else if !finished.is_empty() {
            let results = match self.upstream.as_mut() {
                Some(up) => up.hand_in(&finished),
                None => Err(ErrorCode::PostOfficeUnreachable),
            };
            for (i, (id, air)) in finished.iter().enumerate() {
                let result = match &results {
                    Ok(r) => r.get(i).copied().unwrap_or(Err(ErrorCode::Internal)),
                    Err(code) => Err(*code),
                };
                match result {
                    Ok(()) => {
                        self.receipts.complete.push(*id);
                        if let Ok(message) = Message::from_air(air) {
                            self.events.push(Event::Received {
                                serial: None,
                                message,
                                air: air.clone(),
                            });
                        }
                    }
                    Err(code) => {
                        self.receipts.failed.push((*id, code));
                        self.events.push(Event::Failed { id: *id, code });
                    }
                }
            }
        }
        let mut pdus: Vec<Value> = self.receipts.take_pdu().into_iter().collect();
        if requested {
            // by serial what the post office listed, and by content ID what is local (§5.6)
            let wanted: Vec<ContentId> = self
                .listed
                .iter()
                .filter(|l| {
                    if l.local {
                        asked_ids.contains(&l.id)
                    } else {
                        asked.contains(&l.serial)
                    }
                })
                .map(|l| l.id)
                .filter(|id| !self.sent.contains(id))
                .collect();
            for id in wanted {
                pdus.extend(self.message_pdus(&id, 0));
            }
            if !files.is_empty() {
                let result = match self.upstream.as_mut() {
                    Some(up) => up.files(files),
                    None => Err(ErrorCode::PostOfficeUnreachable),
                };
                let text = files_notice(result);
                self.events.push(Event::Notice(text.clone()));
                pdus.push(Value::int_map(vec![
                    (0, Value::Uint(kind::NOTICE)),
                    (1, Value::Text(text)),
                ]));
            }
            pdus.push(done());
        }
        if !pdus.is_empty() {
            self.queued.push(transmission(&pdus));
        }
    }
}

/// What a `NOTICE` tells a station abroad of the third-party mail held back for it (RP-6 §5.1).
#[must_use]
pub fn third_party_notice(held: usize) -> String {
    let what = if held == 1 {
        "1 message waits".to_owned()
    } else {
        format!("{held} messages wait")
    };
    format!(
        "{what} for you from senders not shown to be licensed. Third-party rules keep this \
         gateway from handing them to a station in your country: they stay at your post office."
    )
}

/// What a `NOTICE` tells the user of held attachments asked for (RP-3 §5.6).
#[must_use]
pub fn files_notice(result: Result<(), ErrorCode>) -> String {
    match result {
        Ok(()) => "Your attachments are in a new message, waiting for your next call.".into(),
        Err(ErrorCode::TooLarge) => {
            "An attachment you asked for is too large to send by radio: nothing was sent.".into()
        }
        Err(ErrorCode::UnknownMessage) => {
            "The attachments you asked for are not held for a message of this call.".into()
        }
        Err(ErrorCode::PostOfficeUnreachable) => {
            "Your post office cannot be reached now: ask for the attachments on a later call."
                .into()
        }
        Err(code) => format!("Your attachments could not be asked for ({code})."),
    }
}

/// A map PDU with one more key.
fn with_key(pdu: &Value, key: i64, value: Value) -> Value {
    let mut entries = pdu.as_map().map(<[_]>::to_vec).unwrap_or_default();
    entries.push((Value::int(key), value));
    Value::Map(entries)
}

/// A post office link's `WELCOME` with the keys of this gateway's post office (RP-3 §5.2 keys 16
/// and 17), as its store answered them.
fn link_keys(welcome: &Value, answer: &Json) -> Value {
    let keys: Vec<Value> = answer
        .get("keys")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|k| base64url::decode(k.as_str()?))
        .map(Value::Bytes)
        .collect();
    let held = answer.get("keys_held").and_then(Json::as_bool) == Some(true);
    with_key(
        &with_key(welcome, 16, Value::Array(keys)),
        17,
        Value::Bool(held),
    )
}

/// `HELLO` with the full credential in place of its hash.
fn with_credential(hello: &Value, credential: Vec<u8>) -> Value {
    let mut entries = hello.as_map().map(<[_]>::to_vec).unwrap_or_default();
    entries.retain(|(k, _)| *k != Value::Uint(14) && *k != Value::Uint(13));
    entries.push((Value::Uint(13), Value::Bytes(credential)));
    Value::Map(entries)
}

/// What an `APPLY` asks (RP-3 §5.11): a new application, as RP-5 §6.11's body, or the ID of
/// one to ask after, as RP-5 §6.7's `ap_` text.
enum ApplyBody {
    New(Json),
    After(String),
}

/// RP-3 §5.11's two forms of `APPLY`, or `None` for any other.
fn apply_body(pdu: &Value) -> Option<ApplyBody> {
    let text = |k| pdu.get(k).and_then(Value::as_text);
    let bytes = |k, n: usize| {
        pdu.get(k)
            .and_then(Value::as_bytes)
            .filter(|b| b.len() == n)
    };
    let call = text(3)?;
    text(2)?;
    let new_keys = [4, 5, 6, 7, 8, 9].iter().any(|k| pdu.get(*k).is_some());
    if let Some(id) = pdu.get(10) {
        let id = id.as_bytes().filter(|b| b.len() == 16)?;
        return (!new_keys).then(|| ApplyBody::After(format!("ap_{}", base64url::encode(id))));
    }
    let mut body = json!({
        "as": call,
        "address": text(4)?,
        "operator": text(5)?,
        "device": base64url::encode(bytes(7, 32)?),
        "signature": base64url::encode(bytes(8, 64)?),
    });
    if let Some(name) = pdu.get(6) {
        body["name"] = json!(name.as_text()?);
    }
    if let Some(tag) = pdu.get(9) {
        body["tag"] = json!(base64url::encode(tag.as_bytes().filter(|b| b.len() == 16)?));
    }
    Some(ApplyBody::New(body))
}

/// RP-3 §5.12: `APPLIED` from the post office's answer (RP-5 §6.7, §6.11).
fn applied_pdu(answer: &Json, taking: &Applications, time: u64) -> Option<Value> {
    let status = match answer.get("status")?.as_str()? {
        "pending" => 0,
        "approved" => 1,
        "declined" => 2,
        "postcard" => 3,
        _ => return None,
    };
    let id = answer.get("application")?.as_str()?.strip_prefix("ap_")?;
    let id = base64url::decode(id).filter(|b| b.len() == 16)?;
    let mut entries = vec![
        (0, Value::Uint(kind::APPLIED)),
        (1, Value::Uint(status)),
        (2, Value::Bytes(id)),
        (
            6,
            Value::Array(taking.keys.iter().map(|k| Value::bytes(k)).collect()),
        ),
        (8, Value::Uint(time)),
    ];
    if let Some(expires) = answer.get("expires").and_then(Json::as_u64) {
        entries.push((3, Value::Uint(expires)));
    }
    if let Some(c) = answer.get("credential").and_then(Json::as_str) {
        entries.push((4, Value::Bytes(base64url::decode(c)?)));
    }
    if let Some(t) = answer.get("text").and_then(Json::as_str) {
        entries.push((5, Value::text(t)));
    }
    if let Some(api) = &taking.api {
        entries.push((7, Value::text(api)));
    }
    Some(Value::int_map(entries))
}
