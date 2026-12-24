# RadioPost: a station with its own post office

| | |
|---|---|
| **Status** | Accepted (the author, 2026-12-24); being built |
| **Version** | 0.3.0 |
| **Updated** | 2026-12-24 |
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

Start with the computer, backups to a folder, the `.local` name, the local link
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

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-12-24 | First draft: what runs, making a station, the Users endpoints, criteria M1 to M6. |
| 0.2.0 | 2026-12-24 | As built: applications open at a new station, the Users endpoints' members, no `record.json`. M1 to M5 pass and fail on four planted faults. |
| 0.3.0 | 2026-12-24 | The window: the tutorial, the Users page and the card (§5); criteria W1 to W8 (§6), fixed before the build. |
