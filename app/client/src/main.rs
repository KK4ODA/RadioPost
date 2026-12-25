// SPDX-License-Identifier: MIT OR Apache-2.0
//! `radiopost`: the RadioPost client on the command line. `radiopost help` says how to use it.

use std::fmt::Write as _;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use radiopost::credential::PostOfficeKey;
use radiopost::message::{Message, key};
use radiopost_client::compose::{self, Answer, Draft, File, media_type, utc};
use radiopost_client::session::{self, Fetch, Kind, Options, Packing};
use radiopost_client::store::{Error, Store, unhex};
use radiopost_client::{addresses, callsigns, online, templates};

const HELP: &str = "\
radiopost: the RadioPost client

usage: radiopost [--home DIR] [--as CALLSIGN] COMMAND ...

  key                      make this device's key (once) and print its public key
  init --credential FILE   keep the credential a post office issued for this device's key
  trust DOMAIN PUBLIC_HEX [NOT_BEFORE NOT_AFTER]
                           trust a post office key (RP-1 §7.3)
  whoami                   the account and callsign the credential is for
  callsigns [add | choose WHO | remove WHO | ssids [CALL ...]]
                           the callsigns this computer works, each with its own credential and
                           mail; add one (chosen, to enroll or apply for), choose the one commands
                           and the panel use, or remove one that holds no mail. WHO is a callsign,
                           an address or the number listed. `ssids KK4ODA-2 KK4ODA-7` has
                           listening answer P2P calls at those SSIDs too; `ssids` alone, at none
  enroll --address ADDR --operator CALL --code CODE [--post-office URL]
                           enroll this device with the code the post office's operator gave
  enroll --grant GRANT     enroll this device in the account of another of your devices, with
                           the grant it made (RP-5 §6.10)
  grant [--minutes N]      make a grant for a new device of this account, good for N minutes
                           (10 unless said, 60 at most); carry its text to the new device
  apply --address ADDR --operator CALL --name NAME --contact EMAIL [--post-office URL]
                           ask the post office for an account from this device (RP-5 §6.7)
  application              how the application stands; once approved, keep the credential
  apply-by-radio GATEWAY --address ADDR --operator CALL (--code CODE | --name NAME) [call options]
                           apply for an account by radio, through a gateway, with no Internet
                           (RP-3 §5.11): with the code the station's operator gave, the
                           credential comes back in the same call; without, the operator decides
  apply-by-radio --ask [call options]
                           call the gateway again and ask what became of the application
  accept-key FINGERPRINT   keep the credential that came by radio, once the post office key's
                           fingerprint matches the one on the station's card (RP-1 §7.6)
  accept-key --unchecked   keep it without the comparison: Setup shows the key as unchecked
                           (RP-5 §6.1), making its key if there is none, and keep the credential
  post-office URL          the post office's API, when DNS does not say (RP-1 §7.1)
  renew                    a new credential for this device, over the Internet (RP-5 §6.2)
  report                   send the station-to-station sessions waiting to the post office
                           (RP-5 §6.6)
  settings [--set JSON]    the account's settings at the post office (RP-5 §6.3)
  addresses [--add 'NAME <ADDR>']... [--remove ADDR]... [--import FILE]...
                           the address list: whom you have written to, offered as To and Cc are
                           typed in the panel; this computer's own, not the accept list. --import
                           reads a contact file (vCard .vcf, or a CSV export from Google,
                           Outlook or Thunderbird): its addresses, and its groups
  groups [--name NAME --members 'NAME <ADDR>, ADDR' [--was OLD] | --remove NAME]
                           groups of addresses, written to in one step (compose --group NAME);
                           --was renames or changes the group of that name
  backups [on [NAME] [--folder DIR] | off | fetch | open FILE [OUT]]
                           a post office operator's computer: on, it fetches each new backup of
                           the post office by itself while the app is open, sealed to a key
                           only this computer holds; fetch gets one now; open writes what a
                           fetched backup holds as the zip `radiopost-po restore` takes
  accept [--add ENTRY]... [--remove ENTRY]...
                           the accept list: addresses, or @domain (RP-5 §6.5)
  lists [--refresh]        the lists that name your account (RP-5 §6.9), as last fetched;
                           --refresh fetches them over the Internet. Write to one as to any
                           address; only its senders may
  lists who ADDRESS        who has picked up each of a list's messages of the last 30 days, for
                           its senders and owners, over the Internet
  lists set ADDRESS [--name NAME] [--add-member A]... [--remove-member A]... [--add-sender A]...
            [--remove-sender A]... [--add-owner A]... [--remove-owner A]...
            [--add-gateway CALL]... [--remove-gateway CALL]...
                           change a list you own, over the Internet
  roles                    the role mailboxes you keep as a trustee (RP-5 §6.13): their
                           volunteers' devices and unused codes, over the Internet
  roles code ADDRESS CALL  a code for a volunteer of the role mailbox, good for a week
  roles revoke ADDRESS CALL
                           remove a volunteer: every credential under CALL revoked
  compose --to ADDR [--to ADDR] [--group NAME] [--cc ADDR] [--subject TEXT] [--priority 0|1|2]
          [--attach FILE]... [--full-size] [--body FILE] [--form NAME --field N=VALUE...]
          [--reply ID | --reply-all ID | --forward ID]
                           write a message into the outbox; the text from stdin without --body.
                           A photo attached is made a JPEG 640 pixels on its long side, as a
                           post office makes one (RP-6 §2.4); --full-size sends it as it is.
                           --form sends a form (`forms` lists them) as its values alone, each
                           field by its number; a form's --body is a note added below it
                           --reply answers a message received, to its sender, in its thread, the
                           original not quoted; --reply-all copies its other recipients too;
                           --forward passes any message on with its text and files, your text
                           above it. --to, --cc and --subject replace what these fill in
  forms                    the forms this client holds, with their fields' numbers and types
  forms import FILE        keep a form's template from its JSON or CBOR file (RP-2 §8.3)
  forms export NAME FILE   write a form's template as JSON, to give to someone
  forms remove NAME        stop holding a form kept here (not a published one)
  forms fetch FINGERPRINT [--from ADDRESS]
                           fetch a form's template from your post office, then the sender's
  forms hand-in            hand the forms kept in to your post office (RP-5 §6.8)
  import FILE              put a message, in its canonical encoding (RP-2), in the outbox
  eml export DIR           write the Inbox, Sent and Outbox as .eml files (RP-6 §3.1), a folder each
  eml import FILE...       read .eml files in: your own to Sent, the rest to the inbox
  outbox | inbox | sent | trash
                           list a folder
  show ID                  show a message (ID: the start of its content ID)
  delete ID [--forever]    move a message to the trash, from whichever folder holds it; with
                           --forever, delete it for good. Here only: the post office, gateways
                           and other stations keep what they hold
  restore ID               put a message in the trash back in the folder it was deleted from
  empty-trash              delete every message in the trash for good
  attachments [ID [NAME]...]
                           ask on the next call to a gateway for a received message's attachments
                           held at the post office, all or those named (RP-3 §5.6); without ID,
                           what will be asked for
  reports                  the station-to-station sessions waiting to be reported (RP-5 §6.6)
  conformance --adapter HOST:PORT | conformance off
                           conformance mode: reach only the conformance tester's test adapter
  call CALLSIGN [--station] [--fetch all|none|BYTES] [SESSION OPTIONS]
                           call a gateway, or with --station P2P: another client's station (RP-3 §10)
  gateways [--refresh]     the gateways your post office lists (RP-5 §4.4), nearest first when
                           your grid is set; --refresh fetches the list over the Internet
  grid [SQUARE | --clear]  your Maidenhead grid square (EM73 or EM73tt), to rank gateways
  waiting                  what waited at your post office at the last call to a gateway
  fetch SERIAL... [--not]  fetch these waiting messages on the next call to a gateway, whatever
                           --fetch says; --not stops asking for them
  listen [SESSION OPTIONS] answer one P2P call, station to station (RP-3 §10), then stop
  panel [--port N] [--ui DIR]
                           serve the client's panel on this computer (port 8620) and say where
  token ws://HOST:PORT/v1  keep the token the Aether there, on another computer, asks for
                           ([control] token in its settings), read from standard input so that
                           it is in no command line; an empty line removes the one kept
  update                   replace radiopost, and the other RadioPost programs beside it, with the
                           newest release's, their signature checked with the project's key
                           (the desktop application updates itself from its own window)

session options:
  --adapter HOST:PORT      the modem's RPMI adapter (default 127.0.0.1:8600)
  --bandwidth HZ           ask the modem for this bandwidth; a gateway call on a --dial its
                           record lists asks for that channel's bandwidth by itself
  --dial MHZ               call on this channel: a modem with a dial (RP-4 §4.1) is tuned
                           there first and back after; with another, tune the radio yourself
  --call-s S               keep the call trying at least S seconds: a gateway that scans its
                           channels publishes how long (`scan_s` in its record, RP-5 §4.4)
  --plain                  send messages uncompressed
  --clock UNIX --nonce HEX --session-id HEX --challenge HEX
                           fix the clock and the random draws, to replay a session exactly

The home is --home, else $RADIOPOST_HOME, else .radiopost in the user's home directory. A
command works on the callsign chosen (`callsigns choose`), or on the one --as names. The address
list and the log are the computer's, for every callsign.
";

/// The arguments after the command: flags with values, and the rest in order.
struct Args {
    flags: Vec<(String, String)>,
    switches: Vec<String>,
    rest: Vec<String>,
}

const SWITCHES: &[&str] = &[
    "--station",
    "--full-size",
    "--plain",
    "--refresh",
    "--clear",
    "--not",
    "--forever",
];

impl Args {
    fn parse(args: &[String]) -> Result<Args, Error> {
        let mut out = Args {
            flags: Vec::new(),
            switches: Vec::new(),
            rest: Vec::new(),
        };
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            if SWITCHES.contains(&a.as_str()) {
                out.switches.push(a.clone());
            } else if a.starts_with("--") {
                let v = args
                    .get(i + 1)
                    .ok_or_else(|| format!("{a} needs a value"))?;
                out.flags.push((a.clone(), v.clone()));
                i += 1;
            } else {
                out.rest.push(a.clone());
            }
            i += 1;
        }
        Ok(out)
    }

    fn all(&self, name: &str) -> Vec<String> {
        self.flags
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .collect()
    }

    fn one(&self, name: &str) -> Option<String> {
        self.all(name).pop()
    }

    fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }
}

fn fixed<const N: usize>(args: &Args, name: &str) -> Result<Option<[u8; N]>, Error> {
    args.one(name)
        .map(|h| {
            unhex(&h)
                .and_then(|b| b.try_into().ok())
                .ok_or_else(|| format!("{name} is {N} bytes in hex"))
        })
        .transpose()
}

/// A dial typed in MHz (`7.101`, `3.5915`), in hertz: read as digits, so `7.1015` is 7 101 500
/// exactly.
fn dial_of(text: &str) -> Result<u64, Error> {
    let bad = || format!("--dial is a frequency in MHz, such as 7.101, not {text}");
    let (whole, fraction) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    if whole.is_empty()
        || fraction.len() > 6
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(bad());
    }
    let mhz: u64 = whole.parse().map_err(|_| bad())?;
    let hz: u64 = format!("{fraction:0<6}").parse().map_err(|_| bad())?;
    let dial = mhz
        .checked_mul(1_000_000)
        .and_then(|m| m.checked_add(hz))
        .filter(|&d| d > 0)
        .ok_or_else(bad)?;
    Ok(dial)
}

fn options(args: &Args) -> Result<Options, Error> {
    let mut o = Options::new(
        &args
            .one("--adapter")
            .unwrap_or_else(|| format!("127.0.0.1:{}", rpmi::DEFAULT_PORT)),
    );
    o.bandwidth = args
        .one("--bandwidth")
        .map(|b| b.parse().map_err(|_| "--bandwidth is a number of Hz"))
        .transpose()?;
    o.dial_hz = args.one("--dial").map(|d| dial_of(&d)).transpose()?;
    o.call_s = args
        .one("--call-s")
        .map(|s| s.parse().map_err(|_| "--call-s is a number of seconds"))
        .transpose()?;
    o.clock = args
        .one("--clock")
        .map(|c| c.parse().map_err(|_| "--clock is Unix seconds"))
        .transpose()?;
    o.nonce = fixed(args, "--nonce")?;
    o.session_id = fixed(args, "--session-id")?;
    o.challenge = fixed(args, "--challenge")?;
    if args.has("--plain") {
        o.packing = Packing::None;
    }
    o.fetch = match args.one("--fetch").as_deref() {
        None | Some("all") => Fetch::All,
        Some("none") => Fetch::Nothing,
        Some(n) => Fetch::UpTo(n.parse().map_err(|_| "--fetch is all, none or a size")?),
    };
    Ok(o)
}

/// The addresses in each `--to` or `--cc` given, as the panel reads its fields: commas,
/// semicolons or spaces between them, and `Name <address>` as well as a bare address.
fn typed_addresses(given: &[String]) -> Result<Vec<(Option<String>, String)>, Error> {
    let mut found: Vec<(Option<String>, String)> = Vec::new();
    for text in given {
        for (name, a) in radiopost_client::compose::parse_named(text)? {
            if !found.iter().any(|(_, x)| *x == a) {
                found.push((name, a));
            }
        }
    }
    Ok(found)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A gateway from the post office's list, on one line: callsign, place, distance, channels,
/// hours.
fn gateway_line(g: &serde_json::Value) -> String {
    let channels: Vec<String> = g["channels"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            format!(
                "{:.4} MHz {} Hz",
                c["dial_hz"].as_f64().unwrap_or(0.0) / 1e6,
                c["bandwidth_hz"]
            )
        })
        .collect();
    let mut place = [g["place"].as_str(), g["grid"].as_str()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
    if let Some(km) = g["km"].as_f64() {
        let _ = write!(place, ", {km} km");
    }
    format!(
        "{:<10} {place}\n           {}; {}; listed by {}",
        g["callsign"].as_str().unwrap_or("?"),
        channels.join(", "),
        g["hours"].as_str().unwrap_or("hours not said"),
        g["post_office"].as_str().unwrap_or("its post office")
    )
}

fn line_of(store: &Store, id: &radiopost::ContentId) -> String {
    match store.message(id) {
        Ok(m) => {
            let text = |k| {
                m.map()
                    .get(k)
                    .and_then(radiopost::cbor::Value::as_text)
                    .unwrap_or("")
                    .to_owned()
            };
            let date = m
                .map()
                .get(key::DATE)
                .and_then(radiopost::cbor::Value::as_u64)
                .unwrap_or(0);
            format!(
                "{}  {}  {}  {}",
                &id.text()[..6],
                utc(date),
                text(key::FROM),
                text(key::SUBJECT)
            )
        }
        Err(e) => format!("{}  ({e})", &id.text()[..6]),
    }
}

fn show(m: &Message, templates: &[radiopost::forms::Template]) -> String {
    use radiopost::cbor::Value;
    let map = m.map();
    let list = |k| {
        map.get(k)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_text)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    let mut out = format!("From: {}\nTo: {}\n", m.from().unwrap_or(""), list(key::TO));
    if map.get(key::CC).is_some() {
        let _ = writeln!(out, "Cc: {}", list(key::CC));
    }
    let date = map.get(key::DATE).and_then(Value::as_u64).unwrap_or(0);
    let _ = writeln!(out, "Date: {}", utc(date));
    match map.get(key::PRIORITY).and_then(Value::as_u64) {
        Some(1) => out.push_str("Priority: priority\n"),
        Some(2) => out.push_str("Priority: EMERGENCY\n"),
        _ => {}
    }
    let _ = writeln!(
        out,
        "Subject: {}\nID: {}",
        map.get(key::SUBJECT).and_then(Value::as_text).unwrap_or(""),
        m.content_id().text()
    );
    for f in map
        .get(key::FILES)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let _ = writeln!(
            out,
            "Attached: {} ({}, {} bytes)",
            f.get(1).and_then(Value::as_text).unwrap_or("?"),
            f.get(2).and_then(Value::as_text).unwrap_or("?"),
            f.get(3).and_then(Value::as_bytes).map_or(0, <[u8]>::len)
        );
    }
    let too_large = Store::too_large(m);
    for (name, kind, size, r) in Store::held(m) {
        let radio = if too_large.contains(&r) {
            ", too large to send by radio: read it by email"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "Held at the post office: {name} ({kind}, {size} bytes){radio}"
        );
    }
    out.push('\n');
    // a form shows as its text, made from the template this client holds (RP-2 §8.4)
    out.push_str(&compose::text_of(m, templates));
    out
}

/// `roles [code|revoke ADDRESS CALL]`: a trustee's role mailboxes and volunteers (RP-5 §6.13).
fn roles_command(store: &Store, args: &Args) -> Result<(), Error> {
    let target = || -> Result<(&String, &String), Error> {
        match (args.rest.get(1), args.rest.get(2)) {
            (Some(role), Some(call)) => Ok((role, call)),
            _ => Err("roles code|revoke ADDRESS CALL".into()),
        }
    };
    match args.rest.first().map(String::as_str) {
        Some("code") => {
            let (role, call) = target()?;
            let code = online::role_code(store, role, call)?;
            println!(
                "{} for {} as {}, good until {}",
                code["code"].as_str().unwrap_or(""),
                code["address"].as_str().unwrap_or(""),
                code["operator"].as_str().unwrap_or(""),
                utc(code["expires"].as_u64().unwrap_or(0))
            );
        }
        Some("revoke") => {
            let (role, call) = target()?;
            let revoked = online::role_revoke(store, role, call)?;
            if revoked.is_empty() {
                println!("no credential under that callsign; its unused codes are gone");
            }
            for s in revoked {
                println!("credential {s} revoked");
            }
        }
        Some(other) => return Err(format!("no roles command {other}")),
        None => {
            let roles = online::roles(store)?;
            if roles.is_empty() {
                println!("you are no role mailbox's trustee");
            }
            for r in roles {
                println!(
                    "{}  {}",
                    r["address"].as_str().unwrap_or(""),
                    r["name"].as_str().unwrap_or("")
                );
                for c in r["credentials"].as_array().into_iter().flatten() {
                    let revoked = if c["revoked"] == true {
                        ", revoked"
                    } else {
                        ""
                    };
                    println!(
                        "  {:<12} credential {}, until {}{revoked}",
                        c["operator"].as_str().unwrap_or(""),
                        c["serial"],
                        utc(c["expires"].as_u64().unwrap_or(0))
                    );
                }
                for c in r["codes"].as_array().into_iter().flatten() {
                    println!(
                        "  {:<12} code not yet used, until {}",
                        c["operator"].as_str().unwrap_or(""),
                        utc(c["expires"].as_u64().unwrap_or(0))
                    );
                }
            }
        }
    }
    Ok(())
}

/// `forms import|export|remove|fetch|hand-in`: the templates kept here (RP-2 §8.3).
/// RP-5 §6.9: the lists that name this account, who has a list's mail, or an owner's change.
fn lists_command(store: &mut Store, args: &Args) -> Result<(), Error> {
    match args.rest.first().map(String::as_str) {
        Some("who") => lists_who(store, args),
        Some("set") => lists_set(store, args),
        Some(other) => Err(format!("no lists command {other}")),
        None => lists_show(store, args),
    }
}

/// `lists who ADDRESS`: who has each of the list's messages of the last 30 days.
fn lists_who(store: &Store, args: &Args) -> Result<(), Error> {
    let address = args.rest.get(1).ok_or("lists who ADDRESS")?;
    let messages = online::list_messages(store, address)?;
    if messages.is_empty() {
        println!("no messages to {address} in the last 30 days");
    }
    for m in messages {
        let members = m["members"].as_array().cloned().unwrap_or_default();
        let picked = members.iter().filter(|x| x["state"] == "picked").count();
        println!(
            "{}  {}  from {}: picked up by {picked} of {}",
            utc(m["taken"].as_u64().unwrap_or(0)),
            m["subject"].as_str().unwrap_or(""),
            m["from"].as_str().unwrap_or(""),
            members.len()
        );
        for x in members {
            let state = match x["state"].as_str() {
                Some("picked") => {
                    format!("picked up {}", utc(x["at"].as_u64().unwrap_or(0)))
                }
                Some("waiting") => "waiting".to_owned(),
                _ => "sent on: not known".to_owned(),
            };
            println!("  {:<40} {state}", x["address"].as_str().unwrap_or(""));
        }
    }
    Ok(())
}

/// `lists set ADDRESS …`: an owner's change, the list read first and sent back whole.
fn lists_set(store: &mut Store, args: &Args) -> Result<(), Error> {
    let address = radiopost::address::lowercase(args.rest.get(1).ok_or("lists set ADDRESS")?);
    let lists = online::lists(store)?;
    let mut list = lists
        .into_iter()
        .find(|l| l["address"] == address.as_str())
        .ok_or_else(|| format!("{address} is not one of your lists"))?;
    if list.get("owners").is_none() {
        return Err(format!("only {address}'s owners may change it"));
    }
    if let Some(name) = args.one("--name") {
        list["name"] = name.into();
    }
    for (set, add, remove) in [
        ("members", "--add-member", "--remove-member"),
        ("senders", "--add-sender", "--remove-sender"),
        ("owners", "--add-owner", "--remove-owner"),
        ("gateways", "--add-gateway", "--remove-gateway"),
    ] {
        let mut now: Vec<String> = list[set]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        now.extend(args.all(add));
        let gone: Vec<String> = args.all(remove).iter().map(|r| r.to_lowercase()).collect();
        now.retain(|x| !gone.contains(&x.to_lowercase()));
        list[set] = now.into();
    }
    let changed = online::change_list(store, &address, &list)?;
    println!(
        "{address} changed: {} member{}, {} sender{}",
        changed["members"].as_array().map_or(0, Vec::len),
        if changed["members"].as_array().map_or(0, Vec::len) == 1 {
            ""
        } else {
            "s"
        },
        changed["senders"].as_array().map_or(0, Vec::len),
        if changed["senders"].as_array().map_or(0, Vec::len) == 1 {
            ""
        } else {
            "s"
        },
    );
    Ok(())
}

/// `lists [--refresh]`: the lists kept, or fetched again.
fn lists_show(store: &mut Store, args: &Args) -> Result<(), Error> {
    let lists = if args.has("--refresh") {
        online::lists(store)?
    } else {
        store.lists()
    };
    if lists.is_empty() {
        println!(
            "no lists name this account{}",
            if args.has("--refresh") {
                ""
            } else {
                " (--refresh asks the post office)"
            }
        );
    }
    for l in lists {
        let roles: Vec<&str> = l["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str())
            .collect();
        let count = l["members"]
            .as_array()
            .map(|m| format!(", {} members", m.len()))
            .unwrap_or_default();
        println!(
            "{} ({}): you are {}{count}",
            l["address"].as_str().unwrap_or(""),
            l["name"].as_str().unwrap_or(""),
            roles.join(", ")
        );
    }
    Ok(())
}

fn forms_command(store: &Store, args: &Args) -> Result<(), Error> {
    let home = store.home();
    let named = |which: &str| -> Result<radiopost::forms::Template, Error> {
        let wanted = which.to_lowercase();
        templates::held(home)
            .into_iter()
            .find(|t| {
                templates::fingerprint(t) == wanted || t.name.to_lowercase().starts_with(&wanted)
            })
            .ok_or_else(|| format!("no form {which}: `radiopost forms` lists them"))
    };
    let arg = |i: usize, what: &str| -> Result<String, Error> {
        args.rest
            .get(i)
            .cloned()
            .ok_or_else(|| format!("forms {}: {what}", args.rest[0]))
    };
    match args.rest[0].as_str() {
        "import" => {
            let path = arg(1, "the file")?;
            let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
            let t = templates::import(home, &data)?;
            println!("kept {} ({})", t.name, templates::fingerprint(&t));
        }
        "export" => {
            let t = named(&arg(1, "NAME FILE")?)?;
            let path = arg(2, "NAME FILE")?;
            std::fs::write(&path, templates::exported(&t)).map_err(|e| format!("{path}: {e}"))?;
            println!("wrote {} to {path}", t.name);
        }
        "remove" => {
            let t = named(&arg(1, "the form")?)?;
            let gone = templates::remove(home, &templates::fingerprint(&t))?;
            println!("no longer holding {}", gone.name);
        }
        "fetch" => {
            let fingerprint = arg(1, "the fingerprint")?.to_lowercase();
            let t = templates::fetch(store, &fingerprint, args.one("--from").as_deref())?;
            println!("kept {} ({fingerprint})", t.name);
        }
        "hand-in" => {
            let done = templates::hand_in(store)?;
            println!("handed in {} form(s)", done.len());
        }
        other => {
            return Err(format!(
                "forms {other}: import, export, remove, fetch or hand-in"
            ));
        }
    }
    Ok(())
}

/// `delete` and `restore`: a message moved to the trash from every folder that holds it, deleted
/// for good with `--forever`, or put back from the trash.
fn trash_command(store: &mut Store, command: &str, args: &Args) -> Result<(), Error> {
    use radiopost_client::store::Folder;
    let prefix = args.rest.first().ok_or(format!("{command} ID"))?;
    let id = store.find(prefix)?;
    let in_trash = |store: &Store| -> Vec<Folder> {
        store
            .trash
            .iter()
            .filter(|t| t.was.id() == id)
            .map(|t| t.was.folder())
            .collect()
    };
    if command == "restore" {
        let from = in_trash(store);
        if from.is_empty() {
            return Err("that message is not in the trash".into());
        }
        for folder in from {
            store.restore(&id, folder)?;
            println!("back in the {}", folder.name());
        }
        return Ok(());
    }
    let holding: Vec<Folder> = [Folder::Inbox, Folder::Outbox, Folder::Sent]
        .into_iter()
        .filter(|f| match f {
            Folder::Inbox => store.inbox.iter().any(|a| a.id == id),
            Folder::Outbox => store.outbox.iter().any(|w| w.id == id),
            Folder::Sent => store.sent.contains(&id),
        })
        .collect();
    let forever = args.has("--forever");
    if holding.is_empty() && !forever {
        return Err("that message is in no folder: `radiopost trash` lists the trash".into());
    }
    for folder in &holding {
        store.delete(*folder, &id, now())?;
        if !forever {
            println!("moved from the {} to the trash", folder.name());
        }
    }
    if forever {
        let from = in_trash(store);
        if from.is_empty() {
            return Err("that message is in no folder and not in the trash".into());
        }
        for folder in from {
            store.purge(&id, folder)?;
        }
        println!("deleted for good");
    }
    Ok(())
}

/// `--reply`, `--reply-all` or `--forward` ID: how a message is answered, what that starts with
/// (W1), and the start of the original's content ID.
fn answering(
    store: &Store,
    me: &str,
    args: &Args,
) -> Result<Option<(Answer, compose::Started, String)>, Error> {
    let given: Vec<(Answer, String)> = [
        ("--reply", Answer::Reply),
        ("--reply-all", Answer::ReplyAll),
        ("--forward", Answer::Forward),
    ]
    .into_iter()
    .filter_map(|(flag, how)| args.one(flag).map(|id| (how, id)))
    .collect();
    let (how, prefix) = match given.as_slice() {
        [] => return Ok(None),
        [one] => one.clone(),
        _ => return Err("one of --reply, --reply-all and --forward, not more".into()),
    };
    let id = store.find(&prefix)?;
    if how != Answer::Forward && !store.was_received(&id) {
        return Err(format!(
            "{} was not received here: only a message received is replied to, and --forward \
             passes any message on",
            &id.text()[..6]
        ));
    }
    let original = store.message(&id)?;
    Ok(Some((
        how,
        compose::answer(
            &original,
            me,
            how,
            &templates::held(store.home()),
            &store.list_addresses(),
        ),
        id.text()[..6].to_owned(),
    )))
}

/// `backups`: a post office operator's computer fetching its backups (wishlist W38).
fn backups_command(base: &std::path::Path, args: &Args) -> Result<(), Error> {
    use radiopost_client::backups;
    let token = std::sync::Arc::default();
    let store = || Store::open(base);
    let said = match args.rest.first().map(String::as_str) {
        None => backups::status(base),
        Some("on") => {
            let name = args
                .rest
                .get(1)
                .cloned()
                .unwrap_or_else(backups::computer_name);
            let into = args.one("--folder").map(std::path::PathBuf::from);
            backups::turn_on(&store()?, &token, base, &name, into.as_deref())?
        }
        Some("off") => backups::turn_off(&store()?, &token, base)?,
        Some("fetch") => {
            match backups::fetch_if_new(&store()?, &token, base, now())? {
                Some(line) => println!("{line}"),
                None => println!("nothing new to fetch, or backups are off"),
            }
            return Ok(());
        }
        Some("open") => {
            let file = args.rest.get(1).ok_or("backups open FILE [OUT]")?;
            let zip = backups::open(
                base,
                &std::fs::read(file).map_err(|e| format!("{file}: {e}"))?,
            )?;
            let out = args
                .rest
                .get(2)
                .cloned()
                .unwrap_or_else(|| format!("{}.zip", file.trim_end_matches(".rpbackup")));
            std::fs::write(&out, zip).map_err(|e| format!("{out}: {e}"))?;
            println!(
                "{out}: the post office's key, settings, state and held attachments, and its \
                 mailboxes if it carried them; copy it to the server, `radiopost-po restore \
                 {out}`, and delete it after"
            );
            return Ok(());
        }
        Some(other) => return Err(format!("backups {other}? on, off, fetch or open")),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&said).unwrap_or_default()
    );
    Ok(())
}

#[allow(clippy::too_many_lines, reason = "one arm a command")]
fn run(words: &[String]) -> Result<(), Error> {
    let mut words = words;
    let (mut home_flag, mut as_flag) = (None, None);
    loop {
        match words {
            [flag, dir, rest @ ..] if flag == "--home" => {
                home_flag = Some(dir.clone());
                words = rest;
            }
            [flag, who, rest @ ..] if flag == "--as" => {
                as_flag = Some(who.clone());
                words = rest;
            }
            _ => break,
        }
    }
    let Some((command, rest)) = words.split_first() else {
        print!("{HELP}");
        return Ok(());
    };
    let args = Args::parse(rest)?;
    if command == "update" {
        if radiopost_client::portable::is_portable() {
            return Err(radiopost_client::portable::NO_UPDATES.into());
        }
        // the programs beside this one, not the home: it opens none
        let exe = std::env::current_exe().map_err(|e| format!("where is this program: {e}"))?;
        let at = exe.parent().ok_or("this program is in no directory")?;
        let said = radiopost_update::install_tools(
            &radiopost_update::channel(),
            env!("CARGO_PKG_VERSION"),
            at,
            radiopost_update::public_key(),
        )?;
        println!("{said}");
        return Ok(());
    }
    // the first callsign's home, which holds the others and what is the computer's
    let base = radiopost_client::store::home(home_flag.as_deref());
    // what the program says, and any panic, in a file of the home's: a window's log is gone
    // once it closes (2026-11-12)
    radiopost::logfile::keep_in(&base.join(radiopost_client::LOG_FILE));
    // the token an Aether on another computer asks for, kept with the computer's own files
    radiopost_aether::tokens::keep_in(&base);
    let mut store = Store::open(&match &as_flag {
        Some(who) => callsigns::find(&base, who)?.home,
        None => callsigns::chosen(&base),
    })?;
    radiopost::logfile::record_panics();
    match command.as_str() {
        "help" | "--help" | "-h" => print!("{HELP}"),
        "key" => {
            let key = if let Ok(k) = store.device() {
                k
            } else {
                let mut seed = [0u8; 32];
                getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
                let k = ed25519_dalek::SigningKey::from_bytes(&seed);
                store.set_device(&k)?;
                k
            };
            let public = radiopost::cbor::hex(&key.verifying_key().to_bytes());
            println!("{public}");
        }
        "init" => {
            if let Some(path) = args.one("--device-key") {
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
                let seed: [u8; 32] = unhex(&text)
                    .and_then(|b| b.try_into().ok())
                    .ok_or_else(|| format!("{path} is not a 32-byte seed in hex"))?;
                store.set_device(&ed25519_dalek::SigningKey::from_bytes(&seed))?;
            }
            let path = args
                .one("--credential")
                .ok_or("init needs --credential FILE")?;
            let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
            let bytes = std::str::from_utf8(&bytes)
                .ok()
                .and_then(unhex)
                .unwrap_or(bytes);
            store.device()?;
            let body = store.set_credential(&bytes)?;
            println!(
                "{} ({}), credential {} until {}",
                body.address,
                body.operator,
                body.serial,
                utc(body.expires)
            );
        }
        "trust" => {
            let [domain, public, ..] = args.rest.as_slice() else {
                return Err("trust DOMAIN PUBLIC_HEX [NOT_BEFORE NOT_AFTER]".into());
            };
            let public: [u8; 32] = unhex(public)
                .and_then(|b| b.try_into().ok())
                .ok_or("a post office key is 32 bytes in hex")?;
            let bound = |i: usize, default: u64| {
                args.rest.get(i).map_or(Ok(default), |s| {
                    s.parse().map_err(|_| "a time is Unix seconds")
                })
            };
            store.add_trust_as(
                domain,
                &PostOfficeKey {
                    public,
                    not_before: bound(2, 0)?,
                    not_after: bound(3, u64::MAX)?,
                },
                "pinned",
            )?;
        }
        "callsigns" => {
            match args
                .rest
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
            {
                [] => {}
                ["add"] => {
                    callsigns::add(&base)?;
                }
                ["choose", who] => callsigns::choose(&base, callsigns::find(&base, who)?.id)?,
                ["remove", who] => callsigns::remove(&base, callsigns::find(&base, who)?.id)?,
                ["ssids", rest @ ..] => {
                    let own = own_callsigns(&base);
                    let calls = radiopost_client::ssids::parse(&rest.join(" "), &own)?;
                    radiopost_client::ssids::save(&base, &calls)?;
                }
                _ => {
                    return Err(
                        "callsigns [add | choose WHO | remove WHO | ssids [CALL ...]]".into(),
                    );
                }
            }
            for c in callsigns::list(&base) {
                let until =
                    c.me.as_ref()
                        .map(|me| format!(", credential until {}", utc(me.expires)))
                        .unwrap_or_default();
                let mark = if c.chosen { "*" } else { " " };
                println!("{mark} {}  {}{until}", c.id, c.label());
            }
            let ssids = radiopost_client::ssids::load(&base);
            if !ssids.is_empty() {
                println!("  also answers P2P calls at {}", ssids.join(", "));
            }
        }
        "whoami" => {
            let me = store.me()?;
            println!(
                "{} ({}), credential {} until {}",
                me.address,
                me.operator,
                me.serial,
                utc(me.expires)
            );
        }
        "compose" => {
            let me = store.me()?;
            let answering = answering(&store, &me.address, &args)?;
            let form = args
                .one("--form")
                .map(|which| {
                    let held = templates::held(store.home());
                    compose::form_from_args(&which, &args.all("--field"), &held)
                })
                .transpose()?;
            let body = if let Some(path) = args.one("--body") {
                std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?
            } else if form.is_some() {
                String::new()
            } else {
                let mut text = String::new();
                std::io::stdin()
                    .read_to_string(&mut text)
                    .map_err(|e| e.to_string())?;
                text
            };
            let mut files = Vec::new();
            for path in args.all("--attach") {
                let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
                let name = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_owned();
                let file = File {
                    media_type: media_type(&name).into(),
                    name,
                    data,
                };
                // a photo made small as the post office makes one (wishlist W3, RP-6 §2.4)
                let file = if args.has("--full-size") {
                    file
                } else {
                    let was = file.name.clone();
                    match radiopost_client::photos::shrink(file) {
                        (f, radiopost_client::photos::Outcome::Shrunk { before }) => {
                            println!(
                                "{was}: made small, {} kB as {} (was {} kB)",
                                f.data.len().div_ceil(1000),
                                f.name,
                                before.div_ceil(1000)
                            );
                            f
                        }
                        (f, radiopost_client::photos::Outcome::Unread(why)) => {
                            println!("{was}: sent as it is ({why})");
                            f
                        }
                        (f, _) => f,
                    }
                };
                files.push(file);
            }
            // what --to, --cc and --subject give replaces what a reply or forward fills in
            let start = answering
                .as_ref()
                .map(|(_, s, _)| s.clone())
                .unwrap_or_default();
            let given = |flag: &str, started: Vec<String>| {
                let typed = args.all(flag);
                if typed.is_empty() {
                    Ok(started.into_iter().map(|a| (None, a)).collect())
                } else {
                    typed_addresses(&typed)
                }
            };
            let mut to = given("--to", start.to)?;
            // a group (wishlist W2): its members in To
            for g in args.all("--group") {
                for m in addresses::members(&base, &g)? {
                    if !to.iter().any(|(_, a)| *a == m.1) {
                        to.push(m);
                    }
                }
            }
            let cc = given("--cc", start.cc)?;
            let plain = |n: &[(Option<String>, String)]| -> Vec<String> {
                n.iter().map(|(_, a)| a.clone()).collect()
            };
            let forward = matches!(answering, Some((Answer::Forward, ..)));
            let draft = Draft {
                from: me.address,
                to: plain(&to),
                cc: plain(&cc),
                date: now(),
                subject: args.one("--subject").unwrap_or(start.subject),
                // a forward's text goes above the message forwarded
                body: if forward {
                    compose::with_note(&body, &start.body)
                } else {
                    body
                },
                files: [start.files, files].concat(),
                priority: args
                    .one("--priority")
                    .map_or(Ok(0), |p| p.parse().map_err(|_| "--priority is 0, 1 or 2"))?,
                reply_to: start.reply_to,
                form,
            };
            let id = store.queue(&draft.message()?)?;
            addresses::remember(&base, &[to, cc].concat(), now())?;
            let original = answering.map(|(.., short)| short).unwrap_or_default();
            for h in &start.held {
                eprintln!(
                    "not included: {} ({} bytes), held at the post office; `radiopost \
                     attachments {original} {}` asks for it on the next call to a gateway, and \
                     the message it comes in can be forwarded",
                    h.name, h.size, h.name
                );
            }
            println!("{}", id.text());
        }
        "import" => {
            let path = args.rest.first().ok_or("import FILE")?;
            let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            let m = Message::from_canonical(&bytes).map_err(|e| {
                format!("{path} is not a message in its canonical encoding: {}", e.0)
            })?;
            println!("{}", store.queue(&m)?.text());
        }
        #[cfg(feature = "eml")]
        "eml" => {
            // wishlist W5: mail as .eml files (RP-6 §3.1)
            let templates = radiopost_client::templates::held(store.home());
            match args.rest.first().map(String::as_str) {
                Some("export") => {
                    let dir = args.rest.get(1).ok_or("eml export DIR")?;
                    let dir = std::path::Path::new(dir);
                    let n = radiopost_client::eml::export_all(&store, &templates, dir)?;
                    println!(
                        "{n} message{} written to {}",
                        if n == 1 { "" } else { "s" },
                        dir.display()
                    );
                }
                Some("import") if args.rest.len() > 1 => {
                    let me = store.me()?.address;
                    let paths = &args.rest[1..];
                    let raws = paths
                        .iter()
                        .map(|path| std::fs::read(path).map_err(|e| format!("{path}: {e}")))
                        .collect::<Result<Vec<_>, _>>()?;
                    let outcomes = radiopost_client::eml::import_all(&mut store, &raws, &me, now());
                    for (path, outcome) in paths.iter().zip(outcomes) {
                        let said = match outcome {
                            Ok(radiopost_client::eml::Imported::Inbox(id)) => {
                                format!("{} in the inbox", id.text())
                            }
                            Ok(radiopost_client::eml::Imported::Sent(id)) => {
                                format!("{} in Sent", id.text())
                            }
                            Ok(radiopost_client::eml::Imported::AlreadyHere(id)) => {
                                format!("{} already here", id.text())
                            }
                            Err(e) => format!("not read: {e}"),
                        };
                        println!("{path}: {said}");
                    }
                }
                _ => return Err("eml export DIR | eml import FILE...".into()),
            }
        }
        "outbox" => {
            let at = now();
            for w in &store.outbox {
                // RP-7 §3.6: queued at a cut-off gateway, or in doubt after 30 days
                match store.queued_for(&w.id) {
                    Some(q) => println!(
                        "{}  {} at {} since {}",
                        line_of(&store, &w.id),
                        store.state_of(&w.id, at),
                        q.gateway,
                        q.at
                    ),
                    None => println!("{}", line_of(&store, &w.id)),
                }
            }
        }
        "sent" => {
            for id in &store.sent {
                println!("{}", line_of(&store, id));
            }
        }
        "inbox" => {
            for a in &store.inbox {
                println!("{}  via {}", line_of(&store, &a.id), a.station);
            }
        }
        "trash" => {
            for t in &store.trash {
                println!(
                    "{}  from the {}",
                    line_of(&store, &t.was.id()),
                    t.was.folder().name()
                );
            }
        }
        "delete" | "restore" => trash_command(&mut store, command, &args)?,
        "empty-trash" => {
            let n = store.empty_trash()?;
            println!(
                "{n} message{} deleted for good",
                if n == 1 { "" } else { "s" }
            );
        }
        "conformance" => {
            if args.rest.first().map(String::as_str) == Some("off") {
                store.set_conformance(None)?;
            } else {
                let at = args
                    .one("--adapter")
                    .ok_or("conformance --adapter HOST:PORT, or conformance off")?;
                store.set_conformance(Some(&at))?;
            }
        }
        "enroll" if args.one("--grant").is_some() => {
            let grant = args.one("--grant").unwrap_or_default();
            println!("{}", online::enroll_granted(&mut store, &grant)?);
        }
        "grant" => {
            let minutes = match args.one("--minutes") {
                Some(m) => m.parse().map_err(|_| "--minutes is a number")?,
                None => online::GRANT_MINUTES,
            };
            let grant = online::grant(&store, minutes)?;
            println!("{}", grant.text());
            eprintln!(
                "Good for {minutes} minutes, for one device. On the new device: radiopost enroll \
                 --grant <the text above>. Never send it by radio."
            );
        }
        "enroll" => {
            let said = online::enroll(
                &mut store,
                args.one("--post-office").as_deref(),
                &args.one("--address").ok_or("enroll needs --address")?,
                &args.one("--operator").ok_or("enroll needs --operator")?,
                &args.one("--code").ok_or("enroll needs --code")?,
            )?;
            println!("{said}");
        }
        "apply" => {
            let said = online::apply(
                &mut store,
                args.one("--post-office").as_deref(),
                &args.one("--address").ok_or("apply needs --address")?,
                &args.one("--operator").ok_or("apply needs --operator")?,
                &args
                    .one("--name")
                    .ok_or("apply needs --name, as on your licence")?,
                &args
                    .one("--contact")
                    .ok_or("apply needs --contact, an email address")?,
            )?;
            println!("{said}");
        }
        "apply-by-radio" => {
            let opts = options(&args)?;
            let mut say = |s: &str| println!("{s}");
            let said = if args.has("--ask") {
                radiopost_client::by_radio::ask_after(&mut store, &opts, &mut say)?
            } else {
                let gateway = args.rest.first().ok_or("apply-by-radio GATEWAY")?.clone();
                let app = radiopost_client::by_radio::Application {
                    address: args
                        .one("--address")
                        .ok_or("apply-by-radio needs --address")?,
                    operator: args
                        .one("--operator")
                        .ok_or("apply-by-radio needs --operator")?,
                    name: args.one("--name"),
                    code: args.one("--code"),
                };
                radiopost_client::by_radio::apply(&mut store, &gateway, &app, &opts, &mut say)?
            };
            println!("{said}");
        }
        "accept-key" => {
            let typed = if args.has("--unchecked") {
                None
            } else {
                Some(args.rest.join(" "))
                    .filter(|t| !t.trim().is_empty())
                    .ok_or("accept-key FINGERPRINT, as the station's card gives it")
                    .map(Some)?
            };
            let said = radiopost_client::by_radio::accept(&mut store, typed.as_deref())?;
            println!("{said}");
        }
        "application" => {
            let app = online::check_application(&mut store)?;
            println!("{}", app["said"].as_str().unwrap_or(""));
        }
        "post-office" => {
            let url = args.rest.first().ok_or("post-office URL")?;
            store.post_office = Some(url.trim_end_matches('/').to_owned());
            store.save()?;
        }
        "renew" => println!("{}", online::renew(&store)?),
        "report" => {
            let said = online::send_reports(&mut store)?;
            if said.is_empty() {
                println!("nothing to report");
            }
            for line in said {
                println!("{line}");
            }
        }
        "settings" => {
            let change = args
                .one("--set")
                .map(|t| serde_json::from_str::<serde_json::Value>(&t))
                .transpose()
                .map_err(|e| format!("--set: {e}"))?;
            let now = online::settings(&store, change.as_ref())?;
            println!("{}", serde_json::to_string_pretty(&now).unwrap_or_default());
        }
        "addresses" => {
            for file in args.all("--import") {
                let text = std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?;
                let done = addresses::import(&base, &String::from_utf8_lossy(&text))?;
                println!(
                    "{file}: {} added, {} named, {} groups",
                    done.added, done.named, done.groups
                );
                for skipped in &done.skipped {
                    println!("  not an email address, left out: {skipped}");
                }
            }
            for typed in args.all("--add") {
                addresses::add(&base, &typed)?;
            }
            for address in args.all("--remove") {
                addresses::remove(&base, &address)?;
            }
            for e in addresses::list(&base) {
                let used = if e.uses == 0 {
                    "added by hand".to_owned()
                } else {
                    format!(
                        "written to {} time{}, last {}",
                        e.uses,
                        if e.uses == 1 { "" } else { "s" },
                        utc(e.used)
                    )
                };
                println!("{:<40} {used}", e.written());
            }
        }
        "groups" => {
            if let Some(name) = args.one("--remove") {
                addresses::remove_group(&base, &name)?;
            } else if let Some(name) = args.one("--name") {
                let members = args.all("--members").join(", ");
                addresses::save_group(&base, args.one("--was").as_deref(), &name, &members)?;
            }
            for g in addresses::groups(&base) {
                println!("{} ({}): {}", g.name, g.members.len(), g.members.join(", "));
            }
        }
        "backups" => backups_command(&base, &args)?,
        "lists" => lists_command(&mut store, &args)?,
        "roles" => roles_command(&store, &args)?,
        "accept" => {
            for entry in online::accept_list(&store, &args.all("--add"), &args.all("--remove"))? {
                println!("{entry}");
            }
        }
        "reports" => {
            for r in &store.reports {
                println!(
                    "{}  {} with {} sent, {} received",
                    utc(r["started"].as_u64().unwrap_or(0)),
                    r["role"].as_str().unwrap_or("?"),
                    r["sent"].as_array().map_or(0, Vec::len),
                    r["received"].as_array().map_or(0, Vec::len)
                );
            }
        }
        "forms" if !args.rest.is_empty() => forms_command(&store, &args)?,
        "forms" => {
            for t in templates::held(store.home()) {
                let kept = if templates::published(&t.fingerprint()) {
                    ""
                } else {
                    ", kept here"
                };
                println!(
                    "{} ({}{kept})",
                    t.name,
                    radiopost::cbor::hex(&t.fingerprint())
                );
                for f in &t.fields {
                    let how = match f.bound {
                        Some(b) => format!("the message's {}", b.name()),
                        None if f.required => format!("{}, required", f.kind.name()),
                        None => f.kind.name().to_owned(),
                    };
                    println!("  {:>3}  {} ({how})", f.n, f.label);
                }
            }
        }
        "show" => {
            let prefix = args.rest.first().ok_or("show ID")?;
            let id = store.find(prefix)?;
            let held = templates::held(store.home());
            println!("{}", show(&store.message(&id)?, &held));
        }
        "attachments" => {
            if let Some((prefix, names)) = args.rest.split_first() {
                let id = store.find(prefix)?;
                let asked = store.ask_for_held(&id, names)?;
                println!("asked on the next call to a gateway: {}", asked.join(", "));
            } else {
                for line in store.files_asked_for() {
                    println!("{line}");
                }
            }
        }
        "call" => {
            let remote = args
                .rest
                .first()
                .ok_or("call CALLSIGN")?
                .to_ascii_uppercase();
            let kind = if args.has("--station") {
                Kind::Station
            } else {
                Kind::Gateway
            };
            let report = session::call(&mut store, &remote, kind, &options(&args)?, &mut |s| {
                println!("{s}");
            })?;
            if let Some(why) = report.failed {
                return Err(why);
            }
        }
        "gateways" => {
            if args.has("--refresh") {
                let n = online::gateways(&mut store)?;
                println!("{n} gateways listed");
            }
            let Some(list) = &store.gateway_list else {
                return Err("no gateway list kept yet: `radiopost gateways --refresh`".into());
            };
            let others = list["lists"].as_object().map_or(0, serde_json::Map::len);
            println!(
                "{}'s post office and {others} it knows, fetched {}",
                list["domain"].as_str().unwrap_or("?"),
                utc(list["fetched"].as_u64().unwrap_or(0))
            );
            for (d, why) in list["errors"].as_object().into_iter().flatten() {
                println!("  not taken now: {d}: {}", why.as_str().unwrap_or(""));
            }
            // by distance from the places saved (no GPS here), else from the grid square
            let here =
                radiopost_client::selection::position::saved(&callsigns::base_of(store.home()));
            if let Some(h) = &here {
                println!("distances from {}", h.grid);
            }
            for g in store.gateways_ranked_from(here.map(|h| (h.lat, h.lon))) {
                println!("{}", gateway_line(&g));
            }
        }
        "grid" => {
            if args.has("--clear") {
                store.set_grid(None)?;
            } else if let Some(g) = args.rest.first() {
                store.set_grid(Some(g))?;
            }
            println!("{}", store.grid.as_deref().unwrap_or("no grid square set"));
        }
        "waiting" => {
            let Some(w) = &store.waiting else {
                return Err("no call to a gateway yet".into());
            };
            println!(
                "at the call to {}, {}:",
                w["via"].as_str().unwrap_or("?"),
                utc(w["at"].as_u64().unwrap_or(0))
            );
            for e in store.waiting_entries() {
                println!(
                    "#{:<5} {:>7} bytes  {}  {}{}{}",
                    e["serial"],
                    e["size"],
                    e["from"].as_str().unwrap_or(""),
                    e["subject"].as_str().unwrap_or(""),
                    if e["held"] == true {
                        "  (attachments held)"
                    } else {
                        ""
                    },
                    if e["fetch"] == true {
                        "  [fetch on the next call]"
                    } else {
                        ""
                    },
                );
            }
        }
        "fetch" => {
            if args.rest.is_empty() {
                return Err("fetch SERIAL... [--not]".into());
            }
            for serial in &args.rest {
                let n = serial
                    .trim_start_matches('#')
                    .parse()
                    .map_err(|_| format!("{serial} is not a serial"))?;
                store.fetch_on_next_call(n, !args.has("--not"))?;
            }
        }
        "panel" => {
            // the panel shows the callsign chosen: --as chooses it
            if let Some(who) = &as_flag {
                callsigns::choose(&base, callsigns::find(&base, who)?.id)?;
            }
            let port = args.one("--port").unwrap_or_else(|| "8620".into());
            let panel =
                radiopost_client::panel::Panel::new(&base, args.one("--ui").map(PathBuf::from));
            panel.updates().watch();
            let at = panel.start(&format!("127.0.0.1:{port}"))?;
            println!("the panel is at http://{at}/");
            loop {
                std::thread::park();
            }
        }
        "token" => {
            // from standard input, not the command line, which other users of the computer can
            // read while it runs and the shell keeps
            let at = args.rest.first().ok_or("token ws://HOST:PORT/v1")?;
            let mut token = String::new();
            std::io::stdin()
                .read_line(&mut token)
                .map_err(|e| format!("the token from standard input: {e}"))?;
            radiopost_aether::tokens::Tokens::in_dir(&base).set(at, &token)?;
            if token.trim().is_empty() {
                println!("no token is kept for {at}");
            } else {
                println!("the token for {at} is kept, and goes with the next connection");
            }
        }
        "listen" => {
            // calls to every callsign of this client are answered (W46)
            let mut opts = options(&args)?;
            opts.also = callsigns::list(&base).into_iter().map(|c| c.home).collect();
            opts.answer_at = radiopost_client::ssids::load(&base);
            let report = session::answer(&mut store, &opts, &mut |s| {
                println!("{s}");
            })?;
            if let Some(why) = report.failed {
                return Err(why);
            }
        }
        other => return Err(format!("no command {other}: `radiopost help` lists them")),
    }
    Ok(())
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match run(&argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("radiopost: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The callsigns this computer's credentials name (wishlist W46): what its SSIDs must belong to.
fn own_callsigns(base: &std::path::Path) -> Vec<String> {
    callsigns::list(base)
        .into_iter()
        .filter_map(|c| c.me.map(|me| me.operator))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::dial_of;

    #[test]
    fn a_dial_is_read_in_megahertz_as_digits() {
        assert_eq!(dial_of("7.101"), Ok(7_101_000));
        assert_eq!(dial_of("3.5915"), Ok(3_591_500));
        assert_eq!(dial_of(" 14 "), Ok(14_000_000));
        assert_eq!(dial_of("7.1015"), Ok(7_101_500), "no rounding");
        for bad in [
            "",
            "7,101",
            "7.1234567",
            "-7.1",
            "0",
            "0.000",
            "seven",
            "7.1e3",
            ".5",
        ] {
            assert!(dial_of(bad).is_err(), "{bad}");
        }
    }
}
