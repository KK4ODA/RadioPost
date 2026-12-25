// SPDX-License-Identifier: MIT OR Apache-2.0
//! The post office looking after itself (D35): `check` every hour, with what only the server
//! sees (its disk, mail stuck going out, its backups and the mailboxes', the last backup taken off
//! the server, its jobs runner); a backup every night, and one of the mailboxes asked of the jobs
//! runner; and an email to its contact address when a check turns red, and again when all is
//! well.
//!
//! The operator reads the same lines on the desk, so the commands of the guide are for setting
//! up, not for every day.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::backups;
use crate::check::{self, Line, Verdict};
use crate::jobs;
use crate::lookups::day;
use crate::serve::{Running, now};

/// How often the post office checks itself.
pub const EVERY_S: u64 = 3600;

/// The last check, and what the operators were last told of.
#[derive(Default)]
pub struct Care {
    last: Mutex<Option<Json>>,
    told: Mutex<Vec<String>>,
}

fn line(verdict: Verdict, text: String) -> Line {
    Line { verdict, text }
}

/// What is free on the disk that holds `dir`, from `df -Pk`: kilobytes free and the share used.
fn disk(dir: &std::path::Path) -> Option<(u64, u64)> {
    let out = std::process::Command::new("df")
        .arg("-Pk")
        .arg(dir)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let f: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let free = f.get(3)?.parse().ok()?;
    let used = f.get(4)?.trim_end_matches('%').parse().ok()?;
    Some((free, used))
}

impl Running {
    pub(crate) fn care(&self) -> &Care {
        &self.care_state
    }

    /// What only the server sees: its disk, mail stuck going out, its backups, its runner.
    /// The DKIM keys' age, and a rotation that waits on the operator (`crate::dkim`), at `at`.
    #[must_use]
    pub fn dkim_lines(&self, at: u64) -> Vec<Line> {
        use crate::dkim;
        let dir = self.files().dir().to_path_buf();
        let Some(r) = dkim::rotation(&dir) else {
            let selectors = self.settings().health.dkim;
            return match dkim::age_days(&selectors, &crate::lookups::day(at)) {
                Some(days) if days >= dkim::ROTATE_AFTER_DAYS => vec![line(
                    Verdict::Warn,
                    format!(
                        "DKIM: the keys are {days} days old: rotate them (the Server tab, DKIM keys)"
                    ),
                )],
                Some(days) => vec![line(
                    Verdict::Ok,
                    format!("DKIM: the keys are {days} days old"),
                )],
                None => Vec::new(),
            };
        };
        let names = |ks: &[dkim::Key]| {
            ks.iter()
                .map(|k| format!("{}._domainkey.{}", k.selector, r.domain))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match r.switched {
            None if at.saturating_sub(r.started) > 86_400 => vec![line(
                Verdict::Warn,
                format!(
                    "DKIM: a rotation waits since {}: publish {}, then Switch (the Server tab)",
                    crate::mail::iso(r.started),
                    names(&r.new)
                ),
            )],
            None => vec![line(
                Verdict::Note,
                format!(
                    "DKIM: a rotation started: publish {}, then Switch",
                    names(&r.new)
                ),
            )],
            Some(s) if at >= s + dkim::RETIRE_AFTER_S => vec![line(
                Verdict::Warn,
                format!(
                    "DKIM: remove the old records {} from DNS, then End the rotation (the Server tab)",
                    names(&r.old)
                ),
            )],
            Some(s) => vec![line(
                Verdict::Ok,
                format!(
                    "DKIM: the new keys sign; the old records stay published until {}",
                    crate::mail::iso(s + dkim::RETIRE_AFTER_S)
                ),
            )],
        }
    }

    fn local_lines(&self) -> Vec<Line> {
        let dir = self.files().dir().to_path_buf();
        let at = now();
        let mut out = Vec::new();
        match disk(&dir) {
            Some((free, used)) if free < 1_048_576 || used >= 95 => out.push(line(
                Verdict::Fail,
                format!("disk: {} MB free ({used}% used): make room", free / 1024),
            )),
            Some((free, used)) => out.push(line(
                Verdict::Ok,
                format!(
                    "disk: {}.{} GB free ({used}% used)",
                    free / 1_048_576,
                    free % 1_048_576 * 10 / 1_048_576
                ),
            )),
            None => out.push(line(Verdict::Note, "disk: `df` did not answer".into())),
        }
        out.extend(self.dkim_lines(at));
        let mail_server = self.settings().mail_server;
        let (oldest, held) = {
            let office = self.office();
            let held = office.state.outgoing.iter().filter(|o| o.held).count();
            (crate::email::oldest_tried(&office.state.outgoing), held)
        };
        if held > 0 {
            out.push(line(
                Verdict::Note,
                format!("email out: {held} held by an operator (Mail out)"),
            ));
        }
        match oldest {
            Some(_) if !mail_server => out.push(line(
                Verdict::Note,
                "email out: no mail server here; mail for other domains waits".into(),
            )),
            Some(q) if q > 0 && at.saturating_sub(q) > 7200 => out.push(line(
                Verdict::Fail,
                format!(
                    "email out: a message has waited {} hours: the mail server refuses it or is down",
                    at.saturating_sub(q) / 3600
                ),
            )),
            Some(_) => out.push(line(Verdict::Ok, "email out: moving".into())),
            None => out.push(line(Verdict::Ok, "email out: nothing waiting".into())),
        }
        match backups::list(&dir).first() {
            Some((name, _, written)) if at.saturating_sub(*written) > 2 * 86_400 => out.push(line(
                Verdict::Fail,
                format!(
                    "backups: the last, {name}, is {} days old",
                    at.saturating_sub(*written) / 86_400
                ),
            )),
            Some((name, _, _)) => {
                out.push(line(Verdict::Ok, format!("backups: last night's, {name}")));
            }
            None => out.push(line(
                Verdict::Note,
                "backups: none yet; the first is made tonight".into(),
            )),
        }
        out.push(mailboxes_line(backups::mail_list(&dir).first(), at));
        out.extend(self.accounts_line());
        out.extend(self.lists_line());
        out.push(offsite_line(&backups::offsite(&dir, at), at));
        for standby in crate::standby::list(&dir) {
            let (failed, text) = crate::standby::health_text(&standby, at);
            out.push(line(if failed { Verdict::Fail } else { Verdict::Ok }, text));
        }
        if let Some((failed, text)) = crate::held_copies::health_text(&dir, at) {
            out.push(line(if failed { Verdict::Fail } else { Verdict::Ok }, text));
        }
        for (failed, text) in crate::held_copies::holder_health(&dir, at) {
            out.push(line(if failed { Verdict::Fail } else { Verdict::Ok }, text));
        }
        out.extend(self.known_lines(at));
        if !jobs::runner_installed() {
            out.push(line(
                Verdict::Note,
                "jobs: the runner is not installed, so the desk cannot update or restart the \
                 server: `sudo radiopost-po --dir DIR jobs --install`, once"
                    .into(),
            ));
        }
        if let Some(u) = self.update_status()
            && let Some(v) = u["offer"]["version"].as_str()
        {
            out.push(line(
                Verdict::Note,
                format!("RadioPost {v} is out: the desk's Server tab installs it"),
            ));
        }
        out
    }

    /// Every account with its mailbox at the mail server, which refuses email from outside for an
    /// address it has none for (RP-6 §2.1): asked of Stalwart, so nothing when mailboxes are made
    /// by a command or by hand.
    #[must_use]
    pub fn accounts_line(&self) -> Option<Line> {
        let have = match crate::mailboxes::addresses(&self.settings().mailboxes) {
            Ok(Some(have)) => have,
            Ok(None) => return None,
            Err(e) => {
                return Some(line(
                    Verdict::Warn,
                    format!("accounts: the mail server's mailboxes could not be listed: {e}"),
                ));
            }
        };
        let missing = crate::mailboxes::missing(&self.office().state.accounts, &have);
        Some(if missing.is_empty() {
            line(
                Verdict::Ok,
                "accounts: each has its mailbox at the mail server".into(),
            )
        } else {
            let named = match missing.len() {
                1 => format!("{} has", missing[0]),
                n if n <= 5 => format!("{} have", missing.join(", ")),
                n => format!("{} and {} more have", missing[..5].join(", "), n - 5),
            };
            line(
                Verdict::Fail,
                format!(
                    "accounts: {named} no mailbox at the mail server, so email from outside is \
                     refused: Make mailbox, on the Accounts tab"
                ),
            )
        })
    }

    /// Every list with its address at the mail server, which refuses its email without one (RP-6
    /// §2.7): asked of Stalwart, so nothing when mailboxes are made by a command or by hand, or
    /// when there are no lists.
    #[must_use]
    pub fn lists_line(&self) -> Option<Line> {
        let lists: std::collections::BTreeSet<String> =
            self.office().state.lists.keys().cloned().collect();
        if lists.is_empty() {
            return None;
        }
        let have = crate::mailboxes::addresses(&self.settings().mailboxes).ok()??;
        let missing = crate::mailboxes::missing(&lists, &have);
        Some(if missing.is_empty() {
            line(
                Verdict::Ok,
                "lists: each has its address at the mail server".into(),
            )
        } else {
            line(
                Verdict::Fail,
                format!(
                    "lists: {} not at the mail server, so email to it is refused: Make mailbox, \
                     on the Lists tab",
                    missing.join(", ")
                ),
            )
        })
    }

    /// The other post offices it knows (RP-1 §7.5): one fetched before and not for a day fails,
    /// since its revocations may be missed; one never fetched, known by a key typed for it, is
    /// noted.
    pub fn known_lines(&self, at: u64) -> Vec<Line> {
        let settings = self.settings();
        let office = self.office();
        let mut out = Vec::new();
        for domain in crate::known::accepted(&settings) {
            if settings.blocked.contains(&domain) {
                continue;
            }
            let fetched = office.state.post_offices.get(&domain);
            let entry = settings
                .known
                .iter()
                .find(|k| k["domain"].as_str().map(str::to_lowercase).as_deref() == Some(&domain));
            if entry.is_some_and(|e| crate::known::source_of(e) == "fingerprint") {
                let held = entry.map_or(0, |e| crate::known::entry_keys(e).len());
                match fetched.and_then(|f| f.dns.as_deref()) {
                    Some("differs") => out.push(line(
                        Verdict::Fail,
                        format!(
                            "{domain}: known by fingerprint, and its DNS gives other keys: nothing \
                             is checked with its keys. Either it rotated its key or the \
                             fingerprint typed was wrong. Ask its operator, then type the \
                             fingerprint again or forget it"
                        ),
                    )),
                    Some("agrees") => {}
                    _ if held == 0 => out.push(line(
                        Verdict::Note,
                        format!(
                            "{domain}: known by fingerprint; no key heard on the air yet, so its \
                             mail is not checked until its station calls or answers"
                        ),
                    )),
                    _ => out.push(line(
                        Verdict::Note,
                        format!(
                            "{domain}: known by fingerprint, {held} key(s) heard on the air; DNS \
                             has not confirmed them"
                        ),
                    )),
                }
                if fetched.and_then(|f| f.dns.as_deref()) != Some("agrees") {
                    continue;
                }
            }
            let why = fetched
                .and_then(|f| f.error.clone())
                .unwrap_or_else(|| "not tried yet".into());
            match fetched.and_then(|f| f.found.as_ref()) {
                Some(found) if at.saturating_sub(found.at) > 86_400 => out.push(line(
                    Verdict::Fail,
                    format!(
                        "{domain}: last fetched {} days ago, so its revocations may be missed: \
                         {why}",
                        at.saturating_sub(found.at) / 86_400
                    ),
                )),
                Some(_) => {}
                None => out.push(line(
                    Verdict::Note,
                    format!("{domain}: known, never fetched from DNS: {why}"),
                )),
            }
        }
        out
    }

    /// Checks the post office now, inside and out; keeps the result; tells the operators when a
    /// check turned red, or when all is well again. Returns the result.
    pub fn health_now(&self) -> Json {
        let settings = self.settings();
        let public = self
            .files()
            .key()
            .map_or([0; 32], |k| k.verifying_key().to_bytes());
        let mut lines = check::run(
            &settings,
            &public,
            radiopost_api::RESOLVER,
            &settings.health.dkim,
        );
        lines.extend(self.local_lines());
        let fails: Vec<String> = lines
            .iter()
            .filter(|l| l.verdict == Verdict::Fail)
            .map(|l| l.text.clone())
            .collect();
        let result = json!({
            "at": now(),
            "fails": fails.len(),
            "lines": lines.iter().map(|l| json!({
                "verdict": match l.verdict {
                    Verdict::Ok => "ok",
                    Verdict::Fail => "fail",
                    Verdict::Warn => "warn",
                    Verdict::Note => "note",
                },
                "text": l.text,
            })).collect::<Vec<_>>(),
        });
        let _ = self.files().write("health.json", &result.to_string());
        *self
            .care()
            .last
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(result.clone());
        self.alert(&fails);
        result
    }

    /// The last check, from memory or `health.json`.
    #[must_use]
    pub fn health(&self) -> Option<Json> {
        let held = self
            .care()
            .last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        held.or_else(|| {
            std::fs::read_to_string(self.files().dir().join("health.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
        })
    }

    /// An email to the contact address when the failing checks change: new ones, or none left.
    fn alert(&self, fails: &[String]) {
        let mut told = self
            .care()
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let new: Vec<&String> = fails.iter().filter(|f| !told.contains(f)).collect();
        let cleared = fails.is_empty() && !told.is_empty();
        if new.is_empty() && !cleared {
            *told = fails.to_vec();
            return;
        }
        let domain = self.settings().domains.first().cloned().unwrap_or_default();
        let (subject, text) = if cleared {
            (
                format!("RadioPost {domain}: all checks pass again"),
                "Every check of the post office passes again.\n".to_owned(),
            )
        } else {
            let mut text = format!(
                "{} check{} of the post office {domain} failed:\n\n",
                fails.len(),
                if fails.len() == 1 { "" } else { "s" }
            );
            for f in fails {
                let _ = writeln!(text, "  {f}");
            }
            text.push_str(
                "\nThe Health tab of the Post office in your RadioPost client shows every check, \
                 and checks again; its Server tab has the jobs that restart or update the server.\n",
            );
            (
                format!(
                    "RadioPost {domain}: {} check{} failed",
                    fails.len(),
                    if fails.len() == 1 { "" } else { "s" }
                ),
                text,
            )
        };
        let to = self.settings().info.contact;
        drop(told);
        match self.send_notice(&to, &subject, &text) {
            Ok(true) => eprintln!("radiopost-po: told {to}: {subject}"),
            Ok(false) => eprintln!("radiopost-po: {subject} (no `smtp` to tell {to})"),
            Err(e) => eprintln!("radiopost-po: could not tell {to} that {subject}: {e}"),
        }
        *self
            .care()
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = fails.to_vec();
    }

    /// The night's backup of the mailboxes, asked of the jobs runner (only it may stop the mail
    /// server): in [`backups::MAIL_HOURS_UTC`], when none was made today, none is asked for or
    /// running, and none ran today (one that failed waits for the next night, and Health says
    /// so). Returns whether it was asked.
    pub fn ask_mail_backup(&self, at: u64) -> bool {
        let hour = at % 86_400 / 3600;
        if !backups::MAIL_HOURS_UTC.contains(&hour) {
            return false;
        }
        let dir = self.files().dir();
        let today = day(at);
        if backups::mail_list(dir)
            .first()
            .is_some_and(|(name, _, _)| name.contains(&today))
        {
            return false;
        }
        let status = self.jobs_status();
        let pending = status["jobs"].as_array().into_iter().flatten().any(|j| {
            j["name"] == "mail-backup"
                && (j["asked"] == true
                    || j["running"] == true
                    || j["last"]["finished"]
                        .as_u64()
                        .is_some_and(|f| day(f) == today))
        });
        if pending {
            return false;
        }
        match self.ask_job("mail-backup", "the nightly backup") {
            Ok(asked) => asked,
            Err(e) => {
                eprintln!("radiopost-po: the mailboxes' backup was not asked for: {e}");
                false
            }
        }
    }

    /// Tonight's backup, said in the log.
    ///
    /// # Errors
    ///
    /// The backup could not be made or written.
    pub fn back_up(&self) -> Result<String, String> {
        let path = backups::nightly(self.files().dir(), &day(now()))?;
        Ok(path.display().to_string())
    }
}

/// A size as people read it: kilobytes, megabytes or gigabytes.
fn size(bytes: u64) -> String {
    let tenths = |unit: u64| {
        let t = bytes * 10 / unit;
        format!("{}.{}", t / 10, t % 10)
    };
    match bytes {
        b if b >= 1 << 30 => format!("{} GB", tenths(1 << 30)),
        b if b >= 1 << 20 => format!("{} MB", tenths(1 << 20)),
        b => format!("{} kB", b.div_ceil(1024)),
    }
}

/// How long ago, in days, as people read it.
fn ago(seconds: u64) -> String {
    match seconds / 86_400 {
        0 => "today".into(),
        1 => "yesterday".into(),
        n => format!("{n} days ago"),
    }
}

/// The mailboxes' last backup (name, size, when written), as Health shows it beside last
/// night's backup: red when the newest is over two days old, since one is made each night.
#[must_use]
pub fn mailboxes_line(last: Option<&(String, u64, u64)>, at: u64) -> Line {
    match last {
        Some((name, _, written)) if at.saturating_sub(*written) > 2 * 86_400 => line(
            Verdict::Fail,
            format!(
                "mailboxes: the last backup, {name}, is {} days old: is the jobs runner installed?",
                at.saturating_sub(*written) / 86_400
            ),
        ),
        Some((name, bytes, written)) => line(
            Verdict::Ok,
            format!(
                "mailboxes: backed up {}, {name}, {}",
                ago(at.saturating_sub(*written)),
                size(*bytes)
            ),
        ),
        None => line(
            Verdict::Note,
            format!(
                "mailboxes: not backed up yet; the jobs runner backs them up each night between \
                 {:02}:00 and {:02}:00 UTC, or now with the job mail-backup",
                backups::MAIL_HOURS_UTC.start,
                backups::MAIL_HOURS_UTC.end
            ),
        ),
    }
}

/// The last backup taken off the server (concept §8.5): amber after 7 days, red after 30. One
/// never taken counts from when the post office began watching: amber at once, red after 30.
#[must_use]
pub fn offsite_line(offsite: &Json, at: u64) -> Line {
    let last = &offsite["last"];
    let Some(when) = last["at"].as_u64() else {
        let waited = at.saturating_sub(offsite["since"].as_u64().unwrap_or(at)) / 86_400;
        let text = "backups off the server: none yet; on the desk (Server, Backups), turn on \
                    On this computer, by itself, and the RadioPost app fetches each new backup \
                    into a folder you choose, or download one: one that stays on the server is \
                    lost with it";
        return if waited > 30 {
            line(
                Verdict::Fail,
                format!("{text} ({waited} days of mail at risk)"),
            )
        } else {
            line(Verdict::Warn, text.into())
        };
    };
    let days = at.saturating_sub(when) / 86_400;
    let with = if last["mail"].is_string() {
        "with the mailboxes"
    } else {
        "without the mailboxes"
    };
    let by = last["by"].as_str().unwrap_or("an operator");
    let (text, late) = match last["to"].as_str() {
        // fetched by an operator's computer by itself, while the RadioPost app was open
        Some(to) => (
            format!(
                "backups off the server: last fetched {}, by {by}'s computer {to}, {with}",
                ago(at.saturating_sub(when))
            ),
            format!("open the RadioPost app on {to}, or download one"),
        ),
        None => (
            format!(
                "backups off the server: last downloaded {}, by {by}, {with}",
                ago(at.saturating_sub(when))
            ),
            "download a newer one, or turn on On this computer, by itself (Server, Backups)"
                .to_owned(),
        ),
    };
    if days > 30 {
        line(Verdict::Fail, format!("{text}: {late} now"))
    } else if days > 7 {
        line(Verdict::Warn, format!("{text}: {late}"))
    } else {
        line(Verdict::Ok, text)
    }
}

/// The hourly check and the nightly backup, each on a thread of its own.
pub fn start(running: &Arc<Running>) {
    let checker = Arc::clone(running);
    std::thread::spawn(move || {
        // the first a minute after starting: the service and its neighbours are up by then
        std::thread::sleep(Duration::from_secs(60));
        loop {
            let h = checker.health_now();
            if h["fails"].as_u64().unwrap_or(0) > 0 {
                eprintln!("radiopost-po: health: {} checks failed", h["fails"]);
            }
            std::thread::sleep(Duration::from_secs(EVERY_S));
        }
    });
    let keeper = Arc::clone(running);
    std::thread::spawn(move || {
        loop {
            let today = day(now());
            let done = backups::list(keeper.files().dir())
                .first()
                .is_some_and(|(name, _, _)| name.contains(&today));
            if !done {
                match keeper.back_up() {
                    Ok(path) => eprintln!("radiopost-po: backup written: {path}"),
                    Err(e) => eprintln!("radiopost-po: the backup failed: {e}"),
                }
            }
            keeper.ask_mail_backup(now());
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400;

    #[test]
    fn the_mailboxes_last_backup_is_shown_with_its_size() {
        let now = 100 * DAY;
        let last = (
            "stalwart-2026-11-13.tar.gz".to_owned(),
            42 << 20,
            now - 3600,
        );
        let l = mailboxes_line(Some(&last), now);
        assert_eq!(l.verdict, Verdict::Ok);
        assert_eq!(
            l.text,
            "mailboxes: backed up today, stalwart-2026-11-13.tar.gz, 42.0 MB"
        );
        let old = (last.0.clone(), last.1, now - 3 * DAY);
        assert_eq!(mailboxes_line(Some(&old), now).verdict, Verdict::Fail);
        assert_eq!(mailboxes_line(None, now).verdict, Verdict::Note);
    }

    #[test]
    fn a_backup_off_the_server_ages_amber_then_red() {
        let now = 100 * DAY;
        let took = |days_ago: u64| {
            json!({"since": 0, "last": {"at": now - days_ago * DAY, "by": "KK4ODA",
                                         "bytes": 1, "mail": "stalwart-2026-11-13.tar.gz"}})
        };
        let l = offsite_line(&took(2), now);
        assert_eq!(l.verdict, Verdict::Ok);
        assert_eq!(
            l.text,
            "backups off the server: last downloaded 2 days ago, by KK4ODA, with the mailboxes"
        );
        assert_eq!(offsite_line(&took(7), now).verdict, Verdict::Ok);
        assert_eq!(offsite_line(&took(8), now).verdict, Verdict::Warn);
        assert_eq!(offsite_line(&took(30), now).verdict, Verdict::Warn);
        assert_eq!(offsite_line(&took(31), now).verdict, Verdict::Fail);
        // none yet: amber at once, red once the post office has waited 30 days for one
        let never =
            |since_days_ago: u64| json!({"since": now - since_days_ago * DAY, "last": null});
        assert_eq!(offsite_line(&never(0), now).verdict, Verdict::Warn);
        assert_eq!(offsite_line(&never(31), now).verdict, Verdict::Fail);
        let without = json!({"since": 0, "last": {"at": now, "by": "KK4ODA", "bytes": 1,
                                                  "mail": null}});
        assert!(
            offsite_line(&without, now)
                .text
                .ends_with("without the mailboxes")
        );
        // fetched by an operator's computer by itself: said so, and what to do when it stops
        let fetched = |days_ago: u64| {
            json!({"since": 0, "last": {"at": now - days_ago * DAY, "by": "KK4ODA", "bytes": 1,
                                         "mail": "stalwart-2026-11-13.tar.gz", "to": "shack-pc"}})
        };
        assert_eq!(
            offsite_line(&fetched(0), now).text,
            "backups off the server: last fetched today, by KK4ODA's computer shack-pc, with \
             the mailboxes"
        );
        let late = offsite_line(&fetched(8), now);
        assert_eq!(late.verdict, Verdict::Warn);
        assert!(
            late.text
                .ends_with(": open the RadioPost app on shack-pc, or download one"),
            "{}",
            late.text
        );
    }
}
