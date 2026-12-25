// SPDX-License-Identifier: MIT OR Apache-2.0
//! RP-3, the caller's side: a client calling a gateway, or another client (§10); or a cut-off
//! gateway calling a partner in a forwarding session (RP-7 §2), with [`Client::forwarding`].

use std::collections::BTreeSet;

use ed25519_dalek::SigningKey;

use super::{
    Caps, Event, Inbound, Outgoing, Partial, Progress, Proof, Proofs, Receipts, VERSION,
    WaitingEntry, done, error_pdu, error_pdu_saying, listed_ids, listed_pairs, msg_pdus, piece_for,
    take_counted, transmission,
};
use crate::address;
use crate::cbor::Value;
use crate::credential::{self, Body, Credential, Trust, flags};
use crate::crypto::ContentId;
use crate::error::ErrorCode;
use crate::forwarding;
use crate::pdu::{Deframer, kind};
use crate::statement::{self, Form, Freshness, Statement};

/// The `ERROR` text a caller sends a gateway that answered its call for station-to-station mail
/// (RP-3 §10): the gateway's operator reads why the client left.
pub const NOT_A_STATION: &str =
    "called for station-to-station mail, and a gateway answered: the client hung up";

/// What a client brings to a session.
pub struct ClientConfig {
    /// Its credential (RP-1 §4).
    pub credential: Vec<u8>,
    /// Its device key.
    pub device: SigningKey,
    /// The callsign of the station it calls.
    pub called: String,
    /// Its clock.
    pub time: u64,
    /// A random nonce, new for this session.
    pub nonce: [u8; 8],
    /// Its messages to send, in the order to send them (RP-3 §6.1).
    pub outbox: Vec<Outgoing>,
    /// The highest mailbox serial it has picked up (RP-3 §6.2).
    pub cursor: u64,
    /// Waiting messages up to this many bytes come unasked; 0 lists only.
    pub auto: u64,
    /// Messages an earlier session left part-received (RP-3 §7).
    pub partials: Vec<Partial>,
    /// What it accepts.
    pub caps: Caps,
    /// Whether the station called holds its credential already, so the hash will do (RP-3 §5.1).
    pub credential_cached: bool,
    /// The most data bytes it puts in one `MSG`, below what the other station accepts.
    pub piece: usize,
    /// Calling another client directly (RP-3 §10): the keys to check that station's proof with.
    pub station: Option<Trust>,
}

/// What a cut-off gateway brings to a forwarding session besides a client's (RP-7 §2): its own
/// gateway credential and device key go in [`ClientConfig`], and its outbox holds the messages of
/// the records it forwards.
#[derive(Clone, Debug, Default)]
pub struct Forwarding {
    /// The session records it forwards (RP-7 §3.2), in the order to send them: those the partner
    /// has not listed in `records`, each with its credential, or with its hash when the partner
    /// took an earlier record with that credential. Within the transmission the engine sends a
    /// credential whole once and its hash after.
    pub records: Vec<forwarding::Proof>,
    /// The post office keys it checks forward items' placements with (RP-7 §4.3).
    pub trust: Trust,
}

/// What a gateway brings to a post office link besides a forwarding session's (RP-7 §4.5): the
/// partner's post office, the keys it is known by, its own post office's keys to offer, and where
/// the partner's messages go.
pub struct OfficeLink {
    /// The partner's post office domain, under which kept keys are held.
    pub partner_domain: String,
    /// The fingerprints of the partner's post office keys its operator typed (RP-1 §7.6).
    pub typed: Vec<String>,
    /// Its own post office's keys, sent in `HELLO` key 16 until the partner holds them.
    pub offer: Vec<[u8; 32]>,
    /// It holds the partner's post office keys (`HELLO` key 17).
    pub keys_held: bool,
    /// Its own post office's domains: a message from the partner names a recipient at one.
    pub domains: Vec<String>,
    /// Delivers a message from the partner, its record checked, into its own post office (RP-5
    /// §5.10). The message is listed `complete` only when this answers `Ok` (taken or already
    /// held); its error code fails it otherwise.
    pub deliver: Deliver,
}

/// [`OfficeLink`]'s delivery into the gateway's own post office: the record checked, the message,
/// its air form, and the partner's post office keys the session holds (those it came with and
/// those kept from `WELCOME`), which the post office checks the record with too.
pub type Deliver = Box<
    dyn FnMut(
            &forwarding::Checked,
            &crate::message::Message,
            &[u8],
            &[[u8; 32]],
        ) -> Result<(), ErrorCode>
        + Send,
>;

/// Which waiting messages to ask for, from those that will not come unasked, by content ID: a
/// local message has no serial (RP-7 §4.4). The client cannot stop to ask its user mid-turn, so
/// this is the user's standing choice (for example: everything up to some size, or what the user
/// marked in the last listing).
pub type Chooser = Box<dyn FnMut(&[WaitingEntry]) -> Vec<ContentId> + Send>;

/// A chooser that asks for the waiting messages with these serials.
pub fn by_serials(serials: Vec<u64>) -> Chooser {
    Box::new(move |entries: &[WaitingEntry]| {
        entries
            .iter()
            .filter(|e| e.serial != 0 && serials.contains(&e.serial))
            .map(|e| e.id)
            .collect()
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Start,
    Welcome,
    Exchange,
    Over,
}

/// Where the held attachments' request stands (RP-3 §5.6 `files`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum FilesAsked {
    /// Not sent.
    Not,
    /// In a `REQUEST` handed to the link.
    Sent,
    /// The gateway's `DONE` came after it.
    Answered,
}

/// The caller's side of a session.
pub struct Client {
    /// A forwarding session (RP-7 §2): the records to send and the keys to check placements.
    forwarding: Option<Forwarding>,
    /// A post office link (RP-7 §4.5), with [`Client::office_link`].
    link: Option<OfficeLink>,
    /// The offers the other station declined in `WELCOME`, with their codes.
    declined: Vec<(ContentId, u64)>,
    hello_proof: Option<Proof>,
    /// Its `HELLO` nonce, once it signed the station called's challenge (RP-3 §5.3): its proof is
    /// then in challenge form, which holds no nonce, and a report needs it (RP-5 §6.6).
    challenged: Option<[u8; 8]>,
    station_proof: Option<(u64, Proof)>,
    cfg: ClientConfig,
    choose: Chooser,
    me: Body,
    stream: Deframer,
    inbound: Inbound,
    state: State,
    waiting_reply: bool,
    to_send: Option<Vec<(usize, u64)>>,
    peer_caps: Caps,
    requests: Vec<u64>,
    /// Local messages asked for by content ID (RP-3 §5.6 `ids`, RP-7 §4.4).
    request_ids: Vec<ContentId>,
    /// Held attachments to ask for (RP-3 §5.6 `files`), whether the `REQUEST` carrying them went,
    /// and whether the gateway's `DONE` answered it.
    files: Vec<(u64, Vec<u8>)>,
    files_asked: FilesAsked,
    awaiting_done: bool,
    awaiting_receipt: BTreeSet<ContentId>,
    sent_done: bool,
    receipts: Receipts,
    events: Vec<Event>,
    queued: Vec<Vec<u8>>,
    progress: Progress,
}

impl Client {
    /// A client ready to call.
    ///
    /// # Errors
    /// `credential-invalid` when its own credential does not decode.
    pub fn new(cfg: ClientConfig, choose: Chooser) -> Result<Self, ErrorCode> {
        let me = Credential::decode(&cfg.credential)
            .ok_or(ErrorCode::CredentialInvalid)?
            .body;
        let inbound = Inbound::resume(&cfg.partials);
        Ok(Client {
            forwarding: None,
            link: None,
            declined: Vec::new(),
            hello_proof: None,
            challenged: None,
            station_proof: None,
            cfg,
            choose,
            me,
            stream: Deframer::new(),
            inbound,
            state: State::Start,
            waiting_reply: false,
            to_send: None,
            peer_caps: Caps::from_value(None),
            requests: Vec::new(),
            request_ids: Vec::new(),
            files: Vec::new(),
            files_asked: FilesAsked::Not,
            awaiting_done: false,
            awaiting_receipt: BTreeSet::new(),
            sent_done: false,
            receipts: Receipts::default(),
            events: Vec::new(),
            queued: Vec::new(),
            progress: Progress::default(),
        })
    }

    /// The same client calling as a cut-off gateway calls a partner (RP-7 §2): `HELLO` says role
    /// 1, the third transmission carries a `PROOF` for each record before the messages, and each
    /// forward item that comes is held only once its placement checks (RP-7 §4.3).
    #[must_use]
    pub fn forwarding(mut self, forwarding: Forwarding) -> Self {
        self.forwarding = Some(forwarding);
        self
    }

    /// The same, as a post office link (RP-7 §4.5, `HELLO` role 2): `forwarding` holds the
    /// records to send (without pickups) and the keys held, to which the partner's keys kept by
    /// fingerprint are added for the session.
    #[must_use]
    pub fn office_link(mut self, forwarding: Forwarding, link: OfficeLink) -> Self {
        self.forwarding = Some(forwarding);
        self.link = Some(link);
        self
    }

    fn statement(&self, form: Form) -> Statement {
        Statement {
            address: self.me.address.clone(),
            operator: self.me.operator.clone(),
            gateway: self.cfg.called.clone(),
            messages: self.cfg.outbox.iter().map(Outgoing::id).collect(),
            form,
        }
    }

    /// The first transmission: `HELLO`, signed in time form (RP-3 §5.1).
    pub fn hello(&mut self) -> Vec<u8> {
        let stmt = self.statement(Form::Time {
            time: self.cfg.time,
            nonce: self.cfg.nonce,
        });
        let signature = stmt.sign(&self.cfg.device);
        self.hello_proof = Some(Proof {
            statement: stmt.encode(),
            signature: signature.to_vec(),
            credential: self.cfg.credential.clone(),
        });
        let mut entries = vec![
            (0, Value::Uint(kind::HELLO)),
            (
                1,
                Value::Array(vec![Value::Uint(VERSION), Value::Uint(VERSION)]),
            ),
            (2, Value::Uint(self.role())),
            (3, Value::text(&self.me.address)),
            (4, Value::text(&self.me.operator)),
            (5, Value::text(&self.cfg.called)),
            (6, Value::Uint(self.cfg.time)),
            (7, Value::bytes(&self.cfg.nonce)),
            (
                8,
                Value::Array(self.cfg.outbox.iter().map(Outgoing::offer).collect()),
            ),
            (9, Value::Uint(self.cfg.cursor)),
            (10, Value::Uint(self.cfg.auto)),
            (12, self.cfg.caps.to_value()),
            (15, Value::bytes(&signature)),
        ];
        if !self.cfg.partials.is_empty() {
            let partials = self.cfg.partials.iter().map(|p| {
                Value::Array(vec![
                    Value::bytes(p.id.as_bytes()),
                    Value::Uint(p.held.len() as u64),
                ])
            });
            entries.push((11, Value::Array(partials.collect())));
        }
        if let Some(link) = &self.link {
            let keys = link.offer.iter().map(|k| Value::bytes(k)).collect();
            entries.push((16, Value::Array(keys)));
            entries.push((17, Value::Bool(link.keys_held)));
        }
        if self.cfg.credential_cached {
            entries.push((14, Value::bytes(&credential::hash(&self.cfg.credential))));
        } else {
            entries.push((13, Value::bytes(&self.cfg.credential)));
        }
        self.state = State::Welcome;
        self.waiting_reply = true;
        transmission(&[Value::int_map(entries)])
    }

    /// RP-3 §5.1 `role`: 0 a client, 1 a forwarding session, 2 a post office link.
    fn role(&self) -> u64 {
        match (&self.link, &self.forwarding) {
            (Some(_), _) => 2,
            (None, Some(_)) => 1,
            (None, None) => 0,
        }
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
        if self.state == State::Exchange {
            self.reply_when_due();
        }
        std::mem::take(&mut self.events)
    }

    /// The next transmission to write to the link, when one is due.
    pub fn transmit(&mut self) -> Option<Vec<u8>> {
        (!self.queued.is_empty()).then(|| self.queued.remove(0))
    }

    /// The link broke (RP-3 §7): what was received in part, to offer under `partials` next time.
    pub fn link_broken(&mut self) -> Vec<Event> {
        let inbound = std::mem::take(&mut self.inbound);
        self.events
            .extend(inbound.held().into_iter().map(Event::Held));
        self.state = State::Over;
        std::mem::take(&mut self.events)
    }

    /// Held attachments to ask for in this call (RP-3 §5.6 `files`), each by its message's
    /// serial and its `ref`. A call to another station asks for none: there is no post office.
    pub fn ask_for_files(&mut self, files: Vec<(u64, Vec<u8>)>) {
        self.files = files;
    }

    /// How far the session has carried the messages in it, both ways.
    #[must_use]
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// Whether the held attachments were asked for and the gateway answered: its `DONE` came after
    /// the `REQUEST` carrying them, and its `NOTICE` before that said how the post office took
    /// them. Until then a broken link leaves them to ask for on the next call.
    #[must_use]
    pub fn files_answered(&self) -> bool {
        self.files_asked == FilesAsked::Answered
    }

    /// Both stations' proofs, once the station called has proved itself (RP-3 §10): what a
    /// station-to-station session is reported with (RP-5 §6.6). When the station called asked
    /// for a challenge, this station's proof is its challenge-form statement, and its nonce goes
    /// with the proofs.
    #[must_use]
    pub fn proofs(&self) -> Option<Proofs> {
        let (started, theirs) = self.station_proof.clone()?;
        Some(Proofs {
            started,
            mine: self.hello_proof.clone()?,
            theirs,
            nonce: self.challenged,
        })
    }

    /// Whether the session is over and the client hangs up (RP-3 §8).
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.state == State::Over
    }

    fn end(&mut self) {
        self.state = State::Over;
        self.events.push(Event::End);
    }

    fn fail(&mut self, code: ErrorCode) {
        self.queued.push(transmission(&[error_pdu(code)]));
        self.events.push(Event::Refused(code));
        self.end();
    }

    /// [`Client::fail`], with a text for the other station's operator (RP-3 §5.9).
    fn fail_saying(&mut self, code: ErrorCode, text: &str) {
        self.queued
            .push(transmission(&[error_pdu_saying(code, text)]));
        self.events.push(Event::Refused(code));
        self.end();
    }

    fn handle(&mut self, pdu: &Value) {
        match pdu.get(0).and_then(Value::as_u64) {
            Some(kind::WELCOME) if self.state == State::Welcome => self.welcome(pdu),
            Some(kind::MSG) if self.state == State::Exchange => match self.take_msg(pdu) {
                Some(Ok((_, message, air))) if self.link.is_some() => {
                    self.relayed(pdu, message, air);
                }
                Some(Ok((serial, message, air))) if self.forwarding.is_some() => {
                    self.placed(pdu, serial, message, air);
                }
                Some(Ok((serial, message, air))) => {
                    self.progress.received(message.content_id(), true);
                    self.receipts.complete.push(message.content_id());
                    self.events.push(Event::Received {
                        serial,
                        message,
                        air,
                    });
                }
                Some(Err((id, code))) => {
                    self.progress.received(id, false);
                    self.receipts.failed.push((id, code));
                    self.events.push(Event::Failed { id, code });
                }
                None => {}
            },
            Some(kind::RECEIPT) => {
                for id in listed_ids(pdu.get(1)) {
                    self.awaiting_receipt.remove(&id);
                    self.progress.answered(id, true);
                    self.events.push(Event::Delivered(id));
                }
                for (id, _) in listed_pairs(pdu.get(2)) {
                    self.awaiting_receipt.remove(&id);
                }
                for (id, code) in listed_pairs(pdu.get(3)) {
                    self.awaiting_receipt.remove(&id);
                    self.progress.answered(id, false);
                    let code = ErrorCode::from_code(code).unwrap_or(ErrorCode::Internal);
                    self.events.push(Event::NotTaken { id, code });
                }
                // RP-7 §3.3: the session records the partner took
                let records: Vec<[u8; 12]> = pdu
                    .get(forwarding::RECORDS)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|r| r.as_bytes()?.try_into().ok())
                    .collect();
                if self.forwarding.is_some() && !records.is_empty() {
                    self.events.push(Event::Records(records));
                }
            }
            Some(kind::DONE) => {
                self.awaiting_done = false;
                // the gateway's answer to the request: what it did not send will not come now
                if self.to_send.is_none() {
                    self.progress.turn_ended();
                }
                if self.files_asked == FilesAsked::Sent {
                    self.files_asked = FilesAsked::Answered;
                }
            }
            Some(kind::NOTICE) => {
                let text = pdu.get(1).and_then(Value::as_text).unwrap_or_default();
                self.events.push(Event::Notice(text.to_owned()));
            }
            Some(kind::CREDENTIAL) => {
                if let Some(c) = pdu.get(1).and_then(Value::as_bytes) {
                    self.events.push(Event::NewCredential(c.to_vec()));
                }
            }
            Some(kind::ERROR) => {
                let code = pdu
                    .get(1)
                    .and_then(Value::as_u64)
                    .and_then(ErrorCode::from_code);
                let text = pdu.get(2).and_then(Value::as_text).map(str::to_owned);
                self.events.push(Event::Error {
                    code: code.unwrap_or(ErrorCode::Internal),
                    text,
                });
                if pdu.get(4) != Some(&Value::Bool(false)) {
                    self.end();
                }
            }
            _ => self.fail(ErrorCode::Malformed),
        }
    }

    fn welcome(&mut self, pdu: &Value) {
        if pdu.get(1).and_then(Value::as_u64) != Some(VERSION) {
            return self.fail(ErrorCode::UnsupportedVersion);
        }
        match pdu.get(3).and_then(Value::as_u64) {
            Some(1) => {
                // Sign the gateway's challenge (RP-3 §5.3).
                let Some(challenge) = pdu.get(4).and_then(Value::as_bytes) else {
                    return self.fail(ErrorCode::Malformed);
                };
                let Ok(challenge) = <[u8; 16]>::try_from(challenge) else {
                    return self.fail(ErrorCode::Malformed);
                };
                let stmt = self.statement(Form::Challenge(challenge));
                let sig = stmt.sign(&self.cfg.device);
                // Its proof is now this statement and signature, not its HELLO's (RP-1 §6.4).
                self.hello_proof = Some(Proof {
                    statement: stmt.encode(),
                    signature: sig.to_vec(),
                    credential: self.cfg.credential.clone(),
                });
                self.challenged = Some(self.cfg.nonce);
                let auth =
                    Value::int_map(vec![(0, Value::Uint(kind::AUTH)), (1, Value::bytes(&sig))]);
                self.queued.push(transmission(&[auth]));
            }
            Some(2) => {
                let cred = Value::int_map(vec![
                    (0, Value::Uint(kind::CREDENTIAL)),
                    (1, Value::bytes(&self.cfg.credential)),
                ]);
                self.queued.push(transmission(&[cred]));
            }
            Some(0) => self.ready(pdu),
            _ => self.fail(ErrorCode::Malformed),
        }
    }

    fn ready(&mut self, pdu: &Value) {
        let waiting: Vec<WaitingEntry> = pdu
            .get(7)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(WaitingEntry::from_value)
            .collect();
        let mut peer_account = None;
        if let Some(link) = &self.link {
            // the partner's post office keys, kept by the fingerprints typed (RP-1 §7.6)
            let offered: Vec<[u8; 32]> = pdu
                .get(16)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|k| k.as_bytes()?.try_into().ok())
                .collect();
            let kept = forwarding::keep_keys(&offered, &link.typed, &[]);
            if let Some(f) = self.forwarding.as_mut() {
                f.trust = forwarding::trust_with(&f.trust, &link.partner_domain, &kept);
            }
            self.events.push(Event::LinkKeys {
                kept,
                held: pdu.get(17) == Some(&Value::Bool(true)),
            });
        }
        if let Some(trust) = &self.cfg.station {
            // RP-3 §5.2: keys 13 and 15 are absent from a gateway's WELCOME, and only from it
            if pdu.get(13).is_none() && pdu.get(15).is_none() {
                self.events.push(Event::NotAStation);
                return self.fail_saying(ErrorCode::NotAuthorized, NOT_A_STATION);
            }
            match self.check_station(pdu, &waiting, trust) {
                Ok((body, proof)) => {
                    self.station_proof = Some(proof);
                    peer_account = Some(body.address.clone());
                    self.events.push(Event::StationProved(body));
                }
                Err(code) => return self.fail(code),
            }
        }
        self.peer_caps = Caps::from_value(pdu.get(9));
        self.events.push(Event::Welcome {
            online: pdu.get(11) == Some(&Value::Bool(true)),
        });
        self.declined = listed_pairs(pdu.get(6));
        for &(id, code) in &self.declined {
            let code = ErrorCode::from_code(code).unwrap_or(ErrorCode::Internal);
            self.events.push(Event::NotTaken { id, code });
        }
        // Of the offers taken, what to send and from where; station to station, only the
        // messages for the account reached (RP-3 §10).
        let accepted = listed_pairs(pdu.get(5));
        let to_send: Vec<(usize, u64)> = self
            .cfg
            .outbox
            .iter()
            .enumerate()
            .filter_map(|(i, out)| {
                let (_, offset) = accepted.iter().find(|(id, _)| *id == out.id())?;
                let for_peer = peer_account
                    .as_deref()
                    .is_none_or(|a| address::among(a, &out.message.recipients()));
                for_peer.then_some((i, *offset))
            })
            .collect();
        for &(i, offset) in &to_send {
            let out = &self.cfg.outbox[i];
            self.progress
                .will_send(out.id(), out.air.len() as u64, offset);
        }
        self.to_send = Some(to_send);
        let held: Vec<ContentId> = self.cfg.partials.iter().map(|p| p.id).collect();
        let asked: Vec<WaitingEntry> = waiting
            .iter()
            .filter(|w| w.size > self.cfg.auto && !held.contains(&w.id))
            .cloned()
            .collect();
        let chosen = (self.choose)(&asked);
        // a local message, listed with serial 0, is asked for by its content ID (RP-7 §4.4)
        let is_local = |w: &WaitingEntry| w.flags & super::flags::LOCAL != 0;
        self.requests = asked
            .iter()
            .filter(|w| chosen.contains(&w.id) && !is_local(w))
            .map(|w| w.serial)
            .collect();
        self.request_ids = asked
            .iter()
            .filter(|w| chosen.contains(&w.id) && is_local(w))
            .map(|w| w.id)
            .collect();
        // what will come: unasked what fits `auto` and the rest of what is held in part (RP-3
        // §5.2), and what is asked for
        for w in &waiting {
            if (w.size <= self.cfg.auto && !held.contains(&w.id)) || chosen.contains(&w.id) {
                self.progress.will_receive(w.id, w.size, 0);
            }
        }
        for p in &self.cfg.partials {
            self.progress
                .will_receive(p.id, p.total, p.held.len() as u64);
        }
        self.events.push(Event::Listed(waiting));
        self.awaiting_done = true;
        self.state = State::Exchange;
    }

    /// RP-1 §6.5, RP-3 §10: the station called proves itself before anything is taken from it.
    fn check_station(
        &self,
        pdu: &Value,
        waiting: &[WaitingEntry],
        trust: &Trust,
    ) -> Result<(Body, (u64, Proof)), ErrorCode> {
        let cred = pdu
            .get(13)
            .and_then(Value::as_bytes)
            .ok_or(ErrorCode::NotAuthorized)?;
        let sig = pdu
            .get(15)
            .and_then(Value::as_bytes)
            .ok_or(ErrorCode::NotAuthorized)?;
        let time = pdu
            .get(10)
            .and_then(Value::as_u64)
            .ok_or(ErrorCode::Malformed)?;
        let mut need = 0;
        if !waiting.is_empty() {
            need |= flags::SEND;
        }
        if !self.cfg.outbox.is_empty() {
            need |= flags::RECEIVE;
        }
        let body = credential::verify(cred, trust, self.cfg.time, need).map_err(|r| r.code)?;
        let stmt = Statement {
            address: body.address.clone(),
            operator: body.operator.clone(),
            gateway: self.me.operator.clone(),
            messages: waiting.iter().map(|w| w.id).collect(),
            form: Form::Time {
                time,
                nonce: self.cfg.nonce,
            },
        };
        let freshness = Freshness {
            now: self.cfg.time,
            seen: &[],
            challenge: None,
            sent_nonce: Some(self.cfg.nonce),
        };
        let me = statement::Verifier::Client(&self.me.operator);
        statement::verify(&stmt, sig, &body, me, &freshness)?;
        let proof = Proof {
            statement: stmt.encode(),
            signature: sig.to_vec(),
            credential: cred.to_vec(),
        };
        Ok((body, (time, proof)))
    }

    /// A message from the partner's post office (RP-7 §4.5): its record in `MSG` key 7 checked with
    /// the partner in the caller's place, its recipients against this post office's domains, then
    /// delivered into this post office; `complete` only once that took it.
    fn relayed(&mut self, pdu: &Value, message: crate::message::Message, air: Vec<u8>) {
        let id = message.content_id();
        let result = match (&mut self.link, &self.forwarding) {
            (Some(link), Some(f)) => pdu
                .get(7)
                .ok_or(ErrorCode::Malformed)
                .and_then(|record| {
                    forwarding::check_link_proof(
                        record,
                        &self.cfg.called,
                        &self.me.operator,
                        &f.trust,
                        true,
                    )
                })
                .and_then(|checked| {
                    forwarding::check_link_message(&message, &checked.statement, &link.domains)?;
                    let held: Vec<[u8; 32]> = f
                        .trust
                        .keys
                        .get(&link.partner_domain.to_ascii_lowercase())
                        .into_iter()
                        .flatten()
                        .map(|k| k.public)
                        .collect();
                    (link.deliver)(&checked, &message, &air, &held)
                }),
            _ => Err(ErrorCode::Internal),
        };
        match result {
            Ok(()) => {
                self.progress.received(id, true);
                self.receipts.complete.push(id);
                self.events.push(Event::Relayed { message, air });
            }
            Err(code) => {
                self.progress.received(id, false);
                self.receipts.failed.push((id, code));
                self.events.push(Event::Failed { id, code });
            }
        }
    }

    /// A forward item, whole: held when its placement checks (RP-7 §4.3), failed otherwise.
    fn placed(
        &mut self,
        pdu: &Value,
        serial: Option<u64>,
        message: crate::message::Message,
        air: Vec<u8>,
    ) {
        let id = message.content_id();
        let placement = pdu.get(6).and_then(Value::as_bytes).unwrap_or_default();
        let trust = self.forwarding.as_ref().map(|f| &f.trust);
        let checked = trust.map_or(Err(ErrorCode::Malformed), |trust| {
            forwarding::check_placement(placement, &id, &self.me.operator, self.cfg.time, trust)
        });
        match checked {
            Ok(placed) => {
                self.progress.received(id, true);
                self.receipts.complete.push(id);
                self.events.push(Event::Placed {
                    serial,
                    placed,
                    message,
                    air,
                });
            }
            Err(code) => {
                self.progress.received(id, false);
                self.receipts.failed.push((id, code));
                self.events.push(Event::Failed { id, code });
            }
        }
    }

    /// RP-7 §3.2: the `PROOF`s of the third transmission, in the records' order. A record waits
    /// with its messages while the partner declined one of them for a reason other than
    /// `already-have` (it holds that one). A credential goes whole once, then as its hash.
    fn proof_pdus(&self) -> Vec<Value> {
        let Some(f) = &self.forwarding else {
            return Vec::new();
        };
        let have = u64::from(ErrorCode::AlreadyHave.code());
        let mut whole: Vec<Vec<u8>> = Vec::new();
        let mut pdus = Vec::new();
        for record in &f.records {
            let messages = Statement::decode(&record.statement)
                .map(|s| s.messages)
                .unwrap_or_default();
            let waits = messages.iter().any(|m| {
                self.declined
                    .iter()
                    .any(|(id, code)| id == m && *code != have)
            });
            if waits {
                continue;
            }
            let mut record = record.clone();
            if let Some(c) = record.credential.clone() {
                if whole.contains(&c) {
                    record.credential = None;
                    record.credential_hash = Some(credential::hash(&c));
                } else {
                    whole.push(c);
                }
            }
            pdus.push(record.to_value());
        }
        pdus
    }

    /// Takes a `MSG`, counting what of it arrived first.
    fn take_msg(&mut self, pdu: &Value) -> Option<super::Taken> {
        take_counted(&mut self.inbound, &mut self.progress, pdu)
    }

    /// Answer once the other station has said all it owes this turn: its `DONE` (after `WELCOME`
    /// or a `REQUEST`) and receipts for everything sent.
    fn reply_when_due(&mut self) {
        if !self.waiting_reply || self.awaiting_done || !self.awaiting_receipt.is_empty() {
            return;
        }
        let mut pdus = Vec::new();
        if let Some(to_send) = self.to_send.take() {
            // a forwarding session's records before their messages (RP-7 §3.2)
            pdus.extend(self.proof_pdus());
            let piece = piece_for(self.peer_caps.max_pdu, self.cfg.piece);
            for (i, offset) in to_send {
                let out = &self.cfg.outbox[i];
                pdus.extend(msg_pdus(out, offset, piece, None));
                self.awaiting_receipt.insert(out.id());
                self.progress.handed(out.id());
            }
            pdus.extend(self.receipts.take_pdu());
            let files = if self.cfg.station.is_none() && self.files_asked == FilesAsked::Not {
                std::mem::take(&mut self.files)
            } else {
                Vec::new()
            };
            if self.requests.is_empty() && self.request_ids.is_empty() && files.is_empty() {
                pdus.push(done());
                self.sent_done = true;
            } else {
                let mut request = vec![(0, Value::Uint(kind::REQUEST))];
                if !self.requests.is_empty() {
                    let serials = self.requests.iter().map(|s| Value::Uint(*s)).collect();
                    request.push((1, Value::Array(serials)));
                }
                if !self.request_ids.is_empty() {
                    let ids = self
                        .request_ids
                        .iter()
                        .map(|id| Value::bytes(id.as_bytes()))
                        .collect();
                    request.push((4, Value::Array(ids)));
                }
                if !files.is_empty() {
                    let asked = files
                        .into_iter()
                        .map(|(serial, r)| Value::Array(vec![Value::Uint(serial), Value::Bytes(r)]))
                        .collect();
                    request.push((2, Value::Array(asked)));
                    self.files_asked = FilesAsked::Sent;
                }
                pdus.push(Value::int_map(request));
                self.awaiting_done = true;
            }
        } else {
            pdus.extend(self.receipts.take_pdu());
            if !self.sent_done {
                pdus.push(done());
                self.sent_done = true;
            }
        }
        if !pdus.is_empty() {
            self.queued.push(transmission(&pdus));
        }
        // Over when both have said DONE and every message sent is receipted (RP-3 §8).
        if !self.awaiting_done && self.awaiting_receipt.is_empty() {
            self.end();
        }
    }
}
