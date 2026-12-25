// SPDX-License-Identifier: MIT OR Apache-2.0
//! Email in and out at a running post office (RP-6): the door, as the mail server's MTA hook, and
//! the sender, which hands the mail users sent to the mail server by SMTP submission.
//!
//! **The door.** The mail server calls it at `RCPT TO` and at `DATA` with a JSON body, and it
//! answers whether to take the recipient or the message (RP-6 §2.1, §2.3). Two shapes of request
//! are read: Stalwart's MTA hooks (`context.stage`, `message.headers` and `contents`), and the
//! MTA Hooks Internet-Draft's (`stage`, `rawMessage` in base64), which Stalwart's authors wrote;
//! the answer takes the shape of the request (Stalwart's reply in its 1.1 form, with
//! `enhanced_status`). Only the post office's accounts are judged; any other address is the mail
//! server's. The DMARC and DKIM verdicts are read from the mail server's own fields (the draft's
//! `senderAuth`, Stalwart's `serverHeaders`), never from the message's headers; Stalwart 1.1
//! gives none, and the door then makes the checks itself (`auth`). A message taken at `DATA` is
//! made into its RadioPost message there (§2.4, §3.3, §4) and put in the recipient's mailbox;
//! held attachments are written to `held/` in the post office's directory.
//!
//! **Mail a user submits** (RP-6 §2.6). The mail server calls the same hook for mail its users
//! send from their own mail programs, signed in: Stalwart says who in `context.sasl.login`, the
//! draft in `auth.login`. Its sender and size are not judged (the user signed in, and the mail
//! server's own rules govern what they may send): at `DATA` each recipient who is an account here
//! gets its RadioPost message, made as from any email (§2.4), and the sender's accept list gains
//! the recipients (RP-5 §6.5). That message goes on the air, so with a recipient here an
//! encrypted message, or one carrying an executable, is refused with the door's `554 5.7.1`.
//! What the service itself submits, signed in as its own account, is radio mail going out,
//! already filed: the door lets it pass and files nothing.
//!
//! **Lists** (RP-6 §2.7). A list's address is judged by its senders, at the door and in a
//! submission; an email taken for lists becomes one RadioPost message for every account it
//! reaches (`crate::lists`), and the hook's answer tells the mail server to deliver nothing at the
//! list's own address (`hook_taking`), since the post office delivers it. Each member who did not
//! have the email gets the list's copy, sent from `outgoing` as it is.
//!
//! **The sender.** Mail a user sent to addresses this post office does not serve waits in
//! `outgoing`. Each is made into an email (§3.1) and submitted, one SMTP transaction for the
//! recipients at RadioPost post offices it knows (with the message part, §4) and one for the
//! rest. A recipient the mail server refuses for good, or one still not reached after three
//! days, gets the sender a `Not delivered` message (§3.3).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::IpAddr;

use radiopost::base64url;
use radiopost::message::Message;
use serde_json::{Value as Json, json};

use crate::mail::{self, Arrival, Bounce, Carried, Door, Leaving, Verdicts};
use crate::office::Outgoing;
use crate::serve::{Running, now};

/// How mail leaves: the envelope sender, the recipients and the email; an error says whether it
/// is for good (`true`) and why.
pub type Submit<'a> = dyn Fn(&str, &[String], &[u8]) -> Result<(), (bool, String)> + 'a;

/// How long a message waits for a recipient the mail server cannot reach yet.
pub const GIVE_UP_S: u64 = 3 * 86_400;

/// Standard base64 (RFC 4648 §4), padding and line breaks allowed.
fn standard_base64(text: &str) -> Option<Vec<u8>> {
    let url: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    base64url::decode(&url)
}

/// One call of the hook, read.
#[derive(Debug, Default)]
pub struct Hook {
    /// `rcpt`, `data`, or a stage the door does not judge.
    pub stage: String,
    /// The envelope sender; empty for the null sender.
    pub sender: String,
    /// The envelope recipients, the last one added last.
    pub recipients: Vec<String>,
    /// The whole message, at `data`.
    pub raw: Option<Vec<u8>>,
    /// The DMARC result: the mail server's, or the door's own (`auth`).
    pub dmarc: String,
    /// The domains a DKIM signature passed for.
    pub dkim_pass: Vec<String>,
    /// Whether the mail server gave its verdicts (the draft's `senderAuth`, or the
    /// `Authentication-Results` among Stalwart's `serverHeaders`); without them the door makes
    /// the checks itself.
    pub given: bool,
    /// The connecting client: its address and the name it gave in EHLO.
    pub client: Option<(IpAddr, String)>,
    /// The Internet-Draft's shape, not Stalwart's.
    pub draft: bool,
    /// The account the client signed in as, when it did (Stalwart's `context.sasl.login`, the
    /// draft's `auth.login`): mail a user submits from a mail program (RP-6 §2.6).
    pub login: Option<String>,
}

/// DMARC and DKIM from `Authentication-Results` headers (RFC 8601).
fn authentication_results(values: &[String], hook: &mut Hook) {
    for value in values {
        for segment in value.split(';').map(str::trim) {
            let lower = segment.to_lowercase();
            if let Some(result) = lower.strip_prefix("dmarc=") {
                if hook.dmarc.is_empty() || result.starts_with("fail") {
                    result
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .clone_into(&mut hook.dmarc);
                }
            } else if lower.starts_with("dkim=pass") {
                let domain = lower.split_whitespace().find_map(|t| {
                    t.strip_prefix("header.d=")
                        .or_else(|| t.strip_prefix("header.i=@"))
                        .map(str::to_owned)
                });
                if let Some(d) = domain
                    && !hook.dkim_pass.contains(&d)
                {
                    hook.dkim_pass.push(d);
                }
            }
        }
    }
}

/// The client at `ip` that gave `helo`, if both are there.
fn client_of(ip: Option<&Json>, helo: Option<&Json>) -> Option<(IpAddr, String)> {
    let ip = ip?.as_str()?.parse().ok()?;
    let helo = helo.and_then(Json::as_str).unwrap_or("").to_owned();
    Some((ip, helo))
}

/// The account a client signed in as, when it did and said one.
fn login_of(login: Option<&Json>) -> Option<String> {
    login
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_lowercase)
}

/// Whether `login` is the post office's own account on the mail server: the user of its
/// submission URL (`smtp`), with or without one of its domains, as the mail server may name an
/// account either way.
#[must_use]
pub fn is_service_login(login: &str, smtp: Option<&str>, domains: &[String]) -> bool {
    let Some(user) = smtp.and_then(smtp_user) else {
        return false;
    };
    let login = login.to_lowercase();
    let local = |a: &str| -> Option<String> {
        let (l, d) = a.rsplit_once('@')?;
        domains
            .iter()
            .any(|x| x.eq_ignore_ascii_case(d))
            .then(|| l.to_owned())
    };
    login == user
        || local(&login).is_some_and(|l| l == user)
        || local(&user).is_some_and(|l| l == login)
}

/// The user of an SMTP URL (`smtps://radiopost:secret@host:465`), decoded and in lowercase.
fn smtp_user(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let (userinfo, _) = rest.split_once('@').filter(|(u, _)| !u.contains('/'))?;
    let user = userinfo.split_once(':').map_or(userinfo, |(u, _)| u);
    let mut out = Vec::new();
    let bytes = user.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = user
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .ok()
        .map(|u| u.to_lowercase())
        .filter(|u| !u.is_empty())
}

/// Reads a hook request in either shape. Verdicts are taken only from where the mail server
/// writes them, never from the message's own headers, which its sender wrote.
#[must_use]
pub fn read_hook(body: &Json) -> Hook {
    let address = |v: &Json| {
        v.get("address")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let envelope = &body["envelope"];
    let mut hook = Hook {
        sender: address(&envelope["from"]),
        recipients: envelope["to"]
            .as_array()
            .map(|a| a.iter().map(address).collect())
            .unwrap_or_default(),
        ..Hook::default()
    };
    if let Some(stage) = body.get("stage").and_then(Json::as_str) {
        hook.draft = true;
        hook.stage = stage.to_lowercase();
        hook.raw = body
            .get("rawMessage")
            .and_then(Json::as_str)
            .and_then(standard_base64);
        if let Some(auth) = body.get("senderAuth").filter(|a| a.is_object()) {
            hook.given = true;
            if let Some(d) = auth.get("dmarc").and_then(Json::as_str) {
                hook.dmarc = d.to_lowercase();
            }
        }
        hook.client = client_of(body.pointer("/client/ip"), body.pointer("/client/ehlo"));
        hook.login = login_of(body.pointer("/auth/login"));
    } else {
        hook.stage = body
            .pointer("/context/stage")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_lowercase();
        let pairs = |name: &str| -> Vec<(String, String)> {
            body["message"][name]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|h| {
                    let a = h.as_array()?;
                    Some((
                        a.first()?.as_str()?.to_owned(),
                        a.get(1)?.as_str()?.to_owned(),
                    ))
                })
                .collect()
        };
        let headers = pairs("headers");
        if let Some(contents) = body.pointer("/message/contents").and_then(Json::as_str) {
            let mut raw = String::new();
            // Stalwart 1.1 gives each value with its leading space and its line ending; older
            // versions gave neither.
            for (n, v) in &headers {
                let space = if v.starts_with([' ', '\t']) { "" } else { " " };
                let end = if v.ends_with('\n') { "" } else { "\r\n" };
                let _ = write!(raw, "{n}:{space}{v}{end}");
            }
            raw.push_str("\r\n");
            raw.push_str(contents);
            hook.raw = Some(raw.into_bytes());
        }
        let results: Vec<String> = pairs("serverHeaders")
            .into_iter()
            .filter(|(n, _)| n.eq_ignore_ascii_case("Authentication-Results"))
            .map(|(_, v)| v)
            .collect();
        hook.given = !results.is_empty();
        authentication_results(&results, &mut hook);
        hook.client = client_of(
            body.pointer("/context/client/ip"),
            body.pointer("/context/client/helo"),
        );
        hook.login = login_of(body.pointer("/context/sasl/login"));
    }
    if hook.given && hook.dmarc.is_empty() {
        hook.dmarc = "none".into();
    }
    hook
}

/// The door's answer in the shape of the request: an SMTP reply and its text.
#[must_use]
pub fn hook_answer(draft: bool, reply: &str, text: &str) -> (u16, String) {
    let (code, enhanced) = reply.split_once(' ').unwrap_or((reply, ""));
    let code: u16 = code.parse().unwrap_or(451);
    if code < 300 {
        return if draft {
            (204, String::new())
        } else {
            (200, json!({"action": "accept"}).to_string())
        };
    }
    let answer = if draft {
        json!({"set": [
            {"path": "/action", "value": "reject"},
            {"path": "/response", "value": {"code": code, "enhancedCode": enhanced, "message": text}},
        ]})
    } else {
        json!({"action": "reject",
               "response": {"status": code, "enhanced_status": enhanced, "message": text}})
    };
    (200, answer.to_string())
}

/// The door's answer taking a message at `DATA` (RP-6 §2.7): a list among the envelope's
/// `recipients` is left out of the mail server's delivery, since the post office delivers it.
/// Stalwart is given a `deleteRecipient` for each, the MTA Hooks draft a `delete` of each one's
/// place in `/envelope/to` (the last first, so the others keep theirs), and both the action
/// `discard` when every recipient is a list. With no list, the plain answer.
#[must_use]
pub fn hook_taking(draft: bool, recipients: &[String], lists: &[String]) -> (u16, String) {
    let at: Vec<usize> = recipients
        .iter()
        .enumerate()
        .filter(|(_, r)| lists.iter().any(|l| l.eq_ignore_ascii_case(r)))
        .map(|(i, _)| i)
        .collect();
    if at.is_empty() {
        return hook_answer(draft, mail::OK_DATA, "");
    }
    let every = at.len() == recipients.len();
    let answer = match (draft, every) {
        (true, true) => json!({"set": [{"path": "/action", "value": "discard"}]}),
        (true, false) => {
            let places: Vec<Json> = at
                .iter()
                .rev()
                .map(|i| json!({"path": format!("/envelope/to/{i}")}))
                .collect();
            json!({"delete": places})
        }
        (false, true) => json!({"action": "discard"}),
        (false, false) => {
            let gone: Vec<Json> = at
                .iter()
                .map(|i| json!({"type": "deleteRecipient", "value": recipients[*i].to_lowercase()}))
                .collect();
            json!({"action": "accept", "modifications": gone})
        }
    };
    (200, answer.to_string())
}

/// The first refusal for the post office's accounts among a hook call's recipients (RP-6 §2.1):
/// at `RCPT TO` the recipient just added, at `DATA` each of `ours` in turn, checked again at
/// `RCPT` and then the message; with its reply, why, and the recipient. What the post office's
/// door and a backup's door (W38) both judge by.
#[must_use]
pub fn first_refusal(
    hook: &Hook,
    door: &Door<'_>,
    account: &dyn Fn(&String) -> bool,
    ours: &[String],
) -> Option<((&'static str, &'static str), String)> {
    let verdicts = Verdicts {
        dmarc: &hook.dmarc,
        dkim_pass: &hook.dkim_pass,
    };
    match hook.stage.as_str() {
        "rcpt" => hook
            .recipients
            .last()
            .filter(|r| account(r))
            .map(|r| (mail::rcpt_why(&hook.sender, r, door), r.clone()))
            .filter(|((reply, _), _)| *reply != mail::OK_RCPT),
        "data" => {
            let raw = hook.raw.as_deref().unwrap_or_default();
            ours.iter().find_map(|r| {
                let at_rcpt = mail::rcpt_why(&hook.sender, r, door);
                let answer = if at_rcpt.0 == mail::OK_RCPT {
                    mail::data_why(&hook.sender, r, raw, &verdicts, door)
                } else {
                    at_rcpt
                };
                (answer.0 != mail::OK_DATA).then(|| (answer, r.clone()))
            })
        }
        _ => None,
    }
}

/// One line of the operator's log about the door: what it did with mail from `sender` to
/// `recipients` at a stage, its reply and why. Addresses only, never the message.
#[must_use]
pub fn door_log(
    did: &str,
    sender: &str,
    recipients: &[String],
    stage: &str,
    reply: &str,
    why: &str,
) -> String {
    let to = recipients
        .iter()
        .map(|r| format!("<{r}>"))
        .collect::<Vec<_>>()
        .join(", ");
    let stage = if stage == "rcpt" { "RCPT TO" } else { "DATA" };
    let why = if why.is_empty() {
        String::new()
    } else {
        format!(": {why}")
    };
    format!("door: {did} <{sender}> to {to} at {stage}, {reply}{why}")
}

/// RP-6 §2.1: the sender could not be checked for now (a DNS lookup failed), so the sending
/// server tries again later.
pub const TRY_LATER: &str = "451 4.7.1";

/// RP-6 §2.3: what a refusal says, in plain words.
#[must_use]
pub fn refusal_text(reply: &str, recipient: &str, max_email_bytes: u64) -> String {
    let domain = mail::domain_of(recipient);
    match reply {
        TRY_LATER => format!(
            "The sender of mail to {domain} could not be checked just now. Please try again later."
        ),
        mail::NOT_LISTED => format!(
            "<{recipient}> reads mail by amateur radio and takes it only from senders on their \
             list. Ask them to add you. Amateur radio carries no business content."
        ),
        mail::TOO_LARGE => format!(
            "Mail to {domain} travels by amateur radio and must be under {max_email_bytes} bytes."
        ),
        mail::NOT_ALLOWED => format!(
            "Mail to {domain} travels by amateur radio, where encryption is not allowed and \
             programs are not carried. Please send it unencrypted, without programs."
        ),
        _ => "Not taken.".to_owned(),
    }
}

/// RP-6 §2.7: what a list's refusal says, in plain words.
#[must_use]
pub fn list_refusal_text(list: &str) -> String {
    format!("<{list}> is a list: only its senders may write to it, each from their own address.")
}

/// The account here a mail-program user signed in as: the login itself when it is an address,
/// or the login at one of the post office's domains (RP-6 §2.6). `None` when it is no account
/// here, as an email-only member's is not (concept §3.1).
#[must_use]
pub fn signed_in_account(
    login: &str,
    domains: &[String],
    accounts: &BTreeMap<String, Vec<String>>,
) -> Option<String> {
    let login = login.to_lowercase();
    if login.contains('@') {
        return accounts.contains_key(&login).then_some(login);
    }
    domains
        .iter()
        .map(|d| format!("{login}@{}", d.to_lowercase()))
        .find(|a| accounts.contains_key(a))
}

impl Running {
    fn ours(&self, address: &str) -> bool {
        let domain = mail::domain_of(address);
        self.settings()
            .domains
            .iter()
            .any(|d| d.to_lowercase() == domain)
    }

    /// Answers one call of the mail server's MTA hook (RP-6 §2.1): a status and a body.
    #[must_use]
    pub fn hook(&self, body: &[u8]) -> (u16, String) {
        let Ok(json) = serde_json::from_slice::<Json>(body) else {
            return (400, json!({"error": "not JSON"}).to_string());
        };
        let mut hook = read_hook(&json);
        if let Some(login) = hook.login.clone() {
            return self.submitted(&hook, &login);
        }
        let settings = self.settings();
        let max = settings.info.max_email_bytes;
        let (accounts, lists) = {
            let mut office = self.office();
            office.at(now());
            (office.door_accounts(), office.door_lists())
        };
        // The door judges the post office's accounts and lists (RP-6 §2.7); any other address
        // at its domains (postmaster@, abuse@) is the mail server's to deliver or refuse.
        let account = |r: &String| {
            let r = r.to_lowercase();
            accounts.contains_key(&r) || lists.contains_key(&r)
        };
        let ours: Vec<String> = hook
            .recipients
            .iter()
            .filter(|r| account(r))
            .cloned()
            .collect();
        // RP-1 §7.5: the domain of mail that reaches the door is met, to be looked up later
        if hook.stage == "rcpt"
            && hook.recipients.last().is_some_and(account)
            && let Some((_, domain)) = hook.sender.rsplit_once('@')
        {
            self.met(domain, "door");
        }
        if let Some(answer) = self.held_back(&mut hook, &ours, max) {
            return answer;
        }
        let mut office = self.office();
        office.at(now());
        let known = office.known_post_offices();
        let sent = |id: &str| office.sent_content_id(id).is_some();
        let door = Door {
            accounts: &accounts,
            known_post_offices: &known,
            max_email_bytes: max,
            sent: &sent,
            lists: &lists,
        };
        let refused = first_refusal(&hook, &door, &account, &ours);
        drop(office);
        if let Some(((reply, why), recipient)) = refused {
            eprintln!(
                "radiopost-po: {}",
                door_log(
                    "refused",
                    &hook.sender,
                    std::slice::from_ref(&recipient),
                    &hook.stage,
                    reply,
                    why
                )
            );
            let text = if reply == mail::NOT_LISTED && lists.contains_key(&recipient.to_lowercase())
            {
                list_refusal_text(&recipient.to_lowercase())
            } else {
                refusal_text(reply, &recipient, max)
            };
            return hook_answer(hook.draft, reply, &text);
        }
        if hook.stage == "data"
            && !ours.is_empty()
            && let Some(raw) = &hook.raw
        {
            eprintln!(
                "radiopost-po: {}",
                door_log("took", &hook.sender, &ours, &hook.stage, mail::OK_DATA, "")
            );
            if let Err(e) = self.email_in(&hook.sender, &ours, raw) {
                eprintln!("radiopost-po: an email taken but not made a message: {e}");
            }
            let named: Vec<String> = lists.keys().cloned().collect();
            return hook_taking(hook.draft, &hook.recipients, &named);
        }
        let ok = if hook.stage == "rcpt" {
            mail::OK_RCPT
        } else {
            mail::OK_DATA
        };
        hook_answer(hook.draft, ok, "")
    }

    /// Mail a signed-in user submits from a mail program (RP-6 §2.6): its sender and size are
    /// not judged. At `DATA` each recipient who is an account here gets its RadioPost message,
    /// which goes on the air, so with any recipient here an encrypted message or one carrying
    /// an executable is refused for all (`mail::submitted_why`), before anything is kept. A
    /// submission taken fills the sender's accept list with its recipients (RP-5 §6.5). The
    /// service's own submissions, radio mail already filed, pass untouched.
    fn submitted(&self, hook: &Hook, login: &str) -> (u16, String) {
        let ok = if hook.stage == "data" {
            mail::OK_DATA
        } else {
            mail::OK_RCPT
        };
        let settings = self.settings();
        if hook.stage != "data"
            || is_service_login(login, settings.smtp.as_deref(), &settings.domains)
        {
            return hook_answer(hook.draft, ok, "");
        }
        let Some(raw) = &hook.raw else {
            return hook_answer(hook.draft, ok, "");
        };
        let (accounts, lists, account) = {
            let mut office = self.office();
            office.at(now());
            let accounts = office.door_accounts();
            let account = signed_in_account(login, &settings.domains, &accounts);
            (accounts, office.door_lists(), account)
        };
        let ours: Vec<String> = hook
            .recipients
            .iter()
            .map(|r| r.to_lowercase())
            .filter(|r| accounts.contains_key(r) || lists.contains_key(r))
            .collect();
        let (reply, why) = mail::submitted_why(
            &hook.recipients,
            raw,
            &accounts,
            &lists,
            login,
            &settings.domains,
        );
        if reply != mail::OK_DATA {
            eprintln!(
                "radiopost-po: {}",
                door_log(
                    "refused mail submitted by",
                    login,
                    &ours,
                    "data",
                    reply,
                    why
                )
            );
            let here = ours.first().map_or("", String::as_str);
            let list = ours.iter().find(|r| lists.contains_key(*r));
            let text = match list {
                Some(l) if reply == mail::NOT_LISTED => list_refusal_text(l),
                _ => refusal_text(reply, here, settings.info.max_email_bytes),
            };
            return hook_answer(hook.draft, reply, &text);
        }
        for r in &hook.recipients {
            if !self.ours(r) {
                self.met(&mail::domain_of(r), "outgoing"); // RP-1 §7.5: a domain written to
            }
        }
        if let Some(account) = &account {
            let mut office = self.office();
            office.at(now());
            office.written_from_mail_program(account, &hook.recipients);
            self.save(&office);
        }
        if !ours.is_empty() {
            eprintln!(
                "radiopost-po: {}",
                door_log(
                    "filed for the radio mail submitted by",
                    login,
                    &ours,
                    "data",
                    mail::OK_DATA,
                    ""
                )
            );
            if let Err(e) = self.email_submitted(&hook.sender, &ours, raw) {
                eprintln!("radiopost-po: an email submitted but not made a message: {e}");
            }
        }
        let named: Vec<String> = lists.keys().cloned().collect();
        hook_taking(hook.draft, &hook.recipients, &named)
    }

    /// At `DATA` for the post office's accounts, the sender checked (the door's own checks when
    /// the mail server gave no verdicts): the answer that holds the message back when that could
    /// not be done for now.
    fn held_back(&self, hook: &mut Hook, ours: &[String], max: u64) -> Option<(u16, String)> {
        if hook.stage != "data" || ours.is_empty() {
            return None;
        }
        if !hook.given {
            // mail a backup mail server took carries its verdicts, sealed (W38)
            let keys: Vec<[u8; 32]> = self
                .office()
                .state
                .backup_mx
                .iter()
                .filter_map(|b| crate::backup_mx::key_from_hex(&b.key))
                .collect();
            let sealed = hook
                .raw
                .as_deref()
                .and_then(|raw| crate::backup_mx::verified(raw, &hook.sender, &keys, now()));
            if let Some((dmarc, dkim)) = sealed {
                hook.dmarc = dmarc;
                hook.dkim_pass = dkim;
                hook.given = true;
            } else {
                self.check_sender(hook);
            }
        }
        if hook.dmarc != "temperror" {
            return None;
        }
        let why = "the sender could not be checked for now";
        let log = door_log("held back", &hook.sender, ours, &hook.stage, TRY_LATER, why);
        eprintln!("radiopost-po: {log}");
        Some(hook_answer(
            hook.draft,
            TRY_LATER,
            &refusal_text(TRY_LATER, &ours[0], max),
        ))
    }

    /// The door's own sender checks (`auth`), when the mail server gave no verdicts. Without
    /// the client to check, or with no resolver to check it, the message waits: `temperror`.
    fn check_sender(&self, hook: &mut Hook) {
        let (Some((ip, helo)), Some(raw)) = (&hook.client, &hook.raw) else {
            eprintln!(
                "radiopost-po: the mail server gave the door neither its verdicts nor the client"
            );
            "temperror".clone_into(&mut hook.dmarc);
            return;
        };
        match self.checker() {
            Ok(checker) => {
                let found = checker.check(*ip, helo, &hook.sender, raw);
                hook.dmarc = found.dmarc;
                hook.dkim_pass = found.dkim_pass;
            }
            Err(e) => {
                eprintln!("radiopost-po: {e}");
                "temperror".clone_into(&mut hook.dmarc);
            }
        }
    }

    /// An email taken at the door, made into the RadioPost message of each recipient here and
    /// put in their mailboxes (RP-6 §2.4, §3.3, §4).
    ///
    /// # Errors
    ///
    /// It could not be read as an email.
    ///
    /// # Panics
    ///
    /// When the system has no random numbers for a held attachment's ref.
    pub fn email_in(&self, sender: &str, recipients: &[String], raw: &[u8]) -> Result<(), String> {
        self.file_email(sender, recipients, raw, false)
    }

    /// Mail a signed-in user submitted, made into the RadioPost message of each recipient here
    /// as any email is (RP-6 §2.6, §2.4, §4). A null sender makes no bounce here: the user wrote
    /// it.
    ///
    /// # Errors
    ///
    /// It could not be read as an email.
    ///
    /// # Panics
    ///
    /// When the system has no random numbers for a held attachment's ref.
    pub fn email_submitted(
        &self,
        sender: &str,
        recipients: &[String],
        raw: &[u8],
    ) -> Result<(), String> {
        self.file_email(sender, recipients, raw, true)
    }

    fn file_email(
        &self,
        sender: &str,
        recipients: &[String],
        raw: &[u8],
        submitted: bool,
    ) -> Result<(), String> {
        let lists: Vec<String> = {
            let office = self.office();
            recipients
                .iter()
                .map(|r| r.to_lowercase())
                .filter(|r| office.state.lists.contains_key(r))
                .collect()
        };
        if !lists.is_empty() {
            return self.file_list_email(recipients, &lists, raw);
        }
        let settings = self.settings();
        let mut office = self.office();
        let at = now();
        office.at(at);
        let message_id = mail::parse(raw)
            .and_then(|m| m.message_id().map(|id| format!("<{id}>")))
            .filter(|id| id.len() > 2);
        for recipient in recipients {
            let address = recipient.to_lowercase();
            let sent = |id: &str| office.sent_content_id(id);
            if sender.is_empty() && !submitted {
                let domain = mail::domain_of(&address);
                let m = mail::bounce(
                    raw,
                    &Bounce {
                        domain: &domain,
                        sender: &address,
                        arrival: at,
                        sent: &sent,
                    },
                )?;
                office.email_arrived(&address, &m, true, None);
                continue;
            }
            let trust = office.trust();
            if let Some(m) =
                mail::find_part(raw).and_then(|p| mail::check_part(&p, &address, &trust).ok())
            {
                office.email_arrived(&address, &m, false, message_id.as_deref());
                continue;
            }
            let found = mail::parse(raw).map_or(0, |m| m.attachment_count());
            let held_refs: Vec<[u8; 8]> = (0..found)
                .map(|_| {
                    let mut r = [0u8; 8];
                    getrandom::fill(&mut r).expect("the system's random numbers");
                    r
                })
                .collect();
            let attach = office.attach_bytes(&address, settings.info.max_air_bytes);
            let made = mail::to_message(
                raw,
                &Arrival {
                    arrival: at,
                    attach_bytes: attach,
                    max_air_bytes: settings.info.max_air_bytes,
                    sent: &sent,
                    held_refs,
                    compress: settings.compress,
                },
            )?;
            for (r, name, kind, data) in &made.held {
                let meta = json!({"address": address, "name": name, "type": kind,
                                  "size": data.len()});
                let at = format!("held/{}", radiopost::cbor::hex(r));
                if let Err(e) = self
                    .files()
                    .write_bytes(&at, data)
                    .and_then(|()| self.files().write(&format!("{at}.json"), &meta.to_string()))
                {
                    eprintln!("radiopost-po: cannot keep a held attachment: {e}");
                }
            }
            office.email_arrived(&address, &made.message, true, message_id.as_deref());
        }
        self.save(&office);
        Ok(())
    }

    /// RP-6 §2.7: an email taken for `lists` (and maybe accounts here too, all in `recipients`)
    /// becomes one RadioPost message for every account it reaches, made within the smallest of
    /// their `attach_bytes`, or the message of §4's part when that part checks for the first
    /// list; the post office delivers it as list mail, and the lists' copies wait in `outgoing`.
    fn file_list_email(
        &self,
        recipients: &[String],
        lists: &[String],
        raw: &[u8],
    ) -> Result<(), String> {
        let settings = self.settings();
        let max_air = settings.info.max_air_bytes;
        let mut office = self.office();
        let at = now();
        office.at(at);
        let message_id = mail::parse(raw)
            .and_then(|m| m.message_id().map(|id| format!("<{id}>")))
            .filter(|id| id.len() > 2);
        let reach = office
            .email_reach(recipients, raw)
            .ok_or("no From: address")?;
        let trust = office.trust();
        let part = mail::find_part(raw).and_then(|p| mail::check_part(&p, &lists[0], &trust).ok());
        let (message, third_party) = if let Some(m) = part {
            (m, false)
        } else {
            let attach = reach
                .radio
                .iter()
                .map(|a| office.attach_bytes(a, max_air))
                .min()
                .unwrap_or(max_air);
            let found = mail::parse(raw).map_or(0, |m| m.attachment_count());
            let held_refs: Vec<[u8; 8]> = (0..found)
                .map(|_| {
                    let mut r = [0u8; 8];
                    getrandom::fill(&mut r).expect("the system's random numbers");
                    r
                })
                .collect();
            let sent = |id: &str| office.sent_content_id(id);
            let made = mail::to_message(
                raw,
                &Arrival {
                    arrival: at,
                    attach_bytes: attach,
                    max_air_bytes: max_air,
                    sent: &sent,
                    held_refs,
                    compress: settings.compress,
                },
            )?;
            for (r, name, kind, data) in &made.held {
                let meta = json!({"address": lists[0], "name": name, "type": kind,
                                  "size": data.len()});
                let at = format!("held/{}", radiopost::cbor::hex(r));
                if let Err(e) = self
                    .files()
                    .write_bytes(&at, data)
                    .and_then(|()| self.files().write(&format!("{at}.json"), &meta.to_string()))
                {
                    eprintln!("radiopost-po: cannot keep a held attachment: {e}");
                }
            }
            (made.message, true)
        };
        office.list_email_arrived(
            &reach,
            lists,
            &message,
            third_party,
            message_id.as_deref(),
            raw,
        );
        eprintln!(
            "radiopost-po: list mail for {}: by radio to {}, the list's copy to {}",
            lists.join(", "),
            reach.radio.len(),
            reach.copies.iter().map(|(_, to)| to.len()).sum::<usize>()
        );
        self.save(&office);
        Ok(())
    }

    /// Sends what waits in `outgoing` (RP-6 §3), all but what an operator holds, through `send` (envelope sender, recipients,
    /// the email), and says what happened, one line each.
    pub fn send_waiting(&self, send: &Submit<'_>) -> Vec<String> {
        let waiting: Vec<Outgoing> = self
            .office()
            .state
            .outgoing
            .iter()
            .filter(|o| !o.held)
            .cloned()
            .collect();
        let mut said = Vec::new();
        for item in waiting {
            for r in &item.to {
                self.met(&mail::domain_of(r), "outgoing"); // RP-1 §7.5: a domain written to
            }
            let (left, lines) = match item.email.as_deref().and_then(base64url::decode) {
                Some(copy) => Self::send_copy(&item, &copy, send),
                None => self.send_one(&item, send),
            };
            said.extend(lines);
            let mut office = self.office();
            office.at(now());
            let entry = office
                .state
                .outgoing
                .iter()
                .position(|o| o.id == item.id && o.to == item.to);
            if let Some(i) = entry {
                if left.is_empty() {
                    office.state.outgoing.remove(i);
                } else {
                    office.state.outgoing[i].to.clone_from(&left);
                }
            }
            // RP-5 §7.10: a recipient the Internet road has done with leaves the radio road too
            let done: Vec<String> = item
                .to
                .iter()
                .filter(|r| !left.contains(r))
                .cloned()
                .collect();
            if !done.is_empty() {
                office.relayed_delivered(&item.id, &done);
            }
            self.save(&office);
        }
        said
    }

    /// A list's copy (RP-6 §2.7), sent as it is from `postmaster@` the list's domain: the
    /// recipients still to try, and what was said. A recipient refused for good, or not reached
    /// in three days, is said in the log; failure reports go to `postmaster@`, never the sender.
    fn send_copy(item: &Outgoing, copy: &[u8], send: &Submit<'_>) -> (Vec<String>, Vec<String>) {
        let from = item.envelope_from.clone().unwrap_or_default();
        let mut left = Vec::new();
        let mut said = Vec::new();
        let mut tries = vec![item.to.clone()];
        while let Some(to) = tries.pop() {
            match send(&from, &to, copy) {
                Ok(()) => said.push(format!(
                    "{}: the list's copy sent to {}",
                    item.id,
                    to.join(", ")
                )),
                Err((true, _)) if to.len() > 1 => {
                    tries.extend(to.iter().rev().map(|r| vec![r.clone()]));
                }
                Err((true, why)) => {
                    said.push(format!(
                        "{}: the list's copy refused for {}: {why}",
                        item.id,
                        to.join(", ")
                    ));
                }
                Err((false, why)) if now().saturating_sub(item.queued) > GIVE_UP_S => {
                    said.push(format!(
                        "{}: the list's copy given up for {}: {why}",
                        item.id,
                        to.join(", ")
                    ));
                }
                Err((false, why)) => {
                    left.extend(to.iter().cloned());
                    said.push(format!(
                        "{}: will try the list's copy again for {}: {why}",
                        item.id,
                        to.join(", ")
                    ));
                }
            }
        }
        (left, said)
    }

    /// One message: the recipients still to try, and what was said.
    fn send_one(&self, item: &Outgoing, send: &Submit<'_>) -> (Vec<String>, Vec<String>) {
        let Some(message) = base64url::decode(&item.air).and_then(|a| Message::from_air(&a).ok())
        else {
            return (
                Vec::new(),
                vec![format!("{}: not a message, dropped", item.id)],
            );
        };
        let from = message.from().unwrap_or("").to_owned();
        let who = radiopost::address::lowercase(&from);
        let (name, known, ids) = {
            let office = self.office();
            let ids: BTreeMap<String, String> = office.thread_ids();
            (
                office.state.names.get(&who).cloned().unwrap_or_default(),
                office.known_post_offices(),
                ids,
            )
        };
        let carried = item
            .route
            .as_ref()
            .map_or_else(Carried::default, |r| Carried {
                operator: r.operator.clone(),
                gateways: r.gateways.clone(),
                started: r.started,
                session: r.session.clone(),
                proof: match (
                    base64url::decode(&r.credential),
                    base64url::decode(&r.statement),
                    base64url::decode(&r.signature),
                ) {
                    (Some(c), Some(s), Some(g)) if !c.is_empty() => Some((c, s, g)),
                    _ => None,
                },
            });
        let message_id = |cid: &[u8]| ids.get(&radiopost::cbor::hex(cid)).cloned();
        // RP-6 §4's part for other RadioPost post offices; this post office's own users get the
        // email alone in their mail-server mailboxes (§2.6), with no part for their mail programs
        let (radiopost, others): (Vec<String>, Vec<String>) = item
            .to
            .iter()
            .cloned()
            .partition(|r| known.contains(&mail::domain_of(r)) && !self.ours(r));
        let mut left = Vec::new();
        let mut failed = Vec::new();
        let mut said = Vec::new();
        let compress = self.settings().compress;
        for (group, with_part) in [(radiopost, true), (others, false)] {
            if group.is_empty() {
                continue;
            }
            let (_, email) = mail::from_message(
                &message,
                &Leaving {
                    display_name: &name,
                    path: &carried,
                    message_id: &message_id,
                    with_part: with_part && carried.proof.is_some(),
                    compress,
                    templates: &self.office().held_templates(),
                },
            );
            let mut tries = vec![group.clone()];
            while let Some(to) = tries.pop() {
                match send(&from, &to, &email) {
                    Ok(()) => {
                        let cid = message.content_id();
                        let mid = format!("<{}@{}>", cid.text(), mail::domain_of(&from));
                        self.office().email_sent(&mid, &cid);
                        said.push(format!("{}: sent to {}", item.id, to.join(", ")));
                    }
                    // one recipient refused fails the whole transaction: each on its own, then
                    Err((true, _)) if to.len() > 1 => {
                        tries.extend(to.iter().rev().map(|r| vec![r.clone()]));
                    }
                    Err((true, why)) => {
                        failed.extend(to.iter().map(|r| format!("{r}: {why}")));
                        said.push(format!("{}: refused for {}: {why}", item.id, to.join(", ")));
                    }
                    Err((false, why)) if now().saturating_sub(item.queued) > GIVE_UP_S => {
                        failed.extend(
                            to.iter()
                                .map(|r| format!("{r}: not reached in three days ({why})")),
                        );
                        said.push(format!(
                            "{}: given up for {}: {why}",
                            item.id,
                            to.join(", ")
                        ));
                    }
                    Err((false, why)) => {
                        left.extend(to.iter().cloned());
                        said.push(format!(
                            "{}: will try again for {}: {why}",
                            item.id,
                            to.join(", ")
                        ));
                    }
                }
            }
        }
        self.tell_failed(item, &message, &from, failed, &mut said);
        (left, said)
    }

    /// The recipients that failed for good: a user here, whose mail-server mailbox refused it,
    /// still has it by radio, so the operator's log says so; the sender is told of the others
    /// (RP-6 §3.3).
    fn tell_failed(
        &self,
        item: &Outgoing,
        message: &Message,
        from: &str,
        failed: Vec<String>,
        said: &mut Vec<String>,
    ) {
        let failed: Vec<String> = failed
            .into_iter()
            .filter(|line| {
                let r = line.split_once(": ").map_or(line.as_str(), |(r, _)| r);
                let here = self.ours(r);
                if here {
                    said.push(format!(
                        "{}: kept only in the radio mailbox of {r}",
                        item.id
                    ));
                }
                !here
            })
            .collect();
        if !failed.is_empty() {
            self.tell_not_delivered(message, from, &failed);
        }
    }

    /// RP-6 §3.3: the sender is told, in their mailbox, which recipients failed and why.
    fn tell_not_delivered(&self, message: &Message, from: &str, lines: &[String]) {
        if !self.ours(from) {
            return;
        }
        let mut office = self.office();
        let at = now();
        office.at(at);
        let subject = message
            .map()
            .get(radiopost::message::key::SUBJECT)
            .and_then(radiopost::cbor::Value::as_text)
            .unwrap_or("")
            .to_owned();
        let domain = mail::domain_of(from);
        let none = |_: &str| None;
        let message_left = mail::not_delivered(
            &Bounce {
                domain: &domain,
                sender: from,
                arrival: at,
                sent: &none,
            },
            &subject,
            lines,
            Some(message.content_id().0),
        );
        if let Ok(m) = message_left {
            office.email_arrived(from, &m, true, None);
        }
        self.save(&office);
    }
}

/// An operator's hand on what waits in `outgoing` (the desk's **Mail out**, the operator's
/// `POST /outgoing`), on every entry of the message `id`: `hold` keeps it from being tried,
/// `retry` tries it at the next pass with its [`GIVE_UP_S`] counted afresh from `at`, `drop`
/// takes it away. What was done, or the HTTP status and why not.
///
/// # Errors
///
/// `400` for another action, `404` when no entry has that ID.
pub fn act_on_outgoing(
    outgoing: &mut Vec<Outgoing>,
    id: &str,
    action: &str,
    at: u64,
) -> Result<Json, (u16, String)> {
    if !matches!(action, "hold" | "retry" | "drop") {
        return Err((400, format!("no action {action:?}: hold, retry or drop")));
    }
    let to: Vec<String> = outgoing
        .iter()
        .filter(|o| o.id == id)
        .flat_map(|o| o.to.iter().cloned())
        .collect();
    if to.is_empty() {
        return Err((404, format!("nothing waits with the ID {id}")));
    }
    match action {
        "drop" => outgoing.retain(|o| o.id != id),
        _ => {
            for o in outgoing.iter_mut().filter(|o| o.id == id) {
                o.held = action == "hold";
                if action == "retry" {
                    o.queued = at;
                }
            }
        }
    }
    Ok(json!({"id": id, "action": action, "to": to}))
}

/// When the oldest entry of `outgoing` that is still tried was queued: none when every one is
/// held or nothing waits.
#[must_use]
pub fn oldest_tried(outgoing: &[Outgoing]) -> Option<u64> {
    outgoing.iter().filter(|o| !o.held).map(|o| o.queued).min()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{hook_answer, read_hook};

    #[test]
    fn both_shapes_of_hook_are_read() {
        let stalwart = json!({
            "context": {"stage": "data"},
            "envelope": {"from": {"address": "maria@example.com"},
                         "to": [{"address": "facundo@radiopost.org"}]},
            "message": {
                "headers": [["From", " Maria <maria@example.com>"], ["Subject", " Hola"]],
                "serverHeaders": [["Authentication-Results",
                    " mx.radiopost.org; dkim=pass header.d=example.com; dmarc=pass header.from=example.com"]],
                "contents": "Hello.\r\n"}
        });
        let h = read_hook(&stalwart);
        assert!(!h.draft);
        assert_eq!(
            (h.stage.as_str(), h.sender.as_str()),
            ("data", "maria@example.com")
        );
        assert_eq!(h.recipients, ["facundo@radiopost.org"]);
        assert_eq!(h.dmarc, "pass");
        assert_eq!(h.dkim_pass, ["example.com"]);
        let raw = String::from_utf8(h.raw.expect("the message")).expect("text");
        assert!(raw.starts_with("From: Maria <maria@example.com>\r\nSubject: Hola\r\n\r\nHello."));

        let draft = json!({
            "stage": "data",
            "envelope": {"from": {"address": null}, "to": [{"address": "facundo@radiopost.org"}]},
            "rawMessage": "RnJvbTogeEB5LnoNCg0KaGk=",
            "senderAuth": {"dmarc": "fail"}
        });
        let h = read_hook(&draft);
        assert!(h.draft);
        assert_eq!(h.sender, "");
        assert_eq!(h.dmarc, "fail");
        assert_eq!(h.raw.as_deref(), Some(&b"From: x@y.z\r\n\r\nhi"[..]));
    }

    /// Stalwart 1.1's request, as its documentation gives it: each header value keeps its
    /// leading space and its line ending, and no `Authentication-Results` comes with it.
    #[test]
    fn stalwart_1_1_headers_keep_their_line_endings() {
        let request = json!({
            "context": {
                "stage": "data",
                "client": {"ip": "192.0.2.1", "port": 34567, "ptr": "mail.example.com",
                           "helo": "mail.example.com", "activeConnections": 1},
                "server": {"name": "Stalwart v1.1.0", "port": 25, "ip": "192.0.2.2"},
                "queue": {"id": "1d6f4a2b3c"},
                "protocol": {"version": 1}
            },
            "envelope": {"from": {"address": "john@example.com"},
                         "to": [{"address": "facundo@radiopost.org"}]},
            "message": {
                "headers": [
                    ["From", " John Doe <john@example.com>\r\n"],
                    ["To", " Facundo <facundo@radiopost.org>\r\n"],
                    ["Subject", " Hello\r\n"]
                ],
                "contents": "Hello, world.\r\n",
                "size": 158
            }
        });
        let h = read_hook(&request);
        assert_eq!(h.stage, "data");
        assert!(!h.given, "1.1 gives the door no verdicts");
        assert_eq!(
            h.client,
            Some((
                "192.0.2.1".parse().expect("an address"),
                "mail.example.com".to_owned()
            ))
        );
        let raw = String::from_utf8(h.raw.expect("the message")).expect("text");
        assert_eq!(
            raw,
            "From: John Doe <john@example.com>\r\nTo: Facundo <facundo@radiopost.org>\r\n\
             Subject: Hello\r\n\r\nHello, world.\r\n"
        );
    }

    /// Whoever sends a message can write `Authentication-Results` into it: the door reads
    /// verdicts only from the mail server's own fields.
    #[test]
    fn the_messages_own_authentication_results_are_not_read() {
        let forged = " po.radiopost.org; dkim=pass header.d=hampost.org; dmarc=pass\r\n";
        let stalwart = json!({
            "context": {"stage": "data",
                        "client": {"ip": "203.0.113.9", "helo": "forger.example.net"}},
            "envelope": {"from": {"address": "eve@hampost.org"},
                         "to": [{"address": "facundo@radiopost.org"}]},
            "message": {
                "headers": [["Authentication-Results", forged],
                            ["From", " Eve <eve@hampost.org>\r\n"]],
                "contents": "Hello.\r\n"}
        });
        let h = read_hook(&stalwart);
        assert!(!h.given);
        assert!(h.dkim_pass.is_empty(), "{:?}", h.dkim_pass);
        assert_eq!(h.dmarc, "");

        let draft = json!({
            "stage": "data",
            "envelope": {"from": {"address": "eve@hampost.org"},
                         "to": [{"address": "facundo@radiopost.org"}]},
            "rawMessage": standard(&format!("Authentication-Results:{forged}From: eve@hampost.org\r\n\r\nhi")),
            "senderAuth": {"dmarc": "none"}
        });
        let h = read_hook(&draft);
        assert!(h.given);
        assert!(h.dkim_pass.is_empty(), "{:?}", h.dkim_pass);
        assert_eq!(h.dmarc, "none");
    }

    fn standard(text: &str) -> String {
        let b64 = radiopost::base64url::encode(text.as_bytes())
            .replace('-', "+")
            .replace('_', "/");
        let pad = "=".repeat((4 - b64.len() % 4) % 4);
        format!("{b64}{pad}")
    }

    #[test]
    fn the_operators_log_names_the_addresses_the_reply_and_why() {
        assert_eq!(
            super::door_log(
                "refused",
                "stranger@example.net",
                &["kk4oda@radiopost.org".to_owned()],
                "rcpt",
                "550 5.7.1",
                "the envelope sender is not on the accept list"
            ),
            "door: refused <stranger@example.net> to <kk4oda@radiopost.org> at RCPT TO, \
             550 5.7.1: the envelope sender is not on the accept list"
        );
        assert_eq!(
            super::door_log(
                "took",
                "",
                &["a@radiopost.org".to_owned(), "b@radiopost.org".to_owned()],
                "data",
                "250 2.0.0",
                ""
            ),
            "door: took <> to <a@radiopost.org>, <b@radiopost.org> at DATA, 250 2.0.0"
        );
    }

    /// RP-6 §2.7: the mail server is told to deliver nothing at a list's address, in either
    /// shape: one recipient of several taken out, or the whole message discarded.
    #[test]
    fn a_lists_recipient_is_left_out_of_the_mail_servers_delivery() {
        use super::hook_taking;
        let lists = [
            "ares@radiopost.org".to_owned(),
            "nets@radiopost.org".to_owned(),
        ];
        let mixed = [
            "ARES@radiopost.org".to_owned(),
            "facundo@radiopost.org".to_owned(),
            "nets@radiopost.org".to_owned(),
        ];
        let (_, body) = hook_taking(false, &mixed, &lists);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).expect("JSON"),
            json!({"action": "accept", "modifications": [
                {"type": "deleteRecipient", "value": "ares@radiopost.org"},
                {"type": "deleteRecipient", "value": "nets@radiopost.org"}]})
        );
        let (_, body) = hook_taking(true, &mixed, &lists);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).expect("JSON"),
            json!({"delete": [{"path": "/envelope/to/2"}, {"path": "/envelope/to/0"}]}),
            "the last place first, so the others keep theirs"
        );
        let only = ["ares@radiopost.org".to_owned()];
        assert_eq!(
            hook_taking(false, &only, &lists).1,
            r#"{"action":"discard"}"#
        );
        assert_eq!(
            hook_taking(true, &only, &lists).1,
            r#"{"set":[{"path":"/action","value":"discard"}]}"#
        );
        let none = ["facundo@radiopost.org".to_owned()];
        assert_eq!(
            hook_taking(false, &none, &lists).1,
            r#"{"action":"accept"}"#
        );
        assert_eq!(hook_taking(true, &none, &lists).0, 204);
    }

    #[test]
    fn answers_take_the_shape_of_the_request() {
        assert_eq!(hook_answer(true, "250 2.0.0", "").0, 204);
        assert_eq!(
            hook_answer(false, "250 2.1.5", "").1,
            r#"{"action":"accept"}"#
        );
        let (_, body) = hook_answer(false, "550 5.7.1", "Ask them to add you.");
        let j: serde_json::Value = serde_json::from_str(&body).expect("JSON");
        assert_eq!(j["action"], "reject");
        assert_eq!(j["response"]["status"], 550);
        assert_eq!(j["response"]["enhanced_status"], "5.7.1");
        assert_eq!(j["response"]["message"], "Ask them to add you.");
        let (_, body) = hook_answer(true, "554 5.7.1", "No.");
        let j: serde_json::Value = serde_json::from_str(&body).expect("JSON");
        assert_eq!(j["set"][0]["value"], "reject");
        assert_eq!(j["set"][1]["value"]["code"], 554);
    }
}
