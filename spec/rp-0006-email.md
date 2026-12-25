# RP-6: Email interoperation

| | |
|---|---|
| **Status** | Stable |
| **Version** | 1.8.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Depends on** | RP-0, RP-1, RP-2, RP-5 |

How a post office meets ordinary email: what it must publish, what it takes in and what it
refuses, how an email becomes a RadioPost message, and how a RadioPost message becomes an email.
Ordinary email here means Internet mail as RFC 5321 and RFC 5322 define it.

---

## 1. What a post office must publish

For every domain it serves, a post office MUST publish:

| Record | Example | Why |
|---|---|---|
| MX | `radiopost.org. MX 10 po.radiopost.org.` | Where mail for the domain goes. A backup server MAY be listed at a lower priority. |
| SPF (RFC 7208) | `radiopost.org. TXT "v=spf1 mx -all"` | Which servers may send for the domain; name a relay too if one is used. |
| DKIM (RFC 6376) | `po2026._domainkey.radiopost.org. TXT "v=DKIM1; k=rsa; p=…"` | Outgoing mail is signed. RSA, because many receivers do not check Ed25519 DKIM. |
| DMARC (RFC 7489) | `_dmarc.radiopost.org. TXT "v=DMARC1; p=quarantine; …"` | Receivers know what to do with forgeries. |
| RadioPost | `_radiopost.radiopost.org. TXT "v=RP1; …"` | RP-1 §7.1. |

Each sending server's address MUST have reverse DNS naming the server, and that name MUST resolve
back to the address.

---

## 2. Mail arriving from the Internet

### 2.1 At the door

A post office decides during the SMTP conversation, never after it. A message is either taken or
refused with an SMTP reply the sending server passes back to its sender. A post office MUST NOT
accept a message and send a refusal later: that sends bounces to forged senders (*backscatter*).

The door judges the recipients that are accounts of the post office, and its lists by §2.7. Any
other address at its domains (`postmaster@`, which RFC 5321 §4.5.1 requires, `abuse@`, the
operator's own) is not RadioPost's to judge: the door lets the mail server have it, and the mail
server delivers it to a mailbox of its own or refuses it as unknown.

It makes the checks below in order, and the first that fails gives the refusal. They rest on the
DMARC result for the message's `From:` domain and on which domains a DKIM signature passes for:

* The mail server's verdicts, when it hands them to the door in fields of its own.
* Otherwise the post office's own: SPF (RFC 7208) for the envelope sender, DKIM (RFC 6376) and
  DMARC (RFC 7489) for the message, from the connecting client's address and the name it gave in
  EHLO, the envelope sender and the message as the client sent it. Stalwart 1.1 hands its MTA
  hooks no verdicts.
* Never from `Authentication-Results` headers in the message itself: its sender can write them.

A check that cannot be finished for now (a DNS lookup failed, or the door was given neither
verdicts nor the client) refuses the message with `451 4.7.1`, and the sending server tries again
later.

| When | Check | Refusal |
|---|---|---|
| `RCPT TO` | The envelope sender, or its domain, is on the recipient's accept list (§2.2), or the sender's domain is a RadioPost post office the receiver knows (RP-1 §7.5), or the sender is null (`MAIL FROM:<>`, as delivery reports are sent). | `550 5.7.1` (§2.3) |
| `DATA` | The message passes DMARC for its `From:` domain, when that domain publishes DMARC. | `550 5.7.1` |
| `DATA` | The `From:` address, or its domain, is on the accept list, or is a known RadioPost post office's domain passing DKIM. (The header sender can differ from the envelope sender.) With a null sender instead: the message is a delivery status report (RFC 3464) about a message this post office sent, named by its `Message-ID` (§3.1). | `550 5.7.1` |
| `DATA` | Size within the post office's `max_email_bytes` (RP-5 §4.1). | `552 5.3.4` |
| `DATA` | Not encrypted: no `multipart/encrypted` part, no `application/pkcs7-mime` part other than `smime-type=signed-data`, and no `-----BEGIN PGP MESSAGE-----` in a text part. Signed mail is not encrypted, and is taken. | `554 5.7.1` |
| `DATA` | No executable attachments: no part of type `application/x-msdownload`, `application/x-dosexec` or `application/x-msi`, and no file name ending, in any case, in `.exe`, `.com`, `.scr`, `.pif`, `.bat`, `.cmd`, `.msi`, `.js`, `.jse`, `.vbs`, `.vbe`, `.wsf`, `.hta`, `.jar`, `.ps1` or `.lnk`. | `554 5.7.1` |

A message taken is answered `250 2.0.0`, a recipient taken `250 2.1.5`.

The `DATA` checks are made for each recipient that is an account here, but SMTP gives one reply
to `DATA` for the whole transaction. When the recipients' answers differ (one is on the `From:`
address's accept list and another is not), the post office refuses the message for every
recipient with the first refusal, in the order of `RCPT TO`; the sender's server reports it, and a
sender who writes to each recipient alone reaches those who take it. Recipients at other domains
the mail server serves are not RadioPost's to judge.

A post office MAY apply ordinary spam filtering as well.

Test vectors: `vectors/email-door.json`.

### 2.2 The accept list

Each account has an accept list (RP-5 §6.5) of addresses and domains (`@domain`).

* An entry matches an address ignoring case. `@domain` matches addresses at that domain, not at
  its subdomains.
* Writing to an address adds it (RP-5 §6.5), unless the user's `accept_on_send` is false (RP-5
  §6.3). Test vectors: `vectors/api-account.json`, where an email refused at the door passes once
  the user has written to its sender.
* Mail from RadioPost post offices this one knows (RP-1 §7.5) needs no entry: their users are
  licensed and their mail is signed.
* A role mailbox's list is shared by its operators.

### 2.3 What a refusal says

The reply text SHOULD tell a sender, in plain words, why and what to do. A post office SHOULD use or
adapt:

```
550 5.7.1 <facundo@radiopost.org> reads mail by amateur radio and takes it only
550 5.7.1 from senders on his list. Ask him to add you. Amateur radio carries no
550 5.7.1 business content.
```

```
554 5.7.1 Mail to radiopost.org travels by amateur radio, where encryption is not
554 5.7.1 allowed. Please send it unencrypted.
```

### 2.4 Making the RadioPost message

An accepted email is stored in the mailbox as received; the post office also makes its RadioPost
message (RP-2) for the radio, once, and gives it the account's next **serial** (RP-3 §6.2).

1. **Addresses and date.** `from`: the `From:` address. `to`, `cc`: the `To:` and `Cc:` addresses.
   Display names are dropped and addresses written in lowercase, both parts (RP-0 §6.2). `date`: the `Date:`
   header, with its time zone, or the arrival time if there is none or it is unreadable.
2. **Subject.** The `Subject:` header, decoded (RFC 2047), as text.
3. **Text.** The `text/plain` part if there is one (in `multipart/alternative`, the plain one),
   otherwise the `text/html` part converted to text: paragraphs and line breaks as new lines,
   entities decoded, and each link followed by `[n]`, its address listed at the end as
   `[n] https://…`. How HTML becomes text is otherwise the post office's own. The text is normalised
   (RP-0 §4.3), each line without trailing spaces, without blank lines at the end, and ends with
   one LF.
4. **Quoted history.** The earlier messages a reply carries are cut at the first line that
   matches, and the post office keeps the full text and sets `trimmed` (RP-2 §2):
   * `-----Original Message-----`, or a `From:` line with a `Sent:` line among the next three
     (with the line of underscores just above it, if there is one): everything from there;
   * `On … wrote:`, on one line or two, when every non-empty line after it begins with `>`:
     everything from there;
   * otherwise, a run of lines at the end that are empty or begin with `>`, when one begins with
     `>`.

   Quotations between the writer's own lines are kept: they are part of the answer.
5. **Attachments.** All are carried in `files` if the message's air form, with them, stays within
   the account's `attach_bytes` (RP-5 §6.3), and never more than the post office's `max_air_bytes`
   (RP-5 §4.1). Otherwise each is listed under `held` with its name, its type, its decoded size and
   the post office's `ref`, and `held` is set in `flags`. A held attachment whose data alone, in the
   form the post office serves air forms (compressed or not, RP-5 §5.3), is larger than
   `max_air_bytes` is marked `too_large` (RP-2 §2, key 5): no message can bring it (§2.5). Photos (`image/jpeg`, `image/png`,
   `image/heic`, `image/webp`) SHOULD first be re-encoded as JPEG at most 640 pixels on the long
   side.
6. **Priority.** 0. Only a RadioPost sender can mark a message priority or emergency (§4).
7. **Reply.** If `In-Reply-To:` names a message this post office sent from RadioPost (§3.1), set
   `reply_to` to that message's content ID.
8. **Content ID.** As RP-2 §3; the post office keeps the mapping between it and the email's
   `Message-ID`.

Test vectors: `vectors/email-in.json`. Its first two emails become `maria-419` and `maria-421` of
`vectors/messages.json` exactly.

### 2.5 Held attachments asked for

A post office keeps the attachments it held (§2.4 step 5) for as long as it keeps the message that
lists them, picked up or not: a user reads the list only once the message has come. The user asks
for some by the message's serial and each attachment's `ref` (RP-3 §5.6 `files`, RP-5 §5.3), and
the post office puts them in the user's mailbox as a new message:

* from `postmaster@` the domain, to the user, dated when asked;
* subject `Attachments: ` and the subject of the message that listed them;
* `reply_to` that message's content ID, and its priority;
* `files`: the attachments asked for, in the order asked, each with the name and type that message
  listed and its data;
* a body of one line for each: its name, `, `, and its size in bytes, as in `map.pdf, 2400 bytes`;
* marked third-party (§5.1) when that message is.

Attachments of different messages come in different messages, in the order first asked. When
the attachments of one message would make an air form larger than the post office's
`max_air_bytes` (RP-5 §4.1), they come in as many messages as it takes, each with as many of the
next ones as fit. An attachment that does not fit in a message alone cannot travel by radio: the
request is refused (`413` `too-large`, RP-5 §5.3) and nothing is sent. An attachment asked for
twice in one request is sent once.

Test vectors: `vectors/api-exchanges.json`, the case of held attachments asked for.

### 2.6 One mailbox: mail programs and the radio

A user's account has two views of one mailbox: the radio's (RP-5 §5) and the mail server's, which
ordinary mail programs read (RP-5 §4.1 `mail`). Mail that reaches either reaches the other:

* **Mail a user submits.** Mail a user sends from a mail program, signed in to the post office's
  mail server, is not judged by its sender or its size (§2.1): the user signed in, and the mail
  server's own rules govern what they may send. Each recipient who is an account of this post
  office gets its RadioPost message, made as §2.4 makes one and with the account's next serial,
  and that message goes on the air. So when any recipient is an account here, a submission that
  §2.1 finds encrypted, or carrying an executable attachment, is refused at `DATA` with
  `554 5.7.1` and §2.3's text. SMTP gives one reply to `DATA`, so the refusal is for every
  recipient, as at the door: the user's mail program shows it, and the user can send the message
  to the others alone. A submission to a list here is judged by §2.7 as well. A submission with
  no recipient who is an account or a list here is the mail server's to send: none of it goes on the air from here, and another RadioPost post office
  judges it at its own door. A message made of a submission is third-party mail by §5.1, as
  every message made from an email is. When the user who signed in is an account here, the
  recipients of a submission taken join their accept list (RP-5 §6.5). A mail server that names
  the user to the door (Stalwart's MTA hooks give `context.sasl.login`) lets the post office tell
  this mail from mail arriving from the Internet. Test vectors: `submissions` in
  `vectors/email-door.json`.
* **Mail sent by radio.** A message handed in by radio (RP-5 §5.4, §5.6, §6.6) for an account of
  this post office is put in its radio mailbox at once, and is also handed to the mail server as
  the email §3.1 makes, without §4's part, so that a mail program shows it. A recipient at its
  domains that is no account (an email-only member, `postmaster@`) gets only the email. When the
  mail server refuses the email for good, the recipient still has the message by radio, and the
  sender is not told of a failure.
* **Mail read in a mail program** is not offered by radio when the user asks so (RP-5 §6.3
  `radio_skips_read`). The post office matches the two views by `Message-ID`: the one the email
  came with (§2.4 step 8), or the one §3.1 gives a RadioPost message.
* **Mail sent by radio, in the Sent folder.** A message an account of this post office hands in
  by radio (RP-5 §5.4, §5.6, §6.6) SHOULD also be put in that account's mailbox for sent mail
  (the mailbox with JMAP's role `sent`, RFC 8621 §2), as the email §3.1 makes of it without §4's
  part, marked read, once: the sender's mail program shows what they sent by radio as if they had
  sent it there.
* **Mail picked up by radio is marked read** in the mail server (RP-5 §5.5, and §5.6 `pickups` and
  `local_pickups`), the message found by `Message-ID` as above. Mail sent by radio to a user here
  reaches the mail server as an email, maybe after the user picked it up by radio: it is marked
  read when it arrives. Mail read in a mail program and taken as picked up is not marked again.

The post office does the last two in the background, never while a gateway waits on a session
(RP-3 §9), and may give a message up when the mail server does not have it after a time: neither
changes what the radio offers.

What the post office itself submits to its mail server (the email of mail sent by radio, its
notices) is not made a RadioPost message again.

### 2.7 Lists

A list (RP-5 §6.9) takes email from its senders as it takes RadioPost messages from them (RP-5
§5.4), and the post office delivers it to the members.

**An address at the mail server.** A mail server refuses an address it does not know, so the
post office gives each list one there, a mailbox or an alias, when the list is made. Nothing is
kept at it: when the door takes a message for a list, it SHOULD tell the mail server to leave
the list's address out of its delivery, since the post office delivers the message. Stalwart's
MTA hooks take a `deleteRecipient` modification for that, or the action `discard` when every
recipient was a list; the MTA Hooks draft takes a `delete` of the recipient's place in
`/envelope/to`, or the action `discard`.

**At the door.** A recipient that is one of the post office's lists is judged by §2.1's table,
with these rows in the place of its first three:

| When | Check | Refusal |
|---|---|---|
| `RCPT TO` | The envelope sender is one of the list's `senders` (RP-5 §6.9), compared as RP-0 §6.2 says. The null sender is not. | `550 5.7.1` |
| `DATA` | The `From:` address is one of the list's senders, and the message passes DMARC for the `From:` domain, or a DKIM signature on it passes for that domain. | `550 5.7.1` |

The size, encryption and executable rows apply as they stand, and a refusal for one recipient is
a refusal for all, as §2.1 says. A list writes to every member, so the email must prove its
sender: an account's accept list takes a `From:` it names unless DMARC fails, a list only when
DMARC or DKIM passes. A known RadioPost post office's user (RP-1 §7.5) writes to a list here
only as one of its senders. The refusal text names the list:

```
550 5.7.1 <ares@radiopost.org> is a list: only its senders may write to it, each
550 5.7.1 from their own address.
```

**Mail a user submits** (§2.6) to a list is taken when its `From:` address is one of the list's
senders and is the address the user signed in as. Otherwise it is refused at `DATA` with
`550 5.7.1`, for every recipient. A list counts as a recipient here for §2.6's encryption and
executable checks, since its mail goes on the air.

**The message.** An email taken for one or more lists becomes one RadioPost message (§2.4), with
one content ID, for every recipient here: the accounts the envelope names, then each list's
members who are accounts here, each once, the sender left out. Its attachments are carried within
the smallest `attach_bytes` among them (§2.4 step 5). The post office delivers it as it delivers
a RadioPost message to the list (RP-5 §6.9): into each of their mailboxes with a serial of its
own, its copies placed at the list's gateways too (RP-5 §5.8), and kept for who has it. It is
third-party mail (§5.1) unless it came with §4's part and that part was used. A list the envelope
names is delivered to whether or not `To:` or `Cc:` names it, as when it was in `Bcc:`.

**The list's copy.** Each member who did not have the email itself gets the list's copy: every
member but the sender and those the envelope, `To:` or `Cc:` names. A member here gets it in
their mail-server mailbox (§2.6), and a member elsewhere by email. A member of two of the lists
gets one copy, from the first list in the envelope's order. The copy is the email as it came,
its header fields in their order, with these changes:

* `From:` becomes the list's address, its display name the sender's (or the sender's address
  when there is none), ` via ` and the list's name (or its address when it has none):
  `From: Maria Alvarez via DeKalb ARES <ares@radiopost.org>`. The post office's mail server signs
  mail from its own domains only, and a copy that kept the sender's `From:` would fail DMARC at
  the member's provider.
* `Reply-To:` is the sender's address, unless the sender wrote one, which stays: a reply reaches
  the sender, not the list.
* `List-Id:` (RFC 2919) names the list, its address with `.` for `@`:
  `List-Id: DeKalb ARES <ares.radiopost.org>`. A `List-Id:` that came with the email goes.
* The sender's `Sender:`, `Return-Path:` and `DKIM-Signature:` fields go: the change breaks the
  signatures, and the mail server signs the copy for the list's domain.

The new fields come first (`From:`, `Reply-To:` when written, `List-Id:`), then the email's own,
then its body as it came. The `Message-ID` is kept, so §2.6 finds the copy in a member's mailbox
here. The copy's envelope sender is `postmaster@` the list's domain, so failure reports reach the
operators, not the sender. A copy of mail that came with §4's part keeps the part: a RadioPost
post office that receives the copy converts the email, since §4's check of the recipient against
the message's `to` and `cc` fails for a member.

Test vectors: `vectors/email-door.json`'s `lists` and `list_submissions`; `vectors/lists.json`'s
`email`.

---

## 3. Mail leaving for the Internet

### 3.1 Making the email

A message handed in by radio (RP-5 §5.4) leaves from the post office of its sender's address, never
from a gateway, so that its DKIM signature and SPF match its domain.

| Header | From |
|---|---|
| `From:` | `from`, with the account's display name. |
| `To:`, `Cc:` | `to`, `cc`. |
| `Date:` | `date`, as RFC 5322 date-time in UTC, written `+0000`: `Mon, 09 Nov 2026 14:30:00 +0000`. |
| `Subject:` | `subject`, encoded if needed (RFC 2047). |
| `Message-ID:` | `<` the content ID in base32 `@` the sender's domain `>`: `<kdj2eowb2e7wqq4y5ttq@radiopost.org>`. |
| `In-Reply-To:`, `References:` | When `reply_to` names a message whose `Message-ID` the post office knows: the email the message was made of (§2.4, step 8), or the email this post office sent for it (this table's `Message-ID`). The first wins where it knows both. |
| `Radio-Path:` | §3.2. |
| `Importance:` | `high` when `priority` is 1 or 2. |
| `MIME-Version`, `Content-Type` | `text/plain; charset=utf-8` for the body; `multipart/mixed` with base64 parts when there are `files` or the part of §4. The text is `7bit` when it is ASCII with no line over 998 bytes, and `quoted-printable` UTF-8 otherwise. |

A message with a form (RP-2 §8) is written as the form's text (RP-2 §8.4): with the template when
the post office holds it, as every post office SHOULD for RadioPost's published templates, and as
the values by number when it does not. The text replaces the `body`, which that text already ends
with.

A form written with its template that holds positions (RP-2 §8.1's `position`, a field's value or
a `rows` field's cell) SHOULD have a map link for each, so that a mail program opens the place:
after the form's own lines and before the `body`, an empty line, `Maps:`, and one line for each
position, in the form's order (a `rows` field's cells row by row, its columns in order):

```
<label>: https://www.openstreetmap.org/?mlat=<lat>&mlon=<lon>#map=<zoom>/<lat>/<lon> geo:<lat>,<lon>
```

`<lat>` and `<lon>` are the coordinates as RP-2 §8.4 writes them. The `geo:` URI (RFC 5870) ends
with `;u=` and the distance in metres when the position has one. `<zoom>` is 17, or with a distance
15 from 100 m, 12 from 1 km, 9 from 10 km and 6 from 100 km. A field's label is its own; a cell's
is its field's label, `, row `, the row's number from 1, `, ` and its column's label. The link is
OpenStreetMap's, which any mail program makes clickable; the `geo:` URI is for map applications and
programs that read the email. A position goes to openstreetmap.org only if the reader clicks.

```
Maps:
Location: https://www.openstreetmap.org/?mlat=33.78123&mlon=-84.38765#map=17/33.78123/-84.38765 geo:33.78123,-84.38765;u=25
```

The body ends with a short footer, after the usual signature line of two dashes and a space, so
that mail programs leave it out of replies. The post office MAY reword it:

```
-- 
Sent by amateur radio through RadioPost. Please reply in plain text, under 20 kB.
Amateur radio carries no business content.
```

Then the post office DKIM-signs the message for the sender's domain and sends it, directly or
through a relay.

### 3.2 The `Radio-Path` header

Records which station sent the message by radio, through which gateway, and when:

```
Radio-Path: KK4ODA via N1CALL-10; at=2026-11-09T14:40:41Z; session=d4a91c07e2b35f68
```

* first, the operator's callsign from the session statement;
* `via`, the gateway's callsign and, after forwarding, `via` each further gateway of the path
  in order (RP-7 §3.1, RP-5 §5.6);
* `at`, the session's start (`started`, RP-5 §5.2), ISO 8601 in UTC;
* `session`, the gateway's session ID (RP-3 `WELCOME` key 2) in hex, as the gateway gave it in
  `gateway_session` (RP-5 §5.2).

Test vectors: `vectors/email-out.json`: Facundo's two messages of `vectors/session-01.json`, one
with §4's part, and a priority message with a subject and text that are not ASCII.

### 3.3 Bounces

A delivery failure report (RFC 3464) for a message sent from RadioPost becomes a short message in
the sender's mailbox: from `postmaster@` the domain, to the sender, dated when the report arrived,
subject `Not delivered: ` and the original subject, and `reply_to` the content ID of the message that
failed. Its body has one line for each recipient whose `Action` is `failed`: the address, a colon,
and the reason, which is the `Diagnostic-Code` without its type (`552 5.2.2 Mailbox full`), or the
`Status` when there is none. It is not itself bounced. Test vectors: `vectors/email-in.json`,
`bounce`.

---

## 4. Between RadioPost post offices

Mail between two RadioPost post offices is ordinary email (§3, then §2). To keep the original
message, its content ID and its proof across the hop, the sending post office SHOULD add one MIME
part when **every** recipient in that SMTP transaction is at a RadioPost post office it knows
(RP-1 §7.5):

```
Content-Type: application/radiopost-message
Content-Transfer-Encoding: base64
```

The part holds a CBOR map (RP-0 §4.1): `1` the air form (RP-2 §4), `2` the sender's credential, `3`
the session statement's encoding (RP-1 §6.2), `4` its signature, `5` `started` (RP-5 §5.2); all byte
strings but `5`, an integer.

The receiving post office checks the proof as RP-1 §6.3 says for a statement relayed later, with the
credential and `time` checked against `started`. Then it checks that the message's content ID is in
the statement, that its `from` is the statement's address (RP-0 §6.2), and that the recipient of
this SMTP transaction is in its `to` or `cc`. If all pass, it uses that message, with its priority
and content ID, instead of converting the email (§2.4). If any fails, it converts the email as usual
and drops the part. Test vectors: `vectors/email-in.json`, `between`.

A recipient's mailbox that already holds a message with the same content ID (it came first over
a post office link, RP-5 §5.10) is not given it again: the post office files the message once
for each recipient, whichever road brings it first.

---

## 5. The rules

### 5.1 Third-party traffic

Under US rules (47 CFR §97.115, e-CFR current to 2026-11-05) a station may transmit a message for a
third party to any station under US jurisdiction. To a station under a foreign government it may do
so only for emergency or disaster relief, or where that government has an arrangement with the US.
The restriction does not apply to a third party eligible to be a control operator, that is, a
licensed amateur. What decides is where the receiving station is, not where the sender is.

* **Flagged at the post office.** Mail whose sender is not shown to be licensed is **third-party
  mail**: every message made from an email (§2.4), mail a user submits from a mail program
  included (§2.6), unless it came with the RadioPost part of §4 and that part was used. Mail a RadioPost user handed in (RP-5 §5.4, §5.6, §6.6) is not. The post office
  marks it in waiting entries and copies (RP-5 `third_party`), and gateways carry the mark on the air
  (RP-3 §5.2, the flag `third-party`).
* **Checked at the gateway.** A gateway hands third-party mail to a station, a user or a cut-off
  gateway collecting forward items (RP-7 §4.3), only when that station is in the gateway's own
  country or in one with an arrangement, by the gateway's country's table below. Otherwise it
  leaves the message out of `waiting`, so that it stays at the post office, and says how many it
  held back in a `NOTICE` (RP-3 §5.10). Emergency or disaster relief abroad is the control
  operator's decision, never the program's.
* **Where the station is** comes from the callsign it operates under (`HELLO` `operator`). A part
  before or after a `/` that is not itself a whole callsign (a prefix, a digit, then one to four
  letters) names it: `VE3/KK4ODA` and `KK4ODA/VE3` are in Canada, `W4/G4ABC` in the US. `/P`, `/M`,
  `/QRP`, `/A` and a lone digit are ignored. `/MM` and `/AM` name no country, so such a station gets
  no third-party mail. Otherwise the callsign's own prefix names it. A station's prefix matches a
  table entry that it begins with.
* **Identification.** At the end of an exchange of third-party traffic with a station in another
  country, a US station also transmits that station's callsign (§97.115(d)): the modem's
  identification, or the operator, must carry both (RP-4 §8).

A gateway reads these rules from its country's rules file, the same file Aether HF checks its
transmissions against ([country rules](../docs/design/14-country-rules.md)): the file's
`third_party` block says `arrangements` (the country's own prefixes and the arrangements, as in the
US table below), `any` (any amateur station) or `none`. A gateway whose country has no file is in
safe mode and hands third-party mail to nobody. A file not yet checked by a local amateur or the
national society is marked as a draft, and the gateway's Setup says so; the program still follows
it. A new country or a correction comes with the rule cited.

**United Kingdom** (a draft, read from Ofcom's licence booklet OFW611 of 21 February 2024 on
2026-12-25, not yet checked by a UK amateur): a licensee may pass messages for a third party
(Conditions 6(14) and 6(19)), with no list of countries, so `any`.

**United States.** A station is under US jurisdiction when its prefix begins with K, N or W, or is
AA to AL. Arrangements, as the ARRL lists them
([arrl.org/third-party-operating-agreements](https://www.arrl.org/third-party-operating-agreements),
read 2026-11-09); `LO`–`LW` stands for every prefix from `LO` to `LW`:

| Prefixes | Country |
|---|---|
| V2 | Antigua and Barbuda |
| LO–LW | Argentina |
| VK | Australia |
| V3 | Belize |
| CP | Bolivia |
| E7 | Bosnia-Herzegovina |
| PP–PY | Brazil |
| VE, VO, VY | Canada |
| CA–CE | Chile |
| HJ–HK | Colombia |
| D6 | Comoros |
| TI, TE | Costa Rica |
| CM, CO | Cuba |
| HI | Dominican Republic |
| J7 | Dominica |
| HC–HD | Ecuador |
| YS | El Salvador |
| C5 | The Gambia |
| 9G | Ghana |
| J3 | Grenada |
| TG | Guatemala |
| 8R | Guyana |
| HH | Haiti |
| HQ–HR | Honduras |
| 4X, 4Z | Israel |
| 6Y | Jamaica |
| JY | Jordan |
| EL | Liberia |
| V7 | Marshall Islands |
| XA–XI | Mexico |
| V6 | Micronesia |
| YN | Nicaragua |
| HO–HP | Panama |
| ZP | Paraguay |
| OA–OC | Peru |
| DU–DZ | Philippines |
| V4 | St. Kitts and Nevis |
| J6 | St. Lucia |
| J8 | St. Vincent and the Grenadines |
| 9L | Sierra Leone |
| ZR–ZU | South Africa |
| 3DA | Eswatini |
| 9Y–9Z | Trinidad and Tobago |
| TA–TC | Turkey |
| GB | United Kingdom |
| CV–CX | Uruguay |
| YV–YY | Venezuela |
| 4U1ITU | ITU, Geneva |
| 4U1VIC | VIC, Vienna |

Pitcairn Island (VR6) has an informal arrangement for medical emergencies, urgent needs and its
residents' personal matters; a program cannot judge those, so it is not listed.

Test vectors: `vectors/third-party.json` (where twenty stations are, which may be handed
third-party mail, what a gateway lists to four of them); the flag in `vectors/api-exchanges.json`
and the session files.

### 5.2 Business and encryption

* **Business.** The refusal text and the footer say amateur radio carries no business; operators
  stop traffic that breaks the rules once they know of it (§97.219(c)).
* **Encryption** is refused wherever an email becomes a RadioPost message: at the door (§2.1,
  §2.7), and in mail a user submits to an account or a list here (§2.6). So no email puts anything encrypted on
  the air (§97.113(a)(4)).

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0. |
| 0.2.0 | 2026-11-09 | The door (§2.1): checks in order, the null sender and delivery reports, what is encrypted, which attachments are executable; how accept lists match (§2.2). Making the message (§2.4): addresses and dates, normalised text, a precise rule for quoted history, attachments by `attach_bytes`, held files. Mail out (§3): the date's form, the transfer encoding, the signature line `-- `, `Radio-Path`'s session from RP-5's `gateway_session`; a bounce's form (§3.3). Between post offices (§4): the part's types, and the checks, recipient included. Test vectors. |
| 0.2.1 | 2026-11-09 | §2.2: how writing to an address adds it, and how that is turned off, are RP-5 §6.5 and §6.3. |
| 0.2.2 | 2026-11-09 | §3.2: after forwarding, `Radio-Path` names each gateway of the path (RP-7). |
| 0.3.0 | 2026-11-09 | Third-party traffic (§5.1), from §97.115's text: the receiving station's country decides, not the sender's; the post office flags mail whose sender is not shown to be licensed; the gateway hands it only to stations of its own country or one with an arrangement, read from the operating callsign, with the US table from the ARRL's list; §5 becomes normative. |
| 0.3.1 | 2026-11-09 | §3.1: the example `Message-ID` holds a real content ID (RP-0 §6.3) |
| 0.4.0 | 2026-11-10 | §2.1: one `DATA` reply for every recipient: when they differ, the first refusal refuses the message. Found by building the door. |
| 0.5.0 | 2026-11-10 | §2.1: the door judges only the post office's accounts, so `postmaster@` and other mailboxes of the mail server reach it (the door had refused them). The DMARC and DKIM verdicts are the mail server's when it gives them, else the post office's own checks (Stalwart 1.1 gives its hooks none), and never the message's own `Authentication-Results`; a check that cannot be finished for now answers `451 4.7.1`. Found by setting up the pilot's server. |
| 0.6.0 | 2026-11-10 | §2.5: held attachments asked for: the message they come in, split by `max_air_bytes`, one too large for the air refused. RP-5 §5.3 had said they come later as a new message and nothing more. |
| 0.6.1 | 2026-11-12 | §2.1, §2.2, §4: the post offices a post office knows are RP-1 §7.5's (RP-1 0.6.0). |
| 0.7.0 | 2026-11-13 | §2.6, one mailbox: mail a user submits from a mail program is not judged at the door, becomes the RadioPost message of each recipient here (third-party, §5.1) and fills the sender's accept list; mail sent by radio to accounts here also reaches the mail server as §3.1's email, and a recipient here with no account gets only the email; mail read in a mail program is matched by `Message-ID`. Nothing said what became of mail a user sent from a mail program to another user of the same post office, which never reached the radio. |
| 0.8.0 | 2026-11-15 | §2.6, one mailbox, the rest of it: mail an account sends by radio goes into its Sent folder as §3.1's email, read; mail picked up by radio is marked read in the mail server, mail that reaches it later when it arrives; both in the background. A mail program had shown neither, so a user reading in both saw mail they had read by radio as new, and none of what they had sent by radio. |
| 1.0.0 | 2026-11-15 | Stable (D41). §3.1: a reply restores its thread from the email this post office sent for the message it answers, as well as from one that came in (gap G17). Test vectors: `facundo-followup`. |
| 1.1.0 | 2026-11-15 | §3.1: a message with a form becomes the form's text (RP-2 1.1.0 §8.4). A post office that does not yet write it sends the message's `body` as before, which is all it must do until it holds the templates. Test vectors: `shelter3-213` in `email-out.json`. |
| 1.2.0 | 2026-11-24 | §2.4: the message made of an email has its addresses in lowercase, both parts (RP-0 1.5.0 §6.2); only the domains had been. §4: the message's `from` is the statement's address as RP-0 §6.2 compares them. Test vectors: `jorge-outlook` in `email-in.json` writes its addresses in capitals. MINOR, announced (RP-0 §8.4): a post office should lowercase the addresses it takes from an email; nothing a receiver takes changes. |
| 1.3.0 | 2026-11-24 | §3.1: a form's positions get a map link each in the email, an OpenStreetMap link and a `geo:` URI (RFC 5870) under `Maps:` after the form's lines ([the forms design](../docs/design/06-forms.md), step 3; the author's choice of both links). Test vectors: `shelter3-storm` and `shelter3-206` and the zooms (`map_zooms`) in `email-out.json`. MINOR, announced (RP-0 §8.4): a SHOULD; a post office that writes no maps still sends the form's text. Post offices should add them. |
| 1.4.0 | 2026-11-26 | §2.6: mail a user submits from a mail program is refused at `DATA` (`554 5.7.1`) when a recipient is an account here and §2.1 finds it encrypted or carrying an executable attachment; a submission with no recipient here is the mail server's alone. §5.2 names both places. Such mail had become a RadioPost message unjudged, so a user could put encrypted mail on the air, against §97.113(a)(4). Test vectors: `submissions` in `email-door.json`. MINOR, announced (RP-0 §8.4): nothing another program sends or reads changes; a post office that makes messages of submitted mail should add the refusal. |
| 1.5.0 | 2026-11-30 | §2.7, email to a list ([lists](../docs/design/08-lists.md) §9, D55): a list has an address at the mail server, which keeps nothing; the door takes a list's mail from its senders alone, shown by DMARC or DKIM for the `From:` domain, and a submission from a sender signed in as its `From:` address; the post office makes one RadioPost message for every account here and delivers it as list mail by radio; each member who did not have the email gets the list's copy, from the list's address with the sender in `Reply-To:` and a `List-Id:`. §2.1, §2.6 and §5.2 name lists. Email to a list had been refused at the mail server, so a coordinator with the Internet and no radio could not write to one, and a member's reply to all by email lost the list. Test vectors: `email-door.json`'s `lists` and `list_submissions`, `lists.json`'s `email`. MINOR, announced (RP-0 §8.4): a post office that holds no lists does nothing new; one that holds them should take their email. |
| 1.6.0 | 2026-12-18 | §2.4 step 5: a held attachment that cannot travel by radio even alone is marked `too_large` (RP-2 1.6.0). A user had asked for a 450 kB PDF on the air, and §2.5 refused it, as it must, with nothing in the message to warn them. Test vectors: `maria-too-large` in `email-in.json`. MINOR, announced (RP-0 §8.4): a post office should mark such attachments; what §2.5 refuses is unchanged. |
| 1.7.0 | 2026-12-25 | §4: a message whose content ID a recipient's mailbox already holds is not filed again for that recipient, whichever road brought it first (RP-5 1.17.0 §5.10, a post office link). An email that repeated mail a radio link had carried would have reached the user twice. MINOR, announced (RP-0 §8.4): a post office without links sees no change. |
| 1.8.0 | 2026-12-25 | §5.1: a gateway reads its country's third-party rules from the country's rules file, which Aether HF shares ([country rules](../docs/design/14-country-rules.md)); a country with no file hands third-party mail to nobody, where the text had said its operator would enter its own country's prefixes, which no program asked for. A United Kingdom draft (`any`, Ofcom's Conditions 6(14) and 6(19)). The US table is unchanged. MINOR, announced (RP-0 §8.4): a US gateway does what it did; a gateway elsewhere follows its file or hands nothing on. |
