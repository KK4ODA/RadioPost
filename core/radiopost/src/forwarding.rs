// SPDX-License-Identifier: MIT OR Apache-2.0
//! Forwarding between gateways (RP-7 §3): session records, their IDs, the `PROOF` PDU that
//! carries one, and the checks a partner makes of it.
//!
//! A gateway cut off from the Internet keeps a **session record** for every session it carried:
//! what RP-5 §5.6 would report. In a forwarding session it sends each record to a partner as a
//! `PROOF` (type 11), the record without its messages, and offers the messages themselves. The
//! partner checks each `PROOF` before it takes the messages it covers ([`check_proof`]), lists
//! the records it took in its `RECEIPT` (key 4), adds its own callsign to each record's path, and
//! reports it, or forwards it in turn.
//!
//! Inward, the partner sends the cut-off gateway the mail its post offices placed for it, each
//! item with a **placement** the post office signed ([`Placed`], [`check_placement`]).

use ed25519_dalek::SigningKey;

use crate::cbor::Value;
use crate::credential::{self, Body, Trust, flags};
use crate::crypto::{self, ContentId, Sign1, context};
use crate::error::ErrorCode;
use crate::pdu::kind;
use crate::statement::{self, Form, Freshness, Statement, TIME_WINDOW_S};

/// The most callsigns a record's path holds (RP-7 §3.3).
pub const MAX_PATH: usize = 8;

/// The `RECEIPT` key that lists the records a partner took (RP-7 §3.3).
pub const RECORDS: i64 = 4;

/// A record's ID (RP-7 §3.1): the first 12 bytes of SHA-256 of its statement's encoding.
#[must_use]
pub fn record_id(statement: &[u8]) -> [u8; 12] {
    let h = crypto::sha256(statement);
    let mut id = [0u8; 12];
    id.copy_from_slice(&h[..12]);
    id
}

/// A session record as a `PROOF` carries it (RP-7 §3.2): everything but its messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    /// The user's credential, or `None` when only its hash is sent.
    pub credential: Option<Vec<u8>>,
    /// The credential's hash (RP-1 §4.3), sent in its place when the partner holds it.
    pub credential_hash: Option<[u8; 8]>,
    /// The user's statement's encoding.
    pub statement: Vec<u8>,
    /// Its signature.
    pub signature: Vec<u8>,
    /// When the user's session started, on the gateway's clock.
    pub started: u64,
    /// The gateway's session ID.
    pub session: [u8; 8],
    /// The callsigns of the gateways that held it, ending with the caller.
    pub path: Vec<String>,
    /// The serials the user picked up from copies.
    pub pickups: Vec<u64>,
    /// The content IDs the user picked up by local delivery (RP-7 §4.4).
    pub local: Vec<ContentId>,
}

impl Proof {
    /// Its ID (RP-7 §3.1).
    #[must_use]
    pub fn id(&self) -> [u8; 12] {
        record_id(&self.statement)
    }

    /// The `PROOF` PDU (RP-7 §3.2); pickups and local pickups only when there are some.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut entries = vec![(0, Value::Uint(kind::PROOF))];
        if let Some(c) = &self.credential {
            entries.push((1, Value::bytes(c)));
        }
        entries.push((2, Value::bytes(&self.statement)));
        entries.push((3, Value::bytes(&self.signature)));
        entries.push((4, Value::Uint(self.started)));
        entries.push((5, Value::bytes(&self.session)));
        entries.push((
            6,
            Value::Array(self.path.iter().map(|c| Value::text(c)).collect()),
        ));
        if !self.pickups.is_empty() {
            entries.push((
                7,
                Value::Array(self.pickups.iter().map(|s| Value::Uint(*s)).collect()),
            ));
        }
        if !self.local.is_empty() {
            entries.push((
                8,
                Value::Array(
                    self.local
                        .iter()
                        .map(|id| Value::bytes(id.as_bytes()))
                        .collect(),
                ),
            ));
        }
        if let Some(h) = &self.credential_hash {
            entries.push((9, Value::bytes(h)));
        }
        Value::int_map(entries)
    }

    /// A `PROOF` read back, its fields' types checked.
    ///
    /// # Errors
    ///
    /// `malformed`: not a `PROOF`, a field missing or of the wrong type.
    pub fn from_value(v: &Value) -> Result<Proof, ErrorCode> {
        if v.get(0).and_then(Value::as_u64) != Some(kind::PROOF) {
            return Err(ErrorCode::Malformed);
        }
        let bytes = |k| v.get(k).and_then(Value::as_bytes).map(<[u8]>::to_vec);
        let fixed = |k, n: usize| -> Result<Option<Vec<u8>>, ErrorCode> {
            match v.get(k) {
                None => Ok(None),
                Some(x) => x
                    .as_bytes()
                    .filter(|b| b.len() == n)
                    .map(|b| Some(b.to_vec()))
                    .ok_or(ErrorCode::Malformed),
            }
        };
        let list = |k| v.get(k).and_then(Value::as_array).unwrap_or(&[]);
        let credential_hash = fixed(9, 8)?.map(|h| {
            let mut a = [0u8; 8];
            a.copy_from_slice(&h);
            a
        });
        let session: [u8; 8] = fixed(5, 8)?
            .ok_or(ErrorCode::Malformed)?
            .try_into()
            .map_err(|_| ErrorCode::Malformed)?;
        let signature = fixed(3, 64)?.ok_or(ErrorCode::Malformed)?;
        let path = v
            .get(6)
            .and_then(Value::as_array)
            .ok_or(ErrorCode::Malformed)?
            .iter()
            .map(|c| c.as_text().map(str::to_owned))
            .collect::<Option<Vec<String>>>()
            .ok_or(ErrorCode::Malformed)?;
        let pickups = list(7)
            .iter()
            .map(Value::as_u64)
            .collect::<Option<Vec<u64>>>()
            .ok_or(ErrorCode::Malformed)?;
        let local = list(8)
            .iter()
            .map(|b| b.as_bytes().and_then(ContentId::from_slice))
            .collect::<Option<Vec<ContentId>>>()
            .ok_or(ErrorCode::Malformed)?;
        Ok(Proof {
            credential: bytes(1),
            credential_hash,
            statement: bytes(2).ok_or(ErrorCode::Malformed)?,
            signature,
            started: v
                .get(4)
                .and_then(Value::as_u64)
                .ok_or(ErrorCode::Malformed)?,
            session,
            path,
            pickups,
            local,
        })
    }
}

/// A record a partner took: the `PROOF` read, its statement and the credential it was checked
/// with (whole, though it may have come by its hash).
#[derive(Clone, Debug)]
pub struct Checked {
    /// The `PROOF`.
    pub proof: Proof,
    /// Its statement, decoded.
    pub statement: Statement,
    /// The user's credential.
    pub credential: Vec<u8>,
    /// The credential's body.
    pub body: Body,
}

/// RP-7 §3.3: what the partner `me` makes of a `PROOF` from `caller`, holding the credentials
/// `held` (by which a `credential_hash` is found) and checking with `trust`. Checked in order, the
/// first failure refusing the record: the credential is there exactly once; the proof, as
/// RP-1 §6.3 says for a statement relayed later (the credential as it was at `started`, with
/// `send` when the statement lists messages and `receive` when the record has pickups or local
/// pickups, the signature, the statement's time within 600 seconds of `started`); the path.
///
/// # Errors
///
/// The code that refuses the record: `malformed`, `credential-required`, the credential's or the
/// statement's own (RP-1 §5, §6.3), or `refused-by-policy` for a path that does not start at the
/// gateway the user called, does not end at the caller, is longer than [`MAX_PATH`], or already
/// holds the partner.
pub fn check_proof(
    pdu: &Value,
    caller: &str,
    me: &str,
    held: &[Vec<u8>],
    trust: &Trust,
) -> Result<Checked, ErrorCode> {
    let proof = Proof::from_value(pdu)?;
    // 1. exactly one of the credential and its hash
    let credential = match (&proof.credential, &proof.credential_hash) {
        (Some(c), None) => c.clone(),
        (None, Some(h)) => held
            .iter()
            .find(|c| credential::hash(c) == *h)
            .cloned()
            .ok_or(ErrorCode::CredentialRequired)?,
        _ => return Err(ErrorCode::Malformed),
    };
    // 2. the proof, as at `started`
    let statement = Statement::decode(&proof.statement).ok_or(ErrorCode::Malformed)?;
    let mut need = 0;
    if !statement.messages.is_empty() {
        need |= flags::SEND;
    }
    if !proof.pickups.is_empty() || !proof.local.is_empty() {
        need |= flags::RECEIVE;
    }
    let body = credential::verify(&credential, trust, proof.started, need).map_err(|r| r.code)?;
    let fresh = Freshness {
        now: proof.started,
        seen: &[],
        challenge: None,
        sent_nonce: None,
    };
    statement::verify(
        &statement,
        &proof.signature,
        &body,
        statement::Verifier::Gateway(&statement.gateway),
        &fresh,
    )?;
    if let Form::Time { time, .. } = statement.form
        && time.abs_diff(proof.started) > TIME_WINDOW_S
    {
        return Err(ErrorCode::TimeSkew);
    }
    // 3. the path
    let path_ok = proof.path.first() == Some(&statement.gateway)
        && proof.path.last().map(String::as_str) == Some(caller)
        && proof.path.len() <= MAX_PATH
        && !proof.path.iter().any(|c| c == me);
    if !path_ok {
        return Err(ErrorCode::RefusedByPolicy);
    }
    Ok(Checked {
        proof,
        statement,
        credential,
        body,
    })
}

/// RP-1 §7.6 step 2, for a post office link (RP-3 §5.1 key 16): the keys `offered` that a post
/// office keeps, those whose fingerprint (RP-1 §7.6) is among those its operator `typed`, added
/// to those it `held`, each once.
#[must_use]
pub fn keep_keys(offered: &[[u8; 32]], typed: &[String], held: &[[u8; 32]]) -> Vec<[u8; 32]> {
    let mut kept = held.to_vec();
    for key in offered {
        if typed.contains(&crypto::fingerprint(key)) && !kept.contains(key) {
            kept.push(*key);
        }
    }
    kept
}

/// `trust` with `keys` added for `domain`, valid at any time: a post office kept by the
/// fingerprint its operator typed (RP-1 §7.6) names no validity.
#[must_use]
pub fn trust_with(trust: &Trust, domain: &str, keys: &[[u8; 32]]) -> Trust {
    let mut out = trust.clone();
    let held = out.keys.entry(domain.to_ascii_lowercase()).or_default();
    for key in keys {
        if !held.iter().any(|k| k.public == *key) {
            held.push(credential::PostOfficeKey {
                public: *key,
                not_before: 0,
                not_after: u64::MAX,
            });
        }
    }
    out
}

/// The record a post office link's `MSG` carries in key 7 (RP-3 §5.5, RP-7 §4.5): a `PROOF`'s
/// keys 1 to 6, the credential whole.
#[must_use]
pub fn link_proof_value(proof: &Proof) -> Value {
    let mut entries = Vec::new();
    if let Some(c) = &proof.credential {
        entries.push((1, Value::bytes(c)));
    }
    entries.push((2, Value::bytes(&proof.statement)));
    entries.push((3, Value::bytes(&proof.signature)));
    entries.push((4, Value::Uint(proof.started)));
    entries.push((5, Value::bytes(&proof.session)));
    entries.push((
        6,
        Value::Array(proof.path.iter().map(|c| Value::text(c)).collect()),
    ));
    Value::int_map(entries)
}

/// RP-7 §4.5: a record in a post office link, checked as §3.3 with `sender` in the caller's
/// place: outward, a `PROOF` from the caller (no credential found by its hash); inward, `MSG`
/// key 7 from the partner, which carries the credential whole and none of keys 7, 8 and 9.
/// A record with pickups or local pickups is refused: the link carries messages only.
///
/// # Errors
///
/// As [`check_proof`]; `malformed` for an inward record without its credential or with keys 7,
/// 8 or 9; `refused-by-policy` for one with pickups.
pub fn check_link_proof(
    pdu: &Value,
    sender: &str,
    me: &str,
    trust: &Trust,
    inward: bool,
) -> Result<Checked, ErrorCode> {
    let pdu = if inward {
        let entries = pdu.as_map().ok_or(ErrorCode::Malformed)?;
        let has = |k: i64| entries.iter().any(|(key, _)| *key == Value::int(k));
        // without key 9, check_proof's step 1 needs key 1: the credential whole
        if has(7) || has(8) || has(9) {
            return Err(ErrorCode::Malformed);
        }
        let mut with_kind = vec![(Value::int(0), Value::Uint(kind::PROOF))];
        with_kind.extend(entries.iter().filter(|(k, _)| *k != Value::int(0)).cloned());
        Value::Map(with_kind)
    } else {
        pdu.clone()
    };
    let checked = check_proof(&pdu, sender, me, &[], trust)?;
    if !checked.proof.pickups.is_empty() || !checked.proof.local.is_empty() {
        return Err(ErrorCode::RefusedByPolicy);
    }
    Ok(checked)
}

/// RP-7 §4.5: a message carried in a post office link is in its record, from the record's
/// address (`not-authorized` otherwise), and names in `to` or `cc` an address at one of the
/// receiver's `domains` (`refused-by-policy` otherwise).
///
/// # Errors
///
/// `not-authorized` or `refused-by-policy`, as above.
pub fn check_link_message(
    message: &crate::message::Message,
    statement: &Statement,
    domains: &[String],
) -> Result<(), ErrorCode> {
    let from = message.from().unwrap_or_default();
    if !statement.messages.contains(&message.content_id())
        || !crate::address::same(&statement.address, from)
    {
        return Err(ErrorCode::NotAuthorized);
    }
    let at_home = message.recipients().iter().any(|a| {
        let domain = a.rsplit_once('@').map_or("", |(_, d)| d);
        domains.iter().any(|d| d.eq_ignore_ascii_case(domain))
    });
    if at_home {
        Ok(())
    } else {
        Err(ErrorCode::RefusedByPolicy)
    }
}

/// A placement's body (RP-7 §4.2): which copy placed ahead the post office means a forward item
/// to be, for which user and which cut-off gateway.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// The user the message is for.
    pub address: String,
    /// The message's serial in that mailbox (RP-3 §6.2).
    pub serial: u64,
    /// The message's content ID.
    pub id: ContentId,
    /// The cut-off gateway it is for.
    pub gateway: String,
    /// When the copy is to be dropped.
    pub expires: u64,
}

impl Placed {
    /// The placement body's map, `v` 1.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::int_map(vec![
            (1, Value::Uint(1)),
            (2, Value::text(&self.address)),
            (3, Value::Uint(self.serial)),
            (4, Value::bytes(self.id.as_bytes())),
            (5, Value::text(&self.gateway)),
            (6, Value::Uint(self.expires)),
        ])
    }

    /// A placement body read back: `None` unless it is `v` 1 with every field of its type.
    #[must_use]
    pub fn from_value(v: &Value) -> Option<Placed> {
        if v.get(1)?.as_u64()? != 1 {
            return None;
        }
        Some(Placed {
            address: v.get(2)?.as_text()?.to_owned(),
            serial: v.get(3)?.as_u64()?,
            id: ContentId::from_slice(v.get(4)?.as_bytes()?)?,
            gateway: v.get(5)?.as_text()?.to_owned(),
            expires: v.get(6)?.as_u64()?,
        })
    }

    /// The placement, signed by the post office key `key` (RP-7 §4.2, RP-0 §5).
    #[must_use]
    pub fn sign(&self, key: &SigningKey) -> Vec<u8> {
        let payload = self.to_value().encode().unwrap_or_default();
        Sign1::sign(context::PLACEMENT, &payload, key).encode()
    }
}

/// RP-7 §4.3: what the cut-off gateway `me` makes, at `now`, of the placement that came with the
/// message `id`, holding the post office keys in `trust`. Checked in order.
///
/// # Errors
///
/// `malformed` when it is not a placement; `signature-invalid` when no key of the address's post
/// office that `trust` holds signed it under its `kid`; `not-authorized` when it is for another
/// message or another gateway; `refused-by-policy` once it has expired.
pub fn check_placement(
    placement: &[u8],
    id: &ContentId,
    me: &str,
    now: u64,
    trust: &Trust,
) -> Result<Placed, ErrorCode> {
    let sign1 = Sign1::open(placement).ok_or(ErrorCode::Malformed)?;
    let body = crate::cbor::decode(&sign1.payload).map_err(|_| ErrorCode::Malformed)?;
    let placed = Placed::from_value(&body).ok_or(ErrorCode::Malformed)?;
    let domain = placed
        .address
        .rsplit_once('@')
        .map_or("", |(_, d)| d)
        .to_lowercase();
    let signed = trust.keys.get(&domain).is_some_and(|keys| {
        keys.iter().any(|k| {
            crypto::kid(&k.public) == sign1.kid && sign1.verify(context::PLACEMENT, &k.public)
        })
    });
    if !signed {
        return Err(ErrorCode::SignatureInvalid);
    }
    if placed.id != *id || placed.gateway != me {
        return Err(ErrorCode::NotAuthorized);
    }
    if now >= placed.expires {
        return Err(ErrorCode::RefusedByPolicy);
    }
    Ok(placed)
}

/// A record a partner took whole in a forwarding session: what it stores (RP-7 §3.4), its own
/// callsign still to be added to the path, with the air forms of the messages that came with it.
#[derive(Clone, Debug)]
pub struct Forwarded {
    /// The record, checked.
    pub record: Checked,
    /// Its messages that arrived in this session, by content ID, as air forms.
    pub messages: Vec<(ContentId, Vec<u8>)>,
}

/// How long a cut-off gateway keeps its records for a partner that reaches the post offices
/// (RP-7 §6.2): an hour.
pub const HOLD_S: u64 = 3600;

/// A window (RP-7 §5): it opens `at_s` seconds after each multiple of `every_s` since the Unix
/// epoch, and lasts `length_s` seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// How often it opens.
    pub every_s: u64,
    /// When in each period it opens.
    pub at_s: u64,
    /// How long it stays open.
    pub length_s: u64,
}

impl Window {
    /// A window from its JSON (RP-7 §5): `None` without its three numbers, or with `every_s` 0.
    #[must_use]
    pub fn from_json(w: &serde_json::Value) -> Option<Window> {
        let n = |k: &str| w.get(k).and_then(serde_json::Value::as_u64);
        let window = Window {
            every_s: n("every_s")?,
            at_s: n("at_s")?,
            length_s: n("length_s")?,
        };
        (window.every_s > 0).then_some(window)
    }

    /// When the window open at `now` opened, or else when the next one opens.
    #[must_use]
    pub fn next(&self, now: u64) -> u64 {
        let start = now.saturating_sub(self.at_s) / self.every_s * self.every_s + self.at_s;
        if now < start + self.length_s {
            start
        } else {
            start + self.every_s
        }
    }

    /// Whether it is open at `now`.
    #[must_use]
    pub fn is_open(&self, now: u64) -> bool {
        self.next(now) <= now
    }
}

/// Where a country's rules let a station under automatic control start a data transmission
/// (RP-7 §5.1), hertz, ends included, read from the country's rules file
/// ([`crate::rules::Rules`]): none for a country with no file (safe mode).
#[must_use]
pub fn segments(country: &str) -> Vec<(u64, u64)> {
    crate::rules::Rules::for_country(country).segments
}

/// RP-7 §5: the room a window's signal keeps from each end of its segment, hertz. Aether HF keeps
/// as much (its `regulatory.edge_margin_hz`) and refuses the rungs that would cross it, so a window
/// closer to an end would carry only its narrower, slower rungs.
pub const EDGE_MARGIN_HZ: u64 = 50;

/// RP-7 §5: whether a signal occupying `occupied` (lowest and highest radio frequency) lies inside
/// one segment of `country`'s table at least [`EDGE_MARGIN_HZ`] from each end: only then may a
/// gateway there publish a window on it, or call in one, unattended.
#[must_use]
pub fn window_allowed(occupied: (u64, u64), country: &str) -> bool {
    inside_segment(occupied, country, EDGE_MARGIN_HZ)
}

/// Whether a signal occupying `occupied` lies inside one segment of `country`'s table, `margin_hz`
/// or more from each end.
#[must_use]
pub fn inside_segment(occupied: (u64, u64), country: &str, margin_hz: u64) -> bool {
    let (low, high) = occupied;
    low <= high
        && segments(country).iter().any(|&(a, b)| {
            a.saturating_add(margin_hz) <= low && high.saturating_add(margin_hz) <= b
        })
}

/// A partner as a cut-off gateway knows it (RP-7 §6.2): its window, and what its last `WELCOME`
/// said of reaching the Internet, if it was ever called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartnerView {
    /// Its window.
    pub window: Window,
    /// Its last `WELCOME`'s `online`; `None` when it was never called.
    pub online: Option<bool>,
}

/// RP-7 §6.2: in the window of `partner`, whether a cut-off gateway sends it its records. Yes,
/// unless its last `WELCOME` said `online` false and another partner whose last said `online`
/// true opens a window within the hour (one open now counts); then it calls only to collect its
/// mail. A partner never called counts as neither.
#[must_use]
pub fn records_to(partner: &str, partners: &[(String, PartnerView)], now: u64) -> bool {
    let online = partners
        .iter()
        .find(|(c, _)| c == partner)
        .and_then(|(_, p)| p.online);
    if online != Some(false) {
        return true;
    }
    !partners
        .iter()
        .any(|(c, p)| c != partner && p.online == Some(true) && p.window.next(now) <= now + HOLD_S)
}

/// The audio Aether HF's signals occupy at each bandwidth, by the wider reading of §97.3(a)(8),
/// hertz: measured in Aether's `core/aetherd/data/occupancy.json`.
const AETHER_AUDIO: [(u64, (u64, u64)); 2] = [(2300, (240, 2760)), (500, (1143, 1857))];

/// The lowest and highest radio frequency a channel's signal occupies (RP-7 §5): on an FM
/// channel, the whole channel; on USB, the dial plus the audio the modem's signal occupies, known
/// here for Aether HF. `None` when it is not known.
#[must_use]
pub fn occupied(dial_hz: u64, mode: &str, modem: &str, bandwidth_hz: u64) -> Option<(u64, u64)> {
    match mode {
        "FM" => Some((dial_hz - bandwidth_hz / 2, dial_hz + bandwidth_hz / 2)),
        "USB" if modem == "aether" => AETHER_AUDIO
            .iter()
            .find(|(bw, _)| *bw == bandwidth_hz)
            .map(|(_, (lo, hi))| (dial_hz + lo, dial_hz + hi)),
        _ => None,
    }
}
