// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the gateway holds for when the Internet is down (Phase 3), kept in `store.json` in its
//! directory and written whole after each change:
//!
//! * **copies placed ahead** (RP-5 §5.8): each user's waiting mail its post office copied here,
//!   with the air form when it fitted, dropped when picked up elsewhere or when it expires; and
//!   the **forward items** for cut-off gateways (RP-7 §4.1), kept for when partners collect them;
//! * **the post offices it polls**, each with its cursor and whether it places items here;
//! * **the queue** (RP-7 §3.1): a session record for each session it carried while it could not
//!   reach the caller's post office, stored before its `RECEIPT` (RP-3 §5.4), until it is
//!   reported (RP-5 §5.6); and the content IDs it passed on, for 30 days (RP-7 §3.5);
//! * **the key cache** (RP-1 §7.3): each post office's keys and revocation list, and the replay
//!   cache of statements checked offline (RP-1 §6.3);
//! * **partners** (RP-7 §1): for each, the highest forwarding serial received from it, the
//!   credentials it holds, and what its last `WELCOME` said; and the forwarding serials given to
//!   the cut-off gateways this one holds forward items for (RP-7 §4.3).
//!
//! The answering loop and the threads beside it share one [`Shared`] store; the panel reads the
//! file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use radiopost::base64url;
use radiopost::credential::{self, PostOfficeKey, Revocations, Trust};
use radiopost::crypto::ContentId;
use radiopost::forwarding::{Proof, record_id};
use radiopost_postoffice::known::Found;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::station::write;

/// How long a record not reported is kept, and how long a content ID passed on is remembered
/// (RP-7 §3.5, §7).
pub const KEEP_S: u64 = 30 * 86_400;
/// How long a statement checked offline is remembered against replay (RP-1 §6.3).
pub const REPLAY_S: u64 = radiopost::statement::REPLAY_S;

/// A copy placed ahead (RP-5 §5.8).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Copy {
    /// The user it is for.
    pub address: String,
    /// Its serial in the user's mailbox (RP-3 §6.2).
    pub serial: u64,
    /// Its content ID, base32.
    pub id: String,
    /// The sender.
    pub from: String,
    /// The subject.
    pub subject: String,
    /// Its air form's size.
    pub size: u64,
    /// Its priority.
    pub priority: u64,
    /// Its sender is not shown to be licensed (RP-6 §5.1).
    pub third_party: bool,
    /// Its air form, base64url, when it fitted the gateway's `max_air_bytes`.
    pub air: Option<String>,
    /// When it expires.
    pub expires: u64,
    /// The post office that placed it.
    pub by: String,
    /// Picked up here while offline: no longer listed, waiting for the report and the drop.
    pub picked: bool,
}

impl Copy {
    /// The entry an offline session lists (RP-3 §5.2): `held` when there is no air form.
    #[must_use]
    pub fn entry(&self) -> Json {
        json!({"serial": self.serial, "id": self.id, "from": self.from, "subject": self.subject,
               "size": self.size, "priority": self.priority, "held": self.air.is_none(),
               "third_party": self.third_party, "copy": true})
    }
}

/// A message a user handed the gateway while it was cut off, kept for a local user it names
/// (RP-7 §4.4): listed to that user with serial 0 and the flag `local`, and sent by content ID.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Local {
    /// The local user it is kept for.
    pub address: String,
    /// Its content ID, base32.
    pub id: String,
    /// Its air form, base64url, as the sender handed it.
    pub air: String,
    /// The sender.
    pub from: String,
    /// The subject.
    pub subject: String,
    /// Its air form's size.
    pub size: u64,
    /// Its priority.
    pub priority: u64,
    /// When it was kept.
    pub kept: u64,
    /// Picked up here: no longer listed to this user.
    pub picked: bool,
}

impl Local {
    /// The entry an offline session lists (RP-3 §5.2, RP-7 §4.4): serial 0, the flag `local`.
    #[must_use]
    pub fn entry(&self) -> Json {
        json!({"serial": 0, "id": self.id, "from": self.from, "subject": self.subject,
               "size": self.size, "priority": self.priority, "local": true})
    }
}

/// A post office the gateway polls for copies (RP-5 §5.8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Poll {
    /// Its API's base URL.
    pub api: String,
    /// The cursor of the last answer held.
    pub cursor: String,
    /// Its last answer's `placing`.
    pub placing: bool,
    /// When it was last asked, Unix seconds.
    pub asked: u64,
    /// Why the last poll failed, when it did.
    pub error: Option<String>,
}

/// A session carried while the caller's post office could not be reached (RP-7 §3.1), as RP-5
/// §5.6 reports it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// The post office it is reported to: the domain of the statement's address.
    pub domain: String,
    /// The account.
    pub address: String,
    /// The caller's callsign.
    pub operator: String,
    /// The statement's encoding, base64url.
    pub statement: String,
    /// Its signature, base64url.
    pub signature: String,
    /// The caller's credential, base64url.
    pub credential: String,
    /// When the session started, on the gateway's clock.
    pub started: u64,
    /// The gateway's session ID, hex.
    pub gateway_session: String,
    /// The caller's cursor.
    pub cursor: u64,
    /// The messages the caller sent: content ID and air form, base64url.
    pub messages: Vec<(String, String)>,
    /// The serials it picked up from copies.
    pub pickups: Vec<u64>,
    /// The content IDs of the local messages it picked up (RP-7 §4.4), base32.
    pub local_pickups: Vec<String>,
    /// The session is over: the record is whole and may be reported.
    pub done: bool,
    /// Tries at reporting it that failed, and why the last did.
    pub tries: u32,
    /// Why the last try failed.
    pub error: Option<String>,
    /// The gateways that held it, ending with this one (RP-7 §3.1), when it came from a partner
    /// (RP-7 §3.4); empty for a session this gateway carried.
    pub path: Vec<String>,
}

impl Record {
    /// Its ID (RP-7 §3.1): of its statement's encoding.
    #[must_use]
    pub fn id(&self) -> Option<[u8; 12]> {
        base64url::decode(&self.statement).map(|s| record_id(&s))
    }

    /// Its `PROOF` to a partner (RP-7 §3.2), from the gateway `me`: with the credential, or with
    /// its hash alone when `hashed`. A session this gateway carried has the path `[me]`.
    #[must_use]
    pub fn proof(&self, me: &str, hashed: bool) -> Option<Proof> {
        let credential = base64url::decode(&self.credential)?;
        let session: [u8; 8] = crate::station::unhex(&self.gateway_session)?
            .try_into()
            .ok()?;
        Some(Proof {
            credential_hash: hashed.then(|| credential::hash(&credential)),
            credential: (!hashed).then_some(credential),
            statement: base64url::decode(&self.statement)?,
            signature: base64url::decode(&self.signature)?,
            started: self.started,
            session,
            path: if self.path.is_empty() {
                vec![me.to_owned()]
            } else {
                self.path.clone()
            },
            pickups: self.pickups.clone(),
            local: self
                .local_pickups
                .iter()
                .filter_map(|t| ContentId::from_text(t))
                .collect(),
        })
    }

    /// Its entry in `POST /reports` (RP-5 §5.6).
    #[must_use]
    pub fn report(&self) -> Json {
        let mut report = json!({
            "statement": self.statement, "signature": self.signature,
            "credential": self.credential, "started": self.started,
            "gateway_session": self.gateway_session,
            "messages": self.messages.iter()
                .map(|(id, air)| json!({"id": id, "air": air})).collect::<Vec<_>>(),
            "pickups": self.pickups,
        });
        if !self.local_pickups.is_empty() {
            report["local_pickups"] = json!(self.local_pickups);
        }
        if !self.path.is_empty() {
            report["path"] = json!(self.path);
        }
        report
    }

    /// Nothing to report: no message and no pickup.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty() && self.pickups.is_empty() && self.local_pickups.is_empty()
    }
}

/// What the gateway knows of a post office's keys (RP-1 §7.3).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keyed {
    /// Its keys and revocation list, checked.
    pub found: Found,
    /// How it was learned: `dns`, `credential` (the post office of the gateway's own credential,
    /// named in its settings), or `list:<domain>` (named in that post office's list, one hop).
    pub how: String,
    /// When it was last fetched whole.
    pub fetched: u64,
    /// Why the last refresh failed, when it did.
    pub error: Option<String>,
}

/// One report sent, for the panel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reported {
    /// When.
    pub at: u64,
    /// The account.
    pub address: String,
    /// Messages the post office took (`accepted` or `duplicate`).
    pub taken: usize,
    /// Messages it refused.
    pub refused: usize,
    /// Pickups reported.
    pub pickups: usize,
    /// The session refused whole, with this code's name.
    pub code: Option<String>,
}

/// A partner, as the gateway knows it from calling it (RP-7 §1, §2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartnerState {
    /// The highest forwarding serial received from it (RP-7 §2 `cursor`).
    pub cursor: u64,
    /// The hashes of the credentials it holds, hex: those of the records it took, which later
    /// `PROOF`s name by hash (RP-7 §3.2).
    pub holds: Vec<String>,
    /// What its last `WELCOME` said of reaching the Internet (RP-7 §6.2).
    pub online: Option<bool>,
    /// When it was last called, and how that call went.
    pub called: u64,
    /// What the last call came to, for the panel.
    pub said: String,
}

/// What the gateway holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// Copies placed ahead.
    pub copies: Vec<Copy>,
    /// Forward items for cut-off gateways (RP-7 §4.1), held for Phase 4.
    pub forwards: Vec<Json>,
    /// The post offices it polls or has asked, by domain.
    pub polls: BTreeMap<String, Poll>,
    /// Session records not yet reported, oldest first.
    pub records: Vec<Record>,
    /// Content IDs passed on to a post office, and when (RP-7 §3.5).
    pub passed_on: BTreeMap<String, u64>,
    /// Statements checked offline: (address, nonce hex, `time`) (RP-1 §6.3).
    pub replay: Vec<(String, String, u64)>,
    /// The key cache, by domain.
    pub keys: BTreeMap<String, Keyed>,
    /// The last reports sent, newest last.
    pub reported: Vec<Reported>,
    /// Post offices whose users called since the upkeep last looked: their documents fetched when
    /// not held, and asked whether they place copies here (RP-1 §7.3, RP-5 §5.8).
    pub learn: Vec<String>,
    /// When a copy placed ahead last arrived for each address, in lowercase: who its local users
    /// are (RP-7 §4.4).
    pub copies_seen: BTreeMap<String, u64>,
    /// Local messages kept for local users while cut off (RP-7 §4.4).
    pub local: Vec<Local>,
    /// The lists its post offices told it of, by address (RP-5 §5.8): whose mail it keeps for
    /// their local members while cut off, and whose senders alone may write to them (RP-7 §4.4).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub mail_lists: BTreeMap<String, ListHeld>,
    /// Its partners, by callsign (RP-7 §1).
    pub partners: BTreeMap<String, PartnerState>,
    /// The last forwarding serial given to each cut-off gateway's forward items (RP-7 §4.3).
    pub forward_serials: BTreeMap<String, u64>,
    /// The gateway lists of the post offices it knows, checked, by domain (RP-5 §4.4): where its
    /// partners' windows are read (RP-7 §5), kept for when the Internet is down.
    pub lists: BTreeMap<String, Vec<Json>>,
    /// When the lists were last fetched.
    pub lists_fetched: u64,
    /// The channels its first modem scans, as the modem last answered (RP-4 §4.2), the first the
    /// home; empty when it does not scan.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scan_dials: Vec<u64>,
    /// How long a call's tries must keep starting to find the gateway on any of them, as the
    /// modem last answered: what its record publishes on those channels (RP-5 §4.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan_s: Option<u64>,
    /// The channels it is set to scan that it no longer listens on: dials the modem dropped from
    /// the scan, or, once the scan ended, all but the one the radio stays on. Its record leaves
    /// them out (RP-5 §4.4) until a scan of them runs again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scan_left: Vec<u64>,
    /// Its post office's radio links to other post offices, by domain (RP-5 §7.10): the partner
    /// to call and its window, from the last `link` item.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub office_links: BTreeMap<String, crate::office_link::OfficeLink>,
    /// Mail its post office placed for a radio link, waiting for the session (RP-7 §4.5): `relay`
    /// items as they came.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relays: Vec<Json>,
}

fn address_of(item: &Json) -> String {
    item["address"].as_str().unwrap_or("").to_lowercase()
}

/// Reports kept for the panel.
pub const REPORTED_KEPT: usize = 50;

/// The store, shared between the answering loop and the threads beside it.
#[derive(Clone)]
pub struct Shared {
    dir: PathBuf,
    store: Arc<Mutex<Store>>,
}

/// A list the gateway holds (RP-7 §4.4), as its last `list` item gave it (RP-5 §5.8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListHeld {
    /// Addresses that may write to it.
    pub senders: Vec<String>,
    /// Addresses its mail goes to.
    pub members: Vec<String>,
}

impl Store {
    /// The lists it holds, as the session rules take them (RP-7 §4.4).
    #[must_use]
    pub fn lists_held(&self) -> BTreeMap<String, radiopost::session::gateway::HeldList> {
        self.mail_lists
            .iter()
            .map(|(a, l)| {
                let held = radiopost::session::gateway::HeldList {
                    senders: l.senders.clone(),
                    members: l.members.clone(),
                };
                (a.clone(), held)
            })
            .collect()
    }

    /// What a cut-off gateway does with the messages a caller hands it (RP-3 §5.4, RP-7 §3.1,
    /// §4.4), in the session record `key` names: each goes into the record and is kept for the
    /// local users it names, its lists' local members among them; one naming a list its sender may
    /// not write to is refused, as the post office would refuse it (RP-5 §5.4). One result per
    /// message, in order.
    ///
    /// # Errors
    /// `internal` when no record has that key.
    pub fn take_handed_in(
        &mut self,
        key: &(String, u64),
        messages: &[(radiopost::crypto::ContentId, Vec<u8>)],
        now: u64,
    ) -> Result<Vec<Result<(), radiopost::ErrorCode>>, radiopost::ErrorCode> {
        use radiopost::ErrorCode;
        // RP-7 §4.4: who each is kept for, or refused for naming a list its sender may
        // not write to, as the post office would (RP-5 §5.4)
        let lists = self.lists_held();
        let kept: Vec<Result<Vec<String>, ErrorCode>> = messages
            .iter()
            .map(
                |(_, air)| match radiopost::message::Message::from_air(air) {
                    Ok(m) => {
                        radiopost::session::gateway::local_kept(&m, &self.copies_seen, now, &lists)
                    }
                    Err(_) => Ok(Vec::new()),
                },
            )
            .collect();
        let Some(r) = self
            .records
            .iter_mut()
            .find(|r| (r.gateway_session.clone(), r.started) == *key)
        else {
            return Err(ErrorCode::Internal);
        };
        for ((id, air), local) in messages.iter().zip(&kept) {
            if local.is_ok() && !r.messages.iter().any(|(m, _)| *m == id.text()) {
                r.messages.push((id.text(), base64url::encode(air)));
            }
        }
        // RP-7 §4.4: kept for each local user it names as well
        for ((id, air), local) in messages.iter().zip(&kept) {
            let (Ok(local), Ok(message)) = (local, radiopost::message::Message::from_air(air))
            else {
                continue;
            };
            for address in local.clone() {
                if self
                    .local
                    .iter()
                    .any(|l| l.address == address && l.id == id.text())
                {
                    continue;
                }
                self.local.push(crate::store::Local {
                    address,
                    id: id.text(),
                    air: base64url::encode(air),
                    from: message.from().unwrap_or("").to_owned(),
                    subject: message
                        .map()
                        .get(radiopost::message::key::SUBJECT)
                        .and_then(radiopost::cbor::Value::as_text)
                        .unwrap_or("")
                        .to_owned(),
                    size: air.len() as u64,
                    priority: message
                        .map()
                        .get(radiopost::message::key::PRIORITY)
                        .and_then(radiopost::cbor::Value::as_u64)
                        .unwrap_or(0),
                    kept: now,
                    picked: false,
                });
            }
        }
        Ok(kept.into_iter().map(|k| k.map(|_| ())).collect())
    }

    /// `store.json` in `dir`, or an empty store when there is none yet.
    #[must_use]
    pub fn load(dir: &Path) -> Store {
        std::fs::read_to_string(dir.join("store.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Applies one poll's items from the post office of `by` (RP-5 §5.8): copies kept, drops
    /// applied, forward items kept; the copies of at most `users` users. Returns how many copies
    /// were kept and dropped.
    pub fn apply(&mut self, by: &str, items: &[Json], users: Option<u64>) -> (usize, usize) {
        self.apply_at(by, items, users, crate::station::now())
    }

    /// [`Store::apply`] at `now`: a copy kept makes its user local from then (RP-7 §4.4).
    pub fn apply_at(
        &mut self,
        by: &str,
        items: &[Json],
        users: Option<u64>,
        now: u64,
    ) -> (usize, usize) {
        let (mut kept, mut dropped) = (0, 0);
        for item in items {
            let address = item["address"].as_str().unwrap_or("").to_lowercase();
            let serial = item["serial"].as_u64().unwrap_or(0);
            match item["kind"].as_str() {
                Some("copy") => {
                    let id = item["id"].as_str().unwrap_or("").to_owned();
                    if self
                        .copies
                        .iter()
                        .any(|c| c.address == address && c.id == id)
                    {
                        continue;
                    }
                    let holds = self.copies.iter().any(|c| c.address == address);
                    let users_held = self.users().len() as u64;
                    if !holds && users.is_some_and(|n| users_held >= n) {
                        continue; // RP-5 §4.4 `copies.users`: no more users than it said
                    }
                    self.copies.push(Copy {
                        address,
                        serial,
                        id,
                        from: item["from"].as_str().unwrap_or("").to_owned(),
                        subject: item["subject"].as_str().unwrap_or("").to_owned(),
                        size: item["size"].as_u64().unwrap_or(0),
                        priority: item["priority"].as_u64().unwrap_or(0),
                        third_party: item["third_party"].as_bool().unwrap_or(true),
                        air: item["air"].as_str().map(str::to_owned),
                        expires: item["expires"].as_u64().unwrap_or(0),
                        by: by.to_owned(),
                        picked: false,
                    });
                    self.copies_seen.insert(address_of(item), now);
                    kept += 1;
                }
                Some("drop") => {
                    let before = self.copies.len();
                    self.copies
                        .retain(|c| !(c.address == address && c.serial == serial));
                    dropped += before - self.copies.len();
                    self.forwards.retain(|f| {
                        !(f["address"]
                            .as_str()
                            .is_some_and(|a| a.eq_ignore_ascii_case(&address))
                            && f["serial"].as_u64() == Some(serial))
                    });
                }
                Some("list") => {
                    // RP-7 §4.4: the last item for each list, dropped on one with no members
                    let mut held = self.lists_held();
                    radiopost::session::gateway::hold_list(&mut held, item);
                    self.mail_lists = held
                        .into_iter()
                        .map(|(a, l)| {
                            let kept = ListHeld {
                                senders: l.senders,
                                members: l.members,
                            };
                            (a, kept)
                        })
                        .collect();
                }
                Some("forward") => {
                    // numbered with a forwarding serial of its own, per cut-off gateway (§4.3)
                    let gateway = item["gateway"].as_str().unwrap_or("").to_owned();
                    let id = item["id"].as_str().unwrap_or("");
                    let held = self.forwards.iter().any(|f| {
                        f["gateway"].as_str() == Some(gateway.as_str())
                            && f["address"].as_str().map(str::to_lowercase).as_deref()
                                == Some(address.as_str())
                            && f["id"].as_str() == Some(id)
                    });
                    if !held {
                        let n = self.forward_serials.entry(gateway).or_default();
                        *n += 1;
                        let mut item = item.clone();
                        item["fserial"] = json!(*n);
                        self.forwards.push(item);
                    }
                }
                Some(kind @ ("link" | "relay")) if self.office_item(kind, item, by) => kept += 1,
                _ => {}
            }
        }
        (kept, dropped)
    }

    /// A radio link's items (RP-5 §5.8, §7.10): a `link` is the last item for its domain, one with
    /// no window removing it; a `relay` is held once for each `id` and `to`. True when a relay
    /// was kept.
    fn office_item(&mut self, kind: &str, item: &Json, by: &str) -> bool {
        if kind == "link" {
            let domain = item["domain"].as_str().unwrap_or("").to_lowercase();
            match crate::office_link::OfficeLink::from_item(item, by) {
                Some(link) => {
                    self.office_links.insert(domain, link);
                }
                None => {
                    self.office_links.remove(&domain);
                }
            }
            return false;
        }
        let id = item["id"].as_str().unwrap_or("");
        let to = &item["to"];
        let held = self
            .relays
            .iter()
            .any(|r| r["id"].as_str() == Some(id) && &r["to"] == to);
        if held || id.is_empty() {
            return false;
        }
        self.relays.push(item.clone());
        true
    }

    /// Drops what has expired at `now`: copies and forward items past their `expires`, records
    /// unreported after 30 days (said in the returned lines), content IDs passed on more than 30
    /// days ago, and the replay cache's old entries.
    pub fn expire(&mut self, now: u64) -> Vec<String> {
        self.copies.retain(|c| c.expires == 0 || c.expires > now);
        self.forwards
            .retain(|f| f["expires"].as_u64().is_none_or(|e| e > now));
        let mut said = Vec::new();
        self.records.retain(|r| {
            let old = now.saturating_sub(r.started) >= KEEP_S;
            if old {
                said.push(format!(
                    "dropped the session record of {} from {}: not reported in 30 days ({})",
                    r.operator,
                    r.started,
                    r.error
                        .as_deref()
                        .unwrap_or("its post office was not reached")
                ));
            }
            !old
        });
        self.passed_on
            .retain(|_, at| now.saturating_sub(*at) < KEEP_S);
        // a local user is one with a copy in the last 30 days; what was kept for them goes after
        // as long as a record is kept (RP-7 §4.4)
        self.copies_seen
            .retain(|_, at| now.saturating_sub(*at) < radiopost::session::gateway::LOCAL_FOR_S);
        self.local.retain(|l| now.saturating_sub(l.kept) < KEEP_S);
        self.replay
            .retain(|(_, _, t)| now.saturating_sub(*t) < REPLAY_S);
        said
    }

    /// The forward items held for the cut-off gateway `gateway` with forwarding serials above
    /// `cursor`, in order (RP-7 §4.3).
    #[must_use]
    pub fn forwards_for(&self, gateway: &str, cursor: u64) -> Vec<Json> {
        let mut out: Vec<Json> = self
            .forwards
            .iter()
            .filter(|f| f["gateway"].as_str() == Some(gateway))
            .filter(|f| f["fserial"].as_u64().is_some_and(|n| n > cursor))
            .cloned()
            .collect();
        out.sort_by_key(|f| f["fserial"].as_u64());
        out
    }

    /// A gateway's record from the lists it holds (RP-5 §4.4): its own post office's (`own`)
    /// first, then the others'; `None` for one no list names, or an ambiguous one.
    #[must_use]
    pub fn record_of(&self, own: &str, callsign: &str) -> Option<Json> {
        let home = self.lists.get(own).cloned().unwrap_or_default();
        let others: Vec<(String, Vec<Json>)> = self
            .lists
            .iter()
            .filter(|(d, _)| d.as_str() != own)
            .map(|(d, l)| (d.clone(), l.clone()))
            .collect();
        let merged = radiopost::gateway_list::merge(own, &home, &others);
        if merged.ambiguous.iter().any(|c| c == callsign) {
            return None;
        }
        merged
            .gateways
            .into_iter()
            .find(|r| r["callsign"].as_str() == Some(callsign))
    }

    /// The users it holds copies for.
    #[must_use]
    pub fn users(&self) -> Vec<String> {
        let mut users: Vec<String> = self.copies.iter().map(|c| c.address.clone()).collect();
        users.sort();
        users.dedup();
        users
    }

    /// The local messages an offline session lists for `address`: not picked up here, in the
    /// order kept (RP-7 §4.4).
    #[must_use]
    pub fn local_for(&self, address: &str) -> Vec<Local> {
        self.local
            .iter()
            .filter(|l| l.address.eq_ignore_ascii_case(address) && !l.picked)
            .cloned()
            .collect()
    }

    /// The copies an offline session lists for `address`: not picked up here, oldest serial
    /// first.
    #[must_use]
    pub fn copies_for(&self, address: &str) -> Vec<Copy> {
        let mut out: Vec<Copy> = self
            .copies
            .iter()
            .filter(|c| c.address.eq_ignore_ascii_case(address) && !c.picked)
            .cloned()
            .collect();
        out.sort_by_key(|c| (std::cmp::Reverse(c.priority), c.serial));
        out
    }

    /// Whether a content ID is in the queue, or was passed on in the last 30 days (RP-7 §3.6).
    #[must_use]
    pub fn has(&self, id: &str, now: u64) -> bool {
        self.records
            .iter()
            .any(|r| r.messages.iter().any(|(m, _)| m == id))
            || self
                .passed_on
                .get(id)
                .is_some_and(|at| now.saturating_sub(*at) < KEEP_S)
    }

    /// The post offices' keys and revocation lists it holds that RP-1 §7.3 lets it trust while
    /// offline: those learned from DNS or its own credential, and one hop of their lists; never
    /// one its operator blocked, and only those it named when it named any.
    #[must_use]
    pub fn trust(&self, blocked: &[String], only: Option<&[String]>) -> Trust {
        let found: BTreeMap<String, radiopost::dns::Found> = self
            .keys
            .iter()
            .map(|(d, k)| {
                let how = match k.how.strip_prefix("list:") {
                    Some(by) => radiopost::dns::Found::ListOf(by.to_owned()),
                    None => radiopost::dns::Found::Dns,
                };
                (d.clone(), how)
            })
            .collect();
        let mut trust = Trust::default();
        for (domain, keyed) in &self.keys {
            if !radiopost::dns::trusts(domain, &found, blocked, only) {
                continue;
            }
            let keys: Vec<PostOfficeKey> = keyed.found.trust_keys();
            trust.keys.insert(domain.clone(), keys);
            let r: Revocations = keyed.found.revocations();
            trust.revoked.insert(domain.clone(), r);
        }
        trust
    }

    /// The content IDs of the messages in the queue, base32.
    #[must_use]
    pub fn queued_ids(&self) -> Vec<String> {
        self.records
            .iter()
            .flat_map(|r| r.messages.iter().map(|(id, _)| id.clone()))
            .collect()
    }
}

impl Shared {
    /// The store of the gateway in `dir`, loaded.
    #[must_use]
    pub fn open(dir: &Path) -> Shared {
        Shared {
            dir: dir.to_owned(),
            store: Arc::new(Mutex::new(Store::load(dir))),
        }
    }

    /// The store, locked.
    pub fn lock(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the store whole.
    ///
    /// # Errors
    ///
    /// It could not be written.
    pub fn save(&self, store: &Store) -> Result<(), String> {
        let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
        write(&self.dir, "store.json", &text)
    }

    /// Changes the store and writes it, in one lock.
    ///
    /// # Errors
    ///
    /// It could not be written: what changed is kept in memory only.
    pub fn change<T>(&self, f: impl FnOnce(&mut Store) -> T) -> Result<T, String> {
        let mut store = self.lock();
        let out = f(&mut store);
        self.save(&store)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Record, Store};

    /// RP-7 §3.6, against `vectors/queued.json`: a cut-off gateway declines an offer
    /// `already-have` while it is in the queue, and for 30 days after it was passed on.
    #[test]
    fn answers_offers_as_the_vectors_say() {
        let v: Value =
            serde_json::from_str(include_str!("../../../vectors/queued.json")).expect("JSON");
        for c in v["answer_cases"].as_array().expect("answer_cases") {
            let text = |hex: &str| {
                let bytes: Vec<u8> = crate::station::unhex(hex).expect("hex");
                radiopost::ContentId::from_slice(&bytes)
                    .expect("an id")
                    .text()
            };
            let mut s = Store::default();
            for q in c["queue_hex"].as_array().expect("queue") {
                s.records.push(Record {
                    messages: vec![(text(q.as_str().expect("hex")), String::new())],
                    ..Record::default()
                });
            }
            for (hex, at) in c["passed_on"].as_object().expect("passed_on") {
                s.passed_on.insert(text(hex), at.as_u64().expect("when"));
            }
            let offer = text(c["offer_hex"].as_str().expect("offer"));
            let got = if s.has(&offer, c["now"].as_u64().expect("now")) {
                "already-have"
            } else {
                "accept"
            };
            assert_eq!(got, c["expect"].as_str().expect("expect"), "{}", c["what"]);
        }
    }

    #[test]
    fn copies_are_kept_dropped_and_limited_to_their_users() {
        let mut s = Store::default();
        let copy = |address: &str, serial: u64, id: &str| {
            json!({"kind": "copy", "address": address, "serial": serial, "id": id,
                   "from": "maria@example.com", "subject": "Hola", "size": 10, "priority": 0,
                   "third_party": true, "expires": 1000})
        };
        let (kept, _) = s.apply(
            "radiopost.org",
            &[
                copy("a@radiopost.org", 1, "aa"),
                copy("b@radiopost.org", 1, "bb"),
                copy("a@radiopost.org", 2, "ac"),
                copy("a@radiopost.org", 2, "ac"),
            ],
            Some(1),
        );
        assert_eq!(
            kept, 2,
            "the second user is over the limit, the repeat is held"
        );
        assert_eq!(s.users(), ["a@radiopost.org"]);
        assert!(s.copies_for("a@radiopost.org")[0].air.is_none());
        assert_eq!(s.copies_for("A@radiopost.org").len(), 2);
        let (_, dropped) = s.apply(
            "radiopost.org",
            &[json!({"kind": "drop", "address": "a@radiopost.org", "serial": 1})],
            Some(1),
        );
        assert_eq!(dropped, 1);
        s.expire(999);
        assert_eq!(s.copies.len(), 1);
        s.expire(1000);
        assert!(s.copies.is_empty(), "expired");
    }
}
