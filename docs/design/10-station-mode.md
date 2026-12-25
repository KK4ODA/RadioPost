# RadioPost: a station with its own post office

| | |
|---|---|
| **Status** | Accepted and built |
| **Version** | 0.8.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [Enrolling by radio](09-enrolling-by-radio.md); [RP-5](../../spec/rp-0005-post-office-api.md) §1, §3, §6.4, §7; the off-grid post office proposal (2026-12-24) |

RadioPost Gateway runs a post office in its own process when the operator says the station has no
Internet. One program is installed, started and updated; the operator makes codes and approves
applications in the gateway's window; nobody writes a service file or a hosts line at the station.
The author chose this over a separate program on 2026-12-24. No specification changes: the post
office is the same program the server guide installs, and every signature covers its base URL as
RP-5 §1 says.

## 1. What runs

The gateway's folder holds the post office's folder, `post-office/`, with the files the server
guide's post office keeps (`config.json`, `key.hex`, `state.json`). `gateway.json` gains `station`
(`api_port`, 8770 unless set): its presence is station mode.

When the gateway starts, in its window or as `radiopost-gateway serve`, it loads that post office
and serves its API on every interface at `api_port`, so a user's client on the station's Wi-Fi can
enroll and apply. The operator's port is on loopback and taken by the system; the gateway's window
reaches the post office in-process and needs neither port.

The base URL is the one users reach: `http://<station name>:<api_port>/rp/v1`, the station's
name being what users' computers resolve (a hosts line now, its `.local` name in a later step).
The gateway signs that base URL at login (RP-5 §3.2) but sends its own requests to
`127.0.0.1:<api_port>`: the API library keeps, per process, where a base URL is reached
(`radiopost_api::reach`). The gateway's `post_offices` names the base URL for the domain, so
nothing asks DNS.

## 2. Making a station

`radiopost-gateway station` (and the window's tutorial, which calls the same function) takes the
domain, the station name, the operator's callsign and address, the gateway's callsign, the
country and the grid square, and:

1. makes the post office: its key, `config.json` with the domain, the base URL, the operator's
   callsign among `operators`, applications open and decided by hand (an application by radio
   without a code waits for the operator), and the country;
2. makes the gateway's key, and registers the gateway at its own post office in-process with the
   operator's account as its operator, which issues the gateway's credential (RP-5 §6.4's result,
   with the operator's authority over their own post office in place of a login);
3. writes `gateway.json` with `station`, `post_offices` and `operator_checks_rules` as given;
4. makes a code for the operator's own account, which the tutorial shows for the station's client.

It refuses a folder that already holds a post office or a credential.

## 3. Users

The gateway's panel answers, in station mode only:

* `GET /api/users`: the base URL and the key's fingerprint; each account with its name and the
  credentials in force (serial, callsign, device, expiry, whether a gateway's); the codes not yet
  used, never their text; and the applications waiting (RP-5 §7.3), with the gateway an
  application by radio came through;
* `POST /api/users/code {address, operator, name?}`: a code for sending and receiving, shown once,
  with the base URL and the fingerprint for the printed card; an address in another domain is
  refused;
* `POST /api/users/decide {application, decision}`: `approve` or `decline`;
* `POST /api/users/revoke {device}`: every credential of that device key, named in hex as the
  list gives it.

Each goes through the post office's operator's door in the same process
(`radiopost_gateway::home::users`). The Users tab shows them. The card prints from the browser.

The gateway keeps no `record.json` for its own registration: the record lives in its own post
office. A change to the record (a scan, its channels) is written there in-process in a later step;
until then a station's record has no channels.

## 4. Pass criteria

Fixed before the build; each is a test in `core/gateway/tests/station_mode.rs` unless named
otherwise. No test reaches the Internet: the resolver is set to an address that does not answer.

| | Criterion |
|---|---|
| M1 | `station` in a fresh folder makes a post office and a gateway that log in to each other: the gateway's first key fetch and login succeed, and its credential checks under the post office's key with the `gateway` flag. |
| M2 | A client enrolls with a code from `/api/users/code` at the base URL (reached on loopback through `reach`, as a Wi-Fi user would through a hosts line), sends mail to a second user enrolled the same way, through a gateway call over the loopback modem; the second user picks it up. |
| M3 | An application by radio waits; `/api/users/decide` approves it; the applicant's next call takes its credential. |
| M4 | Stopping and starting the gateway keeps accounts, credentials, held mail and the gateway's login. |
| M5 | The operator's port is on loopback; the API port is the configured one; `station` refuses a folder that holds a post office or a credential. |
| M6 | Every other gateway test still passes (`cargo test --workspace`). |

Starting with the computer and backups to a folder are §7 and §8. The `.local` name, the local link
on the Wi-Fi and accounts at the station's computer are later steps, each with criteria of its own
written before it is built.

## 5. The window

A gateway folder with no settings offers two ways in: **Set up the gateway**, as before, and **Set
up a station with no Internet**, the tutorial. The tutorial is one page of four numbered parts:
the operator (callsign, name, the address's part before `@`), the post office's name (a domain,
suggested from the operator's callsign as `field.<call>.org`, and the name users' computers reach
the station by), the station (the gateway's callsign, suggested as
the operator's with `-10`, the country and the grid square) and the radio (the modem, as Setup's,
and whether the operator checks the band rules). **Make the station** sends `POST /api/station`,
which calls `home::make` and then `home::start`, and is refused once the folder holds settings.
The answer is shown once: the operator's code, the base URL, the fingerprint, and what to do in
the RadioPost app on this computer (Setup, *Enroll with your post office*, *I have a code*, the base
URL in *Post office (if not in DNS)*). The tutorial's backups and check parts are later steps.

`/api/state` carries `station` (the domain, the base URL and the fingerprint) while the gateway
runs a post office, `null` otherwise. With it the station view shows a **Users** card: how many
accounts and how many applications wait, and **Show**. The Users page has:

* a form (name, callsign, the address's part before `@`) whose **Make a code** shows the card;
* the card: the station's name and domain, the user's address and callsign, the code in large
  type, the base URL and the fingerprint, and a blank line for the Wi-Fi's name; **Print** prints
  the card alone (print styles hide the rest of the window);
* the applications waiting, each with **Approve** and **Decline**;
* the accounts, each credential's callsign, device (its first 8 characters), expiry and **Revoke**
  (asked first);
* the codes not yet used: address, callsign, until when.

## 6. Pass criteria for the window

Fixed before the build. Each is checked in headless Chromium (Playwright) by
`tools/station_check.mjs` against a real `radiopost-gateway panel` on an empty folder, with the
real `radiopost` client enrolling and applying at `http://127.0.0.1:<port>/rp/v1` (the station's
name set to `127.0.0.1` so no hosts line is needed). No step reaches the Internet.

| | Criterion |
|---|---|
| W1 | An empty folder shows **Set up a station with no Internet**; it opens the tutorial. |
| W2 | Typing the operator's callsign suggests the domain and the gateway's callsign; an address part that makes no valid address, or a folder already set up, shows the refusal and makes nothing. |
| W3 | **Make the station** makes it: the answer shows a code, the base URL and a 16-character fingerprint in four groups; the station view then shows the Users card and the gateway's registration. |
| W4 | The operator's code enrolls the client; the Users page then lists the operator's account with one credential under the operator's callsign. |
| W5 | **Make a code** for a second user shows the card with that code, the address, the base URL and the fingerprint; under print media only the card is visible. The code enrolls a second client; the code leaves the list of codes not yet used. |
| W6 | An application made by the client shows under the applications waiting; **Approve** removes it and the applicant's next `application` keeps its credential. |
| W7 | **Revoke** on the second user's device, confirmed, removes its credential from the list. |
| W8 | A gateway without a post office of its own shows no Users card, and `POST /api/station` is refused there. |

## 7. Starting with the computer, and backups to a folder

A station runs unattended, so it comes back by itself after a power cut, and a copy of it lives
somewhere the station's disk does not.

**Start with the computer.** The window's Setup has **Start with the computer**. Ticked, the
system starts RadioPost Gateway when the operator signs in (Windows: the `Run` key of the current
user; macOS: a launch agent; Linux: `~/.config/autostart`), through Tauri's autostart plugin in
the shell; the core panel only asks the shell (`Panel::with_start_at_login`), so the headless
`radiopost-gateway panel` shows no box. The box shows what the system holds, read at each
request, not a setting of RadioPost's. The tutorial ticks it when it makes the station, with
`answer_at_start` already true, so the station listens again after a restart once someone signs
in (an off-grid computer signs in by itself: the guide says how).

**Backups to a folder.** In station mode the Users page has a **Backups** box: a folder (a USB
stick, a second disk), a passphrase typed twice (12 characters or more), **Back up now**, and when
the last backup went, its size and where, or why it failed. A backup is the whole gateway folder,
the post office's folder in it, less the logs and any `backups/` folder, as a zip sealed with the
passphrase in the post office's backup format (`radiopost_postoffice::backups::seal`), named
`radiopost-station-<gateway callsign>-<YYYY-MM-DD>.rpbackup`. The folder keeps the newest seven of
that name; nothing else in it is touched. The gateway checks an hour after it starts and every
hour after, and backs up when the last backup is 24 hours old or more; a folder that is not there
(the stick taken out) is said and tried again the next hour; a failure never stops the gateway.

The passphrase is kept in the gateway's folder (`backup.json`, readable by its owner only) so the
nightly backup needs nobody; the API never gives it back. That costs nothing at the station, whose
disk holds the post office's key unsealed anyway; the seal protects the copy that leaves, a stick
that can be lost. Without the passphrase a backup cannot be read: the box says to write it down.

**Restore.** The empty-folder screen offers **Restore a station from a backup** beside **Set up a
station with no Internet**: a backup file and its passphrase. It unpacks into the gateway's folder,
refused if the passphrase is wrong or the folder already holds a gateway, and writes nothing then.
The restored station is the same station: the same key, accounts and mail, and a user enrolled
before the backup reaches it as before. `radiopost-gateway restore FILE` does the same, the
passphrase from standard input.

## 8. Pass criteria for starting and backups

Fixed before the build. B1 to B6 are tests in `core/gateway/tests/station_backups.rs`; W9 to W11
are steps of `tools/station_check.mjs`; S1 is checked by building the window on Linux.

| | Criterion |
|---|---|
| B1 | **Back up now** writes one sealed file of the expected name; opened with the passphrase it holds `gateway.json`, `key.hex`, `post-office/key.hex` and `post-office/state.json`, and no `*.log` and nothing under `backups/`. |
| B2 | Eight backups on eight days leave the seven newest of that name; a file of another name in the folder is left alone. |
| B3 | With the last backup under 24 hours old the hourly check writes nothing; at 24 hours it writes one. A folder that is not there gives a failure the state names, and the gateway keeps answering. |
| B4 | A passphrase under 12 characters is refused; `GET` state carries whether a passphrase is set and never the passphrase. |
| B5 | Restoring into an empty folder gives the same post office fingerprint and the same accounts; a client enrolled before the backup then carries mail through the restored station. |
| B6 | Restore with a wrong passphrase, or into a folder that holds a gateway, is refused and writes nothing. |
| W9 | The Users page shows the Backups box; setting a folder and passphrase and pressing **Back up now** shows the time, size and folder of a new file there. |
| W10 | The empty-folder screen shows **Restore a station from a backup**; given the file and passphrase it restores, and the station view then shows the same fingerprint. |
| W11 | The headless panel shows no **Start with the computer** box. |
| S1 | In the window, ticking **Start with the computer** writes the system's autostart entry and unticking removes it (Linux checked; Windows and macOS not run). |

## 9. A station near me: the `.local` name

A user's computer finds the station on its Wi-Fi with nobody editing a hosts file. The station
answers multicast DNS (RFC 6762) for its name and announces a service (DNS-SD, RFC 6763); the
client's Getting started lists what it hears and enrolls there. A station made from now on is
named `radiopost-station.local` unless the operator types another name, so its base URL is
`http://radiopost-station.local:8770/rp/v1`. A station already made keeps the name it was made
with: every credential signs the base URL (RP-5 §1), so a station renamed after users enrolled
would refuse them. Such a station is reached through hosts files as before.

**What the station sends.** While the post office runs, the gateway answers queries for its name
with the addresses of every interface that is up, loopback included (a client on the station's
own computer finds it too), and announces one service,
`_radiopost._tcp.local`, on `api_port`, whose TXT record holds `domain` (the post office's),
`path` (`/rp/v1`) and `fp` (the post office key's fingerprint, RP-1 §7.6). A gateway that is not a
station sends nothing. The crate is `mdns-sd` (MIT OR Apache-2.0, pure Rust, no system service).

**What the client does.** **A station near me** in Getting started browses for the service for up
to five seconds and lists each station heard by its domain and name. The user picks one; the
client resolves the name itself by multicast DNS, so a computer whose system does not resolve
`.local` (Linux without `nss-mdns`, some managed Windows machines) still reaches it, and fetches
the post office's info document from it. The fingerprint of the key it fetched is shown beside a
box for the one printed on the station's card, and nothing is kept until the two match. Then the
user enrolls with a code or applies, as at any post office.

**Why the card still decides.** Anyone on the same Wi-Fi can answer multicast DNS and announce a
service. The TXT's `fp` is only a label for the list; the client trusts a key only when its own
fingerprint matches what the user typed from the card, which the operator handed over in person.
A false station gets no credential request signed for it, and a user's private key never leaves
the user's computer.

**Not specified yet.** The service type and its TXT keys are in this design only. They go into
RP-1 §7 once a Windows station and a Windows laptop have used them, which keeps the published
specifications to what has been tried. This is the author's choice to confirm.

## 10. Pass criteria for the `.local` name

Fixed before the build. L1 to L6 are tests (`core/gateway/tests/station_mdns.rs`, the client's
own); W12 is a step of `tools/station_check.mjs`. The tests run on loopback, which carries
multicast here; Windows and macOS are not run.

| | Criterion |
|---|---|
| L1 | A station made with the default name has the base URL `http://radiopost-station.local:8770/rp/v1`; one made with a typed plain name keeps that name. |
| L2 | A multicast query for the station's name, from another process, is answered with an address of the interface it came in on within 2 s; the service is found with `domain`, `path` and `fp` matching the post office. |
| L3 | A gateway that is not a station answers neither query. Stopping the post office withdraws the service (a goodbye, TTL 0). |
| L4 | The client's browse lists the station within 5 s, resolves its name without the system resolver, and a code enrolls over it; the credential then carries mail through the station by the local link. |
| L5 | A fingerprint typed that differs from the fetched key's is refused, and the client keeps no key and sends no request with a credential. A station announcing an `fp` that is not its key's is shown, but the typed card still decides (it is refused against the real card). |
| L6 | A client enrolled at a station made with a plain name (hosts files) still carries mail after this change. |
| W12 | In the client's Getting started, **A station near me** lists the station, the card's fingerprint is asked for, and with a code the user ends enrolled and sees the post office in Setup. |

## 11. The local link on the station's Wi-Fi

A user's laptop on the station's network collects and sends mail through the station's gateway
with no radio: the author's decision D2 (2026-12-24). Today the gateway's local link (RP-4's
loopback channel inside the gateway's process) answers only the RadioPost app on the station's
own computer, at `127.0.0.1:8622`. A station's gateway now also answers it on every interface at
port **8623**, while the station's post office runs.

**Why another port.** The loopback end keeps `127.0.0.1:8622`, so nothing changes for a gateway
that is not a station or for the station's own computer. A listening socket on `0.0.0.0:8622`
cannot sit beside one on `127.0.0.1:8622` (Linux refuses the second bind), and the link starts
once a process, before the operator may make the station; a second port is opened when the
station's post office starts and stays open for the process. Both ends are the same station of
the channel, so a laptop and the station's own app see the same gateway. The port moves with
`RADIOPOST_STATION_LINK_PORT` (`0` for none), as 8622 does with `RADIOPOST_LOCAL_LINK_PORT`; both
programs read it, so it needs no announcement.

**How the client finds it.** The client knows its post office's base URL. When that URL is plain
`http://` and its host is a `.local` name (resolved by the client itself, §9, and of this link
whatever address it gives, since multicast DNS answers only there) or resolves to a private,
link-local or loopback address, the client asks port 8623 there for its `hello`, as it
asks `127.0.0.1:8622`; a `hello` that names a gateway (`rpmi::local_link::gateway_of`) makes a
gateway call to that callsign go there, with no dial, no scan and no bandwidth. The station's own
computer finds 8622 first. A client whose post office is on the Internet (`https://`, or a public
address) never asks: it would send a connection attempt to a server that is no station.

**What it lets in.** Anyone on the Wi-Fi can open the link, as anyone in range can call the
gateway by radio. A call over it is an ordinary gateway session (RP-3): mail moves only with a
credential the post office issued and the caller's own signature, and a caller with none can only
apply (design 09), which the operator decides. The channel never connects two hosts of the same
station, so a laptop that claims the gateway's callsign does not receive another laptop's call:
only the gateway's end, on loopback, answers calls to it. The link carries one session at a time
(`max_links` 1): a second laptop is told the station is busy, as on the air. Nothing on the link
is on the air, and nothing is encrypted: the Wi-Fi's own password is what keeps outsiders off it.

**The firewall.** Windows asks once whether RadioPost Gateway may listen on private networks; the
station's post office (8770) already asks the same. The guide says to allow it on Private, never
on Public.

**As built.** The link's `hello` names the gateway's callsign once the gateway's answering loop
has opened its radio modem, as on the station's own computer; a station whose radio modem does
not answer answers the link with no callsign, and no client takes it for a gateway. Building it
found a fault of §9's reading of a `.local` name: the station announces loopback beside its
network address, and the client took the lowest address, `127.0.0.1`, so a laptop that took a
station near it was sent to itself. The client now takes an address other than loopback when the
answer has one (`radiopost_api::near`). With that address, a laptop whose environment names a web
proxy (`HTTPS_PROXY`) sent the station's post office through it, where a `.local` name means
nothing: found by the test machine's own proxy. Requests to a `.local` post office now go direct
whatever the environment says.

## 12. Pass criteria for the local link on the Wi-Fi

Fixed before the build. N1 to N5 are tests (`core/gateway/tests/station_link.rs`, the client's
own); W13 is a step of `tools/station_check.mjs`. The tests reach the station by an address of the
machine other than loopback where it has one; Windows and macOS are not run.

| | Criterion |
|---|---|
| N1 | Once a station's post office runs in a program that offers the local link, port 8623 answers a `hello` on an address other than loopback, naming the gateway. A gateway that is not a station listens on 8623 nowhere; 8622 stays on loopback alone. |
| N2 | A client enrolled at the station, with no radio modem that answers, finds the gateway from its post office's base URL and carries mail both ways by a gateway call over 8623. |
| N3 | A call over 8623 with a credential the station's post office did not issue moves no mail (the session is refused as on the air). |
| N4 | A second host on 8623 that claims the gateway's callsign and listens does not receive a laptop's call; the gateway does. |
| N5 | The client asks 8623 only for a plain `http://` base URL whose host is a `.local` name, or a name or address that is private, link-local or loopback: never for `https://`, never for a public name or address (a unit test of the rule). |
| W13 | In the client's panel, with the post office at a station whose gateway answers, picking the station's gateway says it is reached over the station's network with no radio, and **Call** delivers a queued message. |

## 13. Accounts at the station's computer

A user with no computer of their own reads their mail at the station's: the author's decision of
2026-12-24, with a passcode for each account. The RadioPost app at the station already holds
several callsigns, each a home of its own (W46), chosen from a menu. Today anyone at the computer
can choose any of them, and every home holds the same device key, so whoever sits there can read
and sign as any account. Sharing the computer changes three things.

**Share this computer.** Setup gets **Share this computer**. Turning it on asks a passcode for
each callsign the app holds (six characters at least, typed twice). Each home's device key is then
kept only sealed with its passcode (`device.sealed`: PBKDF2-HMAC-SHA256 over the passcode, 600 000
iterations, a random 16-byte salt, and ChaCha20-Poly1305 over the 32-byte seed, as RadioPost's
backups are sealed), and `device.key` is deleted. While the computer is shared, the panel opens on
**Who is using RadioPost?**: the accounts by callsign and name, and a passcode box. No account is
open until its passcode is typed, the operator's included.

**Signed in.** The passcode opens one account: its seed is held in the program's memory, never
written, and the panel shows that account alone, with no callsign menu. **Sign out**, choosing
nobody, or ten minutes with no request from a person (a page's own polling does not count) drops
the seed and goes back to **Who is using RadioPost?**. A wrong passcode five times in a row makes
that account wait 30 s before the next try, doubling each time after, until the right one.

**Adding a user.** Signed in or not, **Add a user here** takes the user's name, callsign, the
address and the code the operator made in the gateway's **Users** page, and a passcode typed
twice. The app makes a home with a device key of its own (never a copy of another home's), seals
it, and enrolls at the station's post office: the first home's base URL and the keys it trusts for
that domain. The code is what lets a user in: without one from the operator nobody is enrolled.
Each user's home keeps its own address list; the operator's homes keep theirs in the first home,
as now. A user's mail then comes as anyone's does: signed in, they press **Call** with the
station's gateway chosen, and the local link (on the same computer, §11) carries the session, the
pickup signed with their own key.

**What a passcode protects.** It keeps a person at the program out of every account but their own,
and keeps the seed from signing without it: a copy of the folder signs nothing until the passcode
is guessed. It does not hide mail from whoever can read the computer's files, the operator
included, nor from the station's post office, which holds every message it has not delivered: as
on the air, nothing is secret from the station. A six-character passcode resists guessing at the
program (the waits) much better than a copy of the file attacked on a fast computer; the manual
says so and suggests a longer one.

**While nobody is signed in.** The panel answers only the sign-in, **Add a user here**, updates,
the manual and the notification settings; every other route answers that nobody is signed in.
Nothing signs with a sealed key it does not hold: the hourly renewal passes over a locked account
quietly (a credential lasts 90 days, and a user's own call renews it, RP-3 §5.8), and the app does
not listen for P2P, beacon or send alerts as anyone. The command line refuses a sealed home and
says to sign in at the panel.

**Turning it off.** **Share this computer** off asks every account's passcode, writes each
`device.key` back and deletes the sealed copies: the app is then as before.

**Forgotten passcode.** Nobody can open the account, the operator included. The operator revokes
its key in the gateway's **Users** page and makes a new code, and the user is added again. The old
account, with the mail it had picked up, stays until it is removed signed in, or its folder is
deleted by hand (the manual says where).

## 14. Pass criteria for accounts at the station's computer

Fixed before the build. A1 to A9 are tests (the client's own, and
`core/gateway/tests/station_accounts.rs`); W14 is a step of `tools/station_check.mjs`. Windows and
macOS are not run.

| | Criterion |
|---|---|
| A1 | With sharing on, no home holds `device.key`, no file under the app's folder holds a seed in hex or in bytes, and each `device.sealed` opens with its passcode and with no other (a wrong passcode fails). |
| A2 | With nobody signed in, every route but the sign-in, **Add a user here**, updates, the manual and the notification settings answers that nobody is signed in; `/api/state` names the accounts (callsign and name) and nothing of their mail. |
| A3 | The right passcode opens that account alone: its mail and settings are served, choosing another account is refused, and signing out makes every account's routes refused again. |
| A4 | A user added with a code has a device key unlike every other home's, its credential names that key, and its address list is its own. A code not issued by the station's post office enrolls nobody and leaves no home. |
| A5 | A user signed in at the station, sent a message by the operator, calls the station's gateway over the local link: the message arrives, and the pickup the post office records is signed by the user's own key. |
| A6 | Five wrong passcodes in a row: the sixth try within 30 s is refused without being checked, the right passcode too; five more wrong ones after the wait make the next wait 60 s; the right passcode after a wait opens the account and starts the count again. |
| A7 | Ten minutes with no request from a person, or **Sign out**: back to **Who is using RadioPost?**, and nothing in the program can sign as that account (the renewal, a call and the API all fail) until the passcode is typed again. |
| A8 | Turning sharing off asks every passcode and refuses with one wrong; once off, each home holds its `device.key` again, the same seed as before, and the app is as before. |
| A9 | With sharing off, nothing changes: every existing test of the client and the station passes unchanged. |
| W14 | In the client's panel at a station: turn sharing on, add a user with a code from the gateway's **Users** page, sign out, sign in as the user, and **Call** brings a message the operator sent them; the operator's mail is not shown. |

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-12-24 | First draft: what runs, making a station, the Users endpoints, criteria M1 to M6. |
| 0.2.0 | 2026-12-24 | As built: applications open at a new station, the Users endpoints' members, no `record.json`. M1 to M5 pass and fail on four planted faults. |
| 0.3.0 | 2026-12-24 | The window: the tutorial, the Users page and the card (§5); criteria W1 to W8 (§6), fixed before the build. |
| 0.4.0 | 2026-12-24 | Starting with the computer, backups to a folder and restore (§7); criteria B1 to B6, W9 to W11 and S1 (§8), fixed before the build. |
| 0.5.0 | 2026-12-24 | A station near me: the `.local` name, multicast DNS and the service the client lists (§9); criteria L1 to L6 and W12 (§10), fixed before the build. |
| 0.5.1 | 2026-12-24 | §9, §10 as built: the announcement includes loopback, so a client on the station's own computer finds it, and the tests run there. |
| 0.6.0 | 2026-12-24 | The local link on the station's Wi-Fi: port 8623 on every interface while the station runs, found from the post office's base URL (§11); criteria N1 to N5 and W13 (§12), fixed before the build. |
| 0.6.1 | 2026-12-24 | §11, §12 as built: a `.local` name is this network's whatever address it gives (N5 amended in the build: the test machine's address is TEST-NET, not private); a `.local` name resolves off loopback where it can, and its post office is asked with no web proxy; the link names its callsign once the radio modem is open. N1 to N5 and W13 pass and fail on planted faults. |
| 0.7.0 | 2026-12-24 | Accounts at the station's computer: **Share this computer**, a sealed device key and a passcode for each account, **Add a user here** with a key of its own (§13); criteria A1 to A9 and W14 (§14), fixed before the build. |
| 0.8.0 | 2026-12-25 | Status: built, steps 1 to 7 (§1 to §14). The pass criteria are met in automated tests (M1 to M5, W1 to W14, B1 to B6, L1 to L5, N1 to N4, A2 to A5, A7); the station's window has not yet been run on Windows by a person. |
