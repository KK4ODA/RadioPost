# RadioPost: the wishlist

| | |
|---|---|
| **Status** | Draft |
| **Version** | 0.3.77 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [The detailed design](00-detailed-design.md), §9 and §10 |

What the author and users ask the client, the gateway, the post office, the adapters and the
applications built on RadioPost to do, in one list: grouped, prioritized, checked against the
specifications, and judged. A wish is listed with a recommendation, which may be to build it, to
build something better, to fold it into another, to wait, or not to build it.

RadioPost is a common protocol that other people will write their own programs for. A feature that
works only in our programs, or that needs a protocol change other implementers cannot ignore,
costs everyone. So every wish says what it would ask of the specifications before anyone decides
to do it.

The list starts with what the [concept](../concept/00-concept.md) and the detailed design promise
and have not built, so that new wishes land in a list that already knows the plan. Nothing is built
because it is listed, and no specification changes because of this list: a wish taken up goes
through the specifications' own process (RP-0 §8.4).

---

## 1. How to read it

Each wish has an ID (W1, W2, …) that it keeps for good, wherever it moves. A wish that repeats one
already listed is merged into it, and its count of requesters rises; a wish folded into another
keeps its ID in the summary, pointing to the wish it joined. Under its name, one or two sentences
say what the user gets. A table gives the rest:

| Row | Holds |
|---|---|
| Requested by | *The plan* (the concept, the design or a specification promises it), the author, users by callsign or name, or *the editor* (proposed while keeping this list: not a request, and never counted as demand). Then the number of independent requesters. |
| Component | Client, gateway, post office, adapter, application layer, or several. |
| Compatibility | One of the verdicts below, with the sections it rests on. |
| Existing coverage | Planned (with its phase or decision), partly built, specified but not built, or new. |
| Dependencies | Other wishes, or phases of the order of work (design §9). |
| Effort | Small: days, one program, no protocol. Medium: weeks, several programs, or an optional addition with its test vectors. Large: a phase's worth, or a protocol change through several programs. |
| Priority | Critical, High, Medium or Low, with the reason. |
| Recommendation | Accept, modify, consolidate, defer, or recommend against. |
| Status | Proposed, under review, accepted, planned, in progress, implemented, deferred or rejected. |
| Author decision | The author's own call, with its date and source. A decided point is not reopened by a later reshuffle, only by new evidence. |
| Notes | Alternatives, conflicts, uncertainties, what it adds to the complexity budget (§2). |

**Compatibility verdicts.** RP-0 §8.2 sets the kinds of change. While the specifications are
Drafts, every change to a requirement raises only their MINOR number, so a verdict names the kind
of change by its nature: whether a program written to today's text keeps working.

| Verdict | Means |
|---|---|
| **Fits today** | No protocol change; the sections it relies on are named. |
| **Optional protocol addition** | An addition other implementations can ignore: an optional key, request, endpoint or code (RP-0 §8.2, MINOR). |
| **Breaking protocol change** | A change other implementations cannot ignore (RP-0 §8.2, MAJOR); what breaks is named. |
| **Application-layer capability** | An application carried in ordinary RadioPost messages, with nothing changed below it. |
| **Conflict** | With the amateur rules, a design decision, the author's decisions in CLAUDE.md, another wish, or a protocol guarantee; the conflict is named, and a compliant way to meet the need is looked for. |
| **Needs specification review** | The specifications are silent or ambiguous on the point, so no verdict can be given without inventing one. |

Statements about the rules say whether they come from a rule's text, from a RadioPost or Aether
document's reading of it, or need checking. None of this is legal advice.

**Priorities.** No scores: each priority has its reason.

| | Means |
|---|---|
| **Critical** | Without it, mail or a user's standing is at risk, or the pilot cannot run safely. |
| **High** | It would earn one of the next release's three slots: the pilot's users need it, or it is the next phase's core. |
| **Medium** | Wanted and worth doing; nothing urgent waits on it. |
| **Low** | Later, or until users show a need. |

---

## 2. Principles

The wishes are judged against what the project has already decided. These are reminders, not new
rules:

1. **The specifications are the contract** (design §1, RP-0 §3). A feature only our programs can
   use is weighed as a cost to everyone else's.
2. **The protocol stays small and stable.** In order of preference: improve what exists; change a
   program's own behaviour or defaults; an application carried in ordinary messages; an optional
   addition others can ignore (RP-0 §8.2); and only for a benefit that pays for it, a change others
   cannot ignore.
3. **Small on the air, few turnarounds** (design §2, principles 3 and 4). Air time is the scarcest
   thing RadioPost has; a feature that adds bytes or exchanges to every session must earn them.
4. **Open on the air** (design §2, principle 2; RP-0 §7). Nothing encrypted, every encoding
   published.
5. **Nobody guesses, and no mail is silently lost** (design §2, principle 7; D25). Reliability and
   the integrity of mail come before convenience.
6. **Works without the Internet where it matters** (design §2, principle 6; concept goal G5).
7. **Federated, with no centre** (design §2, principle 8; D9, D32).
8. **Simple by default.** An occasional operator sends and receives with no settings to learn;
   expert options stay out of the way until wanted.
9. **Complexity has a budget.** A substantial wish says what it adds to screens, modes, settings,
   tests, documents and the protocol, and whether something else can be simplified in return.

---

## 3. Summary

| ID | Wish | Group | Priority | Compatibility | Status |
|---|---|---|---|---|---|
| W1 | Reply and forward | Mail | High | Fits today | Implemented |
| W2 | An address book and groups | Mail | Medium | Fits today | Implemented |
| W3 | Photos made small, and the time on the air shown | Mail | Medium | Fits today | Implemented |
| W4 | The full text of a trimmed message | Mail | Low | Fits today as modified; optional addition as asked | Implemented |
| W5 | Mail kept as `.eml` files | Mail | Low | Fits today | Implemented |
| W6 | Where each message is | Mail | Medium | Fits today | Implemented |
| W7 | Several accounts in one client | Setup | Medium | Fits today, a call each | Implemented |
| W8 | Credentials renewed before they lapse | Setup | High | Fits today | Implemented |
| W9 | Usual gateways set in the panel | — | — | — | Consolidated into W27 |
| W10 | Enrollment with an LoTW certificate | Setup | Medium | Fits today | Rejected |
| W11 | A trustee manages a role mailbox | Setup | Low | Fits today | Implemented |
| W12 | Email-only members | — | — | — | Consolidated into W36 |
| W13 | A callsign alias address | Setup | Low | Fits today | Deferred |
| W14 | Choosing a gateway tunes the radio | Radio | Medium | Optional addition (RP-4) | Implemented |
| W15 | Keep listening for stations | Radio | Medium | Fits today | Implemented |
| W16 | Scheduled connections | Radio | Low | Fits today | Rejected |
| W17 | Gateways ranked by propagation | Radio | Medium | Fits today; optional additions (RP-4, RP-5) sharpen it | Partly implemented: predictions shown, the order is W58's |
| W18 | Mail coming down compressed | Radio | High | Fits today | Implemented |
| W19 | Shorter short messages: a dictionary | Radio | Low | Optional addition; breaking if made required | Rejected |
| W20 | An adapter for VARA-style modems: VARA, Mercury and Data2G | Adapters | Medium | Fits today; G11 to name Mercury | Implemented |
| W21 | An ARDOP adapter | Adapters | Low | Fits today (checked) | Implemented |
| W22 | An AX.25 packet adapter | Adapters | Low | Fits today | Implemented |
| W23 | A phone version | Radio | Low | Fits today; optional addition for RPMI across devices | Planned |
| W24 | Block a caller by address or callsign | Operation | Medium | Fits today | Implemented |
| W25 | The gateway renews its own credential | — | — | — | Consolidated into W8 |
| W26 | One gateway, several modems | Operation | Medium | Fits today; G11 to name Mercury | Implemented |
| W27 | Copies placed ahead | Offline | High | Fits today | Implemented |
| W28 | The gateway's queue while offline, and its reports | Offline | High | Fits today | Implemented |
| W29 | The sender's client follows queued mail | Offline | High | Fits today | Implemented |
| W30 | Forwarding by radio | Offline | Medium | Fits today | Implemented; trial on the air deferred |
| W31 | Local delivery at a cut-off gateway | Offline | Medium | Fits today | Implemented |
| W32 | Forms | Applications | Medium | Optional addition: RP-2 1.1.0 §8, key 13; RP-2 1.4.0's types | Implemented; 18 forms |
| W33 | Position reports | Applications | Low | Application layer (a template, RP-2 1.4.0); optional addition as broadcasts | Implemented |
| W34 | Bulletins | Applications | Low | Application layer; optional addition as broadcasts | Rejected |
| W35 | Services that answer by mail | Applications | Low | Application layer | Deferred |
| W36 | One mailbox, by radio and by mail program | Operation | High | Fits today | Implemented |
| W37 | The accept list on a web page | Operation | Low | Fits today | Rejected |
| W38 | Backups and a backup mail server | Operation | Critical | Fits today | Implemented |
| W39 | A domain served by several post offices | — | — | Breaking (RP-1, RP-3) | Rejected |
| W40 | The gateway checks the band rules itself | Rules | Medium | Fits today; optional addition to read the dial | Implemented |
| W41 | Rules tables for other countries | Rules | Low | Optional addition (RP-6, RP-7) | Planned |
| W42 | A monitor that decodes sessions off the air | Rules | Medium | Fits today | Planned |
| W43 | A public test service | Adapters | Low | Fits today | Implemented |
| W44 | One install, several radios | Setup | Medium | Fits today; needs specification review for a portable callsign | Deferred |
| W45 | Station to station under an SSID | Radio | Low | Breaking protocol change, small, failing safe (G12) | Implemented |
| W46 | Several callsigns in one client, chosen from a list | Setup | Medium | Fits today, a call each | Implemented |
| W47 | Deleting messages, and a trash | Mail | High | Fits today | Implemented |
| W48 | What a session has carried, and what is left | Radio | Medium | Fits today | Implemented |
| W49 | The post office run from the client, and set up by its program | Operation | High | Optional addition (RP-5 §6.7, §7) | Implemented |
| W50 | A gateway that scans its channels | Operation | Medium | Optional addition (RP-4, RP-5 §4.4); G21 | Built |
| W51 | Sounds, and mail that arrives by its sender | Mail | Medium | Fits today | Implemented |
| W52 | Time-sensitive alerts between stations that share a keyword | Applications | Medium | Optional addition: RP-8 (Draft), RP-0 1.1.0, RP-4 1.3.0; G22 | Implemented |
| W53 | Print a message, a form as its paper form, and save its files | Mail | High | Fits today | Implemented |
| W54 | Unregister a gateway, and choose the account that registers it | Operation | High | Optional addition (RP-5 1.2.0 §6.4, §7.7); G23 | Implemented |
| W55 | Saved places, and the position from a GPS | Setup | Medium | Fits today | Implemented |
| W56 | VHF and UHF gateways judged by the terrain | Radio | Medium | Fits today; optional addition (RP-5 `site`, `station`) | Implemented |
| W57 | Learning from every call | Radio | High | Fits today; optional additions (RP-4 `peer_snr_db`, `failed.heard`; RP-5 `seen`) | Implemented; the check on recorded calls waits for them |
| W58 | Gateways ranked by how soon the mail is done | Radio | Medium | Fits today | Deferred |
| W59 | P2P stations heard, beacons with a position, and calling them from Call | Radio | High | Optional addition (RP-4 1.7.0: `heard` members, `stations`, `beacon`) | Implemented |
| W60 | Lists: instructions to a group, and who has them | Mail | High | Optional addition (RP-5 1.9.0 §5.4, §5.8, §6.9, §7.8; RP-7 0.13.0 §4.4) | Implemented |

Groups: *Mail* (§4), *Setup* (§5), *Radio* (§6), *Operation* (§7), *Offline* (§8),
*Applications* (§9), *Adapters* (§10), *Rules* (§11). Consolidated and deferred wishes are in §14.

---

## 4. Composing and reading mail

### W1. Reply and forward

Answer a message and keep its thread, at the other end too. Pass a message on to someone else.

| | |
|---|---|
| Requested by | The plan: concept §10, first version. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today.** A reply sets `reply_to` (RP-2 §2, key 10); the post office restores `In-Reply-To` and `References` from it (RP-6 §3.1), so the recipient's mail program threads the answer. A forward is a new message with the text and the `files`. |
| Existing coverage | Built (2026-11-13): the reader's **Reply**, **Reply all** and **Forward**, and `radiopost compose --reply`, `--reply-all` and `--forward` ID. A reply goes to the sender of a message received, `Re: ` before its subject unless it starts with `Re:` in any case, `reply_to` its content ID; it quotes nothing, and the composer shows the original under the text box, not sent. A reply to all copies the original's To and Cc, less the account's own address and the sender. A forward answers nothing: `Fwd: ` and the subject, a short header (*Forwarded message*, From, Date, Subject) and the original's text, its files (each can be left out in the panel); its held attachments are listed as not included, with *Ask on the next call*. The priority starts routine. Tested in the panel, the program, and end to end: an email comes down, the reply goes up by radio, and the email out carries `In-Reply-To` and `References` with the original's `Message-ID`. |
| Dependencies | None. |
| Effort | Small: the reader and the composer. |
| Priority | **High.** Pilot users answer email by radio, and each answer started a new thread at the other end. |
| Recommendation | Accept. |
| Status | Implemented. |
| Author decision | **The author**, 2026-11-13: build it; a reply never quotes, a forward carries the files and lists the held attachments, priority starts routine. |
| Notes | Held attachments cannot be forwarded until fetched (RP-6 §2.5): their `ref` means something only to the recipient's own post office. Fetched, they come in a new message (`reply_to` the original), which can be forwarded. A reply to a message the post office itself sent out as email keeps no thread at the email's end (§13, G17). |

### W2. An address book and groups

Pick recipients by name. Write to a group (a net, a shelter team) in one step.

| | |
|---|---|
| Requested by | The plan: concept §10, first version. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today.** The client's own; a group becomes addresses in `to` or `cc` (RP-2 §2). |
| Existing coverage | The address list is built (2026-11-12, after the author asked for a way to delete addresses): everyone a message is written to is kept with the name typed before the address, counted and dated, in `addresses.json`, a file of its own beside `state.json`; To and Cc offer it as they are typed, and the browser's own memory of those fields, which nobody could see or clear, is off. The panel's Addresses view finds, adds, renames, writes to and removes them; the reader adds a sender; `radiopost addresses` does the same on the command line. **Groups and import built** (2026-11-15): groups in `groups.json`, a file of its own so an earlier client leaves them alone, each a name and its addresses; one is offered in To by its name and puts in every member; the Addresses view makes, changes, writes to and removes them, and `radiopost groups` and `compose --group` do the same. *Import contacts…* and `addresses --import` read vCard 2.1 to 4.0 and Google's, Outlook's and Thunderbird's CSV exports (`contacts.rs`): names and email addresses only, an address already listed keeping its name, the file's categories and labels made groups, what is not an address said and left out. |
| Dependencies | None. |
| Effort | Medium: a store, its page in the panel, and import of the usual contact files. What is left: groups, and the import. |
| Priority | **Medium.** Everyone will want it; nothing waits on it. |
| Recommendation | Accept, as a client feature. |
| Status | Implemented. |
| Author decision | The address list, with deleting (2026-11-12). |
| Notes | Every address goes on the air and onto the accept list (RP-5 §6.5). If groups grow large, a list address at the post office (one address on the air) is the cheaper way: W60, built 2026-11-30. |

### W3. Photos made small, and the time on the air shown

Attach a photo without thinking about its size. See, before calling, how long the outbox will take.

| | |
|---|---|
| Requested by | The plan: concept §10, first version. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today.** Files travel in `files` (RP-2 §2). The estimate uses the rate the modem reports (RP-4 §5, `quality`, `rate_bps`), and before a session the last session's rate. |
| Existing coverage | **Built** (2026-12-25, client 0.1.0-beta.85): a photo attached is made a JPEG 640 pixels on its long side at quality 75, unless smaller already or **Send photos full size** is ticked (`--full-size`); the composer and the outbox show the air time at 50 and 1000 bit/s, a range taken from field sessions. |
| Dependencies | None. |
| Effort | Medium: an image library in the client; the estimate in the composer and the outbox. |
| Priority | **Medium.** Saves air time for everyone who attaches a photo. |
| Recommendation | Accept, shrinking by the post office's own rule (RP-6 §2.4, step 5: JPEG, 640 pixels on the long side), so photos look the same whichever way they travel. |
| Status | Implemented. |
| Author decision | **Build** (2026-12-25, the sweep of what was discussed and not built): shrink a photo by the post office's rule, and show an estimated air time in the composer and the outbox. |
| Notes | Aether runs from 36 bit/s to several kbit/s, so the estimate is a range until a session has measured the path. |

### W4. The full text of a trimmed message

See the earlier messages a reply quoted, which the post office cut before sending it by radio.

| | |
|---|---|
| Requested by | The plan: RP-2 §6 says a client SHOULD let the user ask for the full text. Requesters: 0. |
| Component | Client; as asked, also the gateway and the post office. |
| Compatibility | As asked, an **optional protocol addition** to RP-3, RP-5 and RP-6: nothing carries the request today (§13, G1). As modified below, **fits today**. |
| Existing coverage | **Built as modified** (2026-12-25, client 0.1.0-beta.85): a reply flagged `trimmed` shows the message its `reply_to` names, from the Inbox, Sent, Outbox or Trash, with **Open it**; when the client does not hold it, the reader says so. |
| Dependencies | None. |
| Effort | Small as modified; medium as asked (three specifications, their vectors, three programs). |
| Priority | **Low.** No one has asked. |
| Recommendation | **Modify.** What a reply cut is usually the user's own earlier message, which the client holds: show the message `reply_to` names from the client's store. Ask for a protocol addition only if users miss history they do not hold. |
| Status | Implemented. |
| Author decision | **Build, as modified** (2026-12-25, the sweep of what was discussed and not built): the reader shows the earlier message a trimmed reply refers to, from the client's own store; no protocol change. |

### W5. Mail kept as `.eml` files

Open the client's mail in any mail program, and back it up as ordinary files.

| | |
|---|---|
| Requested by | The plan: concept §10 and design §5.1 say the client keeps mail as `.eml`. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today.** RP-6 §3.1 says how a message becomes an email. |
| Existing coverage | **Built as modified** (2026-12-25, client 0.1.0-beta.85): Setup's **Mail as files** (**Export all mail**, **Import email files…**), the reader's **Save as email**, `radiopost eml export|import`; written and read by the post office's own RP-6 code, a message already held not read twice. Design §5.1 says the client keeps its canonical store. |
| Dependencies | None. |
| Effort | Small for export and import; medium to change the store. |
| Priority | **Low.** Matters for trust and backups; no one has asked. |
| Recommendation | **Modify**: export and import `.eml`, keep the canonical store (the content ID comes from it), and have design §5.1 say so. Changing the design is the author's call. |
| Status | Implemented. |
| Author decision | **Build, as modified** (2026-12-25, the sweep of what was discussed and not built): export and import `.eml`; the client keeps its canonical store, and design §5.1 says so. |

### W6. Where each message is

See each sent message's state: written, sent by radio, waiting at a gateway, at the post office.
*Delivered to the recipient's mail server* is dropped (the author, 2026-11-14; G5).

| | |
|---|---|
| Requested by | The plan: concept §6.2. Requesters: 0. |
| Component | Client; the post office for *delivered*. |
| Compatibility | **Fits today** up to *at the post office*: a `RECEIPT` from a gateway that said `online` means the post office holds it (RP-3 §5.5); from a cut-off gateway, that it is queued (RP-7 §3.6). *Delivered* is an **optional protocol addition**: nothing reports it, and only failures come back, as messages (RP-6 §3.3; §13, G5). |
| Existing coverage | Partly built: the outbox and the sent folder, and *queued at a gateway* with *may have been dropped* (W29, 2026-11-13). |
| Dependencies | W29 for *queued at a gateway* (built). |
| Effort | Small for the states the radio reports; medium with *delivered*. |
| Priority | **Medium.** Users of a system built for outages need to know where their mail is. |
| Recommendation | **Modify**: show what the radio already reports; leave *delivered* until users ask, since a failure already arrives as a message. |
| Status | Implemented: the states the radio reports are shown; *delivered* is dropped. |
| Author decision | **Decided** (2026-11-14): drop *delivered*. Nothing reports it, and a failure already comes back as a message. |

### W47. Deleting messages, and a trash

Delete a message from any folder, change your mind, and empty the trash when you are sure.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-12. Requesters: 1. |
| Component | Client. |
| Compatibility | **Fits today.** The client's own: nothing goes on the air or to the post office. |
| Existing coverage | Built (2026-11-12). Each row of the Inbox, Outbox and Sent has a trash can, the reader a Delete button (or the Delete key), and the toast after it Undo. The Trash says which folder each message came from, puts it back where it was (an outbox message keeps its serial and its place in the order messages are offered), deletes it for good after a second click, and empties. A message deleted for good leaves the home once no folder holds it, with any request for its held attachments. `radiopost trash`, `delete [--forever]`, `restore` and `empty-trash` do the same. Before: nothing could be deleted. |
| Dependencies | None. |
| Effort | Small. |
| Priority | **High.** An outbox message written by mistake went on the air at the next call. |
| Recommendation | Accept. Deleting is this computer's own: the post office, gateways and other stations keep what they hold, and the panel says so. |
| Status | Implemented. |
| Author decision | Build it (2026-11-12). |
| Notes | While a session runs the panel changes nothing in the home, so deleting waits for it to end. Deleting a message at the post office as well (from another device's view of the mailbox) is another wish, with W6. |

### W51. Sounds, and mail that arrives by its sender

A sound for each thing that happens, and four levels for how mail arrives, set for each address or
group: silent, a soft sound, a banner, or an alarm until it is opened.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-18: "sounds to the various events in the client, and a few levels of notifications for messages arriving from specific addresses". Requesters: 1. |
| Component | Client. |
| Compatibility | **Fits today**: what a program shows of mail it holds. Nothing on the air or at the post office changes. |
| Existing coverage | New. The client showed new mail by its counts only. |
| Dependencies | W2 (addresses and groups carry the levels). Shares its levels and sounds with W52. |
| Effort | Small. |
| Priority | **Medium.** An operator with the window behind another misses mail that matters. |
| Recommendation | Accept, with three rules: Emergency raises mail to Important; only a level the operator sets reaches Time-sensitive, since anyone can choose Emergency; quiet hours let only Time-sensitive sound. And a warning: sounds played on the radio's sound card go on the air, and with VOX key the radio, so the panel chooses its speakers (Web Audio's `setSinkId`) and says so. |
| Status | Implemented (2026-11-18): Setup's *Sounds and notifications*, the **Notify** column in Addresses (`notify.json`). |
| Author decision | Asked for, 2026-11-18, with W52. |
| Notes | Sounds are synthesized, so no sound files ship. A window plays nothing before its first click, so the desktop window also comes forward for an alarm. |

### W53. Print a message, a form as its paper form, and save its files

Print a message, or make a PDF of it; an ICS-213 printed as FEMA's ICS 213; and a message's files
saved, to open in another program.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-18, after the 40 m sessions: "a way of exporting or printing messages? For a form, it would be nice to print in PDF format in the corresponding ICS form". Requesters: 1. Saving files was found asking: a file that came P2P that afternoon could not be taken out of the client. |
| Component | Client. |
| Compatibility | **Fits today**: what a program does with mail it holds. RP-2 §8.4 gives a form's text; a print layout is the program's own and never goes on the air, so a published template stays as it is (RP-2 §8.1). |
| Existing coverage | New. The reader listed a message's files by name and size only, and nothing printed but the desk's postcard. |
| Dependencies | W32 (forms). W5 (`.eml` export) is the other way out of the client, for a mail program. |
| Effort | Small. |
| Priority | **High.** A form is printed to be handed on or filed, and a file received is of no use inside the client. |
| Recommendation | Accept. Print in place with the page's print styles and the system's print dialog, whose *Save as PDF* makes the PDF: no PDF code. A layout for each form that has a paper form (`forms/*.print.html`), matched by the template's fingerprint, its fields placed by number, the values put in as text; a form without one prints as it shows. Files saved in the Downloads folder under a safe name, never over another file, and marked as downloaded on Windows. Filling FEMA's own fillable PDF was set aside: it needs a PDF library and FEMA's field names, for much the same page. |
| Status | Implemented (2026-11-18): the reader's **Print** and **Save**, `forms/ics-213.print.html`, `POST /api/save`. The desktop window prints itself at `/print` (Tauri's `print`), since macOS's webview ignores the page's `window.print()`. |
| Author decision | Asked for, 2026-11-18: "all three" (save files, print, the ICS-213 layout). |
| Notes | The command line saves no files yet. The printed form gives the date and time as the message's, in UTC, and leaves the signature lines blank, to sign on paper. |

### W60. Lists: instructions to a group, and who has them

An emergency coordinator writes to one address and every member of the group gets the message,
wherever they connect during an event; only the coordinators may write to it; and the coordinator
sees who has picked it up.

| | |
|---|---|
| Requested by | The author, 2026-11-30, from DeKalb County ARES's *Initial Contact Plan* (a standing distribution list for deployment instructions) and its *Winlink Plan for Deployments* (the October 1, 2026 exercise: a message sent to a station that was not checking). Requesters: 1. |
| Component | Post office; gateway; client; the post office's desk. |
| Compatibility | **Optional protocol additions**: RP-5 1.9.0 (MINOR, announced): §5.4 refuses a message naming a list its sender may not write to, §5.8 places list mail at a list's gateways and adds `list` items, §6.9 the user's endpoints, §7.8 the operators'. RP-7 0.13.0 §4.4: a cut-off gateway expands a sender's list address. No change to RP-2, RP-3 or RP-4: a list address is an address. |
| Existing coverage | W2's groups put every address in **To**: a roster per client, every address on the air, anyone may write to all. Copies placed ahead (W27) and local delivery (W31) carry mail to each address named. |
| Dependencies | W27, W31, W51. |
| Effort | Large: the post office's lists, delivery and who has it; `list` items and the gateway's expansion; the client's **Lists**, **To**, the reader, **Sent** and the desk's tab. |
| Priority | **High.** It is what an emergency group's plan asks the coordinator to do, and Winlink has no way to do it. |
| Recommendation | **Accept**, as [lists, for instructions to a group](08-lists.md) designs it, in four steps: lists at the post office, list gateways, lists at a cut-off gateway, who has it. |
| Status | Implemented (2026-11-30): RP-5 1.9.0 and RP-7 0.13.0 with `vectors/lists.json`; the post office, the gateway's expansion, the client's **Lists** and **Who has it**, the desk's **Lists** tab (manual 1.78.0). Email to a list the same day (the design's §9, D55, RP-6 1.5.0 §2.7; manual 1.79.0, server guide 1.7.0). |
| Author decision | 2026-11-30 (D54): "write it up and implement it", the four steps as proposed. Email to a list (D55): "ok, build it". |
| Notes | A list's mail costs the same air time a member as mail to each address; what it saves is the addresses on the air (about 20 bytes against 815 for 40) and the coordinator's work. A list message sent once a month keeps every member a local user at every list gateway (RP-7 §4.4). |

---

## 5. Setup, accounts and configuration

### W7. Several accounts in one client

Work a personal address and a role mailbox (`shelter3@`) from one client.

| | |
|---|---|
| Requested by | The plan: concept §10, first version. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today**, one call per account: each operator of a role mailbox holds their own credential (RP-1 §3), but `HELLO` carries one address and one statement (RP-3 §5.1, RP-1 §6.1). Several accounts in one session is a **breaking protocol change** to RP-1 and RP-3. |
| Existing coverage | Built with W46 (2026-11-13): each account is a callsign's home of its own, chosen from the list at the top of the window, a call each. |
| Dependencies | W46: several callsigns are several credentials too; built as one design. |
| Effort | Medium: the home, the panel, choosing the account for each call. |
| Priority | **Medium.** Role mailboxes are central to emergency work; a call each will do at first. |
| Recommendation | Accept, a call per account. Recommend against several accounts in one session (§14). |
| Status | Implemented. |
| Author decision | 2026-11-13, with W46: accepted, a call per account. |
| Notes | Whether a second session may follow the first on the same link, saving the modem's call, is not said (RP-3 §8; §13, G9). |

### W8. Credentials renewed before they lapse

Nobody has to enroll again because a date passed: the client renews by radio or Internet,
whichever it reaches first, and the gateway renews its own.

| | |
|---|---|
| Requested by | The plan: RP-1 §4.2; RP-5 §6.2 (a gateway renews too). Requesters: 0. Includes W25. |
| Component | Client, gateway. |
| Compatibility | **Fits today.** By radio: `renew` in `HELLO`'s `caps` (RP-3 §5.1), passed on (RP-5 §5.2), returned in `CREDENTIAL` (RP-3 §5.8). Over the Internet: RP-5 §6.2, for clients and gateways. |
| Existing coverage | Built (2026-11-11). The rule is `radiopost::credential::RENEW_WITHIN` (30 days) and `renewal_due`. The client's panel renews over the Internet when it starts and every hour, between sessions, and a gateway call asks with `renew` in `HELLO`; the gateway renews its own while it answers, from its answering loop, and takes the new one up before its next session. Each says a failure once until it changes. Before: the gateway passed `renew` on and the client kept a credential it was sent, but never asked; the client renewed over the Internet only when told to, and the gateway was registered again by hand. |
| Dependencies | None. |
| Effort | Small. |
| Priority | **High.** An expired credential cannot be renewed (RP-5 §6.2): a radio-only user must re-enroll through the Internet and the sysop, and an unattended gateway stops carrying sessions. |
| Recommendation | Accept, with one rule for every credential: once under 30 days remain, renew at the first chance by whatever path is open; tell the user only when that keeps failing. |
| Status | Implemented. |
| Author decision | Build it (2026-11-11), after the author found the client's Setup said nothing of the credential's date. |

### W10. Enrollment with a Logbook of the World certificate

Join radiopost.org without waiting for the sysop: prove the callsign with an LoTW certificate.

| | |
|---|---|
| Requested by | The plan: D33. Requesters: 0. |
| Component | Post office; the client or a web page signs the challenge. |
| Compatibility | **Fits today**: a post office checks licences its own way (RP-1 §1), ending in the code RP-5 §6.1 takes. An **optional protocol addition** to RP-5 §6 only if every client should do it with every post office. |
| Existing coverage | Partly built: the sysop's check and the code (`radiopost-po code`), and since W49 applications decided on the desk with the FCC copy's evidence. The FCC's public data has no email addresses, so the sysop's check sends its code by post to the licence's address (the desk's *Send a postcard*). |
| Dependencies | None. |
| Effort | Medium: reading an LoTW certificate and checking it against the ARRL's. |
| Priority | **Medium.** The sysop becomes the bottleneck once the pilot passes a handful of testers. |
| Recommendation | Accept, as the post office's own, outside RP-5. |
| Status | Rejected. |
| Author decision | **Decided** (2026-11-09, D33, CLAUDE.md): radiopost.org enrolls on an LoTW certificate or the sysop's check. Built when the author supplies a TQSL certificate to test with (never kept in the project); LoTW's RSA-1024 and SHA-1 accepted, since the certificate only proves a licence at enrollment (2026-11-14). **Not built** (2026-12-25, the sweep of what was discussed and not built): LoTW enrollment is not built, and the sysop's check is how radiopost.org enrolls. |

### W11. A trustee manages a role mailbox

The trustee of `shelter3@` adds and removes the volunteers who may use it, without the sysop.

| | |
|---|---|
| Requested by | The plan: concept §3.1, RP-1 §1. Requesters: 0. |
| Component | Post office. |
| Compatibility | **Fits today**: accounts are the post office's business (RP-1 §1); each operator gets a credential with `role` (RP-1 §4.1), and removing one is a revocation (RP-1 §8). |
| Existing coverage | Partly built: the sysop issues each operator's code with `--role`. |
| Dependencies | None. |
| Effort | Medium: the trustee's commands or page, and who counts as trustee. |
| Priority | **Low** until an emergency group runs a post office. |
| Recommendation | Defer until then. |
| Status | Implemented (RP-5 1.16.0 §6.13, §7.9): the operator names a role mailbox's trustees (the desk's Accounts tab, `radiopost-po trustees`); a trustee makes volunteers' codes and revokes their credentials from the client's Addresses (**Role mailboxes**) or `radiopost roles`, never for an operator's callsign. |
| Author decision | **Build** (2026-12-25, the sweep of what was discussed and not built): a trustee adds and removes the volunteers from the client, without the sysop. Trustees are accounts the sysop names (2026-12-25). |

### W13. A callsign alias address

Receive mail at `kk4oda@radiopost.org` as well as at the chosen name.

| | |
|---|---|
| Requested by | The plan: concept §3.1. Requesters: 0. |
| Component | Post office. |
| Compatibility | **Fits today** for receiving: an alias in the mail server, judged at the door as its account (RP-6 §2.1). Sending *as* the alias needs a credential for it, since `from` must be the statement's address (RP-5 §5.4). |
| Existing coverage | Planned; not built. Whether Stalwart hands the door an alias as its account is to be tried. |
| Dependencies | None. |
| Effort | Small. |
| Priority | **Low.** |
| Recommendation | Accept, receiving only. |
| Status | Deferred. |
| Author decision | **Later** (2026-12-25, the sweep of what was discussed and not built). |

### W44. One install, several radios

Use one RadioPost and one Aether with every radio on the computer. Pick the radio, and everything
that depends on it follows, instead of keeping a copy of the program for each radio as Winlink
users do.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-11. Requesters: 1. |
| Component | Client and the Aether adapter; Aether itself. For a gateway, W26. |
| Compatibility | **Fits today.** What differs between radios is the modem's business (RP-4 §1: keying, frequencies, modulation), and Aether keeps it in profiles. The rest is the client's own: which modem it uses and what it shows. Switching Aether's profile from RadioPost goes through Aether's own control API inside the Aether adapter, outside RPMI, so it obliges no one else. A profile that operates under another callsign (`KK4ODA/M`, `VE3/KK4ODA`) **needs specification review** (§13, G10). |
| Existing coverage | Partly built, on Aether's side. Its profiles (Aether's ADR-0011) are made for "two radios, or a base and a truck": one per radio, with its sound card, keying, bandwidth, drive and dials. Under Aether's app, a profile that changes the sound card or the keying port restarts the modem by itself in a few seconds. RadioPost has one *Modem* field and nothing per radio. |
| Dependencies | W7 (accounts stay separate from radios); W26 for a gateway; T7 (§12). |
| Effort | Small for a guide and for showing which radio is active; medium to switch from RadioPost and to list only the gateways the radio can reach. |
| Priority | **Medium.** Common among operators with HF and VHF, or a base and a mobile; most of it already works, and few will know it. |
| Recommendation | **Modify.** No RadioPost profiles beside Aether's: one list, kept by the modem, so the two can never disagree. RadioPost (1) shows which Aether profile is active; (2) switches it from its own window, through Aether; (3) lists the gateways this radio's modem and bandwidth can reach, from RPMI's `hello` (RP-4 §3) and the channels in the gateway list (RP-5 §4.4); (4) chooses what to fetch by time on the air at the rate the modem last reported (RP-4 §5), so a fast link fetches everything and a slow one only small messages, with no setting per radio. First, and now: a guide section on setting up several radios with one install. With other modems, the client keeps a short list of modem addresses. |
| Status | Deferred. |
| Author decision | **Decided** (2026-11-11): switching between radios only, one at a time. Two radios at once is deferred (§14). **Waits** (2026-12-25, the sweep of what was discussed and not built) for Aether's window per radio (its ADR-0112 §2.5). |
| Notes | Recommend against a profiles request in RPMI: other modems have none (VARA users keep a copy per radio too), so every adapter would carry it for one modem's sake. A profile switch changes the whole station: on an Aether shared with another program, such as a gateway, it moves that program's radio too, so it should be refused while another program's session or call is up (§13, G8). Whether Aether refuses it is to be checked. The restart drops RadioPost's claim; the gateway reconnects by itself, and the client should too. |


### W46. Several callsigns in one client, chosen from a list

Work more than one callsign from one client, a club or event callsign beside your own, and pick
the one for the next call from a list at the top of the window. Calls to any of them are
answered.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-11. Requesters: 1. |
| Component | Client: the home, the panel, the claim at the modem (RP-4 §9.1). |
| Compatibility | **Fits today**, a call each. A callsign on the air is a credential's `operator` (RP-1 §3), so each callsign the client works is a credential of its own: the same account under another callsign the operator holds (a club callsign, as its trustee, when the post office enrolls it), or another account, which is W7. One session carries one credential (RP-3 §5.1): the list chooses the credential for the next call. Answering, the client claims all its callsigns at the modem at once (RP-4 §9.1; Aether's ADR-0106 takes several) and proves itself with the credential whose callsign was called (RP-3 §10, RP-1 §6.5). An SSID of a callsign needs no credential of its own once W45 is in; a prefix or suffix (`KK4ODA/M`) waits on G10. |
| Existing coverage | Built in part (2026-11-13): each callsign is a home of its own, the first the home as before and the others under it (`callsigns/<n>`), with its credential, its account's mail and its state; one device key, copied to each home added; the address list and the log the computer's, in the first home; a list at the top of the window (shown with two or more) and `--as` on the command line choose the callsign; Setup adds one and removes one that holds no mail; the open window renews every credential. **Answering calls to any of them built** (2026-11-15): *Listen* claims every callsign at the modem, and a call is carried by the home of the callsign it was for (the link's `local`, RP-4 §5), its mail in that callsign's folders; the log says *answering as …*. RP-5 §6.1 does not stop one device key enrolling for several accounts, and the post office takes it: revoking the device then revokes all its credentials there, which suits a lost computer. |
| Dependencies | W7 (the same design when the callsigns belong to different accounts); W8 (each credential renews itself); W45 and G10 for SSIDs and portable designators; W44 (a radio's profile may name the callsign it usually works). |
| Effort | Medium: the home keeps several credentials, each enrolled with a code of its own; a list at the top of the window by callsign and address; the choice used for the next call; every callsign claimed when listening; the renewal and the gateway list per credential. |
| Priority | **Medium.** Operators with a club or event callsign need it, and so does an operator with stations under several callsigns; one client per callsign is the workaround. |
| Recommendation | **Accept, as one design with W7.** An identity is a credential, an address and a callsign; the list shows each by callsign and address, the account's mail stays with its account, and one device key serves them all. Simple by default (§2): with one credential the list does not show. |
| Status | Implemented. |
| Author decision | 2026-11-13: the callsigns are on separate accounts (W7); the list at the top of the window, not a page at start; *Listen* answers the callsign chosen only, for now (2026-11-15: any of them); one address list for the computer; one device key. |
| Notes | Which identity a session used is kept with its record, so a session report (RP-5 §6.6) goes to that account's post office: each home keeps its own reports. Listening under several callsigns answers one call at a time, as Aether runs one session at a time. One account under two callsigns (a club callsign on one's own address) would split that account's mail between two homes, by which callsign picked it up: it needs one home holding several credentials, not built. |

### W55. Saved places, and the position from a GPS

The client knows where the station is: a saved place (Home, Mobile, Field Day), or a GPS read live,
and says when a GPS has gone quiet rather than trusting an old fix.

| | |
|---|---|
| Requested by | The author, 2026-11-20 (the gateway-selection brief). Requesters: 1. |
| Component | Client; hf-predict's libraries (hf-predict wants the same). |
| Compatibility | **Fits today**: nothing of the position crosses the air or reaches a post office. |
| Existing coverage | One typed grid square (`Store::grid`). |
| Dependencies | None. |
| Effort | Medium: places, station profiles, four GPS readers (serial, TCP, UDP, gpsd) on one NMEA parser, freshness. |
| Priority | **Medium.** Distance from a 4-character square is off by up to 100 km; VHF needs metres. |
| Recommendation | **Accept**, as [choosing a gateway](04-gateway-selection.md) §6 designs it. |
| Status | Implemented: places and the GPS (hf-predict's `radioprop-place`, the client's Setup, *Places and GPS*), and station profiles (Setup's *Station profiles*: power, antennas, feed line and noise, 2026-11-21). |
| Author decision | Accepted with the proposal, 2026-11-20. |
| Notes | GPS2IP on an iPhone over TCP or UDP; Android apps over Bluetooth serial, TCP or UDP. The operating systems' location services are left out: Windows' does not see a receiver on a COM port. |

---

## 6. Sessions and radio operation

### W14. Choosing a gateway tunes the radio

Pick a gateway from the list, and the radio goes to its channel.

| | |
|---|---|
| Requested by | The plan: concept §10, first version. Requesters: 0. |
| Component | Client, adapters. |
| Compatibility | **Optional protocol addition** to RP-4: a request to read and set the dial, with a `caps` member; an adapter that cannot answers `unsupported` (RP-4 §2). Aether can; VARA's published commands cannot (RP-4 §9.2). Driving Aether's own API beside RPMI works today, but only with Aether, which is what RP-4 exists to avoid. |
| Existing coverage | **Implemented** (2026-11-15): RP-4 0.8.0 §4.1, `caps.dial`, `dial` and `tune`, with the dial conversation in the vectors; the Aether adapter maps them to `status.can_tune`, `status.frequency_hz` and `frequency.set`. The panel's **Choose** puts the gateway's channels in a **Channel** box; **Call** (and `radiopost call --dial`) tunes the radio there and back after. A modem without a dial is named, and the user told where to tune. A cut-off gateway tunes to its partner's window the same way. **Tuned as it is picked** (2026-11-17, the author's notes from the 40 m RadioPost mail): picking a channel, a gateway's or a station call's **Dial**, tunes the radio at once, so the radio and the antenna tuner can be set first; **Tuner tone** keys a ten-second carrier (RP-4 1.2.0 §4.3, Aether's `tune`); **Call** finds the radio there and leaves it there, the pick being the operator's choice. A modem that cannot set the dial is said plainly, with the dial to set by hand. A station call also carries a bandwidth (500 or 2300 Hz), for which Aether moves the whole station and back (RP-4 §1.1, §9.1). **A gateway call carries its channel's** (2026-11-24, D50): the bandwidth listed with the channel picked, so *7.101 MHz, 2300 Hz* is the bandwidth the call goes at, whatever Aether's own says. |
| Dependencies | None. Shares its addition with W40 (§12, T1). |
| Effort | Medium: RP-4 and its vectors, the Aether adapter, the client. |
| Priority | **Medium.** Every call starts with tuning, and it removes a common mistake. |
| Recommendation | Accept, with one RP-4 addition designed for W14 and W40 together. |
| Status | Implemented. |
| Author decision | None yet. |
| Notes | **Needs specification review** on a shared modem: RP-4 §1.1 gives each host its callsigns, answering and links, and says nothing of what belongs to the whole station, like the dial (§13, G8). |

### W15. Keep listening for stations

Leave the client answering station-to-station calls, not just the first.

| | |
|---|---|
| Requested by | The editor, from [the on-air tests guide](../user/on-air-tests.md), §7: *Listen* answers one call, then stops. The author, 2026-11-18, after the 40 m sessions from the mobile to the house: the house's client had stopped listening after one P2P session, and the mobile's next calls went unanswered. Requesters: 1. |
| Component | Client. |
| Compatibility | **Fits today**: `listen` (RP-4 §4) stays on. |
| Existing coverage | **Implemented** (2026-11-18): **Listen for P2P** is a switch that stays on (`aria-pressed`, a lamp, **Listening for P2P**) until it is pressed again. The client keeps its connection to the modem, its callsigns claimed and `listen` on, across sessions (`session::keep_listening`), so Aether never stops answering them (a claim ends with its connection, Aether's ADR-0106 §2.1); a connection that failed is opened again, and a modem that is away is tried every 5 s. The command line's `listen` still answers one call. When the panel's program starts, the page asks once whether to listen (asked for 2026-11-20, built 2026-12-07): the panel keeps the question open once a run (`ask_listen` in its state, closed by `POST /api/asked`, Listen or a call), and `ask_listen` false in `notify.json` (the question's box, Setup's *When RadioPost starts*) turns it off. |
| Dependencies | None. |
| Effort | Small. |
| Priority | **Medium.** Station-to-station tests are what testers do first. |
| Recommendation | Accept. |
| Status | Implemented. |
| Author decision | **The author**, 2026-11-18: Listen is a latching switch, back to listening after every session however it ends and after the modem comes back. |
| Notes | A station answering with nobody at it is under automatic control (§97.221). Aether's own documents read every Aether signal as wider than 500 Hz, which confines it to the §97.221(b) segments, and Aether's gate enforces that reading (RP-4 §8). That reading is Aether's; this list has not checked it. |

### W16. Scheduled connections

Call a gateway at set times to collect and send mail, unattended.

| | |
|---|---|
| Requested by | The plan: concept §10, later. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today**: ordinary calls (RP-3). |
| Existing coverage | Planned; not built. |
| Dependencies | W40 with any modem but Aether. |
| Effort | Medium: the schedule, retries, a report of each call. |
| Priority | **Low.** |
| Recommendation | Defer until users ask. |
| Status | Rejected. |
| Author decision | **Not built** (2026-12-25, the sweep of what was discussed and not built). |
| Notes | An unattended call is automatic control: allowed in the US only in the segments of §97.221(b) (RP-7 §5.1 has them). Aether refuses elsewhere; with another modem the client must check (RP-4 §8). |

### W17. Gateways ranked by propagation

The gateway list puts first the gateways the user can probably reach now, not just the nearest:
on HF, by a propagation prediction made both ways and read in the modem's own terms.

| | |
|---|---|
| Requested by | The plan: concept §9 and §10, later. The author, 2026-11-20: a design for choosing a gateway better than Winlink Express does. Requesters: 1. |
| Component | Client; hf-predict's libraries. |
| Compatibility | **Fits today**: grid and channels are in the list (RP-5 §4.4). Optional additions sharpen it: a gateway's `site` and `station`, its listening windows and the post office's `seen` (RP-5), the other station's SNR and a probe (RP-4). |
| Existing coverage | Ranking by distance is built. The list holds the gateways of every post office the user's own knows (gap G13, built 2026-11-12). |
| Dependencies | hf-predict's code moved into libraries without Tauri (the proposal, §11); W55 for the position. |
| Effort | Medium: VOACAP both ways for each channel, batched and cached, turned into each rung's probability by the modem's ladder. |
| Priority | **Medium.** A gateway that scans two bands at two bandwidths is already four candidates to choose among. |
| Recommendation | **Accept**, as [choosing a gateway](04-gateway-selection.md) designs it (its §10, §11): one part of a design whose other parts are W55 to W58. |
| Status | Partly implemented (its Phase 3, 2026-11-21): a both-way VOACAP prediction on each HF channel, read in Aether's terms, with the time picker and hf-predict's evidence ([choosing a gateway](04-gateway-selection.md) §10, §11). The list is still ordered nearest first: ordering by the prediction is W58's, Phase 5. |
| Author decision | Accepted with the proposal, 2026-11-20, and its ten answers (its §21): hf-predict's libraries MIT OR Apache-2.0, in hf-predict's repository; the VOACAP engine bundled with the client. |
| Notes | The earlier recommendation (a prediction only, measurements deferred) is kept in spirit: what is learned stays on the user's computer, and no gateway publishes measurements of its callers. |

### W18. Mail coming down compressed

Mail from the Internet takes less air time on its way down.

| | |
|---|---|
| Requested by | The editor, from reading the post office. Requesters: 0. |
| Component | Post office. |
| Compatibility | **Fits today**: every station must take DEFLATE (RP-2 §4, code 1), and gateways pass the post office's air form on as it is (RP-3 §7). |
| Existing coverage | Built (2026-11-13), after RP-5 0.18.0 §5.3 (G2): every air form the post office makes (mail from email, mail handed in for its own users, held attachments sent, station-to-station mail filed, the part between post offices) is the smaller of uncompressed and DEFLATE (`radiopost_postoffice::air_form`), made once when the message arrives and served the same every time and in every copy placed ahead; what is already stored is never recompressed. The sizes that decide what is held (`max_air_bytes`, `attach_bytes`, the splitting of held attachments) judge that air form. `compress` in `config.json`, on by default; the vector replays run with it off. Measured on `email-in.json`'s `maria-419`: 277 bytes on the air uncompressed, 209 as DEFLATE (−25 %); its photo (`maria-421`, 6 122 bytes) stays uncompressed. The client already compressed what it sends. |
| Dependencies | None. |
| Effort | Small. |
| Priority | **High.** Air time on every message a pilot user picks up. |
| Recommendation | Accept. |
| Status | Implemented. |
| Author decision | **The author**, 2026-11-13: build it, with RP-5 §5.3 first (codes 0 or 1, 1 when smaller, never 2 or 3), the vectors left uncompressed. |
| Notes | The post office never sees the caller's `caps`, so only codes 0 and 1 are safe (§13, G2, settled). Zstandard or a dictionary (W19) would need a post office to make an air form per caller, or a code every station takes. |

### W19. Shorter short messages: a dictionary

Short messages, most of HF traffic, take a fifth less air time or better.

| | |
|---|---|
| Requested by | The plan: D17, RP-2 §4, design §10. Requesters: 0. |
| Component | Client, gateway, post office. |
| Compatibility | **Optional protocol addition** while optional: code 3 is reserved and negotiated (RP-3 §5.1, `caps`). RP-2 §4 says it then *becomes a requirement*, a **breaking protocol change** once Stable (§13, G7). |
| Existing coverage | Planned; the corpus is owed. |
| Dependencies | W18 for any gain on mail coming down. |
| Effort | Medium: write the corpus, train, measure, publish. |
| Priority | **Low.** A measurement before it is a feature. |
| Recommendation | Defer until the corpus is measured. |
| Status | Rejected. |
| Author decision | **Decided** (2026-11-09, D17, CLAUDE.md): trained only on a published corpus, adopted only if it beats DEFLATE by a measured margin. **Not built** (2026-12-25, the sweep of what was discussed and not built): the 2026-11-09 conditions (D17) are moot. |
| Notes | The post office makes one air form for every caller (RP-5 §5.3), so it can use code 3 only if every caller takes it (the requirement), or by keeping a form per code, which breaks resuming downloads across gateways (RP-3 §7). |

### W23. A phone version

Read, write and send by radio from a phone.

| | |
|---|---|
| Requested by | The plan: concept §10, later; design §6; Phase 5. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today** over the Internet (RP-5 §6; mail programs already read the mailbox, concept §5.4), and by radio if the adapter runs on the phone and speaks the modem's own interface. RPMI from the phone to the computer at the radio is an **optional protocol addition** to RP-4 (§13, G4). |
| Existing coverage | Planned, Phase 5. |
| Dependencies | A modem a phone can drive; Aether's own plan for one is on its back burner. |
| Effort | Large. |
| Priority | **Low.** |
| Recommendation | Defer until such a modem exists. |
| Status | Planned. |
| Author decision | None yet. |


### W45. Station to station under an SSID

Call a client at `KK4ODA-2`, or answer as `KK4ODA-7`, while its credential says `KK4ODA`: an
operator's several stations each keep an SSID of their own, so a listener can tell them apart.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-11, planning a test between a laptop and the station's mini PC, both enrolled as KK4ODA. Requesters: 1. |
| Component | Client; RP-1. |
| Compatibility | **Breaking protocol change**, small, and failing safe. RP-1 §6.3 step 3 has the called client compare the callsign it was called at (`HELLO` `gateway`, RP-3 §5.1) with its own exactly, and its own is its credential's `operator`, so a call to `KK4ODA-2` is refused `not-authorized` by every client written to today's text (§13, G12). Comparing base callsigns (RP-0 §6.1) there, for a client answering (RP-3 §10), is a change every client must make to answer under an SSID; an older one refuses the call, so nothing is accepted that should not be. Gateways keep the exact comparison: a gateway's credential names its callsign with its SSID (RP-1 §3), and callers choose it by that name in the gateway list (RP-5 §4.4). |
| Existing coverage | **Protocol settled** (2026-11-15, D40): RP-1 0.7.0 §6.3 has a client called compare base callsigns, the engines and the post office verify that way, and a client routes a call at an SSID of one of its callsigns to that callsign's home. **Built** (2026-12-25, client 0.1.0-beta.85): Setup's **SSIDs** box, or `radiopost callsigns ssids`, names up to eight SSIDs of the computer's callsigns (`ssids.json` in the first home); **Listen for P2P** claims them at the modem beside the callsigns, and on a shared modem one held by another program is left out and said, the rest still answered. |
| Dependencies | G10 (the same comparison at step 2, for a prefix or suffix); W46 (the SSIDs a client answers to are its own setting). |
| Effort | Small: the comparison in the client's engines, the SSIDs claimed at the modem (RP-4 §9.1), test vectors, RP-1's text. |
| Priority | **Low.** It works today at the bare callsign; the SSID only tells listeners which station is which. |
| Recommendation | **Accept, with G10**: one change to RP-1 §6.3, base callsigns compared at steps 2 and 3 for clients, made once while the specifications are Drafts. |
| Status | Implemented. |
| Author decision | **Accepted** (2026-11-15): base callsigns, before 1.0 (D40). **Finish** (2026-12-25, the sweep of what was discussed and not built): the client claims the SSIDs it is given at the modem, so calls to them reach it. |
| Notes | The caller's own SSID needs nothing: its `HELLO` names its credential's `operator`, which the called station's statement echoes (RP-1 §6.5), whatever callsign the modem calls as. |

### W48. What a session has carried, and what is left

See, while a session runs, how much of the mail has crossed each way and how long the rest will
take.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-12: "something cute and visually appealing". Requesters: 1. |
| Component | Client; the session engines in the core library. |
| Compatibility | **Fits today.** The engines count what they already do; the modem's `queued` and `quality` (RP-4 §5) say what it still holds and its rate. Nothing on the air changes. |
| Existing coverage | Built (2026-11-12). `radiopost::session::Progress` counts each message both ways in bytes of its air form: sent when handed to the link, then whole at the `RECEIPT`; received as its pieces arrive; a resumed message only the rest; what was not taken, failed, or offered for another account and not sent, left out. The client takes off what the modem still holds of what it was handed, so sent mail counts as it goes on the air, not when Aether takes it. The panel shows two rings round an envelope, the outer for what goes out and the inner for what comes in, with the counts, the kilobytes and the time left (from what crossed in the last minute and a half, else the modem's rate); the envelope bobs the way the mail goes, and a tick pops in when all of it has crossed. A small pair of rings and the percentage sit in the header. |
| Dependencies | None. W3 (the time on the air shown before calling) is its counterpart before the call. |
| Effort | Medium. |
| Priority | **Medium.** A session of several minutes said nothing of how far it had got. |
| Recommendation | Accept. |
| Status | Implemented. |
| Author decision | Build it (2026-11-12). |
| Notes | The gateway's panel could show its sessions the same way; its engine does not count yet. |

### W56. VHF and UHF gateways judged by the terrain

A VHF or UHF gateway behind a ridge is not ranked first because it is near; the client draws the
path's profile, its Fresnel clearance and its diffraction loss, and lets the operator see what
raising the antenna would do.

| | |
|---|---|
| Requested by | The author, 2026-11-20. Requesters: 1. |
| Component | Client; hf-predict's libraries. |
| Compatibility | **Fits today** with a gateway's grid square, coarsely. An **optional protocol addition** to RP-5 §4.4 makes it useful: `site` (position and antenna height, at the precision the operator chooses) and a channel's `station`. |
| Existing coverage | New. |
| Dependencies | W55 (the position); Copernicus elevation data, fetched and cached. |
| Effort | Large: elevation tiles, profiles, ITU-R P.526 §4.5, link budgets, the profile view. |
| Priority | **Medium.** It matters as soon as VHF gateways (packet, VARA FM, Aether FM) are listed. |
| Recommendation | **Accept**, as [choosing a gateway](04-gateway-selection.md) §8 and §9 design it. |
| Status | Implemented (its Phase 2, 2026-11-21): Copernicus tiles fetched and cached, the path's profile, clearance and Fresnel zone, P.526's diffraction loss and the link budget, the profile view with its antenna slider, the hillshade map and *Prepare this area* ([choosing a gateway](04-gateway-selection.md) §8, §9, §16.2). The list's order by it waits for W58. |
| Author decision | Accepted with the proposal, 2026-11-20: Copernicus everywhere; `site` and `station` proposed for RP-5 with Phase 2. |
| Notes | Copernicus is a surface model (trees and buildings as the radar saw them), said so on every view. |

### W57. Learning from every call

The client records every call it makes, why each failed, and how fast the mail moved, and learns
from it which gateways and channels work from where.

| | |
|---|---|
| Requested by | The author, 2026-11-20. Requesters: 1. |
| Component | Client. |
| Compatibility | **Fits today** from what RP-4 §5 already reports. **Optional protocol additions** sharpen it: RP-4 `quality.peer_snr_db` and `failed.heard`, a probe; RP-5's `seen` from the post office. |
| Existing coverage | A call's outcome is a sentence in the window and the log. |
| Dependencies | None for the records; W17 and W56 for learning against a model. |
| Effort | Large: records, failure classes, the learned estimates, their views and forgetting. |
| Priority | **High.** Everything learned later rests on records kept from the start; a call not recorded is lost. |
| Recommendation | **Accept**, as [choosing a gateway](04-gateway-selection.md) §12 designs it. |
| Status | Implemented (2026-11-21): the attempt records (its Phase 1; version 2 since Phase 4) and the learning (its Phase 4): the failure classes versioned, the offsets, availability and throughput learned with pooling and forgetting, shown beside the model's figures in a gateway's **Details**, and the station-health warning ([choosing a gateway](04-gateway-selection.md) §12, §16.4, §18). It passed its acceptance on simulated streams; the same check on recorded calls waits for version-2 records. |
| Author decision | Accepted with the proposal, 2026-11-20: records kept on the computer with full positions; `seen` and `listens` proposed for RP-5 with Phase 1, the RP-4 additions with Phase 4 and the probe with Phase 6; no automatic transmission, ever. |
| Notes | The records hold no correspondent's address and no subject, as the log does not. |

### W58. Gateways ranked by how soon the mail is done

The list is ordered by when this call's mail is likely to be done, four times in five: a reliable
slow gateway first for a short message, a faster one for a large attachment.

| | |
|---|---|
| Requested by | The author, 2026-11-20. Requesters: 1. |
| Component | Client. |
| Compatibility | **Fits today**. |
| Existing coverage | New. |
| Dependencies | W17, W56 and W57. |
| Effort | Medium: the transaction, the simulation, explanations and ties. |
| Priority | **Medium.** |
| Recommendation | **Accept**, as [choosing a gateway](04-gateway-selection.md) §13 and §14 design it. |
| Status | Deferred. |
| Author decision | Accepted with the proposal, 2026-11-20: the time done four times in five; 30 minutes for priority mail and 10 for emergency; after a failure the client suggests the next candidate and never calls by itself. **Later** (2026-12-25, the sweep of what was discussed and not built); the 2026-11-20 acceptance stands for when it is built. |
| Notes | Expected time is a straight line in the transaction's size, so where two gateways swap places can be shown. |

### W59. P2P stations heard, beacons with a position, and calling them from Call

RadioPost shows which stations the modem has heard, how strongly, where and how long ago, in the
**Call** box, and beacons for its operator, now or every few minutes, with the station's position
in the beacon, so that P2P works with no Internet and without opening the modem's own window.

| | |
|---|---|
| Requested by | The author, 2026-11-27. Requesters: 1. |
| Component | Client; the Aether, Mercury and VARA adapters; Aether. |
| Compatibility | **Optional protocol additions** to RP-4 1.7.0 (MINOR, announced): `heard`'s `dial_hz`, `kind`, `to`, `answers`, `position` and `at`; the `stations` request; `beacon` and `beacon-sent`; `status`'s `beaconing`. No change to RP-3 or any message. In Aether: a program's beacon under its claim, a bit in the beacon saying calls to it are answered, the station's position in the beacon's spare bytes (no protocol version, no extra air time), and the radio's transmit state read before a transmission the station starts. |
| Existing coverage | **Call**'s ▾ lists the stations called before (`/api/called`). Aether keeps the stations it hears and beacons, once or on a timer; RPMI's `heard` exists but no adapter sends it, and RPMI has no beacon. |
| Dependencies | W15 (listening), W57 (the attempt records), D47. |
| Effort | Large: the store and the list; the schedule; the adapters; four Aether changes; the map and band prediction. |
| Priority | **High.** P2P is what works when the Internet is down, and today the operator must find the other station in Aether's window or by voice. |
| Recommendation | **Accept**, as [finding, beaconing and calling P2P stations](07-p2p-stations.md) designs it, in five phases; the first needs no transmission and no Aether release. |
| Status | Implemented (2026-11-28): Phases 1 to 5 of [the P2P design](07-p2p-stations.md), from the stations heard in **Call** to beacons with a position, favourites and the map; the list follows a station heard within a second (manual 1.70.1). Not built: the gateways heard fed to W57's learning, which learns from call records. |
| Author decision | 2026-11-28, the design's §11 (D51): the client may beacon on a timer on D49's terms (the operator starts it, four hours at most), keeps the schedule, and beacons by default only while listening; the position goes exactly by default, in Aether's beacon; a beacon is identified as today; the extras are built. |
| Notes | A RadioPost beacon is the modem's own; nothing RadioPost-specific goes on the air. A presence broadcast was weighed and not proposed: 11 to 27 s on Aether against a beacon's 5.4 s, and only on modems with broadcasts. |

---

## 7. Gateway and post office operation

### W24. Block a caller by address or callsign

The gateway's operator refuses one account, or one station, that misuses the gateway.

| | |
|---|---|
| Requested by | The plan: concept §9. Requesters: 0. |
| Component | Gateway. |
| Compatibility | **Fits today**: `ERROR` `refused-by-policy` after `HELLO`, with a text (RP-3 §5.9, RP-0 §9.3). |
| Existing coverage | **Implemented** (2026-11-14): the gateway's operator refuses an account by its address or a station by its callsign (without an SSID, every SSID of it), with a note for themselves, from the panel's *Refused* card or `radiopost-gateway block --caller` / `unblock --caller` / `blocked`. The list is `refused.json`, read at each call, so it changes while the gateway answers. The engine answers a refused caller's `HELLO`, by the statement's address and callsign and again by the credential's, with `refused-by-policy` and the text "<gateway>'s operator does not carry sessions for <entry>" (RP-3 §5.9), before anything reaches a post office; the session is kept as refused. Post offices are blocked from the command line (RP-1 §7.3). |
| Dependencies | None. |
| Effort | Small. |
| Priority | **Medium.** Operators need it before a gateway is widely known; they stop violating traffic once they know of it (RP-6 §5.2). |
| Recommendation | Accept, in the panel too. |
| Status | Implemented. |
| Author decision | **Decided** (2026-11-14): next, in stage 1 (design §9), with the pilot's backups and mailbox. |

### W26. One gateway, several modems

One gateway answers callers whatever modem they run: Aether HF and Mercury on the same channel, or
HF and VHF packet, each modem on a radio of its own or sharing one.

| | |
|---|---|
| Requested by | The plan: design §5.2 (*Modem host*); the county EOC of concept §2. The author (KK4ODA), 2026-11-11: Aether HF and Mercury on one gateway. Requesters: 1. |
| Component | Gateway. |
| Compatibility | **Fits today.** The gateway holds one RPMI connection per adapter (RP-4 §2), and its record lists every channel with its modem (RP-5 §4.4): the same dial twice, once per modem, is allowed. Two modems on one radio need no protocol either: the gateway turns `listen` off on the others while one has a call or a link (RP-4 §4), and each modem hears the other's signal as busy (RP-4 §5). Listing a Mercury channel needs a modem name RP-5 §4.4 does not have: an **optional protocol addition** (§13, G11). |
| Existing coverage | Built (2026-11-15): `more_modems` in the gateway's settings (Setup's **More modems**, `radiopost-gateway modem --add`), each an RPMI adapter or Aether. The gateway carries one session at a time: while it carries one on a modem it turns `listen` off on the others, and a call one of them answered before it heard is aborted once the session is over; calls to partners go on the first modem; each channel in the registration names its modem. `gateway/tests/several_modems.rs` runs one gateway on two loopback channels. Two sessions at once on two radios are not built: one gateway, one session. A third modem, Data2G, through the VARA adapter's `--data2g` (2026-12-05; the manual's *Data2G as well*): the gateway takes any number. |
| Dependencies | W20 for Mercury; W22 for packet; W40, since Mercury checks no band rules; G11. |
| Effort | Medium for a modem per radio. Large for two modems on one radio: shared audio and keying, the gateway holding one modem quiet while the other works, a guide, and tests with two real modems. |
| Priority | **Medium.** A gateway that serves both modems' users doubles who can reach it; it is not needed for the pilot. |
| Recommendation | Accept, as one capability configured per radio: modems on separate radios run side by side, and modems sharing a radio take turns, the gateway keeping the others from answering while one has a call or link. |
| Status | Implemented, one session at a time on any modem; sessions side by side on separate radios not yet. |
| Author decision | None yet. |
| Notes | On one radio, both modems hear the same audio, which the operating system can share; only one may transmit at a time, and the radio's keying must be shared too: through rigctld or FLRig, which Aether supports and which Mercury's Hamlib keying can reach, since only one program can hold a CAT port. Two callers at the same instant could each be answered once; the gateway aborts the later, and the two calls had already collided on the air. Aether's gate checks only Aether's transmissions. Design D19 says two modems cannot share one sound card: true for transmitting, not for listening. |

### W36. One mailbox, by radio and by mail program

Mail read in a mail program is not offered again by radio. Mail sent by radio shows in the mail
program's Sent folder. Mail between users of the same post office reaches them whichever way they
read, including from members with no licence who use only a mail program.

| | |
|---|---|
| Requested by | The plan: concept §3.1 (email-only members), §5.4; RP-5 §6.3, `radio_skips_read`. Requesters: 0. Includes W12. |
| Component | Post office. |
| Compatibility | **Fits today.** Email-only members hold no credential (RP-1 §1), and their mail to radio users is third-party traffic (RP-6 §5.1). |
| Existing coverage | **First part built** (2026-11-13; RP-6 0.7.0 §2.6, RP-5 0.19.0 §6.3 and §6.5). The door sees mail users submit from their mail programs, signed in (Stalwart's MTA hook on every session, `context.sasl.login`, tried on Stalwart 1.1.0): not judged by its sender or size (since 2026-11-26 refused when encrypted or carrying an executable, G24), filed for the radio for each account here (third-party, G16), its recipients added to the sender's accept list; the service's own submissions pass untouched. Mail sent by radio to a user here goes to their Stalwart mailbox too, as RP-6 §3.1's email; an address here with no account (an email-only member, W12) gets only the email, and no longer a radio mailbox that turned it into a judged account. `radio_skips_read`: every minute the service reads `$seen` over JMAP with the mailboxes key (Stalwart's `impersonate`, the account's `accountId`), matches by `Message-ID`, and takes what was read as picked up, dropping its copies. **Second part built** (2026-11-15; RP-6 0.8.0 §2.6): a message an account hands in by radio is queued for its Sent folder, and a pickup by radio for a read mark (`State::to_mailboxes`); every minute the service uploads §3.1's email (RFC 8620 §6.1, to the host it reaches the mail server at) and imports it into the mailbox with the role `sent`, read, unless it is there already, and sets `$seen` on the copies a `Message-ID` finds; mail that reaches the mail server after its pickup is marked when it does, and what never does is given up after two days. Tried against a stand-in only, not yet on Stalwart. |
| Dependencies | None. |
| Effort | Large: JMAP both ways, and every path mail takes inside the post office. |
| Priority | **High.** Mail that never reaches the radio is mail silently lost to a radio user, and pilot users with the Internet will meet it at once. |
| Recommendation | Accept. Also fill the accept list from mail sent in a mail program, as from mail sent by radio (RP-5 §6.5 names only radio paths): concept §5.1 promises that writing to someone adds them, and that removes most of the need for W37. |
| Status | Implemented: the first part released in 0.1.0-beta.14; the Sent folder and pickups marked read built, to be tried on the pilot's Stalwart. |
| Author decision | **Decided** (2026-11-13): built next, in two parts. First what loses mail or wastes air: mail from a mail program to a user here reaches the radio, mail sent by radio to a user here reaches the mail program, `radio_skips_read` is honoured, and mail sent from a mail program fills the accept list. Later: mail sent by radio in the mail program's Sent folder, and radio pickups marked read there (2026-11-14) Its second part is stage 1 (design §9). |

### W37. The accept list on a web page

Add or remove senders from any browser.

| | |
|---|---|
| Requested by | The plan: concept §5.1. Requesters: 0. |
| Component | Post office. |
| Compatibility | **Fits today**: the post office's own page over the same list (RP-5 §6.5, RP-6 §2.2). |
| Existing coverage | Planned; the client changes the list. |
| Dependencies | A login for the page. W36 covers the common case. |
| Effort | Medium: a page, and a login to keep safe. |
| Priority | **Low.** |
| Recommendation | Defer: the client and W36 cover most uses, and a web login is one more thing to secure. |
| Status | Rejected. |
| Author decision | **Not built** (2026-12-25, the sweep of what was discussed and not built). |

### W38. Backups and a backup mail server

A post office that loses its server loses no mail, and is rebuilt in hours.

| | |
|---|---|
| Requested by | The plan: concept §8.5; the pilot is to run with nightly off-site backups and a backup mail server (concept §12). Requesters: 0. |
| Component | Post office. |
| Compatibility | **Fits today**: one operator's servers; no protocol. |
| Existing coverage | Backups built (2026-11-12, with W49): the key, settings, state and held attachments each night beside the service, the last seven; a backup sealed with the operator's passphrase from the desk, kept on their computer; `radiopost-po backup` and `restore`, a restore tried in the tests. **The mailboxes** (2026-11-13): each night between 08:00 and 12:00 UTC the service asks the root-owned jobs runner for the fixed job `mail-backup` (`radiopost-po mail-backup`): Stalwart stopped, `/var/lib/stalwart` (RocksDB: mail, accounts, passwords, DKIM keys) and `/etc/stalwart` (`config.json`, the environment) archived with `tar`, Stalwart started again whatever happened, never copied while it runs (Stalwart 1.x's *Backup and restore*: without a file system snapshot, stop, copy, start); the archive root's and the service's alone, the last three kept. Health shows the mailboxes' last backup and its size, and when a backup was last downloaded: amber after 7 days, red after 30 (never: amber, red after 30 days of watching); only a download counts (concept §8.5). *Download a backup* and `backup --to` carry the newest mailboxes; `restore` puts them back (Stalwart stopped, its directories moved aside, unpacked, started), refusing an archive that names anything outside them, tried in the tests against a stand-in directory. **Off the server by themselves** (2026-11-14, the author's choice: to the operator's own computer): turned on from the desk's Server tab or `radiopost backups on`, the client makes an X25519 key pair, keeps the private half in `backup.key` in its first home and registers the public half with the post office (`/office/backup-keys`, eight computers at most, each with *Forget*); while the app is open it asks every hour and fetches each new backup, the newest mailboxes with it, sealed to that key (`radiopost_api::sealing`: X25519, HKDF-SHA256, ChaCha20-Poly1305, the header bound to the seal), into a folder of the operator's choosing, the last ten kept; the server keeps nothing that opens them; `radiopost backups open` gives the zip `restore` takes. A fetch counts as a copy off the server, and Health names the computer. **The backup mail server** (2026-11-15): a second mail server listed after the post office's own MX relays the post office's mail to it; its own door (`radiopost-po backup-door`, `backup_mx.rs`) judges with the door's rules (`email::first_refusal`, shared) over a copy of the accounts, accept lists, known post offices, `max_email_bytes` and sent `Message-ID`s, fetched every five minutes from `GET /door/snapshot` with a token the operator makes (`backup-mx --add`, kept as a hash) and kept on disk; it checks the sender itself, and what it takes carries `X-RadioPost-Door`, its DMARC and DKIM verdicts sealed with an HMAC under a key derived from the token, over the envelope sender, the body and the time (seven days), which the post office's door takes in place of its own checks. Tried against the service in `tests/backup_mx.rs`; the guide's §15 sets it up. |
| Dependencies | None. |
| Effort | Medium. |
| Priority | **Critical** for the backups: the pilot's server now holds real mail, its users' accounts and the post office's key. The backup mail server is **Medium**. |
| Recommendation | Accept: backups now, and a restore tried once; the backup mail server after. |
| Status | Implemented: the backups, the mailboxes included, going to the operator's computers by themselves, and the backup mail server; the backup to be set up for the pilot. |
| Author decision | **Decided** (2026-11-14): next, in stage 1 (design §9): backups sent off the server by themselves; the backup mail server after. |
| Notes | A backup mail server must refuse as the door does, or it sends bounces to forged senders later (D15, RP-6 §2.1), so it needs the accept lists (concept §13 left this open). Without one, senders retry for days (RFC 5321) and only time is lost. Concept §8.5 has the nightly copy go to a third company; it goes to the operator's computers instead, and only while the app is open there, so Health still turns amber and red when none has fetched or downloaded one for a week. A large mail store makes each copy large: it travels whole in one HTTPS answer, read up to 1 GB (the client had read answers up to 10 MB, ureq's default, and a larger download had failed silently). The key file is what opens a computer's copies: the guide says to keep a copy of it or turn this on on a second computer. |

### W49. The post office run from the client, and set up by its program

Run a post office without a shell: decide who joins, see the accounts, make codes, read the
checks, update and restart the server, keep backups, all from the RadioPost client; and set the
server up with one program instead of a page of commands.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-12: running radiopost.org had meant pasting Debian commands; a dashboard, registration approved by FCC and QRZ lookups, a terminal holding the login. Requesters: 1. |
| Component | Post office, client; RP-5. |
| Compatibility | **Optional addition** (RP-5 0.14.0): applications (§6.7) and the operator endpoints (§7), which a post office may offer and a client may use; the rest is `radiopost-po`'s own members and endpoints under `/office/`, which RP-5 §7.2 and §7.3 allow and other clients ignore. |
| Existing coverage | Built (2026-11-12), design D35. The desk in the client (for the post office's operators, logged in with their own credential): applications approved, declined or sent a postcard, with the FCC copy's and QRZ's evidence; accounts and their devices; codes; mail out; the hourly checks, with an email when one turns red; jobs the server's administrator runs from a fixed list through a root-owned systemd unit; nightly backups and sealed ones downloaded; a terminal by the system's own SSH; the server's state copied for a Claude session. Every account gets its mailbox in Stalwart (or by a program): at an approval, with the welcome; with a code for a new address, its password shown to the operator; at a postcard's enrollment, with the welcome. Health and the Accounts tab name an account without one, and **Make mailbox** makes it; **New password** gives a user who lost theirs a new one (Stalwart has no reset of its own), only the password changed. `radiopost-po install` sets a Debian server up step by step. Other post offices (gap G15, built 2026-11-12): known, seen and blocked on the desk's *Post offices* tab, followed in DNS. |
| Dependencies | W10 (LoTW) would let an application be approved without a person. |
| Effort | Large. |
| Priority | **High.** Every new user needed a shell on the server. |
| Recommendation | Accept. A terminal inside the client that kept the server's login was turned down: it makes the operator's computer the server's key, and does not make Debian easier, only moves where commands are pasted. |
| Status | Implemented. Stalwart 1.1's account API is tried against a stand-in, not the pilot's Stalwart: `mailboxes --check` first. |
| Author decision | Build it, all of it (2026-11-12). |
| Notes | The FCC's public licence data carries no email addresses (none in 1.7 million records of 2026-11-08), so D33's "code sent to the address the licence record holds" can only be the postal address: the postcard. |

### W50. A gateway that scans its channels

A gateway with one radio listens on several channels, a while on each, as many Winlink gateways do
with RMS Trimode, and a client finds it on any of them.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-17: most Winlink gateways scan several channels with Trimode; what would be the most robust way for RadioPost Gateway? Requesters: 1. |
| Component | Gateway, client, adapters (Aether). |
| Compatibility | **Optional protocol addition** to RP-4 (`caps.scan`, the `scan` request and event, `connect`'s `call_s` with `caps.call_s`) and RP-5 §4.4 (a channel's `scan_s`). Adapters, gateways and clients that ignore them keep working (RP-4 §2). A gateway listing only the channels it listens on (G21) is a SHOULD, so that it stays MINOR (RP-0 §8.3). |
| Existing coverage | New. The gateway listens on one dial, and tunes away only for its own calls (RP-4 §4.1, RP-7 §5). Its record can list channels it never sits on (G21). |
| Dependencies | W14 (the dial); Aether's scan (its ADR-0129, 0.2.0-beta.162). W26 is the alternative: a second radio needs no scan. |
| Effort | Large: Aether's scan and the harness work to judge it, RP-4 and RP-5 1.1.0 with their vectors, the gateway, the client, three conformance tests. |
| Priority | **Medium.** A gateway serving a region wants more than one band. The pilot does not need it. |
| Recommendation | Accept, as [the scanning proposal](03-scanning.md) designs it: the modem scans, never leaving a dial while a frame is arriving or anything is owed there; the gateway says where; the client calls for as long as the gateway's record says. Not Trimode's way, a program outside the modem cycling `listen` and `tune`: that rebuilds the races Aether has fixed five times for Trimode. |
| Status | Built (2026-11-17): RP-4 and RP-5 1.1.0, the gateway's *Scan these channels*, the client's call that lasts, A-06 ([the proposal](03-scanning.md), §9). C-13 and G-10 next. |
| Author decision | Accepted as proposed, 2026-11-17: the operator wins over a scan, G21 a SHOULD, Aether's harness before the air. |
| Notes | Aether's timing model: a call of *n* + 2 tries finds a gateway scanning *n* channels every time on a good path; Aether's default two tries find it 26–63 % of the time. At four channels a call nobody answers lasts about 91 s. Channels on one band inside one passband could be heard at once without scanning (Aether's ADR-0129 §4); not proposed now. |

### W54. Unregister a gateway, and choose the account that registers it

Take a gateway's registration back, from the gateway or from the post office's desk; and say which
of the client's accounts, and so which post office, a gateway registers with.

| | |
|---|---|
| Requested by | A tester, by email to the author, 2026-11-18: setting up RadioPost Gateway against his own test post office, the gateway registered with radiopost.org under his radiopost.org account, the client's first; he found no way to unregister it, nor to tell the gateway which account to use. The author answered that he would add it. Requesters: 1. |
| Component | Gateway, post office, client (the desk); RP-5. |
| Compatibility | **Optional addition** (RP-5 1.2.0): `DELETE /gateways/{callsign}` for the record's operator (§6.4), which 1.0.0 named and said no more of, and `DELETE /office/gateways/{callsign}` for the post office's operators (§7.7). A post office of 1.1.0 answers either `404` and keeps the record; a gateway that meets a `404` reads the gateway list before it forgets its registration (G23). Choosing the account is the gateway's own business. |
| Existing coverage | New. The gateway registered from the client's first home (W46 keeps the others in `callsigns/<n>`), so with several accounts it used the first; registering again with another account replaced `credential.hex` and `record.json` and left the first registration listed. Nothing took a record off a post office's list but an edit of its `state.json`. |
| Dependencies | W46 (several accounts in one client). |
| Effort | Medium: RP-5 1.2.0 and its vectors, the post office's endpoints, desk tab and commands, the gateway's account choice, Unregister and commands. |
| Priority | **High.** A tester's gateway sat on radiopost.org's list by mistake, and copies of mail would have been placed there. |
| Recommendation | Accept. Withdrawing revokes the gateway's credentials, drops the items placed there, and leaves the mail in the mailboxes. A gateway is registered with one post office at a time (a callsign in two lists is ambiguous to a third reader, RP-5 §4.4), so registering elsewhere while registered is refused, and a withdrawal waits until the sessions it carried while cut off are reported. |
| Status | Implemented (2026-11-18): RP-5 1.2.0 §6.4 and §7.7 with `api-exchanges.json`'s and `api-office.json`'s cases; the post office's endpoints, the desk's **Gateways** tab, `radiopost-po gateways` and `unregister`; RadioPost Gateway's **Account**, **Register with …** and **Unregister**, `accounts`, `register --account`, `unregister [--here]`; the form filled from the record last registered. |
| Author decision | Asked for by the author, 2026-11-18. |
| Notes | Before the release that carries it, a post office's operator takes a registration off by hand: the gateway's credential revoked on the desk's Accounts tab, and the record taken out of `state.json` with the post office stopped (the server guide, chapter 9). |

---

## 8. Offline and disconnected operation

The author decided the order (CLAUDE.md, *Decided by the author*): copies placed ahead, then the
gateway's queue, then forwarding by radio.

### W27. Copies placed ahead

Mail waiting for a user is copied to their usual gateways, so it can be picked up while the
Internet or the post office is down. The user names those gateways in the client.

| | |
|---|---|
| Requested by | The plan: concept §6.1 and §10, D12, Phase 3. Requesters: 0. Includes W9. |
| Component | Post office, gateway; the client names the gateways. |
| Compatibility | **Fits today**: RP-5 §5.8 and §6.3, the flag `copy` (RP-3 §5.2), serials (RP-3 §6.2). |
| Existing coverage | **Built** (2026-11-13). The gateway's side: the operator says in RadioPost Gateway's Setup (or `copies`) whether it holds copies and its limits, and its registered record says so (RP-5 §4.4); it polls its own post office without stopping, and each other post office that answers `placing` true, asking those it knows with `wait=0` at most hourly; it keeps each item in `store.json` before acknowledging the cursor, applies drops and expiry, holds no more users than it said, and keeps `forward` items for Phase 4; its panel shows what it holds (never the text). The post office answers `GET /copies` as a long poll (`wait`, up to 60 s). The client's Setup ticks the usual gateways from the gateway list (every known post office's, D36), with *Skip mail I have read*, merged into the settings at the post office (W9). Tested end to end (`core/gateway/tests/offline.rs`) and by P-06 and G-03. |
| Dependencies | Phase 2. |
| Effort | Large: the long poll, the gateway's store, drops and expiry, the client's setting. |
| Priority | **High**: first of Phase 3. |
| Recommendation | Accept. |
| Status | Implemented; released in 0.1.0-beta.14 with W28 and W29. |
| Author decision | **Decided** (CLAUDE.md): first of the Internet-down features. **Decided** (2026-11-13): W27, W28 and W29 go out in one release, after W36's first part |

### W28. The gateway's queue while offline, and its reports

A gateway that has lost the Internet still checks callers, takes their mail and serves its copies,
and reports everything once it is back.

| | |
|---|---|
| Requested by | The plan: concept §6.2, Phase 3. Requesters: 0. |
| Component | Gateway, post office. |
| Compatibility | **Fits today**: RP-3 §9 and `online` (RP-3 §5.2), keys and revocation lists kept (RP-1 §7.3), `POST /reports` (RP-5 §5.6). |
| Existing coverage | **Built** (2026-11-13). Online or not is decided per session: when the caller's post office cannot be reached, the engine is given an `Upstream` answered from the gateway's store (`online` false, said in a `NOTICE`). It checks the credential and statement itself with the keys and revocation lists it keeps (RP-1 §5, §6.3, its own replay cache), fetched while online and refreshed every 6 hours: from DNS and one hop of lists (RP-1 §7.3), or, for a post office named in its settings with no DNS, from the key that signed its own credential (G20). It lists its copies (`copy`, `held` without an air form), applies RP-6 §5.1 with a `NOTICE` of what it held back (online too), takes the caller's messages into a session record written before its `RECEIPT`, declines `already-have` what is in its queue or passed on in 30 days, and records pickups. Reports go oldest first once a post office answers again, and each result is acted on; a record is kept 30 days. The panel shows the queue and the last reports. Tested by G-03, G-05, P-05 and end to end. |
| Dependencies | W27. |
| Effort | Large. |
| Priority | **High**: second of Phase 3. |
| Recommendation | Accept, shipped with W29. |
| Status | Implemented; released in 0.1.0-beta.14 with W27 and W29. |
| Author decision | **Decided** (CLAUDE.md): second, after copies placed ahead. **Decided** (2026-11-13): in one release with W27 and W29 |

### W29. The sender's client follows queued mail

The user sees mail as queued at a gateway; the client offers it again until a post office has it,
and says so if it may have been lost.

| | |
|---|---|
| Requested by | The plan: D25. Requesters: 0. |
| Component | Client. |
| Compatibility | **Fits today**: RP-7 §3.6. |
| Existing coverage | **Built** (2026-11-13). The engine says `WELCOME`'s `online` (`Event::Welcome`). A message a cut-off gateway takes stays in the outbox, kept as queued there with the time; it is offered again, but not to a gateway cut off at the last call for 30 days (`vectors/queued.json`'s offer cases); an online gateway's `complete` or `already-have` makes it sent (an `already-have` from an online gateway had left any message in the outbox for good); after 30 days the call says it may have been dropped, and goes on offering it. The outbox shows *queued at* a gateway, or *may have been dropped*, in the panel and on the command line. Tested by C-09, `queued.json`'s replays and end to end. |
| Dependencies | W28. |
| Effort | Medium. |
| Priority | **High.** Without it, a message a cut-off gateway drops is lost with nobody told (D25). |
| Recommendation | Accept, and ship with W28, never after it. |
| Status | Implemented; released in 0.1.0-beta.14 with W27 and W28. |
| Author decision | **Decided** (2026-11-13): in one release with W27 and W28 |

### W30. Forwarding by radio

Mail leaves an area that has lost the Internet, and comes back in, by radio between gateways.

| | |
|---|---|
| Requested by | The plan: concept §6.3; D18, D21 to D23, D26; Phase 4. Requesters: 0. |
| Component | Gateway, post office. |
| Compatibility | **Fits today**: RP-7, with its additions to RP-3 and RP-5 already made. |
| Existing coverage | **The forwarding session built** (stage 3, 2026-11-15): both session engines, placements checked, partners named by their operators, a cut-off gateway forwarding its queue on the operator's word, the partner reporting with the path. **Mail for a cut-off area built** (stage 4, 2026-11-15): routes set from the server, forward items with signed placements, dropped when the gateway is back. **Windows, the published routes and the choice of partner built** (stage 5, 2026-11-15): a gateway's windows kept in its settings and published in its record only inside its country's segments (RP-7 §5.1), routes at `GET /routes`, a cut-off gateway calling its partners inside their windows by itself (three tries a minute apart, never on a busy channel) and keeping its queue for a partner that reaches the Internet (RP-7 §6.2); F-01 to F-06 pass, each shown failing on a planted fault. The first trial on the air, on one shared channel, has its guide (`docs/user/on-air-forwarding.md`); the author deferred it (2026-11-15). A gateway does not retune to a partner's channel (W14, W40). A route through a gateway of another post office has the same gap as W27 (G14). |
| Dependencies | W27, W28; W26 when a partner is on another radio; W40 for modems other than Aether; W41 outside the US. |
| Effort | Large. |
| Priority | **Medium**: Phase 4. |
| Recommendation | Accept. |
| Status | Implemented, on one shared channel; the trial on the air deferred by the author until later. |
| Author decision | **Decided** (CLAUDE.md): after the gateway's queue. (2026-11-14) Stages 3 to 5 (design §9); its first trial on the air between two gateways on one shared channel, the dial (W14, W40) after. |

### W31. Local delivery at a cut-off gateway

Neighbours who use the same cut-off gateway (a shelter and the EOC) exchange mail at once.

| | |
|---|---|
| Requested by | The plan: D24. Requesters: 0. |
| Component | Gateway; the client asks by content ID (RP-3 §5.6, `ids`). |
| Compatibility | **Fits today**: RP-7 §4.4, reported with `local_pickups` (RP-5 §5.6). |
| Existing coverage | **Implemented** (2026-11-15). A cut-off gateway's local users are those it received a copy placed ahead for in the last 30 days (`Store::copies_seen`, `session::gateway::is_local`); a message handed to it that names one is kept for them, listed with serial 0 and the flag `local` after the copies of the same priority, sent by content ID without a serial (RP-3 §5.6 key 4), and its pickup reported with the user's record (`local_pickups`, RP-5 §5.6); what was kept goes once the sender's record is reported. The client asks for local mail by content ID and keeps it; its Waiting folder shows it kept at the gateway. `session-05` replays byte for byte on both sides, `local-delivery`'s cases against the rule; C-10, G-06 and P-05's local pickups pass. |
| Dependencies | W27, W28. It needs no partners and no forwarding. |
| Effort | Medium. |
| Priority | **Medium.** In an outage, much of the mail that matters is between neighbours (D24). |
| Recommendation | **Modify**: build it right after W28, in Phase 3, not with W30. It needs only the copies (which say who the local users are) and the offline reports. This keeps the author's order: forwarding still comes after the queue. |
| Status | Implemented. |
| Author decision | **Decided** (2026-11-14): stage 2 (design §9), after the pilot's protection and before forwarding. |

---

## 9. Forms and applications

### W32. Forms

Fill in ICS-213 and other public forms. The recipient sees the form; an email reader gets a
readable copy.

| | |
|---|---|
| Requested by | The plan: concept §10, later; design §9, Phase 5; RP-2 §2 reserves key 13 for forms. Requesters: 0. |
| Component | Client; a published form format. |
| Compatibility | Recommended: an **application-layer capability**, the form's data as a file of a published type in `files`, with the sender's client writing the readable text in `body`, so any client and any email reader shows it; nothing below changes. As reserved: an **optional protocol addition** defining key 13 (RP-2 §2), with RP-6 saying how a form becomes email. |
| Existing coverage | **Implemented** (2026-11-15), as key 13 (RP-2 1.1.0 §8, RP-6 1.1.0 §3.1): a form travels as its template's 8-byte fingerprint and its values by field number, typed (dates as days, times as minutes), with fields bound to the message's subject, date and time left out. Each station holds the template (`forms/`, ICS-213 first, after FEMA's public-domain form) and makes the form's text from it; without it, the values by number. The client's **Form** in the composer and `compose --form --field`, `forms`, `show`; the post office writes the form's text in the email. Test vectors: `forms.json`, `shelter3-213`. |
| Dependencies | None. |
| Effort | Large: a template format, a set of forms, an editor and a viewer. |
| Priority | **Medium**; likely to rise, since emergency groups ask for forms first. |
| Recommendation | **Modify**: application layer first. Interoperability needs a published form format either way, but as a file it asks nothing of RP-2 or RP-6. Use key 13 only if a measured air-time saving pays for a specification. Measured (2026-11-15, the author asking that forms take as little air as possible): an ICS-213 with five fields is 253 bytes on the air as values, against 320 as text and 778 as a form file with its text (XML in `files`); key 13 was used. |
| Status | Implemented, 18 forms and their reports on a map, and a group's own forms: [forms for most jobs](06-forms.md), step 4 built (templates by fingerprint, RP-5 1.8.0 §4.7 and §6.8: the post office serves them and takes its users' in; the client imports, exports, fetches and hands them in); step 3 built (the client's **Reports**, CSV and GeoJSON; map links in email, RP-6 1.3.0); step 2 built (FEMA's ICS 202, 204, 205, 205A, 206, 208, 210, 211, 213, 213RR and 214, each printing as FEMA's paper form, and RadioPost's own Check-In, Check-Out, Communications Log, Damage Report, Position Report, Situation Report and Storm Report); step 1 built (RP-2 1.4.0's types `position`, `datetime`, `multi`, `rows`, `heading`, a number's `scale` and `unit`; the composer, the reader and `compose --field` take them, a position field filled from W55). |
| Author decision | No compatibility with Winlink's programs (CLAUDE.md, decided): templates from FEMA's public forms in an open format (concept §10), not Winlink's. 2026-11-24, with [forms for most jobs](06-forms.md): a post office serves templates by their fingerprint; the ARRL's and the Red Cross's forms wait for their permission, which the author asks; a position goes exactly as it is, by default. |

### W33. Position reports

Send where a station is, for a map or a net.

| | |
|---|---|
| Requested by | The plan: concept §10, later; RP-4 §6 reserves broadcasts for it. Requesters: 0. |
| Component | Client; a service that collects them. |
| Compatibility | **Application-layer capability** as a message to a position service, at a session each: a template with a `position` field (RP-2 1.4.0), [forms for most jobs](06-forms.md) §4.5. As a broadcast to everyone listening, an **optional protocol addition** (a new specification) carried only by modems with `caps.broadcast` (RP-4 §6). |
| Existing coverage | Built: a Position Report (or any form with a position) as mail, and by broadcast to a circle (RP-8 0.3.0's report), once or again every 10 to 60 minutes. |
| Dependencies | None. Shares a broadcast format with W34 (§12, T4). |
| Effort | Medium. |
| Priority | **Low.** |
| Recommendation | Defer; application layer first when wanted. |
| Status | Implemented: [forms for most jobs](06-forms.md), steps 2 and 5. |
| Author decision | 2026-11-24, with [forms for most jobs](06-forms.md) §9: a report by broadcast is a circle's, tagged with its key; it carries any form with a position; it goes once, or again every few minutes while the operator is at the station; nobody answers it. 2026-11-30: a report to one station is answered with `heard` by that station, as an alert is, and its sender shows whether it came; a report to the whole circle is still not answered (RP-8 0.5.0). |
| Notes | Repeats are under the operator's control: the client repeats a report only while its window is open, for four hours at most, and a gateway program sends none (RP-8 §8). |

### W34. Bulletins

Read a net's or an agency's bulletins.

| | |
|---|---|
| Requested by | The plan: concept §10, later; RP-4 §6. Requesters: 0. |
| Component | A list service; the client. |
| Compatibility | **Application-layer capability** as mail from a list address: every reader downloads a copy. As a broadcast: one transmission for everyone, an **optional protocol addition**, and no acknowledgement, so a missed bulletin still needs the mail copy. |
| Existing coverage | Mail from a list address is W60's lists (2026-11-30): a list's senders write once, every member downloads a copy. A bulletin board apart from mail is not built. |
| Dependencies | None for mail. |
| Effort | Medium for mail; large for broadcasts. |
| Priority | **Low.** |
| Recommendation | Defer; mail first. Broadcasts only if a busy net shows the air time matters, and then one format with W33. |
| Status | Rejected. |
| Author decision | **Not built** (2026-12-25, the sweep of what was discussed and not built): lists (W60) are enough. |

### W35. Services that answer by mail

Write to an address for a catalogue, a weather report or a blank form, and get the answer as mail.

| | |
|---|---|
| Requested by | The plan: concept §10, later (catalogue requests). Requesters: 0. |
| Component | Application layer: a service at a post office or anywhere on the Internet. |
| Compatibility | **Application-layer capability**: ordinary mail both ways. Writing to it puts it on the accept list (RP-5 §6.5). |
| Existing coverage | Planned; nothing needed from RadioPost. |
| Dependencies | None. |
| Effort | Small for each service. |
| Priority | **Low.** |
| Recommendation | Accept as the application layer's: anyone may run one. |
| Status | Deferred. |
| Author decision | **Left to others** (2026-12-25, the sweep of what was discussed and not built): an application for other people to write on RadioPost. |
| Notes | An answer arriving as ordinary email is third-party mail (RP-6 §5.1), held back from stations in countries without an arrangement. |

### W52. Time-sensitive alerts between stations that share a keyword

One station calls another for attention: an alarm and the window coming forward at the other end,
until its operator acknowledges or replies. Only stations that share a keyword can do it.

| | |
|---|---|
| Requested by | The author (KK4ODA), 2026-11-18: "one station calling another and that triggering an on-screen alert and a sound, with a reply button … only if the two clients share a given key word, user setable". Requesters: 1. |
| Component | Client; the spec RP-8; RP-0's registries; RP-4 §6. |
| Compatibility | **Optional protocol addition**: a new specification, RP-8 (Draft), carried as RP-4 broadcasts, which programs that do not know it drop (RP-0 §9.5). RP-0 1.1.0 registers its contexts and the broadcast types; RP-4 1.3.0 says every host hears a broadcast (G22). Nothing else changes. |
| Existing coverage | New. RP-4 §6 reserved broadcasts; the Aether adapter already carried them as datagrams. |
| Dependencies | A modem with broadcasts: Aether only, today. T4 (one broadcast format with W33, W34). W51 (levels and sounds). |
| Effort | Medium: RP-8 and its vectors, the core's `alert`, the client's `alerts`, the panel, the manual. |
| Priority | **Medium.** A net or a family on the air wants it; the pilot does not need it. |
| Recommendation | Accept, improved: the keyword never goes on the air, it makes a key (PBKDF2, 600 000 iterations) and every alert carries an 8-byte HMAC tag, so the text stays plain (§97.113(a)(4)); circles, not one keyword, each with a check the operators read to each other; a broadcast, not a call, so it reaches a path too weak to connect (16 s on Aether); `heard`, `seen` and a reply, signed the same way; the sender tries once more; a time window and the tags kept stop replays; five alarms from one callsign in ten minutes, then quiet. Not per-person signatures (D42). |
| Status | Implemented (2026-11-18): RP-8 0.1.0, `vectors/alerts.json`, `radiopost::alert`, the client's Alerts view, its alarm and its answers, carried between calls and while listening. |
| Author decision | Asked for, 2026-11-18; "write it up and implement it" with the editor's defaults: shared keyword circles, broadcast only, only circles and named addresses time-sensitive. |
| Notes | `heard` goes with nobody at the radio: an automatic transmission, which a circle can turn off (RP-8 §8). A gateway program neither alerts nor answers. VARA, ARDOP, Mercury and packet carry no broadcasts; a session fallback for them would cost a call each way and is not built. |

---

## 10. Adapters and interoperability

### W20. An adapter for VARA-style modems: VARA HF, VARA FM and Mercury

Use RadioPost with VARA, which many stations already run, or with Mercury, Rhizomatica's open
HF modem, as a client or a gateway.

| | |
|---|---|
| Requested by | The plan: concept §7, design §5.4, Phase 5 (VARA). The author (KK4ODA), 2026-11-11 (Mercury), 2026-12-05 (Data2G). Requesters: 1. |
| Component | Adapter. |
| Compatibility | **Fits today.** Mercury offers a VARA-compatible TNC interface (its `docs/TNC.md`: commands on port 8300, data on 8301), so RP-4 §9.2's mapping serves both; a note in RP-4 §9 on where Mercury differs is informative, a PATCH. Neither can be shared: a host holds the single `MYCALL` list. Neither checks band rules (RP-4 §8). Mercury's `BUFFER 0` means the other station has acknowledged everything, so its adapter can report `delivered`; VARA's means only sent. Naming Mercury in a gateway's record needs G11. |
| Existing coverage | Mercury built (2026-11-12), `adapters/mercury` (`radiopost-mercury`), from Mercury's `docs/TNC.md` and its source, and RP-4 §9.6 written from it. It passes the tester's A-01 to A-04 through two adapters on a stand-in for two Mercury modems on one channel; and against two real Mercury 1.9.23 processes, their audio joined by named pipes at the air's pace (2026-11-12, about five and a half minutes). Running it on the real modem found that a CQ frame decodes before its sender unkeys: the caller now waits 0.7 s after the other station's (RP-4 0.6.6). VARA built (2026-11-15), `adapters/vara` (`radiopost-vara`, `--fm` for VARA FM): Mercury's bridge speaking VARA's published commands, RP-4 1.0.1 §9.2. It passes A-01 to A-04 through two adapters on the Mercury stand-in in its VARA mode; it has never run against VARA, which the project does not run. Data2G built (2026-12-05): the VARA adapter's `--data2g`, from Data2G's `docs/arq.md` §9 and RP-4 1.10.0 §9.7 written from it (its `DATA2G ON`, `VERSION`, `BW1200`, callsigns with `/`, its reasons for an end, `SN` asked, `BUFFER` as delivery, `CQFRAME`, its own identification, a link's `abort` as `DISCONNECT`). The unchanged VARA adapter passed A-01 to A-04 on two Data2G 1.0.0-beta1 hosts joined by pipes; the Data2G dialect found two faults and passes them again: Data2G's ID frame after a session keyed over a call placed at once, and its `ABORT`, which sends nothing, left the far side's link to its timeout. |
| Dependencies | W40 for an unattended gateway; G11 to list Mercury channels. |
| Effort | Medium: one adapter, with each modem's differences. |
| Priority | **Medium.** The author asks for Mercury, and the two modems reach many users. |
| Recommendation | **Modify**: one adapter for both, built and tested against Mercury first. Mercury is open source and runs on Linux, so the adapter and the tester's A-01 to A-04 can run against a real modem in CI; VARA is proprietary and is never run by the project, so it follows from its published commands. Whether Mercury joins Phase 5's adapters, ahead of ARDOP, is the author's call. |
| Status | Implemented: Mercury built, run against the real modem and on the air (2026-11-27, a mobile to the KK4ODA-1 gateway on 7.101 MHz, the gateway answering on Aether and Mercury at once); VARA built from its published commands, tried against a stand-in only.; Data2G built and run against the real modem, not yet on the air |
| Author decision | VARA is a black box (CLAUDE.md): only its published command list is used. |
| Notes | Mercury's air interface is published (FreeDV and codec2 OFDM modes, documented in its repository), so an open monitor (W42) can read sessions over it, which it cannot over VARA. Mercury is GPL-3.0; the adapter talks to it over TCP, as the post office talks to Stalwart, so RadioPost's licences are unaffected. Writing the adapter found that Mercury does not identify the station: its CALL carries the caller's callsign, its ACCEPT only a CRC of the called station's, and a session's frames none (RP-4 §9.6). A gateway answering by Mercury never put its callsign on the air in a form anyone could read. The author's decision (2026-11-12): the adapter sends `CQFRAME` after each session, which carries a callsign any Mercury decodes; the station called first, the caller once it has heard it (RP-4 §9.6). Not covered: a session longer than ten minutes is not identified within it. |

### W21. An ARDOP adapter

Use RadioPost over ARDOP.

| | |
|---|---|
| Requested by | The plan: concept §7, design §5.4, Phase 5. Requesters: 0. |
| Component | Adapter. |
| Compatibility | **Fits today**: checked (2026-11-15) against ardopcf's *TCP Host Interface Commands* and its source (MIT), and RP-4 1.0.3 §9.3 rewritten from it, informative. |
| Existing coverage | Built (2026-11-15): `adapters/ardop` (`radiopost-ardop`), on the Mercury adapter's server made generic (`TncBridge`). It passes A-01 to A-04 through two adapters on a stand-in for two ARDOP TNCs on one channel, written from that document and source. Not yet run against a real ardopcf. |
| Dependencies | W40 for unattended use. |
| Effort | Medium. |
| Priority | **Low.** |
| Recommendation | Accept: the check is done. |
| Status | Implemented, tried against a stand-in. |
| Author decision | None yet. |

### W22. An AX.25 packet adapter

Serve local users on VHF and UHF packet through Direwolf or a TNC, as the county EOC does in the
concept (N2CALL-5).

| | |
|---|---|
| Requested by | The plan: concept §2 and §7, design §5.4, Phase 5. Requesters: 0. |
| Component | Adapter. |
| Compatibility | **Fits today** through AGWPE (RP-4 §9.4). Whether it can be shared depends on the TNC software (RP-4 §9.4). |
| Existing coverage | Built (2026-11-15): `adapters/packet` (`radiopost-packet`), RPMI on a TNC's AGWPE port (Dire Wolf's and others'), RP-4 1.0.2 §9.4 written from it. It passes A-01 to A-04 through two adapters on a stand-in for two TNCs on one channel, written from SV2AGW's *AGWPE TCP/IP API* and what Dire Wolf's `server.c` answers. One host at a time; no broadcasts yet. Not yet run against a real Dire Wolf. |
| Dependencies | W26 to run beside HF; W40 for unattended use. |
| Effort | Medium. |
| Priority | **Low.** |
| Recommendation | Accept. |
| Status | Implemented, tried against a stand-in. |
| Author decision | None yet. |

### W43. A public test service

Someone writing their own client, gateway or adapter tests it against RadioPost's tester over the
Internet, and on the air against a test gateway.

| | |
|---|---|
| Requested by | The plan: [the conformance tester](01-conformance.md), §7, not settled. Requesters: 0. |
| Component | Tools. |
| Compatibility | **Fits today**: the tester exists (`core/tester`); the vectors are published (RP-0 §8.6). |
| Existing coverage | **Implemented** (2026-11-15): `radiopost-test-service` ([its guide](../user/test-service.md)): a test post office with its own key, published nowhere in DNS, giving enrollment codes for any callsign with three messages waiting; RPTEST-1, a gateway of it, and RPTEST-2, a client's station, answering calls through the TCP adapter (RP-4 §9.5, TLS with a pinned certificate); a report of each session, its transmissions decoded and four checks (framing, `HELLO` first, nothing refused, a clean end). Shipped in the tools archive for the author to host. It does not yet call a gateway under test, nor check a post office; the on-air test gateway waits for real keys. |
| Dependencies | Real keys for an on-air test gateway: the published test keys never go on the air (the tester's §2.3). |
| Effort | Medium. |
| Priority | **Low**; rises with the first independent implementation, which every specification needs before it becomes Candidate (RP-0 §8.1). |
| Recommendation | Defer until an independent implementer appears. |
| Status | Implemented. |
| Author decision | **Accepted** (2026-11-15): hosted, over the Internet, before the first independent implementer. |

---

## 11. Operator safety and regulatory compliance

### W40. The gateway checks the band rules itself

With a modem that checks nothing (VARA, ARDOP, packet), an unattended gateway still keeps to the
automatic-control segments.

| | |
|---|---|
| Requested by | The plan: design §5.2 (*Rules check*), concept §7; RP-4 §8 requires it of the host or its operator. Requesters: 0. |
| Component | Gateway; the client too, for W16. |
| Compatibility | **Fits today** with the dial taken from the gateway's settings or registered channels (RP-5 §4.4), judged against its country's table (RP-7 §5.1), or read by the gateway itself from the rigctld or FLRig its modems key through (W26). Reading the dial from the modem is an **optional protocol addition** to RP-4: RPMI carries no frequency (§13, G3). |
| Existing coverage | **Implemented** (2026-11-15): with a modem that checks no band rules but says where its dial is (RP-4 §4.1), and an operator who has not said they check them, the gateway reads the dial at start and at each change, and answers only while the dial and the 3 kHz above it lie inside one of its country's automatic-control segments (RP-7 §5.1); outside, the panel says **Not answering here**. A modem with neither still needs the operator's word (`operator_checks_rules`). |
| Dependencies | W14's RP-4 addition to read the dial (§12, T1); W41 outside the US. |
| Effort | Medium. |
| Priority | **Medium**: needed before W20 to W22 run unattended. |
| Recommendation | Accept. |
| Status | Implemented. |
| Author decision | None yet. |

### W41. Rules tables for other countries

A gateway outside the US hands over third-party mail, and forwards unattended, by its own
country's rules.

| | |
|---|---|
| Requested by | The plan: design §10; RP-6 §5.1, RP-7 §5.1, §8. Requesters: 0. |
| Component | Gateway; the specifications. |
| Compatibility | **Optional protocol addition**: a country's table in RP-6 §5.1 or RP-7 §5.1 changes nothing for gateways elsewhere. Each is read from that country's rules, with the date. |
| Existing coverage | The United States only; elsewhere the operator enters prefixes and segments (RP-6 §5.1, RP-7 §5.1). |
| Dependencies | Someone reading each country's rules. |
| Effort | Medium for each country. |
| Priority | **Low** until a gateway outside the US joins. |
| Recommendation | Defer until then. |
| Status | Planned. |
| Author decision | None yet. |

### W42. A monitor that decodes sessions off the air

Anyone can record a RadioPost session and read every message in it with an open tool.

| | |
|---|---|
| Requested by | The plan: concept §11, *Monitoring*. Requesters: 0. |
| Component | Application layer: a tool. |
| Compatibility | **Fits today**: everything on the air is published (RP-0 §7; RP-2 §4; RP-3 §2, §4), and so is Aether's air interface. |
| Existing coverage | Planned; not built. |
| Dependencies | Aether giving a session's bytes from a recording. |
| Effort | Medium. |
| Priority | **Medium.** The concept's answer to the "obscured meaning" complaint, and a debugging tool for every implementer. |
| Recommendation | Accept. |
| Status | Planned. |
| Author decision | None yet. |
| Notes | Over VARA it cannot exist: VARA's air interface is not published. |

---

## 12. Threads that run through several wishes

Where wishes share a need, building it once serves them all. None of these is a wish of its own.

| # | Thread | Wishes | What to do once |
|---|---|---|---|
| T1 | The modem's dial | W14, W40, W16, W26 | One optional RP-4 addition to read and set the dial, with its rule for a shared modem (G3, G8). Where the modems key through rigctld or FLRig, a gateway can read the dial there itself, with no addition. |
| T8 | Modem names | W20, W26, W44 | One registry of modem names, and what a client does with one it does not know (G11): gateway lists, the filter by modem, a new adapter. |
| T2 | Credentials that never lapse unattended | W8 | One renewal rule for clients and gateways, by any open path. |
| T3 | The post office's air forms | W18, W19 | One rule for which compressions a post office uses (G2), settled before the dictionary: RP-5 0.18.0 §5.3. |
| T4 | Broadcasts | W33, W34, W52 | One broadcast format: a CBOR map whose key 0 is its kind (RP-0 §9.5), alerts first (RP-8). Position reports and bulletins take the next kinds if one of them shows a need mail cannot meet. |
| T5 | Unattended operation | W15, W16, W27, W28, W30 | The rules check (W40) for every modem but Aether, and an honest note of what the rules allow (§1). |
| T6 | One mailbox | W36 | Absorbs W12, and most of W37 once mail sent from a mail program fills the accept list. |
| T7 | The rate the modem reports | W3, W44 | One estimate of time on the air (RP-4 §5, `quality`), used both to show how long the outbox will take and to choose what to fetch. |
| T9 | A station's callsigns | W7, W44, W45, W46 | One rule for comparing callsigns, base callsigns for clients (G10, G12), and one place the client keeps which callsigns it answers to and which it calls as. |

---

## 13. Gaps in the specifications and the design

Each is noted under its wish and kept here for a separate discussion. Nothing is changed in this
document.

| # | Where | What is missing | What it costs | A possible approach | Wish |
|---|---|---|---|---|---|
| G1 | RP-2 §6 | A client SHOULD let the user ask for a trimmed message's full text; nothing carries the request (RP-3 §5.6, RP-5 §5.3). | A SHOULD no client can meet; implementers may invent private ways. | Say instead: show the message `reply_to` names when the client holds it. **Settled** (2026-11-15, D41): RP-2 1.0.0 §6. | W4 |
| G2 | RP-5 §5.3 | Which compression the post office's air form may use. It never sees the caller's `caps` (RP-2 §4 has the sender choose one both ends take). | A post office using code 2 would serve mail some clients cannot read; ours served everything uncompressed. | Code 0 or 1 only, 1 when smaller. **Settled** (2026-11-13): RP-5 0.18.0 §5.3, built with W18. | W18, W19 |
| G3 | RP-4 | Any frequency. RP-4 §8 has the host check the band rules when the modem does not, with no way to learn the dial. | Gateways on other modems trust a configured dial; the client cannot tune. | An optional dial capability (T1). **Settled** (2026-11-15): RP-4 0.8.0 §4.1, `caps.dial`, `dial` and `tune`. | W14, W40 |
| G4 | RP-4 §2 | A transport off the machine: loopback or a Unix socket only, and no authentication. | No common way for a phone to drive a modem in another box. | Leave it until a phone needs it. **Settled** (2026-11-15, D41): RP-4 1.0.0 §2 says an adapter never listens beyond its machine; a transport between machines would be a later MINOR addition. | W23 |
| G5 | Concept §6.2 | *Delivered to the recipient's provider* is promised; nothing reports it (RP-5, RP-6). | Users are promised what no program can show. | Drop it from the concept, or an optional client endpoint in RP-5 §6. **Settled** (2026-11-14): dropped from the concept. | W6 |
| G6 | Design §5.1 | Says the client keeps mail as `.eml`; the client keeps the canonical encoding. | Design and program disagree. | Export `.eml`, and say so in the design. **Settled** (2026-11-15): the design says what the client keeps. | W5 |
| G7 | RP-2 §4 | Dictionary 1 "becomes a requirement" once adopted. | A change others cannot ignore, where a negotiated option would not be one. | Decide with the corpus's numbers, with G2. **Settled** (2026-11-15, D41): RP-2 1.0.0 §4, an option both ends say they support, never a requirement. | W19 |
| G8 | RP-4 §1.1 | What belongs to the whole station on a shared modem, such as the dial, or a whole Aether profile (RP-4 §9.1 leaves the bandwidth open in the same way). | One host can move every other host's station, even to another radio. | Refuse a station-wide change while another host's link or call is up. **Settled for the dial** (2026-11-15): RP-4 0.8.0 §1.1 and §4.1 refuse a `tune` while any host's link or call is up, and tell every host the new dial; a whole profile stays open (W44). | W14, W44 |
| G9 | RP-3 §8 | Whether a second session may follow on the same link. | A client with several accounts pays a call for each. | Leave it, or allow it when both sides say so. **Settled** (2026-11-15, D41): RP-3 1.0.0 §8, one session a link; a later MINOR may allow more. | W7 |
| G10 | RP-1 §6.3 | Step 2 requires the statement's `operator` to equal the credential's, yet `operator` is the callsign "as on the air" (RP-1 §6.1, RP-3 §5.1), and RP-6 §5.1 and D31 read where a station is from a prefix or suffix on it (`VE3/KK4ODA`). | A user abroad who signs with the host country's prefix is refused unless enrolled again for it; one who keeps the plain callsign is taken for a station at home, and the third-party check judges the wrong country. | Compare the base callsign, and let the statement carry the prefix and suffix: a change every verifier must make, cheapest while the specifications are Drafts. **Settled** (2026-11-15, D40): RP-0 0.8.0 §6.1 defines the base, RP-1 0.7.0 §6.3 step 2 compares it. | W44 |
| G11 | RP-5 §4.4 | Its `modem` values (`aether`, `vara-hf`, `vara-fm`, `ardop`, `ax25`, `tcp`) are a list with no registry, no way to add one, and no rule for a value a client does not know. | A gateway offering Mercury has no agreed name for it, and clients may treat an unknown name differently. | A registry of modem names in RP-0 §9, `mercury` its first new entry, and a client ignoring a channel whose modem it does not know. Drafted: RP-0 0.7.0 §9.4 and RP-5 0.17.0 §4.4, with `aether-fm` beside `mercury` (D39). **Settled** (2026-11-13, D39). | W20, W26, W44 |
| G12 | RP-1 §6.3 | Step 3 compares the callsign a client was called at with its credential's exactly, so a client cannot answer under an SSID of its own callsign (RP-0 §6.1). | An operator's several stations must all answer at the bare callsign, and listeners cannot tell them apart. | For a client answering (RP-3 §10), compare base callsigns, as G10 proposes for step 2; gateways stay exact. **Settled** (2026-11-15, D40): RP-1 0.7.0 §6.3 step 3, a client by base, a gateway exactly. | W45 |
| G13 | RP-5 §4.4 | A client's gateway list is one post office's registrations; nothing says how to read the others'. | A user never sees the gateways registered with other post offices, though any gateway serves them. | Read from every post office the home lists, the home's record winning: RP-5 0.16.0 §4.4, D36. **Built** (2026-11-12). **Settled** (D36). | W17 |
| G14 | RP-5 §5.8, RP-7 §4.1 | Copies at a gateway registered with another post office: where its record is found, how the gateway learns to poll there, and whose credential may collect them. A route through such a gateway has the same gaps. | Users' usual gateways must be registered with their own post office; the program skips the others without a word. | The record from the known post offices' lists, `placing` in the poll's answer, items only to the listing post office's credential: RP-5 0.16.0 and RP-7 0.9.0, D37. **Post office's side built** (2026-11-12); **the gateway's polling built with W27** (2026-11-13). **Settled** (D37). | W27, W30 |
| G15 | RP-1 §7.3 | Which post offices a post office knows: §7.3 covers gateways only, and the door, RP-5 §2 and RP-6 §4 rest on it. | Each operator types the others' keys, which are never refreshed: a rotated key, or a revocation, is missed, and a new post office is found by nobody. | Known by the operators' choice, found as mail crosses, followed in DNS: RP-1 0.6.0 §7.5, D38. **Built** (2026-11-12). **Settled** (D38). | W49 |
| G16 | RP-6 §5.1 | Every message made from an email is third-party mail unless it came with RP-6 §4's part, so mail a licensed account sends from its own mail program, signed in to its post office, would be flagged though its sender is shown licensed. Email-only members' mail rightly is. | Mail between a post office's own licensed users, once W36 carries it to the radio, is held back from stations abroad without an arrangement. | Count an account with a credential, signed in to submit, as shown licensed; until settled, flag it (the safe reading). | W36 |
| G17 | RP-6 §3.1 | `In-Reply-To` and `References` are restored only when `reply_to` names a message whose `Message-ID` the post office keeps from an email that arrived (§2.4 step 8). A reply to a RadioPost message the post office itself sent out as email (a user's message copied to an email address, then answered by radio with *Reply all*) gets none, though §3.1's own rule gives that message's `Message-ID`, and the post office keeps it (`sent_ids`). | The email recipient's thread breaks on such a reply; found while building W1. | Restore the headers from the messages it sent as well: `<` the content ID in base32 `@` the sender's domain `>`, when this post office sent it. **Settled** (2026-11-15, D41): RP-6 1.0.0 §3.1, with the post office and the vectors (`facundo-followup`). | W1 |
| G18 | RP-6 §2 | What becomes of mail a user sends from a mail program, signed in, to another user of the same post office: whether the door judges it, whether it becomes a radio message and is third-party, and whether mail sent by radio to a user here reaches the mail server. | Such mail never reached the radio, and mail sent by radio never reached the mail program. | RP-6 0.7.0 §2.6, with RP-5 0.19.0 §6.5. **Settled and built** (2026-11-13). | W36 |
| G19 | RP-5 §6.3 | `radio_skips_read` said mail read in a mail program is not offered by radio, not whether it is picked up (its copies dropped) or only hidden. | A post office hiding it leaves gateways offering copies of mail already read while offline. | Taken as picked up, learned without delaying a session: RP-5 0.19.0 §6.3. **Settled and built** (2026-11-13). | W36 |
| G20 | RP-1 §7.3 | Which keys a gateway trusts, offline, for a post office its operator names by URL because its DNS records are not published (the gateway's settings, design §5.2): §7.3 trusts only post offices found in DNS and one hop of their lists. | Such a gateway could check no caller offline. | For the gateway's own post office, the key that signed the gateway's own credential (fetched over HTTPS at registration), and those an info document signed by it adds, as §7.2 does from DNS; built that way (2026-11-13), not yet in RP-1. **Settled** (2026-11-15, D41): RP-1 1.0.0 §7.3. | W28 |
| G21 | RP-5 §4.4 | Nothing says a gateway listens on the channels it lists. Ours registers what its operator enters and listens on one dial. | A client that calls a listed channel the gateway is not on is never answered, and cannot tell why. | A gateway SHOULD list only channels it listens on: the dials it scans, and otherwise the dial each modem's radio sits on (drafted in [the scanning proposal](03-scanning.md), §3.2). **Settled** (2026-11-17): RP-5 1.1.0 §4.4. | W50 |
| G22 | RP-4 §6 | Who hears a broadcast was not said: every host, or only those with callsigns, or only the program whose callsign it names. | A program listening for alerts between calls, with no callsign claimed, might hear none. | Every host that has said `hello`, callsigns or none; sending needs callsigns. **Settled** (2026-11-18): RP-4 1.3.0 §6, as the reference and the Aether adapter already did. | W52 |
| G23 | RP-5 §6.4 | `DELETE /gateways/{callsign}` was named and nothing more said: who may, what happens to the gateway's credential and to the copies placed there, and what a post office answers. Neither implementation offered it, and the operators had no endpoint either. | A gateway registered by mistake stays listed, keeps a valid credential, and has users' copies placed at it; its operator cannot take it back. | Its operator withdraws it (the token's `operator` is the record's), and so may the post office's operators; its credentials are revoked and its items dropped; one post office at a time; a gateway that meets a `404` reads the list before it forgets. **Settled** (2026-11-18): RP-5 1.2.0 §6.4, §7.7. | W54 |
| G24 | RP-6 §2.6 | Mail a user submits from a mail program is not judged at the door, yet each recipient here gets its RadioPost message, so §2.1's refusals of encryption and executables never applied to it, and §5.2's "nothing encrypted reaches the air" held only for mail from the Internet. | A user signed in to the mail server could put encrypted mail, or a program, on the air (§97.113(a)(4)). | Refuse it at `DATA` with the door's `554 5.7.1` when any recipient is an account here, for every recipient; a submission with no recipient here stays the mail server's. **Settled and built** (2026-11-26): RP-6 1.4.0 §2.6, §5.2. | W36 |
| G25 | RP-5 §6.4 | `PUT /gateways/{callsign}` was named and nothing more said, and neither the post office nor the reference offered it, so a gateway whose scan changed registered again with `POST`, and each registration issued a credential. | Credentials pile up for one key, each valid 90 days: sixteen for KK4ODA-1 at radiopost.org in two weeks, which the desk listed as sixteen lines, read as so many accounts. | For the record's operator, as `DELETE` is; checked in order (`404`, `400`, `403`), replaced whole, `204`, no credential issued; a gateway that meets a `404` reads the list and registers again only while it lists the gateway. The desk shows one line a device key. **Settled and built** (2026-12-02): RP-5 1.10.0 §6.4. | W50, W54 |

---

## 14. Consolidated, deferred and rejected

Kept so that a wish refused once is not argued again from the start, and an idea not built now is
not lost. A wish is reconsidered on new evidence, not on being asked again by the same person.

| Idea | Requested by | Why | The alternative | Decided | Reconsider if |
|---|---|---|---|---|---|
| W9. Usual gateways set in the panel | The plan | Consolidated into W27: the setting does nothing until copies are placed ahead. | Built as part of W27 (2026-11-13). | 2026-11-11, the editor's proposal | — |
| W12. Email-only members | The plan | Consolidated into W36: what they need is its mail path. | Built as part of W36. | 2026-11-11, the editor's proposal | — |
| W25. The gateway renews its own credential | The plan | Consolidated into W8: one renewal rule for every credential. | Built as part of W8. | 2026-11-11, the editor's proposal | — |
| W39. A domain served by several post offices | The plan: concept §12, a later option | Not a goal for now (concept §1). A breaking protocol change: RP-1 §7.1 allows one API record per domain, and serials (RP-3 §6.2) are one post office's numbering. | Backups and a quick rebuild (W38); a user who owns their domain can move it. | The concept, 2026-11-09; dropped for good by the author, 2026-12-25 | — |
| Two radios at once in one install (from W44) | The author | Needs Aether to run a modem per radio under one app, which is Aether's work; RadioPost would then hold a connection to each (RP-4 §2) and listen on both. For a gateway, W26. | Switch between radios (W44). | **The author**, 2026-11-11: switching only for now | Operators need HF and VHF, or two bands, live at the same time on one computer. |
| Several accounts in one session (from W7) | The editor | A breaking change to RP-1 and RP-3 to save one call. | A call per account (W7). | 2026-11-11, recommended against; not decided | Emergency operators show the extra call matters. |
| RadioPost's network speaks B2F, or works with Winlink's programs | The concept | A protocol of RadioPost's own. A RadioPost program may also be a Winlink client with a separate Winlink account and mailbox (design D58; the Android app first). | — | **The author**, 2026-11-09, narrowed 2026-12-22 ([CLAUDE.md](../../CLAUDE.md)) | Only by the author. |
| Encrypted or private mail on the air | The concept | Conflict: the rules forbid messages encoded to obscure their meaning (§97.113(a)(4)); RadioPost signs and never encrypts (RP-0 §5, §7). | Signatures for who sent what; encrypted email is refused at the door (RP-6 §2.1). | The concept and RP-0, 2026-11-09 | The rules change. |
| Email for people who are not amateurs | The concept, §1 | RadioPost is not a public email provider. | Email-only members of a group (W36). | The concept, 2026-11-09 | — |
| A list of post offices kept by the project | D9, D32 | A gatekeeper, against the design's having no centre. | DNS, and each operator's own blocks (RP-1 §7.3). | **The author**, 2026-11-09 (D32) | Only by the author. |
| Gateways that announce what they reach | D23 | An announcement must be trusted; a false one draws an area's mail away. | Configured partners and published routes (RP-7 §6). | The design, 2026-11-09 | Configured partners prove unworkable in a real outage. |
| The gateway sending email itself | D16 | It cannot sign for the user's domain; the mail is filtered or refused. | Mail leaves from the sender's post office. | The design, 2026-11-09 | — |
| Taking mail and bouncing it later | D15 | Bounces go to forged senders. | Refusal at the SMTP door. | The design, 2026-11-09 | — |
| A dictionary trained on real mail | D17 | A dictionary is published and keeps its training text verbatim. | A corpus RadioPost writes and publishes (W19). | **The author**, 2026-11-09 (D17) | Only by the author. |
| A password sent over the air | The concept, §3.3 | Nothing secret goes over the air. | Signatures prove who is calling. | The concept, 2026-11-09 | — |

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-10 | First draft: how a wish is recorded; seeded with what the concept and the design promise and have not built, and two things found in the programs (W1 to W43); the gaps found on the way (G1 to G7); what the design has already set aside. |
| 0.2.0 | 2026-11-11 | Rebuilt to the author's brief: verdicts as the brief names them, with *needs specification review*; priorities Critical, High, Medium, Low; a recommendation, a status and the author's decision for each wish; principles (§2) and shared threads (§12). W9 folded into W27, W12 into W36, W25 into W8; W39 deferred. W31 proposed for Phase 3, W32 for the application layer, W36 to fill the accept list from mail-program mail; W21 needs specification review. Gaps G8, G9; what each gap costs. Statements about the rules say whose reading they are. |
| 0.2.1 | 2026-11-11 | The author's first wish: W44, one install for several radios, recommended as RadioPost following Aether's profiles rather than keeping its own. Thread T7, the modem's rate; gap G10, a portable callsign against the credential's; G8 covers a profile switch. §5 renamed *Setup, accounts and configuration*. |
| 0.2.2 | 2026-11-11 | W44: the author decided on switching between radios only; two radios at once deferred (§14). |
| 0.2.3 | 2026-11-11 | The author's wish for Aether HF and Mercury on one gateway, merged: W26 becomes *one gateway, several modems* (on separate radios or sharing one), W20 *an adapter for VARA-style modems*, Mercury included, built against Mercury first; both Medium. W40 may read the dial from rigctld or FLRig; thread T8, modem names; gap G11. W38: radiopost.org's mail is live, still with no backups. W36 cites the post office guide's §11. |
| 0.2.4 | 2026-11-11 | W8 implemented: credentials renew themselves in their last month, the client's by Internet or radio and the gateway's own. |
| 0.2.5 | 2026-11-11 | The author's wishes: W45, station to station under an SSID (gap G12, with G10), and W46, several callsigns in one client, chosen from a list (one design with W7); thread T9. |
| 0.2.6 | 2026-11-12 | The author's wishes, built: W47, deleting messages and a trash; W48, what a session has carried and what is left. W2 in progress: the address list is built, groups and import are not. |
| 0.3.0 | 2026-11-12 | The author's wish, built: W49, the post office run from the client (applications, evidence, accounts, checks, jobs, backups) and set up by `radiopost-po install` (RP-5 0.14.0, D35). W38's backups built. W10: the sysop's check posts its code. |
| 0.3.1 | 2026-11-12 | W20 in progress: the Mercury adapter is built and RP-4 §9.6 written from it; it found that Mercury does not identify the station. |
| 0.3.2 | 2026-11-12 | W20: the author's decision, built: the Mercury adapter identifies the station with `CQFRAME` after each session. |
| 0.3.3 | 2026-11-12 | W20: the Mercury adapter passes A-01 to A-04 against two real Mercury 1.9.23 processes. |
| 0.3.4 | 2026-11-12 | Gaps G13 to G15, found when asked how post offices work together: gateway lists, copies placed ahead and routes across post offices, and which post offices a post office knows; noted under W17, W27, W30 and W49, with the drafts that would close them (D36 to D38). |
| 0.3.5 | 2026-11-12 | The author decided D36 to D38; G15 built: the post office knows others by its operators' choice, follows them in DNS, and shows those it met on the desk (W49). |
| 0.3.6 | 2026-11-12 | G13 built: the client's gateway list holds the gateways of every post office its own knows, each with the post office that lists it (W17). |
| 0.3.7 | 2026-11-12 | G14, the post office's side built: copies placed at usual gateways registered with other post offices, served only to their own credentials; the gateway's side comes with W27. |
| 0.3.8 | 2026-11-13 | G11 drafted (D39): RP-0 §9.4's registry of modem names, `mercury` and `aether-fm` added, a channel with an unknown name ignored, and what an FM channel states. |
| 0.3.9 | 2026-11-13 | The author decided W46 and W7, built: several callsigns on separate accounts, each a home of its own, chosen from a list at the top of the window, one device key and one address list; answering any of them waits. |
| 0.3.10 | 2026-11-13 | W1 implemented: reply, reply to all and forward, in the panel and the program; a reply keeps the email thread at the other end. |
| 0.3.11 | 2026-11-13 | W18 implemented: the post office's air forms are DEFLATE when that is smaller; G2 settled by RP-5 0.18.0 §5.3. |
| 0.3.12 | 2026-11-13 | The author's decisions: W36 built next, its mail-losing part first; W27, W28 and W29 in one release after it. Gap G16: third-party mail and a licensed account's own mail program (RP-6 §5.1). |
| 0.3.13 | 2026-11-13 | W38: the mail server's mailboxes backed up each night by the jobs runner with Stalwart stopped, carried by a downloaded backup and put back by `restore`; Health shows them and when a backup last left the server. Gap G17, found with W1: a reply to mail the post office sent as email keeps no thread. |
| 0.3.14 | 2026-11-13 | W36's first part built: mail users submit from their mail programs reaches the radio and fills their accept lists; mail sent by radio to users here reaches their mail programs, and an email-only member (W12) gets it by email alone; `radio_skips_read` takes mail read in a mail program as picked up. Gaps G18 and G19, settled by RP-6 0.7.0 and RP-5 0.19.0. |
| 0.3.15 | 2026-11-13 | W27, W28 and W29 implemented, to go out together: the gateway holds copies placed ahead and polls for them, answers sessions from its store when cut off and reports them, and the client follows what a cut-off gateway queued (RP-7 §3.6); W9 built with W27, W6's queued state with W29. The conformance tester's Phase 3 tests C-09, G-03, G-05 and the parts of P-05 and P-06 that need neither local delivery nor forwarding. Gap G20: the keys a gateway trusts for a post office named by URL with no DNS. |
| 0.3.16 | 2026-11-14 | W36's first part and W27, W28 and W29 released in 0.1.0-beta.14. |
| 0.3.17 | 2026-11-14 | The author's decisions on the next stages (design §9): W24, W38 and W36's second part first, then W31, then W30 in three stages with its first trial on one shared channel. W6 implemented with *delivered* dropped (G5 settled). W10 built when a test certificate is supplied, RSA-1024 and SHA-1 accepted. |
| 0.3.18 | 2026-11-14 | W38: backups go off the server by themselves, to the operator's computers while the app is open, sealed to a key each computer holds; Health counts a fetch. |
| 0.3.19 | 2026-11-14 | W24 implemented: a gateway's operator refuses a caller by address or callsign, from the panel or the command line, while it answers. |
| 0.3.20 | 2026-11-15 | W36's second part implemented: mail sent by radio in the Sent folder, and pickups by radio marked read (RP-6 0.8.0 §2.6). |
| 0.3.21 | 2026-11-15 | W31 implemented: local delivery at a cut-off gateway (RP-7 §4.4), with C-10, G-06 and P-05's local pickups. |
| 0.3.22 | 2026-11-15 | W30's stage 3 built: the forwarding session between gateways, with P-05's paths. |
| 0.3.23 | 2026-11-15 | W30's stage 4 built: mail for a cut-off area goes by its route, with P-06's forward items. |
| 0.3.24 | 2026-11-15 | W30's stage 5 built: windows, the published routes and the choice of partner, with F-01 to F-06; implemented, the trial on the air next. |
| 0.3.25 | 2026-11-15 | W30: the trial on the air deferred by the author until later. |
| 0.3.26 | 2026-11-15 | W2 implemented: groups of addresses, and contact files imported. |
| 0.3.27 | 2026-11-15 | W46 implemented: *Listen* answers calls to any of the client's callsigns. |
| 0.3.28 | 2026-11-15 | W38 implemented: the backup mail server, refusing as the door does, its verdicts sealed for the post office's door. |
| 0.3.29 | 2026-11-15 | W14 and W40 implemented: the dial in RP-4 0.8.0, a call tuned to the gateway's channel and back, a gateway tuned to its partner's window, and a gateway that judges its dial itself. G3 settled, G8 settled for the dial. |
| 0.3.30 | 2026-11-15 | G10 and G12 settled by the author (D40): callsigns compared by their base; W45 partly implemented. |
| 0.3.31 | 2026-11-15 | Every gap settled before RP-0 to RP-6 became Stable at 1.0.0 (D41): G1, G4, G6, G7, G9, G17, G20 by the specifications, G11, G13 to G15 as built. |
| 0.3.32 | 2026-11-15 | W43 implemented: the public test service, hosted over the Internet. |
| 0.3.33 | 2026-11-15 | W20 implemented: the VARA adapter, from VARA's published commands (RP-4 1.0.1 §9.2), tried against a stand-in. |
| 0.3.34 | 2026-11-15 | W26 implemented: one gateway answering on several modems, one session at a time; the registration's channels name their modems. |
| 0.3.35 | 2026-11-15 | W22 implemented: the packet adapter on a TNC's AGWPE port (RP-4 1.0.2 §9.4), tried against a stand-in. |
| 0.3.36 | 2026-11-15 | W21: RP-4 §9.3 checked against ardopcf's host interface (1.0.3), and the ARDOP adapter built, tried against a stand-in. |
| 0.3.37 | 2026-11-15 | W32 implemented: forms as their values alone (RP-2 1.1.0 §8, RP-6 1.1.0), ICS-213 published, measured against text and a form file. |
| 0.3.38 | 2026-11-17 | The author's wish: W50, a gateway that scans its channels, proposed in [the scanning proposal](03-scanning.md) with drafts for RP-4 and RP-5. Gap G21: a gateway's record can list channels it never listens on. |
| 0.3.39 | 2026-11-17 | W50 accepted by the author and in progress. |
| 0.3.40 | 2026-11-17 | W50 built; G21 settled by RP-5 1.1.0's SHOULD. |
| 0.3.41 | 2026-11-17 | W14: a channel is tuned as it is picked, with a tuner tone (RP-4 1.2.0 §4.3), and a station call carries a dial and a bandwidth. |
| 0.3.42 | 2026-11-18 | The author's wishes W51 (sounds, and mail by its sender's level) and W52 (alerts between stations that share a keyword), both implemented; RP-8 drafted for W52; T4 is its broadcast format; gap G22 settled by RP-4 1.3.0. |
| 0.3.43 | 2026-11-18 | W49's coverage: every account gets its mailbox, not only an approved one (a code-made account's email from outside had been refused). |
| 0.3.44 | 2026-11-18 | W15 built, at the author's ask after the 40 m sessions of 2026-11-18: **Listen for P2P** stays on until pressed again. |
| 0.3.45 | 2026-11-18 | W53, at the author's ask after the 40 m sessions: **Print** (a PDF by the system's print dialog, an ICS-213 as FEMA's ICS 213) and **Save** for a message's files, built. |
| 0.3.46 | 2026-11-18 | W54 implemented, at a tester's report through the author: a gateway unregistered from RadioPost Gateway or the post office's desk, and the account it registers with chosen; gap G23 settled by RP-5 1.2.0. |
| 0.3.47 | 2026-11-18 | W49's coverage: **New password** for a user who lost their mailbox's password, at a user's ask through the author. |
| 0.3.48 | 2026-11-20 | The author accepted [choosing a gateway](04-gateway-selection.md): W17 rewritten to point to it; W55 (places and GPS), W56 (terrain at VHF and UHF), W57 (learning from every call) and W58 (ranking by when the mail is done) added; W55 and W57 in progress. |
| 0.3.49 | 2026-11-21 | W55: places and the GPS built; station profiles to come. |
| 0.3.50 | 2026-11-24 | W32: [forms for most jobs](06-forms.md) accepted with the author's three answers, step 1 built (RP-2 1.4.0); W33 becomes a template. |
| 0.3.51 | 2026-11-24 | W14: a gateway call carries its channel's bandwidth (D50). |
| 0.3.52 | 2026-11-24 | W32: [forms for most jobs](06-forms.md) step 2 built, 18 forms published; W33's Position Report template published. |
| 0.3.53 | 2026-11-24 | W32: [forms for most jobs](06-forms.md) step 3 built: **Reports** on a map, CSV and GeoJSON, and map links in email (RP-6 1.3.0). |
| 0.3.54 | 2026-11-24 | W32: [forms for most jobs](06-forms.md) step 4 built: templates by fingerprint (RP-5 1.8.0, RP-2 1.5.0), a group's own forms imported, exported, fetched and handed in. |
| 0.3.55 | 2026-11-24 | W33: implemented, [forms for most jobs](06-forms.md) step 5: reports by broadcast to a circle (RP-8 0.3.0), with the author's four decisions. |
| 0.3.56 | 2026-11-26 | Gap G24, settled and built: mail a user submits from a mail program to an account here is refused when encrypted or carrying an executable (RP-6 1.4.0 §2.6); W36's coverage says so. |
| 0.3.57 | 2026-11-27 | W20: Mercury on the air, through a gateway answering on Aether and Mercury at once (W26). |
| 0.3.58 | 2026-11-27 | W59, proposed: [finding, beaconing and calling P2P stations](07-p2p-stations.md). |
| 0.3.59 | 2026-11-28 | W59 accepted (D51), with the station's position in the beacon. |
| 0.3.60 | 2026-11-28 | W59: Phase 1 built, the stations heard in **Call** (RP-4 1.7.0). |
| 0.3.61 | 2026-11-28 | W59: Phases 2 and 3 built, Aether's beacons for programs (0.2.0-beta.183) and **Send a beacon now** (RP-4 1.8.0). |
| 0.3.62 | 2026-11-28 | W59: Phase 4 built, repeating beacons. |
| 0.3.63 | 2026-11-28 | W59 built: Phase 5, positions, details, favourites, the map, gateways heard. |
| 0.3.64 | 2026-11-29 | Statuses brought up to what is built: W33 (position reports, by mail and by broadcast) and W59 implemented in the summary as in their entries; W55 implemented, station profiles built; W56 and W57 implemented with [choosing a gateway](04-gateway-selection.md)'s Phases 2 and 4, W57's check on recorded calls owed; W17 partly implemented, its predictions shown and the order left to W58. |
| 0.3.65 | 2026-11-30 | W33: the author's decision that a report to one station is answered with `heard` (RP-8 0.5.0). |
| 0.3.66 | 2026-11-30 | W60, lists: instructions to a group, and who has them, accepted and implemented ([lists, for instructions to a group](08-lists.md), D54). W2's note and W34's coverage point to it. |
| 0.3.67 | 2026-11-30 | W60: email to a list built too (D55, RP-6 1.5.0 §2.7). |
| 0.3.68 | 2026-12-02 | G25: a gateway's record updated with `PUT`, no longer registered again at each change of its scan (RP-5 1.10.0 §6.4); the desk shows one line a device key. |
| 0.3.69 | 2026-12-05 | W20: Data2G built (RP-4 1.10.0 §9.7, the modem name `data2g` in RP-0 1.7.0 §9.4); W26: Data2G as a gateway's third modem. |
| 0.3.70 | 2026-12-07 | W15's coverage, at the author's ask: the client asks when it starts whether to listen for P2P. |
| 0.3.71 | 2026-12-22 | The set-aside row on Winlink narrowed by D58: a RadioPost program may also be a Winlink client. |
| 0.3.72 | 2026-12-25 | The author's decisions in the sweep of what was not built: W3, W4, W5, W11 and W45 to build; W10, W16, W19, W34 and W37 not built; W13 and W58 later; W35 left to others; W44 waits for Aether's window per radio; W39 dropped for good. |
| 0.3.73 | 2026-12-25 | W45 implemented: the client claims the SSIDs it is given at the modem. |
| 0.3.74 | 2026-12-25 | W3 implemented: photos made 640 px JPEGs, and the air time shown in the composer and the outbox. |
| 0.3.75 | 2026-12-25 | W4 implemented as modified: the reader shows the message a trimmed reply answers, from the client's store. |
| 0.3.76 | 2026-12-25 | W5 implemented as modified: mail exported and imported as `.eml`, the canonical store kept. |
| 0.3.77 | 2026-12-25 | W11 implemented: the operator names a role mailbox's trustees, who make its volunteers' codes and revoke their credentials. |
