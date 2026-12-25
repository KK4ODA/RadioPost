// SPDX-License-Identifier: MIT OR Apache-2.0
//! `radiopost-po`: a RadioPost post office, and its operator's commands.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use ed25519_dalek::SigningKey;
use radiopost::base64url;
use radiopost_postoffice::check::{self, Verdict};
use radiopost_postoffice::documents::Info;
use radiopost_postoffice::known::{self, Lookup};
use radiopost_postoffice::serve::{self, Files, Running, Settings};
use radiopost_update::{Product, Watch};
use serde_json::{Value as Json, json};

const USAGE: &str = "\
usage: radiopost-po --dir DIR COMMAND
       radiopost-po update
       radiopost-po install --domain D --operator CALL --contact EMAIL [--dry-run] [--yes]
                     set up a post office on a fresh Debian server, as root: the firewall, the
                     server's name, SSH by key, Caddy, Stalwart, the post office and its jobs
                     runner, then DNS and the check; each step skipped when it is done, so it
                     can run again; --dry-run says what it would do

  init --domain D --base-url URL --operator CALL --contact EMAIL [--country US]
       [--listen 127.0.0.1:8770] [--admin 127.0.0.1:8771] [--jmap URL] [--imap HOST:PORT]
       [--hooks 127.0.0.1:8772] [--hook-token T] [--smtp smtp://USER:PASS@127.0.0.1:587]
                     make a post office: its key, settings and state; print its DNS records
  serve              serve the API (plain HTTP: put HTTPS in front), the operator's port, the
                     door for the mail server's MTA hooks, and send email out by SMTP
  dns                the DNS records to publish (RP-1 §7.1)
  key [--new | --revoke KID]
                     the post office's keys (RP-1 §7.4): --new replaces the key it signs with,
                     the old one listed until its last credential expires; --revoke takes a
                     former key out and revokes every credential it signed (RP-1 §8). Shows the
                     keys and the DNS records to publish
  know --domain D [--resolver URL]
                     know another post office (RP-1 §7.5): its DNS records and documents are
                     fetched, shown, and refreshed every six hours by the service
  know --domain D --public KEY [--api URL] [--not-before T --not-after T]
                     know one by a key typed here, for one not in DNS yet (restart to take
                     effect); what is fetched of it later serves first
  know --domain D --fingerprint \"XXXX XXXX XXXX XXXX[, ...]\"
                     know one by the fingerprint of its key (RP-1 §7.6), read from its station
                     card or heard on a voice net: its keys come on the air when the stations
                     talk and are kept only when they match; DNS, when it is reached, confirms
                     them or stops it
  post-offices [--block D | --unblock D | --forget D | --refresh]
                     the post offices known, seen (met, and not known) and blocked; block one,
                     unblock it, forget one known, or fetch the known ones again
  code --address A --operator CALL [--send] [--receive] [--role] [--name NAME]
                     a one-time enrollment code (RP-5 §6.1), good for a week; for a new
                     account, its mailbox is made too and its password shown once
  mailbox --address A
                     make an account's mailbox in the mail server now, for one that has none;
                     its password is shown once: give it on off the air. For a list, the
                     mailbox its email needs (RP-6 §2.7), which keeps nothing
  password --address A
                     a new password for an account's mailbox, for a user who lost theirs; the
                     old one stops working, the new one is shown once: give it on off the air
  name --address A --name NAME
                     the display name of the account's email (RP-6 §3.1)
  deliver --to ADDR --from ADDR --subject TEXT --air FILE [--licensed]
                     put a message's air form in a mailbox by hand
  revoke --device KEY revoke every credential of a device key (base64url or hex)
  gateways           the gateways registered here: each one's account, credentials and copies
  unregister --callsign CALL
                     withdraw a gateway's registration (RP-5 §7.7), whoever registered it: it
                     leaves the gateway list, its credentials are revoked, and the copies placed
                     there are dropped (the mail stays in the mailboxes)
  applications [--open | --close]
                     the applications for accounts (RP-5 §6.7); open or close them
  licences [--on | --off | --fetch | --from ZIP]
                     the copy of the FCC's licence database: turn it on or off (fetched each
                     week), fetch it now, or build it from a downloaded l_amat.zip
  qrz --username U --password P
                     look callsigns up in QRZ.com's callbook too, with your account (empty clears)
  mailboxes [--stalwart URL --key KEY | --command PROGRAM | --off] [--check]
                     make each new account's mailbox in the mail server: by Stalwart's API,
                     or by your program (given the address and name; the password in
                     RADIOPOST_PASSWORD); --check asks without making one
  lookup CALL [--name NAME]
                     what the post office finds of a callsign: the FCC copy, QRZ, its history
  health             check the post office now, as the service does each hour, and say how it went
  jobs [--install]   run the jobs the desk asked for (the root-owned runner does, as root); with
                     --install, put that runner in place once (run with sudo)
  backup --to FILE [--passphrase-file F]
                     the post office's key, settings and state, and the newest backup of the
                     mail server's mailboxes, in one file, sealed with the passphrase in F when
                     given
  restore FILE [--force] [--passphrase-file F] [--without-mail]
                     put a backup's files back (stop the service first), and its mailboxes:
                     Stalwart stopped, its data moved aside and replaced, Stalwart started again
                     (as root); --without-mail leaves the mail server alone
  mail-backup        back up the mail server's mailboxes now: Stalwart stopped, /var/lib/stalwart
                     and /etc/stalwart archived, Stalwart started again; the last three kept
                     (as root: the jobs runner does it each night)
  lists              the lists (RP-5 §6.9): each one's name, owners, senders, members and gateways
  list --make ADDR --name NAME --owner ADDR[,ADDR…] | --remove ADDR
                     make a list, its first owners named (they keep it from their clients), or
                     remove one; mail it delivered stays in the mailboxes
  trustees ADDR [--set ADDR[,ADDR…]]
                     name the accounts here that keep a role mailbox's volunteers (RP-5 §6.13):
                     they give codes and revoke them by callsign, never an operator's; an empty
                     --set names none. Without --set, says who they are
  approve ID [--role] | decline ID --text TEXT | postcard ID
                     decide an application: its credential issued, refused with a reason, or a
                     code made to send by post to the address on the licence
  route --via CALL --users-at CALL,CALL…
                     a radio route (RP-7 §6.1): while a gateway of --users-at is cut off from
                     the Internet, its users' mail goes to --via, which holds it for that
                     gateway to collect by radio; --users-at empty removes the route
  routes             the radio routes
  radio-link --domain D --partner CALL --gateway CALL --dial HZ --every S --at S --length S
                     a radio link to another post office (RP-5 §7.10), known first: mail for D
                     still in Mail out after 15 minutes goes to --gateway, registered here,
                     which calls --partner, D's gateway, in its window (--dial in hertz; the
                     window opens --at seconds into each --every seconds, for --length seconds)
  radio-link --remove D
                     remove the link to D
  radio-links        the radio links, and the mail that waits for each
  backup-mx [--add NAME | --remove NAME]
                     the backup mail servers (wishlist W38): --add makes one's token, shown
                     once, which it fetches the door's copy of the accounts with and seals
                     its verdicts with; --remove takes one away
  backup-door --primary URL --token-file FILE [--listen ADDR] [--host NAME]
                     on the backup mail server: its own door, for its mail server's MTA hook
                     (--listen, 127.0.0.1:8472 by default), judging as the post office's does
                     with a copy fetched from it every five minutes; --host is the name its
                     mail server receives as. Kept in the directory and run again with no
                     flags
  standby --add NAME --public KEY [--address IP[,IP]] | --remove NAME
                     on the main post office: a standby post office (a second server that holds
                     a copy and takes over when this one is lost), its key and addresses given;
                     its token is shown once. With no flags, the standbys and when each last
                     asked
  standby --choose NAME --accounts ADDR[,ADDR] [--keep-days N] [--keep-mb N]
                     on the main post office: the accounts whose mail since the nightly backup
                     the standby keeps (sent each hour, 7 days and 200 MB each by default); no
                     accounts stops it
  standby --job update|restart --name NAME
                     on the main post office: ask a standby to update or restart; it does at its
                     next check-in, within 5 minutes
  standby --key | --primary URL --token-file FILE | --status
                     on the standby: its key to register (made the first time), its setting up
                     (the main post office's base URL and the token it gave; a copy is taken at
                     once), or what it holds. With no flags, its service: a copy asked for every
                     hour, put in the directory with the post office stopped
  held-copies --holder DOMAIN | --none
                     on a home post office: the known post office that holds a copy of its
                     users' recent mail (7 days, 50 MB each), for the users who opt in from
                     their client; --none ends it. With no flags, how it stands
  hold-for --add DOMAIN [--total-mb N] | --remove DOMAIN | --fetch DOMAIN
                     on a holding post office: hold copies for a known post office's users,
                     N MB in all (500 by default; 50 an account, users past it refused), stop
                     and delete them, or ask now. With no flags, what it holds
  take-over [--without-mail] [--no-start]
                     on the standby (as root): refused while the main post office answers; the
                     mailboxes put back, the standby's service stopped and the post office's
                     started, then the recent mail kept for chosen accounts put back. Then point
                     the post office's name at this server in DNS
  put-back-recent    on a standby that took over: the recent mail it kept put into the
                     mailboxes again (what is there already is skipped)
  outgoing [--hold ID | --retry ID | --drop ID]
                     the mail waiting to go on by email, with when each was queued; or one
                     message held (not tried until retried), retried now with its three days
                     counted afresh, or dropped
  status             accounts, gateways, codes, sessions
  check [--dkim SELECTOR,…] [--resolver URL]
                     the post office checked from outside: its DNS records, reverse DNS, the API
                     over HTTPS, the door, and the mail server's submission port (no mail sent)
  update             replace radiopost-po, and the other RadioPost programs beside it, with the
                     newest release's, their signature checked with the project's update key
                     (run it with sudo); then restart the service";

struct Args {
    words: Vec<String>,
}

impl Args {
    fn one(&self, flag: &str) -> Option<String> {
        let i = self.words.iter().position(|w| w == flag)?;
        self.words.get(i + 1).cloned()
    }

    fn need(&self, flag: &str) -> Result<String, String> {
        self.one(flag).ok_or_else(|| format!("{flag} is needed"))
    }

    fn has(&self, flag: &str) -> bool {
        self.words.iter().any(|w| w == flag)
    }
}

fn key_bytes(text: &str) -> Option<[u8; 32]> {
    let hex: Option<Vec<u8>> = (text.len() == 64).then(|| {
        (0..64)
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
            .collect()
    });
    hex.filter(|b| b.len() == 32)
        .or_else(|| base64url::decode(text))
        .and_then(|b| b.try_into().ok())
}

fn init(files: &Files, a: &Args) -> Result<(), String> {
    if files.settings().is_ok() {
        return Err("this directory already holds a post office".into());
    }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
    let at = serve::now();
    let domain = a.need("--domain")?;
    let host = a
        .need("--base-url")?
        .split("://")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or("")
        .to_owned();
    let settings = Settings {
        domains: vec![domain],
        base_url: a.need("--base-url")?,
        listen: a.one("--listen").unwrap_or_else(|| "127.0.0.1:8770".into()),
        admin: a.one("--admin").unwrap_or_else(|| "127.0.0.1:8771".into()),
        info: Info {
            operator: a.need("--operator")?,
            contact: a.need("--contact")?,
            country: a.one("--country").unwrap_or_else(|| "US".into()),
            max_air_bytes: 65_536,
            max_email_bytes: 10_485_760,
            gateways: "any".into(),
            mail: json!({
                "jmap": a.one("--jmap").unwrap_or_else(|| format!("https://{host}/jmap/session")),
                "imap": a.one("--imap").unwrap_or_else(|| format!("{host}:993")),
            }),
            updated: at,
            not_before: at - 86_400,
            not_after: at + 5 * 365 * 86_400,
            post_offices: Vec::new(),
            applications: None,
            approval: None,
            device_grants: None,
            former_keys: Vec::new(),
            revoked_keys: Vec::new(),
        },
        known: Vec::new(),
        blocked: Vec::new(),
        resolver: None,
        hooks: Some(a.one("--hooks").unwrap_or_else(|| "127.0.0.1:8772".into())),
        hook_token: a.one("--hook-token"),
        smtp: a.one("--smtp"),
        operators: Vec::new(),
        lookups: radiopost_postoffice::lookups::LookupSettings::default(),
        mailboxes: radiopost_postoffice::mailboxes::MailboxSettings::default(),
        health: radiopost_postoffice::serve::HealthSettings::default(),
        mail_server: true,
        compress: true,
    };
    let hex: String = radiopost::cbor::hex(&seed);
    files.write("key.hex", &(hex + "\n"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(
            PathBuf::from(a.need("--dir")?).join("key.hex"),
            std::fs::Permissions::from_mode(0o600),
        );
    }
    files.write(
        "config.json",
        &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
    )?;
    let running = Running::load(&PathBuf::from(a.need("--dir")?), serve::system_draw())?;
    let office = running.office();
    files.write(
        "state.json",
        &serde_json::to_string_pretty(&office.state).map_err(|e| e.to_string())?,
    )?;
    let public = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
    let public_hex: String = radiopost::cbor::hex(&public);
    println!("Post office made. key.hex is its secret: keep it, and back it up.\n");
    println!("Publish these DNS records:");
    for r in office.dns_records(&settings.info, serve::now()) {
        println!("  {r}");
    }
    println!("\nIts users trust it with:");
    for d in &settings.domains {
        println!(
            "  radiopost trust {d} {public_hex} {} {}",
            settings.info.not_before, settings.info.not_after
        );
    }
    Ok(())
}

/// `code`: a one-time enrollment code (RP-5 §6.1), and for a new account its mailbox.
fn code(files: &Files, a: &Args) -> Result<(), String> {
    let mut flags = Vec::new();
    for f in ["send", "receive", "role"] {
        if a.has(&format!("--{f}")) {
            flags.push(f);
        }
    }
    if flags.is_empty() {
        flags = vec!["send", "receive"];
    }
    let body = json!({"address": a.need("--address")?, "operator": a.need("--operator")?,
                      "flags": flags, "name": a.one("--name").unwrap_or_default()});
    let answer = admin(files, "POST", "/code", &body)?;
    println!(
        "{}  for {} ({}), good for a week",
        answer["code"].as_str().unwrap_or(""),
        answer["address"].as_str().unwrap_or(""),
        answer["operator"].as_str().unwrap_or("")
    );
    if answer["operates"] == json!(true) {
        println!(
            "{} operates this post office: whoever enrolls with this code can use the desk",
            answer["operator"].as_str().unwrap_or("")
        );
    }
    if answer["mailbox"].is_object() {
        say_mailbox(&answer["mailbox"]);
    }
    Ok(())
}

/// What became of an account's mailbox (`crate::aftercare`): made, with its password, which is
/// never kept, or why not.
fn say_mailbox(mailbox: &Json) {
    // RP-6 §2.7: a list's mailbox only lets its email in; nobody signs in to it
    if mailbox["list"] == true {
        match mailbox["error"].as_str() {
            Some(e) => println!(
                "no mailbox made: {e}\n\
                 email to the list is refused until it has one: `mailbox --address` makes it"
            ),
            None => println!(
                "mailbox made for {}: email to the list comes in, and nothing is kept there",
                mailbox["address"].as_str().unwrap_or("the list")
            ),
        }
        return;
    }
    match (mailbox["password"].as_str(), mailbox["error"].as_str()) {
        (Some(pw), _) => println!(
            "mailbox made for {}: its password for mail programs is {pw}\n\
             it is not kept: give it to them off the air, never in a message by radio",
            mailbox["address"].as_str().unwrap_or("the account")
        ),
        (None, Some(e)) => println!(
            "no mailbox made: {e}\n\
             email from outside is refused for the account until it has one"
        ),
        (None, None) => {}
    }
}

/// `mailbox` (an account's missing mailbox, made now) or `password` (a new password for it).
fn mailbox_command(files: &Files, a: &Args, command: &str) -> Result<(), String> {
    let body = json!({"address": a.need("--address")?});
    let done = admin(files, "POST", &format!("/{command}"), &body)?;
    if command == "mailbox" {
        say_mailbox(&done);
    } else {
        say_password(&done);
    }
    Ok(())
}

/// What became of a new password for an account's mailbox: set, shown once, or why not.
fn say_password(set: &Json) {
    match (set["password"].as_str(), set["error"].as_str()) {
        (Some(pw), _) => println!(
            "a new password for {}: {pw}\n\
             the old one no longer works; this one is not kept: give it to them off the air, \
             never in a message by radio",
            set["address"].as_str().unwrap_or("the account")
        ),
        (None, Some(e)) => println!("no new password set: {e}"),
        (None, None) => {}
    }
}

/// One of the operator's commands, sent to the running post office's own port.
fn admin(files: &Files, method: &str, path: &str, body: &Json) -> Result<Json, String> {
    let at = files.settings()?.admin;
    let mut s = TcpStream::connect(&at)
        .map_err(|e| format!("the post office is not running at {at}: {e}"))?;
    let text = body.to_string();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {at}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
    .map_err(|e| e.to_string())?;
    let mut answer = String::new();
    s.read_to_string(&mut answer).map_err(|e| e.to_string())?;
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    let json: Json =
        serde_json::from_str(body).map_err(|_| format!("the post office said: {answer}"))?;
    if let Some(e) = json.get("error").and_then(Json::as_str) {
        return Err(e.to_owned());
    }
    Ok(json)
}

fn check(files: &Files, a: &Args) -> Result<(), String> {
    let settings = files.settings()?;
    let public = files.key()?.verifying_key().to_bytes();
    let resolver = a
        .one("--resolver")
        .unwrap_or_else(|| radiopost_api::RESOLVER.into());
    let selectors: Vec<String> = a
        .one("--dkim")
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let selectors = if selectors.is_empty() {
        // the ones given before, here or on the desk
        settings.health.dkim.clone()
    } else {
        // the hourly check asks the same from now on
        let _ = admin(files, "PUT", "/settings", &json!({"dkim": selectors}));
        selectors
    };
    let mut lines = check::run(&settings, &public, &resolver, &selectors);
    lines.push(update_line());
    lines.push(match admin(files, "GET", "/status", &Json::Null) {
        Ok(status) => check::Line {
            verdict: Verdict::Note,
            text: format!(
                "the post office: {} accounts, {} waiting to go out by email",
                status["accounts"], status["outgoing"]
            ),
        },
        Err(e) => check::Line {
            verdict: Verdict::Fail,
            text: format!("the operator's port: {e}"),
        },
    });
    for line in &lines {
        let mark = match line.verdict {
            Verdict::Ok => "ok  ",
            Verdict::Fail => "FAIL",
            Verdict::Warn => "warn",
            Verdict::Note => "note",
        };
        println!("{mark}  {}", line.text);
    }
    let failed = lines.iter().filter(|l| l.verdict == Verdict::Fail).count();
    if failed > 0 {
        return Err(format!("{failed} of {} checks failed", lines.len()));
    }
    println!("ready");
    Ok(())
}

/// Whether a newer release is out, as a line of `check`.
fn update_line() -> check::Line {
    let current = env!("CARGO_PKG_VERSION");
    let (verdict, text) =
        match radiopost_update::check(&radiopost_update::channel(), Product::Tools, current) {
            Ok(None) => (
                Verdict::Ok,
                format!("RadioPost {current} is the newest release"),
            ),
            Ok(Some(offer)) => (
                Verdict::Note,
                format!(
                    "RadioPost {} is out (this is {current}): `sudo radiopost-po update`, then \
                     restart the service",
                    offer.version
                ),
            ),
            Err(e) => (Verdict::Note, format!("the update channel: {e}")),
        };
    check::Line { verdict, text }
}

/// `update`: the programs beside this one replaced with the newest release's.
fn update() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("where is this program: {e}"))?;
    let dir = exe.parent().ok_or("this program is in no directory")?;
    let said = radiopost_update::install_tools(
        &radiopost_update::channel(),
        env!("CARGO_PKG_VERSION"),
        dir,
        radiopost_update::public_key(),
    )?;
    println!("{said}");
    if said.starts_with("updated") {
        println!("restart the post office to run it: sudo systemctl restart radiopost-po");
    }
    Ok(())
}

/// Says in the log when a newer release is out: at start, and when the channel offers another
/// (asked every six hours).
fn watch_updates(running: &Running) {
    let watch = Watch::new(
        Product::Tools,
        env!("CARGO_PKG_VERSION"),
        &radiopost_update::channel(),
    );
    running.watch_updates(Arc::clone(&watch));
    std::thread::spawn(move || {
        let mut said = None;
        loop {
            watch.check();
            if let Some(offer) = watch.offer()
                && said.as_ref() != Some(&offer.version)
            {
                eprintln!(
                    "radiopost-po: RadioPost {} is out (this is {}): `sudo radiopost-po update`, \
                     then `sudo systemctl restart radiopost-po`",
                    offer.version,
                    env!("CARGO_PKG_VERSION")
                );
                said = Some(offer.version);
            }
            std::thread::sleep(radiopost_update::EVERY);
        }
    });
}

/// `know`: another post office accepted (RP-1 §7.5), as DNS gives it, or by a key typed here.
fn know(files: &Files, a: &Args) -> Result<(), String> {
    let domain = a.need("--domain")?.to_lowercase();
    if a.has("--public") {
        return know_typed(files, a, &domain);
    }
    if a.has("--fingerprint") {
        return know_fingerprint(files, a, &domain);
    }
    let settings = files.settings()?;
    let resolver = a
        .one("--resolver")
        .or(settings.resolver.clone())
        .unwrap_or_else(|| radiopost_api::RESOLVER.into());
    match known::fetch(&resolver, &domain, serve::now()) {
        Lookup::Failed(e) => return Err(format!("DNS did not answer: {e}")),
        Lookup::NoRecord => {
            return Err(format!(
                "{domain} has no RadioPost API record in DNS (RP-1 §7.1): if it is a post office \
                 not in DNS yet, give its key with --public"
            ));
        }
        Lookup::Found { found, error, .. } => {
            println!("{domain}");
            println!("  API      {}", found.api);
            for k in &found.keys {
                println!("  key      {}", k.kid);
            }
            println!(
                "  DNSSEC   {}",
                if found.dnssec { "signed" } else { "not signed" }
            );
            for (label, k) in [
                ("operator", "operator"),
                ("contact", "contact"),
                ("country", "country"),
            ] {
                if let Some(v) = found.info[k].as_str() {
                    println!("  {label:<8} {v}");
                }
            }
            if let Some(e) = error {
                println!("  not whole: {e}; the service keeps trying");
            }
        }
    }
    match admin(files, "POST", "/post-offices", &json!({"accept": domain})) {
        Ok(_) => println!("{domain} known; the service fetches it now and every six hours"),
        Err(e) if e.starts_with("the post office is not running") => {
            let mut settings = files.settings()?;
            if !known::accepted(&settings).contains(&domain) {
                settings.known.push(json!({"domain": domain}));
            }
            settings.blocked.retain(|b| b != &domain);
            files.write(
                "config.json",
                &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
            )?;
            println!("{domain} known; the service fetches it when it starts");
        }
        Err(e) => return Err(e),
    }
    Ok(())
}

/// `post-offices`: what the service knows, has seen and has blocked; or a decision on one.
fn post_offices(files: &Files, a: &Args) -> Result<(), String> {
    let mut decision = None;
    for action in ["block", "unblock", "forget"] {
        if let Some(d) = a.one(&format!("--{action}")) {
            decision = Some(json!({action: d}));
        }
    }
    if a.has("--refresh") {
        decision = Some(json!({"refresh": true}));
    }
    let view = match decision {
        Some(body) => admin(files, "POST", "/post-offices", &body)?,
        None => admin(files, "GET", "/post-offices", &Json::Null)?,
    };
    let day = |v: &Json| {
        v.as_u64()
            .filter(|t| *t > 0)
            .map_or_else(|| "never".to_owned(), radiopost_postoffice::lookups::day)
    };
    println!("Known:");
    for k in view["known"].as_array().into_iter().flatten() {
        let error = k["error"]
            .as_str()
            .map_or_else(String::new, |e| format!("  last try failed: {e}"));
        if k["source"] == "fingerprint" {
            let dns = match k["dns"].as_str() {
                Some("agrees") => "confirmed by DNS",
                Some("differs") => "STOPPED: DNS gives other keys",
                Some("none") => "not in DNS",
                _ => "DNS not reached",
            };
            println!(
                "  {}  by fingerprint {}  {} key(s) heard on the air  {dns}{error}",
                k["domain"].as_str().unwrap_or(""),
                k["fingerprints"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Json::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                k["keys_held"].as_u64().unwrap_or(0),
            );
            continue;
        }
        println!(
            "  {}  {}  fetched {}{error}",
            k["domain"].as_str().unwrap_or(""),
            k["api"].as_str().unwrap_or("(nothing fetched yet)"),
            day(&k["found"])
        );
    }
    println!("Seen (met, not known):");
    for s in view["seen"].as_array().into_iter().flatten() {
        let how: Vec<&str> = s["how"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .collect();
        println!(
            "  {}  run by {}  met {} ({})",
            s["domain"].as_str().unwrap_or(""),
            s["operator"].as_str().unwrap_or("?"),
            day(&s["last"]),
            how.join(", ")
        );
    }
    let blocked: Vec<&str> = view["blocked"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .collect();
    println!(
        "Blocked: {}",
        if blocked.is_empty() {
            "none".to_owned()
        } else {
            blocked.join(", ")
        }
    );
    Ok(())
}

/// `know --fingerprint`: another post office known by the fingerprints of its keys (RP-1 §7.6).
fn know_fingerprint(files: &Files, a: &Args, domain: &str) -> Result<(), String> {
    let typed: Vec<String> = a
        .need("--fingerprint")?
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    let fingerprints: Vec<String> = typed
        .iter()
        .filter_map(|t| known::fingerprint_of(t))
        .collect();
    if fingerprints.is_empty() || fingerprints.len() != typed.len() {
        return Err(
            "--fingerprint takes 16 hex digits a key, as the station card prints them".into(),
        );
    }
    let body = json!({"fingerprint": {"domain": domain, "fingerprints": fingerprints}});
    match admin(files, "POST", "/post-offices", &body) {
        Ok(_) => {}
        Err(e) if e.starts_with("the post office is not running") => {
            let mut settings = files.settings()?;
            settings
                .known
                .retain(|k| k.get("domain").and_then(Json::as_str) != Some(domain));
            settings
                .known
                .push(json!({"domain": domain, "source": "fingerprint",
                "fingerprints": fingerprints, "keys": []}));
            settings.blocked.retain(|b| b != domain);
            files.write(
                "config.json",
                &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
            )?;
        }
        Err(e) => return Err(e),
    }
    println!(
        "{domain} known by fingerprint {}. Its keys are kept when its station sends them on the \
         air and they match.",
        fingerprints.join(", ")
    );
    Ok(())
}

/// `know --public`: another post office known by a key typed here, before it is in DNS.
fn know_typed(files: &Files, a: &Args, domain: &str) -> Result<(), String> {
    let mut settings = files.settings()?;
    let public = key_bytes(&a.need("--public")?).ok_or("--public is not a 32-byte key")?;
    let key = json!({
        "kid": radiopost::cbor::hex(&radiopost::crypto::kid(&public)),
        "public": base64url::encode(&public),
        "not_before": a.one("--not-before").and_then(|t| t.parse::<u64>().ok()).unwrap_or(0),
        "not_after": a.one("--not-after").and_then(|t| t.parse::<u64>().ok()).unwrap_or(u64::MAX),
    });
    let entry = json!({"domain": domain, "api": a.one("--api").unwrap_or_default(), "keys": [key]});
    settings
        .known
        .retain(|k| k.get("domain").and_then(Json::as_str) != Some(domain));
    settings.known.push(entry);
    settings.blocked.retain(|b| b != domain);
    files.write(
        "config.json",
        &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
    )?;
    println!("{domain} known. Restart the post office for it to take effect.");
    Ok(())
}

/// `applications`: list them, or open or close them.
fn applications(files: &Files, a: &Args) -> Result<(), String> {
    if a.has("--open") || a.has("--close") {
        let take = if a.has("--open") { "open" } else { "closed" };
        admin(
            files,
            "POST",
            "/applications",
            &json!({"applications": take}),
        )?;
        println!("applications {take}");
        return Ok(());
    }
    let list = admin(files, "GET", "/applications", &Json::Null)?;
    let entries = list["applications"].as_array().cloned().unwrap_or_default();
    if entries.is_empty() {
        println!("no applications");
    }
    for e in entries {
        let s = |k: &str| e[k].as_str().unwrap_or("").to_owned();
        println!(
            "{}  {:<9} {} {} ({}), {}",
            s("application"),
            s("status"),
            s("address"),
            s("operator"),
            s("name"),
            s("contact")
        );
        if let Some(code) = e["code"].as_str() {
            println!("    postcard code {code}");
        }
    }
    Ok(())
}

/// `lookup CALL [--name NAME]`: the evidence the operator's desk shows (D35).
fn lookup(files: &Files, a: &Args) -> Result<(), String> {
    let call = a
        .words
        .iter()
        .skip_while(|w| w.as_str() != "lookup")
        .nth(1)
        .filter(|w| !w.starts_with("--"))
        .cloned()
        .ok_or("which callsign?")?;
    let name = a.one("--name").unwrap_or_default();
    let enc = |s: &str| s.replace('%', "%25").replace(' ', "+").replace('&', "%26");
    let e = admin(
        files,
        "GET",
        &format!("/lookup?call={}&name={}", enc(&call), enc(&name)),
        &Json::Null,
    )?;
    println!("{}", e["verdict"].as_str().unwrap_or(""));
    for line in e["lines"].as_array().into_iter().flatten() {
        println!("  {}", line.as_str().unwrap_or(""));
    }
    for flag in e["flags"].as_array().into_iter().flatten() {
        println!("  ! {}", flag.as_str().unwrap_or(""));
    }
    Ok(())
}

/// `health`, `jobs`, `backup`, `restore`, `mail-backup`: the server's own care.
fn care(dir: &std::path::Path, files: &Files, a: &Args, command: &str) -> Result<(), String> {
    match command {
        "health" => {
            let h = admin(files, "POST", "/health", &Json::Null)?;
            for l in h["lines"].as_array().into_iter().flatten() {
                let mark = match l["verdict"].as_str() {
                    Some("ok") => "ok  ",
                    Some("fail") => "FAIL",
                    Some("warn") => "warn",
                    _ => "note",
                };
                println!("{mark}  {}", l["text"].as_str().unwrap_or(""));
            }
            Ok(())
        }
        "jobs" => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            if a.has("--install") {
                println!("{}", radiopost_postoffice::jobs::install(dir, &exe)?);
                return Ok(());
            }
            let table = radiopost_postoffice::jobs::table_here(dir, &exe);
            for line in radiopost_postoffice::jobs::run_pending(dir, &table, serve::now) {
                eprintln!("radiopost-po jobs: {line}");
            }
            Ok(())
        }
        "backup" => {
            let zip = radiopost_postoffice::backups::archive(dir, true)?;
            let data = match passphrase(a)? {
                Some(p) => radiopost_postoffice::backups::seal(&zip, &p)?,
                None => zip,
            };
            let to = a.need("--to")?;
            std::fs::write(&to, data).map_err(|e| format!("{to}: {e}"))?;
            println!("written {to}");
            Ok(())
        }
        "restore" => {
            let from = a
                .words
                .iter()
                .skip_while(|w| w.as_str() != "restore")
                .nth(1)
                .filter(|w| !w.starts_with("--"))
                .cloned()
                .ok_or("which backup?")?;
            let file = std::fs::read(&from).map_err(|e| format!("{from}: {e}"))?;
            let zip = radiopost_postoffice::backups::open(&file, passphrase(a)?.as_deref())?;
            let written = radiopost_postoffice::backups::restore(&zip, dir, a.has("--force"))?;
            println!("restored {}", written.join(", "));
            if !a.has("--without-mail") {
                let server = radiopost_postoffice::backups::MailServer::stalwart();
                let restored = radiopost_postoffice::backups::restore_mail(
                    &zip,
                    &server,
                    serve::now(),
                )
                .map_err(|e| {
                    format!(
                        "{e}\nthe post office's files are back; for the mailboxes, run restore \
                         again as root with --force, or give --without-mail"
                    )
                })?;
                match restored {
                    Some(said) => println!("{said}"),
                    None => println!("the backup holds no mailboxes: the mail server is untouched"),
                }
            }
            println!("start the post office again");
            Ok(())
        }
        "mail-backup" => {
            let (path, bytes) = radiopost_postoffice::backups::mail_backup(
                dir,
                &radiopost_postoffice::backups::MailServer::stalwart(),
                &radiopost_postoffice::lookups::day(serve::now()),
            )?;
            println!("mailboxes backed up: {} ({bytes} bytes)", path.display());
            Ok(())
        }
        _ => Err(format!("unknown command {command}")),
    }
}

/// `install`: the guide's set-up done step by step (`radiopost_postoffice::install`).
fn install(a: &Args) -> Result<(), String> {
    use radiopost_postoffice::install::{self, Options, Secrets, System};
    let options = Options {
        domain: a.need("--domain")?,
        operator: a.need("--operator")?.to_uppercase(),
        contact: a.need("--contact")?,
        dir: PathBuf::from(
            a.one("--dir")
                .unwrap_or_else(|| "/var/lib/radiopost".into()),
        ),
        exe: PathBuf::from("/usr/local/bin/radiopost-po"),
        from: std::env::current_exe().map_err(|e| e.to_string())?,
    }
    .checked()?;
    let dry_run = a.has("--dry-run");
    // the secrets made once, and kept for a second run
    let kept = std::path::Path::new("/root/radiopost-install.json");
    let made: Json = std::fs::read_to_string(kept)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| {
            let fresh = |n: usize| {
                let mut b = vec![0u8; n];
                getrandom::fill(&mut b).expect("the system's random numbers");
                radiopost::cbor::hex(&b)
            };
            json!({"hook_token": fresh(24), "smtp_password": fresh(24)})
        });
    if !dry_run {
        std::fs::write(kept, made.to_string())
            .map_err(|e| format!("{}: {e} (run it as root)", kept.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(kept, std::fs::Permissions::from_mode(0o600));
        }
    }
    let secrets = Secrets {
        hook_token: made["hook_token"].as_str().unwrap_or_default().to_owned(),
        smtp_password: made["smtp_password"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    };
    let steps = install::plan(&options, &secrets, &System);
    let yes = a.has("--yes");
    let wait = || {
        if yes {
            return true;
        }
        print!("\n    Done? Type y and Enter to go on (anything else stops here): ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).is_ok() && line.trim().eq_ignore_ascii_case("y")
    };
    install::execute(&steps, dry_run, &mut std::io::stdout(), wait)?;
    if !dry_run {
        println!(
            "\nThe post office is set up. Its secrets are in {}. Enroll your own client with \
             a code: {} --dir {} code --address you@{} --operator {}",
            kept.display(),
            options.exe.display(),
            options.dir.display(),
            options.domain,
            options.operator
        );
    }
    Ok(())
}

/// The passphrase in `--passphrase-file`, its first line, when given.
fn passphrase(a: &Args) -> Result<Option<String>, String> {
    a.one("--passphrase-file")
        .map(|f| {
            std::fs::read_to_string(&f)
                .map(|t| t.lines().next().unwrap_or("").to_owned())
                .map_err(|e| format!("{f}: {e}"))
        })
        .transpose()
}

/// `mailboxes`: how approved accounts' mailboxes are made, set and checked.
fn mailboxes(files: &Files, a: &Args) -> Result<(), String> {
    let set = if let Some(url) = a.one("--stalwart") {
        Some(json!({"kind": "stalwart", "url": url, "api_key": a.one("--key").unwrap_or_default()}))
    } else if let Some(cmd) = a.one("--command") {
        Some(json!({"kind": "command", "command": cmd}))
    } else if a.has("--off") {
        Some(json!({"kind": ""}))
    } else {
        None
    };
    if let Some(m) = set {
        admin(files, "PUT", "/settings", &json!({"mailboxes": m}))?;
    }
    let s = admin(files, "GET", "/settings", &Json::Null)?;
    let kind = s["mailboxes"]["kind"].as_str().unwrap_or("");
    println!(
        "mailboxes: {}",
        if kind.is_empty() { "by hand" } else { kind }
    );
    if a.has("--check") {
        let c = admin(files, "POST", "/mailboxes/check", &Json::Null)?;
        println!("{}", c["said"].as_str().unwrap_or(""));
    }
    Ok(())
}

/// `licences`: the FCC copy's state; turned on or off, fetched, or built from a file.
fn licences(dir: &std::path::Path, files: &Files, a: &Args) -> Result<(), String> {
    if let Some(zip) = a.one("--from") {
        let out = dir.join("licences");
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        let n = radiopost_postoffice::licences::build_from_zip(
            std::path::Path::new(&zip),
            &out.join("fcc.tsv"),
        )?;
        println!("{n} callsigns in {}", out.join("fcc.tsv").display());
        return Ok(());
    }
    if a.has("--on") || a.has("--off") {
        admin(files, "PUT", "/settings", &json!({"fcc": a.has("--on")}))?;
    }
    if a.has("--fetch") {
        admin(files, "POST", "/licences", &Json::Null)?;
        println!("fetching the FCC's file: `radiopost-po licences` says when it is done");
    }
    let s = admin(files, "GET", "/settings", &Json::Null)?;
    let f = &s["fcc"];
    println!(
        "FCC copy {}: {} callsigns{}{}",
        if f["on"].as_bool() == Some(true) {
            "on"
        } else {
            "off"
        },
        f["count"],
        if f["fetching"].as_bool() == Some(true) {
            ", fetching now"
        } else {
            ""
        },
        f["last"]
            .as_str()
            .map(|l| format!(", last fetch: {l}"))
            .unwrap_or_default()
    );
    Ok(())
}

/// `approve`, `decline`, `postcard`: an application decided (RP-5 §7.3).
fn decide(files: &Files, a: &Args, command: &str) -> Result<(), String> {
    let id = a
        .words
        .iter()
        .skip_while(|w| w.as_str() != command)
        .nth(1)
        .filter(|w| !w.starts_with("--"))
        .cloned()
        .ok_or("which application? Its ID, `ap_…`")?;
    let mut body = json!({"application": id, "decision": command});
    if command == "approve" {
        body["decision"] = json!("approve");
        if a.has("--role") {
            body["flags"] = json!(["send", "receive", "role"]);
        }
    }
    if command == "decline" {
        body["text"] = json!(a.need("--text")?);
    }
    let entry = admin(files, "POST", "/decide", &body)?;
    match command {
        "postcard" => println!(
            "postcard code {} for {} ({}): good for 30 days",
            entry["code"].as_str().unwrap_or(""),
            entry["address"].as_str().unwrap_or(""),
            entry["operator"].as_str().unwrap_or("")
        ),
        _ => println!(
            "{} {}",
            entry["address"].as_str().unwrap_or(""),
            entry["status"].as_str().unwrap_or("")
        ),
    }
    Ok(())
}

/// `serve`: the API, the operator's port, the door and email out, until the process ends.
fn serve_all(dir: &std::path::Path, files: &Files) -> Result<(), String> {
    let settings = files.settings()?;
    let running = Arc::new(Running::load(dir, serve::system_draw())?);
    eprintln!("radiopost-po: RadioPost {}", env!("CARGO_PKG_VERSION"));
    watch_updates(&running);
    let (api, ops) = serve::serve(running.clone(), &settings.listen, &settings.admin)?;
    eprintln!(
        "radiopost-po: {} on http://{api} (for {}), operator's port {ops}",
        settings.domains.join(", "),
        settings.base_url
    );
    if let Some(hooks) = &settings.hooks {
        let at = serve::serve_hooks(running.clone(), hooks)?;
        eprintln!("radiopost-po: the door answers the mail server's MTA hooks on http://{at}");
    }
    match &settings.smtp {
        Some(url) => {
            serve::send_mail(running, url, |line| {
                eprintln!("radiopost-po: email out: {line}");
            })?;
            eprintln!("radiopost-po: email leaves through the mail server's submission port");
        }
        None => {
            eprintln!("radiopost-po: no `smtp` in config.json: email waits in `outgoing`");
        }
    }
    loop {
        std::thread::park();
    }
}

/// `held-copies`: the post office that keeps copies of this one's users' recent mail (RP-5
/// §6.12).
fn held_copies_command(files: &Files, a: &Args) -> Result<(), String> {
    let body = if let Some(d) = a.one("--holder") {
        json!({"holder": d})
    } else if a.has("--none") {
        json!({"holder": null})
    } else {
        Json::Null
    };
    let method = if body.is_null() { "GET" } else { "POST" };
    let h = admin(files, method, "/held-copies", &body)?;
    match h["holder"].as_str() {
        None => println!("no post office holds copies of this one's mail"),
        Some(d) => {
            println!("copies held at {d}");
            if h["holder_known"] != json!(true) {
                println!("  {d} is not a known post office yet: accept it (`know`)");
            }
            let list = |k: &str| {
                h[k].as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default()
            };
            println!("  opted in: {}", list("accounts"));
            println!("  held at the last request: {}", list("taken"));
            if !list("refused").is_empty() {
                println!("  refused, the holder full: {}", list("refused"));
            }
        }
    }
    Ok(())
}

/// `hold-for`: the post offices whose users' recent mail this one keeps (RP-5 §6.12).
fn hold_for_command(files: &Files, a: &Args) -> Result<(), String> {
    let body = if let Some(d) = a.one("--add") {
        let mb = a.one("--total-mb").map(|m| m.parse::<u64>()).transpose();
        let mb = mb.map_err(|e| format!("--total-mb: {e}"))?.unwrap_or(500);
        json!({"add": d, "total_mb": mb})
    } else if let Some(d) = a.one("--remove") {
        json!({"remove": d})
    } else if let Some(d) = a.one("--fetch") {
        json!({"fetch": d})
    } else {
        Json::Null
    };
    let method = if body.is_null() { "GET" } else { "POST" };
    let h = admin(files, method, "/holding", &body)?;
    if let Some(said) = h["said"].as_str() {
        println!("{said}");
    }
    for (home, e) in h["holding"].as_object().into_iter().flatten() {
        println!(
            "{home}: {} MB in all, {} accounts held, last answer {}{}",
            e["total_mb"],
            e["accounts"].as_array().map_or(0, Vec::len),
            e["answered_at"]
                .as_u64()
                .map_or("never".into(), |t| t.to_string()),
            e["error"]
                .as_str()
                .map_or(String::new(), |x| format!(" (error: {x})"))
        );
    }
    Ok(())
}

/// `dns`: the records its zone needs, one a line.
fn dns(dir: &std::path::Path, files: &Files) -> Result<(), String> {
    let running = Running::load(dir, serve::system_draw())?;
    let info = files.settings()?.info;
    for r in running.office().dns_records(&info, serve::now()) {
        println!("{r}");
    }
    Ok(())
}

fn run(a: &Args, command: &str) -> Result<(), String> {
    if command == "update" {
        return update();
    }
    if command == "install" {
        return install(a);
    }
    let dir = PathBuf::from(a.need("--dir")?);
    let files = Files::new(&dir);
    match command {
        "init" => init(&files, a),
        "serve" => serve_guarded(&dir, &files),
        "standby" => standby(&dir, &files, a),
        "take-over" => take_over(&dir, &files, a),
        "held-copies" => held_copies_command(&files, a),
        "hold-for" => hold_for_command(&files, a),
        "put-back-recent" => {
            put_back_recent(&dir, &files, 1);
            Ok(())
        }
        "dns" => dns(&dir, &files),
        "key" => key_command(&files, a),
        "know" => know(&files, a),
        "post-offices" => post_offices(&files, a),
        "code" => code(&files, a),
        "mailbox" | "password" => mailbox_command(&files, a, command),
        "name" => {
            let body = json!({"address": a.need("--address")?, "name": a.need("--name")?});
            admin(&files, "POST", "/name", &body)?;
            Ok(())
        }
        "deliver" => {
            let air = std::fs::read(a.need("--air")?).map_err(|e| e.to_string())?;
            let body = json!({"to": a.need("--to")?, "from": a.need("--from")?,
                "subject": a.one("--subject").unwrap_or_default(), "air": base64url::encode(&air),
                "third_party": !a.has("--licensed")});
            let answer = admin(&files, "POST", "/deliver", &body)?;
            println!("delivered as #{}", answer["serial"]);
            Ok(())
        }
        "revoke" => {
            let device = key_bytes(&a.need("--device")?).ok_or("--device is not a 32-byte key")?;
            let answer = admin(
                &files,
                "POST",
                "/revoke",
                &json!({"device": base64url::encode(&device)}),
            )?;
            println!("revoked serials {}", answer["revoked"]);
            Ok(())
        }
        "gateways" => {
            let answer = admin(&files, "GET", "/gateways", &Json::Null)?;
            print_gateways(&answer);
            Ok(())
        }
        "unregister" => {
            let callsign = a.need("--callsign")?.to_uppercase();
            let answer = admin(
                &files,
                "DELETE",
                &format!("/gateways/{callsign}"),
                &Json::Null,
            )?;
            println!(
                "{} is no longer registered here: off the gateway list, credentials {} revoked, \
                 the copies placed there dropped",
                answer["callsign"].as_str().unwrap_or(&callsign),
                answer["revoked"]
            );
            Ok(())
        }
        "applications" => applications(&files, a),
        "licences" => licences(&dir, &files, a),
        "qrz" => {
            let body = json!({"qrz_username": a.need("--username")?,
                              "qrz_password": a.one("--password").unwrap_or_default()});
            admin(&files, "PUT", "/settings", &body)?;
            println!("QRZ lookups set");
            Ok(())
        }
        "lookup" => lookup(&files, a),
        "mailboxes" => mailboxes(&files, a),
        "health" | "jobs" | "backup" | "restore" | "mail-backup" => care(&dir, &files, a, command),
        "approve" | "decline" | "postcard" => decide(&files, a, command),
        "route" | "routes" => routes(&files, a, command),
        "radio-link" | "radio-links" => radio_links(&files, a, command),
        "lists" | "list" => lists(&files, a, command),
        "trustees" => trustees(&files, a),
        "backup-mx" => backup_mx(&files, a),
        "backup-door" => backup_door(&dir, a),
        "outgoing" | "status" => outgoing_or_status(&files, a, command),
        "check" => check(&files, a),
        _ => Err(format!("unknown command {command}\n{USAGE}")),
    }
}

/// `outgoing` and `status`; `outgoing --hold|--retry|--drop ID` acts on one message (design 13
/// §2).
fn outgoing_or_status(files: &Files, a: &Args, command: &str) -> Result<(), String> {
    let act = ["hold", "retry", "drop"]
        .into_iter()
        .find_map(|act| a.one(&format!("--{act}")).map(|id| (act, id)));
    let answer = match act {
        Some((action, id)) if command == "outgoing" => admin(
            files,
            "POST",
            "/outgoing",
            &json!({"id": id, "action": action}),
        )?,
        _ => admin(files, "GET", &format!("/{command}"), &Json::Null)?,
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&answer).unwrap_or_default()
    );
    Ok(())
}

/// `key`: the post office's own keys, replaced or revoked by the running service (RP-1 §7.4, §8).
fn key_command(files: &Files, a: &Args) -> Result<(), String> {
    let answer = if a.has("--new") {
        admin(files, "POST", "/keys", &json!({"new": true}))?
    } else if let Some(kid) = a.one("--revoke") {
        admin(files, "POST", "/keys", &json!({"revoke": kid}))?
    } else {
        admin(files, "GET", "/keys", &Json::Null)?
    };
    for k in answer["keys"].as_array().into_iter().flatten() {
        let day = |field: &str| match k[field].as_u64() {
            Some(u64::MAX) => "no end".to_owned(),
            Some(t) => radiopost_postoffice::lookups::day(t),
            None => "?".to_owned(),
        };
        if k["signing"].as_bool() == Some(true) {
            println!(
                "key {}  signs now  valid {} to {}  fingerprint {}",
                k["kid"].as_str().unwrap_or("?"),
                day("not_before"),
                day("not_after"),
                k["fingerprint"].as_str().unwrap_or("?")
            );
        } else {
            println!(
                "key {}  former     listed until {}",
                k["kid"].as_str().unwrap_or("?"),
                day("not_after")
            );
        }
    }
    for kid in answer["revoked"].as_array().into_iter().flatten() {
        println!("key {}  revoked", kid.as_str().unwrap_or("?"));
    }
    println!("\nPublish these DNS records (replace every _radiopost TXT record with them):");
    for r in answer["dns"].as_array().into_iter().flatten() {
        println!("  {}", r.as_str().unwrap_or_default());
    }
    if a.has("--new") || a.one("--revoke").is_some() {
        println!(
            "\nThe keys have changed: make a backup now, and copy it to your computers \
             (radiopost-po backup)."
        );
    }
    Ok(())
}

/// `gateways`: each gateway registered here, who registered it and what it holds.
fn print_gateways(answer: &Json) {
    let gateways = answer["gateways"].as_array().cloned().unwrap_or_default();
    if gateways.is_empty() {
        println!("no gateway is registered here");
    }
    for g in gateways {
        let serials: Vec<String> = g["credentials"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                let revoked = if c["revoked"] == true { " revoked" } else { "" };
                format!("{}{revoked}", c["serial"])
            })
            .collect();
        println!(
            "{}  operator {}, registered from {}; {}; credentials {}; {} items placed, not yet \
             acknowledged",
            g["callsign"].as_str().unwrap_or(""),
            g["operator"].as_str().unwrap_or("?"),
            g["address"].as_str().unwrap_or("an account not known here"),
            g["record"]["place"].as_str().unwrap_or("no place given"),
            if serials.is_empty() {
                "none issued here".to_owned()
            } else {
                serials.join(", ")
            },
            g["placed"]
        );
    }
}

/// `route` and `routes`: the radio routes (RP-7 §6.1), set and listed on the operator's port.
fn routes(files: &Files, a: &Args, command: &str) -> Result<(), String> {
    let answer = if command == "route" {
        let users_at: Vec<String> = a
            .one("--users-at")
            .unwrap_or_default()
            .split(',')
            .map(|c| c.trim().to_owned())
            .filter(|c| !c.is_empty())
            .collect();
        let body = json!({"via": a.need("--via")?, "users_at": users_at});
        admin(files, "POST", "/routes", &body)?
    } else {
        admin(files, "GET", "/routes", &Json::Null)?
    };
    print_routes(&answer);
    Ok(())
}

/// `radio-link` and `radio-links`: the radio links to other post offices (RP-5 §7.10), set and
/// listed on the operator's port.
fn radio_links(files: &Files, a: &Args, command: &str) -> Result<(), String> {
    let answer = if command == "radio-links" {
        admin(files, "GET", "/radio-links", &Json::Null)?
    } else if let Some(domain) = a.one("--remove") {
        admin(files, "POST", "/radio-links", &json!({"remove": domain}))?
    } else {
        let n = |flag: &str| -> Result<u64, String> {
            a.need(flag)?
                .parse::<u64>()
                .map_err(|_| format!("{flag} is a whole number"))
        };
        let body = json!({"domain": a.need("--domain")?, "partner": a.need("--partner")?,
            "gateway": a.need("--gateway")?, "dial_hz": n("--dial")?, "every_s": n("--every")?,
            "at_s": n("--at")?, "length_s": n("--length")?});
        admin(files, "POST", "/radio-links", &body)?
    };
    let links = answer["radio_links"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if links.is_empty() {
        println!("no radio links");
    }
    for l in links {
        let w = &l["window"];
        println!(
            "{}: {} calls {} on {} Hz, open {} s from {} s into each {} s; {} recipients wait",
            l["domain"].as_str().unwrap_or(""),
            l["gateway"].as_str().unwrap_or(""),
            l["partner"].as_str().unwrap_or(""),
            w["dial_hz"],
            w["length_s"],
            w["at_s"],
            w["every_s"],
            l["waiting"]
        );
    }
    Ok(())
}

/// The lists (RP-5 §6.9, §7.8): shown, made with their first owners, or removed.
/// `trustees ADDR [--set ADDR,…]`: a role mailbox's trustees, said or named (RP-5 §7.10).
fn trustees(files: &Files, a: &Args) -> Result<(), String> {
    let address = a
        .words
        .iter()
        .skip_while(|w| w.as_str() != "trustees")
        .nth(1)
        .filter(|w| !w.starts_with("--"))
        .cloned()
        .ok_or("trustees ADDR [--set ADDR[,ADDR…]]")?;
    let Some(set) = a.one("--set") else {
        let answer = admin(files, "GET", "/trustees", &Json::Null)?;
        let role = radiopost::address::lowercase(&address);
        match answer["trustees"][&role].as_array() {
            Some(t) if !t.is_empty() => {
                let t: Vec<&str> = t.iter().filter_map(Json::as_str).collect();
                println!("{address}: kept by {}", t.join(", "));
            }
            _ => println!("{address}: no trustees"),
        }
        return Ok(());
    };
    let named: Vec<String> = set
        .split(',')
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    let body = json!({"address": address, "trustees": named});
    let kept = admin(files, "PUT", "/trustees", &body)?;
    let t: Vec<&str> = kept["trustees"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
        .collect();
    match t.as_slice() {
        [] => println!(
            "{}: no trustees",
            kept["address"].as_str().unwrap_or_default()
        ),
        t => println!(
            "{}: kept by {}",
            kept["address"].as_str().unwrap_or_default(),
            t.join(", ")
        ),
    }
    Ok(())
}

fn lists(files: &Files, a: &Args, command: &str) -> Result<(), String> {
    if command == "list" {
        if let Some(address) = a.one("--remove") {
            admin(files, "DELETE", &format!("/lists/{address}"), &Json::Null)?;
            println!("{address} is removed; the mail it delivered stays in the mailboxes");
            return Ok(());
        }
        let owners: Vec<String> = a
            .need("--owner")?
            .split(',')
            .map(|o| o.trim().to_owned())
            .filter(|o| !o.is_empty())
            .collect();
        let body = json!({"address": a.need("--make")?, "name": a.one("--name").unwrap_or_default(),
                          "owners": owners});
        let made = admin(files, "POST", "/lists", &body)?;
        println!(
            "{} is a list, kept by {}",
            made["address"].as_str().unwrap_or_default(),
            made["owners"]
        );
        if made["mailbox"].is_object() {
            say_mailbox(&made["mailbox"]);
        }
        return Ok(());
    }
    let answer = admin(files, "GET", "/lists", &Json::Null)?;
    let lists = answer["lists"].as_array().cloned().unwrap_or_default();
    if lists.is_empty() {
        println!("no lists");
    }
    let join = |v: &Json| -> String {
        let names: Vec<&str> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .collect();
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        }
    };
    for l in lists {
        println!(
            "{} ({})\n  owners:   {}\n  senders:  {}\n  members:  {}\n  gateways: {}",
            l["address"].as_str().unwrap_or_default(),
            l["name"].as_str().unwrap_or_default(),
            join(&l["owners"]),
            join(&l["senders"]),
            join(&l["members"]),
            join(&l["gateways"])
        );
    }
    Ok(())
}

/// The backup mail servers (W38), on the post office: add one (its token, shown once), remove
/// one, or list them.
fn backup_mx(files: &Files, a: &Args) -> Result<(), String> {
    let body = match (a.one("--add"), a.one("--remove")) {
        (Some(name), _) => json!({"add": name}),
        (None, Some(name)) => json!({"remove": name}),
        (None, None) => Json::Null,
    };
    let method = if body.is_null() { "GET" } else { "POST" };
    let answer = admin(files, method, "/backup-mx", &body)?;
    if let Some(token) = answer["token"].as_str() {
        println!(
            "the backup's token, shown once (give it to `radiopost-po backup-door \
             --token-file` on the backup):\n{token}"
        );
    }
    for b in answer["backup_mx"].as_array().into_iter().flatten() {
        println!("{}", b["name"].as_str().unwrap_or_default());
    }
    Ok(())
}

/// The backup mail server's door (W38): its settings from the flags, kept, or from the
/// directory, and then run.
fn backup_door(dir: &std::path::Path, a: &Args) -> Result<(), String> {
    let file = dir.join("backup-door.json");
    let settings = if let Some(primary) = a.one("--primary") {
        let token = std::fs::read_to_string(a.need("--token-file")?)
            .map_err(|e| format!("--token-file: {e}"))?
            .trim()
            .to_owned();
        let s = radiopost_postoffice::backup_mx::Settings {
            primary,
            token,
            listen: a.one("--listen").unwrap_or_else(|| "127.0.0.1:8472".into()),
            host: a.one("--host").unwrap_or_default(),
        };
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        s
    } else {
        let text = std::fs::read_to_string(&file).map_err(|_| {
            "no backup door set up here: --primary URL --token-file FILE".to_owned()
        })?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?
    };
    radiopost_postoffice::backup_mx::run(dir, &settings)
}

/// `serve`, unless the post office must not serve here: a standby that has not taken over, or a
/// main post office whose name DNS gives its standby ([`radiopost_postoffice::standby::guard`]).
fn serve_guarded(dir: &std::path::Path, files: &Files) -> Result<(), String> {
    if let Some(why) = radiopost_postoffice::standby::refuses_to_serve(dir) {
        refuse(&why);
    }
    let settings = files.settings()?;
    let resolver = settings
        .resolver
        .clone()
        .unwrap_or_else(|| radiopost_api::RESOLVER.into());
    if let Err(why) = radiopost_postoffice::standby::guard(dir, &settings.base_url, &resolver) {
        refuse(&why);
    }
    serve_all(dir, files)
}

/// Leaves the program with the status its unit does not restart on: a post office that must not
/// serve here (a standby, or one whose name DNS gives its standby) stays stopped.
fn refuse(why: &str) -> ! {
    eprintln!("radiopost-po: {why}");
    std::process::exit(i32::from(radiopost_postoffice::standby::REFUSED_EXIT));
}

/// The standby post office: on the standby, its key (`--key`), its setting up (`--primary`),
/// what it holds (`--status`) and, with no flags, its service; on the main one, the standbys
/// added, removed or listed.
fn standby(dir: &std::path::Path, files: &Files, a: &Args) -> Result<(), String> {
    use radiopost_postoffice::standby as sb;
    if a.has("--key") {
        let keys = sb::key(dir)?;
        let public = radiopost::cbor::hex(&keys.public());
        println!(
            "this standby's public key:\n{public}\n\non the main post office, register it:\n  \
             sudo -u radiopost radiopost-po --dir DIR standby --add NAME --public {public} \
             --address THIS-SERVER'S-ADDRESS[,ITS-IPV6-ADDRESS]"
        );
        return Ok(());
    }
    if let Some(primary) = a.one("--primary") {
        let token = std::fs::read_to_string(a.need("--token-file")?)
            .map_err(|e| format!("--token-file: {e}"))?
            .trim()
            .to_owned();
        sb::key(dir)?;
        let settings = sb::Settings { primary, token };
        sb::save_settings(dir, &settings)?;
        let said = sb::fetch_once(dir, &settings, serve::now())?;
        println!("{said}\nset up: the standby's service (`standby` with no flags) asks every hour");
        return Ok(());
    }
    if a.has("--status") {
        return standby_status(dir);
    }
    if let Some(name) = a.one("--choose") {
        return standby_choose(files, &name, a);
    }
    if let Some(job) = a.one("--job") {
        let name = a.need("--name")?;
        let answer = admin(
            files,
            "POST",
            "/standby",
            &json!({"standby": name, "job": job}),
        )?;
        println!(
            "{job} asked of {name}: it starts at the standby's next check-in, within 5 minutes"
        );
        print_standbys(&answer);
        return Ok(());
    }
    if a.has("--add") || a.has("--remove") {
        let body = match (a.one("--add"), a.one("--remove")) {
            (Some(name), _) => {
                let addresses: Vec<String> = a
                    .one("--address")
                    .unwrap_or_default()
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect();
                json!({"add": name, "public": a.need("--public")?, "addresses": addresses})
            }
            (None, Some(name)) => json!({"remove": name}),
            (None, None) => Json::Null,
        };
        let answer = admin(files, "POST", "/standby", &body)?;
        if let Some(token) = answer["token"].as_str() {
            println!(
                "the standby's token, shown once (give it to `radiopost-po standby --primary URL \
                 --token-file FILE` on the standby):\n{token}"
            );
        }
        print_standbys(&answer);
        return Ok(());
    }
    if sb::settings(dir).is_some() {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        match sb::run(dir, &exe, serve::now) {
            Ok(()) => return Ok(()),
            Err(why) => refuse(&why),
        }
    }
    let answer = admin(files, "GET", "/standby", &Json::Null)?;
    print_standbys(&answer);
    Ok(())
}

/// `standby --status`, on the standby: what it holds and when the main post office answered.
fn standby_status(dir: &std::path::Path) -> Result<(), String> {
    use radiopost_postoffice::standby as sb;
    let s = sb::status(dir);
    if sb::settings(dir).is_none() {
        return Err(format!("{} is no standby", dir.display()));
    }
    let now = serve::now();
    let ago = |k: &str| {
        s[k].as_u64().map_or_else(
            || "never".to_owned(),
            |t| format!("{} minutes ago", now.saturating_sub(t) / 60),
        )
    };
    println!(
        "last answer from the main post office: {}",
        ago("checked_at")
    );
    println!("the copy held came: {}", ago("copied_at"));
    println!(
        "the mailboxes' backup held: {}",
        s["mail"].as_str().unwrap_or("none")
    );
    if let Some(e) = s["error"].as_str() {
        println!("the last try failed: {e}");
    }
    for (account, r) in s["recent"].as_object().into_iter().flatten() {
        let oldest = r["oldest"].as_u64().map_or_else(
            || "none".to_owned(),
            |t| format!("the oldest {} hours old", now.saturating_sub(t) / 3600),
        );
        println!(
            "recent mail of {account}: {} messages, {} kB, {oldest}",
            r["messages"],
            r["bytes"].as_u64().unwrap_or(0) / 1000
        );
    }
    if let Some(e) = s["recent_error"].as_str() {
        println!("recent mail could not be read at the main post office: {e}");
    }
    if let Some(t) = sb::taken_over(dir) {
        println!("taken over: {} minutes ago", now.saturating_sub(t) / 60);
    }
    Ok(())
}

/// `standby --choose NAME`: the accounts whose recent mail a standby keeps (design 12).
fn standby_choose(files: &Files, name: &str, a: &Args) -> Result<(), String> {
    let number = |flag: &str| -> Result<Option<u64>, String> {
        a.one(flag)
            .map(|n| n.parse().map_err(|_| format!("{flag} takes a number")))
            .transpose()
    };
    let accounts: Vec<String> = a
        .one("--accounts")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let body = json!({"choose": name, "accounts": accounts,
                      "keep_days": number("--keep-days")?, "keep_mb": number("--keep-mb")?});
    print_standbys(&admin(files, "POST", "/standby", &body)?);
    Ok(())
}

fn print_standbys(answer: &Json) {
    let list = answer["standby"].as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        println!("no standby");
    }
    for k in list {
        println!("{}", k["health"].as_str().unwrap_or_default());
        let jobs = &k["jobs"];
        match jobs["version"].as_str() {
            Some(v) => println!("  runs RadioPost {v}, checked in at {}", jobs["seen_at"]),
            None => println!("  has not checked in for jobs (from 0.1.0-beta.84 on)"),
        }
        for j in jobs["jobs"].as_array().into_iter().flatten() {
            let state = if !j["asked"].is_null() {
                "asked, waiting for its next check-in".to_owned()
            } else if !j["sent"].is_null() {
                "taken by the standby, running".to_owned()
            } else if let Some(ok) = j["last"]["ok"].as_bool() {
                format!(
                    "last {} at {}",
                    if ok { "done" } else { "failed" },
                    j["last"]["finished"]
                )
            } else {
                continue;
            };
            println!("  {}: {state}", j["name"].as_str().unwrap_or_default());
        }
    }
}

/// Takes over as the post office: refused while the main one answers; the mailboxes put back
/// (as root), the standby's service stopped and the post office's started.
fn take_over(dir: &std::path::Path, files: &Files, a: &Args) -> Result<(), String> {
    use radiopost_postoffice::standby as sb;
    let mail = (!a.has("--without-mail")).then(radiopost_postoffice::backups::MailServer::stalwart);
    let start: Vec<Vec<String>> = if a.has("--no-start") {
        Vec::new()
    } else {
        [
            ["systemctl", "disable", "--now", "radiopost-standby"],
            ["systemctl", "enable", "--now", "radiopost-po"],
        ]
        .iter()
        .map(|c| c.iter().map(|w| (*w).to_owned()).collect())
        .collect()
    };
    let done = sb::take_over(dir, sb::main_answers, mail.as_ref(), &start, serve::now())?;
    for d in done {
        println!("{d}");
    }
    if mail.is_some() {
        put_back_recent(dir, files, 12);
    }
    println!(
        "now point the post office's name at this server in DNS (its A and AAAA records); \
         Caddy takes its certificate once they answer here"
    );
    Ok(())
}

/// Puts the recent mail the standby kept back into the mailboxes (design 12), trying `tries`
/// times five seconds apart while Stalwart starts. Says what was done, or how to try again.
fn put_back_recent(dir: &std::path::Path, files: &Files, tries: u32) {
    let settings = match files.settings() {
        Ok(s) => s.mailboxes,
        Err(e) => {
            println!("recent mail not put back: the copy's settings: {e}");
            return;
        }
    };
    for n in 1..=tries {
        match radiopost_postoffice::recent::put_back(dir, &settings) {
            Ok(said) => {
                println!("{said}");
                return;
            }
            Err(e) if n == tries => println!(
                "recent mail not put back yet: {e}; once Stalwart answers, run `radiopost-po \
                 put-back-recent` (a second run skips what is there)"
            ),
            Err(_) => std::thread::sleep(std::time::Duration::from_secs(5)),
        }
    }
}

/// Each radio route on a line of its own.
fn print_routes(answer: &Json) {
    let routes = answer["routes"].as_array().cloned().unwrap_or_default();
    if routes.is_empty() {
        println!("no routes");
    }
    for r in routes {
        let at: Vec<&str> = r["users_at"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .collect();
        println!(
            "{} holds the mail of {} while they are cut off",
            r["via"].as_str().unwrap_or(""),
            at.join(", ")
        );
    }
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let command = words
        .iter()
        .enumerate()
        .find(|(i, w)| !w.starts_with("--") && (*i == 0 || !words[i - 1].starts_with("--")))
        .map(|(_, w)| w.clone());
    let Some(command) = command else {
        println!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&Args { words }, &command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("radiopost-po: {e}");
            ExitCode::FAILURE
        }
    }
}
