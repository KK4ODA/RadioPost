// SPDX-License-Identifier: MIT OR Apache-2.0
//! Mail as `.eml` files (wishlist W5): a message written out as the email RP-6 §3.1 makes of it,
//! for any mail program to open and for backups, and an email read back in as the message RP-6
//! §2.4 makes of it. The client keeps its own store of canonical messages (RP-2 §3), whose bytes
//! the content IDs name; these files are copies, never the store.
//!
//! The email is written as the post office writes it, by its own code, so a file opened in a mail
//! program reads as the same message does at the recipient's. A message read back keeps what an
//! email carries: a form comes back as its text, a file as a file. An email whose `Message-ID`
//! names a message this client already holds is not read in twice.

use crate::store::{Error, Store};
use radiopost::cbor::Value;
use radiopost::crypto::ContentId;
use radiopost::forms::Template;
use radiopost::message::{Message, key};
use radiopost_postoffice::mail;

/// A message as an `.eml` file: the file's name and its bytes. `templates` are the forms this
/// client holds, for a form's text.
#[must_use]
pub fn email_of(store: &Store, message: &Message, templates: &[Template]) -> (String, Vec<u8>) {
    // a reply names the message it answers by that message's Message-ID, as the post office
    // writes it, when this client holds that message
    let message_id = |replied: &[u8]| -> Option<String> {
        let id = ContentId(<[u8; 12]>::try_from(replied).ok()?);
        let earlier = store.message(&id).ok()?;
        let domain = mail::domain_of(earlier.from().unwrap_or(""));
        Some(format!("<{}@{domain}>", id.text()))
    };
    let path = mail::Carried::default();
    let (_, bytes) = mail::from_message(
        message,
        &mail::Leaving {
            display_name: "",
            path: &path,
            message_id: &message_id,
            with_part: false,
            compress: false,
            templates,
        },
    );
    (file_name(message), bytes)
}

/// Every message in the Inbox, Sent and Outbox written as `.eml` files under `dir`, a folder a
/// box (wishlist W5). Answers how many files were written.
///
/// # Errors
///
/// A file cannot be written.
pub fn export_all(
    store: &Store,
    templates: &[Template],
    dir: &std::path::Path,
) -> Result<usize, Error> {
    let boxes: [(&str, Vec<ContentId>); 3] = [
        ("Inbox", store.inbox.iter().map(|a| a.id).collect()),
        ("Sent", store.sent.clone()),
        ("Outbox", store.outbox.iter().map(|w| w.id).collect()),
    ];
    let mut written = 0;
    for (name, ids) in boxes {
        for id in ids {
            let Ok(message) = store.message(&id) else {
                continue;
            };
            let (file, bytes) = email_of(store, &message, templates);
            crate::downloads::write_new(&dir.join(name), &file, &bytes)?;
            written += 1;
        }
    }
    Ok(written)
}

/// The file's name: the date, the subject and the short content ID, so files sort by date and
/// two messages with one subject never share a name.
fn file_name(message: &Message) -> String {
    let map = message.map();
    let date = map.get(key::DATE).and_then(Value::as_u64).unwrap_or(0);
    let subject = map
        .get(key::SUBJECT)
        .and_then(Value::as_text)
        .unwrap_or("")
        .trim();
    let subject = if subject.is_empty() {
        "no subject"
    } else {
        subject
    };
    let short: String = message.content_id().text().chars().take(8).collect();
    format!("{} {subject} {short}.eml", day(date))
}

/// A UTC date as `YYYY-MM-DD`.
#[must_use]
pub fn day(t: u64) -> String {
    mail::iso(t).chars().take(10).collect()
}

/// What reading an email in did.
#[derive(Debug, PartialEq, Eq)]
pub enum Imported {
    /// Put in the inbox.
    Inbox(ContentId),
    /// Its sender is this account: put in Sent.
    Sent(ContentId),
    /// Its `Message-ID` names a message this client holds.
    AlreadyHere(ContentId),
}

/// The content ID a `Message-ID` names, when it is one RP-6 §3.1 wrote (`<content ID@domain>`).
fn named_id(raw: &[u8]) -> Option<ContentId> {
    let email = mail::parse(raw)?;
    let id = email.message_id()?;
    let local = id.trim_matches(['<', '>']).split('@').next()?;
    ContentId::from_text(local)
}

/// Reads an email in: the message RP-6 §2.4 makes of it, nothing held back (every attachment
/// comes with it), put in the inbox, or in Sent when `me` sent it. `at` is now.
///
/// # Errors
///
/// It is not an email with a `From:` address, or it cannot be kept.
pub fn import(store: &mut Store, raw: &[u8], me: &str, at: u64) -> Result<Imported, Error> {
    if let Some(id) = named_id(raw)
        && store.message(&id).is_ok()
    {
        return Ok(Imported::AlreadyHere(id));
    }
    let held_here = |message_id: &str| -> Option<[u8; 12]> {
        let local = message_id.trim_matches(['<', '>']).split('@').next()?;
        let id = ContentId::from_text(local)?;
        store.message(&id).ok().map(|_| id.0)
    };
    let converted = mail::to_message(
        raw,
        &mail::Arrival {
            arrival: at,
            attach_bytes: u64::MAX,
            max_air_bytes: u64::MAX,
            sent: &held_here,
            held_refs: Vec::new(),
            compress: false,
        },
    )?;
    let message = without_footer(converted.message);
    if radiopost::address::same(message.from().unwrap_or(""), me) {
        Ok(Imported::Sent(store.imported_sent(&message)?))
    } else {
        store.received(&message, "", at, None)?;
        Ok(Imported::Inbox(message.content_id()))
    }
}

/// The message with RP-6 §3.1's footer taken off its body, where the email ends with it: it is
/// what the post office adds to every email, never what the sender wrote. Read back, its
/// signature line has lost its trailing space.
fn without_footer(message: Message) -> Message {
    let map = message.map();
    let Some(body) = map.get(key::BODY).and_then(Value::as_text) else {
        return message;
    };
    let read_back = mail::FOOTER.replacen("-- \n", "--\n", 1);
    let Some(kept) = body
        .strip_suffix(mail::FOOTER)
        .or_else(|| body.strip_suffix(read_back.as_str()))
    else {
        return message;
    };
    let entries: Vec<(Value, Value)> = map
        .as_map()
        .unwrap_or(&[])
        .iter()
        .map(|(k, v)| match k.as_u64() {
            Some(b) if i64::try_from(b) == Ok(key::BODY) => (k.clone(), Value::text(kept)),
            _ => (k.clone(), v.clone()),
        })
        .collect();
    Message::from_map(&Value::Map(entries)).unwrap_or(message)
}

/// Reads several emails in, the oldest first by `Date:`, so a reply read in with the message it
/// answers still names it. Answers each file's outcome in the order given.
pub fn import_all(
    store: &mut Store,
    files: &[Vec<u8>],
    me: &str,
    at: u64,
) -> Vec<Result<Imported, Error>> {
    fn date(raw: &[u8]) -> Option<i64> {
        Some(mail::parse(raw)?.date()?.to_timestamp())
    }
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_key(|&i| date(&files[i]).unwrap_or(i64::MAX));
    let mut out: Vec<Option<Result<Imported, Error>>> = files.iter().map(|_| None).collect();
    for i in order {
        out[i] = Some(import(store, &files[i], me, at));
    }
    out.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::day;

    #[test]
    fn dates_are_written_as_the_calendar_has_them() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(951_782_400), "2000-02-29");
        assert_eq!(day(1_798_156_800), "2026-12-25");
    }
}
