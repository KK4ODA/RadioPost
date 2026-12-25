# RP-3: Session protocol

| | |
|---|---|
| **Status** | Stable |
| **Version** | 1.3.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Depends on** | RP-0, RP-1, RP-2; carried by RP-4 |
| **Protocol version** | 1 |

What a **client** and a **gateway** say to each other over a radio link: who is calling, what each
side has to send, the messages themselves, and when they are done. Gateway-to-gateway forwarding
(RP-7) uses the same protocol with the calling gateway in the client's place.

The protocol is designed for slow, half-duplex links where every change of direction costs seconds:
a session that sends and picks up mail takes **five transmissions** in the usual case.

![A session as specified](fig/rp3-session.svg)

---

## 1. What the protocol needs from the link

The session runs over one **link**: a reliable, ordered, two-way byte stream between two stations,
set up when one station calls the other. RP-4 defines how a RadioPost program gets such a link from
a modem.

The protocol does not depend on the modem's frame sizes, data rates or turnaround rules. It needs
only that bytes arrive in order and complete, or that the link is reported broken.

**The station that called is the *caller*; the other is the *called* station.** In a user's session
the caller is the client and the called station is the gateway.

---

## 2. Framing

The byte stream carries a sequence of **PDUs**. Each is written as:

```
pdu_frame = length (2 bytes, big-endian, 1..65535) || pdu (that many bytes)
```

`pdu` is a CBOR map (RP-0 §4.1) whose key `0` is the PDU type (§4).

A station MUST NOT send a PDU larger than the other station's `max_pdu` (§5.1, `caps`). Until it
knows it, it MUST NOT send a PDU larger than **1 024 bytes**. Every station MUST accept PDUs of at
least 1 024 bytes.

A PDU that does not decode, or whose type is unknown, is answered with `ERROR` `malformed` and the
session ends. A frame whose length is over the receiver's own `max_pdu` is answered with `ERROR`
`too-large` and the session ends; the receiver can tell from the length, before the PDU arrives.

**Why small PDUs:** a link that breaks loses at most the PDU in flight; everything received in
complete PDUs counts toward resuming next time (§7).

---

## 3. A session in brief *(informative)*

| # | Who | Says |
|---|---|---|
| 1 | Client | `HELLO`: who I am (signed), what I want to send, where my last pickup ended. |
| 2 | Gateway | `WELCOME`: what I will take, what is waiting for you. Then the first small messages, as `MSG`. |
| 3 | Client | My messages as `MSG`. `RECEIPT` for what I got. `REQUEST` for more, or `DONE`. |
| 4 | Gateway | `RECEIPT` for your messages. What you asked for, as `MSG`. `DONE`. |
| 5 | Client | `RECEIPT`, `DONE`. Then the client hangs up. |

Each row is one transmission when the modem is half-duplex: a station writes everything it has
for that turn at once, and the modem sends it in one go.

---

## 4. PDU types

| Type | Name | Sent by | Section |
|---|---|---|---|
| 1 | `HELLO` | Caller | §5.1 |
| 2 | `WELCOME` | Called | §5.2 |
| 3 | `AUTH` | Caller | §5.3 |
| 4 | `MSG` | Both | §5.4 |
| 5 | `RECEIPT` | Both | §5.5 |
| 6 | `REQUEST` | Caller | §5.6 |
| 7 | `DONE` | Both | §5.7 |
| 8 | `ERROR` | Both | §5.9 |
| 9 | `CREDENTIAL` | Both | §5.8 |
| 10 | `NOTICE` | Called | §5.10 |
| 11 | `PROOF` | Caller, when forwarding | RP-7 §3.2 |
| 12 | `APPLY` | Caller with no credential, as its first PDU | §5.11 |
| 13 | `APPLIED` | Called | §5.12 |

Types 14–63 are reserved for this specification; 64 and up for experiments (RP-0 §4.1).

---

## 5. The PDUs

Each table lists the keys besides `0` (the type). "Req." says whether the key MUST be present.

### 5.1 HELLO

The caller's first PDU, sent as soon as the link is up.

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `versions` | [uint, uint] | yes | Lowest and highest protocol version supported. This document is version 1. |
| 2 | `role` | uint | yes | 0 client; 1 gateway forwarding (RP-7 §2); 2 post office link (RP-7 §4.5). |
| 3 | `address` | text | yes | The account (RP-1 §1). |
| 4 | `operator` | text | yes | The operator's callsign, as on the air. |
| 5 | `gateway` | text | yes | The callsign of the station called. |
| 6 | `time` | uint | yes | The caller's clock. |
| 7 | `nonce` | bstr .size 8 | yes | Random, new for each session. |
| 8 | `offers` | array of offer | yes | The messages the caller wants to send, in the order it would send them. May be empty. An offer is `[id, size, priority]`: content ID (bstr .size 12), air-form size in bytes, priority (RP-2 §2). |
| 9 | `cursor` | uint | yes | The highest mailbox serial the caller has picked up (§6.2); 0 if none. |
| 10 | `auto` | uint | yes | Send me waiting messages up to this air-form size without asking (bytes). 0: list only. |
| 11 | `partials` | array of [id, offset] | no | Messages the caller has partly received in an earlier session, and how many bytes of each it holds. |
| 12 | `caps` | caps | no | Capabilities, below. |
| 13 | `credential` | bstr | one of 13, 14 | The caller's credential (RP-1 §4). |
| 14 | `credential_hash` | bstr .size 8 | one of 13, 14 | The credential's hash (RP-1 §4.3), when the caller believes the gateway holds it (§5.2, `cached`). |
| 15 | `signature` | bstr .size 64 | no | The caller's signature over its session statement in time form (RP-1 §6). |
| 16 | `keys` | array of bstr .size 32 | no | In a post office link (`role` 2): the public keys of the caller's post office (RP-1 §7.6). |
| 17 | `keys_held` | bool | no | In a post office link: the caller holds the keys of the partner's post office, so the partner may leave its own `keys` out. |

**caps** is a map:

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `compression` | array of uint | Air-form compressions the sender accepts (RP-2 §4). 0 and 1 are always accepted. |
| 2 | `max_pdu` | uint | The largest PDU the sender accepts; at least 1 024. |
| 3 | `renew` | bool | The caller would like a new credential (§5.8). |

**The statement.** The called station rebuilds the caller's statement (RP-1 §6.1) from `address`,
`operator`, `gateway`, `time`, `nonce`, and the content IDs of `offers` in order, and checks
`signature` against it (RP-1 §6.3).

A caller SHOULD always sign `HELLO`. It MAY leave `signature` out when it knows its clock is wrong;
how it knows is its own. The station called answers a `HELLO` with no signature, one whose `time`
is outside the window or whose nonce it has seen, with `WELCOME` `sign` (RP-1 §6.1, §6.3 step 5),
and the caller then proves itself with the challenge-form statement (RP-1 §6.4).

### 5.2 WELCOME

The called station's answer to `HELLO`, and to `AUTH` or a client `CREDENTIAL`.

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `version` | uint | yes | The protocol version chosen. |
| 2 | `session` | bstr .size 8 | yes | The gateway's ID for this session, random. |
| 3 | `status` | uint | yes | 0 `ready`: the caller is authenticated. 1 `sign`: sign the challenge in key 4 (§5.3). 2 `credential`: send your credential (§5.8). |
| 4 | `challenge` | bstr .size 16 | when `status` is 1 | Random. |
| 5 | `accept` | array of [id, offset] | when `ready` | The offers the gateway will take, each with the number of bytes it already holds (0, or more to resume, §7). |
| 6 | `decline` | array of [id, code] | when `ready` | Offers it will not take, with an RP-0 §9.3 code (`already-have`, `too-large`, `refused-by-policy`, …). Every offer is in `accept` or `decline`. A cut-off gateway's `already-have` covers what is in its queue or it passed on (RP-7 §3.6). |
| 7 | `waiting` | array of entry | when `ready` | Mail waiting for the caller, in the order the gateway will send it (§6.1). |
| 8 | `more` | uint | when `ready` | How many further waiting messages are not listed. |
| 9 | `caps` | caps | no | As in `HELLO`. |
| 10 | `time` | uint | yes | The gateway's clock. |
| 11 | `online` | bool | yes | The gateway can reach the caller's post office now. When false, `waiting` lists only copies the gateway holds, and what it accepts waits in its queue. |
| 12 | `cached` | bool | yes | The gateway now holds the caller's credential, so the caller may send only its hash next time. |
| 13 | `credential` | bstr | from a client called directly, when `ready` | Its credential (§10). |
| 15 | `signature` | bstr .size 64 | with 13 | Its signature over its statement as the station called (RP-1 §6.5). |
| 16 | `keys` | array of bstr .size 32 | no | In a post office link: the public keys of the partner's post office. |
| 17 | `keys_held` | bool | in a post office link | The partner now holds the keys of the caller's post office, so the caller may leave its `keys` out next time. |

Keys 13 and 15 are absent from a gateway's `WELCOME`. Key 14 is not used in `WELCOME`.

**Keys between post offices.** In a post office link each side sends its own post office's keys
(`keys`, about 40 bytes a key) until the other has said once that it holds them (`keys_held`
true). The receiver keeps a key only as RP-1 §7.6 says for a post office known by fingerprint, and
checks the other side's credentials with the keys it kept. A station that keeps none of the keys it
was sent says `keys_held` false and checks with what it held before.

A waiting **entry** is
`[serial, id, from, subject, size, priority, flags]`: the mailbox serial (uint, §6.2), the content
ID, the sender's address (text), the subject cut to the longest part of it that is at most 40
bytes of UTF-8 and ends between two Unicode scalar values, never inside one (grapheme clusters are
not considered; text), the air-form size (uint), the priority (uint), and flags (uint): 1 `held`
(attachments held at the post office), 2 `copy` (a copy placed ahead, served while offline), 4
`local` (handed between two users of a cut-off gateway, RP-7 §4.4; its serial is 0), 8
`third-party` (its sender is not shown to be licensed: listed only as RP-6 §5.1 allows).

When `status` is `ready`, the gateway follows `WELCOME`, in the same transmission, with `MSG` PDUs
for the waiting messages whose size is at most the caller's `auto` and for the rest of each waiting
message the caller listed in `partials` (§7), in the order of `waiting`, and then with `DONE`: it has
nothing more to send unless asked.

When `status` is `sign` or `credential`, `WELCOME` carries no `accept`, `decline` or `waiting`, and
the gateway sends nothing of the caller's mail until the caller is authenticated.

### 5.3 AUTH

Sent by the caller after `WELCOME` with `status` `sign`.

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `signature` | bstr .size 64 | yes | The caller's signature over its statement in challenge form (RP-1 §6.1): `address`, `operator`, `gateway`, the offered content IDs, and the challenge. |

The gateway answers with a new `WELCOME` (`status` `ready`) or `ERROR`.

### 5.4 MSG

A message, or a piece of one.

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `id` | bstr .size 12 | yes | Content ID (RP-2 §3). |
| 2 | `offset` | uint | yes | Where in the air form this piece starts. |
| 3 | `total` | uint | yes | The air form's whole length. |
| 4 | `data` | bstr | yes | The bytes from `offset`. |
| 5 | `serial` | uint | from the gateway | The mailbox serial of a waiting message (a forwarding serial between gateways, RP-7 §4.3). Absent for a `local` message. |
| 6 | `placement` | bstr | when forwarding inward | The post office's placement of the message (RP-7 §4.2, §4.3). |
| 7 | `proof` | map | in a post office link, inward | The sender's session record, as a `PROOF` without `pickups`, `local` and `credential_hash` (RP-7 §3.2, §4.5). |

A station sends a message's pieces in order, without gaps. When it has all `total` bytes, the
receiver decompresses the air form, checks the canonical encoding and the content ID (RP-2 §3), and
stores the message **durably** before listing it as complete in a `RECEIPT`. A message that fails
the check is listed as failed with `malformed`.

A caller MUST NOT send a message the gateway did not `accept`, and starts it at the offset the
gateway gave.

### 5.5 RECEIPT

What the sender of the `RECEIPT` now holds.

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `complete` | array of id | Received whole, checked and stored. |
| 2 | `partial` | array of [id, offset] | Received in part; this many bytes held. |
| 3 | `failed` | array of [id, code] | Could not be taken, and why. |
| 4 | `records` | array of bstr .size 12 | When forwarding: the session records taken (RP-7 §3.3). |

A station SHOULD send a `RECEIPT` in each transmission in which it has received `MSG` pieces since
its last one. A message counts as **delivered** only when listed `complete`: for mail picked up,
that is when the gateway may report the pickup to the post office (RP-5 §5.5); for mail sent, that
is when the client may mark it sent, if the gateway is online (`WELCOME` `online`). From a cut-off
gateway it is only queued, and the client keeps it and offers it again (RP-7 §3.6).

### 5.6 REQUEST

The caller asks for more.

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `send` | array of uint | Send these waiting messages (serials). |
| 2 | `files` | array of [serial, ref] | Ask for these held attachments (RP-2 §2, `held`). The gateway asks the post office (RP-5 §5.3) and says how that went in a `NOTICE` before its `DONE`; the attachments come as new waiting messages (RP-6 §2.5). |
| 3 | `more` | bool | List the waiting messages not yet listed (`WELCOME` `more`). The gateway answers with another `WELCOME`. |
| 4 | `ids` | array of bstr .size 12 | Send these waiting messages, by content ID: those listed with serial 0 (RP-7 §4.4). |

Waiting messages that are neither sent nor requested stay waiting.

### 5.7 DONE

"I have nothing more to send unless you ask." No keys.

A station may send `DONE` more than once: after a `REQUEST`, the gateway sends what was asked for
and `DONE` again.

**Whose turn it is.** No PDU says that a transmission has ended; a station knows the other has said
all it owes, and answers, when it holds: after `HELLO`, a `WELCOME` (with `status` `sign` or
`credential`, alone; with `ready`, its `MSG` PDUs and `DONE`); after `MSG` PDUs, a `RECEIPT` listing
each; after `REQUEST`, the `MSG` PDUs asked for and `DONE`. The called station answers the caller's
`DONE` or `REQUEST` with what it owes: a `RECEIPT` for the `MSG` PDUs it received, and after a
`REQUEST` what was asked for and `DONE`; when it owes nothing, it sends nothing. When both have sent
`DONE` and every message is receipted, the session is over (§8).

### 5.8 CREDENTIAL

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `credential` | bstr | A credential (RP-1 §4). |

* **From the caller**, in answer to `WELCOME` `status` `credential`: the caller's credential. The
  gateway answers with a new `WELCOME`.
* **From the gateway**, after `HELLO` asked to `renew` and the gateway obtained a new credential
  from the caller's post office (RP-5 §5.2): the caller's new credential. The caller stores it and
  uses it from its next session.

### 5.9 ERROR

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `code` | uint | yes | From RP-0 §9.3. |
| 2 | `text` | text | no | For the operator, in plain words. |
| 3 | `id` | bstr .size 12 | no | The message concerned. |
| 4 | `fatal` | bool | no | The session cannot go on. Default true. |

After a fatal `ERROR` the caller hangs up (§8).

### 5.10 NOTICE

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `text` | text | A message from the gateway to the operator, shown as is ("Internet down here since 14:10; your mail waits in my queue"). |

### 5.11 APPLY

A caller with no credential sends `APPLY` in place of `HELLO`, as its first PDU, to apply for an
account through the gateway it calls (RP-5 §6.11), or to ask after an application it sent earlier.
It is for a station that cannot reach its post office over the Internet.

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `versions` | [uint, uint] | yes | As in `HELLO`. |
| 2 | `gateway` | text | yes | The callsign of the station called. |
| 3 | `as` | text | yes | The caller's callsign as on the air. |
| 4 | `address` | text | to apply | The account asked for, as RP-5 §6.7's `address`. |
| 5 | `operator` | text | to apply | The applicant's base callsign, as RP-5 §6.7's `operator`. |
| 6 | `name` | text | to apply without a tag | As RP-5 §6.7's `name`. |
| 7 | `device` | bstr .size 32 | to apply | The new device's public key. |
| 8 | `signature` | bstr .size 64 | to apply | The device key's signature, below. |
| 9 | `tag` | bstr .size 16 | no | Proof of an enrollment code, which is never sent (RP-5 §6.11). |
| 10 | `application` | bstr .size 16 | to ask after one | An application's ID: the 16 bytes of RP-5 §6.7's `ap_` ID. |

An `APPLY` carries either key 10 alone, with keys 1 to 3, or keys 4, 5, 7 and 8 and not 10. The
station called answers any other `APPLY` with `ERROR` `malformed`.

**The signature**, with context `RadioPost-apply-radio-v1`, is over the UTF-8 bytes of `address`,
a line feed (`0x0A`), `operator`, a line feed, then `gateway`. It proves the caller holds the key
the credential will be issued for, and ties the application to the gateway that passes it on: an
application over the Internet signs the post office's base URL instead (RP-5 §6.7), which an
applicant off the Internet does not know.

**Asking after an application** needs only its ID. The ID is heard on the air in `APPLIED`, so
anyone can ask after it, as anyone holding it can over the Internet (RP-5 §6.7); a credential they
hear is of no use to them without the device's private key.

**What the gateway does.** It passes an application to the post office of `address`'s domain with
`POST /radio-applications` (RP-5 §6.11), and asks after one with `GET /applications/{id}`, then
answers with `APPLIED`. Asking after carries no address, so the gateway asks the post office it
passed the application to: its own, when it passes on only its own post office's, as it MAY. It answers `ERROR` instead:

* `refused-by-policy` for a post office it does not pass applications to;
* `post-office-unreachable` when it cannot reach the post office now;
* `busy` for a fifth new application within an hour from one base callsign;
* the post office's own code and text when the post office refuses (RP-5 §6.11).

A gateway MAY pass on only applications for its own post office. A caller that sends `APPLY` to a
station that does not know the type gets `ERROR` `malformed` (§4), and says so to its user in plain
words: the gateway does not take applications.

### 5.12 APPLIED

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `status` | uint | yes | 0 `pending`, 1 `approved`, 2 `declined`, 3 `postcard`, as RP-5 §6.7. |
| 2 | `application` | bstr .size 16 | yes | The application's ID. |
| 3 | `expires` | uint | when pending | When the post office forgets the application. |
| 4 | `credential` | bstr | when approved | The applicant's credential (RP-1 §4). |
| 5 | `text` | text | no | For the applicant: why it was declined. |
| 6 | `keys` | array of bstr .size 32 | yes | The post office's current public keys, as the gateway holds them (RP-1 §7.3). |
| 7 | `api` | text | no | The post office's base URL, for when the client reaches the Internet. |
| 8 | `time` | uint | yes | The gateway's clock. |

After `APPLIED` or `ERROR` the caller hangs up (§8): an applicant's session carries nothing more.

The client keeps the application's ID and asks after it in a later call while it is pending. With
a credential it checks the credential against `keys` (RP-1 §5), shows the user the fingerprint of
the key that signed it (RP-1 §7.6), and keeps the credential and the key only once the user says
the fingerprint matches. It then calls with `HELLO`, as any enrolled client does.

Test vectors: `vectors/applications-radio.json` holds each kind of `APPLY` and `APPLIED`, and the
post office's answers they come from.

---

## 6. Order and numbering

### 6.1 What is sent first

Each station sends messages in this order: priority 2, then 1, then 0; within a priority, the
oldest first (by `date` for mail sent, by serial for mail waiting).

### 6.2 Mailbox serials and the cursor

The post office numbers each account's incoming messages with **serials**: increasing integers, one
per message, never reused. A caller's `cursor` is the highest serial it has picked up; the gateway
lists waiting messages with higher serials, and also any lower serials not yet picked up.

Copies placed ahead (RP-5 §5.8) carry the serial the post office gave them, so a pickup from a copy
and a pickup from the post office count the same way.

---

## 7. Resuming

A link that breaks mid-message loses only the PDU in flight. The receiver keeps every complete
piece before it.

* **Downloads:** the caller keeps the pieces it received, and lists each such message in its next
  `HELLO` under `partials`, with the number of bytes it holds, through the same gateway or any
  other. A message in `partials` counts as asked for: the gateway sends the rest of it from that
  offset, after `WELCOME` and whatever its size (§5.2). An offset that is not less than the air
  form's length is taken as 0, so the whole message comes. A gateway that does not list the
  message as waiting ignores the entry, and the caller keeps its pieces for another session.
* **Uploads:** a gateway keeps the pieces of a message it accepted for at least **24 hours**, keyed
  by address and content ID, and offers to resume through `accept` offsets. The caller sends the
  rest from the offset given.
* **The same bytes.** Pieces join only if they come from the same air form, and two compressors can
  make different air forms of one message (RP-2 §4). So a sender keeps the air form of a message it
  has begun to send, and resumes with it. A gateway sends a waiting message's air form exactly as
  the post office gave it, and the post office gives the same air form every time (RP-5 §5.3), so
  a download resumes through any gateway. If a resumed message fails its check (RP-2 §3), the
  receiver lists it as failed (`malformed`) and drops its pieces, and the message is sent again from
  the start.

Because messages are named by their content, a message already complete at the receiver is never
sent again: it is declined (`already-have`) or, when waiting, receipted at once by the caller
without asking for it.

Test vectors: `vectors/session-02.json` is an upload resumed through the same gateway and a
download resumed through another, byte for byte, with the breaks.

---

## 8. Ending

The session ends when both stations have sent `DONE`, and each holds `RECEIPT`s for everything it
sent that it still cares about. Then **the caller hangs up** (asks the modem to disconnect).

If nothing arrives for **300 seconds** while the modem reports nothing being received (RP-4,
`quality`), the station waiting ends the session: the caller hangs up, the called station asks the
modem to disconnect. The 300 seconds run from the last bytes that arrived, and stop while the
modem's last `quality` says `receiving` true; without `caps.quality` nothing stops them. Other
events from the modem (`busy`, `queued`, a `quality` saying `receiving` false) do not restart them.
A link broken by the modem ends the session at once.

The station called never hangs up a session that is going well: once it owes nothing (§5.7), it
writes nothing more and waits for the link to end, or for the 300 seconds.

**Why the caller hangs up:** someone has to, and the end must not depend on either station
guessing. The caller knows when it has what it came for. On a link where the caller also runs the
link's timing (as on Aether), its disconnect is also the fastest.

A session's end changes nothing that was not receipted: mail not receipted stays waiting at the
gateway, and mail sent but not receipted stays in the client's outbox, to be offered again.

**A link carries one session.** A second account, or a second session, needs a new call. A later
MINOR version may let a session follow another on the same link when both stations say so in
`caps`; until then a station never starts one.

---

## 9. What the gateway does meanwhile *(informative)*

When `HELLO` arrives, a gateway that is online asks the caller's post office for the waiting list
and checks the statement there too (RP-5 §5.2), while the link turns around. Offline, it checks the
credential and statement itself (RP-1 §5, §6.3) and lists the copies it holds. Either way, the
caller sees the same protocol; `online` and `NOTICE` tell it what happened.

A gateway SHOULD have its `WELCOME` ready within one second of `HELLO`'s last byte, so the modem can
answer in its next turn.

---

## 10. Station to station

Two users can exchange mail directly, with no gateway and no post office: one **client answers the
call** and takes the called station's part.

* The answering client verifies the caller as a gateway would offline (RP-1 §5, §6.3), with the
  post office keys it holds.
* **It proves itself in turn**, since anyone can transmit any callsign. Its `WELCOME` with `status`
  `ready` carries its credential (key 13) and its signature (key 15) over a statement as the station
  called (RP-1 §6.5), which lists the messages in `waiting` and carries the caller's nonce. The
  caller verifies it before it takes any message. If it fails, the caller sends `ERROR` with the
  code and hangs up.
* An offer does not say whom a message is for, so it accepts the offers it has room for. The
  caller, which now knows the station's account from its verified credential, sends of those only
  the messages addressed (`to` or `cc`) to that account, the addresses compared as RP-0 §6.2 says;
  the others stay in its outbox. A message
  that arrives addressed elsewhere all the same is listed as failed, `refused-by-policy`, and
  dropped.
* Its `waiting` list holds only messages its own user addressed to the caller's account, all of
  them (`more` 0, so that one signature covers them), numbered with serials of its own; `online` is
  false. The caller sends `cursor` 0, since those serials are not its post office's, and the
  answering client lists every such message not yet receipted, whatever `cursor` says.
* Messages received this way, in either direction, keep their proof (RP-1 §6.4): the other
  station's credential, statement and signature. With it, each user's post office can be told of
  them once there is Internet, and both mailboxes agree: each client reports the session to its own
  post office (RP-5 §6.6), which files what its user received as picked up and sends what its user
  sent on to the message's other recipients.

Test vectors: `vectors/session-03.json` is a station-to-station session byte for byte,
`vectors/statements.json` has the called station's statement and how it verifies, and
`vectors/direct.json` how both stations report it.

---

## 11. Sizes *(informative)*

| PDU | Typical size |
|---|---|
| `HELLO`, two offers, signed, credential hash | 201 bytes |
| `HELLO`, the same with the full credential | 361 bytes |
| `WELCOME` with three waiting entries | 232 bytes |
| `WELCOME` from a station called directly, one waiting entry, with its credential and signature | 356 bytes |
| `MSG` carrying 960 bytes of a message | 991 to 995 bytes |
| `RECEIPT` for two messages | 33 bytes |
| `DONE` | 5 bytes |
| `APPLY`, a new application | 168 bytes |
| `APPLY`, with a code's tag and no name | 175 bytes |
| `APPLY`, asking after an application | 45 bytes |
| `APPLIED`, pending | 106 bytes |
| `APPLIED`, approved, with the credential and one key | 267 bytes |

All with framing, from `vectors/pdus.json`, `vectors/applications-radio.json` and the session vectors. At 36 bit/s, Aether's
slowest rung, 200 bytes take 45 seconds; at 2 kbit/s, under a second.

---

## 12. Example *(informative)*

Facundo's session through N1CALL-10 (concept, Figure 4), in CBOR diagnostic notation, framing
left out, byte strings shortened to their first two bytes. His `auto` is 1 000 bytes, so the gateway
sends #419 (277 bytes) unasked; he asks for #420 (1 298) and leaves #421 (6 122, a photo) waiting.
Sizes are air forms (RP-2 §4).

```
→ HELLO     {0:1, 1:[1, 1], 2:0, 3:"facundo@radiopost.org", 4:"KK4ODA", 5:"N1CALL-10",
             6:1794235200, 7:h'f3e4…', 8:[[h'50d3…', 137, 0], [h'ab9d…', 142, 0]], 9:418,
             10:1000, 12:{1:[0, 1, 2], 2:4096}, 14:h'd21c…', 15:h'943c…'}
← WELCOME   {0:2, 1:1, 2:h'ec7b…', 3:0, 5:[[h'50d3…', 0], [h'ab9d…', 0]], 6:[],
             7:[[419, h'4734…', "maria@example.com", "Are you safe?", 277, 0, 8],
                [420, h'3cde…', "eoc@radiopost.org", "Shelter roster", 1298, 0, 0],
                [421, h'13ec…', "maria@example.com", "Photo", 6122, 0, 8]],
             8:0, 9:{1:[0, 1], 2:4096}, 10:1794235241, 11:true, 12:true}
← MSG       {0:4, 1:h'4734…', 2:0, 3:277, 4:h'00a6…', 5:419}
← DONE      {0:7}
→ MSG       {0:4, 1:h'50d3…', 2:0, 3:137, 4:h'00a7…'}
→ MSG       {0:4, 1:h'ab9d…', 2:0, 3:142, 4:h'00a6…'}
→ RECEIPT   {0:5, 1:[h'4734…']}
→ REQUEST   {0:6, 1:[420]}
← RECEIPT   {0:5, 1:[h'50d3…', h'ab9d…']}
← MSG       {0:4, 1:h'3cde…', 2:0, 3:1298, 4:h'00a7…', 5:420}
← DONE      {0:7}
→ RECEIPT   {0:5, 1:[h'3cde…']}
→ DONE      {0:7}
  (Facundo's client hangs up)
```

Test vectors: `vectors/session-01.json` is this session byte for byte, and `vectors/pdus.json`
has one example of each PDU, and frames that must be refused.

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0. |
| 0.1.2 | 2026-11-09 | The example is the test vector's session, its `auto` and sizes made consistent with §5.2; test vectors. |
| 0.2.0 | 2026-11-09 | Resuming (§7): a message in `partials` is sent unasked; a resumed air form is the same bytes; a message that fails after resuming starts over. Station to station (§10): the station called proves itself (`WELCOME` keys 13 and 15, RP-1 §6.5), and the caller sends `cursor` 0. Test vectors `session-02.json` and `session-03.json`. |
| 0.3.0 | 2026-11-09 | Forwarding (RP-7): `PROOF` defined there (§4), `role` 1, `MSG` key 6 `placement`, `RECEIPT` key 4 `records`. |
| 0.4.0 | 2026-11-09 | Local delivery (RP-7 §4.4): the waiting flag `local` (§5.2), `REQUEST` key 4 `ids` (§5.6), no serial in a local message's `MSG` (§5.4). |
| 0.5.0 | 2026-11-09 | Mail sent through a cut-off gateway is queued, not sent, and offered again (§5.5, RP-7 §3.6); a cut-off gateway's `already-have` (§5.2). |
| 0.5.1 | 2026-11-09 | Sizes with credentials as COSE_Sign1 (RP-1 0.4.0) (§11). |
| 0.6.0 | 2026-11-09 | Station-to-station mail is reported to each user's post office (§10, RP-5 §6.6). |
| 0.7.0 | 2026-11-09 | The waiting flag `third-party` (8), for RP-6 §5.1 (§5.2). |
| 0.8.0 | 2026-11-09 | Station to station (§10): the station called cannot tell from an offer whom a message is for, so it accepts what it has room for and the caller sends only messages for its account; one addressed elsewhere is refused in `RECEIPT`. Found by writing the session engines. |
| 0.9.0 | 2026-11-09 | A gateway always ends `WELCOME`'s transmission with `DONE` (§5.2), and how a station knows its turn has come (§5.7): `session-01` and the example (§12) had left that `DONE` out, so the client could not tell the gateway's turn was over. The example's credential hash and third-party flags brought up to date. Found by writing the session engines. |
| 0.10.0 | 2026-11-09 | A frame over the receiver's `max_pdu` is answered `ERROR` `too-large` (§2): the section named only frames that do not decode. A `pdus.json` case. Found by writing the conformance tester. |
| 0.11.0 | 2026-11-10 | §5.6: a gateway passes `files` to the post office and says in a `NOTICE` how that went; what comes is RP-6 §2.5. |
| 1.0.0 | 2026-11-15 | Stable (D41). §8: a link carries one session (gap G9). |
| 1.1.0 | 2026-11-19 | From RadioPostKit, a second implementation (GitHub issue 6; D43). §5.1: what a station called answers an unsigned or stale `HELLO` with, and that the caller's proof is then the challenge-form statement (RP-1 1.1.0 §6.4). §5.2: a subject is cut between Unicode scalar values, not grapheme clusters. §5.7: the station called answers with what it owes, and nothing when it owes nothing. §7: a `partials` offset at or past the air form's end is taken as 0 (the Rust engines had sent no piece and taken the message as sent). §8: what the 300 seconds count, without `quality` too, and that the station called does not hang up. §10: addresses compared as RP-0 1.2.0 §6.2 says (the Rust engines had compared them byte for byte). Test vectors (`pdus.json`'s waiting subjects; `session-03`'s station by `direct.json`). MINOR, announced (RP-0 §8.4): a station called that keeps sending nothing for such an offset leaves the caller to ask again. Implementations should compare addresses so and count the silence so. |
| 1.2.0 | 2026-12-24 | Enrolling by radio (design `09-enrolling-by-radio.md`): `APPLY` (12), sent in place of `HELLO` by a caller with no credential, applies for an account through the gateway or asks after an application, and `APPLIED` (13) answers it with the post office's word and keys; the caller hangs up after it (§4, §5.11, §5.12, §11). Test vectors: `applications-radio.json`. MINOR, announced (RP-0 §8.4): a station that does not know the types answers `ERROR` `malformed` as before, and the protocol version stays 1. |
| 1.3.0 | 2026-12-25 | A post office link (RP-7 0.14.0 §4.5): `HELLO` `role` 2, `HELLO` and `WELCOME` keys 16 `keys` and 17 `keys_held`, and `MSG` key 7 `proof`. Test vectors: `session-06.json`. MINOR, announced (RP-0 §8.4): a station that does not know `role` 2 answers `ERROR` `refused-by-policy`, as a gateway with no partners answers `role` 1, and the protocol version stays 1. |
