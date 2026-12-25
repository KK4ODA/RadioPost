// SPDX-License-Identifier: MIT OR Apache-2.0
//! The operator's desk: what `radiopost-po` adds under `/office` beside RP-5 §7.
//!
//! RP-5 §7 is what any post office may offer an operator's client. This service adds its own, as
//! RP-5 §7.2 and §7.3 allow: more members in `/office/status`, and endpoints a client may use or
//! ignore (`/office/outgoing`, `/office/name`, `/office/settings`, `/office/gateways`). They
//! answer only to a token RP-5 §7.1 lets in, and they live here, around [`PostOffice::handle`],
//! so that the vectors' replay of the post office itself stays exact.
//!
//! [`PostOffice::handle`]: crate::office::PostOffice::handle

use radiopost::ErrorCode;
use serde_json::{Value as Json, json};

use crate::office::{Outgoing, problem};
use crate::serve::{Running, Settings, now};

/// An answer: status, content type, body.
pub type Answer = (u16, &'static str, String);

fn ok(body: &Json) -> Answer {
    (200, "application/json", body.to_string())
}

/// A request the desk could not do, with the reason in words (RP-5 §1's `malformed`).
fn malformed(why: &str) -> Answer {
    (
        400,
        "application/problem+json",
        json!({"type": "about:blank", "title": why, "status": 400, "code": 2,
               "name": "malformed"})
        .to_string(),
    )
}

fn refused(code: ErrorCode, status: u16) -> Answer {
    let p = problem(code, Some(status));
    (
        status,
        "application/problem+json",
        p.body.unwrap_or_default().to_string(),
    )
}

impl Running {
    /// RP-5 §7.1 for the desk's own endpoints: the operator's callsign, or the status to refuse
    /// with (404 when the post office has no operators, 401 for no token, 403 for another's).
    fn operator(&self, token: Option<&str>) -> Result<String, u16> {
        let office = self.office();
        if office.config.operators.is_empty() {
            return Err(404);
        }
        let Some(token) = token else {
            return Err(401);
        };
        if let Some(op) = office.operator_token(token) {
            return Ok(op);
        }
        let valid = office
            .state
            .tokens
            .get(token)
            .is_some_and(|h| h.expires > now());
        Err(if valid { 403 } else { 401 })
    }

    /// The desk's answer to a request under `/office`, or `None` for RP-5 §7's own.
    pub(crate) fn desk(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Json>,
    ) -> Option<Answer> {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let own = matches!(
            (method, route),
            ("GET", "/office/outgoing" | "/office/gateways")
                | (
                    "POST",
                    "/office/outgoing"
                        | "/office/name"
                        | "/office/lookup"
                        | "/office/licences"
                        | "/office/mailboxes/check"
                        | "/office/mailbox"
                        | "/office/password"
                )
                | ("GET" | "PUT", "/office/settings")
                | ("GET" | "POST", "/office/post-offices")
        ) || (method == "GET" && route.starts_with("/office/lookup/"))
            || matches!(
                (method, route),
                (
                    "GET" | "POST",
                    "/office/health" | "/office/backup-keys" | "/office/dkim" | "/office/standby"
                ) | ("GET", "/office/jobs" | "/office/backups")
                    | ("POST", "/office/backup")
            )
            || (method == "POST" && route.starts_with("/office/jobs/"))
            || (method == "DELETE" && route.starts_with("/office/backup-keys/"));
        if !own {
            return None;
        }
        let who = match self.operator(token) {
            Ok(who) => who,
            Err(404) => return Some(refused(ErrorCode::UnknownMessage, 404)),
            Err(status) => return Some(refused(ErrorCode::NotAuthorized, status)),
        };
        let empty = json!({});
        let body = body.unwrap_or(&empty);
        if let Some(answer) = self.desk_care(method, route, &who, body) {
            return Some(answer);
        }
        let text = |k: &str| body.get(k).and_then(Json::as_str).unwrap_or("").to_owned();
        Some(match (method, route) {
            ("GET", "/office/outgoing") => ok(&self.outgoing_shown()),
            ("POST", "/office/outgoing") => self.mail_out(&who, &text("id"), &text("action")),
            ("POST", "/office/name") => {
                let (address, name) = (
                    radiopost::address::lowercase(&text("address")),
                    text("name"),
                );
                let mut office = self.office();
                if !office.state.accounts.contains(&address) || name.is_empty() {
                    return Some(refused(ErrorCode::Malformed, 400));
                }
                office.state.names.insert(address.clone(), name.clone());
                self.save(&office);
                eprintln!("radiopost-po: {who} named {address} {name:?}");
                ok(&json!({"address": address, "name": name}))
            }
            ("POST", "/office/lookup") => match self.look_up(&text("application")) {
                Some(entry) => ok(&entry),
                None => refused(ErrorCode::UnknownMessage, 404),
            },
            ("GET", _) if route.starts_with("/office/lookup/") => {
                let call = route.trim_start_matches("/office/lookup/").to_uppercase();
                let name = query
                    .split('&')
                    .find_map(|p| p.strip_prefix("name="))
                    .map(unescape)
                    .unwrap_or_default();
                ok(&self.evidence_for(&call, &name, None))
            }
            ("POST", "/office/licences") => {
                let started = self.fetch_fcc();
                eprintln!("radiopost-po: {who} asked for the FCC licence copy to be fetched");
                ok(&json!({"started": started, "fcc": self.fcc_status()}))
            }
            ("GET", "/office/settings") => ok(&self.desk_settings()),
            ("POST", "/office/mailboxes/check") => ok(&self.check_mailboxes()),
            ("POST", "/office/mailbox" | "/office/password") => {
                self.account_mailbox(route, &who, &text("address"))
            }
            ("GET" | "POST", "/office/radio-links") => self.radio_link(method, &who, body),
            ("GET", "/office/post-offices") => ok(&self.post_offices_view()),
            ("POST", "/office/post-offices") => match self.post_office_decision(body) {
                Ok(said) => {
                    eprintln!("radiopost-po: {who}: {said}");
                    ok(&self.post_offices_view())
                }
                Err(400) => refused(ErrorCode::Malformed, 400),
                Err(_) => refused(ErrorCode::Internal, 500),
            },
            _ => match self.put_settings(body) {
                Ok(said) => {
                    eprintln!("radiopost-po: {who} changed the settings: {said}");
                    ok(&self.desk_settings())
                }
                Err(400) => refused(ErrorCode::Malformed, 400),
                Err(_) => refused(ErrorCode::Internal, 500),
            },
        })
    }

    /// `POST /office/mailbox` (an account's mailbox, made now) or `/office/password` (a new
    /// password for it), asked by `who`: what was done, its password shown once.
    fn account_mailbox(&self, route: &str, who: &str, address: &str) -> Answer {
        let (done, what) = if route == "/office/mailbox" {
            (self.mailbox_for(address), "the mailbox of")
        } else {
            (self.new_password_for(address), "a new password for")
        };
        match done {
            Some(done) => {
                eprintln!("radiopost-po: {who} asked for {what} {address}");
                ok(&done)
            }
            None => refused(ErrorCode::UnknownMessage, 404),
        }
    }

    /// The operator's port's share of the desk, taken before it locks the post office:
    /// `GET`/`PUT /settings`, `GET /lookup?call=…&name=…`, `POST /licences` (fetch the copy),
    /// `POST /mailbox` (an account's mailbox, made now), `POST /password` (a new password for it).
    pub(crate) fn admin_desk(
        &self,
        method: &str,
        path: &str,
        body: &Json,
    ) -> Option<(u16, String)> {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let param = |k: &str| {
            query
                .split('&')
                .find_map(|p| p.strip_prefix(&format!("{k}=")))
                .map(unescape)
                .unwrap_or_default()
        };
        Some(match (method, route) {
            ("GET", "/settings") => (200, self.desk_settings().to_string()),
            ("PUT", "/settings") => match self.put_settings(body) {
                Ok(_) => (200, self.desk_settings().to_string()),
                Err(_) => (
                    400,
                    json!({"error": "a setting of the wrong kind"}).to_string(),
                ),
            },
            ("GET", "/lookup") => (
                200,
                self.evidence_for(&param("call").to_uppercase(), &param("name"), None)
                    .to_string(),
            ),
            ("POST", "/mailboxes/check") => (200, self.check_mailboxes().to_string()),
            ("POST", "/mailbox" | "/password") => {
                let address = body["address"].as_str().unwrap_or("");
                let done = if route == "/mailbox" {
                    self.mailbox_for(address)
                } else {
                    self.new_password_for(address)
                };
                match done {
                    Some(done) => (200, done.to_string()),
                    None => (
                        400,
                        json!({"error": format!("{address} is no account here")}).to_string(),
                    ),
                }
            }
            ("GET", "/post-offices") => (200, self.post_offices_view().to_string()),
            ("POST", "/post-offices") => match self.post_office_decision(body) {
                Ok(said) => {
                    eprintln!("radiopost-po: the operator's port: {said}");
                    (200, self.post_offices_view().to_string())
                }
                Err(_) => (
                    400,
                    json!({"error": "one of accept, block, unblock, forget with a domain not \
                                     this post office's, or refresh"})
                    .to_string(),
                ),
            },
            ("POST", "/health") => (200, self.health_now().to_string()),
            ("POST", "/licences") => (
                200,
                json!({"started": self.fetch_fcc(), "fcc": self.fcc_status()}).to_string(),
            ),
            _ => return None,
        })
    }

    /// The computers that fetch the backups by themselves (wishlist W38): each registered by its
    /// public key, and a backup sealed to one of them, nothing secret asked.
    fn desk_backup_keys(
        &self,
        method: &str,
        route: &str,
        who: &str,
        body: &Json,
    ) -> Option<Answer> {
        let text = |k: &str| body.get(k).and_then(Json::as_str).unwrap_or("").to_owned();
        Some(match (method, route) {
            // the computers that fetch backups by themselves, each by its public key
            ("GET", "/office/backup-keys") => {
                ok(&json!({"keys": crate::backups::keys(self.files().dir())}))
            }
            ("POST", "/office/backup-keys") => {
                let dir = self.files().dir();
                match crate::backups::add_key(dir, &text("public"), &text("label"), who, now()) {
                    Ok(id) => {
                        eprintln!(
                            "radiopost-po: {who} registered the computer {:?} ({id}) for backups",
                            text("label")
                        );
                        ok(&json!({"id": id, "keys": crate::backups::keys(dir)}))
                    }
                    Err(e) => malformed(&e),
                }
            }
            ("DELETE", _) if route.starts_with("/office/backup-keys/") => {
                let dir = self.files().dir();
                let id = route.trim_start_matches("/office/backup-keys/");
                match crate::backups::remove_key(dir, id) {
                    Ok(true) => {
                        eprintln!("radiopost-po: {who} forgot the backup computer {id}");
                        ok(&json!({"keys": crate::backups::keys(dir)}))
                    }
                    Ok(false) => refused(ErrorCode::UnknownMessage, 404),
                    Err(e) => {
                        eprintln!("radiopost-po: the backup computers: {e}");
                        refused(ErrorCode::Internal, 500)
                    }
                }
            }
            // a backup for a registered computer: sealed to its key, nothing secret asked
            ("POST", "/office/backup") if body.get("key").is_some_and(Json::is_string) => {
                let dir = self.files().dir();
                let id = text("key");
                let Some(label) = crate::backups::keys(dir)
                    .into_iter()
                    .find(|k| k["id"] == id.as_str())
                    .map(|k| k["label"].as_str().unwrap_or_default().to_owned())
                else {
                    return Some(refused(ErrorCode::UnknownMessage, 404));
                };
                match crate::backups::seal_for(dir, &id) {
                    Ok((sealed, mail)) => {
                        let at = now();
                        eprintln!(
                            "radiopost-po: the computer {label:?} of {who} fetched a backup{}",
                            mail.as_deref().map_or_else(String::new, |m| format!(
                                ", with the mailboxes of {m}"
                            ))
                        );
                        let noted = crate::backups::downloaded(
                            dir,
                            at,
                            who,
                            sealed.len(),
                            mail.as_deref(),
                            Some(&label),
                        )
                        .and_then(|()| crate::backups::fetched(dir, &id, at, sealed.len()));
                        if let Err(e) = noted {
                            eprintln!("radiopost-po: the fetch was not written down: {e}");
                        }
                        let domain = self.settings().domains.first().cloned().unwrap_or_default();
                        let name = format!("{domain}-{}.rpbackup", crate::lookups::day(at));
                        ok(
                            &json!({"name": name, "bytes": sealed.len(), "mail": mail, "key": id,
                                   "data": radiopost::base64url::encode(&sealed)}),
                        )
                    }
                    Err(e) => {
                        eprintln!("radiopost-po: a backup for {id}: {e}");
                        refused(ErrorCode::Internal, 500)
                    }
                }
            }
            _ => return None,
        })
    }

    /// The desk's share of the server's care: health, jobs, backups.
    fn desk_care(&self, method: &str, route: &str, who: &str, body: &Json) -> Option<Answer> {
        if let Some(answer) = self.desk_backup_keys(method, route, who, body) {
            return Some(answer);
        }
        // the standby post offices: listed with their jobs, added, removed, their recent mail
        // chosen, and an update or a restart asked for (crate::standby_jobs)
        if route == "/office/standby" {
            let settings = self.settings();
            let (base_url, domain) = (settings.base_url, settings.domains.first().cloned());
            let mut office = self.office();
            let answer =
                crate::serve::admin_standby(self.files().dir(), &mut office, method, body, who);
            if method == "POST" {
                self.save(&office);
            }
            drop(office);
            return Some(match answer {
                Ok(mut view) => {
                    view["primary"] = base_url.into();
                    view["domain"] = domain.into();
                    ok(&view)
                }
                Err(e) => malformed(&e),
            });
        }
        // what the desk lists of the gateways registered; RP-5 §7.7's withdrawal is the post
        // office's own
        if (method, route) == ("GET", "/office/gateways") {
            return Some(ok(&json!({"gateways": self.office().registrations()})));
        }
        // the DKIM keys rotated by hand, step by step (crate::dkim)
        if route == "/office/dkim" {
            let step = body.get("step").and_then(Json::as_str).unwrap_or("");
            let answer = if method == "GET" {
                self.dkim_view()
            } else {
                self.dkim_step(step, who)
            };
            return Some(match answer {
                Ok(view) => ok(&view),
                Err(e) => malformed(&e),
            });
        }
        let text = |k: &str| body.get(k).and_then(Json::as_str).unwrap_or("").to_owned();
        Some(match (method, route) {
            ("GET", "/office/health") => ok(&self.health().unwrap_or_else(|| self.health_now())),
            ("POST", "/office/health") => ok(&self.health_now()),
            ("GET", "/office/jobs") => ok(&self.jobs_status()),
            ("POST", _) if route.starts_with("/office/jobs/") => {
                let name = route.trim_start_matches("/office/jobs/");
                match self.ask_job(name, who) {
                    Ok(true) => ok(&self.jobs_status()),
                    Ok(false) => refused(ErrorCode::UnknownMessage, 404),
                    Err(e) => {
                        eprintln!("radiopost-po: the job {name}: {e}");
                        refused(ErrorCode::Internal, 500)
                    }
                }
            }
            ("GET", "/office/backups") => {
                let dir = self.files().dir();
                let listed = |l: Vec<(String, u64, u64)>| -> Vec<Json> {
                    l.into_iter()
                        .map(|(name, bytes, at)| json!({"name": name, "bytes": bytes, "at": at}))
                        .collect()
                };
                ok(&json!({"backups": listed(crate::backups::list(dir)),
                           "mail": listed(crate::backups::mail_list(dir)),
                           "downloaded": crate::backups::offsite(dir, now())["last"],
                           "keys": crate::backups::keys(dir)}))
            }
            ("POST", "/office/backup") => {
                let dir = self.files().dir();
                // the newest backup of the mailboxes goes too: this one leaves the server
                let mail = crate::backups::mail_list(dir).into_iter().next();
                let made = crate::backups::archive(dir, true)
                    .and_then(|zip| crate::backups::seal(&zip, &text("passphrase")));
                match made {
                    Ok(sealed) => {
                        let at = now();
                        let mail = mail.map(|(name, _, _)| name);
                        eprintln!(
                            "radiopost-po: {who} took a sealed backup{}",
                            mail.as_deref().map_or_else(String::new, |m| format!(
                                ", with the mailboxes of {m}"
                            ))
                        );
                        if let Err(e) = crate::backups::downloaded(
                            dir,
                            at,
                            who,
                            sealed.len(),
                            mail.as_deref(),
                            None,
                        ) {
                            eprintln!("radiopost-po: the download was not written down: {e}");
                        }
                        let domain = self.settings().domains.first().cloned().unwrap_or_default();
                        let name = format!("{domain}-{}.rpbackup", crate::lookups::day(at));
                        ok(&json!({"name": name, "bytes": sealed.len(), "mail": mail,
                                   "data": radiopost::base64url::encode(&sealed)}))
                    }
                    Err(e) => malformed(&e),
                }
            }
            _ => return None,
        })
    }

    /// What `/office/settings` shows: never the QRZ password, only whether there is one.
    pub(crate) fn desk_settings(&self) -> Json {
        let settings = self.settings();
        json!({
            "applications": if settings.info.applications.as_deref() == Some("open") {
                "open"
            } else {
                "closed"
            },
            "device_grants": settings.info.grants_on(),
            "approval": if settings.info.approves_automatically() {
                "automatic"
            } else {
                "by operators"
            },
            "operators": settings.operators(),
            "domains": settings.domains,
            "contact": settings.info.contact,
            "base_url": settings.base_url,
            "fcc": self.fcc_status(),
            "qrz": {"username": settings.lookups.qrz_username,
                    "password": settings.lookups.qrz_password.is_some()},
            "mailboxes": settings.mailboxes.shown(),
            "dkim": settings.health.dkim,
            "smtp": settings.smtp.is_some(),
        })
    }

    /// Whether the way to make mailboxes works, without making one: Stalwart asked for the
    /// post office's domain, or the command found.
    pub(crate) fn check_mailboxes(&self) -> Json {
        let settings = self.settings();
        let m = &settings.mailboxes;
        let domain = settings.domains.first().cloned().unwrap_or_default();
        match m.kind.as_str() {
            "stalwart" => match crate::mailboxes::stalwart_domain(m, &domain) {
                Ok(id) => json!({"ok": true,
                                 "said": format!("Stalwart answers, and has {domain} (domain {id})")}),
                Err(e) => json!({"ok": false, "said": e}),
            },
            "command" => match m.command.first() {
                Some(p) if std::path::Path::new(p).is_file() || which(p) => {
                    json!({"ok": true, "said": format!("{p} is there; it runs at each approval")})
                }
                Some(p) => json!({"ok": false, "said": format!("{p} is not found")}),
                None => json!({"ok": false, "said": "no command set"}),
            },
            _ => json!({"ok": false, "said": "no way to make mailboxes is set"}),
        }
    }

    /// `PUT /office/settings`: any of `applications` (`open`, `closed`), `device_grants` and `fcc` (true, false),
    /// `qrz_username` and `qrz_password` (empty clears). Returns what changed, for the log, or
    /// 400 for a member of the wrong kind, 500 when `config.json` could not be written.
    fn put_settings(&self, body: &Json) -> Result<String, u16> {
        let mut said = Vec::new();
        let applications = match body.get("applications") {
            None => None,
            Some(Json::String(s)) if s == "open" || s == "closed" => Some(s == "open"),
            Some(_) => return Err(400),
        };
        let fcc = match body.get("fcc") {
            None => None,
            Some(Json::Bool(b)) => Some(*b),
            Some(_) => return Err(400),
        };
        let grants = match body.get("device_grants") {
            None => None,
            Some(Json::Bool(b)) => Some(*b),
            Some(_) => return Err(400),
        };
        let string = |k: &str| -> Result<Option<String>, u16> {
            match body.get(k) {
                None => Ok(None),
                Some(Json::String(s)) => Ok(Some(s.trim().to_owned())),
                Some(_) => Err(400),
            }
        };
        let (user, pass) = (string("qrz_username")?, string("qrz_password")?);
        let dkim = match body.get("dkim") {
            None => None,
            Some(Json::Array(list)) => Some(
                list.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            ),
            Some(_) => return Err(400),
        };
        let mailboxes = mailboxes_of(body)?;
        let mut fetch = false;
        self.change_settings(|s| {
            if let Some(open) = applications {
                s.info.applications = open.then(|| "open".to_owned());
                s.info.updated = now();
                said.push(format!(
                    "applications {}",
                    if open { "open" } else { "closed" }
                ));
            }
            if let Some(on) = grants {
                // RP-5 §6.10: on is the default, so on is kept as nothing said
                s.info.device_grants = (!on).then_some(false);
                s.info.updated = now();
                said.push(format!("device grants {}", if on { "on" } else { "off" }));
            }
            if let Some(on) = fcc {
                fetch = on && !s.lookups.fcc;
                s.lookups.fcc = on;
                said.push(format!("FCC copy {}", if on { "on" } else { "off" }));
            }
            if let Some(u) = user {
                said.push("QRZ account".into());
                s.lookups.qrz_username = (!u.is_empty()).then_some(u);
            }
            if let Some(p) = pass {
                s.lookups.qrz_password = (!p.is_empty()).then_some(p);
            }
            if let Some(d) = dkim {
                said.push(format!("DKIM selectors {}", d.join(", ")));
                s.health.dkim = d;
            }
            if let Some((kind, m)) = mailboxes {
                let text = |k: &str| m[k].as_str().map(str::trim).map(str::to_owned);
                s.mailboxes.kind = kind;
                if let Some(url) = text("url") {
                    s.mailboxes.url = url;
                }
                if let Some(key) = text("api_key") {
                    s.mailboxes.api_key = (!key.is_empty()).then_some(key);
                }
                if let Some(login) = text("login") {
                    s.mailboxes.login = (!login.is_empty()).then_some(login);
                }
                if let Some(cmd) = text("command") {
                    s.mailboxes.command = cmd.split_whitespace().map(str::to_owned).collect();
                }
                if let Some(q) = m.get("quota_mb") {
                    s.mailboxes.quota_mb = q.as_u64();
                }
                let how = if s.mailboxes.kind.is_empty() {
                    "hand"
                } else {
                    s.mailboxes.kind.as_str()
                };
                said.push(format!("mailboxes by {how}"));
            }
        })
        .map_err(|e| -> u16 {
            eprintln!("radiopost-po: cannot save config.json: {e}");
            500
        })?;
        if fetch && self.fcc_stale() {
            self.fetch_fcc();
        }
        Ok(said.join(", "))
    }

    /// `POST /office/post-offices`: one of `{"accept": D}`, `{"block": D}`, `{"unblock": D}`,
    /// `{"forget": D}`, `{"refresh": true}` (RP-1 §7.5), or `{"fingerprint": {"domain": D,
    /// "fingerprints": [F, ...]}}` (RP-1 §7.6).
    fn post_office_decision(&self, body: &Json) -> Result<String, u16> {
        if body.get("refresh").and_then(Json::as_bool) == Some(true) {
            return self.decide_post_office("refresh", "");
        }
        if let Some(f) = body.get("fingerprint") {
            let domain = f["domain"].as_str().unwrap_or("");
            let typed: Vec<String> = match &f["fingerprints"] {
                Json::Array(a) => a
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect(),
                Json::String(t) => t
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
                    .collect(),
                _ => Vec::new(),
            };
            return self.know_by_fingerprint(domain, &typed);
        }
        for action in ["accept", "block", "unblock", "forget"] {
            if let Some(domain) = body.get(action).and_then(Json::as_str) {
                return self.decide_post_office(action, domain);
            }
        }
        Err(400)
    }

    /// Changes the settings at once, and keeps them in `config.json`.
    ///
    /// # Errors
    ///
    /// `config.json` could not be written.
    pub fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let mut settings = self.settings();
        change(&mut settings);
        self.files().write(
            "config.json",
            &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
        )?;
        {
            let mut office = self.office();
            office.config.applications_open = settings.info.applications.as_deref() == Some("open");
            office.config.device_grants = settings.info.grants_on();
            office.config.automatic_approval = settings.info.approves_automatically();
            // the post offices its operators accept or block count at once (RP-1 §7.5)
            office.config.trust = crate::serve::trust_of(&settings, &office.config.key);
            office.know_fingerprints(crate::serve::fingerprints_of(&settings));
        }
        self.set_settings(settings);
        Ok(())
    }

    /// Opens or closes applications (RP-5 §4.1, §6.7) at once, and keeps it in `config.json`.
    ///
    /// # Errors
    ///
    /// `config.json` could not be written.
    pub fn take_applications(&self, take: bool) -> Result<(), String> {
        self.change_settings(|s| {
            s.info.applications = take.then(|| "open".to_owned());
            s.info.updated = now();
        })
    }

    /// The jobs table for this post office and program.
    fn jobs_table(&self) -> Vec<crate::jobs::Job> {
        let exe = std::env::current_exe().unwrap_or_else(|_| "/usr/local/bin/radiopost-po".into());
        crate::jobs::table(self.files().dir(), &exe)
    }

    /// Where the jobs stand (`jobs`).
    #[must_use]
    pub fn jobs_status(&self) -> Json {
        crate::jobs::status(self.files().dir(), &self.jobs_table())
    }

    /// Asks the runner for `name`, for `who`.
    ///
    /// # Errors
    ///
    /// The request could not be written.
    pub fn ask_job(&self, name: &str, who: &str) -> Result<bool, String> {
        let asked = crate::jobs::request(self.files().dir(), &self.jobs_table(), name, who, now())?;
        if asked {
            eprintln!("radiopost-po: {who} asked for the job {name}");
        }
        Ok(asked)
    }

    /// Each account of `/office/accounts` (RP-5 §7.4) with `mailbox`: whether the mail server has
    /// one for it, when the mail server can be asked. The desk offers to make a missing one.
    pub(crate) fn mark_mailboxes(&self, answer: &mut Json) {
        let have = match crate::mailboxes::addresses(&self.settings().mailboxes) {
            Ok(Some(have)) => have,
            Ok(None) => return,
            Err(e) => {
                eprintln!("radiopost-po: the mail server's mailboxes could not be listed: {e}");
                return;
            }
        };
        // accounts, and lists, whose email the mail server refuses without one (RP-6 §2.7)
        for set in ["accounts", "lists"] {
            for a in answer[set].as_array_mut().into_iter().flatten() {
                let address = a["address"].as_str().unwrap_or("").to_lowercase();
                a["mailbox"] = json!(have.contains(&address));
            }
        }
    }

    /// An operator's hand on Mail out (`POST /office/outgoing`, design 13 §2): hold, retry or
    /// drop every entry of one message.
    fn mail_out(&self, who: &str, id: &str, action: &str) -> Answer {
        let mut office = self.office();
        match crate::email::act_on_outgoing(&mut office.state.outgoing, id, action, now()) {
            Ok(done) => {
                self.save(&office);
                eprintln!("radiopost-po: {who}: {action} {id} for {}", done["to"]);
                ok(&done)
            }
            Err((404, _)) => refused(ErrorCode::UnknownMessage, 404),
            Err(_) => refused(ErrorCode::Malformed, 400),
        }
    }

    /// A radio link set or removed at the desk (*Settings, Radio links*; RP-5 §7.10).
    fn radio_link(&self, method: &str, who: &str, body: &Json) -> Answer {
        if method != "POST" {
            return ok(&self.office().radio_links_view());
        }
        let mut office = self.office();
        office.at(now());
        match office.set_radio_link(body) {
            Ok(links) => {
                self.save(&office);
                eprintln!(
                    "radiopost-po: {who} set the radio links: {}",
                    links["radio_links"]
                );
                ok(&links)
            }
            Err((_, why)) => malformed(&why),
        }
    }

    /// What waits to go on by email, as operators see it: a list's copies left out (RP-6 §2.7),
    /// and beside it the recipients placed at a radio link's gateway (RP-7 §4.5), one line a
    /// recipient's road.
    pub(crate) fn outgoing_shown(&self) -> Json {
        let office = self.office();
        let shown: Vec<Json> = office.state.outgoing.iter().map(Outgoing::shown).collect();
        json!({"outgoing": shown, "relayed": office.state.relayed})
    }

    /// The members `/office/status` gains from the service (RP-5 §7.2 allows them).
    pub(crate) fn status_extras(&self, status: &mut Json) {
        let settings = self.settings();
        let office = self.office();
        status["version"] = json!(env!("CARGO_PKG_VERSION"));
        status["update"] = json!(self.update_status());
        status["outgoing"] = json!(office.state.outgoing.len());
        // the age of Mail out: the oldest entry still tried, and how many are held
        status["outgoing_oldest"] = json!(crate::email::oldest_tried(&office.state.outgoing));
        status["outgoing_held"] = json!(office.state.outgoing.iter().filter(|o| o.held).count());
        status["seen"] = json!(office.state.seen.len()); // RP-1 §7.5: for the operators to decide
        status["applications_open"] = json!(settings.info.applications.as_deref() == Some("open"));
        status["operators"] = json!(settings.operators());
        status["domains"] = json!(settings.domains);
        drop(office);
        if let Some(h) = self.health() {
            status["health"] = json!({"fails": h["fails"], "at": h["at"]});
        }
        if let Some((name, _, at)) = crate::backups::list(self.files().dir()).first() {
            status["backup"] = json!({"name": name, "at": at});
        }
    }
}

/// A query value with `+` and `%XX` undone.
fn unescape(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(x) => {
                        out.push(x);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether `program` is on the PATH.
fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join(program).is_file()))
}

/// The `mailboxes` member of a `PUT /office/settings`: its kind and the whole object.
fn mailboxes_of(body: &Json) -> Result<Option<(String, Json)>, u16> {
    match body.get("mailboxes") {
        None => Ok(None),
        Some(m) if m.is_object() => {
            let kind = m["kind"].as_str().unwrap_or("").to_owned();
            if matches!(kind.as_str(), "" | "stalwart" | "command") {
                Ok(Some((kind, m.clone())))
            } else {
                Err(400)
            }
        }
        Some(_) => Err(400),
    }
}
