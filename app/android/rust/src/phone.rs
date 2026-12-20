// SPDX-License-Identifier: MIT OR Apache-2.0
//! Phase 1: the phone as one more device of the user's RadioPost account, and its mail over the
//! Internet.
//!
//! The account is the desktop client's own home (`radiopost_client::store`), kept in the app's
//! private files: the device key, the credential, the post office, the kept gateway list and the
//! address list, in the layout the desktop uses. The phone joins an account with a device grant
//! (RP-5 §6.10), which the desktop's **Add a device** shows as a QR code.
//!
//! Mail over the Internet is the mail server's, as RP-5's opening says: the post office's
//! information names where (`mail.jmap`, `mail.imap`). The phone reads with JMAP (RFC 8620,
//! 8621) and sends with SMTP submission on port 465 of the IMAP host, so that a message to
//! another account here passes the post office's door and goes on the air as a mail program's
//! would (RP-6 §2.6): JMAP's own submission does not pass the door. A copy goes into Sent by
//! JMAP's `Email/import`. The account's mail password comes from the app with every call and is
//! never written here. What was read is kept in `phone-mail.json`, so the inbox and the messages
//! opened read with no Internet; a message written with no Internet waits in `phone-outbox.json`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use radiopost_client::{addresses, online, renewal, store::Store};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What went wrong, in words for the screen.
#[derive(Debug, uniffi::Error)]
pub enum PhoneError {
    /// Anything refused or unreachable.
    Failed { why: String },
}

impl std::fmt::Display for PhoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed { why } => f.write_str(why),
        }
    }
}

impl std::error::Error for PhoneError {}

fn failed(why: impl ToString) -> PhoneError {
    PhoneError::Failed {
        why: why.to_string(),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The account as the screens show it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Account {
    /// Enrolled: a credential is kept.
    pub enrolled: bool,
    /// The account's address.
    pub address: Option<String>,
    /// The operator's callsign.
    pub operator: Option<String>,
    /// The credential's serial.
    pub serial: Option<u64>,
    /// When the credential runs out, Unix seconds.
    pub expires: Option<u64>,
    /// Whole days left.
    pub days_left: Option<u64>,
    /// The post office's API.
    pub post_office: Option<String>,
    /// Where mail is read, once set up.
    pub jmap: Option<String>,
    /// Gateways kept for use with no Internet.
    pub gateways: u32,
    /// Messages written with no Internet, waiting to go.
    pub waiting: u32,
}

/// A folder of the mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum, Serialize, Deserialize)]
pub enum Folder {
    /// Mail received.
    Inbox,
    /// Mail sent.
    Sent,
    /// Mail deleted, in the mail server's Trash until it is emptied.
    Trash,
}

impl Folder {
    fn role(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Sent => "sent",
            Self::Trash => "trash",
        }
    }
}

/// One line of a folder's list.
#[derive(Debug, Clone, uniffi::Record, Serialize, Deserialize)]
pub struct Summary {
    /// The mail server's id of the message.
    pub id: String,
    /// The sender, as written.
    pub from: String,
    /// The recipients, as written.
    pub to: String,
    /// The subject.
    pub subject: String,
    /// The first words.
    pub preview: String,
    /// When it arrived, Unix seconds.
    pub received: u64,
    /// Read.
    pub seen: bool,
    /// Carries attachments.
    pub has_attachment: bool,
    /// Its size in bytes.
    pub size: u64,
}

/// An attachment of a message read.
#[derive(Debug, Clone, uniffi::Record, Serialize, Deserialize)]
pub struct AttachmentInfo {
    /// The mail server's id of its bytes.
    pub blob: String,
    /// Its file name.
    pub name: String,
    /// Its type.
    pub mime: String,
    /// Its size in bytes.
    pub size: u64,
}

/// A message opened.
#[derive(Debug, Clone, uniffi::Record, Serialize, Deserialize)]
pub struct Opened {
    /// Its line in the list.
    pub summary: Summary,
    /// Copied to.
    pub cc: String,
    /// The text.
    pub text: String,
    /// Its attachments.
    pub attachments: Vec<AttachmentInfo>,
}

/// An attachment to send.
#[derive(Debug, Clone, uniffi::Record, Serialize, Deserialize)]
pub struct Attachment {
    /// Its file name.
    pub name: String,
    /// Its type.
    pub mime: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// A message written.
#[derive(Debug, Clone, uniffi::Record, Serialize, Deserialize)]
pub struct Draft {
    /// To, addresses separated by commas.
    pub to: String,
    /// Cc, the same.
    pub cc: String,
    /// The subject.
    pub subject: String,
    /// The text.
    pub text: String,
    /// The attachments.
    pub attachments: Vec<Attachment>,
    /// A form filled in (RP-2 §8), its text above the note in `text`.
    #[uniffi(default = None)]
    #[serde(default)]
    pub form: Option<crate::forms::FormFill>,
}

/// One entry of the address list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Address {
    /// The address.
    pub address: String,
    /// The name, if any.
    pub name: Option<String>,
    /// As it goes in To.
    pub written: String,
}

/// A group of the address list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AddressGroup {
    /// Its name.
    pub name: String,
    /// Its members' addresses.
    pub members: Vec<String>,
}

/// A message being written, kept on this phone until it is sent or thrown away.
#[derive(Debug, Clone, uniffi::Record, Serialize, Deserialize)]
pub struct SavedDraft {
    /// Its name on this phone.
    pub id: String,
    /// What was written.
    pub draft: Draft,
    /// Whether it was to go by radio.
    pub by_radio: bool,
    /// When it was last kept (seconds).
    pub saved: u64,
}

/// Where the mail is and what was last read, kept in `phone-mail.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    jmap: Option<String>,
    smtp: Option<String>,
    inbox: Vec<Summary>,
    sent: Vec<Summary>,
    #[serde(default)]
    trash: Vec<Summary>,
    opened: Vec<Opened>,
    checked: u64,
}

const KEPT: &str = "phone-mail.json";
const OUTBOX: &str = "phone-outbox.json";
/// Messages kept a folder, newest first.
const LIST_LENGTH: usize = 100;
/// The most messages a folder keeps, however many times older ones are fetched.
const LIST_MOST: usize = 2000;
/// Messages a search returns.
const SEARCH_LENGTH: usize = 100;
const DRAFTS: &str = "phone-drafts.json";
/// Messages opened kept for reading offline.
const OPENED_KEPT: usize = 200;

/// The phone's account and mail, in a home directory of the app's own.
#[derive(uniffi::Object)]
pub struct Phone {
    home: PathBuf,
    lock: Mutex<()>,
}

#[uniffi::export]
impl Phone {
    /// The phone at `home`, made if it is not there.
    #[uniffi::constructor]
    pub fn new(home: String) -> Result<Self, PhoneError> {
        let home = PathBuf::from(home);
        std::fs::create_dir_all(&home).map_err(failed)?;
        Ok(Self {
            home,
            lock: Mutex::new(()),
        })
    }

    /// The account as it stands.
    pub fn account(&self) -> Result<Account, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let store = Store::open(&self.home).map_err(failed)?;
        let me = store.me().ok();
        let kept = self.kept();
        let gateways = store.gateways_ranked().len();
        Ok(Account {
            enrolled: me.is_some(),
            address: me.as_ref().map(|m| m.address.clone()),
            operator: me.as_ref().map(|m| m.operator.clone()),
            serial: me.as_ref().map(|m| m.serial),
            expires: me.as_ref().map(|m| m.expires),
            days_left: me.as_ref().map(|m| renewal::days_left(m.expires, now())),
            post_office: store.post_office.clone(),
            jmap: kept.jmap,
            gateways: u32::try_from(gateways).unwrap_or(u32::MAX),
            waiting: u32::try_from(self.outbox().len()).unwrap_or(u32::MAX),
        })
    }

    /// Joins the account of the device that made `grant` (RP-5 §6.10): the text of its QR code
    /// or what it copied. Returns what to tell the user.
    pub fn enroll(&self, grant: String) -> Result<String, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let said = online::enroll_granted(&mut store, grant.trim()).map_err(failed)?;
        // the gateway list, for the radio later: kept now, while there is Internet
        let _ = online::gateways(&mut store);
        Ok(said)
    }

    /// Renews the credential when its last month has come (the desktop's rule). Returns what the
    /// post office said, or nothing when it was not due.
    pub fn renew_if_due(&self) -> Result<Option<String>, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let store = Store::open(&self.home).map_err(failed)?;
        renewal::renew_if_due(&store, now(), renewal::WITHIN).map_err(failed)
    }

    /// Fetches the gateway lists again (RP-5 §4.4): how many are kept.
    pub fn refresh_gateways(&self) -> Result<u32, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut store = Store::open(&self.home).map_err(failed)?;
        let n = online::gateways(&mut store).map_err(failed)?;
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// Finds where the account's mail is (the post office's `mail`) and signs in with
    /// `password` to check it. Returns what to tell the user.
    pub fn set_up_mail(&self, password: String) -> Result<String, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let store = Store::open(&self.home).map_err(failed)?;
        let me = store.me().map_err(|_| failed("join your account first"))?;
        let domain = me.address.rsplit('@').next().unwrap_or_default().to_owned();
        let base = store
            .post_office
            .clone()
            .ok_or_else(|| failed("no post office is known: join your account again"))?;
        let info = mail_info(&domain, &base)?;
        let jmap = info["mail"]["jmap"]
            .as_str()
            .ok_or_else(|| {
                failed(format!(
                    "{domain}'s post office names no JMAP address for mail"
                ))
            })?
            .to_owned();
        let smtp = info["mail"]["imap"]
            .as_str()
            .map(|i| i.rsplit_once(':').map_or(i, |(h, _)| h).to_owned());
        if !jmap.starts_with("https://") {
            return Err(failed(format!(
                "{domain}'s mail address is not HTTPS: {jmap}"
            )));
        }
        let session = Jmap::session(&jmap, &me.address, &password)?;
        let mut kept = self.kept();
        kept.jmap = Some(jmap);
        kept.smtp = smtp;
        self.keep(&kept)?;
        Ok(format!(
            "signed in to {}'s mail as {}",
            domain, session.user
        ))
    }

    /// A folder's list: fetched again when `password` is given and the Internet answers, else
    /// what was kept. Mail written with no Internet goes first when the Internet answers.
    pub fn list(
        &self,
        folder: Folder,
        password: Option<String>,
    ) -> Result<Vec<Summary>, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        if let Some(pw) = password {
            let address = self.address()?;
            let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &pw)?;
            if folder == Folder::Inbox || folder == Folder::Sent {
                let _ = self.send_waiting_with(&jmap, &kept, &address, &pw);
            }
            // as many as were shown, so older messages fetched with `more` stay in the list
            let shown = match folder {
                Folder::Inbox => kept.inbox.len(),
                Folder::Sent => kept.sent.len(),
                Folder::Trash => kept.trash.len(),
            };
            let list = jmap.list(folder.role(), 0, shown.clamp(LIST_LENGTH, LIST_MOST))?;
            match folder {
                Folder::Inbox => kept.inbox = list,
                Folder::Sent => kept.sent = list,
                Folder::Trash => kept.trash = list,
            }
            kept.checked = now();
            self.keep(&kept)?;
        }
        Ok(match folder {
            Folder::Inbox => kept.inbox,
            Folder::Sent => kept.sent,
            Folder::Trash => kept.trash,
        })
    }

    /// Deletes a message on the mail server: from the inbox or sent it goes to the Trash, from
    /// the Trash it is gone for good. Needs the Internet. Returns what to tell the user.
    pub fn delete(&self, id: String, password: String) -> Result<String, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        let said = if kept.trash.iter().any(|s| s.id == id) {
            jmap.destroy(std::slice::from_ref(&id))?;
            kept.trash.retain(|s| s.id != id);
            "deleted for good"
        } else {
            let trash = jmap.mailbox("trash")?;
            jmap.move_to(&id, &trash)?;
            let moved = kept
                .inbox
                .iter()
                .chain(kept.sent.iter())
                .find(|s| s.id == id)
                .cloned();
            kept.inbox.retain(|s| s.id != id);
            kept.sent.retain(|s| s.id != id);
            if let Some(m) = moved {
                kept.trash.insert(0, m);
            }
            "moved to the Trash"
        };
        if said == "deleted for good" {
            kept.opened.retain(|o| o.summary.id != id);
        }
        self.keep(&kept)?;
        Ok(said.to_owned())
    }

    /// Puts a message of the Trash back: in Sent when the account wrote it, else in the inbox.
    pub fn restore(&self, id: String, password: String) -> Result<String, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        let m = kept.trash.iter().find(|s| s.id == id).cloned();
        let mine = m
            .as_ref()
            .is_some_and(|s| s.from.to_lowercase().contains(&address.to_lowercase()));
        let role = if mine { "sent" } else { "inbox" };
        let to = jmap.mailbox(role)?;
        jmap.move_to(&id, &to)?;
        kept.trash.retain(|s| s.id != id);
        if let Some(m) = m {
            let list = if mine {
                &mut kept.sent
            } else {
                &mut kept.inbox
            };
            let at = list.partition_point(|s| s.received > m.received);
            list.insert(at, m);
        }
        self.keep(&kept)?;
        Ok(format!(
            "put back in {}",
            if mine { "Sent" } else { "the Inbox" }
        ))
    }

    /// Empties the Trash on the mail server. Returns how many messages went.
    pub fn empty_trash(&self, password: String) -> Result<u32, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        let trash = jmap.mailbox("trash")?;
        let ids = jmap.ids_in(&trash)?;
        if !ids.is_empty() {
            jmap.destroy(&ids)?;
        }
        let gone: Vec<String> = kept.trash.iter().map(|s| s.id.clone()).collect();
        kept.opened
            .retain(|o| !gone.contains(&o.summary.id) && !ids.contains(&o.summary.id));
        kept.trash.clear();
        self.keep(&kept)?;
        Ok(ids.len() as u32)
    }

    /// Marks a message read or unread on the mail server.
    pub fn set_seen(&self, id: String, seen: bool, password: String) -> Result<(), PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        jmap.set_seen(&id, seen)?;
        for s in kept
            .inbox
            .iter_mut()
            .chain(kept.sent.iter_mut())
            .chain(kept.trash.iter_mut())
        {
            if s.id == id {
                s.seen = seen;
            }
        }
        for o in &mut kept.opened {
            if o.summary.id == id {
                o.summary.seen = seen;
            }
        }
        self.keep(&kept)
    }

    /// When the inbox was last read from the mail server, Unix seconds; 0 if never.
    pub fn checked(&self) -> u64 {
        self.kept().checked
    }

    /// A message opened, marked read on the mail server when `password` is given. A message
    /// opened before reads with no Internet.
    pub fn open(&self, id: String, password: Option<String>) -> Result<Opened, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        let Some(pw) = password else {
            return kept
                .opened
                .iter()
                .find(|o| o.summary.id == id)
                .cloned()
                .ok_or_else(|| failed("not kept on the phone: open it once with the Internet"));
        };
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &pw)?;
        let mut opened = jmap.get(&id)?;
        if !opened.summary.seen {
            jmap.mark_seen(&id)?;
            opened.summary.seen = true;
        }
        for s in kept.inbox.iter_mut().chain(kept.sent.iter_mut()) {
            if s.id == id {
                s.seen = true;
            }
        }
        kept.opened.retain(|o| o.summary.id != id);
        kept.opened.insert(0, opened.clone());
        kept.opened.truncate(OPENED_KEPT);
        self.keep(&kept)?;
        Ok(opened)
    }

    /// An attachment's bytes, from the mail server.
    pub fn attachment(
        &self,
        blob: String,
        name: String,
        mime: String,
        password: String,
    ) -> Result<Vec<u8>, PhoneError> {
        let kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        jmap.download(&blob, &name, &mime)
    }

    /// Sends `draft`, or keeps it to go when the Internet answers (no `password`, or no
    /// answer). Returns what to tell the user.
    pub fn send(&self, draft: Draft, password: Option<String>) -> Result<String, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let address = self.address()?;
        let to = recipients(&draft.to)?;
        let cc = recipients(&draft.cc)?;
        if to.is_empty() && cc.is_empty() {
            return Err(failed("write an address in To"));
        }
        if let Some(fill) = &draft.form
            && let Some(why) = crate::forms::problem(&self.home, fill)
        {
            return Err(failed(why));
        }
        let written: Vec<(Option<String>, String)> = to
            .iter()
            .chain(cc.iter())
            .map(|a| (None, a.clone()))
            .collect();
        let _ = addresses::remember(&self.home, &written, now());
        let kept = self.kept();
        if let Some(pw) = password {
            match self.send_now(&kept, &address, &pw, &draft) {
                Ok(said) => return Ok(said),
                Err(e) if !unreachable(&e) => return Err(e),
                Err(_) => {}
            }
        }
        let mut out = self.outbox();
        out.push(draft);
        self.keep_outbox(&out)?;
        Ok("kept on the phone: it goes when the Internet answers".to_owned())
    }

    /// Sends what waits. Returns how many went.
    pub fn send_waiting(&self, password: String) -> Result<u32, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        self.send_waiting_with(&jmap, &kept, &address, &password)
    }

    /// Messages written with no Internet, waiting.
    pub fn waiting(&self) -> Vec<Draft> {
        self.outbox()
    }

    /// Drops the waiting message at `index`.
    pub fn drop_waiting(&self, index: u32) -> Result<(), PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut out = self.outbox();
        let i = index as usize;
        if i < out.len() {
            out.remove(i);
        }
        self.keep_outbox(&out)
    }

    /// The address list, most used first, for To and Cc.
    pub fn addresses(&self) -> Vec<Address> {
        addresses::list(&self.home)
            .into_iter()
            .map(|e| Address {
                written: e.written(),
                address: e.address,
                name: e.name,
            })
            .collect()
    }

    /// The next older messages of a folder, fetched from the mail server and added to its list:
    /// the whole list. Needs the Internet.
    pub fn more(&self, folder: Folder, password: String) -> Result<Vec<Summary>, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut kept = self.kept();
        let address = self.address()?;
        let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &password)?;
        let list = match folder {
            Folder::Inbox => &mut kept.inbox,
            Folder::Sent => &mut kept.sent,
            Folder::Trash => &mut kept.trash,
        };
        if list.len() < LIST_MOST {
            let older = jmap.list(
                folder.role(),
                list.len(),
                LIST_LENGTH.min(LIST_MOST - list.len()),
            )?;
            for m in older {
                if !list.iter().any(|k| k.id == m.id) {
                    list.push(m);
                }
            }
        }
        let all = list.clone();
        self.keep(&kept)?;
        Ok(all)
    }

    /// Internet mail holding `text`: searched on the mail server, in every folder, when
    /// `password` is given; else in what this phone keeps (the lists and the messages opened).
    pub fn search(
        &self,
        text: String,
        password: Option<String>,
    ) -> Result<Vec<Summary>, PhoneError> {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let _g = self.lock.lock().map_err(failed)?;
        let kept = self.kept();
        if let Some(pw) = password {
            let address = self.address()?;
            let jmap = Jmap::session(self.jmap_url(&kept)?, &address, &pw)?;
            return jmap.search(&text);
        }
        Ok(search_kept(&kept, &text))
    }

    /// Adds `Name <address>` or an address to the address list, or renames one there.
    pub fn add_address(&self, typed: String) -> Result<Vec<Address>, PhoneError> {
        addresses::add(&self.home, &typed).map_err(failed)?;
        Ok(self.addresses())
    }

    /// Takes an address off the list.
    pub fn remove_address(&self, address: String) -> Result<Vec<Address>, PhoneError> {
        addresses::remove(&self.home, &address).map_err(failed)?;
        Ok(self.addresses())
    }

    /// The groups, by name.
    pub fn groups(&self) -> Vec<AddressGroup> {
        addresses::groups(&self.home)
            .into_iter()
            .map(|g| AddressGroup {
                name: g.name,
                members: g.members,
            })
            .collect()
    }

    /// Makes a group, or changes the one named `was`: `members` are addresses separated by commas.
    pub fn save_group(
        &self,
        was: Option<String>,
        name: String,
        members: String,
    ) -> Result<Vec<AddressGroup>, PhoneError> {
        addresses::save_group(&self.home, was.as_deref(), &name, &members).map_err(failed)?;
        Ok(self.groups())
    }

    /// Takes a group off (its members stay on the list).
    pub fn remove_group(&self, name: String) -> Result<Vec<AddressGroup>, PhoneError> {
        addresses::remove_group(&self.home, &name).map_err(failed)?;
        Ok(self.groups())
    }

    /// Reads a contacts file (vCard or CSV) into the list: what to tell the user.
    pub fn import_contacts(&self, text: String) -> Result<String, PhoneError> {
        let done = addresses::import(&self.home, &text).map_err(failed)?;
        let mut said = format!("{} added", done.added);
        if done.named > 0 {
            said += &format!(", {} named", done.named);
        }
        if done.groups > 0 {
            said += &format!(", {} groups", done.groups);
        }
        if !done.skipped.is_empty() {
            said += &format!(", {} skipped", done.skipped.len());
        }
        Ok(said)
    }

    /// The drafts kept on this phone, newest first.
    pub fn drafts(&self) -> Vec<SavedDraft> {
        let mut all = self.saved_drafts();
        all.sort_by_key(|d| std::cmp::Reverse(d.saved));
        all
    }

    /// Keeps a draft: a new one when `id` is none, else in place of that one. Returns its id.
    pub fn save_draft(
        &self,
        id: Option<String>,
        draft: Draft,
        by_radio: bool,
    ) -> Result<String, PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut all = self.saved_drafts();
        let at = now();
        let id = id.unwrap_or_else(|| format!("d{}-{}", at, all.len()));
        all.retain(|d| d.id != id);
        all.push(SavedDraft {
            id: id.clone(),
            draft,
            by_radio,
            saved: at,
        });
        self.keep_drafts(&all)?;
        Ok(id)
    }

    /// Throws a draft away.
    pub fn drop_draft(&self, id: String) -> Result<(), PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        let mut all = self.saved_drafts();
        all.retain(|d| d.id != id);
        self.keep_drafts(&all)
    }

    /// Forgets the account's mail settings and what was kept (the credential stays).
    pub fn forget_mail(&self) -> Result<(), PhoneError> {
        let _g = self.lock.lock().map_err(failed)?;
        self.keep(&Kept::default())
    }
}

impl Phone {
    fn kept(&self) -> Kept {
        std::fs::read(self.home.join(KEPT))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn keep(&self, kept: &Kept) -> Result<(), PhoneError> {
        write_json(
            &self.home.join(KEPT),
            &serde_json::to_value(kept).map_err(failed)?,
        )
    }

    fn saved_drafts(&self) -> Vec<SavedDraft> {
        std::fs::read(self.home.join(DRAFTS))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn keep_drafts(&self, all: &[SavedDraft]) -> Result<(), PhoneError> {
        write_json(
            &self.home.join(DRAFTS),
            &serde_json::to_value(all).map_err(failed)?,
        )
    }

    fn outbox(&self) -> Vec<Draft> {
        std::fs::read(self.home.join(OUTBOX))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn keep_outbox(&self, out: &[Draft]) -> Result<(), PhoneError> {
        write_json(
            &self.home.join(OUTBOX),
            &serde_json::to_value(out).map_err(failed)?,
        )
    }

    fn address(&self) -> Result<String, PhoneError> {
        let store = Store::open(&self.home).map_err(failed)?;
        Ok(store
            .me()
            .map_err(|_| failed("join your account first"))?
            .address)
    }

    fn jmap_url<'k>(&self, kept: &'k Kept) -> Result<&'k str, PhoneError> {
        kept.jmap
            .as_deref()
            .ok_or_else(|| failed("set up mail first: Settings, Mail password"))
    }

    fn send_now(
        &self,
        kept: &Kept,
        address: &str,
        password: &str,
        draft: &Draft,
    ) -> Result<String, PhoneError> {
        let jmap = Jmap::session(self.jmap_url(kept)?, address, password)?;
        let host = kept
            .smtp
            .as_deref()
            .ok_or_else(|| failed("set up mail again: the mail server's host is not known"))?;
        let raw = message(address, &self.emailed(address, draft)?)?;
        submit(host, address, password, &raw)?;
        // the Sent copy: a failure here loses no mail, so it is not reported as one
        let _ = jmap.import_sent(&raw);
        Ok(format!("sent to {}", list_of(draft)))
    }

    /// The draft as it goes by email: a form as its text (RP-6 §3.1) above the note.
    fn emailed(&self, address: &str, draft: &Draft) -> Result<Draft, PhoneError> {
        let Some(fill) = &draft.form else {
            return Ok(draft.clone());
        };
        let templates = radiopost_client::templates::held(&self.home);
        let text = crate::forms::email_text(&templates, address, &draft.subject, &draft.text, fill)
            .map_err(failed)?;
        Ok(Draft {
            text,
            form: None,
            ..draft.clone()
        })
    }

    fn send_waiting_with(
        &self,
        jmap: &Jmap,
        kept: &Kept,
        address: &str,
        password: &str,
    ) -> Result<u32, PhoneError> {
        let out = self.outbox();
        if out.is_empty() {
            return Ok(0);
        }
        let host = kept
            .smtp
            .as_deref()
            .ok_or_else(|| failed("set up mail again: the mail server's host is not known"))?;
        let mut left = Vec::new();
        let mut sent = 0;
        let mut error = None;
        for d in out {
            if error.is_some() {
                left.push(d);
                continue;
            }
            match self
                .emailed(address, &d)
                .and_then(|d| message(address, &d))
                .and_then(|raw| {
                    submit(host, address, password, &raw)?;
                    let _ = jmap.import_sent(&raw);
                    Ok(())
                }) {
                Ok(()) => sent += 1,
                Err(e) => {
                    error = Some(e);
                    left.push(d);
                }
            }
        }
        self.keep_outbox(&left)?;
        match error {
            Some(e) if sent == 0 => Err(e),
            _ => Ok(sent),
        }
    }
}

/// The post office's information document (RP-5 §4.1), its signature checked against the
/// domain's keys in DNS (RP-1 §7.1): the mail password goes where it says.
fn mail_info(domain: &str, base: &str) -> Result<Value, PhoneError> {
    let url = format!("{}/info", base.trim_end_matches('/'));
    let mut r = agent()
        .get(&url)
        .call()
        .map_err(|e| http_failed(&url, &e))?;
    if r.status().as_u16() != 200 {
        return Err(failed(format!("{url} answered {}", r.status())));
    }
    let text = r.body_mut().read_to_string().map_err(failed)?;
    let keys =
        radiopost_client::start::keys_by_id(&radiopost_api::keys(radiopost_api::RESOLVER, domain));
    radiopost::jws::verify(text.trim(), &keys).map_err(|_| {
        failed(format!(
            "{domain}'s post office information is not signed by its key"
        ))
    })
}

fn write_json(path: &Path, v: &Value) -> Result<(), PhoneError> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(v).map_err(failed)?).map_err(failed)?;
    std::fs::rename(&tmp, path).map_err(failed)
}

/// An error that says the Internet did not answer, so a message is kept to go later.
fn unreachable(e: &PhoneError) -> bool {
    let PhoneError::Failed { why } = e;
    why.starts_with(NO_ANSWER)
}

const NO_ANSWER: &str = "no answer from the mail server";

/// The addresses of a To or Cc line: `a@b, Name <c@d>`.
fn recipients(line: &str) -> Result<Vec<String>, PhoneError> {
    let mut out = Vec::new();
    for part in line.split([',', ';']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let address = match (part.rfind('<'), part.rfind('>')) {
            (Some(a), Some(b)) if a < b => &part[a + 1..b],
            _ => part,
        };
        let address = radiopost::address::lowercase(address.trim());
        let ok = address
            .split_once('@')
            .is_some_and(|(l, d)| !l.is_empty() && d.contains('.') && !d.contains(' '));
        if !ok {
            return Err(failed(format!("“{part}” is not an address")));
        }
        out.push(address);
    }
    Ok(out)
}

fn list_of(draft: &Draft) -> String {
    let mut all = recipients(&draft.to).unwrap_or_default();
    all.extend(recipients(&draft.cc).unwrap_or_default());
    all.join(", ")
}

/// The draft as an email (RFC 5322 and MIME), from `address`.
fn message(address: &str, draft: &Draft) -> Result<Vec<u8>, PhoneError> {
    use lettre::message::{
        Attachment as Part, Mailbox, MultiPart, SinglePart, header::ContentType,
    };
    let from: Mailbox = address.parse().map_err(failed)?;
    let mut b = lettre::Message::builder()
        .from(from)
        .subject(draft.subject.trim())
        .user_agent("RadioPost for Android".to_owned());
    for a in recipients(&draft.to)? {
        b = b.to(a.parse().map_err(failed)?);
    }
    for a in recipients(&draft.cc)? {
        b = b.cc(a.parse().map_err(failed)?);
    }
    let text = SinglePart::plain(draft.text.replace("\r\n", "\n"));
    let m = if draft.attachments.is_empty() {
        b.singlepart(text)
    } else {
        let mut mp = MultiPart::mixed().singlepart(text);
        for a in &draft.attachments {
            let kind = ContentType::parse(&a.mime).unwrap_or_else(|_| {
                ContentType::parse("application/octet-stream").expect("a type")
            });
            mp = mp.singlepart(Part::new(a.name.clone()).body(a.bytes.clone(), kind));
        }
        b.multipart(mp)
    }
    .map_err(failed)?;
    Ok(m.formatted())
}

/// SMTP submission on port 465 (implicit TLS), signed in as the account.
fn submit(host: &str, address: &str, password: &str, raw: &[u8]) -> Result<(), PhoneError> {
    use lettre::Transport as _;
    use lettre::address::Envelope;
    use lettre::transport::smtp::authentication::Credentials;
    let parsed = mailparse_recipients(raw);
    let envelope = Envelope::new(
        Some(address.parse().map_err(failed)?),
        parsed.iter().filter_map(|a| a.parse().ok()).collect(),
    )
    .map_err(failed)?;
    let t = lettre::SmtpTransport::relay(host)
        .map_err(failed)?
        .port(465)
        .credentials(Credentials::new(address.to_owned(), password.to_owned()))
        .timeout(Some(std::time::Duration::from_secs(60)))
        .build();
    t.send_raw(&envelope, raw).map_err(|e| {
        if e.is_permanent() || e.is_transient() {
            failed(format!("the mail server refused it: {e}"))
        } else {
            failed(format!("{NO_ANSWER}: {e}"))
        }
    })?;
    Ok(())
}

/// The To and Cc addresses of an email this module made (one header line each, unfolded).
fn mailparse_recipients(raw: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(raw);
    let head = text
        .split("\r\n\r\n")
        .next()
        .unwrap_or_default()
        .replace("\r\n ", " ");
    let mut out = Vec::new();
    for line in head.split("\r\n") {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("to") || name.eq_ignore_ascii_case("cc") {
            for part in value.split(',') {
                let a = match (part.rfind('<'), part.rfind('>')) {
                    (Some(x), Some(y)) if x < y => &part[x + 1..y],
                    _ => part,
                };
                out.push(a.trim().to_owned());
            }
        }
    }
    out
}

/// A JMAP session (RFC 8620 §2) signed in with Basic authentication.
struct Jmap {
    auth: String,
    api: String,
    download: String,
    upload: String,
    account: String,
    user: String,
}

const MAIL: &str = "urn:ietf:params:jmap:mail";
const CORE: &str = "urn:ietf:params:jmap:core";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn http_failed(url: &str, e: &ureq::Error) -> PhoneError {
    failed(format!("{NO_ANSWER} ({}): {e}", origin_of(url)))
}

fn origin_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split('/').next().unwrap_or(rest);
    let scheme = url.split_once("://").map_or("https", |(s, _)| s);
    format!("{scheme}://{host}")
}

/// A URL the session gives, on the origin the session was read from: a mail server behind a
/// web server may name its own inside address.
fn on_origin(origin: &str, url: &str) -> String {
    if url.starts_with('/') {
        return format!("{origin}{url}");
    }
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    match rest.find('/') {
        Some(i) => format!("{origin}{}", &rest[i..]),
        None => origin.to_owned(),
    }
}

impl Jmap {
    fn session(url: &str, address: &str, password: &str) -> Result<Jmap, PhoneError> {
        let auth = format!("Basic {}", B64.encode(format!("{address}:{password}")));
        let mut r = agent()
            .get(url)
            .header("Authorization", &auth)
            .call()
            .map_err(|e| http_failed(url, &e))?;
        match r.status().as_u16() {
            200 => {}
            401 | 403 => return Err(failed("the mail server refused the password")),
            s => return Err(failed(format!("the mail server answered {s}"))),
        }
        let s: Value = r.body_mut().read_json().map_err(failed)?;
        let origin = origin_of(url);
        let account = s["primaryAccounts"][MAIL]
            .as_str()
            .ok_or_else(|| failed("the mail server offers no mail account"))?
            .to_owned();
        Ok(Jmap {
            auth,
            api: on_origin(&origin, s["apiUrl"].as_str().unwrap_or("/jmap/")),
            download: on_origin(&origin, s["downloadUrl"].as_str().unwrap_or_default()),
            upload: on_origin(&origin, s["uploadUrl"].as_str().unwrap_or_default()),
            user: s["username"].as_str().unwrap_or(address).to_owned(),
            account,
        })
    }

    fn call(&self, calls: Value) -> Result<Vec<Value>, PhoneError> {
        let body = json!({"using": [CORE, MAIL], "methodCalls": calls});
        let mut r = agent()
            .post(&self.api)
            .header("Authorization", &self.auth)
            .send_json(&body)
            .map_err(|e| http_failed(&self.api, &e))?;
        if r.status().as_u16() != 200 {
            return Err(failed(format!("the mail server answered {}", r.status())));
        }
        let v: Value = r.body_mut().read_json().map_err(failed)?;
        let answers = v["methodResponses"].as_array().cloned().unwrap_or_default();
        for a in &answers {
            if a[0] == "error" {
                return Err(failed(format!("the mail server said {}", a[1])));
            }
        }
        Ok(answers)
    }

    fn mailbox(&self, role: &str) -> Result<String, PhoneError> {
        let a = self.call(
            json!([["Mailbox/get", {"accountId": self.account, "ids": null,
            "properties": ["id", "role"]}, "m"]]),
        )?;
        a.first()
            .and_then(|r| r[1]["list"].as_array())
            .and_then(|l| l.iter().find(|m| m["role"] == role))
            .and_then(|m| m["id"].as_str())
            .map(str::to_owned)
            .ok_or_else(|| failed(format!("the mailbox has no {role} folder")))
    }

    fn list(&self, role: &str, position: usize, limit: usize) -> Result<Vec<Summary>, PhoneError> {
        let mailbox = self.mailbox(role)?;
        self.query(json!({"inMailbox": mailbox}), position, limit)
    }

    /// Messages in any folder whose text, addresses or subject hold `text`, newest first.
    fn search(&self, text: &str) -> Result<Vec<Summary>, PhoneError> {
        self.query(json!({"text": text}), 0, SEARCH_LENGTH)
    }

    fn query(
        &self,
        filter: Value,
        position: usize,
        limit: usize,
    ) -> Result<Vec<Summary>, PhoneError> {
        let a = self.call(json!([
            ["Email/query", {"accountId": self.account, "filter": filter,
              "sort": [{"property": "receivedAt", "isAscending": false}],
              "position": position, "limit": limit}, "q"],
            ["Email/get", {"accountId": self.account,
              "#ids": {"resultOf": "q", "name": "Email/query", "path": "/ids"},
              "properties": SUMMARY}, "g"]
        ]))?;
        Ok(a.iter()
            .find(|r| r[0] == "Email/get")
            .and_then(|r| r[1]["list"].as_array())
            .map(|l| l.iter().map(summary).collect())
            .unwrap_or_default())
    }

    fn get(&self, id: &str) -> Result<Opened, PhoneError> {
        let mut props: Vec<&str> = SUMMARY.to_vec();
        props.extend(["cc", "textBody", "htmlBody", "attachments", "bodyValues"]);
        let a = self.call(
            json!([["Email/get", {"accountId": self.account, "ids": [id],
            "properties": props, "fetchTextBodyValues": true, "fetchHTMLBodyValues": true,
            "maxBodyValueBytes": 1_000_000}, "g"]]),
        )?;
        let e = a
            .first()
            .and_then(|r| r[1]["list"].as_array())
            .and_then(|l| l.first())
            .cloned()
            .ok_or_else(|| failed("that message is no longer on the mail server"))?;
        Ok(opened(&e))
    }

    fn mark_seen(&self, id: &str) -> Result<(), PhoneError> {
        self.set_seen(id, true)
    }

    fn set_seen(&self, id: &str, seen: bool) -> Result<(), PhoneError> {
        let a = self.call(json!([["Email/set", {"accountId": self.account,
            "update": {id: {"keywords/$seen": if seen { json!(true) } else { Value::Null }}}}, "s"]]))?;
        refused(&a, "notUpdated")
    }

    /// Moves a message into one mailbox, out of every other.
    fn move_to(&self, id: &str, mailbox: &str) -> Result<(), PhoneError> {
        let a = self.call(json!([["Email/set", {"accountId": self.account,
            "update": {id: {"mailboxIds": {mailbox: true}}}}, "s"]]))?;
        refused(&a, "notUpdated")
    }

    /// Deletes messages for good.
    fn destroy(&self, ids: &[String]) -> Result<(), PhoneError> {
        let a =
            self.call(json!([["Email/set", {"accountId": self.account, "destroy": ids}, "s"]]))?;
        refused(&a, "notDestroyed")
    }

    /// Every message in a mailbox.
    fn ids_in(&self, mailbox: &str) -> Result<Vec<String>, PhoneError> {
        let a = self.call(json!([["Email/query", {"accountId": self.account,
            "filter": {"inMailbox": mailbox}, "limit": 5000}, "q"]]))?;
        Ok(a.first()
            .and_then(|r| r[1]["ids"].as_array())
            .map(|l| {
                l.iter()
                    .filter_map(|i| i.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default())
    }

    fn download(&self, blob: &str, name: &str, mime: &str) -> Result<Vec<u8>, PhoneError> {
        let url = self
            .download
            .replace("{accountId}", &enc(&self.account))
            .replace("{blobId}", &enc(blob))
            .replace("{name}", &enc(name))
            .replace("{type}", &enc(mime));
        let mut r = agent()
            .get(&url)
            .header("Authorization", &self.auth)
            .call()
            .map_err(|e| http_failed(&url, &e))?;
        if r.status().as_u16() != 200 {
            return Err(failed(format!("the mail server answered {}", r.status())));
        }
        r.body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(failed)
    }

    fn import_sent(&self, raw: &[u8]) -> Result<(), PhoneError> {
        let url = self.upload.replace("{accountId}", &enc(&self.account));
        let mut r = agent()
            .post(&url)
            .header("Authorization", &self.auth)
            .header("Content-Type", "message/rfc822")
            .send(raw)
            .map_err(|e| http_failed(&url, &e))?;
        let v: Value = r.body_mut().read_json().map_err(failed)?;
        let blob = v["blobId"]
            .as_str()
            .ok_or_else(|| failed("upload refused"))?
            .to_owned();
        let sent = self.mailbox("sent")?;
        self.call(
            json!([["Email/import", {"accountId": self.account, "emails": {"m": {
            "blobId": blob, "mailboxIds": {sent: true}, "keywords": {"$seen": true}}}}, "i"]]),
        )?;
        Ok(())
    }
}

/// The mail server's refusal of an `Email/set`, in words, if it refused any of it.
fn refused(answers: &[Value], member: &str) -> Result<(), PhoneError> {
    let Some(no) = answers.first().and_then(|r| r[1][member].as_object()) else {
        return Ok(());
    };
    match no.values().next() {
        None => Ok(()),
        Some(why) => Err(failed(format!(
            "the mail server refused: {}",
            why["description"]
                .as_str()
                .or(why["type"].as_str())
                .unwrap_or("no reason given")
        ))),
    }
}

const SUMMARY: [&str; 9] = [
    "id",
    "from",
    "to",
    "subject",
    "preview",
    "receivedAt",
    "keywords",
    "hasAttachment",
    "size",
];

/// Percent-encodes one part of a URL template.
fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn people(v: &Value) -> String {
    v.as_array()
        .map(|l| {
            l.iter()
                .map(|p| {
                    let email = p["email"].as_str().unwrap_or_default();
                    match p["name"].as_str() {
                        Some(n) if !n.is_empty() => format!("{n} <{email}>"),
                        _ => email.to_owned(),
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// RFC 3339 UTC time to Unix seconds (`2026-12-18T02:39:16Z`); 0 when unreadable.
fn unix_of(t: &str) -> u64 {
    let n = |a: usize, b: usize| t.get(a..b).and_then(|s| s.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) =
        (n(0, 4), n(5, 7), n(8, 10), n(11, 13), n(14, 16), n(17, 19))
    else {
        return 0;
    };
    // days from 1970-01-01 (Howard Hinnant's days_from_civil)
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (mo + if mo > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + s).unwrap_or(0)
}

/// The kept messages that hold `text` (case aside) in an address, the subject, the preview or,
/// for those opened, the text: each once, newest first.
fn search_kept(kept: &Kept, text: &str) -> Vec<Summary> {
    let t = text.to_lowercase();
    let holds = |s: &str| s.to_lowercase().contains(&t);
    let mut found: Vec<Summary> = Vec::new();
    for m in kept.inbox.iter().chain(&kept.sent).chain(&kept.trash) {
        let opened = kept.opened.iter().find(|o| o.summary.id == m.id);
        let hit = holds(&m.from)
            || holds(&m.to)
            || holds(&m.subject)
            || holds(&m.preview)
            || opened.is_some_and(|o| holds(&o.text) || holds(&o.cc));
        if hit && !found.iter().any(|f| f.id == m.id) {
            found.push(m.clone());
        }
    }
    found.sort_by_key(|m| std::cmp::Reverse(m.received));
    found
}

fn summary(e: &Value) -> Summary {
    Summary {
        id: e["id"].as_str().unwrap_or_default().to_owned(),
        from: people(&e["from"]),
        to: people(&e["to"]),
        subject: e["subject"].as_str().unwrap_or_default().to_owned(),
        preview: e["preview"].as_str().unwrap_or_default().to_owned(),
        received: unix_of(e["receivedAt"].as_str().unwrap_or_default()),
        seen: e["keywords"]["$seen"].as_bool().unwrap_or(false),
        has_attachment: e["hasAttachment"].as_bool().unwrap_or(false),
        size: e["size"].as_u64().unwrap_or(0),
    }
}

fn opened(e: &Value) -> Opened {
    let values = &e["bodyValues"];
    let text_of = |parts: &Value| -> String {
        parts
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|p| values[p["partId"].as_str()?]["value"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    };
    let mut text = text_of(&e["textBody"]);
    if text.trim().is_empty() {
        text = strip_html(&text_of(&e["htmlBody"]));
    }
    let attachments = e["attachments"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|a| {
                    Some(AttachmentInfo {
                        blob: a["blobId"].as_str()?.to_owned(),
                        name: a["name"].as_str().unwrap_or("attachment").to_owned(),
                        mime: a["type"]
                            .as_str()
                            .unwrap_or("application/octet-stream")
                            .to_owned(),
                        size: a["size"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Opened {
        summary: summary(e),
        cc: people(&e["cc"]),
        text,
        attachments,
    }
}

/// An HTML body's words, for a message with no plain text.
fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut tag = String::new();
    let mut in_tag = false;
    let mut skip = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                skip = !tag.starts_with('/') && (t == "style" || t == "script");
                if matches!(
                    t.as_str(),
                    "br" | "p" | "div" | "tr" | "li" | "h1" | "h2" | "h3"
                ) {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ if skip => {}
            _ => out.push(c),
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let mut lines: Vec<&str> = out.lines().map(str::trim_end).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_of_the_mail_server_is_said() {
        assert!(
            refused(
                &[json!(["Email/set", {"updated": {"M1": null}}, "s"])],
                "notUpdated"
            )
            .is_ok()
        );
        let no = json!(["Email/set", {"notDestroyed": {"M1": {"type": "notFound"}}}, "s"]);
        let e = refused(&[no], "notDestroyed").unwrap_err();
        assert!(format!("{e:?}").contains("notFound"), "{e:?}");
    }

    #[test]
    fn a_search_offline_reads_the_lists_and_the_messages_opened() {
        let m = |id: &str, subject: &str, received: u64| Summary {
            id: id.into(),
            from: "N1CALL <n1call@radiopost.org>".into(),
            to: "kk4oda@radiopost.org".into(),
            subject: subject.into(),
            preview: String::new(),
            received,
            seen: true,
            has_attachment: false,
            size: 1,
        };
        let kept = Kept {
            inbox: vec![m("a", "Net check-in", 1), m("b", "Antenna", 3)],
            sent: vec![m("a", "Net check-in", 1)],
            opened: vec![Opened {
                summary: m("b", "Antenna", 3),
                cc: String::new(),
                text: "Bring the 20 ft MAST.".into(),
                attachments: Vec::new(),
            }],
            ..Kept::default()
        };
        let ids = |t: &str| {
            search_kept(&kept, t)
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("net"), ["a"]);
        assert_eq!(ids("mast"), ["b"]);
        assert_eq!(ids("n1call"), ["b", "a"]);
        assert!(ids("nothing").is_empty());
    }

    #[test]
    fn times_read_as_unix_seconds() {
        assert_eq!(unix_of("1970-01-01T00:00:00Z"), 0);
        assert_eq!(unix_of("2026-12-18T02:39:16Z"), 1_797_561_556);
        assert_eq!(unix_of("2000-02-29T12:00:00Z"), 951_825_600);
        assert_eq!(unix_of("nonsense"), 0);
    }

    #[test]
    fn recipients_are_read_and_checked() {
        assert_eq!(
            recipients("KK4ODA@radiopost.org, Mike <ko4wx@Example.com>;").unwrap(),
            ["kk4oda@radiopost.org", "ko4wx@example.com"]
        );
        assert!(recipients("not an address").is_err());
        assert!(recipients("").unwrap().is_empty());
    }

    #[test]
    fn a_message_carries_its_recipients_and_attachment() {
        let d = Draft {
            to: "a@example.org, B <b@example.org>".into(),
            cc: "c@example.org".into(),
            subject: "Check-in".into(),
            text: "All well.\n".into(),
            attachments: vec![Attachment {
                name: "log.txt".into(),
                mime: "text/plain".into(),
                bytes: b"hello".to_vec(),
            }],
            form: None,
        };
        let raw = message("kk4oda@radiopost.org", &d).unwrap();
        let s = String::from_utf8_lossy(&raw);
        assert!(s.contains("Subject: Check-in"), "{s}");
        assert!(s.contains("log.txt"), "{s}");
        assert_eq!(
            mailparse_recipients(&raw),
            ["a@example.org", "b@example.org", "c@example.org"]
        );
    }

    #[test]
    fn urls_stay_on_the_sessions_origin() {
        assert_eq!(
            on_origin("https://po.radiopost.org", "http://127.0.0.1:8080/jmap/"),
            "https://po.radiopost.org/jmap/"
        );
        assert_eq!(
            on_origin("https://po.radiopost.org", "/jmap/download/{accountId}"),
            "https://po.radiopost.org/jmap/download/{accountId}"
        );
    }

    #[test]
    fn a_message_reads_from_jmap() {
        let e = json!({"id": "M1", "from": [{"name": "Mike", "email": "ko4wx@example.com"}],
            "to": [{"email": "kk4oda@radiopost.org"}], "subject": "Hi",
            "preview": "Hello", "receivedAt": "2026-12-18T02:39:16Z",
            "keywords": {"$seen": true}, "hasAttachment": true, "size": 1234,
            "textBody": [], "htmlBody": [{"partId": "2"}],
            "bodyValues": {"2": {"value": "<p>Hello &amp; welcome</p><style>x{}</style>"}},
            "attachments": [{"blobId": "B", "name": "a.pdf", "type": "application/pdf", "size": 9}]});
        let o = opened(&e);
        assert_eq!(o.summary.from, "Mike <ko4wx@example.com>");
        assert!(o.summary.seen);
        assert_eq!(o.text, "Hello & welcome");
        assert_eq!(o.attachments[0].name, "a.pdf");
    }

    /// Against radiopost.org itself: `cargo test --release -- --ignored`.
    #[test]
    #[ignore = "reaches radiopost.org"]
    fn radiopost_org_names_its_mail_and_refuses_a_wrong_password() {
        let info = mail_info("radiopost.org", "https://po.radiopost.org/rp/v1").unwrap();
        let jmap = info["mail"]["jmap"].as_str().unwrap().to_owned();
        assert!(jmap.starts_with("https://"), "{jmap}");
        let e = Jmap::session(&jmap, "nobody@radiopost.org", "wrong")
            .err()
            .unwrap();
        assert!(e.to_string().contains("refused the password"), "{e}");
    }

    #[test]
    fn a_draft_waits_when_nothing_answers() {
        let dir = std::env::temp_dir().join(format!("rp-phone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = Phone::new(dir.to_string_lossy().into_owned()).unwrap();
        // not enrolled: refused before anything is kept
        let d = Draft {
            to: "a@example.org".into(),
            cc: String::new(),
            subject: "s".into(),
            text: "t".into(),
            attachments: vec![],
            form: None,
        };
        assert!(p.send(d, None).is_err());
        assert_eq!(p.waiting().len(), 0);
        let a = p.account().unwrap();
        assert!(!a.enrolled);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
