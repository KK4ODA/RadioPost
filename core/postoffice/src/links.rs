// SPDX-License-Identifier: MIT OR Apache-2.0
//! Radio links between post offices (RP-5 §7.10, RP-7 §4.5): mail for another post office's
//! domain goes over the Internet first, and by radio once it has waited [`RADIO_AFTER_S`].
//!
//! An operator sets a link at the desk (*Settings, Radio links*) or on the operator's port: the
//! other post office's domain, which must be known (RP-1 §7.5, §7.6), the partner gateway that
//! answers for it, the partner's window (RP-7 §5), typed from the other operator's card, and this
//! post office's own gateway, registered here, which makes the call. A link is placed at the own
//! gateway as a `link` item (RP-5 §5.8), so the gateway knows when to call even with nothing to
//! send; recipients at the domain that are still in *Mail out* after [`RADIO_AFTER_S`] are taken
//! out of it and placed there as a `relay` item. What a `relay` item carries waits in
//! [`State::relayed`](crate::office::State) until the session hands it over.

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use radiopost::cbor::Value;
use radiopost::forwarding;
use radiopost::message::{Message, key};
use radiopost::{ErrorCode, base64url};

use crate::office::{PostOffice, Response, problem, refused};

/// How long mail for a linked domain waits for the Internet before it goes by radio: 15 minutes
/// (decision D4 of the design; the same as RP-7 §4.1's cut-off).
pub const RADIO_AFTER_S: u64 = 900;

/// When a partner listens (RP-7 §5): a dial, and a window that opens `at_s` into each period of
/// `every_s` and stays open `length_s`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinkWindow {
    /// The dial frequency, hertz.
    pub dial_hz: u64,
    /// How often it opens, seconds.
    pub every_s: u64,
    /// When in each period it opens, seconds.
    pub at_s: u64,
    /// How long it stays open, seconds.
    pub length_s: u64,
}

impl LinkWindow {
    /// Its JSON for a `link` item: RP-7 §5's window with its channel.
    #[must_use]
    pub fn json(&self) -> Json {
        json!({"dial_hz": self.dial_hz, "every_s": self.every_s, "at_s": self.at_s,
               "length_s": self.length_s})
    }
}

/// A radio link to another post office.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioLink {
    /// The other post office's domain, in lowercase.
    pub domain: String,
    /// The gateway that answers for it, which this post office's gateway calls.
    pub partner: String,
    /// When the partner listens.
    pub window: LinkWindow,
    /// This post office's own gateway, registered here, that makes the call.
    pub gateway: String,
}

/// Recipients taken out of *Mail out* and placed at the own gateway, waiting for the session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Relayed {
    /// The message's content ID.
    pub id: String,
    /// The recipients it carries, all at `domain`.
    pub to: Vec<String>,
    /// The linked domain.
    pub domain: String,
    /// The gateway it was placed at.
    pub gateway: String,
    /// The partner it goes to.
    pub partner: String,
    /// When it was placed, Unix seconds.
    pub placed: u64,
}

fn number(body: &Json, key: &str) -> Option<u64> {
    body.get(key).and_then(Json::as_u64)
}

fn callsign_of(body: &Json, key: &str) -> String {
    body.get(key)
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase()
}

impl PostOffice {
    /// The radio links, as the desk and the operator's port show them, each with the mail that
    /// waits for it.
    #[must_use]
    pub fn radio_links_view(&self) -> Json {
        let links: Vec<Json> = self
            .state
            .radio_links
            .iter()
            .map(|l| {
                let waiting = self
                    .state
                    .relayed
                    .iter()
                    .filter(|r| r.domain == l.domain)
                    .map(|r| r.to.len())
                    .sum::<usize>();
                let mut shown = serde_json::to_value(l).unwrap_or_default();
                shown["waiting"] = json!(waiting);
                shown
            })
            .collect();
        json!({"radio_links": links, "relayed": self.state.relayed})
    }

    /// Sets a radio link whole by its domain, or removes it (`{"remove": domain}`): the links
    /// after, or the HTTP status and why not.
    ///
    /// # Errors
    ///
    /// `400` when the domain is this post office's own or not known, the partner or the gateway
    /// is no callsign, the gateway is not registered here, or the window is no window.
    pub fn set_radio_link(&mut self, body: &Json) -> Result<Json, (u16, String)> {
        if let Some(domain) = body.get("remove").and_then(Json::as_str) {
            let domain = domain.trim().to_ascii_lowercase();
            self.state.radio_links.retain(|l| l.domain != domain);
            self.place_links();
            return Ok(self.radio_links_view());
        }
        let domain = body
            .get("domain")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if domain.is_empty() || self.config.domains.contains(&domain) {
            return Err((400, "a link names another post office's domain".into()));
        }
        if !self.config.trust.keys.contains_key(&domain) {
            return Err((
                400,
                format!("{domain} is not known: know it first, by DNS or by fingerprint"),
            ));
        }
        let partner = callsign_of(body, "partner");
        if !radiopost::callsign::valid(&partner) {
            return Err((400, "the partner is a gateway's callsign".into()));
        }
        let gateway = callsign_of(body, "gateway");
        if !self.state.gateways.contains_key(&gateway) {
            return Err((
                400,
                format!("{gateway:?} is no gateway registered here: register it first"),
            ));
        }
        if gateway == partner {
            return Err((400, "the partner is the other post office's gateway".into()));
        }
        let window = LinkWindow {
            dial_hz: number(body, "dial_hz").unwrap_or(0),
            every_s: number(body, "every_s").unwrap_or(0),
            at_s: number(body, "at_s").unwrap_or(0),
            length_s: number(body, "length_s").unwrap_or(0),
        };
        if window.dial_hz == 0
            || window.every_s == 0
            || window.length_s == 0
            || window.length_s > window.every_s
            || window.at_s >= window.every_s
        {
            return Err((
                400,
                "a window has a dial, and opens inside its period for no longer than it".into(),
            ));
        }
        self.state.radio_links.retain(|l| l.domain != domain);
        self.state.radio_links.push(RadioLink {
            domain,
            partner,
            window,
            gateway,
        });
        self.state
            .radio_links
            .sort_by(|a, b| a.domain.cmp(&b.domain));
        self.place_links();
        Ok(self.radio_links_view())
    }

    /// Whether a link names `callsign` as this post office's gateway: then it places items there
    /// (RP-5 §5.8).
    pub(crate) fn links_place_at(&self, callsign: &str) -> bool {
        self.state.radio_links.iter().any(|l| l.gateway == callsign)
    }

    /// RP-5 §5.8: each link's gateway told of it, once a link changes; a gateway no link names
    /// any more is told each link it held is gone (a `link` item with no window).
    pub(crate) fn place_links(&mut self) {
        let mut wanted: Vec<(String, String, Json)> = Vec::new();
        let trust = self.trust();
        let own: Vec<String> = vec![base64url::encode(
            &self.config.key.verifying_key().to_bytes(),
        )];
        for l in &self.state.radio_links {
            // what the gateway needs on the air (RP-3 §5.1, §5.2 keys 16 and 17): the keys this
            // post office holds for the other, the fingerprints its operator typed to check
            // offered ones with, its own key to offer, and its own domains
            let held: Vec<String> = trust
                .keys
                .get(&l.domain)
                .into_iter()
                .flatten()
                .map(|k| base64url::encode(&k.public))
                .collect();
            let item = json!({"kind": "link", "domain": l.domain, "partner": l.partner,
                              "window": l.window.json(),
                              "fingerprints": self.fingerprints_of(&l.domain),
                              "partner_keys": held, "keys": own,
                              "domains": self.config.domains});
            wanted.push((l.gateway.clone(), l.domain.clone(), item));
        }
        let mut gone: Vec<(String, String)> = Vec::new();
        for (gateway, held) in &self.state.links_placed {
            for domain in held.keys() {
                if !wanted.iter().any(|(g, d, _)| g == gateway && d == domain) {
                    gone.push((gateway.clone(), domain.clone()));
                }
            }
        }
        for (gateway, domain) in gone {
            let item = json!({"kind": "link", "domain": domain, "window": null});
            self.state
                .copies
                .entry(gateway.clone())
                .or_default()
                .push(item);
            if let Some(held) = self.state.links_placed.get_mut(&gateway) {
                held.remove(&domain);
            }
        }
        self.state.links_placed.retain(|_, held| !held.is_empty());
        for (gateway, domain, item) in wanted {
            let before = self
                .state
                .links_placed
                .get(&gateway)
                .and_then(|h| h.get(&domain));
            if before != Some(&item) {
                self.state
                    .copies
                    .entry(gateway.clone())
                    .or_default()
                    .push(item.clone());
                self.state
                    .links_placed
                    .entry(gateway)
                    .or_default()
                    .insert(domain, item);
            }
        }
    }

    /// Decision D4: a recipient at a linked domain still in *Mail out* [`RADIO_AFTER_S`] after
    /// its message was queued, and not held by an operator, is also placed at the link's gateway
    /// in a `relay` item, with the sender's proof. It stays in *Mail out*, which goes on trying
    /// the Internet: whichever road delivers it first takes it out of both
    /// ([`PostOffice::relayed_delivered`]). Only a message that came with its sender's proof
    /// (`route`, RP-6 §4) goes by radio: a list's copy of an email (RP-6 §2.7) and an email from a
    /// mail program stay.
    pub(crate) fn place_relays(&mut self) {
        if self.state.radio_links.is_empty() {
            return;
        }
        let now = self.now();
        let links = self.state.radio_links.clone();
        let mut placed: Vec<(RadioLink, String, String, Json, Vec<String>)> = Vec::new();
        for item in &self.state.outgoing {
            if item.held || item.email.is_some() || now < item.queued + RADIO_AFTER_S {
                continue;
            }
            let Some(route) = &item.route else {
                continue;
            };
            for link in &links {
                let by_radio: Vec<String> = item
                    .to
                    .iter()
                    .filter(|r| crate::mail::domain_of(r) == link.domain)
                    .filter(|r| {
                        !self
                            .state
                            .relayed
                            .iter()
                            .any(|p| p.id == item.id && p.to.contains(r))
                    })
                    .cloned()
                    .collect();
                if by_radio.is_empty() {
                    continue;
                }
                let proof = json!({"credential": route.credential, "statement": route.statement,
                                   "signature": route.signature, "started": route.started,
                                   "session": route.session, "path": route.gateways});
                placed.push((
                    link.clone(),
                    item.id.clone(),
                    item.air.clone(),
                    proof,
                    by_radio,
                ));
            }
        }
        for (link, id, air, proof, to) in placed {
            self.state
                .copies
                .entry(link.gateway.clone())
                .or_default()
                .push(
                    json!({"kind": "relay", "id": id, "air": air, "to": to, "proof": proof,
                             "domain": link.domain, "partner": link.partner}),
                );
            self.state.relayed.push(Relayed {
                id,
                to,
                domain: link.domain,
                gateway: link.gateway,
                partner: link.partner,
                placed: now,
            });
        }
    }

    /// RP-5 §5.10, `POST /relayed`: messages another post office's users sent, each with its
    /// sender's session record, handed in by this post office's gateway from a post office link
    /// (RP-7 §4.5). Each is checked as RP-7 §3.3 and §4.5 say, then filed for this post
    /// office's accounts that it names, once: a content ID filed before, by either road, is
    /// `duplicate`.
    pub(crate) fn relayed(&mut self, body: &Json) -> Response {
        self.relayed_from(body, None)
    }

    /// RP-5 §5.10 over the Internet: `POST /relayed` with `Authorization: RadioPost-JWS <jws>`,
    /// a JWS over the body's SHA-256 (hex) and the time, signed by a key this post office holds
    /// for the sending post office (RP-1 §7.5). `raw` is the body as it came. Each message's
    /// credential must be the signer's: a post office hands on only its own users' mail.
    pub fn relayed_signed(&mut self, now: u64, jws: &str, raw: &[u8]) -> Response {
        self.at(now);
        self.sweep();
        let Some((signer, payload)) = self.signed_by(jws) else {
            return problem(ErrorCode::NotAuthorized, Some(401));
        };
        let digest = radiopost::cbor::hex(&radiopost::crypto::sha256(raw));
        if payload.get("sha256").and_then(Json::as_str) != Some(digest.as_str()) {
            return problem(ErrorCode::NotAuthorized, Some(401));
        }
        let Some(time) = payload.get("time").and_then(Json::as_u64) else {
            return problem(ErrorCode::Malformed, None);
        };
        if time.abs_diff(now) > radiopost::statement::TIME_WINDOW_S {
            return problem(ErrorCode::TimeSkew, None);
        }
        let Ok(body) = serde_json::from_slice::<Json>(raw) else {
            return problem(ErrorCode::Malformed, None);
        };
        self.relayed_from(&body, Some(&signer))
    }

    /// The known post office whose key signed `jws`, and its payload. Its own domains are not
    /// among them.
    fn signed_by(&self, jws: &str) -> Option<(String, Json)> {
        let trust = self.trust();
        for (domain, keys) in &trust.keys {
            if self.config.domains.contains(domain) {
                continue;
            }
            let by_kid: std::collections::HashMap<String, [u8; 32]> = keys
                .iter()
                .filter(|k| k.not_before <= self.now() && self.now() <= k.not_after)
                .map(|k| {
                    (
                        radiopost::cbor::hex(&radiopost::crypto::kid(&k.public)),
                        k.public,
                    )
                })
                .collect();
            if let Ok(payload) = radiopost::jws::verify(jws, &by_kid) {
                return Some((domain.clone(), payload));
            }
        }
        None
    }

    fn relayed_from(&mut self, body: &Json, signer: Option<&str>) -> Response {
        let trust = self.trust();
        let domains = self.config.domains.clone();
        let mut results = Vec::new();
        for item in body
            .get("messages")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            let air = item
                .get("air")
                .and_then(Json::as_str)
                .and_then(base64url::decode)
                .unwrap_or_default();
            let message = Message::from_air(&air).ok();
            let id = message
                .as_ref()
                .map(|m| m.content_id().text())
                .unwrap_or_default();
            let Some(proof) = relayed_proof(item.get("proof")) else {
                results.push(refused(&id, ErrorCode::Malformed, "no proof of its sender"));
                continue;
            };
            let sender = proof_sender(&proof);
            let verdict = forwarding::check_link_proof(&proof, &sender, "", &trust, true).and_then(
                |checked| {
                    if signer.is_some_and(|d| !checked.body.domain().eq_ignore_ascii_case(d)) {
                        return Err(ErrorCode::NotAuthorized);
                    }
                    let message = message.as_ref().ok_or(ErrorCode::Malformed)?;
                    forwarding::check_link_message(message, &checked.statement, &domains)
                },
            );
            if let Err(code) = verdict {
                results.push(refused(
                    &id,
                    code,
                    "its sender's proof does not cover it here",
                ));
                continue;
            }
            let Some(message) = message else { continue };
            match self.file_relayed(&message) {
                Some(status) => results.push(json!({"id": id, "status": status})),
                None => results.push(refused(
                    &id,
                    ErrorCode::RefusedByPolicy,
                    "for no account here",
                )),
            }
        }
        let mut answer = json!({"results": results});
        // its gateway's road: the keys it now holds for the other post office, which the gateway
        // checks that post office's gateway's credential with (RP-7 §4.5)
        if signer.is_none()
            && let Some(domain) = body.get("domain").and_then(Json::as_str)
        {
            let domain = domain.to_ascii_lowercase();
            let held: Vec<String> = trust
                .keys
                .get(&domain)
                .into_iter()
                .flatten()
                .map(|k| base64url::encode(&k.public))
                .collect();
            answer["partner_keys"] = json!(held);
        }
        Response::ok(200, answer)
    }

    /// Filed for each account here that `message` names and whose mailbox does not hold it yet:
    /// `duplicate` when every one does, as when it came by email first (RP-6 §4); None when it
    /// names none.
    fn file_relayed(&mut self, message: &Message) -> Option<&'static str> {
        let id = message.content_id().text();
        let mut own: Vec<String> = Vec::new();
        // its accounts are all at its own domains: a Gmail address is no account here
        for address in message.recipients() {
            let address = radiopost::address::lowercase(address);
            if !own.contains(&address) && self.is_account(&address) {
                own.push(address);
            }
        }
        if own.is_empty() {
            return None;
        }
        let fresh: Vec<String> = own.into_iter().filter(|a| !self.holds(a, &id)).collect();
        if fresh.is_empty() {
            return Some("duplicate");
        }
        let air = crate::air_form(message, self.config.compress);
        let field = |k| message.map().get(k);
        let subject = field(key::SUBJECT)
            .and_then(Value::as_text)
            .unwrap_or("")
            .to_owned();
        let priority = field(key::PRIORITY).and_then(Value::as_u64).unwrap_or(0);
        let from = message.from().unwrap_or("").to_owned();
        for address in fresh {
            let serial = self.next_mailbox_serial(&address);
            // a RadioPost user's own mail: its sender is licensed (RP-6 §5.1)
            self.deliver(&address, serial, &air, &from, &subject, priority, false);
        }
        Some("accepted")
    }

    /// RP-5 §5.8, `POST /copies/relayed`: the `relay` items the other post office's gateway took
    /// in a post office link, for these recipients, handed back by the gateway they were placed
    /// at. Each recipient is out of *Mail out* and of what it relays; one it does not relay
    /// through that gateway is passed over.
    pub(crate) fn copies_relayed(&mut self, gateway: &str, body: &Json) -> Response {
        for d in body
            .get("delivered")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
        {
            let id = d.get("id").and_then(Json::as_str).unwrap_or("");
            let to: Vec<String> = d
                .get("to")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(Json::as_str)
                .filter(|t| {
                    self.state.relayed.iter().any(|r| {
                        r.id == id
                            && r.gateway == gateway
                            && r.to.iter().any(|a| radiopost::address::same(a, t))
                    })
                })
                .map(str::to_owned)
                .collect();
            if !to.is_empty() {
                self.relayed_delivered(id, &to);
            }
        }
        Response::empty()
    }

    /// Whether an account's mailbox holds message `id` (its content ID's text) already.
    #[must_use]
    pub fn holds(&self, address: &str, id: &str) -> bool {
        let address = radiopost::address::lowercase(address);
        self.state
            .mailboxes
            .get(&address)
            .is_some_and(|b| b.iter().any(|w| w.id == id))
    }

    /// Recipients of message `id` delivered by either road: out of *Mail out* and out of
    /// [`State::relayed`](crate::office::State). Others stay.
    pub fn relayed_delivered(&mut self, id: &str, to: &[String]) {
        let same = |a: &String| to.iter().any(|b| radiopost::address::same(a, b));
        for item in self.state.outgoing.iter_mut().filter(|o| o.id == id) {
            item.to.retain(|r| !same(r));
        }
        self.state.outgoing.retain(|o| !o.to.is_empty());
        for r in self.state.relayed.iter_mut().filter(|r| r.id == id) {
            r.to.retain(|t| !same(t));
        }
        self.state.relayed.retain(|r| !r.to.is_empty());
    }
}

/// A relayed message's `proof` (RP-5 §5.10) as RP-7 §3.2's keys 1 to 6, the form `MSG` key 7
/// carries (RP-3 §5.5). None when a member is missing or of the wrong type.
fn relayed_proof(given: Option<&Json>) -> Option<Value> {
    let given = given?.as_object()?;
    let bytes = |k: &str| base64url::decode(given.get(k).and_then(Json::as_str).unwrap_or(""));
    let started = given.get("started")?.as_u64()?;
    let session = crate::known::unhex(given.get("session")?.as_str()?)?;
    let path: Vec<Value> = given
        .get("path")?
        .as_array()?
        .iter()
        .map(|c| c.as_str().map(Value::text))
        .collect::<Option<_>>()?;
    Some(Value::int_map(vec![
        (1, Value::bytes(&bytes("credential")?)),
        (2, Value::bytes(&bytes("statement")?)),
        (3, Value::bytes(&bytes("signature")?)),
        (4, Value::Uint(started)),
        (5, Value::bytes(&session)),
        (6, Value::Array(path)),
    ]))
}

/// The last callsign of a proof's path: who handed the record on (RP-7 §3.3 step 3).
fn proof_sender(proof: &Value) -> String {
    proof
        .get(6)
        .and_then(Value::as_array)
        .and_then(|p| p.last())
        .and_then(Value::as_text)
        .unwrap_or("")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ed25519_dalek::SigningKey;
    use radiopost::credential::{PostOfficeKey, Trust};
    use serde_json::{Value as Json, json};

    use crate::office::{Config, Outgoing, PostOffice, Route, State};

    use super::RADIO_AFTER_S;

    fn office() -> PostOffice {
        let key = SigningKey::from_bytes(&[7; 32]);
        let mut keys = HashMap::new();
        let other = PostOfficeKey {
            public: SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes(),
            not_before: 0,
            not_after: u64::MAX,
        };
        keys.insert("field.example".to_owned(), vec![other]);
        let config = Config {
            domains: vec!["home.example".into()],
            base_url: "http://127.0.0.1:1/rp/v1".into(),
            key,
            trust: Trust {
                keys,
                revoked: HashMap::new(),
            },
            operators: vec!["KK4ODA".into()],
            applications_open: false,
            device_grants: false,
            automatic_approval: false,
            compress: false,
            mail_server: false,
        };
        let mut state = State::default();
        state
            .gateways
            .insert("KK4ODA-1".into(), json!({"callsign": "KK4ODA-1"}));
        PostOffice::new(config, state, Box::new(|_, n| vec![0; n]))
    }

    fn route() -> Route {
        Route {
            operator: "KK4ODA".into(),
            gateways: vec!["KK4ODA-1".into()],
            started: 900,
            session: "0011223344556677".into(),
            credential: "Y3JlZA".into(),
            statement: "c3RtdA".into(),
            signature: "c2ln".into(),
        }
    }

    fn link() -> Json {
        json!({"domain": "Field.Example", "partner": "n0call-5", "gateway": "kk4oda-1",
               "dial_hz": 7_101_000, "every_s": 3600, "at_s": 600, "length_s": 900})
    }

    fn items(office: &PostOffice, kind: &str) -> Vec<Json> {
        office
            .state
            .copies
            .get("KK4ODA-1")
            .into_iter()
            .flatten()
            .filter(|i| i["kind"] == kind)
            .cloned()
            .collect()
    }

    #[test]
    fn a_link_is_refused_without_a_known_domain_a_registered_gateway_or_a_window() {
        let mut o = office();
        let mut bad = link();
        bad["domain"] = json!("stranger.example");
        assert_eq!(o.set_radio_link(&bad).map_err(|e| e.0), Err(400));
        let mut bad = link();
        bad["domain"] = json!("home.example");
        assert_eq!(o.set_radio_link(&bad).map_err(|e| e.0), Err(400));
        let mut bad = link();
        bad["gateway"] = json!("W1AW-1");
        assert_eq!(o.set_radio_link(&bad).map_err(|e| e.0), Err(400));
        let mut bad = link();
        bad["length_s"] = json!(4000);
        assert_eq!(o.set_radio_link(&bad).map_err(|e| e.0), Err(400));
        let mut bad = link();
        bad["dial_hz"] = json!(0);
        assert_eq!(o.set_radio_link(&bad).map_err(|e| e.0), Err(400));
        assert!(o.state.radio_links.is_empty(), "{:?}", o.state.radio_links);
        assert!(items(&o, "link").is_empty(), "{:?}", items(&o, "link"));
    }

    #[test]
    fn the_gateway_is_told_of_a_link_once_and_of_its_removal() {
        let mut o = office();
        o.set_radio_link(&link()).expect("a link");
        assert_eq!(o.state.radio_links[0].domain, "field.example");
        assert_eq!(o.state.radio_links[0].partner, "N0CALL-5");
        assert!(o.links_place_at("KK4ODA-1"));
        o.place_links();
        o.set_radio_link(&link()).expect("the same link");
        let told = items(&o, "link");
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0]["window"]["every_s"], 3600);
        o.set_radio_link(&json!({"remove": "field.example"}))
            .expect("removed");
        let told = items(&o, "link");
        assert_eq!(told.len(), 2);
        assert!(told[1]["window"].is_null());
        assert!(!o.links_place_at("KK4ODA-1"));
    }

    #[test]
    fn mail_for_a_linked_domain_goes_by_radio_only_after_fifteen_minutes() {
        let mut o = office();
        o.set_radio_link(&link()).expect("a link");
        o.state.outgoing.push(Outgoing {
            id: "cid-1".into(),
            air: "AAAA".into(),
            to: vec![
                "bo@field.example".into(),
                "someone@gmail.com".into(),
                "al@other.example".into(),
            ],
            route: Some(route()),
            queued: 1000,
            email: None,
            envelope_from: None,
            held: false,
        });
        o.at(1000 + RADIO_AFTER_S - 1);
        o.place_relays();
        assert!(items(&o, "relay").is_empty(), "the Internet goes first");
        assert_eq!(o.state.outgoing[0].to.len(), 3);
        o.at(1000 + RADIO_AFTER_S);
        o.place_relays();
        let relays = items(&o, "relay");
        assert_eq!(relays.len(), 1);
        assert_eq!(relays[0]["to"], json!(["bo@field.example"]));
        assert_eq!(relays[0]["partner"], "N0CALL-5");
        assert_eq!(relays[0]["air"], "AAAA");
        assert_eq!(relays[0]["proof"]["path"], json!(["KK4ODA-1"]));
        assert_eq!(relays[0]["proof"]["started"], 900);
        assert_eq!(
            o.state.outgoing[0].to.len(),
            3,
            "the Internet goes on trying"
        );
        assert_eq!(o.state.relayed.len(), 1);
        o.place_relays();
        assert_eq!(items(&o, "relay").len(), 1, "placed once");
        o.relayed_delivered("cid-1", &["Bo@Field.Example".into()]);
        assert_eq!(
            o.state.outgoing[0].to,
            ["someone@gmail.com", "al@other.example"],
            "delivered by one road, it leaves both; the others stay"
        );
        assert!(o.state.relayed.is_empty(), "{:?}", o.state.relayed);
    }

    #[test]
    fn mail_without_its_senders_proof_does_not_go_by_radio() {
        let mut o = office();
        o.set_radio_link(&link()).expect("a link");
        o.state.outgoing.push(Outgoing {
            id: "typed".into(),
            air: "AAAA".into(),
            to: vec!["bo@field.example".into()],
            route: None,
            queued: 0,
            email: None,
            envelope_from: None,
            held: false,
        });
        o.at(10 * RADIO_AFTER_S);
        o.place_relays();
        assert!(items(&o, "relay").is_empty(), "{:?}", items(&o, "relay"));
    }

    #[test]
    fn held_mail_and_mail_with_no_link_stay_in_mail_out() {
        let mut o = office();
        o.set_radio_link(&link()).expect("a link");
        for (id, held, to) in [
            ("held", true, "bo@field.example"),
            ("other", false, "al@other.example"),
        ] {
            o.state.outgoing.push(Outgoing {
                id: id.into(),
                air: "AAAA".into(),
                to: vec![to.into()],
                route: Some(route()),
                queued: 0,
                email: None,
                envelope_from: None,
                held,
            });
        }
        o.at(10 * RADIO_AFTER_S);
        o.place_relays();
        assert!(items(&o, "relay").is_empty(), "{:?}", items(&o, "relay"));
        assert_eq!(o.state.outgoing.len(), 2);
    }
}
