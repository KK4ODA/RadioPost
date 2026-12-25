# RP-5: Post office API

| | |
|---|---|
| **Status** | Stable |
| **Version** | 1.18.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Depends on** | RP-0, RP-1, RP-2, RP-3 |
| **Protocol version** | 1 (`/rp/v1/`) |

The HTTPS interface of a post office. **Gateways** use it to carry their users' sessions, report
pickups, hand in mail queued while offline, receive copies placed ahead and say whether they are on
the air. **Clients** use it to
enroll, add their own new devices, renew credentials, change their settings, keep the lists they own and register the
gateways they operate.
**Applicants** ask for an account, and the
post office's **operators** decide, look after its accounts and issue codes. **Anyone** may read a
post office's public documents: its keys, revocations, the post offices it knows, its gateways,
their status and its radio routes.

Reading and writing the mailbox itself, with a phone or a laptop when there is Internet, uses the
standard mail protocols (JMAP, IMAP, SMTP submission) of the post office's mail server and is not
part of this API.

---

## 1. Conventions

* **Base URL.** The `url` of the domain's `t=api` DNS record (RP-1 §7.1), ending in `/rp/v1`, with
  no `/` after it. Paths below are relative to it. Where a signature covers the base URL (§3.2,
  §6.1, §6.4, §6.7, §6.10) it covers these bytes exactly as the record gives them: nothing is normalised.
  A base URL an operator gives (RP-1 §7.3) is written the same way.
* **HTTPS only**, TLS 1.2 or later.
* **JSON** request and response bodies (RP-0 §4.2), `Content-Type: application/json`.
* **Binary values** in base64url without padding; **content IDs** in base32 text (RP-0 §6.3);
  **times** in Unix seconds.
* **Errors** are problem details (RFC 9457, `application/problem+json`) with two extra members:
  `code`, the number from RP-0 §9.3, and `name`, its name. Example:

  ```json
  {"type": "about:blank", "title": "Credential expired", "status": 422,
   "code": 4, "name": "credential-expired"}
  ```

* **The status** of each code:

  | Status | Codes |
  |---|---|
  | 400 | `unsupported-version`, `malformed` |
  | 401 | `not-authorized`, when the request has no token, or one unknown or expired |
  | 403 | `not-authorized` otherwise (the token may not do this), `refused-by-policy` |
  | 404 | `unknown-message`: no such serial in the session, no such session of this gateway's, no such application (§6.7), no such gateway registered (§5.9, §6.4, §7.7), or no such template (§4.7) |
  | 409 | `already-have` |
| 410 | `refused-by-policy`, when copies are no longer held at the post office that asks (§6.12) |
  | 413 | `too-large` |
  | 422 | `credential-invalid`, `credential-expired`, `credential-revoked`, `credential-required`, `unknown-post-office`, `signature-invalid`, `time-skew` |
  | 429 | `busy` |
  | 500 | `internal` |
  | 502 | `post-office-unreachable` |
  | 504 | `timeout` |
  | 507 | `quota-exceeded` |

* **Reading an error.** `code` is the error, and `name` says the same. A reader that does not know
  the `code` (a new one is a MINOR addition, RP-0 §8.2) reads `name`, and failing that the status:
  400 `malformed`, 401 `not-authorized`, 404 `unknown-message`, 409 `already-have`, 413
  `too-large`, 429 `busy`, 500 `internal`, 502 `post-office-unreachable`, 504 `timeout`, 507
  `quota-exceeded`; 403 and 422 alone name no one error. An answer that is not a problem body (a
  proxy's page) is read by its status alone.

* **Rate limits** are answered `429` with `Retry-After`, in seconds.
* **Signed documents** (§4) are returned as `application/jose` (a JWS compact serialisation, RP-0
  §5) signed by one of the post office's keys, `kid` in the JWS header as the key's hex ID.

---

## 2. Who calls what

| Endpoint | Caller | Auth |
|---|---|---|
| §4 Public documents | Anyone | None |
| §3 Logging in | Gateways, clients | Credential and signature |
| §5 Gateway endpoints | Gateways | A token from a credential with the `gateway` flag |
| §6 Client endpoints | Clients | A token from the account's credential (enrollment: a code) |
| §6.7 Applications | Anyone asking for an account | None: the new device's signature |
| §6.1 with a grant (§6.10) | A new device of an account | None: the grant, and the new device's signature |
| §6.13 Role mailboxes | A role mailbox's trustees | A token from a trustee's credential (§6.13) |
| §7 Operator endpoints | The post office's operators | A token from an operator's credential (§7.1) |

A request with no token, or an unknown or expired one, is answered `401` `not-authorized`; a token
without the `gateway` flag on a gateway endpoint, or one with it on a client endpoint other than
`POST /credentials` (§6.2), `403` `not-authorized`.

A post office accepts gateways credentialed by **any post office it knows** (RP-1 §7.5), unless its
info document says `gateways: "listed"`, in which case only gateways in its own list (§4.4).

---

## 3. Logging in

### 3.1 `POST /auth/challenge`

No body. Answer:

```json
{"nonce": "q7m2x9a4…", "expires": 1794326700}
```

`nonce` is 32 random bytes; it is good for one login, until `expires` (at most 5 minutes).

### 3.2 `POST /auth/token`

```json
{"credential": "gqNk…", "nonce": "q7m2x9a4…", "signature": "9b1f…"}
```

`signature` is the device key's signature (RP-0 §5) with context `RadioPost-api-login-v1` over the 32
nonce bytes followed by the UTF-8 bytes of the base URL.

The post office verifies the nonce (one it issued, unexpired, not used: otherwise `401`
`not-authorized`), the credential (RP-1 §5) and the signature (`422` `signature-invalid`), and
answers:

```json
{"token": "tok_8Hc…", "expires": 1794330000, "address": "n1call@hampost.org",
 "operator": "N1CALL-10", "flags": 9}
```

The answer has `"office": true` when the token may use the operator endpoints (§7.1), and no
`office` member otherwise.

The token is sent as `Authorization: Bearer tok_8Hc…` on later requests. It lasts one hour, or
until the credential expires if that is sooner, and is bound to the credential: a revocation ends
it.

One credential that RP-1 §5 refuses as `credential-revoked` still logs in: one this post office
issued, signed with one of its own keys that it has since revoked (RP-1 §8 `kids`, §7.4), and
refused for that alone. Its own record of the credentials it issued (§7.4) MUST name the same
serial, address, operator, device key, flags and expiry, the serial and the device key MUST NOT be
revoked, and the credential MUST NOT have expired. The answer then has `"renew_only": true`, and
the token serves `POST /credentials` (§6.2) alone: any other request with it is answered `422`
`credential-revoked`. A post office whose key was stolen so renews its users' credentials under
its new key with no code (§8). A credential its revoked key signed that it never issued is in no
record, and is refused as before.

A credential that RP-1 §5 refuses as `credential-expired` logs in the same way, for renewal alone,
for 30 days after its expiry: one this post office issued, which RP-1 §5 would accept in the last
second before it expired, and which its record names as above with neither its serial nor its device
key revoked. Its token lasts one hour. A holder who could reach neither the Internet nor a gateway
in its credential's last month (a storm, an attack on the network) so renews when it can, with no
code. Past the 30 days the device enrolls again (§6.1).

---

## 4. Public documents

Each but a template (§4.7), whose fingerprint is its proof, is a signed JWS (RP-0 §5), signed by a
key the verifier accepts by RP-1 §7.2: one in DNS, or
one the info document lists when a key in DNS signed that. A gateway SHOULD fetch and keep them for
every post office it knows (RP-1 §7.3). Test vectors: `vectors/jws.json`. The payloads:

### 4.1 `GET /info`

```json
{
  "version": 1,
  "domains": ["radiopost.org"],
  "operator": "KK4ODA",
  "contact": "postmaster@radiopost.org",
  "country": "US",
  "keys": [{"kid": "3f9a1c22", "public": "Hk3sW…9Q",
            "not_before": 1794268800, "not_after": 1857340800}],
  "limits": {"max_air_bytes": 65536, "max_email_bytes": 10485760},
  "gateways": "any",
  "mail": {"jmap": "https://po.radiopost.org/jmap/session", "imap": "po.radiopost.org:993"},
  "updated": 1794312000
}
```

| Member | Meaning |
|---|---|
| `keys` | Every current post office key (RP-1 §7.2). |
| `limits.max_air_bytes` | The largest air form this post office sends or takes by radio (RP-2 §5). |
| `limits.max_email_bytes` | The largest ordinary email it accepts (RP-6). |
| `gateways` | `any`: gateways credentialed by any known post office; `listed`: only its own (§4.4). |
| `mail` | Where its users' ordinary mail programs connect. |
| `applications` | `open` when it takes applications for accounts (§6.7). Absent, it does not. |
| `approval` | `automatic` when it approves every application as it arrives (§6.7): a test post office's. Absent, its operators decide. |
| `device_grants` | `true` when it takes enrollments with a device grant (§6.10). Absent or `false`, it does not. |

### 4.2 `GET /revocations`

The revocation list of RP-1 §8.

### 4.3 `GET /post-offices`

The post offices this one knows (RP-1 §7.5), for gateways to merge (RP-1 §7.3) and for gateway
lists (§4.4):

```json
{"issued": 1794312000,
 "post_offices": [{"domain": "hampost.org", "api": "https://po.hampost.org/rp/v1",
                   "keys": [{"kid": "71c2e0a4", "public": "…",
                             "not_before": 1794268800, "not_after": 1857340800}]}]}
```

Each entry has `domain`, `api` (the base URL its DNS record gives, RP-1 §7.1) and `keys`, as in
the info document (§4.1). A post office that serves several domains has an entry for each, with
the same `api`.

### 4.4 `GET /gateways`

The gateways registered with this post office (§6.4), for clients' gateway lists:

```json
{"issued": 1794312000,
 "gateways": [{
   "callsign": "KK4ODA-1", "operator": "KK4ODA", "grid": "EM73", "place": "Atlanta, GA",
   "channels": [{"dial_hz": 3590000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300},
                {"dial_hz": 7101000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300}],
   "hours": "always", "internet": true,
   "copies": {"users": 50, "days": 7, "max_air_bytes": 16384},
   "updated": 1794300000}]}
```

A record's members:

| Member | Type | Meaning |
|---|---|---|
| `callsign` | text | The gateway's callsign (RP-0 §6.1), as callers name it. |
| `operator` | text | The callsign of the licensee who operates it (§6.4). |
| `grid` | text | Its Maidenhead locator, 4 or 6 characters. |
| `place` | text | Where it is, for people. |
| `channels` | array of channel | Where it listens. A channel has `dial_hz` (integer), `mode` (`USB` or `FM`), `modem` (RP-0 §9.4), `bandwidth_hz` (integer), when it scans `scan_s` (integer), and if its operator says, `station` (map): how it transmits and receives there (below). |
| `hours` | text | When it listens, for people: `always`, or what its operator writes. |
| `internet` | bool | It usually reaches the Internet. |
| `copies` | map | Copies placed ahead it holds (§5.8): `users`, `days` and `max_air_bytes`, integers. |
| `forwarding` | array | Its windows for cut-off partners (RP-7 §5). |
| `updated` | integer | When the record last changed. |
| `listens` | array of window | When it listens, for programs: windows of RP-7 §5's form without a `channel` (`every_s`, `at_s`, `length_s`, integers), on all its channels. Absent: `hours` says, for people. |
| `seen` | integer | When the gateway last reached its post office, to the minute. The post office's, not the operator's (below). |
| `site` | map | Where its antennas are, for programs: `lat` and `lon` (numbers, degrees, WGS 84) and `agl_m` (number, metres above the ground). Absent: `grid` says. |

A reader ignores a member of another type, as it ignores one it does not know (RP-0 §4.2).

**When it listens.** `hours` is for people, and a program cannot read it. A gateway whose operator
wants programs to know when it listens lists `listens`: each window opens `at_s` seconds after each
multiple of `every_s` since the Unix epoch, and lasts `length_s` seconds, as RP-7 §5 says of a
forwarding window; the gateway listens on all its channels during any of them. A window has
`length_s` from 1 to `every_s` and `at_s` below `every_s`; a reader ignores one that does not.
Listening from 18:00 to 02:00 UTC each day is
`{"every_s": 86400, "at_s": 64800, "length_s": 28800}`. A gateway that listens always leaves
`listens` out. It SHOULD keep `hours` saying the same in words.

**When it was last seen.** A post office that serves the list sets `seen` in each record to when
the gateway last reached it: its last login with its gateway credential (§3), its last poll for
copies (§5.8) or its last status report (§5.9), whichever is latest, rounded down to the minute (a
multiple of 60). A gateway that has
not reached it since registering has no `seen`. A client shows it, so that a gateway whose computer
has been off for days is not taken for one that answers; a gateway cut off from the Internet
still serves by radio (RP-7), so an old `seen` with `internet` true says the gateway may be cut
off, not that it is gone. The minute is all it says: when the gateway's computer is on.

**Where it is, and how it transmits.** `grid` places a gateway for people and for distance, to a
square 5 by 8 km at best. A program that judges a path over the terrain needs more, so a gateway
whose operator wants its paths judged lists `site`: its antennas' latitude `lat`, from −90 to 90,
and longitude `lon`, from −180 to 180, in degrees on WGS 84, north and east positive, and
`agl_m`, their height above the ground there, from 0 to 1 000 metres. Two decimal places put it
within about a kilometre and four within about 11 m: the operator gives the precision they are
content to publish. `grid` stays, for people and for a reader that knows no `site`, and SHOULD be
the square the site is in. A reader ignores a `site` whose `lat` or `lon` is missing, of another
type or out of its range, and an `agl_m` out of its range, using the rest.

A channel's `station` says how the gateway transmits and receives on it, for a program working out
a link budget each way. Each member is optional: `power_w`, the transmitter's power in watts,
above 0; `antenna`, a kind from RP-0 §9.6; `agl_m`, the antenna's height above the ground, from 0
to 1 000 metres, which takes the place of the site's for this channel; `gain_dbi`, its gain over
an isotropic antenna, from −30 to 60; and `azimuth_deg`, where a directional antenna points, in
degrees east of true north, from 0 to below 360 (absent: it is taken to be the same all round). A
reader ignores a member of another type or out of its range, and an `antenna` it does not know, and
uses the others. A client that works out a budget says which values the record gave and which it
assumed.

`modem` names the modem from the registry of RP-0 §9.4. A reader ignores a channel whose `modem`
it does not know: the modem may have been added after the reader was written. `mode` is the
radio's: `USB` for a modem on single sideband, `FM` for one on an FM radio. On an `FM` channel,
`dial_hz` is the channel's carrier frequency and `bandwidth_hz` the channel's width, 12 500 or
25 000: a modem working on an FM radio's audio cannot measure the deviation, so the channel is what
can be stated. A gateway that takes calls from cut-off partners lists its windows in `forwarding`
(RP-7 §5).

A channel may carry `scan_s`, an integer: the channel is one of several the gateway listens on in
turn with one radio (RP-4 §4.2), and a call on it is heard if its tries keep starting for at least
`scan_s` seconds. A client calling the gateway there SHOULD ask its modem to keep calling that long
(RP-4 §4, `connect`'s `call_s`). A gateway SHOULD list only channels it listens on: the dials it
scans, and otherwise the dial each modem's radio sits on.

The post office that registered a gateway (§6.4) is its **own post office**: the domain of its
credential's `address` (RP-1 §3, §5).

**Gateways of other post offices.** A gateway serves the users of every post office that lets it
in (§2), not only those of its own post office. So a client's list of gateways, and the gateways a
post office places copies at (§5.8), come from several post offices' lists. The reader, a client
or a post office, takes:

* its **home's** list: for a client, its own post office's, checked as RP-1 §7.2 says; for a post
  office, the gateways registered with it;
* the list of each post office its home names in `/post-offices` (§4.3), fetched once for each
  `api` and checked with a key of that entry, or with one the post office's info document adds,
  signed by one of the entry's (RP-1 §7.2). A list that does not verify is left out.

When the home's info document says `gateways: "listed"`, only the home's list is taken: the home
lets no other gateway in (§2).

Entries with the same `api` are one post office, serving several domains (§4.3): its list is
fetched once, checked with a key of any of those entries (or one its info document adds), and its
records kept with the domain of the first such entry. When that list is left out, every domain
naming it is left out. An entry for the home's own domain is passed over: the home's list is
already taken. An info document that does not come, or does not verify, adds no keys, and the list
is checked with the entries' own.

The reader keeps, with each record, the domain of the post office that listed it. A list that
names a callsign twice counts once, by its first record. A callsign in more than one list takes
the home's record when the home lists it. Otherwise it is **ambiguous**: a client keeps each
record; a post office places no copies at it (§5.8), since it could not tell whose credential to
serve them to.

The reader refreshes the lists at least every **6 hours** while online, keeps the last it verified
of each list it cannot fetch, and uses what it holds while offline.

Test vectors: `vectors/gateway-lists.json` (`site_cases` for `site` and `station`).

### 4.5 `GET /routes`

This post office's radio routes, for forwarding when the Internet is down. The format is RP-7's
(§6).

### 4.6 `GET /gateways/status`

Whether this post office's gateways are on the air now, as each reported it (§5.9):

```json
{"issued": 1794312000,
 "status": [{
   "callsign": "KK4ODA-1", "seen": 1794311940, "reported": 1794311880,
   "report": {"state": "listening",
              "channels": [{"dial_hz": 3590000, "modem": "aether", "up": true},
                           {"dial_hz": 7101000, "modem": "aether", "up": true}],
              "carried": 1794308400}}]}
```

It names, once each, the gateways registered with this post office (§6.4) that hold a report
(§5.9). An entry's members:

| Member | Type | Meaning |
|---|---|---|
| `callsign` | text | The gateway's callsign, as its record gives it (§4.4). |
| `seen` | integer | When it last reached this post office, to the minute: §4.4's `seen`. |
| `reported` | integer | When its last report came, by this post office's clock, to the minute. |
| `report` | map | That report as the post office keeps it (§5.9): `state`, and as the gateway said, `channels`, `problems` and `carried`. |

Only a gateway's own post office lists it, since only its own post office takes its reports
(§5.9). A reader takes a gateway's status from the post office whose list gave the record it keeps
(§4.4), checks it with that post office's keys as it checks the list, and ignores an entry whose
callsign that list does not name. A post office SHOULD offer the status list. One that does not
answers `404`, and has no status to give.

**Reading a report.** A report is **current** while its `reported` is within **15 minutes** of the
reader's clock: a gateway that reports does so at least every 5 minutes (§5.9), and after 15
minutes without a poll its post office counts it cut off (RP-7 §4.1). An older report says what the
gateway last said, not what it does now. When `seen` is old too, the gateway has not reached its
post office since: its computer may be off, or it may be cut off from the Internet and still serve
by radio (RP-7). When `seen` is recent, the gateway reaches its post office but no longer reports.

What a current report says:

* `state`: what the gateway is doing (§5.9). A reader that does not know the state takes the
  report as saying nothing, since a later version may add one.
* `channels`: a channel matches the record's channel with the same `dial_hz` and `modem`, and `up`
  false says the gateway does not listen there now. A channel of the record the report does not
  name is not known either way.
* `problems`: names from RP-0 §9.7. A name the reader does not know is a problem all the same,
  shown by its name.
* A gateway `listening` with a channel down, or with any problem, is partly working.
* `carried`: the hour in which its last session ended.

A reader SHOULD fetch the list no more than once a minute.

Test vectors: `vectors/jws.json` (the example list), `vectors/api-exchanges.json` (reports taken,
refused and withdrawn, and the lists they make).

### 4.7 `GET /forms/{fingerprint}`

A form's template (RP-2 §8.1) by its fingerprint, written as 16 lowercase hex digits: RadioPost's
published templates, and those its users' clients handed in (§6.8). Answer:

```json
{"template": "o2FuGJ…"}
```

`template` is the template's deterministic CBOR encoding (RP-2 §8.1) in base64url. It is not
signed: its fingerprint, the first 8 bytes of its SHA-256, is its proof. A reader checks that it
hashes to the fingerprint it asked for and reads as a template (RP-2 §8.1's rules), and takes nothing
from an answer that does not. A fingerprint not written as 16 lowercase hex digits is `400`
`malformed`; one the post office does not hold, `404` `unknown-message`.

Anyone may ask, with no token: nothing on the air is secret, and every form on the air names its
template. A client missing a template SHOULD ask its own post office, and then the post office of
the form's sender, found by the sender's domain (RP-1 §7.1).

---

## 5. Gateway endpoints

All need a gateway token (§3).

### 5.1 What a gateway may do

A gateway acts **for a user only within that user's session**: everything below hangs off a session
the user's own signed statement opened (§5.2). A gateway cannot list or fetch a mailbox on its own.

### 5.2 `POST /sessions`: a user called

Sent when a user's `HELLO` arrives (RP-3 §9), while the link turns around.

```json
{
  "statement": "pgF2ZmFjdW5kb0ByYWRpb3Bvc3Qub3JnAmZLSzRPREED…",
  "signature": "9b1f…",
  "credential": "gqNk…",
  "started": 1794326441,
  "gateway_session": "ec7b31841ec47c47",
  "cursor": 418,
  "partials": [{"id": "cpwfawr3mrq37rql7fza", "offset": 512}],
  "renew": true
}
```

* `statement`: the user's session statement (RP-1 §6.1), deterministically encoded as the gateway
  rebuilt it from `HELLO` (or `AUTH`), base64url.
* `started`: the gateway's clock when `HELLO` arrived.
* `gateway_session`: the gateway's session ID (RP-3 `WELCOME` key 2) in hex. The post office records
  it for the `Radio-Path` header of the mail the session sends (RP-6 §3.2).

The post office verifies the credential and the statement in RP-1 §6.3's order, with the
gateway's callsign as the station called and `started` in place of its clock, and then checks
`started` against its own clock within 600 seconds (`time-skew`). A statement in challenge form
(RP-3 §5.2: the client's clock was off) holds the challenge the gateway issued in `WELCOME`, which
the gateway has checked as RP-1 §6.3 step 6 requires: the post office takes it as issued, once.
It keeps the pair (`address`, `challenge`) in its replay cache as it keeps a time-form statement's
(`address`, `nonce`), and answers a challenge already there `signature-invalid`. It answers a
failure with its code (§1), and otherwise `201`:

```json
{
  "session": "s_4Nf…",
  "expires": 1794330041,
  "waiting": [{"serial": 419, "id": "c1…", "from": "maria@example.com",
               "subject": "Are you safe?", "size": 1104, "priority": 0, "held": false,
               "third_party": true}],
  "more": 0,
  "accept": [{"id": "a3f9…", "offset": 0}],
  "decline": [],
  "credential": "gqNk…"
}
```

* `accept` / `decline`: the post office's view of the user's offers, which the gateway passes on
  in `WELCOME`. A `decline` entry is `{"id", "code", "name"}`, with `already-have`, `too-large` or
  `refused-by-policy`.
* `waiting`: every message not yet picked up, in RP-3 §6.1's order. `held` is set when the message
  lists attachments held at the post office (RP-2 `flags` 2): the gateway sets RP-3's `held` flag.
  `third_party` marks mail whose sender is not shown to be licensed (RP-6 §5.1); the gateway lists
  it only as RP-6 §5.1 allows.
* `credential`: a renewed credential (§6.2), when `renew` was asked and the post office issued
  one. The gateway hands it to the client in `CREDENTIAL` (RP-3 §5.8).

### 5.3 Messages for the user

| Request | Does |
|---|---|
| `GET /sessions/{s}/waiting?after={serial}&limit={n}` | The next page of the waiting list (RP-3 `REQUEST` `more`). |
| `GET /sessions/{s}/messages/{serial}` | One waiting message: `{"serial": 419, "id": "c1…", "air": "AXic…"}`. A serial the session's `waiting` did not list: `404` `unknown-message`. |
| `POST /sessions/{s}/files` | `{"files": [{"serial": 422, "ref": "…"}]}` (`ref` in base64url): send these held attachments. The post office answers `202` and puts them in the mailbox as RP-6 §2.5 says, in new messages that the next waiting list shows. `malformed` when `files` is not a non-empty list of such entries; `404` `unknown-message` for a serial that is not in the user's mailbox, picked up or not, or a `ref` its message does not list; `413` `too-large` for an attachment too large for the air even alone. A refused request sends nothing. |

The post office makes a message's air form once and serves those same bytes every time it is
asked, and in every copy placed ahead (§5.8). A user whose download broke resumes it through any
gateway by its offset (RP-3 §7), which works only if every gateway sends the same bytes.

**Compression.** That one air form goes to every gateway, and the post office never sees the
caller's `caps` (RP-3 §5.1). So it uses compression 0 or 1, which every station takes (RP-2 §4),
and SHOULD use 1 when that gives fewer bytes. It MUST NOT use 2 or 3. A post office that holds
attachments back to keep a message within `max_air_bytes` (§4.1) or an account's `attach_bytes`
(§6.3) judges the air form it will serve.

### 5.4 `POST /sessions/{s}/messages`: mail the user sent

```json
{"messages": [{"id": "a3f9…", "air": "AXic…"}]}
```

For each message the post office checks that its content ID is in the session's statement, that
the air form decodes to that ID (RP-2 §3), that its `from` is the statement's address (the same
address by RP-0 §6.2, whatever the case of its ASCII letters), and that every list of this post
office its `to` or `cc` names (§6.9) has that address among its senders. It answers:

```json
{"results": [{"id": "a3f9…", "status": "accepted"}]}
```

`status` is `accepted` (the post office has it and will send it on; RP-6), `duplicate` (it already
had it), or `refused` with `code`, `name` and `text`: `not-authorized` when the ID is not in the
statement or the `from` is not its address, `malformed` when the air form does not decode to the
ID, `not-authorized` when the message names a list its sender may not write to, with a `text` that
names the list. A message naming such a list is refused whole, for its other recipients too: the
sender sends it again without the list. The checks go in the order above, one result per message,
in the order sent. Only `accepted` and `duplicate` let the gateway list
the message `complete` in its `RECEIPT` before it holds the message itself; a gateway that stores
the message first MAY receipt it at once and hand it in later.

### 5.5 `POST /sessions/{s}/pickups`

```json
{"serials": [419, 420]}
```

Sent when the user's `RECEIPT` lists the messages complete (RP-3 §5.5). The post office marks them
picked up and has any copies placed ahead dropped (§5.8). `204`. If any serial is not in the
session's `waiting`, it marks none and answers `404` `unknown-message`.

### 5.6 `POST /reports`: what happened while offline

A gateway that carried sessions while it could not reach a post office reports them when it can,
oldest first:

```json
{"sessions": [{
  "statement": "pgF2…", "signature": "9b1f…", "credential": "gqNk…",
  "started": 1794326441, "gateway_session": "ec7b31841ec47c47",
  "messages": [{"id": "a3f9…", "air": "AXic…"}],
  "pickups": [419, 420],
  "local_pickups": ["3ic5zafw7yhvse5zt5iq"],
  "path": ["N2CALL-5", "N1CALL-10"]
}]}
```

`path` is there when the session reached the reporting gateway by forwarding (RP-7 §3.4): the
gateways that held it, from the one the user called to the reporting gateway. `local_pickups` are
the content IDs of messages the user picked up from a cut-off gateway's local delivery (RP-7 §4.4):
the post office marks each picked up in the user's mailbox once it holds it, has its copies placed
ahead dropped, and does not offer it to the user again.

The post office verifies each statement as in §5.2, with the station called being the path's first
callsign (without a path, the reporting gateway). A path whose last callsign is not the reporting
gateway is answered, for that session, `{"code", "name"}` with `not-authorized`.
It checks the credential and `time` against `started` only, not its own clock. It takes
the messages as in §5.4 and the pickups as in §5.5, and answers one entry per session, in order:
`{"results": [...]}` as in §5.4, or `{"code", "name"}` when the session's statement fails, in which
case nothing of it is taken. Messages for other post offices go there (§5.4 applies at each).

### 5.7 `DELETE /sessions/{s}`

The session is over. `204`. Sessions also end on their own at `expires`.

### 5.8 Copies placed ahead

A post office places copies of a user's waiting mail at each gateway the user named as usual
(§6.3), and of mail that came through a list (§6.9) at each gateway the list names as well, at each
gateway once, when that gateway's record says it holds copies. The record is the one §4.4's lists give:
the gateway may be registered with this post office or with another it knows. A callsign no list
names, or an ambiguous one (§4.4), gets no copies.

**`GET /copies?after={cursor}&wait={seconds}`**: long poll, `wait` at most 60; `wait=0` answers at
once. Answer:

```json
{"cursor": "c_9…",
 "placing": true,
 "items": [
   {"kind": "copy", "address": "facundo@radiopost.org", "serial": 421, "id": "4e…",
    "from": "maria@example.com", "subject": "Photo", "size": 310522, "priority": 0,
    "third_party": true, "expires": 1794931200},
   {"kind": "copy", "address": "facundo@radiopost.org", "serial": 419, "id": "c1…",
    "from": "maria@example.com", "subject": "Are you safe?", "size": 1104, "priority": 0,
    "third_party": true, "air": "AXic…", "expires": 1794931200},
   {"kind": "drop", "address": "facundo@radiopost.org", "serial": 418}
 ]}
```

* A `copy` carries `air` when the message fits the gateway's `copies.max_air_bytes`; otherwise only
  its list entry, and the gateway lists it with the `held` flag while offline. `third_party` is as
  in `waiting` (§5.2), and the gateway applies RP-6 §5.1 while offline too.
* A `drop` means the message was picked up elsewhere, or expired: the gateway deletes its copy.
* A `forward` item is a copy for a cut-off gateway, placed at the gateway its route names (RP-7
  §4.1): as a `copy`, with `gateway`, the cut-off gateway's callsign, and `placement`, the post
  office's signed placement (RP-7 §4.2). The gateway holds it for that gateway's next call, and a
  `drop` naming the same address and serial ends it.
* A `list` item says who is on one of this post office's lists (§6.9), for the gateway's local
  delivery while it is cut off (RP-7 §4.4):

  ```json
  {"kind": "list", "address": "dkares@radiopost.org",
   "senders": ["n4rar@radiopost.org", "w4tga@radiopost.org"],
   "members": ["facundo@radiopost.org", "n4rar@radiopost.org", "ruth@hampost.org"]}
  ```

  The post office places one at each gateway in the list's **reach** whose record holds copies:
  the list's `gateways`, and the usual gateways of its members that are its accounts. It places
  one whenever the last `list` item it placed at that gateway for the list's address differs from
  the list as it stands, in `senders` or `members`. When a gateway leaves the reach, or the list is
  removed (§7.8), the gateway gets an item with empty `senders` and `members`, which ends it. The
  gateway keeps the last item for each address and drops the address on one with no members.
* A `link` item tells a gateway of a radio link that names it (§7.10): another post office's
  domain, the partner gateway that answers for it, and the partner's window with its channel
  (RP-7 §5):

  ```json
  {"kind": "link", "domain": "field.example", "partner": "N0CALL-5",
   "window": {"dial_hz": 7101000, "every_s": 3600, "at_s": 600, "length_s": 900},
   "fingerprints": ["4F2A-91C3-7DE0-B858"], "partner_keys": [], "keys": ["Hk3sW…"],
   "domains": ["radiopost.org"]}
  ```

  What the gateway needs on the air (RP-3 §5.1, §5.2 keys 16 and 17) comes with it:
  `fingerprints`, those its operators typed for the other post office (RP-1 §7.6), which keys
  offered on the air must match to be kept; `partner_keys`, the other post office's keys this
  post office holds (base64url), which the other side's credentials and records are checked
  with; `keys`, this post office's own keys to offer while the other side does not hold them; and
  `domains`, this post office's own.

  The post office places one whenever the last `link` item it placed at that gateway for the
  domain differs from the link as it stands. When the link is removed, or names another gateway,
  the gateway gets an item for the domain with `window` null, which ends it. The gateway keeps the
  last item for each domain, and calls the partner in each of its windows, whether or not it
  holds mail for it, since the partner may hold mail for this post office.
* A `relay` item is a message for users at a linked domain that waited 15 minutes in this post
  office's outgoing mail (§7.10):

  ```json
  {"kind": "relay", "id": "4e…", "air": "AXic…", "to": ["bo@field.example"],
   "proof": {"credential": "…", "statement": "…", "signature": "…", "started": 1795694400,
             "session": "9c…", "path": ["KK4ODA-1"]},
   "domain": "field.example", "partner": "N0CALL-5"}
  ```

  `air` is the message's air form (§5.3), `to` the recipients it is carried for, all at `domain`.
  `proof` is its sender's session record, as the post office keeps it for RP-6 §4: the
  credential, the statement's encoding and its signature (base64url), `started`, the gateway
  session ID (hex) and the gateways the session came through, the one called first. The gateway
  holds it for the next session with `partner`. It holds one `relay` item for each `id` and `to`
  once, and offers it in a post office link (RP-7 §4.5).
* A gateway ignores an item whose `kind` it does not know.
* `placing` is true while this post office places items at the gateway, or may: a user of it names
  the gateway as usual and the gateway's record holds copies, a list of it names the gateway in its
  `gateways` and the record holds copies, a route of it names the gateway as `via` (RP-7 §6.1), a
  radio link of it names the gateway (§7.10), or items for it are not yet acknowledged. Otherwise
  false.

**`POST /copies/ack`** `{"cursor": "c_9…"}`: the gateway holds everything up to the cursor. The
post office sends nothing twice after an acknowledged cursor.

**`POST /copies/relayed`** `{"delivered": [{"id": "4e…", "to": ["bo@field.example"]}]}`: the other
post office's gateway listed these `relay` items' messages `complete` in a post office link (RP-7
§4.5), for these recipients. The post office takes them out of its outgoing mail and of what it
relays (§7.10), and the gateway drops the items. `204`. An `id` or recipient it does not relay is
passed over.

**Whose items.** The items for a gateway are served only to a gateway token whose credential has
that gateway's callsign as `operator` and was issued by the post office whose list gave its record
(§4.4): the credential's `address` is at one of that post office's domains. To any other gateway
token the post office answers as to a gateway it places nothing at: no items, `placing` false, and
the poll does not count as the gateway's (RP-7 §4.1). Another post office it knows can issue a
credential for any callsign (RP-1 §9); this is what keeps it from collecting a gateway's copies, or
from hiding that the gateway is cut off.

**Which post offices a gateway polls.** A gateway whose record holds copies, lists `forwarding`
windows (RP-7 §5), or that runs its own post office in its own process (a station with no
Internet), polls without stopping:

* its own post office (§4.4), whatever `placing` says;
* each other post office whose last answer said `placing` true.

It asks each other post office it knows (RP-1 §7.3) and does not poll, with `wait=0`: at each
refresh of that post office's documents, and after a session of one of that post office's users,
when it has not asked in the last hour. When a post office it polls answers `placing` false, the gateway acknowledges the
answer's cursor and stops polling it. A post office that refuses its login (§2, §3.2) places
nothing at it.

A gateway behind a home router uses only outgoing connections: the long poll is how copies reach it.

Test vectors: `vectors/api-exchanges.json` (copies at N1CALL-10, a gateway registered with
hampost.org), `vectors/forwarding.json` (`placing`).

### 5.9 `PUT /status`: whether the gateway is on the air

A gateway MAY report to its own post office (§4.4) what it is doing, for the status list (§4.6):

```json
{"state": "listening",
 "channels": [{"dial_hz": 3590000, "modem": "aether", "up": true},
              {"dial_hz": 7101000, "modem": "aether", "up": false}],
 "problems": ["modem-away"],
 "carried": 1794308400}
```

| Member | Type | Meaning |
|---|---|---|
| `state` | text | `listening`: it answers calls, between sessions, on each channel it reports `up`. `session`: it is carrying a session, or calling a partner (RP-7 §2), so a call now waits until that ends. `opening`: it is starting, or reaching its modem again, and answers no call yet. `stopped`: its operator stopped it, or it stopped itself, and it answers no call. |
| `channels` | array of channel | Channels of its record (§4.4), each with `dial_hz` (integer) and `modem` (text) as the record gives them, and `up` (bool): true when it listens there between sessions, its modem answering and its radio on that dial or scanning it (RP-4 §4.2). Every channel is down while it is `opening` or `stopped`. A gateway that cannot tell leaves a channel out. |
| `problems` | array of text | What keeps it from working fully, named from RP-0 §9.7. Absent or empty: nothing it knows of. |
| `carried` | integer | When its last session ended, rounded down to the hour (a multiple of 3600): the last call it answered or placed whose link came up (RP-4 §5), whatever came of it. Absent: none it knows of. |

Anyone can read what it reports (§4.6), so a gateway SHOULD let its operator turn reporting off.

**Whose report.** The post office takes a report only from a gateway token whose credential's
`operator` is a callsign registered with it (§6.4) and whose `address` is at one of its domains:
its own gateway, credentialed by it. A callsign not registered with it is `404` `unknown-message`;
a credential another post office issued for a callsign registered with it, `403`
`not-authorized`.

**What it keeps.** It checks the body: `state` one of the four above; `channels`, when present, an
array of maps each with an integer `dial_hz`, a text `modem` and a bool `up`; `problems`, when
present, an array of at most 16 names, each 1 to 32 characters of lower-case letters, digits and
`-`; `carried`, when present, a non-negative integer. A body that fails is `400` `malformed`, and
the report before it stands. Members it does not know are ignored (RP-0 §4.2).

It keeps the report in place of the last, whole:

* `state`;
* the channels that its record of the gateway lists, matched by `dial_hz` and `modem`, in the
  report's order, each once; the others are left out;
* the problems, in the report's order, each once, names it does not know included: a problem
  added to RP-0 §9.7 after it was written is a problem all the same;
* `carried` rounded down to the hour, or its own clock rounded down to the hour when that is
  earlier, so that it never says a session ended later than the post office has seen;
* `reported`, its own clock rounded down to the minute.

A list left empty, or a member the report leaves out, is not kept. It answers `204`. A report
counts as the gateway reaching the post office (§4.4, `seen`), but it is not a poll for copies
(RP-7 §4.1).

**`DELETE /status`**, with the same token, withdraws the gateway's report: the status list no
longer names it. `204`, whether or not there was one. A gateway whose operator turns reporting off
sends it. A withdrawal of the gateway's registration withdraws its report too (§6.4, §7.7).

**When.** A gateway that reports does so when its state, a channel's `up`, its problems or
`carried` change, and at least every **5 minutes** while nothing changes, so that its report stays
current (§4.6). It reports no more often than every **10 seconds**, and a post office MAY answer a
report that comes sooner `429` `busy`, with `Retry-After`. A gateway its operator stopped reports
`stopped`, and goes on reporting it while its program runs.

Test vectors: `vectors/api-exchanges.json` (KK4ODA-1's reports and the status lists they make;
reports refused).

### 5.10 `POST /relayed`: mail from another post office

Mail for this post office's users that another post office sends over a radio link (§7.10,
RP-7 §4.5), or over the Internet in place of email:

```json
{"messages": [{"air": "AXic…",
   "proof": {"credential": "gqNk…", "statement": "pgF2…", "signature": "9b1f…",
             "started": 1794326441, "session": "ec7b31841ec47c47",
             "path": ["N2CALL-5", "N1CALL-10"]}}]}
```

`proof` is the sender's session record, as in a `relay` item (§5.8) and RP-7 §3.2: base64url but
`started` and `session` (hex), `path` from the gateway the sender called to the last that held it.
It is sent with one of:

* a gateway token of this post office (§3): this post office's gateway hands over what came by
  radio; the path's last callsign is the other post office's gateway, and the token's gateway the
  one that received it. The body then also names the other post office (`"domain":
  "field.example"`) and may carry the keys its gateway offered on the air (`"keys": ["…"]`,
  base64url, RP-3 key 16): this post office keeps those a typed fingerprint matches (RP-1 §7.6)
  before it checks the messages, and its answer adds `partner_keys`, the keys it holds for that
  post office after. A body with no messages only hands over keys;
* `Authorization: RadioPost-JWS <jws>`, a JWS (RP-0 §5) over the body's SHA-256 (hex) and the
  time, `{"sha256": "…", "time": 1794326500}`, signed by a key this post office holds for the
  sending post office (RP-1 §7.5): the sending post office over the Internet. A `time` more than
  600 seconds off this post office's clock is refused `time-skew`. Such a post office hands in only
  its own users' mail: a message whose proof's credential was issued for another domain is
  `not-authorized`.

For each message, in order, it checks, and refuses at the first failure: the proof, as RP-7 §3.3
steps 1 to 3 say (the path's last callsign the caller; with a JWS, any path of at most 8
callsigns); that the air form decodes (RP-2 §3), `malformed`; that its content ID is in the
statement and its `from` is the statement's address, `not-authorized`; that its `to` or `cc` names
an account of this post office, `refused-by-policy`. Then it delivers it to those accounts alone,
as mail that came in by email (RP-6 §4), and files it once: a content ID it has delivered before,
by either road, is answered `duplicate`. It answers one result per message, as in §5.4:

```json
{"results": [{"id": "a3f9…", "status": "accepted"}]}
```

---

## 6. Client endpoints

### 6.1 `POST /enroll`: a new device

No token. A new device enrolls with an enrollment code or with a device grant (§6.10).

**With a code.** The post office's operator gives the user a one-time **enrollment code** (by its
website, by email, in person), once the user has shown they hold the callsign (RP-1 §1). The
client generates a device key and sends:

```json
{"address": "facundo@radiopost.org", "operator": "KK4ODA", "code": "7Q4F-AZ9K",
 "device": "Hk3sW…", "signature": "…"}
```

`signature` is the new device key's signature with context `RadioPost-api-enroll-v1` over the UTF-8 bytes
of the code followed by those of the base URL: it proves the client holds the key. The post office
checks the code and the operator (a code that is unknown, used, or for another account or
operator: `403` `not-authorized`) and the signature (`422` `signature-invalid`), and answers
`{"credential": "gqNk…"}`. The code is then used: only an enrollment that succeeds uses it, so a
refused attempt (a typing error in the callsign) leaves it good until it expires.

**With a grant.** The client sends the grant as its text in place of the code:

```json
{"grant": "gqVkAQJZAX2EQ6MBJgRE…", "device": "Hk3sW…", "signature": "…"}
```

`signature` is as with a code, over the UTF-8 bytes of the grant's text followed by those of the
base URL. `address` and `operator` may be left out: the grant's credential names them. A body with
both `code` and `grant` is `400` `malformed`. The post office checks, in this order:

1. `grant`, `device` and `signature` are there, the device key is 32 bytes, and the grant has
   §6.10's form. Otherwise `400` `malformed`.
2. It takes grants (§4.1 `device_grants`). Otherwise `403` `refused-by-policy`.
3. The grant's credential, as RP-1 §5 checks it at the post office's clock. Otherwise its error:
   `credential-invalid`, `credential-expired`, `credential-revoked` or `unknown-post-office`, each
   `422`.
4. The credential is one the post office issued (its address at one of its domains), without the
   `gateway` flag, and the grant names its base URL. Otherwise `403` `not-authorized`.
5. The grant's signature, by the credential's device key. Otherwise `422` `signature-invalid`.
6. The grant has not expired, does not expire more than an hour after the post office's clock,
   and has not been used. Otherwise `403` `not-authorized`.
7. `address` and `operator`, when the body has them, are the credential's (the address compared
   as RP-0 §6.2 says). Otherwise `403` `not-authorized`.
8. The new device's signature. Otherwise `422` `signature-invalid`.

It answers `{"credential": "gqNk…"}`: a credential for the new device key with the granting
credential's address, operator and flags. The grant is then used. As with a code, a refused
attempt leaves it good until it expires.

### 6.2 `POST /credentials`: renewal

With a token (§3) from the current credential, a client's or a gateway's. Body `{}`. Answers `200`
`{"credential": "gqNk…"}`: a new credential with the same address, operator, device key and flags,
the post office's next serial, issued now and expiring as RP-1 §4.2 says, signed with its current
key.

* The credential the token came from stays valid until it expires. The post office keeps the
  serials of every credential it issued for a device key, so that revoking the device revokes
  them all (RP-1 §8).
* A credential that is expired or revoked cannot log in (§3.2), so it cannot be renewed: the device
  enrolls again (§6.1), with a new code or a grant from another of the account's devices. A new
  device enrolls too. The exceptions log in for renewal alone (§3.2): a credential expired less
  than 30 days ago, which its holder SHOULD renew at its first contact, and a credential revoked
  only because the post office revoked the key that signed it: a client that finds its
  credential's key withdrawn (no longer among the keys it follows, RP-1 §7.3, or named in the
  revocation list's `kids`) SHOULD renew at once, not wait for the credential's last month.
* By radio, a client asks with `renew` in `HELLO`'s caps (RP-3 §5.1), the gateway passes `renew` on
  (§5.2), and the post office answers in `credential` as here.

### 6.3 `GET /settings`, `PUT /settings`

```json
{"usual_gateways": ["KK4ODA-1", "N2CALL-5"],
 "auto_bytes": 1000,
 "attach_bytes": 16384,
 "radio_skips_read": true}
```

| Member | Meaning |
|---|---|
| `usual_gateways` | Where copies are placed ahead (§5.8): callsigns of gateways registered with this post office or with another it knows (§4.4). |
| `auto_bytes` | A default for the client's `auto` (RP-3 §5.1). |
| `attach_bytes` | Mail from the Internet carries its attachments up to this air-form size; above it they are held (RP-6 §2.4). The post office's default when unset is its own, at most its `max_air_bytes`. |
| `radio_skips_read` | Mail already read in an ordinary mail program is not offered by radio. Default false. |
| `accept_on_send` | Mail the user sends adds its recipients to the accept list (§6.5). Default true. |

`PUT /settings` replaces the settings whole and answers `204`: a member it leaves out takes its
default. To change one member, a client reads the settings, changes it and sends them all.

With `radio_skips_read`, the post office takes a message the user has read in a mail program as
**picked up** (§5.5): it leaves the waiting list and its copies placed ahead are dropped (§5.8).
Hiding it from the list would not be enough: a gateway holding a copy would still offer it while
offline, and the user would pay its air time for mail already read. The post office matches the
mail program's messages to the radio's by `Message-ID` (RP-6 §2.6). It learns what was read when
it can, which may be some time after: it never delays a session (RP-3 §9) to find out, and mail
read meanwhile may still be offered once.

### 6.4 Gateway registration

A licensed user registers a gateway they operate:

* **`POST /gateways`** with a user token: `{"record": {…}, "device": "…", "signature": "…"}`, the
  record as in §4.4 and the gateway's own device key, proved by the gateway key's signature with
  context `RadioPost-api-gateway-v1` over the UTF-8 bytes of the record's callsign followed by
  those of the base URL. The post office checks that the record's `operator` is the
  token's operator (otherwise `403` `not-authorized`) and the signature, and answers `201`
  `{"credential": "…"}` with the `send` and `gateway` flags, the gateway's callsign as
  `operator` and the user's address as `address`.
  Registering a callsign again replaces its record, and issues a new credential. The earlier
  credentials stay valid until they expire.
* **`PUT /gateways/{callsign}`** with a user token: `{"record": {…}}`. It replaces the record of a
  gateway already registered and issues no credential. A gateway's operator uses it when the
  record changes and the gateway's credential need not, as when a scan changes the channels the
  gateway listens on or their `scan_s` (§4.4). The callsign is compared without regard to case
  (RP-0 §6.1), and the post office checks, in this order:

  1. It holds a record for the callsign. Otherwise `404` `unknown-message`.
  2. The body has a `record` whose `callsign` is the path's, compared the same way. Otherwise
     `400` `malformed`.
  3. The token's credential has the held record's `operator` as its `operator`, and so has the
     new record. Otherwise `403` `not-authorized`.

  The post office replaces the record whole, keeps the callsign's spelling as first registered,
  sets `updated`, and answers `204`. The gateway's credentials stay as they are.
* A record registered or updated with `seen` has it ignored: the post office sets `seen` (§4.4).
* **`DELETE /gateways/{callsign}`** with a user token withdraws the registration: the gateway's
  operator takes it off the air, or moves it to another post office. The token's credential has
  the record's `operator` as its `operator`. A post office SHOULD offer it. The post office:

  * removes the record, so its gateway list (§4.4) no longer names the gateway;
  * revokes every credential it issued with the gateway's callsign as `operator` and the
    `gateway` flag (RP-1 §8), which ends their tokens (§3.2);
  * drops the items it placed at the gateway (§5.8) and places nothing more there. No other post
    office does either, once no list names the gateway. The mail itself stays in its users'
    mailboxes. Forward items it placed elsewhere for the gateway as a cut-off gateway (RP-7 §4.1)
    are dropped, as when the gateway polls again;
  * drops its status report (§5.9), so the status list (§4.6) no longer names it.

  It answers `200`:

  ```json
  {"callsign": "KK4ODA-1", "revoked": [1051]}
  ```

  `revoked` is the serials revoked. The callsign is compared without regard to case (RP-0 §6.1). A
  callsign the post office holds no record for is `404` `unknown-message`; a token whose
  credential has another `operator`, `403` `not-authorized`.

A gateway is registered with one post office at a time: a callsign in two lists is ambiguous
wherever neither is the reader's home (§4.4). To move a gateway, its operator withdraws it before
registering it with the other post office. A gateway reports the sessions it holds (§5.6) before
its registration is withdrawn: with its credential revoked, it can hand nothing in.

A post office that implements an earlier version of this document may answer a withdrawal `404`
`unknown-message` and keep the record. A gateway that meets a `404` looks for its callsign in the
post office's gateway list (§4.4) before it forgets the registration, and asks the post office's
operators (§7.7) when the list still names it.

A post office of a version before 1.10.0 answers an update `404` `unknown-message` too. A gateway
that meets a `404` for an update looks for its callsign in the gateway list: a list that names it
says the post office takes no updates, and the gateway registers again with `POST /gateways`; a
list that does not says the registration was withdrawn, and the gateway does not register again
by itself.

### 6.5 The accept list

| Request | Does |
|---|---|
| `GET /accept-list` | `200` `{"entries": ["maria@example.com", "@redcross.example"]}`: addresses, or whole domains written `@domain`. |
| `POST /accept-list` | `{"add": […], "remove": […]}`. Answers `200` with the list as it now stands. |

* Entries are written in lowercase, and keep the order they were added in. One already there is
  not added again; removing one that is not there changes nothing. `add` is applied first, then
  `remove`.
* An entry that is neither an address nor `@domain` is answered `400` `malformed`, and nothing
  changes.
* A role mailbox has one list, which every operator's token reads and changes.
* When the post office accepts a message the user sent (§5.4, §5.6, §6.6), it adds each `to` and
  `cc` address the list does not already match (RP-6 §2.2), unless the user's `accept_on_send` is
  false (§6.3). The same for mail the user sends from a mail program, signed in to the post
  office's mail server (RP-6 §2.6): each recipient of the submission, `Bcc` included, since the
  user wrote to them all.

How the accept list is used at the door is RP-6's.

### 6.6 `POST /direct`: station-to-station mail

Mail two users exchange station to station (RP-3 §10) reaches no post office on the air. Each
client reports those sessions to its own post office when it has the Internet, oldest first, so
that its mailbox and sent mail agree with what crossed the air, and the message reaches its other
recipients:

```json
{"sessions": [{
  "started": 1794249647, "role": "caller",
  "mine":   {"statement": "pgF1…", "signature": "XT2U…", "credential": "hFgj…"},
  "theirs": {"statement": "pgF2…", "signature": "8kq1…", "credential": "hFgk…"},
  "sent":     [{"id": "haxmp4foh4557vtwhzlq", "air": "AKcB…"}],
  "received": [{"id": "bnidnck4opwdqyelsa4a", "air": "AKYB…"}]
}]}
```

* `started`: the station called's clock when the session started (its `WELCOME` `time`).
* `role`: `caller` or `called`, this user's part.
* `mine`, `theirs`: each station's proof (RP-1 §6.4): the caller's statement as its `HELLO` gave it,
  or in challenge form when the station called asked for one (RP-3 §5.3), and the station called's
  as RP-1 §6.5 builds it, each with its signature and credential, base64url.
* `nonce`: the caller's `HELLO` nonce, base64url, when the caller's statement is in challenge form
  and so holds none. The station called's statement carries it.
* `sent`: the messages this user handed over and the other station listed `complete`.
* `received`: the messages this user received and listed `complete`.

The post office checks each session in this order and, at the first failure, answers it
`{"code", "name"}` and takes nothing of it:

1. Both proofs decode, `role` is one of the two, and a caller's statement in challenge form comes
   with an 8-byte `nonce`. Otherwise `malformed`.
2. `mine`'s credential (RP-1 §5) as it was at `started`, with `send` if `sent` is not empty and
   `receive` if `received` is not empty; then `theirs`', with `send` if `received` is not empty.
3. `mine`'s credential is for the token's account, an account of this post office. Otherwise
   `not-authorized`.
4. The statements, as RP-1 §6.3 checks a statement relayed later: the caller's with the station
   called as the station it names and `time` against `started`, or in challenge form with no
   `time`, its challenge taken as the station called's; the station called's with the caller as
   the station it names and the caller's nonce (RP-1 §6.5), its statement's or `nonce`.

Then, one result per message, `sent` first, each in the order given:

* A sent message must be in `mine`'s statement and from its address, and a received one in
  `theirs`' and from its address, addressed (`to` or `cc`) to this user, the addresses compared as
  RP-0 §6.2 says. Otherwise it is refused, `not-authorized`, as in §5.4.
* **Sent:** refused, `not-authorized`, when it names a list the user may not write to (§5.4);
  otherwise taken as mail the user sent (§5.4; the accept list fills as §6.5 says, a list's members
  get it as §6.9 says), and sent on to every recipient but the other station's account (RP-0
  §6.2), which has it: `{"id", "status": "accepted",
  "sent_on": [...]}`, or `duplicate` when the post office already had it.
* **Received:** filed in the user's mailbox with the next serial, already picked up, so no gateway
  offers it again: `{"id", "status": "accepted", "serial"}`, or `duplicate` when the mailbox holds
  it.

The answer is `{"sessions": [...]}`, one entry per session, in order. Sending the same report again
changes nothing: every message is a `duplicate`.

### 6.7 Applications

Someone with a licence and no account asks for one, from a new device, and waits for the post
office's operators to decide (§7.3). Nobody has to send them a code first. A post office takes
applications only when its info document says `"applications": "open"` (§4.1).

**Automatic approval.** A post office whose info document also says `"approval": "automatic"` is a
test post office: it approves every application that passes the checks below as it arrives, with
`send` and `receive`, as §7.3's `approve` does, and nobody looks at the callsign. It answers `202`
with the application as `GET /applications/{id}` gives it once approved, `status` `approved` and
`credential`. Such a post office holds no evidence that its users hold their callsigns (RP-1 §1),
so its credentials prove nothing about a licence: it MUST NOT publish its API in DNS (RP-1 §7.1),
other post offices SHOULD NOT know it (RP-1 §7.5), and its mail SHOULD NOT leave it by email
(RP-6). It is for trying clients: one made for a test and thrown away applies for an address of its
own and has a credential at once.

**`POST /applications`**, no token:

```json
{"address": "jose@radiopost.org", "operator": "KJ4ABC", "name": "José Pérez",
 "contact": "jose.perez@example.net", "device": "Hk3sW…", "signature": "…"}
```

| Member | Meaning |
|---|---|
| `address` | The account asked for, in lowercase: a local part of letters, digits, `.`, `-` and `_` (RP-0 §6.2), at a domain the post office serves. |
| `operator` | The applicant's callsign as licensed: a base callsign (RP-0 §6.1), with no prefix, suffix or SSID, in uppercase. |
| `name` | The name the licence is in, 1 to 64 characters, for the operators' check; it becomes the account's display name (RP-6 §3.1). |
| `contact` | An email address the post office may write to about the application. |
| `device` | The new device's public key. |
| `signature` | The device key's signature with context `RadioPost-api-apply-v1` over the UTF-8 bytes of `address`, a line feed (`0x0A`), `operator`, a line feed, then the base URL. It proves the applicant holds the key the credential will be issued for. |

The post office checks, in this order:

1. Every member is there and of the form above. Otherwise `400` `malformed`.
2. It takes applications, and `address` is at one of its domains. Otherwise `403`
   `refused-by-policy`.
3. `operator` is not the callsign of one of its operators. Otherwise `403` `refused-by-policy` with
   `operates` (§7.1).
4. `address` is not an account already, nor asked for by an application still pending. Otherwise
   `409` `already-have`.
5. The signature. Otherwise `422` `signature-invalid`.

It answers `202`:

```json
{"application": "ap_Qm9vZ2xl…", "status": "pending", "expires": 1796918400}
```

or, with automatic approval:

```json
{"application": "ap_Qm9vZ2xl…", "status": "approved", "credential": "gqNk…"}
```

`application` is the application's ID: `ap_` and 16 random bytes in base64url, which only the
applicant is given. `expires` is when a pending application is forgotten, at least 14 days on.

**`GET /applications/{id}`**, no token: where the application stands.

| `status` | Also | Means |
|---|---|---|
| `pending` | `expires` | Not decided yet. |
| `approved` | `credential` | The account is made and the credential issued, for the application's device key, with the flags the operator chose (§7.3). The applicant's client takes it as from an enrollment (§6.1). A post office with automatic approval answers so from the start. |
| `declined` | `text` | Refused; `text` says why, for the applicant. |
| `postcard` | | The operator sends an enrollment code by post to the address on the licence. The applicant enrolls with it (§6.1), from this device or another. |

An unknown ID, or one the post office has forgotten, is `404` `unknown-message`. A decided
application is answered for at least 7 days after the decision.

### 6.8 `PUT /forms/{fingerprint}`

A client hands in a template its user's forms use, so that the post office can write those forms
into email (RP-6 §3.1) and serve the template to others (§4.7):

```json
{"template": "o2FuGJ…"}
```

The post office checks that `template` is base64url of at most 65 536 bytes (`413` `too-large`
past that), and that those bytes are deterministic CBOR (RP-0 §4.1) holding a template that keeps RP-2
§8.1's rules, with no key §8.1 does not define, and whose fingerprint is the one in the path:
anything else is `400` `malformed`. It keeps the template and answers `200`:

```json
{"fingerprint": "c071db80be8d9501"}
```

It answers the same when it held the template already, a published one included. A post office
MAY refuse to keep more of an account's templates with `507` `quota-exceeded`. As on every client
endpoint, a gateway's token is `403` `not-authorized` (§2).

A client SHOULD hand in a template that is not published when a message it sends uses it, as soon
as it can reach its post office: until then, the email of that message shows the form's values by
number (RP-2 §8.4).

### 6.9 Lists

A post office MAY hold **lists**: addresses at its domains whose mail goes to their members. A
list is no account: it holds no credential and no mailbox here, and its address at the mail
server keeps nothing (RP-6 §2.7). Its operators make and remove lists (§7.8); a list's owners keep
it. Each list has:

| Member | Type | Meaning |
|---|---|---|
| `address` | text | The list's address, at one of the post office's domains. |
| `name` | text | What clients show for it. May be empty. |
| `owners` | array of text | Addresses that may change the list. At least one. |
| `senders` | array of text | Addresses that may write to it (§5.4) and see who has its mail. |
| `members` | array of text | Addresses its mail goes to: accounts of this post office, or any other address. |
| `gateways` | array of text | Callsigns of gateways its mail is held at for every member that is an account here (§5.8). |

Addresses are written in lowercase (RP-0 §6.2) and callsigns in capitals (RP-0 §6.1), each once,
in the order given. A list has at most 1 000 members, and at most 100 owners, senders and gateways
each.

**Mail to a list.** When the post office takes a message from one of a list's senders whose `to` or
`cc` names the list (§5.4, §5.6, §6.6), it handles the message as if it named each member: into the
mailbox of each member that is one of its accounts, with a serial there of its own (RP-3 §6.2),
and on to each other member as it sends mail on (RP-6 §3). Each member gets it once, however many
of its addresses and lists name them, and the sender gets no copy. The list's own address takes
nothing. A message from anyone else that names the list is refused (§5.4). Email to a list, from
the Internet or from a mail program, is RP-6 §2.7's.

**`GET /lists`** answers the lists that name the token's account in any of their sets, in the order
of their addresses:

```json
{"lists": [
  {"address": "dkares@radiopost.org", "name": "DeKalb ARES members",
   "roles": ["owner", "sender", "member"],
   "owners": ["n4rar@radiopost.org"],
   "senders": ["n4rar@radiopost.org", "w4tga@radiopost.org"],
   "members": ["facundo@radiopost.org", "n4rar@radiopost.org", "ruth@hampost.org"],
   "gateways": ["N2CALL-5"]},
  {"address": "nets@radiopost.org", "name": "Net control", "roles": ["member"]}
]}
```

`roles` names the sets the account is in: `owner`, `sender`, `member`, in that order. An owner or a
sender sees the list whole; a member alone sees its address, name and `roles`.

**`PUT /lists/{address}`**, by an owner, replaces `name`, `owners`, `senders`, `members` and
`gateways` whole, as `PUT /settings` replaces the settings (§6.3), and answers `200` with the list
as `GET /lists` gives it:

```json
{"name": "DeKalb ARES members",
 "owners": ["n4rar@radiopost.org"],
 "senders": ["n4rar@radiopost.org", "w4tga@radiopost.org"],
 "members": ["facundo@radiopost.org", "n4rar@radiopost.org", "ruth@hampost.org"],
 "gateways": ["N2CALL-5"]}
```

It writes each address in lowercase and each callsign in capitals, and keeps each once. It answers
`404` `unknown-message` for a list it does not hold, `403` `not-authorized` when the token's account
is not an owner, `400` `malformed` when a member is missing or of another type, an address is not
one (§6.5's form, without `@domain`), a callsign is not one (RP-0 §6.1) or `owners` is empty, and
`413` `too-large` past the limits above. A refused request changes nothing.

**`GET /lists/{address}/messages`**, by a sender or an owner: the list's messages the post office
took in the last 30 days, newest first, and how far each has got:

```json
{"messages": [
  {"id": "5b0e…", "from": "n4rar@radiopost.org", "subject": "Deployment: Condition 3-B",
   "taken": 1794300000,
   "members": [
     {"address": "facundo@radiopost.org", "state": "picked", "at": 1794300900},
     {"address": "w4tga@radiopost.org", "state": "waiting"},
     {"address": "ruth@hampost.org", "state": "sent-on"}]}
]}
```

`taken` is when the post office took the message. `members` are those it went to, in the list's
order then, the sender left out. A member's `state` is `picked` (picked up, from the post office,
a copy or a cut-off gateway's local delivery: §5.5, §5.6), with `at`, when the post office learned
it; `waiting`; or `sent-on`, for a member that is not one of its accounts, which it sent the message
on to and knows nothing more of. It answers `404` `unknown-message` for a list it does not hold, and
`403` `not-authorized` to anyone but a sender or an owner.

A gateway's token is `403` `not-authorized` on these, as on every client endpoint (§2). A post
office that holds no lists answers `GET /lists` with an empty `lists`.

### 6.10 Device grants

A **device grant** lets a device that holds an account's credential add another device to the
account, with no operator in the loop and no request of its own: the enrolled device signs the
grant, the user carries it to the new device (copied, pasted, or as a QR code), and the new device
enrolls with it (§6.1). Each grant is good for one enrollment, for an hour at most. A post office
takes grants only when its info document says `"device_grants": true` (§4.1).

A grant is the deterministic CBOR (RP-0 §4.1) of an array of two items, the grant's body and its
signature, written in base64url (RP-0 §4.2) as its text. The body is a map:

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `v` | uint | 1. |
| 2 | `credential` | bstr | The granting device's credential (RP-1 §4), whole. |
| 3 | `id` | bstr | 16 random bytes, which tell this grant from any other. |
| 4 | `expires` | uint | When the grant stops being good, in Unix seconds: at most an hour after it is made. |
| 5 | `base_url` | tstr | The base URL (§1) of the post office that issued the credential. |

The signature is the granting device key's, with context `RadioPost-device-grant-v1`, over the
deterministic CBOR of the body. A grant with another member, a key out of place, a type that is not
the table's, or an encoding that is not deterministic is malformed.

* The new device's credential has the granting credential's address, operator and flags. A device
  that receives only grants a device that receives only. A gateway's credential grants nothing.
* A grant is a bearer secret for the hour it lasts: whoever holds it can add a device to the
  account. A client shows it only when the user asks, makes it last no longer than the user needs
  (ten minutes is enough to move it between two screens), and forgets it once shown.
* The post office remembers each grant used, by `id`, until it expires.
* A grant from an operator's device makes another device with the operator endpoints (§7.1), as a
  code for the operator's own account does.
* The operators see which device granted which (§7.4) and revoke devices as before (§7.6).
  Revoking a device ends the grants it made that have not been used. It does not revoke the
  devices it added: each is revoked by its own key.

### 6.11 Applications by radio

A station with no Internet applies through a gateway it can call (RP-3 §5.11). The gateway passes
the application on with its own token.

**`POST /radio-applications`**, with a gateway's token:

```json
{"as": "N7CALL", "address": "ruth@radiopost.org", "operator": "N7CALL", "name": "Ruth Bell",
 "device": "K_W1ESyBU_w6…", "signature": "…"}
```

The members are `APPLY`'s (RP-3 §5.11), bytes in base64url: `as`, `address`, `operator`, `name`,
`device`, `signature`, and `tag` when the applicant has a code. There is no `contact`: nothing on
the air carries one. The post office checks, in this order:

1. Every member is there and of the form of §6.7 or RP-3 §5.11, `name` only when there is no
   `tag`, and no `contact`. Otherwise `400` `malformed`. A token that is not a gateway's is `403`
   `not-authorized` before any of this (§3).
2. With a `tag`: one of its codes not yet expired, for this `address` and `operator`, gives this
   tag (below). Otherwise `403` `not-authorized`. That code is then used, whatever the next checks
   find.
3. Without a `tag`: §6.7's checks 2 to 4, in their order.
4. The signature, `APPLY`'s, with the gateway's callsign from the token's credential as `gateway`.
   Otherwise `422` `signature-invalid`.

It answers `202` as §6.7 does. Without a `tag` the application waits for the operators, or is
approved at once with automatic approval. With one it is approved at once, as an enrollment with
the code would be (§6.1): the code's flags, an account that already exists given another device,
whether or not applications are open. `GET /applications/{id}` answers for it as for any other.

**The code's tag** is the first 16 bytes of HMAC-SHA256 keyed with the code (its UTF-8 bytes, in
capitals, the hyphen kept), over the context `RadioPost-apply-code-v1`, one zero byte, then the
device key, the UTF-8 bytes of `address`, a line feed and `operator`:

```
tag = HMAC-SHA256(code, "RadioPost-apply-code-v1" || 0x00 || device || address || 0x0A || operator)[0..16]
```

**Why a code is used at the first sight of its tag:** the tag is heard on the air beside the device
key and the address, so a listener with a fast computer can find an eight-character code from it
offline. By then the code is used. Their own device key gives another tag, which no code matches.

**The operators see it.** In §7.3's list an application made this way has `"by_radio"`, the
gateway's callsign, and `"as"`, the applicant's callsign on the air, and no `contact`.

### 6.12 Copies held at another post office

A post office may have copies of its users' recent mail kept at another, independent post office:
the **holder**. A user whose post office cannot be reached reads them there with the credential
they already have. The copies are sealed to the user's devices, so the holder keeps them without
being able to read them ([design 14](../docs/design/14-held-copies.md)). Both parts are optional:
a post office that offers neither answers these paths `404`.

**Who takes part.** The home post office's operators name one holder. Each user chooses for
themselves (below). The holder's operators set a total room in megabytes, which gives room for
`total ÷ 50` accounts. Each post office knows the other as a known post office (RP-1 §7.5), and a
domain whose trust list holds no key takes no part.

**`GET /held-copies`**, with a user's token, at the home post office:

```json
{"holder": "hampost.org", "holder_api": "https://po.hampost.org/rp/v1", "on": true,
 "state": "on", "keep_days": 7, "keep_mb": 50, "asked_at": 1798203448}
```

`holder` is null when the operators named none, and `holder_api` is the holder's API as the home
post office knows it. `state` is one of `off` (not chosen), `on` (the holder's last request took
the account), `waiting` (chosen, not yet asked for), `refused` (chosen, past the holder's room)
and `unavailable` (no holder). **`PUT /held-copies`** with `{"on": true}` or `{"on": false}` sets
the user's choice and answers the same document. A user may choose before a holder is named.

**`POST /held-copies/fetch`**, with no token, at the home post office. The holder asks at least
hourly:

```json
{"request": "{\"after\":{\"ana@radiopost.org\":1798199848},\"at\":1798203448,\"holder\":\"hampost.org\",\"home\":\"radiopost.org\",\"room\":10}",
 "signature": "…"}
```

`request` is a JSON object as text: `holder`, `home`, `at` (seconds since 1970), `after` (for each
account, the receipt time of the newest copy the holder keeps), and `room`. `signature` is
Ed25519 by a key of the holder's, base64url, over the context `RadioPost-held-copies-v1` and the
text (RP-0 §5). The home post office checks, in this order:

1. `request` and `signature` are there and of their forms. Otherwise `400` `malformed`.
2. Its operators named `holder`. Otherwise `410` `refused-by-policy`: the holder then deletes
   every copy it keeps for `home`.
3. `home` is one of its domains, `at` is within 600 seconds of its clock, and the signature
   checks with a key it trusts for `holder` that is valid at `at`. Otherwise `403`
   `not-authorized`.

It answers `200`. The accounts are those that chose copies and have a device with a current
credential, the first `room` of them in the order they chose; the rest are `refused`:

```json
{"accounts": ["ana@radiopost.org"], "refused": ["dan@radiopost.org"],
 "devices": {"ana@radiopost.org": ["8a88e3dd…", "e7c4…"]},
 "keep_days": 7, "keep_mb": 50,
 "copies": {"ana@radiopost.org": [{"id": "20b9d4854a80a7e4eeb68ce2", "received": 1798203000,
                                   "bytes": 2411, "sealed": "UkFESU9QT1NULURFVklDRVMtMQo…"}]}}
```

`devices` lists, in hex, the Ed25519 keys of every device with a current credential for the
account that is not revoked. `copies` holds each message received after `after` (all of the last
seven days for an account new to the holder): `id` is the hex of the first 12 bytes of SHA-256 of
its `Message-ID`, `received` its receipt time, `bytes` its size, and `sealed` the email sealed to
those devices (below), in base64url. A mail server that cannot be read is `500` `internal`.
Each refusal is a problem body (§1) whose `detail` says why.

**The holder keeps** each account's copies of the last seven days, at most 50 MB, the newest kept
when there is more. It deletes the copies of an account the answer does not name, and every copy
for `home` at a `410`.

**`GET /held-copies/held`**, with a user's token, at the holder. The user logs in with the
credential their own post office issued (§3), which the holder accepts as a known post office's.
It answers `200` with `home`, `answered_at` (its last answer from the home post office) and
`messages`, the copies as `copies` lists them, oldest first. An account it keeps nothing for, or a
device the last answer did not list, gets `404` `unknown-message`: a device revoked at home reads
nothing after the holder's next request.

**A message sealed to devices** is, in order: the line `RADIOPOST-DEVICES-1` and a line feed; the
number of devices, one byte (1 to 32); for each device the length of its sealed key, two bytes
big-endian, then the key; a nonce, 12 bytes; then the email under ChaCha20-Poly1305 with a fresh
32-byte content key, everything before it as associated data. Each device's sealed key is the
content key sealed to the device's X25519 key: the line `RADIOPOST-BACKUP-2` and a line feed, the
first 8 bytes of SHA-256 of the device's X25519 public key, a fresh X25519 public key (32 bytes),
a nonce (12 bytes) and the content key under ChaCha20-Poly1305, everything before it as
associated data. Its key is HKDF-SHA256 of the X25519 shared secret, salted with the fresh public
key and the device's, with the info `radiopost sealed file 1`. A device's X25519 public key is
the Montgomery form of its Ed25519 public key (RFC 7748 §4.1); its private key is the Ed25519
secret scalar, the first 32 bytes of SHA-512 of the seed, clamped (RFC 8032 §5.1.5).

### 6.13 Role mailboxes

A **role mailbox** is an account whose credentials carry the `role` flag, one for each operator who
may use it (RP-1 §4.1), such as `shelter3@` with a credential for each volunteer at the shelter. A
post office MAY let **trustees** keep its volunteers: accounts its operators name for the role
mailbox (§7.9). A trustee makes a code for a volunteer's callsign and revokes a volunteer's
credentials, with no operator in the loop. A trustee changes nothing else: not the trustees, not a
credential's flags, not the account's settings.

A token may use these endpoints when its credential:

* is for an account at one of the post office's own domains, so that the post office issued it;
* is for an account the operators named as a trustee of the role mailbox in the path;
* does not have the `gateway` flag.

**`GET /roles`** answers the role mailboxes whose trustees name the token's account, in the order of
their addresses:

```json
{"roles": [
  {"address": "shelter3@radiopost.org", "name": "Shelter 3",
   "trustees": ["jose@radiopost.org"],
   "credentials": [{"serial": 1080, "operator": "N6CALL", "device": "Vb2qE…", "flags": 7,
                    "expires": 1802400000, "revoked": false}],
   "codes": [{"operator": "N7CALL", "expires": 1794931200}]}
]}
```

`name` is the account's display name, when it has one. `credentials` are those the post office
issued for the account that have not expired, by serial, as §7.4 gives them; `codes` are its
enrollment codes neither used nor expired, without the code itself, which only the answer that made
it shows. A post office that names no trustees answers with an empty `roles`.

**`POST /roles/{address}/codes`** `{"operator": "N7CALL"}` makes an enrollment code (§6.1) for the
role mailbox and that callsign, with the flags `send`, `receive` and `role`, and answers `200` as
§7.5 does:

```json
{"code": "7Q4F-AZ9K", "address": "shelter3@radiopost.org", "operator": "N7CALL", "flags": 7,
 "expires": 1794931200}
```

**`POST /roles/{address}/revoke`** `{"operator": "N6CALL"}` revokes every credential the post office
issued for the role mailbox that names that callsign (RP-1 §8), ends their tokens, and drops the
role mailbox's codes for it neither used nor expired. It answers `200` `{"revoked": [1080]}`, the
serials, empty when there were none. Other credentials of the same device, for other accounts, stay.

Both write the callsign in capitals. They answer `404` `unknown-message` for an address that names
no trustees here, `403` `not-authorized` when the token's account is not one of them, and `400`
`malformed` when `operator` is missing or not a callsign (RP-0 §6.1). A callsign that is one of the
post office's operators' (§7.1) is `403` `refused-by-policy` with `operates`, for a code and for a
revocation alike: a trustee neither makes an operator nor takes a role mailbox from one. A refused
request changes nothing.

---

## 7. Operator endpoints

A post office MAY offer these. They let its operators run it from a client, over the API, with the
credential they already hold: decide applications, see the accounts, make enrollment codes, revoke
devices and make lists.

### 7.1 Who may

A post office names the callsigns that operate it: at least its info document's `operator`
(§4.1). A token may use the endpoints of this section when its credential:

* is for an account at one of the post office's own domains, so that the post office issued it;
* has the callsign of one of its operators as `operator`;
* does not have the `gateway` flag.

Any other token is answered `403` `not-authorized`; no token, `401`. A post office that does not
offer them answers `404` `unknown-message`. The login says which tokens may (§3.2).

**Who may become one.** Any credential the post office issues naming an operator's callsign gives
its holder these endpoints, so it issues one only on purpose. It refuses an application that names
one (§6.7), refuses to approve such an application or send it a postcard (§7.3), and makes a code
that names one for anyone but the operator asking only when they say so with `operates` (§7.5). An
operator adds their own devices with a code or a grant (§6.10). Each of these refusals is `403` `refused-by-policy`
with one more member, `operates`, the callsign:

```json
{"type": "about:blank", "title": "Refused by policy", "status": 403,
 "code": 13, "name": "refused-by-policy", "operates": "KK4ODA"}
```

### 7.2 `GET /office/status`

```json
{"accounts": 41, "applications": 2, "codes": 1, "sessions": 1}
```

How many accounts, pending applications, enrollment codes neither used nor expired, and sessions
open. A post office MAY add members of its own, such as the mail waiting to go on by email (RP-6)
or how its own checks stand: a client shows them or ignores them.

### 7.3 Applications

**`GET /office/applications`**: every application the post office keeps (§6.7), in the order
received:

```json
{"applications": [
  {"application": "ap_Qm9vZ2xl…", "status": "pending", "address": "jose@radiopost.org",
   "operator": "KJ4ABC", "name": "José Pérez", "contact": "jose.perez@example.net",
   "device": "Hk3sW…", "received": 1794326400, "expires": 1796918400}
]}
```

An application heard by radio has `by_radio` and `as` (§6.11), and no `contact`. A decided entry has `decided`, the time, and what the decision gave: `flags` when approved, `text`
when declined, `code` and `code_expires` when sent by postcard. A post office MAY add members of
its own, such as what it found of the callsign in a licence database; a client shows them or
ignores them.

**`POST /office/applications/{id}`** decides a pending application:

| Body | Does |
|---|---|
| `{"decision": "approve", "flags": ["send", "receive"]}` | Makes the account and issues its credential (RP-1 §4) for the application's device key, with these flags: any of `send`, `receive` and `role` (RP-1 §4.1); without `flags`, `send` and `receive`. The application's `name` becomes the account's display name. |
| `{"decision": "decline", "text": "…"}` | Refuses it; `text` is for the applicant. |
| `{"decision": "postcard"}` | Makes an enrollment code for the application's account and callsign, with `send` and `receive`, good for at least 30 days, to be sent by post to the address on the licence. |

It answers `200` with the application's entry as `GET /office/applications` lists it. An unknown
ID is `404` `unknown-message`; another decision, a flag that is not one of the three, or a body
without `decision`, `400` `malformed`. An application already decided, or one whose address has
become an account since, is `409` `already-have`, and nothing changes. An application whose
callsign has become an operator's since it arrived can only be declined: `approve` and `postcard`
are `403` `refused-by-policy` with `operates` (§7.1).

### 7.4 `GET /office/accounts`

```json
{"accounts": [
  {"address": "facundo@radiopost.org", "name": "Facundo", "waiting": 3,
   "credentials": [{"serial": 1042, "operator": "KK4ODA", "device": "Hk3sW…", "flags": 3,
                    "expires": 1802102400, "revoked": false}]}
]}
```

Every account, by address: its display name when it has one, how many messages wait in its mailbox
for a gateway, and the credentials the post office issued for it that have not expired. A
credential issued for a device grant (§6.10) has `granted_by`, the serial of the credential the
grant carried:

```json
{"serial": 1051, "operator": "KK4ODA", "device": "Qw8rT…", "flags": 3,
 "expires": 1802102500, "revoked": false, "granted_by": 1042}
```

An account with trustees (§7.9) has `trustees`, their addresses.

### 7.5 `POST /office/codes`

`{"address": "ana@radiopost.org", "operator": "N2CALL", "flags": ["send", "receive"], "name": "Ana"}`
makes an enrollment code (§6.1) for an account, a new one or one that exists (a new device). `flags`
and `name` are optional, as in §7.3. The post office writes the address in lowercase (RP-0 §6.2),
in the code, the answer and the credential issued with it. Answers `200`:

```json
{"code": "7Q4F-AZ9K", "address": "ana@radiopost.org", "operator": "N2CALL", "flags": 3,
 "expires": 1794931200}
```

A code that names one of the operators' callsigns gives the operator endpoints to whoever enrolls
with it (§7.1), and its answer has `"operates": true`. Unless it is for the account and callsign of
the token's own credential (a new device of the operator asking), the post office makes such a code
only when the body has `"operates": true`; otherwise it answers `403` `refused-by-policy` with
`operates` (§7.1), and an operator's client asks them before sending the request again.

An address that is not at one of its domains, or a member of the wrong form (`operates` other than
`true` or `false` included), is `400` `malformed`.

### 7.6 `POST /office/revoke`

`{"device": "Hk3sW…"}` revokes every credential the post office issued for a device key (RP-1 §8),
as when a device is lost, and ends their tokens. Answers `200` `{"revoked": [1042, 1077]}`, the
serials. A device key that is not 32 bytes is `400` `malformed`.

### 7.7 `DELETE /office/gateways/{callsign}`

Withdraws a gateway's registration as its operator's withdrawal does (§6.4), whoever registered
it: for a gateway registered by mistake, or one whose operator can no longer reach it. Answers
`200` `{"callsign": "KK4ODA-1", "revoked": [1051]}` as §6.4 does. A callsign the post office holds
no record for is `404` `unknown-message`.


### 7.8 Lists

The post office's lists (§6.9), made, changed and removed by its operators, whoever the lists'
owners are:

| Request | Does |
|---|---|
| `GET /office/lists` | `200` `{"lists": [...]}`: every list whole, as §6.9's `GET /lists` gives an owner's, without `roles`, in the order of their addresses. |
| `POST /office/lists` | `{"address", "name", "owners"}` makes a list with no senders, members or gateways, and answers `201` with it. |
| `PUT /office/lists/{address}` | As §6.9's `PUT /lists/{address}`, by any operator. |
| `DELETE /office/lists/{address}` | Removes the list and answers `204`. Mail it already delivered stays; the gateways in its reach get an item that ends it (§5.8). |

`POST /office/lists` writes the address in lowercase. It answers `400` `malformed` when `address`
is not an address at one of the post office's domains, `name` is not text, or `owners` is not a
non-empty array of addresses; and `409` `already-have` when the address is already an account's,
an enrollment code's, or a list's. `PUT` and `DELETE` answer `404` `unknown-message` for a list it
does not hold. A list's address is taken for accounts too: an application for it (§6.7), its
approval or postcard (§7.3) and a code for it (§7.5) are `409` `already-have`, as for an account's.

### 7.9 Trustees

`PUT /office/trustees/{address}` `{"trustees": ["jose@radiopost.org"]}` names the accounts that keep
a role mailbox's volunteers (§6.13), replacing those named before; an empty `trustees` names none.
It writes each address in lowercase, keeps each once, in the order given, and answers `200`
`{"address": "shelter3@radiopost.org", "trustees": ["jose@radiopost.org"]}`. A trustee is an
address at one of the post office's domains, at most 20 of them, and not the role mailbox's own.
It answers `404` `unknown-message` for an address that is no account here, and `400` `malformed`
when `trustees` is missing, not an array, holds something that is not such an address, or holds
more than 20.

### 7.10 Radio links

A radio link carries mail to another post office by radio when the Internet does not. Its
operators set it from the other operator's card:

| Member | Is |
|---|---|
| `domain` | The other post office's domain, which this post office knows (RP-1 §7.5), by DNS or by fingerprint (RP-1 §7.6). |
| `partner` | The other post office's gateway, which answers. |
| `gateway` | This post office's own gateway, registered with it (§6.4), which calls. |
| `dial_hz`, `every_s`, `at_s`, `length_s` | The partner's channel, hertz, and its window (RP-7 §5). |

| Request | Does |
|---|---|
| `GET /office/radio-links` | `200` `{"radio_links": [...], "relayed": [...]}`: each link with `waiting`, the recipients placed for it and not yet handed over, and each message placed (`id`, `to`, `domain`, `gateway`, `partner`, `placed`). |
| `POST /office/radio-links` | A link whole, set by its `domain`: a second for the same domain replaces the first. `{"remove": domain}` removes one. Answers `200` as `GET`. |

It answers `400` `malformed` when `domain` is its own or not known, `partner` is not a callsign,
`gateway` is not registered with it or is the partner, or the window has no dial, or opens outside
its period, or lasts longer than it.

**Internet first.** Mail for a linked domain goes as any mail to another post office does. A
recipient at the domain still waiting to go out 15 minutes after the message was queued, and not
held by an operator, is also placed at the link's gateway in a `relay` item (§5.8). It stays in
the outgoing mail, and the post office goes on trying the Internet: whichever road delivers it
first takes it out of both (§5.8, `POST /copies/relayed`). Only a message that came with its sender's proof goes by radio
(RP-6 §4: one handed in by radio); a list's copy (RP-6 §2.7) or an email from a mail program
does not. The message's other recipients stay where they were. The post office places
a `link` item at the gateway for each link (§5.8), so the gateway knows when to call.

---

## 8. Security considerations *(informative)*

* A gateway can do nothing for a user without that user's fresh signed statement, so a stolen
  gateway token cannot read anyone's mail.
* Tokens are short-lived and bound to a credential; revoking the credential ends the token.
* A post office's stolen signing key lets the thief make credentials. Revoking the key (RP-1 §7.4,
  §8) ends them, and renewal for the credentials it issued (§3.2) spares every user a new code.
  Renewal needs the device's own signature at login and a match in the post office's record of
  what it issued, so a thief who holds the key alone gets nothing, and one who also took the
  post office's state lacks the devices' keys. A server broken into is not trusted with its own
  state: its operators restore a backup made before the break-in, then replace and revoke the
  key, so a record the intruder added is not there. A device the operators revoke is not renewed.
* Everything a gateway hands in carries the user's statement, so a post office can always say which
  account sent a message and through which gateway (RP-1 §6.4).
* Enrollment codes are one-time and SHOULD expire within days; one sent by post, within weeks.
* A device grant (§6.10) adds a device to an account on the say of a device the account already
  has, so whoever holds one of an account's devices can add more: no more than the device could
  already do with the account's mail. A grant is one-time and lasts an hour at most, and it names
  the post office it is for. It moves no account and no callsign: the new device's credential says
  what the granting one said. A post office that wants every device seen by an operator turns
  grants off (§4.1), and its users then ask for codes as before. A stolen device's grants end when
  it is revoked; the devices it added before are listed with `granted_by` and revoked one by one.
* A post office with automatic approval (§6.7) issues a credential for any callsign typed. Its
  credentials are worth nothing outside a test, which is why it is published nowhere and known to
  no other post office.
* An application proves only that the applicant holds a device key. Whether they hold the callsign
  is for the operators to establish before approving (RP-1 §1): a licence database shows that a
  callsign exists and in whose name, which anyone can read, so it is evidence, not proof. A
  credential lets its holder's mail be taken as a licensee's (RP-6 §5.1).
* The operator endpoints can make accounts and revoke devices. Only a credential the post office
  issued itself can use them, so another post office cannot issue one that does.
* They go by callsign, not by account: whoever holds a credential naming an operator's callsign
  holds them. Anyone may apply naming any callsign, and the licence database would show an
  operator's callsign as real, so an application naming one is refused rather than left to an
  operator's attention, and a code naming one for someone else's address is made only when asked
  for in so many words (§7.1).
* A gateway's registration is updated or withdrawn by its operator, withdrawn by the post
  office's operators too, and never by the gateway's own credential (§6.4, §7.7): a stolen gateway
  key can neither change the channels its users are told to call nor take a gateway off their
  lists. Withdrawing it revokes its credentials, so a gateway its post office no
  longer lists cannot go on logging in and carrying sessions as that post office's gateway.
* A gateway's status (§4.6) is what the gateway said, signed by its post office as said, not
  checked on the air. Only a credential its own post office issued can report it (§5.9), so
  another post office cannot speak for the gateway. It makes public whether the gateway answers
  now, on which of its channels, what keeps it from working fully, and the hour of its last
  session; never who called or what was carried. `reported` and `seen` are to the minute and
  `carried` to the hour, whatever the gateway sent.
* A list's members are told to the gateways in its reach (§5.8), as its mail is: the same
  gateways hold copies of that mail. A list's `GET /lists/{address}/messages` tells its senders
  and owners when each member's copy was picked up. Only a sender may write to a list, and the post office checks `from` against the
  session's statement first (§5.4), so a member cannot reach every other member through it.
* A role mailbox's trustee (§6.13) can give its mail to any licensee, as an operator can, so the
  operators name trustees on purpose. A trustee can neither make anyone an operator nor revoke an
  operator's credential, change the trustees, nor reach another account. Its codes expire as an
  operator's do, and every code and revocation is listed in `GET /roles` and §7.4 for the
  operators to see.
* Copies placed ahead reach a gateway without a user's session, so they go only to the credential
  of the post office that listed the gateway (§5.8). A post office that lists a callsign another
  already lists makes it ambiguous wherever neither is the home, and copies stop there (§4.4): it
  can deny a gateway copies but not collect them, and its own signed list shows what it did.

---

## 9. Test vectors

`vectors/applications-radio.json` (§6.11: an application by radio approved and asked after, a code proved by its tag and enrolled at once, and twelve refusals, a tag heard on the air and sent again with another key among them). `vectors/api-office.json` (§6.7 and §7: an application approved, its credential collected and
used, another declined, one sent by postcard and enrolled with its code; the operator's status,
accounts, codes and revocation; a gateway's registration withdrawn by an operator; and the refusals of
both; a device added with a grant, seen and revoked by the operator, and each refusal of §6.1's
grant checks; a test post office's automatic approval), `vectors/direct.json` (§6.6: session-03 reported by both stations, sent again, refused to a
gateway, and thirteen cases: a caller's statement in challenge form among them), `vectors/api-account.json` (renewal over the Internet and by radio, a gateway's, an expired and a
revoked credential; the accept list read and changed, shared by a role mailbox's operators, filled
by mail sent, and its effect at the door; templates handed in and served, and the refusals of
§4.7 and §6.8), `vectors/api-exchanges.json` (enrollment, a gateway registered, logins, session-01
at the post office, copies placed ahead and dropped, copies at a gateway registered with another
post office and for whose credential, a gateway's registration withdrawn, an offline gateway's
report, a gateway's status reports and the status lists they make, and the failures above),
`vectors/lists.json` (§5.4, §5.8, §6.9 and §7.8: a list made by an operator, kept by its owner,
written to by its senders and refused to a member, its copies at its gateways, its `list` items
placed and ended, who has each message, and the refusals of each endpoint),
`vectors/roles.json` (§6.13 and §7.9: trustees named by an operator, a volunteer's code made, used
and listed, the volunteer revoked, and the refusals of each endpoint),
`vectors/jws.json` (§4), `vectors/gateway-lists.json` (§4.4: a gateway list
read from the home's and every post office it knows) and `vectors/api.json` (the signatures of
§3.2, §6.1, §6.4, §6.7 and §6.10, and a grant's bytes).

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0. |
| 0.2.0 | 2026-11-09 | Login, enrollment and gateway registration each sign under a context of their own; test vectors (`vectors/api.json`). |
| 0.3.0 | 2026-11-09 | A message's air form is made once and served the same every time (§5.3), so that downloads resume across gateways (RP-3 §7). |
| 0.4.0 | 2026-11-09 | The HTTP status of each code, 401 and 403 (§1, §2); login and enrollment failures (§3.2, §6.1); public documents checked by RP-0 §5 and RP-1 §7.2 (§4); the order of a session's checks, `decline` entries, `waiting`'s order (§5.2); unknown serials (§5.3, §5.5); the codes of a refused message (§5.4); a report's answer (§5.6); test vectors. |
| 0.5.0 | 2026-11-09 | `gateway_session` in a session and a report, for RP-6's `Radio-Path` (§5.2, §5.6); the setting `attach_bytes` (§6.3). |
| 0.6.0 | 2026-11-09 | Renewal (§6.2): what a renewed credential holds, gateways renew too (§2), the old one stays valid, a device's serials revoked together, expired or revoked means enrolling again, by radio (§5.2). The accept list (§6.5): `POST`'s answer, lowercase entries in order, `malformed`, one list for a role mailbox, recipients added when mail is sent; the setting `accept_on_send` (§6.3). Test vectors. |
| 0.7.0 | 2026-11-09 | For forwarding (RP-7): `forwarding` windows in a gateway's record (§4.4), routes (§4.5), `path` in a report (§5.6), `forward` items (§5.8). |
| 0.8.0 | 2026-11-09 | §5.6: a report whose path does not end at the reporting gateway is refused, `not-authorized`. |
| 0.9.0 | 2026-11-09 | `local_pickups` in a report (§5.6), for RP-7's local delivery. |
| 0.10.0 | 2026-11-09 | `POST /direct`: a client reports its station-to-station sessions with both proofs; received mail is filed as picked up, sent mail sent on to every recipient but the other station (§6.6); test vectors (§8). |
| 0.11.0 | 2026-11-09 | `third_party` in waiting entries and copies, for RP-6 §5.1 (§5.2, §5.8). |
| 0.11.1 | 2026-11-09 | §6.1: the enrollment code comes once the callsign is shown (RP-1 §1). |
| 0.11.2 | 2026-11-09 | §5.2, §5.6: the examples' content IDs are real ones (RP-0 §6.3) |
| 0.12.0 | 2026-11-10 | §5.2: a statement in challenge form, whose challenge the gateway issued and checked, is taken once; a second time it is `signature-invalid`. Found by building the gateway: no post office could open such a session. Test vectors (`api-exchanges.json`). |
| 0.12.1 | 2026-11-10 | §6.1: a refused enrollment leaves its code good; only one that succeeds uses it. Found by the conformance tester (P-03): the reference used a code at any attempt. Test vectors. |
| 0.13.0 | 2026-11-10 | §5.2: `held` in a waiting entry is set when the message lists held attachments (it had always been false). §5.3: `files`' entries, `ref` in base64url, and its refusals; what is sent is RP-6 §2.5. |
| 0.14.0 | 2026-11-12 | Applications (§6.7): an account asked for from a new device, signed under `RadioPost-api-apply-v1`, and collected once an operator decides; `applications` in the info document (§4.1). Operator endpoints (§7): the post office's operators run it with their own credentials (status, applications, accounts, codes, revocation); `office` in the login's answer (§3.2). Security considerations and test vectors renumbered §8 and §9. Test vectors (`api-office.json`). |
| 0.15.0 | 2026-11-12 | Who may become an operator (§7.1): an application naming an operator's callsign is refused (§6.7) and cannot be approved or sent a postcard (§7.3); a code naming one for anyone but the operator asking needs `operates` (§7.5); each refusal carries `operates`; security considerations (§8); test vectors. |
| 0.16.0 | 2026-11-12 | Gateways across post offices. §4.3: each entry's `api` and keys, one entry per domain. §4.4: a gateway's own post office; a client's gateway list, and the gateways a post office places copies at, come from its home's list and those of the post offices its home knows, checked with their keys; the home's record wins, and a callsign otherwise listed twice is ambiguous; `listed` keeps to the home's. §5.8: copies at gateways registered elsewhere; `placing` in the answer; `wait=0`; items served only to the credential of the post office that listed the gateway; which post offices a gateway polls. §6.3: `usual_gateways` may name them. §2: known post offices are RP-1 §7.5's. A client could list only its own post office's gateways, and a post office placed copies only at the gateways registered with it. Test vectors (`gateway-lists.json`; `api-exchanges.json`'s copies at N1CALL-10; `placing` in every copies answer). |
| 0.17.0 | 2026-11-13 | §4.4: a channel's `modem` comes from RP-0 §9.4's registry, and a reader ignores a channel whose modem it does not know (the list of six had no way to grow and no rule for a name a client did not know); `mode` `USB` or `FM`; on an `FM` channel `dial_hz` is the carrier and `bandwidth_hz` the channel's width. |
| 0.18.0 | 2026-11-13 | §5.3: the post office's air form uses compression 0 or 1, 1 when it gives fewer bytes, never 2 or 3, and the sizes that decide what is held are judged on it. Nothing said which: the air form is made once for every gateway and never sees the caller's `caps`, so a post office using 2 would serve mail some clients cannot read. |
| 0.19.0 | 2026-11-13 | §6.3: `radio_skips_read` takes mail read in a mail program as picked up, so its copies placed ahead are dropped too, learned without delaying a session; default false. It had said only that such mail is not offered, which a post office could meet by hiding it while gateways kept offering its copies. §6.5: mail the user sends from a mail program fills the accept list too, every recipient of the submission (RP-6 §2.6): concept §5.1 promises that writing to someone adds them, and §6.5 named only mail sent by radio; it now names §6.6's station-to-station mail too, which already filled it. |
| 1.0.0 | 2026-11-15 | Stable (D41), with no change to its requirements. |
| 1.1.0 | 2026-11-17 | §4.4: a channel's `scan_s` (a gateway that scans, RP-4 1.1.0 §4.2), a client's call that lasts that long, and a gateway that lists only the channels it listens on (wishlist W50, gap G21). MINOR, announced (RP-0 §8.4): nothing for an implementation to do. |
| 1.2.0 | 2026-11-18 | §6.4: `DELETE /gateways/{callsign}` withdraws a gateway's registration, for the user whose callsign is its `operator`: the record leaves the gateway list, the credentials issued for the gateway are revoked, and the items placed at it are dropped; registering a callsign again replaces its record; a gateway is registered with one post office at a time, reports what it holds before it is withdrawn, and looks in the list after a `404`. §7.7: `DELETE /office/gateways/{callsign}`, the operators' withdrawal. §1: `404` for a gateway not registered. §8: who may withdraw one. 1.0.0 named `DELETE` and said no more, so a gateway registered by mistake could not be taken off (a tester's, at radiopost.org, 2026-11-18). Test vectors (`api-exchanges.json`, `api-office.json`). MINOR, announced (RP-0 §8.4): nothing for an implementation to do. A post office of 1.1.0 answers a withdrawal `404` and keeps the record; one of 1.2.0 SHOULD offer it. |
| 1.3.0 | 2026-11-19 | From RadioPostKit, a second implementation (GitHub issue 8; D43). §1: the base URL signed as the record gives it, with no `/` after it; how a reader reads an error whose `code` it does not know, or an answer with no problem body; `Retry-After` in seconds. §4.4: a record's members and their types; entries sharing an `api` are one post office (the first domain, any entry's keys, every domain left out together); the home's own entry passed over; a callsign a list names twice counts once (the reference and the Rust library had made it ambiguous). §6.3: `PUT /settings` replaces the settings whole. §6.6: a caller's statement in challenge form, with the caller's `nonce`, is taken (no station-to-station session in which the station called asked for a challenge could be reported); addresses compared as RP-0 1.2.0 §6.2 says. Test vectors (`gateway-lists.json`, `direct.json`). MINOR, announced (RP-0 §8.4): `nonce` is a new optional member, and a post office of 1.2.0 refuses such a report `signature-invalid` or `time-skew`. Post offices should take it, and clients send it. |
| 1.4.0 | 2026-11-21 | §4.4: `listens`, when a gateway listens, as windows of RP-7 §5's form, for programs where `hours` is for people; `seen`, set by the post office that serves the list, when the gateway last logged in or polled for copies, to the minute. §6.4: a registered record's `seen` is ignored. From choosing a gateway (the design's §7.2). Test vectors: the example record lists `listens` and the example list `seen`. MINOR, announced (RP-0 §8.4): nothing for an implementation to do; a post office SHOULD set `seen`, and a reader that ignores both loses nothing it had. |
| 1.5.0 | 2026-11-21 | §4.4: `site`, where a gateway's antennas are (`lat`, `lon` at the operator's precision, `agl_m`), and a channel's `station`, how it transmits and receives there (`power_w`, `antenna` from RP-0 1.3.0 §9.6, `agl_m`, `gain_dbi`, `azimuth_deg`), for programs judging a path over the terrain and its link budget each way; what a reader does with a member out of its range. From choosing a gateway (the design's §7.2, Phase 2). Test vectors: `site_cases`, and the example list's second gateway with a site and a VHF channel's station. MINOR, announced (RP-0 §8.4): nothing for an implementation to do; a reader that ignores both loses nothing it had. |
| 1.6.0 | 2026-11-21 | Whether a gateway is on the air. §5.9: `PUT /status`, a gateway's report to its own post office (its `state`, `listening`, `session`, `opening` or `stopped`; whether it listens on each channel; problems named from RP-0 1.4.0 §9.7; the hour its last session ended), taken only from a credential that post office issued for a gateway registered with it; what the post office keeps, to the minute and the hour; `DELETE /status`; reported on change and at least every 5 minutes. §4.6: `GET /gateways/status`, the signed list of its gateways' last reports, and how a reader reads one: current for 15 minutes (RP-7 §4.1's cut-off), an unknown state saying nothing, an unknown problem a problem all the same. §4.4: a status report counts for `seen`. §6.4: a withdrawal drops the report. §8: what a report makes public. For radiopost.org's gateway directory, which could say only that a gateway was registered (the author, 2026-11-20; D45). Test vectors (`api-exchanges.json`, `jws.json`). MINOR, announced (RP-0 §8.4): nothing for an implementation to do; a post office SHOULD offer both, and a gateway MAY report. |
| 1.7.0 | 2026-11-24 | §5.4: a message's `from` is the statement's address as RP-0 §6.2 compares them, so a client writing `from` in lowercase (RP-0 1.5.0) is not refused under a credential issued with capitals. §7.5: a code's address is written in lowercase, and so is the credential issued with it (a post office had kept an operator's capitals, filed the account's mail under the lowercase address, and looked for it under the other). MINOR, announced (RP-0 §8.4): a post office should compare `from` so and lowercase codes' addresses; nothing taken before is refused. |
| 1.8.0 | 2026-11-24 | Templates by fingerprint ([the forms design](../docs/design/06-forms.md), step 4): §4.7 `GET /forms/{fingerprint}`, public and unsigned, the fingerprint being the proof; §6.8 `PUT /forms/{fingerprint}`, a client handing in a template its forms use; §1's `404` covers a template not held. Test vectors: `api-account.json`'s `forms` and `forms_cases`. MINOR, announced (RP-0 §8.4): new endpoints; a post office that offers neither answers `404`, and its email shows a form it lacks by number as before. Post offices should serve and take templates, clients should hand theirs in. |
| 1.9.0 | 2026-11-30 | Lists ([lists, for instructions to a group](../docs/design/08-lists.md), D54; wishlist W60): §6.9, addresses whose mail goes to their members, written to by their senders, kept by their owners (`GET /lists`, `PUT /lists/{address}`, `GET /lists/{address}/messages`, who has each message); §7.8, the operators' `/office/lists`; §5.4, a message naming a list its sender may not write to is refused whole, `not-authorized`; §5.8, list mail is placed at the list's gateways too, `list` items tell the gateways in a list's reach who is on it, `placing` counts a list's gateways, and a gateway ignores an item of a kind it does not know; §6.6, the same refusal for station-to-station mail; §6.7, §7.3 and §7.5, a list's address is taken, `already-have`. From DeKalb County ARES's contact plan, which has the emergency coordinator send instructions to every member. Test vectors: `lists.json`. MINOR, announced (RP-0 §8.4): a post office that holds no lists, a gateway that ignores `list` items and a client that knows nothing of them work as before. |
| 1.9.1 | 2026-11-30 | §6.9: a list's email is RP-6 1.5.0 §2.7's, and its address at the mail server keeps nothing; §6.9 had said a list holds no mailbox, which still holds for this post office's mailboxes. |
| 1.10.0 | 2026-12-02 | §6.4: `PUT /gateways/{callsign}`, which 1.0.0 named and said no more of: for the record's operator, the checks in their order, the record replaced whole, `204`, and no credential issued; registering again leaves the earlier credentials valid until they expire; a gateway that meets a `404` for an update reads the gateway list before it registers again. §8: who may update a registration. A gateway registered itself again with `POST` whenever its scan changed, and each registration added a credential: sixteen for KK4ODA-1 at radiopost.org in two weeks (2026-12-02). Test vectors (`api-exchanges.json`). MINOR, announced (RP-0 §8.4): a post office of 1.9.1 answers an update `404`, and its gateways register again as before. Post offices SHOULD offer it, and gateways update with it. |
| 1.11.0 | 2026-12-14 | Device grants (§6.10, §6.1; design D57): an enrolled device signs a one-time grant, good for an hour, and a new device of the account enrolls with it, with no operator; the post office's checks in their order; `device_grants` in the info document (§4.1); `granted_by` in the operators' accounts (§7.4). Automatic approval (§6.7): a test post office approves every application as it arrives (`approval` `automatic`), published nowhere. From RadioPostKit's author: a client made for a test, or a second device, waited for an operator each time. Security considerations, test vectors. MINOR, announced (RP-0 §8.4): a post office that offers neither answers as before. |
| 1.12.0 | 2026-12-24 | §6.11: applications by radio. A gateway passes an applicant's `APPLY` (RP-3 1.2.0 §5.11) on with `POST /radio-applications`; the signature is over the gateway's callsign, there is no contact, and a tag that proves an enrollment code approves at once and uses the code at its first sight. §7.3: such an entry shows `by_radio` and `as`. Design `09-enrolling-by-radio.md`. Test vectors: `applications-radio.json`. MINOR, announced (RP-0 §8.4): a post office that does not take them refuses the request as it refuses any gateway request it does not know, and the gateway passes the refusal to the applicant. |
| 1.13.0 | 2026-12-25 | §3.2, §6.2, §8: a credential revoked only because the post office revoked the key that signed it ([design 11](../docs/design/11-key-rotation.md) K3) logs in for renewal alone (`renew_only`), when the post office's record of what it issued names it and neither its serial nor its device is revoked; a client that finds its credential's key withdrawn renews at once. A stolen key so costs no user a new code. An implementation that ignores it refuses such a credential, as before. |
| 1.14.0 | 2026-12-25 | §3.2, §6.2: a credential expired less than 30 days ago logs in for renewal alone (`renew_only`), when the post office issued it and its record names it with neither serial nor device revoked ([design 13](../docs/design/13-intermittent-internet.md) §4). A holder cut off in its credential's last month (no Internet, no gateway) so renews with no code. An implementation that ignores it refuses such a credential, as before. |
| 1.15.0 | 2026-12-25 | §6.12: copies of recent mail held at another, independent post office ([design 14](../docs/design/14-held-copies.md)). A user chooses copies (`GET`/`PUT /held-copies`); the holder asks the home post office hourly (`POST /held-copies/fetch`, signed under `RadioPost-held-copies-v1`) for each chosen account's new mail, sealed to its devices; the user reads them at the holder with their own credential (`GET /held-copies/held`). Seven days and 50 MB an account; the holder's room refuses accounts past it. MINOR, announced (RP-0 §8.4): a post office that offers neither part answers `404`. No test vectors yet: the sealing is random, and the story is held by `core/postoffice/tests/held_copies.rs`. |
| 1.16.0 | 2026-12-25 | §6.13, §7.9 (wishlist W11): role mailboxes' trustees. The operators name accounts as a role mailbox's trustees (`PUT /office/trustees/{address}`); a trustee lists its role mailboxes (`GET /roles`), makes a volunteer's code with `send`, `receive` and `role`, and revokes a volunteer's credentials by callsign, never an operator's. §7.4: `trustees`. §2, §8. Test vectors: `roles.json`. MINOR, announced (RP-0 §8.4): a post office that names no trustees answers `GET /roles` empty and the rest `404`, and its operators make codes as before. |
| 1.17.0 | 2026-12-25 | §7.10 (new): radio links to other post offices, set by an operator from the other operator's card; §5.8: the `link` and `relay` items, a link's gateway counted as one the post office places at, and a gateway that runs its own post office polls it. Mail for a linked domain goes over the Internet first and also by radio after 15 minutes, with its sender's proof; whichever road delivers a recipient first takes it out of both. An implementation that ignores it has no radio links, and its gateways ignore the two items (§5.8). |
| 1.18.0 | 2026-12-25 | A post office link (RP-7 0.14.0 §4.5): §5.10 `POST /relayed`, mail from another post office, handed over by this post office's gateway or sent by the other post office with a JWS (its own users' mail only), checked as RP-7 §3.3 and filed once by content ID, its gateway handing over the keys offered on the air; §5.8 `POST /copies/relayed`, the relay items the other side took, a `relay` item offered in the link, and a `link` item carrying the keys and fingerprints the gateway needs. Test vectors: `office-link.json`. MINOR, announced (RP-0 §8.4): a post office without links answers `404`. |
