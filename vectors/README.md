# RadioPost test vectors

Exact inputs and outputs for the RadioPost protocols. An implementation that produces these bytes
and gives these verdicts agrees with every other one that does. Check against them before going on
the air.

The vectors are **made, not typed**. `tools/vectors/make.py` builds every file from a small
reference written to read like the specifications (`tools/vectors/rpref/`: deterministic CBOR,
Ed25519 after RFC 8032 §6, and RadioPost's objects). It uses only the Python standard library.
Before it writes anything, the reference checks its Ed25519 against RFC 8032 §7.1 and its CBOR
against RFC 8949's own examples.

**The keys are test keys.** Their private halves are published in `keys.json`. Never use them for
anything but checking an implementation.

## The files

| File | Spec | What it holds |
|---|---|---|
| `keys.json` | RP-0 §5, RP-1 | The fifteen test keys: four post office keys (radiopost.org's current, previous and new ones, hampost.org's) and eleven device keys (Facundo's laptop and tablet, Ana's laptop, a shelter's laptop under two operators, three gateways, three applicants' laptops). Each has its seed, public key and key ID, and a post office key its validity. |
| `cbor.json` | RP-0 §4.1 | Values and their deterministic encodings; encodings a decoder must refuse (a long form, an indefinite length, keys out of order or repeated, a float, a tag, bytes after the item). |
| `messages.json` | RP-2 | Nineteen messages, from a two-line reply to a 6 kB photo and an ICS-213 form (`shelter3-213`). Each has its fields, canonical encoding, content ID (bytes and text) and air forms. Also air forms that must be refused, each with its RP-0 §9.3 name (out of order, an unknown compression, a DEFLATE stream with bytes after it or cut short, a key missing or of the wrong type, `too-large` past 16 MiB), air forms that must be taken as they are (no recipient, text not in NFC, a `priority` of 3, an unknown key), and six texts that are not content IDs (RP-0 §6.3). |
| `forms.json` | RP-2 §8 | The ICS-213 template's CBOR encoding and fingerprint (from `forms/ics-213.json`), the text `shelter3-213` shows as with its template and without it, and ten sets of values checked against the template: two that fill it, and one for each way values do not. |
| `alerts.json` | RP-8, RP-0 §5 | Two circles' keywords with their keys, IDs and checks; five keywords as typed, normalised, kept or refused; Facundo's alert to Ana, her station's `heard`, her `seen` and reply, his alert to the whole circle, his Position Report to Shelter 3's circle, his Storm Report to its net control and net control's `heard` to it, byte for byte; and fifty-one broadcasts heard, each with what the station makes of it (an alert, a report or an answer for it, a report for the circle, for another station, heard again, out of time, an unknown circle, a tag that does not check, malformed, or not an alert at all) and what it sends at once by itself: `heard` to an alert, or to a report for it alone, and nothing to a report for the whole circle. |
| `credentials.json` | RP-0 §5, RP-1 §4, §5 | Eleven credentials, each an untagged COSE_Sign1, with every step of their making (the protected header, COSE's `Sig_structure`, the signature), and twenty verifications: valid, expired, revoked by serial or by key, signed by an unknown or retired key or by a key before its validity, issued too far ahead, missing a right, malformed, and properly signed under another algorithm, with an unprotected header, or with a header naming another key, and one signed by a key known only from DNS, with no validity period. Each gives the RP-0 §9.3 error a verifier must return. |
| `statements.json` | RP-0 §6.1, RP-1 §6 | Session statements in time form and challenge form, a statement by the station called (§6.5), one signed on the air as `VE3/KK4ODA/P-7` and one calling a station at an SSID, and nineteen verifications (wrong address, operator or gateway; bad signature; clock outside the window; a nonce seen before; a wrong challenge; a called station's statement checked by the caller's nonce, whatever its clock; callsigns compared by their base, a gateway's own exactly), each by a gateway or a client. Nine callsigns and their bases. |
| `pdus.json` | RP-3 §4, §5.2 | One of each PDU type, with each kind of `WELCOME`, encoded and framed, frames that must be refused, and subjects cut to a waiting entry's 40 bytes between Unicode scalar values. |
| `session-01.json` | RP-3 | The example session of RP-3 §12 byte for byte: five transmissions, both stations' byte streams, and what the gateway reports to the post office afterwards. |
| `session-02.json` | RP-3 §7 | Three sessions, byte for byte, with the links breaking: an upload broken and resumed through the same gateway, then a download broken and resumed through another gateway the next morning. |
| `session-03.json` | RP-3 §10 | Station to station, byte for byte: Facundo calls Ana's client directly; it takes the message for Ana, refuses the one for someone else, proves itself and hands over Ana's message. |
| `rpmi-lines.json` | RP-4 §2, §4 | Lines an adapter reads (a string `id`, an unknown member of any type) and lines it answers with an error: not JSON, no `op`, a bad `id`, `data` that is not standard base64 with padding, an unknown `op`, each request without a member it needs and with each member of the wrong type, lines that are JSON but not I-JSON, integers out of range or written with a fraction or an exponent, and requests without an `id`, which get no `ok`. |
| `rpmi-conversations.json` | RP-4 | Conversations between hosts and a simulated modem's adapters, line by line: session-01 carried over RPMI on both stations, every error a host can meet (with sends without a `ref` and with an integer one, and a second host turned away from an adapter that is not shared), a modem shared by two programs, a broadcast, and the dial (read, set, refused `busy` while a link is up, told to every host). |
| `session-04.json` | RP-7 | A forwarding session byte for byte: N2CALL-5, cut off, calls N1CALL-10 in its window; Shelter 3's message and two session records go out in `PROOF` PDUs, Ana's message comes in with its placement. |
| `forwarding.json` | RP-7 §3, §4, §5, §6.2, RP-5 §5.6, §5.8 | The placement, a COSE_Sign1, and eight checks of it, the session records and eleven checks of a `PROOF` (four with the credential's hash), nineteen windows checked against the US segments open to unattended forwarding (eight of them FM channels on 2 m, 1.25 m and 70 cm), eight choices of whether a cut-off gateway sends its records to a partner, and the post office's side: the forward item placed when N2CALL-5 fell silent, N1CALL-10's report with its path, a path refused, and the drop when N2CALL-5 came back. N1CALL-10's record comes from hampost.org's gateway list; `placing` is RP-7 §4.1's count: a gateway answered `placing` false and silent is not cut off, one that polled while items were placed at it is. |
| `session-05.json` | RP-7 §4.4, RP-3 | Local delivery byte for byte, after session-04: Shelter 3 picks up Ana's message from N2CALL-5, still cut off, and hands it a message for Facundo; in his next session it is listed with serial 0 and the flag `local`, asked for by content ID and taken. |
| `local-delivery.json` | RP-7 §3.2, §4.4, RP-5 §5.6 | Who is a local user, and six messages with the local recipients a gateway keeps them for; both records' `PROOF`s for N1CALL-10's next window, credentials by their hashes, Facundo's with his local pickup; the post office's side, going on from `forwarding.json`'s: the report with `local_pickups`, the forward item placed and dropped, the message not offered again. |
| `session-06.json` | RP-7 §4.5, RP-3 | A post office link byte for byte: N2CALL-5, radiopost.org's gateway, calls N1CALL-10, hampost.org's, in role 2; each side offers its post office's keys and keeps the other's by the fingerprint its operator typed; Shelter 3's message to Ana goes out with its record and Ana's message to Shelter 3 comes back in `WELCOME`'s list with her record in `MSG` key 7. |
| `office-link.json` | RP-7 §4.5, RP-5 §5.10 | Keys kept by fingerprint, a link's `PROOF` and message checked on each side with every refusal, and `POST /relayed` at hampost.org: a message filed, the same message again `duplicate`, a message to Bo and a Gmail address filed for Bo alone, the refusals, and a user's token refused. |
| `queued.json` | RP-7 §3.6, RP-3 §5.2, §5.5 | Mail queued at a cut-off gateway: when the sender's client offers it again, how a cut-off gateway answers, and what the client shows; Shelter 3's session with N1CALL-10, online, which declines the queued message `already-have`, byte for byte, with the post office's side. |
| `dns.json` | RP-1 §7.1, §7.3 | `_radiopost` TXT records, and which of them are read and which ignored; a domain's API from its record set, none when two give different URLs; which post offices a gateway trusts: by DNS, one hop of lists, and its operator's blocks and limits (eight cases). |
| `api.json` | RP-5 §3.2, §6.1, §6.4, §6.7 | The login, enrollment, gateway registration and application signatures. |
| `jws.json` | RP-0 §5, RP-1 §7.2, RP-5 §4 | The post office's five public documents as JWS (its gateways' status among them, one report current and one two days old), and nine verifications: by the key in DNS, by a new key only the info document lists, a changed payload, `alg` none, a status report changed after signing, a key that lists itself, broken forms. |
| `email-door.json` | RP-6 §2.1, §2.2, §2.6 | Eighteen emails at the SMTP door, with the replies to `RCPT TO` and `DATA`: lists and their matching, a known post office with and without DKIM, DMARC, size, every kind of encryption and a signed message, an executable, and delivery reports with their null sender. Eleven submissions from a signed-in user's mail program: encryption and executables refused when a recipient is an account here, whatever the other recipients, and nothing else judged. |
| `email-in.json` | RP-6 §2.4, §3.3, §4 | Seven emails and the messages they become (Maria's two become `maria-419` and `maria-421` exactly; replies trimmed, HTML, a held attachment), a delivery report that becomes a bounce, and Facundo's message reaching Ana's post office with its RadioPost part, then three parts that must not be used. |
| `email-out.json` | RP-6 §3, §4 | Facundo's two messages of session-01, his follow-up to one the post office sent as email, and a priority message as email: headers, text, footer, `Radio-Path`, the thread restored, and the RadioPost part between post offices. |
| `direct.json` | RP-5 §6.6, RP-3 §10 | Session-03 reported by both stations: Facundo to radiopost.org (Ana's message filed as picked up, his sent on to Maria and not to Ana), the same report sent again, a gateway's token refused, Ana to hampost.org; and thirteen cases: the report itself, proofs altered, given the wrong way round, too late or over another nonce, messages that are not the user's to report, Ana reporting to the wrong post office, his statement in challenge form with his `HELLO`'s nonce, with none and with another, and a message addressed to him in capitals. |
| `third-party.json` | RP-6 §5.1, RP-3 §5.2 | Third-party traffic at a US gateway: where twenty operating callsigns put a station (`VE3/KK4ODA`, `W4/G4ABC`, `/MM`) and whether it may be handed third-party mail, and what the gateway lists to four of them, holding back the mail flagged `third-party`. The arrangements table, from the ARRL's list. |
| `gateway-lists.json` | RP-5 §4.3, §4.4 | A client's gateway list read from its home's list and every post office the home names in `/post-offices`: each API fetched once, each list checked with its entry's keys and a key its info document adds, a forged list and an unreachable one left out, the home's record winning, a callsign in two other lists ambiguous, and `gateways: "listed"` keeping to the home's; a shared API that does not answer, one checked with its second entry's key, a callsign one list names twice, and an entry for the home's own domain (seven cases). |
| `lists.json` | RP-5 §5.4, §5.8, §6.9, §7.8, RP-7 §4.4 | Lists: the county's ARES list made at the desk, kept by Shelter 3's role mailbox, written to by its sender and refused to Facundo, a member; its copy placed at its gateway and at Facundo's usual one, `list` items placed and ended, and who has each message before and after Facundo picks it up; twenty cases (the endpoints' refusals, a list's address taken for a code, a path with `%40`, a member named twice getting one copy); and eight messages at a cut-off gateway, kept for the list's local members or refused. |
| `api-account.json` | RP-5 §4.7, §6.2, §6.5, §6.8, RP-6 §2.2 | Renewal: a user's and a gateway's credential renewed, the old one still valid, expired and revoked credentials refused, and renewal by radio with its `HELLO` and `CREDENTIAL` PDUs. The accept list: read and changed (lowercase, duplicates, `malformed`), a role mailbox's list shared by its operators, a sender refused at the door then taken once the user has written to him, and `accept_on_send` off. Forms' templates: a published one fetched by anyone, a group's handed in and then fetched, and fifteen cases of a template not held, a fingerprint misspelt, a template handed in with no token, by a gateway, under another fingerprint, not CBOR, not deterministic, with a key RP-2 §8.1 does not define, breaking a rule, too large, twice, and a published one. |
| `api-office.json` | RP-5 §3.2, §6.7, §7 | Applications and the operator endpoints: José applies and is approved, collects his credential and logs in; Lena is declined; Ruth is sent a code by post and enrolls with it; the operator's status, applications, accounts, codes and a lost tablet revoked; and nineteen cases, from applications closed to a gateway's token refused and decisions that are not allowed. |
| `applications-radio.json` | RP-1 §7.6, RP-3 §5.11, §5.12, RP-5 §6.11 | Enrolling by radio: two post office keys' fingerprints, three codes' tags, the `APPLY` and `APPLIED` PDUs with their sizes, and a gateway passing applications on: Ruth applies, is approved and asks after it; Lena proves a code and is enrolled in one call; and twelve cases, from applications closed to a tag heard on the air and sent again with another key. |
| `api-exchanges.json` | RP-5 | Requests to a reference post office and its answers: a tablet enrolled, a gateway registered, copies placed ahead and dropped, logins and an expired token, session-01 at the post office, an offline gateway's report; and cases from a session opened cleanly to a replayed statement and messages refused for each reason, held attachments asked for, and copies at N1CALL-10, a gateway registered with hampost.org: served to its credential from hampost.org and not to another's, `placing` until acknowledged, then an ambiguous callsign (RP-5 §4.4, §5.8); KK4ODA-1's record updated by its operator, refused six ways, replaced whole with no credential issued (RP-5 §6.4); and KK4ODA-1's status reports with the status lists they make, refused to a user, to a gateway not registered, to another post office's credential and malformed five ways, withdrawn, and dropped with the registration (RP-5 §4.6, §5.9). |

Each file starts with the same header: what it holds (`radiopost_vectors`), the file format
(`format`, now 1), the sections it tests (`specs`), and a `rule` that says in one sentence what an
implementation must reproduce and what it must refuse.

## Conventions

* Bytes are lowercase hex in fields ending `_hex`.
* CBOR values are also given in RFC 8949 §8 diagnostic notation (`diagnostic`), for people reading
  the files. The hex is what counts.
* Times are Unix seconds (RP-0 §4.4).
* A verification case's `expect` is `ok` or an error name from RP-0 §9.3.
* RPMI messages (RP-4) and the post office API's bodies (RP-5) are JSON, which has no one
  spelling: they compare as JSON values, not as text, and a `text` or `title` member, written for
  people, need not match. Emails (RP-6) compare by header value, unfolded and decoded, and by
  decoded text; header order, folding and MIME boundaries are the writer's. Their `data` is standard base64,
  and exact. In a conversation, how a simulated `received` splits the bytes, and the link IDs, are
  the simulated modem's choices; a real adapter makes its own.

### Exact and inflate-only air forms

The bytes of a DEFLATE stream depend on the compressor and its settings, and any valid stream is
correct (RP-2 §4). So an air form with compression 1 is marked `"exact": false`: check that it
inflates to the canonical encoding, not that your compressor makes the same bytes. Everything else
is exact, including every air form in the session files, which send their messages uncompressed
so that whole sessions can be compared byte for byte.

### Broken links

In `session-02.json` a transmission marked `broken` was written whole, but the other station
received only its first `received_bytes`: the `complete_pdus` before the break, and part of the
next, which it drops (RP-3 §7). Each session's `after` says what each station then holds, and the
next session starts from that.

## Using them

Read the JSON with any library, and for each file:

1. **Make** each object from its inputs and compare the bytes: encodings, content IDs,
   signatures, frames.
2. **Check** each verification case: give your verifier the case's inputs and compare its verdict
   with `expect`.
3. **Refuse** each `invalid` item, with the error named.
4. **Replay** each conversation (`session-*.json`, `rpmi-conversations.json`,
   `api-exchanges.json`): play one side from the file and compare what your program says with the
   other side.

Ed25519 signatures are deterministic, so a correct signer reproduces `signature_hex` exactly.

## Changing them

The vectors follow the specifications: **never edit a file by hand.** Change the reference or
`make.py`, then run:

```
python tools/vectors/make.py            # write every file
python tools/vectors/make.py --check    # rebuild in memory and fail if a file differs
```

A change that alters a vector changes a specification. The pull request updates the specification,
its version and change log, and these files together (RP-0 §8.4, §8.6). Where a vector and a
specification disagree, the specification is right and the reference has a bug.

**Every verdict is written out.** Each case list in `make.py` comes with a table of the verdicts its
specification states, by case name (`confirm`), and `make.py` stops if the reference gives another.
So a bug in the reference fails the build instead of becoming the expected answer. A new case needs
its verdict in that table, worked out from the specification, not copied from the reference's
output.

## Not yet covered

DKIM signing (the mail server's) and photo re-encoding (RP-6 §2.4 step 5, a SHOULD this reference
skips). The modem interface's mapping to real modems (RP-4 §9) is
informative and has none.

## Licence

The vector files are data for checking implementations of the specifications, and are published
with them under CC BY 4.0. The reference code in `tools/vectors/` is under MIT or Apache-2.0.
