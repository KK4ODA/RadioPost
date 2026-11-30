# RadioPost: lists, for instructions to a group

| | |
|---|---|
| **Status** | Accepted; built |
| **Version** | 0.3.0 |
| **Updated** | 2026-11-30 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [The wishlist](02-wishlist.md), W60; [RP-5](../../spec/rp-0005-post-office-api.md) §5.8, §6.9, §7.8; [RP-6](../../spec/rp-0006-email.md) §2.7; [RP-7](../../spec/rp-0007-forwarding.md) §4.4; D54, D55 |

A **list** is an address at a post office whose mail goes to its members. Only the list's senders
may write to it, its owners change it, and its senders can see which members have picked up each
message. The post office places list mail at the list's gateways as well as at each member's
usual ones, and it tells those gateways who is on the list, so that a gateway cut off from the
Internet can hand an instruction from the emergency coordinator to every member who reaches it.
The author asked for it on 2026-11-30, from DeKalb County ARES's communications plan, and accepted
the four steps of §3 to §6. The work is RP-5 1.9.0 (MINOR, announced) and RP-7 0.13.0: no
change to the air, to messages or to sessions. Email to a list (§9), asked for the same day, is
RP-6 1.5.0 §2.7.

---

## 1. The need

DeKalb County ARES's *Initial Contact Plan* (August 2026 draft v2) has the emergency coordinator
(EC) and the assistant (AEC) send deployment instructions to every member, and has members check
their mail during an event, looking for them. It asks the EC to keep "a standing Condition 3
distribution list of member callsigns ... You can just paste the comma-separated list of
callsigns into the To: field in RMS Express", and to deposit the same instructions at the local
gateway by radio, addressed to each member's callsign, so that a member who reaches the gateway
finds them with no Internet anywhere. Its *Winlink Plan for Deployments* (2026-10-19) lists what
failed in the October 1, 2026 exercise: messages between two teams never delivered, a message
sent to a station that was not checking, and no agreed addresses.

Winlink leaves the EC four jobs: keeping the roster in one program, pasting it into **To**,
knowing which gateway each member will reach, and finding out who read the instructions. The
last one has no answer at all.

---

## 2. What exists

* **Groups** (W2, the client's `groups.json`): a group typed in **To** puts in every member's
  address. It is the plan's pasted roster, built into the client. The roster lives in one client,
  so the EC's and the AEC's can differ; any member can write to the whole group; a reply to all
  goes to everyone. Every address goes on the air: 40 addresses are 815 bytes in CBOR and 208
  deflated (measured with made-up callsigns), 31 s of each member's download at Aether's tone-36
  (54 bit/s) and a fraction of a second on its OFDM rungs or on packet.
* **Copies placed ahead** (RP-5 §5.8): mail sent while the post office is reachable waits at each
  member's usual gateways before the Internet goes.
* **Local delivery** (RP-7 §4.4, D24): a cut-off gateway hands mail between its local users,
  those it received a copy for in the last 30 days. It is RadioPost's counterpart of the RMS Relay
  local pickup the plan relies on at Stone Mountain. RMS Relay adds anyone who connected and keeps
  them 90 days.
* **Role mailboxes** (RP-1 §1): `gt1@`, one credential per operator. They are the go teams'
  tactical addresses.
* **The sender check**: a gateway checks the caller's credential, and the post office refuses a
  message whose `from` is not the session's account (RP-5 §5.4). Mail from the EC's address came
  from the EC.
* **Alerts** (RP-8): a line of up to 100 bytes to a circle, by broadcast. It suits a wake-up
  ("instructions posted, check your mail"); the instructions themselves need mail.
* **Mail levels** (W51): mail from an address or a group can sound as **Important** or
  **Time-sensitive**.

---

## 3. Lists at the post office

### 3.1 What a list is

A list is an address at one of the post office's domains that is no account and holds no
credential. It has a `name`, and four sets:

| Set | Who | May |
|---|---|---|
| `owners` | Addresses | Change the list: its name and all four sets (§3.3). |
| `senders` | Addresses | Write to it, and see who has its messages (§6). |
| `members` | Addresses, here or anywhere | Receive its mail. |
| `gateways` | Callsigns | Hold its mail for every member here (§4). |

An address may be in several sets: an EC is usually an owner, a sender and a member. A role
mailbox may be any of them; its operators share what it may do. Members elsewhere, at another
post office or at an ordinary email provider, receive list mail as the post office sends any mail
on (RP-6 §3).

The post office's operators make a list and name its first owners (§7.8 of RP-5), and may remove
it. Its owners keep it. A list's limits: 1 000 members; 100 owners, senders and gateways each.

### 3.2 Writing to a list

When the post office takes a message (RP-5 §5.4, §5.6, §6.6) whose `to` or `cc` names one of its
lists:

* **From one of its senders**, the message goes into the mailbox of each member who is an account
  here, as mail between accounts does, and on to each member elsewhere. It is one message with one
  content ID: each mailbox gives it a serial of its own. A member who is also named in `to` or
  `cc`, or in two lists the message names, gets it once. The sender gets no copy of their own.
* **From anyone else**, the whole message is refused `not-authorized`, with a text that names the
  list. The sender learns at once, in the gateway's `RECEIPT`, and can send again without the
  list.

Refusing the whole message is the simplest rule a sender can follow. Taking it for the other
recipients and dropping the list would deliver it to some and not to others, and say nothing.

The message on the air carries one address, the list's: about 20 bytes (21 for
`dkares@radiopost.org` in CBOR) instead of 815 for 40 members.

### 3.3 Keeping a list

An owner reads the list with `GET /lists` and replaces it whole with `PUT /lists/{address}`, as a
client changes its settings (RP-5 §6.3). An owner cannot remove the last owner. Operators use
`/office/lists`, which may also change a list whose owners have all gone.

---

## 4. List gateways

A list names the gateways its mail is held at for every member who is an account here: in the
county's case, every gateway members are likely to reach. Each list message's copy for a member is
placed at the list's gateways as well as at the member's usual ones (RP-5 §5.8), at each gateway
once and only where the gateway's record holds copies. A member who reaches any county gateway
while it is cut off finds the instructions there, not only at the gateway they named as usual.

This needs no change to gateways: these are ordinary copies, each served to its addressee only.
It also makes every member a local user at every list gateway for 30 days (RP-7 §4.4), so a list
message sent at least once a month keeps local delivery between members working at every county
gateway. The Winlink plan already mails the address directory to every member after each change;
sent to the list, the same message keeps the members local.

A gateway's record says how many users it holds copies for (`copies.users`); a list of more
members than that fills it, and the gateway keeps copies for the first ones only. An operator
sizes `copies.users` for the county's roster.

Nothing here depends on the modem. A county's list gateways may answer on Aether HF, on 2 m packet
through RadioPost's AGWPE adapter, on VARA FM, or on Aether FM once it is built (Aether's Phase
10): the lists ride the post office's API and the copies, never the air.

---

## 5. Lists at a cut-off gateway

Placing copies covers mail sent while the post office is reachable. The EC may also hand
instructions to a gateway that is already cut off. RP-7 §4.4's local delivery reads only the
addresses in `to` and `cc`, so a list address names no local user there. So the post office tells
the gateways that need it who is on each list:

* **`list` items.** The post office places a `list` item in the gateway's `/copies` stream (RP-5
  §5.8): the list's address, senders and members. It places one whenever what the gateway holds of
  the list would change, at each gateway in the list's reach: its `gateways`, and the usual
  gateways of its members here, those whose records hold copies. A gateway that leaves the reach,
  or a list that is removed, gets an item with no members, which ends it. A gateway that does not
  know the kind ignores it, as before.
* **Expansion.** A cut-off gateway reads a list address in `to` or `cc` as naming the list's
  members, when the message's `from` is one of the list's senders, and keeps the message for each
  of them who is a local user (RP-7 §4.4). It refuses, in its `RECEIPT`, a message from anyone else
  that names a list it holds, `not-authorized`, as the post office would. Either way the message
  goes to the post office with the record.

The `list` items ride the stream the gateway already polls, under the rule that serves a gateway's
items only to that gateway (RP-5 §5.8, *Whose items*): no new endpoint, timer or document. A
change before the cut reaches the gateway at its next poll, within seconds.

---

## 6. Who has it

The post office keeps each list message for 30 days with the members it went to. A sender or an
owner asks `GET /lists/{address}/messages` and gets, for each message, each member's state:

* `picked`, with the time the post office learned it: picked up from the post office, from a
  copy, or from a cut-off gateway's local delivery once that gateway's record arrived;
* `waiting`: in the member's mailbox, not yet picked up;
* `sent-on`: the member is elsewhere, and the post office cannot know.

The client shows it under the message in **Sent**: "Picked up by 23 of 41", and who is still
waiting. It answers the exercise's "a message went to a station that was not checking": the EC sees
who has not picked up, and calls them by voice.

Pickups reach the post office when a session's gateway is online, or with the cut-off gateway's
record later; until then a member who picked up locally shows `waiting`. The EC reads the list
over the Internet. With no Internet, the EC's client says it cannot ask.

---

## 7. The client and the desk

* **Lists** in Addresses: the lists the user is in, from `GET /lists`, kept for when the Internet
  is down. A sender writes to one in a click; an owner changes its name, owners, senders, members
  and gateways. **Refresh** fetches them again.
* **To** offers lists by name, as it offers groups, and puts in the list's one address.
* **Reader**: mail to a list says so in its header, and **Reply all** leaves the list out: a
  member who is not a sender would be refused, and a sender rarely means to write to everyone.
* **Sent**: **Who has it** under a message to a list the user is a sender or owner of.
* **Mail levels**: a list has a level of its own (W51), so an EC's instructions can ring as
  **Time-sensitive** while the list's other mail stays **Normal**.
* **The post office's desk**: a **Lists** tab makes a list with its address, name and first
  owners, shows each list with its counts and whether the mail server has its mailbox (§9.1,
  **Make mailbox**), and removes one.
* **Command line**: `radiopost lists` (the lists the user is in), `radiopost lists who ADDRESS`
  (who has each message), `radiopost lists set ADDRESS` (an owner's change); on the server,
  `radiopost-po lists`, `radiopost-po list --make ADDRESS --name NAME --owner ADDRESS` and
  `radiopost-po list --remove ADDRESS`.

---

## 8. Compatibility

* **RP-5 1.9.0** (MINOR, announced, RP-0 §8.4): §5.4's refusal of a message naming a list its
  sender may not write to; §5.8's `list` items, copies at a list's gateways, and `placing` true
  for a list's gateway; §6.9, the user's endpoints; §7.8, the operators'. An implementation that
  offers no lists has nothing to do. A gateway ignores an item of a kind it does not know (now
  said in §5.8).
* **RP-7 0.13.0** (Draft): §4.4's expansion and refusal.
* **RP-6 1.5.0** (MINOR, announced): §2.7, email to a list (§9). RP-5 1.9.1 points §6.9 to it.
* **No change** to RP-2, RP-3 or RP-4. A list address is an address; a client that knows nothing
  of lists can write to one and read its mail.
* An older gateway holds list copies and expands nothing. Mail handed to it while cut off reaches
  the members when its record reaches the post office.

---

## 9. Email to a list

A coordinator with the Internet and no radio writes to the list from an ordinary mail program,
and a member's **Reply all** by email reaches the list as well as everyone else. Before this, the
mail server had no mailbox for a list's address, so it refused such an email ("mailbox does not
exist") before the door saw it. The author asked for it on 2026-11-30 ("ok, build it"). It is RP-6
1.5.0 §2.7, with no change to the air or to gateways.

### 9.1 An address at the mail server

Stalwart checks a recipient against its directory and refuses one it does not know, `550 5.1.1
Mailbox does not exist`. So the post office makes a mailbox for each list when the list is made,
the way it makes an account's (`mailboxes::make`: Stalwart's JMAP, or the operator's command),
named as the list is. Nobody signs in to it: its password is neither shown nor kept. The desk's
**Lists** tab says whether each list has one and offers **Make mailbox**, and Health fails a list
without one.

Nothing stays in that mailbox. When the door takes a message for a list, its answer tells the
mail server to leave the list's address out of the delivery: `deleteRecipient` in Stalwart's MTA
hook response, or `discard` when every recipient was a list (read in Stalwart's
`crates/smtp/src/inbound/hooks/`, 2026-11-30: a hook's modifications at `DATA` are applied to the
envelope, and `discard` answers the client 250 and delivers nothing). The post office delivers it
instead. A mailbox that took the list's mail would fill to its quota, and then the mail server
would refuse the list's email.

### 9.2 Who may write

The list's senders, as by radio, and only when the email shows that it is theirs:

* **From the Internet**, the envelope sender must be one of the senders at `RCPT TO`, and the
  `From:` address one of them at `DATA`, with DMARC passing for the `From:` domain or a DKIM
  signature passing for that domain. An account's accept list takes a `From:` it names unless
  DMARC fails; a list writes to every member, so it asks for more. Gmail, Outlook and Yahoo sign
  their users' mail, so a coordinator writing from one of them passes.
* **From a mail program signed in to the post office**, the `From:` address must be one of the
  senders and the address the user signed in as.

Then the door's other checks apply as for an account: size, encryption, executables. A refusal
names the list: `<ares@radiopost.org> is a list: only its senders may write to it, each from their
own address.`

### 9.3 The message and the copies

The email becomes one RadioPost message, with one content ID, for every account it reaches: the
accounts its envelope names, then each list's members here, the sender left out. Its attachments
are carried within the smallest `attach_bytes` among them; the others are held, and each member
asks for them as usual (RP-6 §2.5). It is delivered as list mail by radio: a serial in each
mailbox, copies at the list's gateways, who has it. It is third-party mail, as every message made
from an email is, unless it came from another RadioPost post office with RP-6 §4's part.

Members who did not have the email itself get **the list's copy**: the email as it came, from the
list's address. A copy that kept the sender's `From:` would leave the post office's server
unsigned for the sender's domain and fail DMARC at the member's provider; Yahoo and AOL publish
`p=reject`. So the copy's `From:` becomes `Maria Alvarez via DeKalb ARES <ares@radiopost.org>`,
its `Reply-To:` the sender (unless the sender wrote one), and a `List-Id:` names the list; the
sender's `DKIM-Signature:`, `Sender:` and `Return-Path:` go, and the mail server signs it for
radiopost.org. Its `Message-ID` is kept, so a member's mail program and RP-6 §2.6's matching find
it. It leaves from `postmaster@`, so bounces from dead addresses reach the operators. Members here
get the copy in their mail-server mailbox, members elsewhere by email; a member named in the
envelope, `To:` or `Cc:` gets none, having the email already.

The copy waits in `outgoing` with the rest of the mail going on, and leaves as it is (`Outgoing`'s
`email`), not remade from the RadioPost message: a member reading by email gets the attachments
the radio held, and no radio footer on mail that never went by radio.

---

## 10. Not built

* **The RadioPost part in a list's copy.** Mail from another RadioPost post office's user can
  carry RP-6 §4's part. The list's copy keeps it, and a member's mail program shows it as an
  attachment of an unknown type. Taking it out needs MIME surgery on the email as it came.
* **Expansion by an older gateway** (§8).
* **Pickup times from gateways.** `picked` carries the time the post office learned it.
* **Moderation.** A non-sender's message is refused, never held for an owner.
* **A wake-up by alert.** An RP-8 circle alert ("instructions posted") is sent by hand.

---

## 11. Tests

* `vectors/lists.json` (from the reference `rpref/po.py`): the story of DeKalb ARES's list at
  radiopost.org (made at the desk, kept by its owner, written to by a sender, refused for a
  member, copies placed at the list's gateways, `list` items placed and ended, who has it), cases
  for each refusal, and the cut-off gateway's expansion and refusal (RP-7 §4.4). Every verdict is
  written out in `make.py` from the specification.
* The post office replays the story and cases exactly (`postoffice/tests/vectors.rs`); the core
  library replays the gateway's expansion (`radiopost/tests/lists.rs`); the gateway keeps `list`
  items, expands while cut off and refuses a non-sender (`gateway/tests/lists.rs`); the client
  fetches and changes a list and asks who has its mail against the real post office service
  (`app/client/tests/lists.rs`), and leaves a kept list out of **Reply all** (`compose.rs`).
* Email to a list (§9): `vectors/email-door.json`'s `lists` (fourteen cases at the door) and
  `list_submissions` (seven), and `vectors/lists.json`'s `email` (seven emails: who gets the
  message, `attach_bytes`, each copy byte for byte), from the reference's `rpref/mail.py`, replayed
  by `postoffice/tests/email.rs`; `postoffice/tests/list_email.rs` runs the door's hook, a
  submission, who has it and the copies leaving through a running post office; the backup's door
  judges a list from its snapshot (`postoffice/tests/backup_mx.rs`).

---

## 12. The author's decisions (2026-11-30)

1. **Lists at the post office**, as §3: senders, owners, members, gateways.
2. **List gateways** (§4).
3. **Lists at a cut-off gateway** (§5).
4. **Who has it** (§6).

The editor's defaults, taken with them: a non-sender's message is refused whole; a list's mail
reaches a gateway's members through `list` items in the copies stream rather than a document of its
own; members elsewhere get it as `sent-on`; **Reply all** leaves a list out; email to a list waits
(§9).

5. **Email to a list** (§9), the same day: "ok, build it", after the editor's outline of an
   address at the mail server, the door checking that the sender is one of the list's, and the
   post office making the message and delivering it with who has it. The editor's defaults, taken
   with it: DMARC or DKIM must pass for the `From:` domain; the list's copy comes from the list's
   address with the sender in `Reply-To:`; it leaves from `postmaster@`; the copy keeps RP-6 §4's
   part (§10).

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-30 | First draft, from the author's question about DeKalb County ARES's contact plan: what exists, lists at the post office, list gateways, lists at a cut-off gateway, who has it. Accepted the same day (§12). |
| 0.2.0 | 2026-11-30 | Built: RP-5 1.9.0 and RP-7 0.13.0 with `vectors/lists.json`; the post office, the gateway's expansion, the client's **Lists**, **Who has it** and the desk's **Lists** tab (manual 1.78.0, server guide 1.6.0). |
| 0.3.0 | 2026-11-30 | §9, email to a list, built (D55, RP-6 1.5.0 §2.7): an address at the mail server that keeps nothing, the door's checks for a list's senders, one message for every account, the list's copy from the list's address. What was not built is §10; the tests §11; the author's decision §12's fifth. |
