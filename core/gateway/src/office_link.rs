// SPDX-License-Identifier: MIT OR Apache-2.0
//! A radio link between post offices, the gateway's side (RP-5 §7.10, RP-7 §4.5): its post office
//! names it as the gateway that calls another post office's partner gateway, and places a `link`
//! item for each link. The gateway calls in every one of the partner's windows, even with nothing
//! to send, since the partner may hold mail for this post office (decision D5 of the design).

use std::collections::HashMap;

use radiopost::ErrorCode;
use radiopost::base64url;
use radiopost::credential::{self, Trust, flags};
use radiopost::crypto::ContentId;
use radiopost::forwarding::{self, Checked, Forwarded, Proof, Window};
use radiopost::message::Message;
use radiopost::session::Outgoing;
use radiopost::session::gateway::Upstream;
use radiopost::statement::{self, Freshness, Statement};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::forward::{TRIES, TRY_EVERY_S};
use crate::store::Shared;

/// A link as its `link` item gave it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OfficeLink {
    /// The gateway that answers for the other post office.
    pub partner: String,
    /// The partner's channel, hertz.
    pub dial_hz: u64,
    /// When the partner listens.
    pub every_s: u64,
    /// When in each period its window opens.
    pub at_s: u64,
    /// How long its window stays open.
    pub length_s: u64,
    /// The post office that placed it.
    pub by: String,
    /// The fingerprints of the other post office's keys its operator typed (RP-1 §7.6): keys
    /// offered on the air are kept only when one matches.
    pub fingerprints: Vec<String>,
    /// The other post office's keys its own post office holds, base64url.
    pub partner_keys: Vec<String>,
    /// Its own post office's keys, offered on the air (RP-3 §5.1 key 16), base64url.
    pub keys: Vec<String>,
    /// Its own post office's domains.
    pub domains: Vec<String>,
}

impl OfficeLink {
    /// The link a `link` item gives, or `None` for one that removes it (no window, or no
    /// partner).
    #[must_use]
    pub fn from_item(item: &Json, by: &str) -> Option<OfficeLink> {
        let partner = item["partner"].as_str()?.to_ascii_uppercase();
        let w = &item["window"];
        let window = Window::from_json(w)?;
        let dial_hz = w["dial_hz"].as_u64().filter(|d| *d > 0)?;
        let texts = |k: &str| -> Vec<String> {
            item[k]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect()
        };
        (!partner.is_empty()).then(|| OfficeLink {
            partner,
            dial_hz,
            every_s: window.every_s,
            at_s: window.at_s,
            length_s: window.length_s,
            by: by.to_owned(),
            fingerprints: texts("fingerprints"),
            partner_keys: texts("partner_keys"),
            keys: texts("keys"),
            domains: texts("domains"),
        })
    }

    /// The other post office's keys its own post office holds.
    #[must_use]
    pub fn partner_keys(&self) -> Vec<[u8; 32]> {
        decoded(&self.partner_keys)
    }

    /// Its own post office's keys, to offer.
    #[must_use]
    pub fn own_keys(&self) -> Vec<[u8; 32]> {
        decoded(&self.keys)
    }

    /// Its window (RP-7 §5).
    #[must_use]
    pub fn window(&self) -> Window {
        Window {
            every_s: self.every_s,
            at_s: self.at_s,
            length_s: self.length_s,
        }
    }
}

/// Keys in base64url, those that read as 32 bytes.
#[must_use]
pub fn decoded(keys: &[String]) -> Vec<[u8; 32]> {
    keys.iter()
        .filter_map(|k| radiopost::base64url::decode(k)?.try_into().ok())
        .collect()
}

/// A `relay` item's message and air form, when its air form reads as one.
#[must_use]
pub fn relay_message(item: &Json) -> Option<Outgoing> {
    let air = base64url::decode(item["air"].as_str()?)?;
    let message = Message::from_air(&air).ok()?;
    (message.content_id().text() == item["id"].as_str()?).then_some(Outgoing { message, air })
}

/// A `relay` item's session record (RP-5 §5.8 `proof`), the credential whole.
#[must_use]
pub fn relay_proof(item: &Json) -> Option<Proof> {
    let p = &item["proof"];
    let bytes = |k: &str| base64url::decode(p[k].as_str()?);
    let session = crate::station::unhex(p["session"].as_str()?)?;
    Some(Proof {
        credential: Some(bytes("credential")?),
        credential_hash: None,
        statement: bytes("statement")?,
        signature: bytes("signature")?,
        started: p["started"].as_u64()?,
        session: session.try_into().ok()?,
        path: p["path"]
            .as_array()?
            .iter()
            .map(|c| c.as_str().map(str::to_owned))
            .collect::<Option<_>>()?,
        pickups: Vec::new(),
        local: Vec::new(),
    })
}

/// A record as `POST /relayed` takes it (RP-5 §5.10 `proof`).
#[must_use]
pub fn proof_json(checked: &Checked) -> Json {
    let p = &checked.proof;
    json!({
        "credential": base64url::encode(&checked.credential),
        "statement": base64url::encode(&p.statement),
        "signature": base64url::encode(&p.signature),
        "started": p.started,
        "session": radiopost::cbor::hex(&p.session),
        "path": p.path,
    })
}

/// Keys in base64url.
#[must_use]
pub fn encoded(keys: &[[u8; 32]]) -> Vec<String> {
    keys.iter().map(|k| base64url::encode(k)).collect()
}

/// A request to the gateway's own post office with its gateway token (RP-5 §3).
pub trait OwnOffice: Send {
    /// `method` `path` with `body`: the status and the body answered.
    ///
    /// # Errors
    ///
    /// The post office could not be reached.
    fn call(&mut self, method: &str, path: &str, body: &Json) -> Result<(u16, Json), ErrorCode>;
}

impl OwnOffice for crate::upstream::Http {
    fn call(&mut self, method: &str, path: &str, body: &Json) -> Result<(u16, Json), ErrorCode> {
        let (status, answer) = radiopost_api::Http::call(self, method, path, Some(body))?;
        Ok((status, answer.unwrap_or(Json::Null)))
    }
}

/// What its post office said of each message handed in (RP-5 §5.10), by content ID.
pub type Results = HashMap<String, Result<(), ErrorCode>>;

/// The records and messages of `relays` (RP-5 §5.8 `relay` items) as a link session sends them:
/// each record once, each message once.
#[must_use]
pub fn link_outgoing(relays: &[Json]) -> (Vec<Proof>, Vec<Outgoing>) {
    let mut records: Vec<Proof> = Vec::new();
    let mut outbox: Vec<Outgoing> = Vec::new();
    for r in relays {
        let (Some(proof), Some(out)) = (relay_proof(r), relay_message(r)) else {
            continue;
        };
        if !records.iter().any(|p| p.id() == proof.id()) {
            records.push(proof);
        }
        if !outbox
            .iter()
            .any(|o| o.message.content_id() == out.message.content_id())
        {
            outbox.push(out);
        }
    }
    (records, outbox)
}

/// The `relay` items of `relays` the partner took: its record taken (RP-3 `RECEIPT` key 4) and
/// the message listed complete.
#[must_use]
pub fn taken_relays(relays: &[Json], taken: &[[u8; 12]], sent: &[String]) -> Vec<Json> {
    relays
        .iter()
        .filter(|r| {
            relay_proof(r).is_some_and(|p| taken.contains(&p.id()))
                && r["id"]
                    .as_str()
                    .is_some_and(|id| sent.iter().any(|s| s == id))
        })
        .cloned()
        .collect()
}

/// `POST /relayed` by the gateway's road (RP-5 §5.10): the other post office's keys the gateway
/// was offered on the air, and the messages it took, each with its record. Returns each message's
/// result by content ID, and the keys the post office now holds for that post office.
///
/// # Errors
///
/// The post office could not be reached, or refused the request whole.
pub fn post_relayed(
    office: &mut dyn OwnOffice,
    domain: &str,
    keys: &[[u8; 32]],
    messages: &[(Json, Vec<u8>)],
) -> Result<(Results, Vec<[u8; 32]>), ErrorCode> {
    let body = json!({
        "domain": domain,
        "keys": encoded(keys),
        "messages": messages.iter().map(|(proof, air)| json!({
            "air": base64url::encode(air), "proof": proof,
        })).collect::<Vec<_>>(),
    });
    let (status, answer) = office.call("POST", "/relayed", &body)?;
    if status >= 300 {
        return Err(radiopost_api::code_of(Some(&answer)));
    }
    let results = answer["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let id = r["id"].as_str()?.to_owned();
            let result = match r["status"].as_str() {
                Some("accepted" | "duplicate") => Ok(()),
                _ => Err(radiopost_api::code_of(Some(r))),
            };
            Some((id, result))
        })
        .collect();
    let held = answer["partner_keys"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    Ok((results, decoded(&held)))
}

/// `POST /copies/relayed` (RP-5 §5.8): the `relay` items the other side took, then out of the
/// store. Each item's recipients go together.
///
/// # Errors
///
/// The post office could not be reached or refused it: the items stay, to go again.
pub fn hand_back(
    office: &mut dyn OwnOffice,
    store: &Shared,
    taken: &[Json],
) -> Result<(), ErrorCode> {
    if taken.is_empty() {
        return Ok(());
    }
    let delivered: Vec<Json> = taken
        .iter()
        .map(|r| json!({"id": r["id"], "to": r["to"]}))
        .collect();
    let (status, answer) =
        office.call("POST", "/copies/relayed", &json!({"delivered": delivered}))?;
    if status >= 300 {
        return Err(radiopost_api::code_of(Some(&answer)));
    }
    let _ = store.change(|s| s.relays.retain(|r| !taken.contains(r)));
    Ok(())
}

/// The `relay` items for `domain`, in the order placed.
#[must_use]
pub fn relays_for(store: &Shared, domain: &str) -> Vec<Json> {
    store
        .lock()
        .relays
        .iter()
        .filter(|r| {
            r["domain"]
                .as_str()
                .is_some_and(|d| d.eq_ignore_ascii_case(domain))
        })
        .cloned()
        .collect()
}

/// The answering gateway's store for a post office link (RP-7 §4.5): the other post office's
/// gateway calls, and its own post office is asked through `office`. Keys offered on the air go
/// to the post office, which keeps those its operators typed a fingerprint for (RP-1 §7.6); the
/// caller's credential is checked with the keys it then holds. The `relay` items for that post
/// office are its waiting messages; what the caller takes goes back as `POST /copies/relayed`, and
/// the caller's records and messages go in as `POST /relayed`.
pub struct LinkStore {
    office: Box<dyn OwnOffice>,
    store: Shared,
    domain: String,
    link: OfficeLink,
    callsign: String,
    clock: u64,
    trust: Trust,
    held: Vec<[u8; 32]>,
    listed: Vec<Json>,
}

impl LinkStore {
    /// The store for a call from the link to `domain`, answered as `callsign` at `clock`.
    #[must_use]
    pub fn new(
        office: Box<dyn OwnOffice>,
        store: Shared,
        (domain, link): (&str, &OfficeLink),
        callsign: &str,
        clock: u64,
    ) -> LinkStore {
        LinkStore {
            office,
            store,
            domain: domain.to_ascii_lowercase(),
            link: link.clone(),
            callsign: callsign.to_owned(),
            clock,
            trust: Trust::default(),
            held: link.partner_keys(),
            listed: Vec::new(),
        }
    }
}

impl Upstream for LinkStore {
    fn open(&mut self, body: &Json) -> Result<Json, ErrorCode> {
        let offered: Vec<[u8; 32]> = decoded(
            &body["keys"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Json::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        );
        // the post office keeps the keys a typed fingerprint matches and says what it holds
        if let Ok((_, held)) = post_relayed(self.office.as_mut(), &self.domain, &offered, &[]) {
            for key in held {
                if !self.held.contains(&key) {
                    self.held.push(key);
                }
            }
        }
        self.trust = forwarding::trust_with(&Trust::default(), &self.domain, &self.held);
        let field = |k: &str| base64url::decode(body[k].as_str().unwrap_or(""));
        let (Some(raw), Some(sig), Some(cred)) =
            (field("statement"), field("signature"), field("credential"))
        else {
            return Err(ErrorCode::Malformed);
        };
        let stmt = Statement::decode(&raw).ok_or(ErrorCode::Malformed)?;
        let cbody =
            credential::verify(&cred, &self.trust, self.clock, flags::GATEWAY | flags::SEND)
                .map_err(|r| r.code)?;
        if !cbody.domain().eq_ignore_ascii_case(&self.domain) {
            return Err(ErrorCode::NotAuthorized);
        }
        let fresh = Freshness {
            now: self.clock,
            seen: &[],
            challenge: stmt.challenge(),
            sent_nonce: None,
        };
        statement::verify(
            &stmt,
            &sig,
            &cbody,
            statement::Verifier::Gateway(&self.callsign),
            &fresh,
        )?;
        self.listed = relays_for(&self.store, &self.domain)
            .into_iter()
            .filter(|r| relay_message(r).is_some() && relay_proof(r).is_some())
            .collect();
        let waiting: Vec<Json> = self
            .listed
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let out = relay_message(r)?;
                Some(json!({
                    "serial": i + 1,
                    "id": out.message.content_id().text(),
                    "from": out.message.from(),
                    "subject": "",
                    "size": out.air.len(),
                    "priority": 0,
                }))
            })
            .collect();
        Ok(json!({
            "session": format!("link-{}", self.clock),
            "waiting": waiting,
            "more": 0,
            "accept": stmt.messages.iter().map(|m| json!({"id": m.text(), "offset": 0}))
                .collect::<Vec<_>>(),
            "decline": [],
            "keys": self.link.keys,
            "keys_held": !self.held.is_empty(),
            "domains": self.link.domains,
        }))
    }

    fn fetch(&mut self, serial: u64) -> Result<Vec<u8>, ErrorCode> {
        self.relay(serial)
            .and_then(relay_message)
            .map(|o| o.air)
            .ok_or(ErrorCode::UnknownMessage)
    }

    fn link_proof(&mut self, serial: u64) -> Option<Proof> {
        self.relay(serial).and_then(relay_proof)
    }

    fn trust(&mut self) -> Trust {
        self.trust.clone()
    }

    fn take_records(
        &mut self,
        records: &[Forwarded],
    ) -> Result<Vec<Result<(), ErrorCode>>, ErrorCode> {
        let mut out = Vec::new();
        for r in records {
            let proof = proof_json(&r.record);
            let messages: Vec<(Json, Vec<u8>)> = r
                .messages
                .iter()
                .map(|(_, air)| (proof.clone(), air.clone()))
                .collect();
            if messages.is_empty() {
                out.push(Ok(()));
                continue;
            }
            let (results, _) =
                post_relayed(self.office.as_mut(), &self.domain, &self.held, &messages)?;
            // the record is taken when every message of it is
            out.push(
                r.messages
                    .iter()
                    .map(|(id, _)| {
                        results
                            .get(&id.text())
                            .copied()
                            .unwrap_or(Err(ErrorCode::Internal))
                    })
                    .find(Result::is_err)
                    .unwrap_or(Ok(())),
            );
        }
        Ok(out)
    }

    fn hand_in(
        &mut self,
        _messages: &[(ContentId, Vec<u8>)],
    ) -> Result<Vec<Result<(), ErrorCode>>, ErrorCode> {
        // relayed mail is never handed in in the caller's name (RP-7 §4.5)
        Err(ErrorCode::RefusedByPolicy)
    }

    fn picked_up(&mut self, serials: &[u64]) -> Result<(), ErrorCode> {
        let taken: Vec<Json> = serials
            .iter()
            .filter_map(|s| self.relay(*s).cloned())
            .collect();
        hand_back(self.office.as_mut(), &self.store, &taken)
    }

    fn files(&mut self, _asked: &[(u64, Vec<u8>)]) -> Result<(), ErrorCode> {
        Ok(())
    }

    fn close(&mut self) {}
}

impl LinkStore {
    fn relay(&self, serial: u64) -> Option<&Json> {
        let i = usize::try_from(serial).ok()?.checked_sub(1)?;
        self.listed.get(i)
    }
}

/// A call to a partner that [`LinkCaller::due`] says is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDue {
    /// The other post office's domain.
    pub domain: String,
    /// The partner gateway to call.
    pub partner: String,
    /// Its channel, hertz.
    pub dial_hz: u64,
}

/// When a gateway calls its post office's partners: only inside a partner's window, at most
/// [`TRIES`] times in it a minute apart, not on a busy channel, and once a call has gone through,
/// not again in that window. Unlike RP-7 §6.2's forwarding calls, it calls whether or not it is
/// cut off and whether or not it holds mail for the partner.
#[derive(Debug, Default)]
pub struct LinkCaller {
    /// For each domain: the window the tries count in (when it opened), the tries, the last, and
    /// whether one went through.
    tries: HashMap<String, (u64, u32, u64, bool)>,
}

impl LinkCaller {
    /// The link to call now, if any, the first by domain among those due.
    pub fn due<'a>(
        &mut self,
        links: impl IntoIterator<Item = (&'a String, &'a OfficeLink)>,
        now: u64,
        busy: bool,
    ) -> Option<LinkDue> {
        if busy {
            return None;
        }
        for (domain, link) in links {
            let window = link.window();
            if window.every_s == 0 || !window.is_open(now) {
                continue;
            }
            let start = window.next(now);
            let entry = self
                .tries
                .entry(domain.clone())
                .or_insert((start, 0, 0, false));
            if entry.0 != start {
                *entry = (start, 0, 0, false);
            }
            let (_, tries, last, through) = *entry;
            if !through && tries < TRIES && (tries == 0 || now >= last + TRY_EVERY_S) {
                entry.1 += 1;
                entry.2 = now;
                return Some(LinkDue {
                    domain: domain.clone(),
                    partner: link.partner.clone(),
                    dial_hz: link.dial_hz,
                });
            }
        }
        None
    }

    /// How the call went: once it went through, no more calls for that link in this window.
    pub fn called(&mut self, domain: &str, through: bool) {
        if let Some(entry) = self.tries.get_mut(domain) {
            entry.3 |= through;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{LinkCaller, OfficeLink};
    use crate::store::Store;

    /// The partner listens on 7.101 MHz ten minutes into every hour, for fifteen minutes.
    fn store() -> Store {
        let mut store = Store::default();
        let item = json!({"kind": "link", "domain": "field.example", "partner": "n0call-5",
            "window": {"dial_hz": 7_101_000, "every_s": 3600, "at_s": 600, "length_s": 900}});
        store.apply_at("home.example", &[item], None, 0);
        store
    }

    fn due(c: &mut LinkCaller, links: &BTreeMap<String, OfficeLink>, now: u64) -> Option<String> {
        c.due(links, now, false).map(|d| {
            assert_eq!(d.dial_hz, 7_101_000);
            assert_eq!(d.domain, "field.example");
            d.partner
        })
    }

    #[test]
    fn a_link_item_is_kept_and_one_with_no_window_removes_it() {
        let mut store = store();
        let link = &store.office_links["field.example"];
        assert_eq!(link.partner, "N0CALL-5");
        assert_eq!(link.by, "home.example");
        let gone = json!({"kind": "link", "domain": "field.example", "window": null});
        store.apply_at("home.example", &[gone], None, 0);
        assert!(store.office_links.is_empty(), "{:?}", store.office_links);
    }

    #[test]
    fn a_relay_item_is_kept_once() {
        let mut store = store();
        let relay = json!({"kind": "relay", "id": "cid-1", "air": "AAAA",
                           "to": ["bo@field.example"], "domain": "field.example",
                           "partner": "N0CALL-5"});
        store.apply_at("home.example", &[relay.clone(), relay], None, 0);
        assert_eq!(store.relays.len(), 1);
    }

    #[test]
    fn it_calls_only_in_the_partners_window_even_with_nothing_to_send() {
        let store = store();
        assert!(store.relays.is_empty(), "{:?}", store.relays);
        let links = &store.office_links;
        let mut c = LinkCaller::default();
        assert_eq!(due(&mut c, links, 599), None, "before the window");
        assert_eq!(due(&mut c, links, 600).as_deref(), Some("N0CALL-5"));
        assert_eq!(due(&mut c, links, 630), None, "a minute between tries");
        assert_eq!(due(&mut c, links, 660).as_deref(), Some("N0CALL-5"));
        assert_eq!(due(&mut c, links, 720).as_deref(), Some("N0CALL-5"));
        assert_eq!(due(&mut c, links, 780), None, "three tries a window");
        assert_eq!(due(&mut c, links, 1500), None, "after the window");
        assert_eq!(due(&mut c, links, 3600 + 600).as_deref(), Some("N0CALL-5"));
        c.called("field.example", true);
        assert_eq!(due(&mut c, links, 3600 + 700), None, "through: not again");
        assert_eq!(
            c.due(links, 7200 + 600, true),
            None,
            "not on a busy channel"
        );
    }
}
