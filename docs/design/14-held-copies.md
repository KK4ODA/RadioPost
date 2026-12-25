# RadioPost: recent mail held at another post office

| | |
|---|---|
| **Status** | Accepted and built |
| **Version** | 0.1.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [12-mail-copies.md](12-mail-copies.md) §2, option B; [RP-5](../../spec/rp-0005-post-office-api.md) §6.12 |

Another, independent post office (the **holder**) keeps copies of the last seven days of a user's
mail, sealed to the user's devices. While the user's own post office cannot be reached, the
RadioPost client reads them at the holder with the credential it already has. No take-over, no
second mailbox, no second password, and the holder's operators cannot read the mail. Design 12
chose its option A first (the standby holds the recent mail); the author asked for B as well on
2026-12-25.

## 1. Decisions

The author's, 2026-12-25:

* **Sealed to each user's devices**, read in the RadioPost client with the existing credential.
  The holder keeps bytes it cannot open. A mail program does not see the copies.
* **The user opts in** in the client's Setup (**Copy of recent mail**). The home post office's
  operators name the holder (`radiopost-po held-copies --holder DOMAIN`).
* **Seven days and 50 MB an account.** The holder's operators set a total
  (`radiopost-po hold-for --add DOMAIN --total-mb N`); a user past it is refused and the client
  says so.
* **While home answers, the folder hides.** The copies roll on at the holder; nothing is merged
  back into the mailbox.

The design's own:

* The holder asks the home post office at least hourly, signed with its post office key, which
  the home post office checks against its known post offices (RP-1 §7.5). Each post office must
  have accepted the other.
* Each message is sealed to every current device key of the account (a fresh content key, sealed
  to each device), so a phone and a laptop both read it, and a revoked device reads nothing new.
* Either operator ends it: home names no holder (the holder's next request gets `410`, and it
  deletes everything for that domain), or the holder drops the arrangement (`hold-for --remove`).
* A user who turns copies off is left out of the next answer, and the holder deletes their copies.
  Copies the home post office can no longer renew age out after seven days.

## 2. The parts

* `core/postoffice/src/held_copies.rs`: both sides. Home: the holder named and each user's choice
  in `held-copies.json`; the answer to a holder's request, read from Stalwart by JMAP outside the
  post office's lock (`Snapshot`). Holder: `held/arrangements.json`, one file a user under
  `held/<home>/`, the hourly request, the trim to seven days and 50 MB.
* `core/api/src/sealing.rs`: `seal_to_devices` and `open_as_device`, on the X25519 sealing the
  backups use, the device key turned into its X25519 form.
* `app/client/src/held.rs`: the Setup choice, and the **Held at** folder when home does not answer.
* The routes are RP-5 §6.12. Health has a line on each side: the home's last request from its
  holder, and the holder's last answer from each home.

## 3. Criteria and how they were checked

Set before the build and approved by the author:

| | Criterion | Test |
|---|---|---|
| C1 | Only accounts that opted in are copied. | `core/postoffice/tests/held_copies.rs` |
| C2 | Seven days and 50 MB an account; past the holder's total a new user is refused and told. | the same |
| C3 | The holder cannot read a copy: every stored copy is sealed, holds no words of the mail, and the holder's own key does not open it. | the same |
| C4 | With home out of reach, the client reads the last seven days at the holder, byte for byte, with its existing credential. | the same, and `app/client/tests/held_copies.rs` |
| C5 | Another account's, a revoked device's, or another post office's credential gets nothing; a request signed by a key the home does not trust gets `403`. | `core/postoffice/tests/held_copies.rs` |
| C6 | When home answers again the folder hides and the mailbox is unchanged (only read methods reach the mail server). | `app/client/tests/held_copies.rs` |
| C7 | Turning copies off, or either operator ending the arrangement, deletes the copies at the next request. | `core/postoffice/tests/held_copies.rs` |
| C8 | One planted fault for each of C1 to C7 makes a test fail. | done by hand: 7 of 7 failed |

Not checked: a real Stalwart (the tests use a stand-in that answers JMAP), and two real servers.
In the client's test home is made unreachable by pointing the client at a closed port; the home
post office itself keeps running.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-25 | First version: decisions, parts, criteria C1 to C8, as built. |
