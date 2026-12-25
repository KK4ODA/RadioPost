# RadioPost: recent mail kept at a second server

| | |
|---|---|
| **Status** | Draft, awaiting the author's choice (Phase 3 of the post office resilience plan) |
| **Version** | 0.1.0 |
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

* M1: `standby --accounts a@x,b@x` on the main server, kept in `standby.json`; the desk lists them.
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

## 3. Recommendation

Build A. It meets M1 to M4 on the server already paid for, adds no trust, and shortens what a
take-over loses from a day to an hour for the chosen accounts. B is worth a design of its own only
if a second club wants to back radiopost.org up, or radiopost.org to back another post office up.

Not built until the author chooses. Built as A, it touches only `standby.rs`, `backups.rs`
(`mail_backup` gains the delta), the take-over, the server guide's chapter 17 and the desk's
standby line; no specification changes.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-25 | First draft: criteria M1 to M4, two readings, recommendation A. |
