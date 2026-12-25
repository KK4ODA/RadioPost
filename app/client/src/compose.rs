// SPDX-License-Identifier: MIT OR Apache-2.0
//! Writing a message (RP-2): its fields from what the user gave, its text normalised as RP-2 §2
//! requires (NFC, LF line endings), and the files attached.
//!
//! A reply, a reply to all or a forward starts from the message it answers ([`answer`], W1).

use radiopost::cbor::Value;
use radiopost::message::{Message, key};
use unicode_normalization::UnicodeNormalization;

/// A file attached (RP-2 §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Its name.
    pub name: String,
    /// Its Internet media type.
    pub media_type: String,
    /// Its bytes.
    pub data: Vec<u8>,
}

/// What a message says, before it is encoded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    /// The sender's address.
    pub from: String,
    /// Recipients.
    pub to: Vec<String>,
    /// Copy recipients.
    pub cc: Vec<String>,
    /// When it was written, Unix seconds.
    pub date: u64,
    /// The subject.
    pub subject: String,
    /// The text.
    pub body: String,
    /// Files attached.
    pub files: Vec<File>,
    /// 0 routine, 1 priority, 2 emergency.
    pub priority: u64,
    /// The content ID of the message this answers.
    pub reply_to: Option<[u8; 12]>,
    /// A filled-in form (RP-2 §8): its template's fingerprint and its values.
    pub form: Option<radiopost::forms::Form>,
}

/// RP-0 §4.3: NFC, and a single LF for every line ending.
#[must_use]
pub fn normalise(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .nfc()
        .collect()
}

/// RP-0 §6.2: an address as RadioPost writes it, both parts in lowercase, so `Ana@…` and
/// `ana@…` are one address in the list, in a message and on the air.
#[must_use]
pub fn address(text: &str) -> String {
    radiopost::address::lowercase(text.trim())
}

/// The characters a local part may hold besides letters and digits: RFC 5322's `atext`.
const ATEXT: &str = "!#$%&'*+-/=?^_`{|}~";

/// RP-0 §6.2: an Internet mail address (RFC 5322's `addr-spec`, in its dot-atom form), checked as
/// a user typed it, and returned in lowercase, both parts. Checked here, where the user can
/// still correct it: a mistyped address would otherwise go on the air and fail at the post office.
///
/// # Errors
///
/// It is not an address, with the reason in the user's words.
pub fn checked_address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let wrong = |why: &str| {
        Err(format!(
            "\u{201c}{text}\u{201d} is not an email address: {why}"
        ))
    };
    let Some((local, domain)) = text.rsplit_once('@') else {
        return wrong("it has no @");
    };
    if local.is_empty() {
        return wrong("nothing comes before the @");
    }
    if domain.is_empty() {
        return wrong("nothing comes after the @");
    }
    if text.len() > 254 || local.len() > 64 {
        return wrong("it is too long");
    }
    if !local
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ATEXT.contains(ch))
    {
        return wrong("the part before the @ holds a character an address cannot");
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return wrong("a dot at the start or end of the name, or two in a row");
    }
    if domain.starts_with('[') {
        return wrong("write the domain's name, not its numbers");
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return wrong("the domain needs a dot, as in example.org");
    }
    for label in &labels {
        let fine = !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
        if !fine {
            return wrong(
                "the domain holds an empty part, a character a domain cannot, or a - at a part's start or end",
            );
        }
    }
    if labels
        .last()
        .is_some_and(|tld| tld.chars().all(|ch| ch.is_ascii_digit()))
    {
        return wrong("the domain ends in numbers");
    }
    Ok(address(text))
}

/// The addresses in what a user typed in To or Cc: separated by commas, semicolons, new lines or
/// spaces, each a plain address or a name with the address in angle brackets
/// (`Maria <maria@example.com>`, `"Pérez, Ana" <ana@example.org>`), whose name is left out.
/// Each is checked ([`checked_address`]); one given twice is kept once.
///
/// # Errors
///
/// The first entry that is not an address.
pub fn parse_addresses(text: &str) -> Result<Vec<String>, String> {
    Ok(parse_named(text)?.into_iter().map(|(_, a)| a).collect())
}

/// As [`parse_addresses`], each address with the name written before it, without its quotes:
/// what the address list keeps.
///
/// # Errors
///
/// The first entry that is not an address.
pub fn parse_named(text: &str) -> Result<Vec<(Option<String>, String)>, String> {
    let mut entries = Vec::new();
    let (mut quoted, mut angled, mut entry) = (false, false, String::new());
    for ch in text.chars() {
        match ch {
            '"' if !angled => quoted = !quoted,
            '<' if !quoted => angled = true,
            '>' if !quoted => angled = false,
            ',' | ';' | '\n' | '\r' if !quoted && !angled => {
                entries.push(std::mem::take(&mut entry));
                continue;
            }
            _ => {}
        }
        entry.push(ch);
    }
    entries.push(entry);
    let mut found: Vec<(Option<String>, String)> = Vec::new();
    for entry in entries.iter().map(|e| e.trim()).filter(|e| !e.is_empty()) {
        let named = match (entry.find('<'), entry.rfind('>')) {
            (Some(open), Some(close)) if open < close && entry[close + 1..].trim().is_empty() => {
                let name = entry[..open].trim().trim_matches('"').trim();
                vec![(
                    Some(name.to_owned()).filter(|n| !n.is_empty()),
                    checked_address(&entry[open + 1..close])?,
                )]
            }
            (None, None) => entry
                .split_whitespace()
                .map(|a| Ok((None, checked_address(a)?)))
                .collect::<Result<_, String>>()?,
            _ => {
                return Err(format!(
                    "\u{201c}{entry}\u{201d} is not an email address: write it as \
                     name@example.org, or Name <name@example.org>"
                ));
            }
        };
        for (name, a) in named {
            if !found.iter().any(|(_, x)| *x == a) {
                found.push((name, a));
            }
        }
    }
    Ok(found)
}

/// A date as people read it, UTC (RP-0 §4.4): `2026-11-09 14:30Z`.
#[must_use]
pub fn utc(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // civil from days (H. Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60
    )
}

/// How a message is answered or passed on (W1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// To its sender, in its thread.
    Reply,
    /// To its sender, with its other recipients in Cc, in its thread.
    ReplyAll,
    /// To someone else: its text (a form's as text) and files in a new message, which answers
    /// nothing.
    Forward,
}

impl Answer {
    /// The way of that name: `reply`, `reply-all` or `forward`.
    ///
    /// # Errors
    ///
    /// No way has that name.
    pub fn named(name: &str) -> Result<Answer, String> {
        match name {
            "reply" => Ok(Answer::Reply),
            "reply-all" => Ok(Answer::ReplyAll),
            "forward" => Ok(Answer::Forward),
            _ => Err(format!(
                "{name}: a message is answered by reply, reply-all or forward"
            )),
        }
    }

    /// Its name, as [`Answer::named`] takes it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Answer::Reply => "reply",
            Answer::ReplyAll => "reply-all",
            Answer::Forward => "forward",
        }
    }
}

/// A held attachment (RP-2 §2, key 12), as a forward lists it: not included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// Its name.
    pub name: String,
    /// Its media type.
    pub media_type: String,
    /// Its size in bytes.
    pub size: u64,
}

/// What answering or forwarding a message starts with: the fields a composer fills in, which the
/// user may change, and what a forward cannot carry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Started {
    /// Recipients.
    pub to: Vec<String>,
    /// Copy recipients.
    pub cc: Vec<String>,
    /// The subject.
    pub subject: String,
    /// The text: nothing for a reply, which never quotes; the message forwarded for a forward.
    pub body: String,
    /// The files a forward carries.
    pub files: Vec<File>,
    /// What a reply answers: the original's content ID.
    pub reply_to: Option<[u8; 12]>,
    /// The original's held attachments, which a forward cannot carry: their `ref` means
    /// something only to the recipient's own post office (RP-6 §2.5).
    pub held: Vec<Held>,
}

/// `subject` with `prefix` (`Re:` or `Fwd:`) and a space before it.
fn prefixed(prefix: &str, subject: &str) -> String {
    format!("{prefix} {subject}").trim_end().to_owned()
}

/// The subject of a reply: `Re: ` and the original's, unless it starts with `Re:` already, in any
/// case.
#[must_use]
pub fn reply_subject(subject: &str) -> String {
    let already = subject
        .trim_start()
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("re:"));
    if already {
        subject.to_owned()
    } else {
        prefixed("Re:", subject)
    }
}

/// A message's text as it shows: a form's text (RP-2 §8.4), made from the template this client
/// holds (`templates`, [`crate::templates::held`]) or by number, with the sender's note below it;
/// otherwise its `body`.
#[must_use]
pub fn text_of(message: &Message, templates: &[radiopost::forms::Template]) -> String {
    radiopost::forms::shown(message, templates).unwrap_or_else(|| {
        message
            .map()
            .get(key::BODY)
            .and_then(Value::as_text)
            .unwrap_or("")
            .to_owned()
    })
}

/// The text a forward carries: a short header (`Forwarded message`, From, Date, Subject), a blank
/// line, and the original's text ([`text_of`]). Short, because every byte goes on the air.
///
/// A form goes as its text, not as the form again: its fields bound to the message's subject,
/// date and time (RP-2 §8.1) would be the forward's own, and say what the original did not.
#[must_use]
pub fn forwarded(original: &Message, templates: &[radiopost::forms::Template]) -> String {
    let map = original.map();
    let text = |k| map.get(k).and_then(Value::as_text).unwrap_or("");
    let date = map.get(key::DATE).and_then(Value::as_u64).unwrap_or(0);
    format!(
        "Forwarded message\nFrom: {}\nDate: {}\nSubject: {}\n\n{}",
        text(key::FROM),
        utc(date),
        text(key::SUBJECT),
        text_of(original, templates)
    )
}

/// A forward's text with the sender's own note above the message forwarded, a blank line between.
#[must_use]
pub fn with_note(note: &str, forwarded: &str) -> String {
    let note = note.trim_end();
    if note.trim().is_empty() {
        forwarded.to_owned()
    } else {
        format!("{note}\n\n{forwarded}")
    }
}

/// The files a message carries (RP-2 §2, key 8).
#[must_use]
pub fn files_of(message: &Message) -> Vec<File> {
    message
        .map()
        .get(key::FILES)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| {
            Some(File {
                name: f.get(1)?.as_text()?.to_owned(),
                media_type: f
                    .get(2)
                    .and_then(Value::as_text)
                    .unwrap_or("application/octet-stream")
                    .to_owned(),
                data: f.get(3)?.as_bytes()?.to_vec(),
            })
        })
        .collect()
}

/// The attachments a message lists as held at the post office (RP-2 §2, key 12).
#[must_use]
pub fn held_of(message: &Message) -> Vec<Held> {
    message
        .map()
        .get(key::HELD)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| {
            Some(Held {
                name: f.get(1)?.as_text()?.to_owned(),
                media_type: f.get(2).and_then(Value::as_text).unwrap_or("").to_owned(),
                size: f.get(3).and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect()
}

/// What answering `original` the way `how` starts with, for the account whose address is `me`.
///
/// * A reply is to the original's sender, its subject `Re: ` and the original's, its `reply_to`
///   the original's content ID (RP-2 §2, key 10), from which the post office restores
///   `In-Reply-To` and `References` (RP-6 §3.1). It never quotes the original: every byte goes on
///   the air, and the recipient's mail program shows the thread.
/// * A reply to all adds the original's To and Cc as Cc, less `me`, anything already in To, and
///   the `lists` this account is on (RP-5 §6.9): only a list's senders may write to it, and a
///   sender rarely means to answer everyone.
/// * A forward answers nothing: its subject is `Fwd: ` and the original's, its text
///   [`forwarded`], and it carries the original's files; the held ones are listed, not carried.
///
/// The priority is the user's to choose, and starts routine whatever the original's.
#[must_use]
pub fn answer(
    original: &Message,
    me: &str,
    how: Answer,
    templates: &[radiopost::forms::Template],
    lists: &[String],
) -> Started {
    let map = original.map();
    let list = |k| -> Vec<String> {
        map.get(k)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_text)
            .map(address)
            .collect()
    };
    let subject = map.get(key::SUBJECT).and_then(Value::as_text).unwrap_or("");
    let from = address(original.from().unwrap_or(""));
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    match how {
        Answer::Reply | Answer::ReplyAll => {
            let to = vec![from];
            let mut cc: Vec<String> = Vec::new();
            if how == Answer::ReplyAll {
                for a in list(key::TO).into_iter().chain(list(key::CC)) {
                    let taken = same(&a, me)
                        || lists.iter().any(|l| same(l, &a))
                        || to.iter().any(|t| same(t, &a))
                        || cc.iter().any(|c| same(c, &a));
                    if !taken {
                        cc.push(a);
                    }
                }
            }
            Started {
                to,
                cc,
                subject: reply_subject(subject),
                reply_to: Some(original.content_id().0),
                ..Started::default()
            }
        }
        Answer::Forward => Started {
            subject: prefixed("Fwd:", subject),
            body: forwarded(original, templates),
            files: files_of(original),
            held: held_of(original),
            ..Started::default()
        },
    }
}

/// The bytes a message takes on the air: its air form, compressed when that is smaller, as a
/// session sends it (RP-2 §4).
#[must_use]
pub fn air_bytes(message: &Message) -> usize {
    use radiopost::message::Compression;
    message
        .air_form(Compression::None)
        .len()
        .min(message.air_form(Compression::Deflate).len())
}

/// A media type for a file's name, for the common kinds; anything else is octets.
#[must_use]
pub fn media_type(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "txt" => "text/plain",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" | "heif" => "image/heic",
        "pdf" => "application/pdf",
        "csv" => "text/csv",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

impl Draft {
    /// The message, encoded deterministically.
    ///
    /// # Errors
    ///
    /// What RP-2 refuses: no recipient, a recipient that is not an address (RP-0 §6.2), or a
    /// priority above 2.
    pub fn message(&self) -> Result<Message, String> {
        if self.to.is_empty() && self.cc.is_empty() {
            return Err("a message needs a recipient (RP-2 §2)".into());
        }
        for recipient in self.to.iter().chain(&self.cc) {
            checked_address(recipient)?;
        }
        if self.priority > 2 {
            return Err("the priority is 0, 1 or 2 (RP-2 §2)".into());
        }
        let addresses = |list: &[String]| {
            Value::Array(
                list.iter()
                    .map(|a| Value::text(address(a).as_str()))
                    .collect(),
            )
        };
        let mut entries = vec![
            (key::V, Value::Uint(1)),
            (key::FROM, Value::text(address(&self.from).as_str())),
            (key::TO, addresses(&self.to)),
            (key::DATE, Value::Uint(self.date)),
            (key::SUBJECT, Value::text(normalise(&self.subject).as_str())),
            (key::BODY, Value::text(normalise(&self.body).as_str())),
        ];
        if !self.cc.is_empty() {
            entries.push((key::CC, addresses(&self.cc)));
        }
        if !self.files.is_empty() {
            let files = self
                .files
                .iter()
                .map(|f| {
                    Value::int_map(vec![
                        (1, Value::text(normalise(&f.name).as_str())),
                        (2, Value::text(f.media_type.as_str())),
                        (3, Value::bytes(&f.data)),
                    ])
                })
                .collect();
            entries.push((key::FILES, Value::Array(files)));
        }
        if self.priority > 0 {
            entries.push((key::PRIORITY, Value::Uint(self.priority)));
        }
        if let Some(id) = self.reply_to {
            entries.push((key::REPLY_TO, Value::bytes(&id)));
        }
        if let Some(form) = &self.form {
            entries.push((key::FORM, checked_form(form)?.to_cbor()));
        }
        Message::from_map(&Value::int_map(entries)).map_err(|e| format!("not a message: {}", e.0))
    }
}

/// A form from the command line: the template named by its fingerprint, or by the start of its
/// name (`ics-213`), and `N=VALUE` fields, each value read as its field's type ([`value_from_text`]).
/// A `rows` field takes one row a `--field`, its cells in the columns' order joined by `|`, an
/// empty cell left out: `--field 14="2026-11-24 14:05|KK4ODA||Shelter open"`.
///
/// # Errors
///
/// No such template, a field it does not have, or a value that does not read as its type.
pub fn form_from_args(
    which: &str,
    fields: &[String],
    templates: &[radiopost::forms::Template],
) -> Result<radiopost::forms::Form, String> {
    use radiopost::forms::Kind;
    let wanted = which.to_lowercase();
    let template = templates
        .iter()
        .find(|x| {
            radiopost::cbor::hex(&x.fingerprint()) == wanted
                || x.name.to_lowercase().starts_with(&wanted)
        })
        .ok_or_else(|| format!("no form {which}: `radiopost forms` lists them"))?;
    let mut values: Vec<(u64, Value)> = Vec::new();
    for given in fields {
        let (n, text) = given
            .split_once('=')
            .ok_or_else(|| format!("--field {given}: write it N=VALUE"))?;
        let n: u64 = n
            .trim()
            .parse()
            .map_err(|_| format!("--field {given}: N is a number"))?;
        let field = template
            .field(n)
            .ok_or_else(|| format!("{} has no field {n}", template.name))?;
        let said = |why: String| format!("field {n} ({}): {why}", field.label);
        if field.kind == Kind::Rows {
            let row = row_from_text(field, text).map_err(said)?;
            match values.iter_mut().find(|(m, _)| *m == n) {
                Some((_, Value::Array(rows))) => rows.push(row),
                _ => values.push((n, Value::Array(vec![row]))),
            }
            continue;
        }
        let text = if field.kind == Kind::Text {
            text.replace("\\n", "\n")
        } else {
            text.to_owned()
        };
        let value = value_from_text(field, &text).map_err(said)?;
        values.retain(|(other, _)| *other != n);
        values.push((n, value));
    }
    values.sort_by_key(|(n, _)| *n);
    checked_form(&radiopost::forms::Form {
        template: template.fingerprint(),
        values,
    })
}

/// A value typed for a field (RP-2 §8.1), read as its type: a date `YYYY-MM-DD`; a time `HH:MM`
/// and a date and time `YYYY-MM-DD HH:MM`, both UTC; a number in decimal, with as many places as
/// its `scale` at most, its unit after it or not; a choice by its text or number; several choices
/// by their texts or numbers joined by `,`; a check `yes` or `no`; a position as
/// [`position_from_text`] reads it.
///
/// # Errors
///
/// The text does not read as the field's type, or the field takes no value (a heading).
pub fn value_from_text(field: &radiopost::forms::Field, text: &str) -> Result<Value, String> {
    use radiopost::forms::Kind;
    let bad = || format!("{text:?} is not a {}", field.kind.name());
    let trimmed = text.trim();
    Ok(match field.kind {
        Kind::Line | Kind::Text => Value::text(text),
        Kind::Date => Value::Uint(date_from_text(trimmed).ok_or_else(bad)?),
        Kind::Time => Value::Uint(time_from_text(trimmed).ok_or_else(bad)?),
        Kind::Datetime => {
            let (date, time) = trimmed.split_once([' ', 'T']).ok_or_else(|| {
                format!("{text:?} is not a date and time: write YYYY-MM-DD HH:MM")
            })?;
            let days = date_from_text(date.trim()).ok_or_else(bad)?;
            let minutes =
                time_from_text(time.trim().trim_end_matches("UTC").trim()).ok_or_else(bad)?;
            Value::Uint(days * 1440 + minutes)
        }
        Kind::Number => {
            let digits = field
                .unit
                .as_deref()
                .and_then(|unit| trimmed.strip_suffix(unit))
                .unwrap_or(trimmed)
                .trim();
            let places = u32::try_from(field.scale.unwrap_or(0)).unwrap_or(0);
            Value::int(scaled(digits, places).ok_or_else(|| match places {
                0 => format!("{text:?} is not a whole number"),
                p => format!("{text:?} is not a number with {p} decimal places at most"),
            })?)
        }
        Kind::Choice => Value::Uint(choice_index(field, trimmed).ok_or_else(bad)?),
        Kind::Multi => {
            let names: Vec<&str> = if choice_index(field, trimmed).is_some() {
                vec![trimmed]
            } else {
                trimmed.split(',').map(str::trim).collect()
            };
            let mut bits = 0u64;
            for name in names.into_iter().filter(|n| !n.is_empty()) {
                let i = choice_index(field, name)
                    .ok_or_else(|| format!("{name:?} is not one of the choices"))?;
                bits |= 1 << i;
            }
            Value::Uint(bits)
        }
        Kind::Check => match trimmed.to_lowercase().as_str() {
            "yes" | "true" | "y" => Value::Bool(true),
            "no" | "false" | "n" => Value::Bool(false),
            _ => return Err(bad()),
        },
        Kind::Position => position_from_text(trimmed)?,
        Kind::Rows => Value::Array(vec![row_from_text(field, text)?]),
        Kind::Heading => return Err("a heading takes no value".to_owned()),
    })
}

/// One row of a `rows` field: its cells in the columns' order, joined by `|`, an empty cell left
/// out.
fn row_from_text(field: &radiopost::forms::Field, text: &str) -> Result<Value, String> {
    let cells: Vec<&str> = text.split('|').collect();
    if cells.len() > field.columns.len() {
        return Err(format!(
            "a row has {} cells at most, joined by |",
            field.columns.len()
        ));
    }
    let mut row = Vec::new();
    for (column, cell) in field.columns.iter().zip(cells) {
        if cell.trim().is_empty() {
            continue;
        }
        let value = value_from_text(column, cell.trim())
            .map_err(|why| format!("{}: {why}", column.label))?;
        row.push((Value::Uint(column.n), value));
    }
    Ok(Value::Map(row))
}

/// A choice's index, by its text (whatever its case) or its number.
fn choice_index(field: &radiopost::forms::Field, text: &str) -> Option<u64> {
    field
        .choices
        .iter()
        .position(|c| c.eq_ignore_ascii_case(text))
        .map(|i| i as u64)
        .or_else(|| {
            text.parse()
                .ok()
                .filter(|i| *i < field.choices.len() as u64)
        })
}

/// A date `YYYY-MM-DD` as days since 1970-01-01.
fn date_from_text(text: &str) -> Option<u64> {
    let parts: Vec<u64> = text.split('-').filter_map(|p| p.parse().ok()).collect();
    let [year, month, day] = parts[..] else {
        return None;
    };
    days_from_civil(year, month, day)
}

/// A time `HH:MM` as minutes after midnight.
fn time_from_text(text: &str) -> Option<u64> {
    let (h, m) = text.split_once(':')?;
    let (h, m): (u64, u64) = (h.parse().ok()?, m.parse().ok()?);
    (h <= 23 && m <= 59).then_some(h * 60 + m)
}

/// A decimal `-1.25` as an integer with `places` decimal places (`-125` for 2): exactly, or
/// `None` when it has more places than that or is not a number.
fn scaled(text: &str, places: u32) -> Option<i64> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let width = usize::try_from(places).ok()?;
    if whole.is_empty() && part.is_empty()
        || !whole
            .chars()
            .chain(part.chars())
            .all(|c| c.is_ascii_digit())
        || part.len() > width
    {
        return None;
    }
    let joined = format!("{whole}{part:0<width$}");
    let magnitude: i64 = joined.parse().ok()?;
    Some(if negative { -magnitude } else { magnitude })
}

/// A position typed for a form (RP-2 §8.1): decimal degrees (`33.78123, -84.38765`, or
/// `33.78123N 84.38765W`), or a grid square (`EM73`, `EM73ts`), whose centre goes with how far
/// off it may be, half the square's diagonal. What a form shows is read back too: a locator in
/// parentheses after the degrees is left out, and `±25 m` or `±1.1 km` says how far off it may be.
///
/// # Errors
///
/// The text is not a position.
pub fn position_from_text(text: &str) -> Result<Value, String> {
    let (place, within) = match text.split_once('±') {
        Some((place, off)) => (place, Some(metres_from_text(off.trim())?)),
        None => (text, None),
    };
    let place = place.split('(').next().unwrap_or("").trim();
    let at = radioprop_geo::parse_position(place)?;
    let within = within.or_else(|| {
        place
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            .then(|| half_diagonal_m(place, at))
            .flatten()
    });
    let e7 = |degrees: f64| {
        let scaled = (degrees * 1e7).round();
        // within ±180°, so well inside an i64
        #[allow(clippy::cast_possible_truncation)]
        let whole = scaled as i64;
        whole
    };
    Ok(radiopost::forms::position_value(
        e7(at.lat),
        e7(at.lon),
        within,
    ))
}

/// How far off, `25 m` or `1.1 km`, in whole metres.
fn metres_from_text(text: &str) -> Result<u64, String> {
    let bad = || format!("{text:?} is not a distance: write it 25 m or 1.1 km");
    let (number, factor) = if let Some(km) = text.strip_suffix("km") {
        (km, 1000.0)
    } else if let Some(m) = text.strip_suffix('m') {
        (m, 1.0)
    } else {
        return Err(bad());
    };
    let value: f64 = number.trim().parse().map_err(|_| bad())?;
    let metres = (value * factor).round();
    if !(1.0..=4.1e7).contains(&metres) {
        return Err(bad());
    }
    // checked above to lie between 1 and the Earth's circumference
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = metres as u64;
    Ok(whole)
}

/// Half the diagonal of a grid square, in whole metres rounded up: how far its centre may be
/// from a station somewhere in it.
fn half_diagonal_m(square: &str, centre: radioprop_geo::LatLon) -> Option<u64> {
    let (lon_cell, lat_cell) = match square.len() {
        4 => (2.0, 1.0),
        6 => (2.0 / 24.0, 1.0 / 24.0),
        8 => (2.0 / 240.0, 1.0 / 240.0),
        _ => return None,
    };
    let corner = |sign: f64| radioprop_geo::LatLon {
        lat: centre.lat + sign * lat_cell / 2.0,
        lon: centre.lon + sign * lon_cell / 2.0,
    };
    let metres = (radioprop_geo::distance_km(corner(-1.0), corner(1.0)) * 500.0).ceil();
    // a square's diagonal is a few hundred kilometres at most
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = metres as u64;
    Some(whole)
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar, if it is one on or after.
fn days_from_civil(y: u64, m: u64, d: u64) -> Option<u64> {
    let month_days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let in_month =
        month_days.get(usize::try_from(m.checked_sub(1)?).ok()?)? + u64::from(leap && m == 2);
    if y < 1970 || d == 0 || d > in_month {
        return None;
    }
    // Howard Hinnant's days_from_civil
    let y = if m <= 2 { y - 1 } else { y };
    let era = y / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// A form as it goes: its text values normalised (RP-0 §4.3), and filling its template when this
/// client holds it (RP-2 §8.2: a client sends no values that do not).
///
/// # Errors
///
/// The values do not fill the template, and why.
pub fn checked_form(form: &radiopost::forms::Form) -> Result<radiopost::forms::Form, String> {
    let values: Vec<(u64, Value)> = form
        .values
        .iter()
        .map(|(n, v)| match v {
            Value::Text(t) => (*n, Value::text(normalise(t).as_str())),
            other => (*n, other.clone()),
        })
        .collect();
    let form = radiopost::forms::Form {
        template: form.template,
        values,
    };
    let templates = radiopost::forms::Template::published();
    if let Some(t) = templates.iter().find(|t| t.fingerprint() == form.template)
        && let Some(why) = t.problem(&form.values)
    {
        return Err(format!("the form is not filled in: {why} (RP-2 §8.2)"));
    }
    Ok(form)
}

#[cfg(test)]
mod tests {
    use super::{
        Draft, File, checked_address, days_from_civil, form_from_args, forwarded, normalise,
        parse_addresses, position_from_text, reply_subject, text_of, utc, value_from_text,
        with_note,
    };
    use radiopost::cbor::Value;

    /// RP-2 §8's test template, with every type (`vectors/forms.json`, `every_type`).
    fn every_type() -> radiopost::forms::Template {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vectors/forms.json");
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("forms.json"))
                .expect("JSON");
        radiopost::forms::Template::from_value(&v["every_type"]["template"]).expect("it reads")
    }

    fn ints(v: &Value) -> Vec<i64> {
        v.as_array()
            .expect("a list")
            .iter()
            .map(|x| x.as_i64().expect("an integer"))
            .collect()
    }

    #[test]
    fn a_position_is_typed_as_degrees_or_a_grid_square_and_read_back_as_shown() {
        // degrees, as decimals or with their hemispheres, to the ten-millionth
        let here = [337_812_300, -843_876_500];
        assert_eq!(
            ints(&position_from_text("33.78123, -84.38765").expect("degrees")),
            here
        );
        assert_eq!(
            ints(&position_from_text("33.78123N 84.38765W").expect("N, W")),
            here
        );
        // a grid square's centre, with half its diagonal: EM73 is 2° by 1°, about 216 km corner
        // to corner at 33.5° N
        let square = ints(&position_from_text("EM73").expect("a square"));
        assert_eq!(square[..2], [335_000_000, -850_000_000]);
        assert!((107_000..=109_000).contains(&square[2]), "{square:?}");
        let small = ints(&position_from_text("EM73ts").expect("a subsquare"));
        assert!((4_000..=5_000).contains(&small[2]), "{small:?}");
        // what a form shows is read back as it went
        let shown = "33.5, -85.0 (EM73mm) ±108 km";
        assert_eq!(
            ints(&position_from_text(shown).expect("shown")),
            [335_000_000, -850_000_000, 108_000]
        );
        assert_eq!(
            ints(&position_from_text("33.78123, -84.38765 (EM73ts) ±25 m").expect("metres")),
            [337_812_300, -843_876_500, 25]
        );
        assert!(position_from_text("33.7, -84.3 ±25 ft").is_err());
        assert!(position_from_text("91, 0").is_err());
        assert!(position_from_text("Atlanta").is_err());
    }

    #[test]
    fn each_type_is_typed_as_its_field_reads_it() {
        let t = every_type();
        let field = |n| t.field(n).expect("a field");
        let read = |n, text: &str| value_from_text(field(n), text);
        // a date and time, UTC, as the composer's box writes it too
        let minutes = 1_794_235_200 / 60 - 35;
        assert_eq!(read(4, "2026-11-09 14:05"), Ok(Value::Uint(minutes)));
        assert_eq!(read(4, "2026-11-09T14:05"), Ok(Value::Uint(minutes)));
        assert_eq!(read(4, "2026-11-09 14:05 UTC"), Ok(Value::Uint(minutes)));
        assert!(read(4, "14:05").is_err());
        // several choices, by text or number; one whose text has no comma
        assert_eq!(read(6, "Roof, Flooding"), Ok(Value::Uint(5)));
        assert_eq!(read(6, "power lines down,0"), Ok(Value::Uint(9)));
        assert!(read(6, "Roof, Hail").is_err());
        // a decimal exactly, its unit or not; never more places than its scale
        assert_eq!(read(7, "1.25"), Ok(Value::Uint(125)));
        assert_eq!(read(7, "1.25 in"), Ok(Value::Uint(125)));
        assert_eq!(read(7, "2"), Ok(Value::Uint(200)));
        assert_eq!(read(7, "-0.5"), Ok(Value::int(-50)));
        assert_eq!(read(7, ".5"), Ok(Value::Uint(50)));
        assert!(read(7, "1.255").is_err());
        assert!(read(7, "1,25").is_err());
        assert_eq!(read(8, "45 mph"), Ok(Value::Uint(45)));
        assert!(read(8, "4.5").is_err());
        // a heading takes nothing
        assert!(read(2, "x").is_err());
    }

    #[test]
    fn a_form_of_every_type_goes_from_the_command_line() {
        let t = every_type();
        let fields = [
            "1=Shelter 3",
            "3=33.78123, -84.38765",
            "4=2026-11-09 14:05",
            "6=Roof, Flooding",
            "7=1.25",
            "14=2026-11-09 14:05|KK4ODA|N0CALL|Shelter 3 open, 40 cots|Routine",
            "14=2026-11-09 14:20|N0CALL||Copied",
        ]
        .map(str::to_owned);
        // the test template is not published, so it is read here by hand, field by field
        let mut values = Vec::new();
        for f in &fields {
            let (n, text) = f.split_once('=').expect("N=VALUE");
            let n: u64 = n.parse().expect("a number");
            values.push((
                n,
                value_from_text(t.field(n).expect("a field"), text).expect("reads"),
            ));
        }
        let rows: Vec<Value> = values
            .iter()
            .filter(|(n, _)| *n == 14)
            .flat_map(|(_, v)| v.as_array().expect("rows").to_vec())
            .collect();
        values.retain(|(n, _)| *n != 14);
        values.push((14, Value::Array(rows)));
        values.sort_by_key(|(n, _)| *n);
        assert_eq!(t.problem(&values), None);
        let log = values
            .last()
            .expect("the log")
            .1
            .as_array()
            .expect("rows")
            .to_vec();
        // the second row has no To and no precedence: those cells are left out
        assert_eq!(log[1].as_map().expect("a row").len(), 3);
        // outside a rows field, `|` is only text
        let fields = ["2=EOC", "3=Shelter 3", "7=Cots | water"].map(str::to_owned);
        let form = form_from_args("ics-213", &fields, &radiopost::forms::Template::published())
            .expect("a form");
        assert_eq!(form.value(7), Some(&Value::text("Cots | water")));
    }

    #[test]
    fn a_form_from_the_command_line_goes_as_its_values() {
        assert_eq!(days_from_civil(1970, 1, 1), Some(0));
        assert_eq!(days_from_civil(2026, 11, 9), Some(20_766));
        assert_eq!(days_from_civil(2026, 2, 29), None);
        let fields = [
            "2=Duty officer, county EOC".to_owned(),
            "3=J. Park, Shelter 3 manager".to_owned(),
            "7=140 people tonight.\\nNeed 40 cots.".to_owned(),
        ];
        let form = form_from_args("ics-213", &fields, &radiopost::forms::Template::published())
            .expect("a form");
        let draft = Draft {
            from: "shelter3@radiopost.org".into(),
            to: vec!["eoc@radiopost.org".into()],
            cc: Vec::new(),
            date: 1_794_233_400,
            subject: "Cots".into(),
            body: String::new(),
            files: Vec::new(),
            priority: 0,
            reply_to: None,
            form: Some(form),
        };
        let m = draft.message().expect("a message");
        let text =
            radiopost::forms::shown(&m, &radiopost::forms::Template::published()).expect("a form");
        assert!(
            text.starts_with("ICS-213 General Message\n\nTo (name and position): Duty officer")
                && text.contains("Subject: Cots\nDate: 2026-11-09\nTime: 14:10 UTC\n")
                && text.contains("Message:\n140 people tonight.\nNeed 40 cots.\n"),
            "{text}"
        );
        // forwarded, from the command line too, the form goes as that text
        assert_eq!(text_of(&m, &radiopost::forms::Template::published()), text);
        assert!(
            forwarded(&m, &radiopost::forms::Template::published())
                .ends_with(&format!("Subject: Cots\n\n{text}"))
        );
        // what does not fill the template is not sent (RP-2 §8.2)
        let missing = form_from_args(
            "ics-213",
            &fields[..2],
            &radiopost::forms::Template::published(),
        )
        .expect_err("refused");
        assert!(missing.contains("a required field missing"), "{missing}");
        let bound = form_from_args(
            "ics-213",
            &["4=Water".to_owned()],
            &radiopost::forms::Template::published(),
        )
        .expect_err("refused");
        assert!(bound.contains("a bound field"), "{bound}");
        // a form this client does not hold (ICS-209 is not published)
        assert!(form_from_args("ics-209", &[], &radiopost::forms::Template::published()).is_err());
    }

    #[test]
    fn a_reply_to_all_leaves_out_a_list() {
        // RP-5 §6.9: Shelter 3's message to the county's list, copied to Facundo by name
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vectors/messages.json");
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("messages.json"))
                .expect("JSON");
        let hex = v["messages"]
            .as_array()
            .expect("messages")
            .iter()
            .find(|m| m["name"] == "shelter3-to-ares-cc")
            .and_then(|m| m["canonical_hex"].as_str())
            .expect("the message")
            .to_owned();
        let bytes = crate::store::unhex(&hex).expect("hex");
        let m = radiopost::message::Message::from_canonical(&bytes).expect("a message");
        let me = "facundo@radiopost.org";
        let lists = vec!["ares@radiopost.org".to_owned()];
        let all = super::answer(&m, me, super::Answer::ReplyAll, &[], &lists);
        assert_eq!(all.to, ["shelter3@radiopost.org"]);
        assert_eq!(all.cc, Vec::<String>::new(), "not the list, not Facundo");
        let unknown = super::answer(&m, me, super::Answer::ReplyAll, &[], &[]);
        assert_eq!(
            unknown.cc,
            ["ares@radiopost.org"],
            "a list not kept is any address"
        );
    }

    #[test]
    fn a_reply_says_re_once() {
        for (original, reply) in [
            ("Are you safe?", "Re: Are you safe?"),
            ("Re: Are you safe?", "Re: Are you safe?"),
            ("RE: roster", "RE: roster"),
            ("re:roster", "re:roster"),
            ("Fwd: roster", "Re: Fwd: roster"),
            ("Regarding the net", "Re: Regarding the net"),
            ("", "Re:"),
            ("Ré", "Re: Ré"),
        ] {
            assert_eq!(reply_subject(original), reply, "{original}");
        }
    }

    #[test]
    fn a_forward_puts_the_note_above() {
        let fwd = "Forwarded message\nFrom: a@b.org\n\ntext\n";
        assert_eq!(with_note("", fwd), fwd);
        assert_eq!(with_note(" \n\n", fwd), fwd);
        assert_eq!(
            with_note("See below.\n\n\n", fwd),
            format!("See below.\n\n{fwd}")
        );
        assert_eq!(utc(1_794_224_400), "2026-11-09 11:40Z");
        assert_eq!(utc(0), "1970-01-01 00:00Z");
    }

    #[test]
    fn an_address_is_checked_and_written_in_lowercase() {
        for (typed, kept) in [
            ("maria@example.com", "maria@example.com"),
            (
                "  Maria.Perez+radio@Example.COM ",
                "maria.perez+radio@example.com",
            ),
            ("kk4oda@radio-post.org", "kk4oda@radio-post.org"),
            ("a_b-c@mail.example.co.uk", "a_b-c@mail.example.co.uk"),
            ("o'brien@example.ie", "o'brien@example.ie"),
        ] {
            assert_eq!(checked_address(typed).as_deref(), Ok(kept), "{typed}");
        }
        for (typed, why) in [
            ("maria", "it has no @"),
            ("@example.com", "nothing comes before the @"),
            ("maria@", "nothing comes after the @"),
            ("maria@example", "the domain needs a dot"),
            ("maria perez@example.com", "a character an address cannot"),
            ("Maria <maria@example.com>", "a character an address cannot"),
            ("maria..p@example.com", "two in a row"),
            (".maria@example.com", "start or end"),
            ("maria@-example.com", "a - at a part's start or end"),
            ("maria@example..com", "an empty part"),
            ("maria@exa_mple.com", "a character a domain cannot"),
            ("maria@[192.0.2.1]", "not its numbers"),
            ("maria@192.0.2.1", "ends in numbers"),
            ("maría@example.com", "a character an address cannot"),
        ] {
            let refused = checked_address(typed).expect_err(typed);
            assert!(refused.contains(why), "{typed}: {refused}");
            assert!(refused.contains(typed.trim()), "{typed}: {refused}");
        }
        let long = format!("{}@example.com", "a".repeat(65));
        assert!(
            checked_address(&long)
                .expect_err("long")
                .contains("too long")
        );
    }

    #[test]
    fn what_a_user_types_in_to_is_read_as_addresses() {
        let read = |typed: &str| parse_addresses(typed);
        assert_eq!(
            read("ana@hampost.org, maria@example.com"),
            Ok(vec!["ana@hampost.org".into(), "maria@example.com".into()])
        );
        assert_eq!(
            read("ana@hampost.org; maria@example.com\nbob@example.net  eve@example.org"),
            Ok(vec![
                "ana@hampost.org".into(),
                "maria@example.com".into(),
                "bob@example.net".into(),
                "eve@example.org".into()
            ])
        );
        assert_eq!(
            read(r#"Maria Perez <maria@Example.com>, "Lopez, Ana" <ana@hampost.org>"#),
            Ok(vec!["maria@example.com".into(), "ana@hampost.org".into()])
        );
        assert_eq!(
            read("ana@hampost.org, Ana <ana@hampost.org>,,"),
            Ok(vec!["ana@hampost.org".into()]),
            "once, and empty entries ignored"
        );
        assert_eq!(read("  "), Ok(Vec::new()));
        for typed in [
            "Maria <maria@example.com",
            "maria@example.com>",
            "<maria@example.com> Maria",
            "ana@hampost.org, maria@example",
        ] {
            let refused = read(typed).expect_err(typed);
            assert!(
                refused.contains("is not an email address"),
                "{typed}: {refused}"
            );
        }
    }

    #[test]
    fn a_draft_with_a_recipient_that_is_not_an_address_is_refused() {
        let draft = Draft {
            from: "kk4oda@radiopost.org".into(),
            to: vec!["ana@hampost.org".into()],
            cc: vec!["maria@example".into()],
            ..Draft::default()
        };
        let refused = draft.message().expect_err("refused");
        assert!(refused.contains("maria@example"), "{refused}");
    }

    #[test]
    fn text_is_nfc_with_lf() {
        assert_eq!(
            normalise("Cafe\u{301}\r\nline\rend"),
            "Caf\u{e9}\nline\nend"
        );
    }

    #[test]
    fn a_draft_becomes_a_message_rp2_reads() {
        let draft = Draft {
            from: "facundo@RadioPost.ORG".into(),
            to: vec!["ana@hampost.org".into()],
            date: 1_794_249_000,
            subject: "Hola".into(),
            body: "All well.\r\n".into(),
            files: vec![File {
                name: "map.txt".into(),
                media_type: "text/plain".into(),
                data: b"N".to_vec(),
            }],
            priority: 1,
            ..Draft::default()
        };
        let m = draft.message().expect("a message");
        assert_eq!(m.from(), Some("facundo@radiopost.org"));
        assert_eq!(m.recipients(), ["ana@hampost.org"]);
        // the same draft is the same message, so the same content ID
        assert_eq!(draft.message().expect("again").content_id(), m.content_id());
        assert!(Draft::default().message().is_err(), "no recipient");
    }
}
