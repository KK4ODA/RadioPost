# RadioPost: recent mail kept at a second server

| | |
|---|---|
| **Status** | Accepted and built (Phase 3 of the post office resilience plan) |
| **Version** | 0.3.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | the server guide's chapter 17 (the standby); [RP-6](../../spec/rp-0006-email.md) §2.6 |

A standby (the server guide's chapter 17) copies the post office's files every hour and the
mailboxes every night. A take-over therefore loses the mail the main server took in after its last
nightly backup: up to a day. This phase narrows that gap for the accounts an operator chooses, and
keeps the copy within a size the second server can hold.

## 1. What has to hold

The resilience plan's pass criteria for Phase 3, numbered here:

* **M1.** Only accounts the operator chose are copied.
* **M2.** Each account's copy keeps to its cap (days of mail, or megabytes), measured over a week.
* **M3.** With the main server stopped, a user reads the last N days of mail at the second server.
* **M4.** When the main server returns, no message shows twice.

## 2. Two ways to read "a second post office"

**A. The standby holds the recent mail (recommended).** The standby already exists, at another
provider, with the post office's key and accounts. Every hour, besides the files, the main post
office hands it the chosen accounts' messages since the last nightly backup, read from Stalwart by
JMAP (`Email/query` by `receivedAt`, `Email/get` with the blob), sealed to the standby's key as the
backups are. The standby keeps them per account, dropping the oldest past the cap. At take-over,
after Stalwart's nightly copy is restored, it imports them (`Email/import`), skipping every message
whose `Message-ID` the mailbox holds already. Users read them at the same address with the same
password, because the standby is then the post office.

* M1: `standby --accounts a@x,b@x` on the main server, kept in `standby.json`; the desk lists them
  (as built: section 4).
* M2: per account `--keep-days N` (default 7) or `--keep-mb N` (default 200); the standby's
  Health shows each account's size and age.
* M3: the take-over drill gains one line: a message sent to a chosen account after the nightly
  backup is read in a mail program at the standby.
* M4: the import skips a `Message-ID` already held, and the main server, if it ever comes back
  after a take-over, is not put back into service with its own mailboxes (the guard of chapter
  17 keeps it stopped), so nothing is merged twice.
* Nothing new is trusted: the same server, the same key, the same sealing.
* What it does not do: read mail while the main server is down and no take-over has been made.

**B. Another post office keeps a read-only copy.** A second post office, of another domain and
perhaps another club, holds copies of the chosen accounts' recent mail, and users read them there
while their own post office is down, without a take-over. This needs a second mailbox for each
user at the other post office, its own password, a mail program set up for both, and the other
post office's operators able to read that mail. M4 then means the client or the mail program has
to tell the two copies apart. It is a federation feature (RP-6 has nothing for it), and it trusts
another operator with users' mail.

## 3. Decision

The author chose A on 2026-12-25: the standby at the second provider holds the recent mail of
chosen accounts. The author asked for B as well later the same day; it is built as its own design,
[14-held-copies.md](14-held-copies.md), with the copies sealed to each user's devices so the
other post office's operators cannot read them.

## 4. What was built

`core/postoffice/src/recent.rs`, with the standby's hourly exchange carrying it. It differs from
section 2's sketch in four places, each for a reason found while building it.

* **The choice is kept with the standby's entry** on the main server (`backups::keys`, beside its
  key and token), set by `standby --choose po2 --accounts a@x,b@x [--keep-days N] [--keep-mb N]`.
  An account the post office does not hold is refused. `standby` lists the accounts and when
  recent mail last went, and registering the standby again keeps its choice.
* **Both caps hold at once**: 7 days and 200 MB each by default, the oldest dropped first. An
  "or" would let a busy account fill the disk within its days.
* **Each hour reads only what the standby lacks.** The standby's request says, by account, when
  the newest message it keeps was received (`recent_after`); the main server queries
  `Email/query` with `after` that time less a second, oldest first, at most 500 messages and the
  cap's megabytes a visit, and downloads each message's blob. The overlap of a second is taken
  out by `Message-ID` at the standby. The messages go sealed to the standby's key in the same
  answer as the files (`recent`), also in an hour when the files did not change.
* **No change to `backups.rs`**: the nightly backup stays as it is. A failed read is said in the
  answer (`recent_error`): the main server's Health fails on it, the standby's status says it, and
  what the standby kept stays.

At take-over, once the nightly backup is in Stalwart, the take-over imports what the standby kept
into each account's Inbox with the time it was first received, skipping every `Message-ID` the
mailbox holds (`recent::put_back`). It tries for a minute while Stalwart starts; `radiopost-po
put-back-recent` runs it again, and a second run skips what is there. Messages a user had moved
to another folder after the nightly backup come back in the Inbox.

Tested in `recent.rs` and `standby.rs` against a Stalwart stand-in that answers the JMAP calls:
M1 (an account not chosen is neither read nor kept), M2 (days and megabytes, unit-tested), M4 (a
message already in the restored mailbox is skipped, a second run imports nothing). Four faults
planted in turn (no skip, no days cap, no "after", every account kept) each failed a test. M3 is
for the take-over drill (server guide section 17.3): not run against a real Stalwart yet.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-25 | First draft: criteria M1 to M4, two readings, recommendation A. |
| 0.2.0 | 2026-12-25 | Accepted (A) and built: section 3 the decision, section 4 what was built and how it differs from the sketch. |
| 0.3.0 | 2026-12-25 | Section 3: option B built as design 14, the copies sealed to each user's devices. |
