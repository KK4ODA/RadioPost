// SPDX-License-Identifier: MIT OR Apache-2.0
//! Lists (RP-5 §6.9, §7.8; [lists, for instructions to a group](../../docs/design/08-lists.md)):
//! addresses at the post office whose mail goes to their members. Only a list's senders write
//! to it, its owners keep it, and its senders see who has picked up each message. Its mail is
//! placed at its gateways as well as each member's usual ones, and `list` items in the copies
//! stream tell the gateways in its reach who is on it (RP-5 §5.8), for local delivery while cut
//! off (RP-7 §4.4).
//!
//! Email to a list (RP-6 §2.7): the door judges it by the list's senders (`crate::mail`), the
//! post office makes one RadioPost message for every account here ([`email_reach`]) and delivers
//! it as list mail ([`PostOffice::list_email_arrived`]), and each member who did not have the
//! email gets the list's copy (`crate::mail::list_copy`) through `outgoing`, from
//! `postmaster@`.

use std::collections::BTreeMap;

use radiopost::message::{Message, key};
use radiopost::{ErrorCode, address, base64url, callsign, cbor};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::office::{Outgoing, PostOffice, Response, is_entry, problem};

/// RP-5 §6.9: a list's members, at most.
pub const MEMBERS_MAX: usize = 1000;
/// RP-5 §6.9: its owners, senders and gateways, each at most.
pub const OTHERS_MAX: usize = 100;
/// RP-5 §6.9: how long a list's messages are told.
pub const KEPT_S: u64 = 30 * 86_400;

/// A list (RP-5 §6.9), kept under its address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailList {
    /// What clients show for it.
    pub name: String,
    /// Addresses that may change it.
    pub owners: Vec<String>,
    /// Addresses that may write to it.
    pub senders: Vec<String>,
    /// Addresses its mail goes to.
    pub members: Vec<String>,
    /// Callsigns of the gateways its mail is held at for every member here (RP-5 §5.8).
    pub gateways: Vec<String>,
}

impl MailList {
    /// The sets that name `of`: `owner`, `sender`, `member`, in that order.
    #[must_use]
    pub fn roles(&self, of: &str) -> Vec<&'static str> {
        let named = |set: &[String]| set.iter().any(|a| address::same(a, of));
        let mut out = Vec::new();
        if named(&self.owners) {
            out.push("owner");
        }
        if named(&self.senders) {
            out.push("sender");
        }
        if named(&self.members) {
            out.push("member");
        }
        out
    }

    /// Whether `of` may write to it.
    #[must_use]
    pub fn sends(&self, of: &str) -> bool {
        self.senders.iter().any(|a| address::same(a, of))
    }

    /// Whether `of` may read who has its mail: a sender or an owner.
    #[must_use]
    pub fn tells(&self, of: &str) -> bool {
        self.sends(of) || self.owners.iter().any(|a| address::same(a, of))
    }

    /// The list whole, as an operator sees it (RP-5 §7.8).
    #[must_use]
    pub fn whole(&self, at: &str) -> Json {
        json!({"address": at, "name": self.name, "owners": self.owners, "senders": self.senders,
               "members": self.members, "gateways": self.gateways})
    }

    /// The list as `of` sees it (RP-5 §6.9): whole for an owner or a sender, its address, name
    /// and `roles` for a member alone.
    #[must_use]
    pub fn seen_by(&self, at: &str, of: &str) -> Json {
        let roles = self.roles(of);
        if roles.contains(&"owner") || roles.contains(&"sender") {
            let mut view = self.whole(at);
            view["roles"] = json!(roles);
            view
        } else {
            json!({"address": at, "name": self.name, "roles": roles})
        }
    }
}

/// A message a list took (RP-5 §6.9), for who has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListMessage {
    /// The list's address.
    pub list: String,
    /// Its content ID.
    pub id: String,
    /// Its sender.
    pub from: String,
    /// Its subject.
    pub subject: String,
    /// When the post office took it.
    pub taken: u64,
    /// The members it went to, in the list's order then, the sender left out.
    pub members: Vec<String>,
}

/// The last `list` item placed at a gateway for a list: its senders and members (RP-5 §5.8).
pub type Placed = (Vec<String>, Vec<String>);

/// A path segment with its percent escapes decoded (`ares%40radiopost.org`); one that does not
/// decode to UTF-8 stays as it came.
#[must_use]
pub fn unpercent(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| segment.to_owned())
}

/// RP-5 §6.9: a list's name and sets as `PUT` gives them, checked and written out: addresses in
/// lowercase and callsigns in capitals, each once, in the order given.
///
/// # Errors
///
/// `malformed` for a member missing or of another type, an address or a callsign that is none,
/// or no owner; `too-large` past the limits.
pub fn checked(body: &Json) -> Result<MailList, ErrorCode> {
    let Some(name) = body.get("name").and_then(Json::as_str) else {
        return Err(ErrorCode::Malformed);
    };
    let set = |k: &str| -> Option<Vec<String>> {
        body.get(k)?
            .as_array()?
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    let (Some(owners), Some(senders), Some(members), Some(gateways)) = (
        set("owners"),
        set("senders"),
        set("members"),
        set("gateways"),
    ) else {
        return Err(ErrorCode::Malformed);
    };
    let addresses = |given: Vec<String>| -> Option<Vec<String>> {
        let mut kept: Vec<String> = Vec::new();
        for a in given {
            let a = address::lowercase(&a);
            if !is_entry(&a) || a.starts_with('@') {
                return None;
            }
            if !kept.contains(&a) {
                kept.push(a);
            }
        }
        Some(kept)
    };
    let (Some(owners), Some(senders), Some(members)) =
        (addresses(owners), addresses(senders), addresses(members))
    else {
        return Err(ErrorCode::Malformed);
    };
    let mut calls: Vec<String> = Vec::new();
    for c in gateways {
        let c = c.to_ascii_uppercase();
        if !callsign::valid(&c) {
            return Err(ErrorCode::Malformed);
        }
        if !calls.contains(&c) {
            calls.push(c);
        }
    }
    if owners.is_empty() {
        return Err(ErrorCode::Malformed);
    }
    if members.len() > MEMBERS_MAX
        || [&owners, &senders, &calls]
            .iter()
            .any(|s| s.len() > OTHERS_MAX)
    {
        return Err(ErrorCode::TooLarge);
    }
    Ok(MailList {
        name: name.to_owned(),
        owners,
        senders,
        members,
        gateways: calls,
    })
}

/// RP-6 §2.7: who an email taken for lists reaches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmailReach {
    /// The accounts here that get its one RadioPost message, in order.
    pub radio: Vec<String>,
    /// Each list's copy, in the envelope's order: the list's address and where its copy goes.
    pub copies: Vec<(String, Vec<String>)>,
}

/// RP-6 §2.7: who an email reaches whose envelope names lists. `envelope` is its recipients
/// here (accounts and lists, in lowercase), `sender` its `From:` address, `named` the addresses
/// of its `To:` and `Cc:`. The RadioPost message goes to the accounts the envelope names, then to
/// each list's members who are accounts here, each once, the sender left out. Each list's copy
/// goes to its members but the sender and those the envelope, `To:` or `Cc:` names, who have the
/// email itself, a member once, from the first list that has them.
#[must_use]
pub fn email_reach(
    envelope: &[String],
    sender: &str,
    named: &[String],
    lists: &BTreeMap<String, MailList>,
    is_account: &dyn Fn(&str) -> bool,
) -> EmailReach {
    let mut radio: Vec<String> = envelope.iter().filter(|r| is_account(r)).cloned().collect();
    for list in envelope.iter().filter_map(|r| lists.get(r)) {
        for m in &list.members {
            if is_account(m) && !address::same(m, sender) && !radio.contains(m) {
                radio.push(m.clone());
            }
        }
    }
    let had = |m: &str| {
        address::same(m, sender)
            || envelope.iter().any(|r| address::same(r, m))
            || named.iter().any(|r| address::same(r, m))
    };
    let mut given: Vec<String> = Vec::new();
    let mut copies = Vec::new();
    for r in envelope {
        let Some(list) = lists.get(r) else {
            continue;
        };
        let to: Vec<String> = list
            .members
            .iter()
            .filter(|m| !had(m) && !given.contains(m))
            .cloned()
            .collect();
        given.extend(to.iter().cloned());
        if !to.is_empty() {
            copies.push((r.clone(), to));
        }
    }
    EmailReach { radio, copies }
}

/// The message's `to` and `cc` in lowercase, in its order (RP-0 §6.2).
fn written(message: &Message) -> Vec<String> {
    message
        .recipients()
        .iter()
        .map(|r| address::lowercase(r))
        .collect()
}

impl PostOffice {
    /// The lists of this post office a message's `to` and `cc` name, in its order, each once.
    #[must_use]
    pub fn named_lists(&self, message: &Message) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for a in written(message) {
            if self.state.lists.contains_key(&a) && !out.contains(&a) {
                out.push(a);
            }
        }
        out
    }

    /// RP-5 §5.4: the first list the message names whose senders leave out its `from`.
    #[must_use]
    pub fn barred_list(&self, message: &Message) -> Option<String> {
        let from = message.from().unwrap_or("");
        self.named_lists(message)
            .into_iter()
            .find(|name| !self.state.lists[name].sends(from))
    }

    /// RP-5 §6.9: the members a message's lists add after its own addresses, each once, the
    /// sender left out; and, for each member of a list it names, those lists' gateways (§5.8).
    pub(crate) fn list_expansion(
        &self,
        message: &Message,
    ) -> (Vec<String>, BTreeMap<String, Vec<String>>) {
        let from = message.from().unwrap_or("");
        let own = written(message);
        let mut added: Vec<String> = Vec::new();
        let mut gateways: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in self.named_lists(message) {
            let list = &self.state.lists[&name];
            for member in &list.members {
                if address::same(member, from) {
                    continue;
                }
                if !own.contains(member) && !added.contains(member) {
                    added.push(member.clone());
                }
                let held = gateways.entry(member.clone()).or_default();
                for g in &list.gateways {
                    if !held.contains(g) {
                        held.push(g.clone());
                    }
                }
            }
        }
        (added, gateways)
    }

    /// RP-5 §6.9: each list a message named keeps it, with the members it went to, for who has
    /// it; what is older than [`KEPT_S`] goes.
    pub(crate) fn lists_took(&mut self, message: &Message) {
        let named = self.named_lists(message);
        self.lists_took_by(&named, message);
    }

    /// [`PostOffice::lists_took`] for the lists `named`, as an email's envelope names them (RP-6
    /// §2.7).
    fn lists_took_by(&mut self, named: &[String], message: &Message) {
        let from = message.from().unwrap_or("").to_owned();
        let subject = message
            .map()
            .get(key::SUBJECT)
            .and_then(cbor::Value::as_text)
            .unwrap_or("")
            .to_owned();
        let now = self.now();
        for name in named.iter().filter(|n| self.state.lists.contains_key(*n)) {
            let members = self.state.lists[name]
                .members
                .iter()
                .filter(|m| !address::same(m, &from))
                .cloned()
                .collect();
            self.state.list_messages.push(ListMessage {
                list: name.clone(),
                id: message.content_id().text(),
                from: from.clone(),
                subject: subject.clone(),
                taken: now,
                members,
            });
        }
        self.state
            .list_messages
            .retain(|m| now.saturating_sub(m.taken) < KEPT_S);
    }

    /// Each list's senders, by its address, for the door (RP-6 §2.7).
    #[must_use]
    pub fn door_lists(&self) -> BTreeMap<String, Vec<String>> {
        self.state
            .lists
            .iter()
            .map(|(at, l)| (at.clone(), l.senders.clone()))
            .collect()
    }

    /// RP-6 §2.7: who an email reaches whose envelope names lists here (`envelope`: its
    /// recipients that are accounts or lists here, in lowercase); `None` when it has no
    /// `From:` address.
    #[must_use]
    pub fn email_reach(&self, envelope: &[String], raw: &[u8]) -> Option<EmailReach> {
        let (sender, named) = crate::mail::sender_and_named(raw)?;
        let envelope: Vec<String> = envelope.iter().map(|r| address::lowercase(r)).collect();
        Some(email_reach(
            &envelope,
            &sender,
            &named,
            &self.state.lists,
            &|a| self.is_account(a),
        ))
    }

    /// RP-6 §2.7: an email taken for `lists`, made into `message`, arrives: each of `reach`'s
    /// accounts gets it once with a serial of its own, its copies at the lists' gateways too (RP-5
    /// §5.8); the lists keep it for who has it; and each list's copy of `raw` waits in `outgoing`,
    /// from `postmaster@` the list's domain. The email's `Message-ID` is kept, as for any email.
    pub fn list_email_arrived(
        &mut self,
        reach: &EmailReach,
        lists: &[String],
        message: &Message,
        third_party: bool,
        message_id: Option<&str>,
        raw: &[u8],
    ) {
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
        let id = message.content_id().text();
        let mut gateways: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for list in lists.iter().filter_map(|l| self.state.lists.get(l)) {
            for m in &list.members {
                let held = gateways.entry(m.clone()).or_default();
                for g in &list.gateways {
                    if !held.contains(g) {
                        held.push(g.clone());
                    }
                }
            }
        }
        for a in &reach.radio {
            let has_it = self
                .state
                .mailboxes
                .get(a)
                .is_some_and(|b| b.iter().any(|w| w.id == id));
            if has_it {
                continue;
            }
            let serial = self.next_mailbox_serial(a);
            let also = gateways.get(a).cloned().unwrap_or_default();
            self.deliver_placing(
                a,
                serial,
                &air,
                &from,
                &subject,
                priority,
                third_party,
                &also,
            );
        }
        if let Some(mid) = message_id {
            self.state
                .email_ids
                .insert(cbor::hex(&message.content_id().0), mid.to_owned());
        }
        self.lists_took_by(lists, message);
        for (list, to) in &reach.copies {
            let name = self
                .state
                .lists
                .get(list)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            let Some(copy) = crate::mail::list_copy(raw, list, &name) else {
                continue;
            };
            self.state.outgoing.push(Outgoing {
                id: id.clone(),
                air: base64url::encode(&crate::air_form(message, self.config.compress)),
                to: to.clone(),
                route: None,
                queued: self.now(),
                email: Some(base64url::encode(&copy)),
                envelope_from: Some(format!("postmaster@{}", crate::office::domain_of(list))),
                held: false,
            });
        }
    }

    /// RP-5 §5.8: the gateways a list's members are told to: its own `gateways`, then its
    /// members' usual gateways, each once, those whose records hold copies.
    fn reach(&self, name: &str) -> Vec<String> {
        let list = &self.state.lists[name];
        let mut named: Vec<String> = list.gateways.clone();
        for member in &list.members {
            if let Some(usual) = self
                .state
                .settings
                .get(member)
                .and_then(|s| s.get("usual_gateways"))
                .and_then(Json::as_array)
            {
                named.extend(usual.iter().filter_map(|g| g.as_str().map(str::to_owned)));
            }
        }
        let mut out: Vec<String> = Vec::new();
        for callsign in named {
            let holds = self.record_of(&callsign).is_some_and(|(record, _)| {
                record["copies"].as_object().is_some_and(|o| !o.is_empty())
            });
            if holds && !out.contains(&callsign) {
                out.push(callsign);
            }
        }
        out
    }

    /// RP-5 §5.8: a `list` item wherever the last one placed would differ from the list as it
    /// stands, and one with no senders or members where a gateway left the reach or the list
    /// went.
    pub(crate) fn place_lists(&mut self) {
        let names: Vec<String> = self.state.lists.keys().cloned().collect();
        for name in &names {
            let list = &self.state.lists[name];
            let now: Placed = (list.senders.clone(), list.members.clone());
            for callsign in self.reach(name) {
                let before = self
                    .state
                    .list_placed
                    .get(&callsign)
                    .and_then(|p| p.get(name));
                if before != Some(&now) {
                    self.list_item(&callsign, name, now.clone());
                }
            }
        }
        let placed: Vec<(String, String)> = self
            .state
            .list_placed
            .iter()
            .flat_map(|(callsign, lists)| {
                lists
                    .iter()
                    .filter(|(_, (_, members))| !members.is_empty())
                    .map(|(name, _)| (callsign.clone(), name.clone()))
            })
            .collect();
        for (callsign, name) in placed {
            let gone =
                !self.state.lists.contains_key(&name) || !self.reach(&name).contains(&callsign);
            if gone {
                self.list_item(&callsign, &name, (Vec::new(), Vec::new()));
            }
        }
    }

    fn list_item(&mut self, callsign: &str, name: &str, (senders, members): Placed) {
        self.state
            .copies
            .entry(callsign.to_owned())
            .or_default()
            .push(json!({"kind": "list", "address": name, "senders": senders,
                         "members": members}));
        self.state
            .list_placed
            .entry(callsign.to_owned())
            .or_default()
            .insert(name.to_owned(), (senders, members));
    }

    /// RP-5 §5.8 `placing`: a list of this post office names the gateway in its `gateways`.
    #[must_use]
    pub fn named_by_a_list(&self, callsign: &str) -> bool {
        self.state
            .lists
            .values()
            .any(|l| l.gateways.iter().any(|g| g == callsign))
    }

    /// RP-5 §6.9: the list's messages of the last 30 days, newest first, with each member's
    /// state: `picked` (with `at`, when the post office learned it), `waiting`, or `sent-on`.
    #[must_use]
    pub fn list_messages(&self, name: &str) -> Vec<Json> {
        let now = self.now();
        self.state
            .list_messages
            .iter()
            .rev()
            .filter(|m| m.list == name && now.saturating_sub(m.taken) < KEPT_S)
            .map(|m| {
                let members: Vec<Json> = m
                    .members
                    .iter()
                    .map(|a| {
                        let held = self
                            .state
                            .mailboxes
                            .get(a)
                            .and_then(|b| b.iter().find(|w| w.id == m.id));
                        match held {
                            None => json!({"address": a, "state": "sent-on"}),
                            Some(w) if w.picked => {
                                json!({"address": a, "state": "picked", "at": w.picked_at})
                            }
                            Some(_) => json!({"address": a, "state": "waiting"}),
                        }
                    })
                    .collect();
                json!({"id": m.id, "from": m.from, "subject": m.subject, "taken": m.taken,
                       "members": members})
            })
            .collect()
    }

    /// RP-5 §6.9: `GET /lists`, `PUT /lists/{address}`, `GET /lists/{address}/messages`, for
    /// the token's account `me`.
    pub(crate) fn lists_endpoint(
        &mut self,
        me: &str,
        method: &str,
        rest: &[&str],
        body: &Json,
    ) -> Response {
        if method == "GET" && rest.is_empty() {
            let lists: Vec<Json> = self
                .state
                .lists
                .iter()
                .filter(|(_, l)| !l.roles(me).is_empty())
                .map(|(at, l)| l.seen_by(at, me))
                .collect();
            return Response::ok(200, json!({"lists": lists}));
        }
        let name = rest
            .first()
            .map(|r| address::lowercase(&unpercent(r)))
            .unwrap_or_default();
        match (method, rest.get(1..).unwrap_or(&[])) {
            ("PUT", []) => {
                let Some(list) = self.state.lists.get(&name) else {
                    return problem(ErrorCode::UnknownMessage, Some(404));
                };
                if !list.owners.iter().any(|o| address::same(o, me)) {
                    return problem(ErrorCode::NotAuthorized, None);
                }
                self.keep_list(&name, body, Some(me))
            }
            ("GET", ["messages"]) => {
                let Some(list) = self.state.lists.get(&name) else {
                    return problem(ErrorCode::UnknownMessage, Some(404));
                };
                if !list.tells(me) {
                    return problem(ErrorCode::NotAuthorized, None);
                }
                Response::ok(200, json!({"messages": self.list_messages(&name)}))
            }
            _ => problem(ErrorCode::UnknownMessage, Some(404)),
        }
    }

    /// RP-5 §6.9 `PUT`: the list replaced whole, answered as `me` sees it (`None`: an operator).
    fn keep_list(&mut self, name: &str, body: &Json, me: Option<&str>) -> Response {
        match checked(body) {
            Ok(list) => {
                let answer = match me {
                    Some(me) => list.seen_by(name, me),
                    None => list.whole(name),
                };
                self.state.lists.insert(name.to_owned(), list);
                Response::ok(200, answer)
            }
            Err(code) => problem(code, None),
        }
    }

    /// Whether `address` is taken by an account, a code or a list (RP-5 §7.8).
    pub(crate) fn address_taken(&self, address: &str) -> bool {
        self.state.accounts.contains(address)
            || self.state.mailboxes.contains_key(address)
            || self.state.codes.values().any(|c| c.address == address)
            || self.state.lists.contains_key(address)
    }

    /// RP-5 §7.8: the operators' `/office/lists`.
    pub(crate) fn office_lists(&mut self, method: &str, rest: &[&str], body: &Json) -> Response {
        match (method, rest) {
            ("GET", []) => {
                let lists: Vec<Json> = self.state.lists.iter().map(|(at, l)| l.whole(at)).collect();
                Response::ok(200, json!({"lists": lists}))
            }
            ("POST", []) => self.make_list(body),
            ("PUT" | "DELETE", [segment]) => {
                let name = address::lowercase(&unpercent(segment));
                if !self.state.lists.contains_key(&name) {
                    return problem(ErrorCode::UnknownMessage, Some(404));
                }
                if method == "PUT" {
                    return self.keep_list(&name, body, None);
                }
                self.state.lists.remove(&name);
                Response::empty()
            }
            _ => problem(ErrorCode::UnknownMessage, Some(404)),
        }
    }

    fn make_list(&mut self, body: &Json) -> Response {
        let address = body
            .get("address")
            .and_then(Json::as_str)
            .map(address::lowercase);
        let name = body.get("name").and_then(Json::as_str);
        let owners: Option<Vec<String>> =
            body.get("owners").and_then(Json::as_array).and_then(|a| {
                a.iter()
                    .map(|o| o.as_str().map(address::lowercase))
                    .collect()
            });
        let (Some(address), Some(name), Some(owners)) = (address, name, owners) else {
            return problem(ErrorCode::Malformed, None);
        };
        let ours = self
            .config
            .domains
            .iter()
            .any(|d| d.eq_ignore_ascii_case(crate::office::domain_of(&address)));
        let good = |a: &str| is_entry(a) && !a.starts_with('@');
        if !(good(&address) && ours && !owners.is_empty() && owners.iter().all(|o| good(o))) {
            return problem(ErrorCode::Malformed, None);
        }
        if self.address_taken(&address) {
            return problem(ErrorCode::AlreadyHave, None);
        }
        let mut kept: Vec<String> = Vec::new();
        for o in owners {
            if !kept.contains(&o) {
                kept.push(o);
            }
        }
        if kept.len() > OTHERS_MAX {
            return problem(ErrorCode::TooLarge, None);
        }
        let list = MailList {
            name: name.to_owned(),
            owners: kept,
            ..MailList::default()
        };
        let answer = list.whole(&address);
        self.state.lists.insert(address, list);
        Response::ok(201, answer)
    }
}

#[cfg(test)]
mod tests {
    use super::{checked, unpercent};
    use serde_json::json;

    #[test]
    fn a_path_segment_decodes_its_escapes() {
        assert_eq!(unpercent("ares%40radiopost.org"), "ares@radiopost.org");
        assert_eq!(unpercent("ares@radiopost.org"), "ares@radiopost.org");
        assert_eq!(unpercent("100%"), "100%");
        assert_eq!(unpercent("%zz"), "%zz");
    }

    #[test]
    fn a_list_is_written_out_and_checked() {
        let list = checked(&json!({"name": "A", "owners": ["X@Y.org"], "senders": [],
                                   "members": ["a@b.org", "A@B.org"], "gateways": ["n2call-5"]}))
        .expect("a list");
        assert_eq!(list.owners, ["x@y.org"]);
        assert_eq!(list.members, ["a@b.org"]);
        assert_eq!(list.gateways, ["N2CALL-5"]);
        let bad = json!({"name": "A", "owners": [], "senders": [], "members": [], "gateways": []});
        assert!(checked(&bad).is_err());
    }
}
