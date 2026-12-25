# RadioPost: a post office whose Internet comes and goes

| | |
|---|---|
| **Status** | Accepted (the resilience plan's Phase 4); built |
| **Version** | 0.2.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [RP-5](../../spec/rp-0005-post-office-api.md) §3.2, §6.2; [RP-6](../../spec/rp-0006-email.md) §2.6, §3; [Station mode](10-station-mode.md) |

Storms and attacks cut a post office's Internet for hours at a time, and a station with no
Internet at all runs a post office too. This design covers what waits while the Internet is
gone, what the operator can do about it, and what happens to a credential that runs out meanwhile.

## 1. Pass criteria

* **I1.** Three Internet cuts of 2 to 12 hours: Mail out drains within an hour of each cut's end,
  with nothing lost and nothing sent twice.
* **I2.** The desk lists what waits, each message with how long it has waited, and the oldest
  one's age; it offers hold, retry and drop, and so does the operator's port.
* **I3.** A station with no mail server keeps no copies for its own users in Mail out.
* **I4.** A credential that expired during a 10-day outage renews; one that expired while its
  holder was online needs enrolling again.

## 2. Mail out, held, retried and dropped

Where a cut bites: the post office hands its email to Stalwart on the same server by SMTP
submission. A cut of the server's Internet leaves that hand-over working, so Stalwart's own queue
holds the mail and sends it when the Internet returns; the post office's `outgoing` fills only
when Stalwart itself refuses or is down. The post office tries every entry every 20 seconds and
gives up an entry still failing after three days (`GIVE_UP_S`), its sender told *Not delivered*.

Built (I1, I2):

* An entry has `held`; `send_waiting` skips it. Held, it is never given up.
* `act_on_outgoing` (`hold`, `retry`, `drop`) on every entry of one content ID: the desk's
  `POST /office/outgoing {id, action}`, the operator's `POST /outgoing`, and
  `radiopost-po outgoing --hold|--retry|--drop ID`. A retry counts the three days from then. The
  desk logs who did what to which recipients.
* `/office/status` and the operator's `/status` gain `outgoing_oldest` (when the oldest entry
  still tried was queued) and `outgoing_held`. Health says held entries as a note.
* The desk's **Mail out** shows each entry's wait and state, with **Hold** or **Retry** and
  **Drop** (clicked twice).

Tested (`tests/email_service.rs`, `mail_out_rides_out_a_cut_and_takes_the_operators_hand`): three
passes of a cut keep an entry twelve hours old and give up one four days old; after the cut each
entry not held is sent once; a held entry is not tried until retried; a drop and an unknown ID or
action. A planted fault (held entries tried) fails it. I1's wall-clock cuts on the real server
are not run: Stalwart's queue, not this code, carries mail through them.

## 3. A station with no mail server

A station's post office (`radiopost-gateway station`) has no Stalwart. Each message its users sent
by radio to one another was also queued for email to their mailboxes, which do not exist, and
waited there for ever, Health red after two hours. `Settings.mail_server` (default `true`; the
station writes `false`) reaches the office as `Config.mail_server`: off, `send_on` queues neither
the sender's Sent copy (RP-6 §2.6) nor any recipient at the post office's own domains. Mail for
other domains still waits, and Health says *no mail server here* as a note.

Tested: `tests/vectors.rs` replays the lists story with no mail server; the list's message waits
for the two outside members only. A planted fault (the filter off) fails it.

## 4. A credential that ran out during an outage

RP-5 §6.2 says an expired credential cannot log in, so it cannot be renewed: the device enrolls
again. A client renews over the Internet in its credential's last 30 days, every hour while its
panel runs, and by radio through a gateway. A credential therefore expires only after 30 days
with no contact at all.

The post office cannot tell an outage from a user who stayed away: it sees only the credential.
Two ways:

* **A. A grace after expiry (recommended).** A credential expired less than 30 days ago, whose
  record matches (address, operator, device, flags, expiry) and whose serial and device are not
  revoked, logs in with a token good only for `POST /credentials`, as design 11 §5's credential
  signed by a withdrawn key does. Past the grace, it enrolls again. The client tries to renew an
  expired credential once at each contact before it says *enroll again*.
* **B. Grace only after the post office's own outage.** The post office records its own outages
  and grants the grace only to credentials that expired during one. It misses the common case, a
  user's own Internet or power cut, and adds a record to keep.

A widens nothing a thief could not do already: a stolen device key with a live credential renews
today, and revoking the device stops both. It changes RP-5 §3.2 and §6.2 (MINOR). The author chose A on 2026-12-25, and it is built (RP-5
1.14.0): the post office's `LAPSE_GRACE_S` is 30 days, and the grace holds over the Internet only.
A gateway refuses an expired credential by radio, as before.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-25 | Criteria I1 to I4; Mail out held, retried and dropped; no copies for a station's own users; the lapsed credential's two ways. |
| 0.2.0 | 2026-12-25 | Status: built. §4: the author chose A; built in RP-5 1.14.0, over the Internet only. |
