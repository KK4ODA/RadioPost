# RadioPost: detailed design

| | |
|---|---|
| **Status** | Draft |
| **Version** | 0.1.75 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [The concept](../concept/00-concept.md) |

The concept says what RadioPost is for and how it feels to use. This document says how it is
built: the programs, the connections between them, the specification that governs each
connection, and the decisions behind them.

**The specifications in [`spec/`](../../spec/README.md) are the contract.** They are what anyone
building a client, a gateway, a post office or a modem adapter implements, and where this document
and a specification disagree, the specification is right. This document is the map and the
reasoning.

RadioPost is not meant to replace Winlink (concept §1). It is a common protocol for amateurs to
experiment with and to build their own programs and applications on, which is why the
specifications come first and the programs described here have no special standing.

---

## 1. The parts and their specifications

![Which specification governs which connection](fig/d1-interfaces.svg)

*Figure D1.* Every connection in RadioPost is governed by one specification. Identity (RP-1) and
messages (RP-2) run through all of them.

| Program | What it does | Implements |
|---|---|---|
| **Client** | Holds the user's mail and key; talks to gateways by radio; manages the account when there is Internet. | RP-1, RP-2, RP-3 client side; RP-4 as host; RP-5 §6 |
| **Gateway** | A radio station that carries users' sessions to their post offices, checks them offline, queues mail and holds copies when the Internet is down. | RP-1, RP-2, RP-3 gateway side, RP-5 §5; RP-4 as host; RP-7 when cut off |
| **Post office** | Holds mailboxes, issues credentials, serves gateways and clients, meets ordinary email. An off-the-shelf mail server plus the RadioPost service. | RP-1 issuing, RP-2, RP-5 serving, RP-6 |
| **Modem adapter** | Lets a client or gateway use a modem: Aether, VARA, ARDOP, AX.25 packet, or TCP. | RP-4 adapter side |

RP-0 §3 makes this formal: the roles, and what each must implement. **People can use the RadioPost
programs or not**: a gateway written by someone else serves RadioPost clients, a client written by
someone else uses RadioPost gateways, and an adapter for a new modem plugs into both.

---

## 2. Principles

1. **Specifications first.** A behaviour two programs depend on is written in a specification
   before it is relied on. The reference programs have no special standing.
2. **Open on the air.** Nothing on the air is encrypted, and every encoding is published, so anyone
   can decode any transmission.
3. **Small on the air.** Every byte costs time on a weak HF path: about a fifth of a second at
   Aether's slowest rung. Formats are compact; lists send content IDs, not messages; nothing is
   sent twice.
4. **Few turnarounds.** Every change of direction costs seconds. A session is five transmissions.
5. **Standards where they exist.** Ordinary email (SMTP, IMAP, JMAP, DKIM, SPF, DMARC), DNS, HTTPS,
   CBOR, JSON, JWS, Ed25519. RadioPost invents only what has no standard: the session on the air,
   the credential, the modem interface.
6. **Works without the Internet.** Gateways check users offline, hold copies, queue mail, and later
   forward by radio.
7. **Nobody guesses.** Every exchange has a defined end: who hangs up, when a message counts as
   delivered, what an error means.
8. **Federated.** Any number of post offices and gateways, run by different people, with no central
   server.

---

## 3. Decisions

Each decision names what was chosen, why, and what was turned down. They are the design's
reasoning; the specifications hold the result.

| # | Decision | Why | Turned down |
|---|---|---|---|
| D1 | **CBOR with small integer keys** on the air and in signed objects; **JSON** off the air (RP-0 §4). | A key costs one byte; the encoding is a standard with libraries everywhere, and deterministic encoding makes hashes and signatures stable. JSON is easier to debug where bytes are cheap. | JSON on the air (several times the bytes); Protocol Buffers (needs schemas and tooling to read a capture); a custom binary format (no tools at all). |
| D2 | **Ed25519 and SHA-256**; sign, never encrypt (RP-0 §5). | Small keys (32 bytes) and signatures (64), fast, hard to misuse; encryption is not allowed on the air. | RSA (signatures four times larger); ECDSA (a bad random number leaks the key). |
| D3 | **Content IDs**: 12 bytes of SHA-256 of the message (RP-0 §6.3, RP-2 §3). | Names a message by what it is: duplicates and resumes work across gateways, and a signed list of IDs signs the messages. 12 bytes is safe for the life of the network. | Sequence numbers (not global, no deduplication); 16 or 32 bytes (bytes on every list). |
| D4 | **A compact credential as a COSE_Sign1** (RFC 9052), untagged, Ed25519 named in its protected header: 161 to 169 bytes (RP-0 §5, RP-1 §4). The post office's placements likewise (RP-7 §4.2). | Small enough to send over HF on a first visit. It is the standard envelope, with audited libraries in every common language, and the CBOR counterpart of the JWS used for JSON; with the algorithm in a signed header, a later algorithm can be added cleanly. It costs 5 bytes more than a pair of our own, about a second at 36 bit/s, on a first visit only. | X.509 certificates (several times larger, complex parsing); a signed pair of our own (5 bytes smaller, but one more format for every implementer to get right; the author chose COSE_Sign1, 2026-11-09). |
| D5 | **The first transmission is signed with the time**; a challenge only if the clocks disagree (RP-1 §6, RP-3 §5.1). | Saves a whole exchange on every session: tens of seconds on a weak path. Clocks are usually right (GPS, the Internet). | Always a challenge (one more exchange every time). |
| D6 | **A gateway keeps credentials**; the client sends a hash on later visits (RP-3 §5.1), and a forwarding gateway in each `PROOF` after the first of a user's (RP-7 §3.2). | About 160 bytes saved on every return visit and every such record: 35 seconds at 36 bit/s. | Sending the credential every time. |
| D7 | **The caller hangs up** (RP-3 §8). | Someone must, by rule. Winlink's sessions through RMS Trimode waited 30 s at every end because the program that should hang up did not. | Either side; the server side. |
| D8 | **Small PDUs** (1 kB unless both sides agree to more) (RP-3 §2). | A broken link loses at most one PDU; everything before it counts toward resuming. | Whole messages (a break loses it all). |
| D9 | **Post office keys in DNS** and in signed JWS documents (RP-1 §7). | Every post office publishes its own; DNS is already how mail is found; no registry to run. | A central key registry (central); a web of trust (hard to explain and operate). |
| D10 | **HTTPS with JSON** between gateways and post offices; bearer tokens from a signed login (RP-5 §3). | Simple, debuggable, works through any firewall; tokens are short-lived and tied to a credential. | HTTP Message Signatures (more to get right in every client); TLS client certificates (certificate handling for every gateway). |
| D11 | **A gateway acts for a user only inside that user's signed session** (RP-5 §5.1). | A stolen gateway token reads nobody's mail. | Gateways with standing access to mailboxes. |
| D12 | **Copies reach gateways by long poll**, gateway to post office (RP-5 §5.8). | Gateways sit behind home routers: outgoing connections only. | The post office pushing to gateways (needs them reachable from the Internet). |
| D13 | **The modem interface is JSON Lines over a local socket** (RP-4). | Any language can write an adapter in an afternoon; a modem can speak it natively; byte data is small. | In-process plugins (one language only); reusing VARA's interface (a proprietary vocabulary, no delivery receipts); gRPC (heavy for a script). |
| D14 | **An off-the-shelf mail server** (Stalwart) with the RadioPost service beside it (RP-6). | Email is a solved, hard problem; deliverability and security are years of work we do not need to redo. | Writing our own mail server. |
| D15 | **Refuse at the SMTP door**, never bounce later (RP-6 §2.1). | No backscatter to forged senders; the sender's own provider explains the refusal. | Accept and bounce; challenge-response email. |
| D16 | **Mail leaves from the sender's post office** (RP-6 §3.1). | Only that server can sign for the domain, so the mail is delivered, not filtered. | Sending from the gateway (fails DKIM, SPF and DMARC). |
| D17 | **DEFLATE as the baseline**; Zstandard optional; a dictionary only if it earns its place (RP-2 §4): trained on a corpus RadioPost writes and publishes, adopted if it makes messages under 1 000 bytes at least 20 % smaller than DEFLATE at their median. Phase 1 ships without it. | DEFLATE is everywhere. A dictionary keeps verbatim strings of what it was trained on and must be published, so real mail can never be its training data. | Zstandard only (not in every small environment yet); volunteers' mail after the pilot (private strings in a public dictionary); no dictionary (gives up the gain on short messages). |
| D18 | **Forwarding uses the same session protocol** (RP-7). | One protocol to implement and test; proofs travel with messages. | A separate store-and-forward protocol. |
| D19 | **A modem may be shared**: each host holds its own callsigns, answering switch and links (RP-4 §1.1). | RadioPost does not replace Winlink: a station that offers both runs them on one radio, and two modems cannot share one sound card. A call names a callsign, so the callsign decides whose call it is, as AGWPE already does. | One program at a time (the operator must choose a system); routing by an SSID convention (callsigns are the operator's choice); a switchboard program between them (one more program to run). |
| D20 | **In a station-to-station session the station called proves itself too**, with a statement over the caller's nonce (RP-1 §6.5, RP-3 §10). | Anyone can transmit any callsign, so the caller has no other way to know who answered, or whose mail it is taking. The caller's own nonce makes the statement fresh with no clock to compare. | Trusting the callsign (forged with a microphone); a challenge from the caller (one more exchange); a time-form statement checked against the clock (fails when the clocks disagree, with no way to ask again). |
| D21 | **A cut-off gateway calls its partner, and one session carries both directions** (RP-7 §1, §2). | Only the partner's windows need agreeing, and only the station that needs the link starts transmitting. The cut-off gateway is the partner's client: its queue goes out as offers, its users' mail comes back as the partner's waiting list, in the five transmissions of RP-3. | Both gateways calling each other on schedules (two schedules, twice the transmissions); the partner pushing inward mail (the cut-off gateway must listen at agreed times, and the partner start transmissions it may not be allowed to). |
| D22 | **Inward mail carries the post office's signature** (a placement, RP-7 §4.2). | A forwarding gateway could otherwise hand a cut-off area mail "from the post office" that it made up. The cut-off gateway already holds the post office's keys, and mail from the Internet has no sender's proof to carry. | Trusting the partner (any station can transmit any callsign); end-to-end proof only (Internet mail has none). |
| D23 | **Partners are configured and routes published; gateways announce nothing** (RP-7 §5, §6). A cut-off gateway keeps its records up to an hour for a partner that last said it reaches the post offices (§6.2). | An area has a few gateways, and their operators know each other. An announcement would have to be trusted: one false one draws an area's mail to a station that cannot pass it on. What a partner said in its last session is enough to prefer one that reaches the Internet, and the hour is less than a detour through a cut-off partner, which waits for a window at every hop. | Gateways announcing what they reach (trust, and checks at every gateway); handing records to whichever partner answers first (detours through cut-off partners); waiting for an online partner however long (mail held while another way is open). |
| D24 | **A cut-off gateway hands mail between its own users** (RP-7 §4.4): the addresses it received copies for in the last 30 days. | In a cut-off area much of the mail that matters is between neighbours, a shelter and the emergency operations centre, and it should not wait for the Internet or a partner's window. The copies say who uses the gateway with no list to keep. The record still takes the message to the post office, which checks it again and marks it picked up. | Waiting for the post office (no mail within the area while it is cut off); keeping mail for any address (the gateway would hold mail for strangers); going through the partner (a window and a round trip for mail that never leaves the area). |
| D25 | **Mail dropped unsent is the sender's client's to track** (RP-7 §3.6): it keeps what a cut-off gateway took, offers it again until an online gateway confirms it, and tells the sender after 30 days. | Only the client knows what it sent: the gateway may be lost or have dropped the record, and the post office never heard of the message. Offers already carry content IDs and the post office already declines what it holds, so confirming costs a few bytes in sessions the client makes anyway. | The gateway telling the sender (only if the sender calls it again, and a dropped record leaves it nothing to say); a receipt by radio for every message (air time for all mail, not just the lost); keeping records for ever (a gateway's storage is finite, and a record that cannot leave in 30 days is unlikely to). |
| D26 | **A window states the band its signal occupies, and each station checks it against its own country's table** (RP-7 §5, §5.1). RadioPost keeps the tables, the United States' first; a gateway with no table forwards only when attended. | Both stations transmit in a forwarding session, each under its own rules, and the caller may be in another country. Stating `occupied_hz` lets it check without knowing the partner's modem. Read from the rules' text and dated, the tables change with a spec version, where they can be checked. | Trusting the partner's publication (its rules may not be the caller's); each operator's own judgement only (easy to get wrong unattended); the modem alone (not every modem checks, RP-4 §8). |
| D27 | **Rust throughout**: the core library, the gateway, the RadioPost service and the client (Tauri), each a single binary (§6). | One language with Aether: one toolchain, one release pipeline, and one core library shared by every program, so the vectors test the same code everywhere. Small binaries suit a gateway on a Raspberry Pi. | A Python service over Rust bindings (two toolchains and a binding layer); Go services (the core written twice, or reached through C). |
| D28 | **Specs, vectors and code in one repository** (§6). | A spec change and the code change it causes go in one pull request, and CI runs every program against the vectors on every push, as in Aether's repository. | A separate code repository pinned to a vector version (two places to keep in step); a repository per program (four release and CI setups). |
| D29 | **The door answers Stalwart's MTA hooks** (RP-6 §2.1). | HTTP and JSON, in the same stack as the RP-5 API: the simplest to build and test. The door's rules live in the service, so a milter front can be added for a post office that runs Postfix. | Milter from the start (a binary protocol, for portability the pilot does not need); both at once (two doors to test before Phase 2). |
| D30 | **Station-to-station mail is reported over the Internet** (RP-5 §6.6, RP-3 §10): each client, with both stations' proofs; the post office files what was received as picked up and sends what was sent on to the other recipients. | Mailboxes and sent mail agree with what crossed the air, and a cc'd recipient gets the message, at no cost in air time. The proofs make the report checkable like a gateway's. | Sending each message again through a gateway (every message crosses the air twice); not reporting (mailboxes differ, cc'd recipients never get it). |
| D31 | **Third-party mail is flagged by the post office and checked by the gateway** (RP-6 §5.1, RP-3 §5.2): the post office marks mail whose sender is not shown to be licensed; the gateway hands it only to a station of its own country or one with an arrangement, read from the callsign the station operates under. | §97.115 turns on where the receiving station is, which only the gateway sees, and a portable callsign (`VE3/KK4ODA`) says it on every call. The sender's country never mattered. Licensed senders, RadioPost's own users, are not restricted. | By the account's country (wrong for a user operating abroad); domestic only (withholds mail the rules allow to Canada and most of the Americas); the sender's country (not what the rule asks). |
| D32 | **Open trust of post offices, the operator deciding** (RP-1 §7.3): a gateway trusts a post office it looked up in DNS, and one hop of the post office lists of those; its operator can block any or limit the gateway to those it names. | Like email: no gatekeeper, so a new post office reaches gateways as its users call. Every message carries the credential of the post office that vouched for its sender, so a dishonest one is found out and blocked. | A list kept by the project (a gatekeeper, against the no-centre design); only what each operator names (new post offices reach few gateways). |
| D33 | **radiopost.org enrolls on an LoTW certificate or the sysop's check** (RP-1 §1, RP-5 §6.1). | The applicant signs a challenge with the key of their ARRL Logbook of the World certificate, which names their callsign; one without LoTW is checked by the sysop against the licence database, with a code sent to the address the licence record holds. Either is enough. | LoTW only (excludes licensees without it); the sysop only (every new user waits); both (slowest, and still excludes those without LoTW). |
| D34 | **Every program updates itself from a signed update channel.** Each release carries one version, its programs ask the channel (a rolling release, `channel-beta`) when they start and every six hours, and say when a newer one is out; the desktop applications install it with Tauri's updater, the command-line programs with `update`. A file is taken only when the project's update key signed it. | Users and operators should not have to watch the releases page, and a gateway or post office left running for months must still learn of fixes. A signature, not the download's address, is what a program trusts. | Notices only (every user downloads by hand); updates without signatures (whoever controls the download controls the station); a package repository per platform (several to run). |
| D35 | **Applicants ask, operators decide, from the client** (RP-5 §6.7, §7). Anyone with a licence applies from a new device for an address; the post office keeps the application, and its operators, logged in with their own credentials, approve it (the credential goes straight to the waiting device), decline it with a reason, or send a code by post to the address on the licence. The same operator endpoints show the accounts, make codes and revoke devices. Since they go by callsign, an application naming an operator's callsign is refused, and a code naming one for anyone but the operator asking is made only when the operator confirms it (RP-5 0.15.0). | Running a post office had meant a shell on its server for every new user (check the licence by hand, `radiopost-po code`, a mailbox in the mail server, an email with both); the operators already hold a credential the post office issued, so it is their login, with no password to guess and no administration page left open on the Internet. A licence database shows a callsign exists and in whose name, which anyone can read, so the decision stays a person's (or a proof's, D33), with what the post office found shown beside it. | An administration web page with its own passwords (one more secret, open to guessing); a shell inside the client holding the server's login (the laptop becomes the server's key); approving on a licence lookup alone (the data is public, so anyone could pass as anyone); codes only (the applicant waits for a person to send one, and copies it). |
| D36 | **A gateway list is read from every post office the home knows** (RP-5 §4.4): a client takes its own post office's list and those of the post offices that one names in `/post-offices`, each checked with that post office's keys; a post office does the same for its users' usual gateways. The home's record wins; a callsign listed by two others is ambiguous. | Any gateway serves any user, so a user's list must hold the gateways registered elsewhere. The home's signed list of post offices already gives each one's address and keys, one hop from what the user trusts, as for gateways (D32). Nothing new is published. | Each post office republishing the others' gateways (it would sign records it never checked, and they go stale); a gateway registering with every post office (an account at each); a list kept by the project (a centre); the latest `updated` winning a conflict (any known post office could take a callsign over). |
| D37 | **Copies placed ahead cross post offices** (RP-5 §5.8, RP-7 §4.1): the user's post office places them at a gateway registered elsewhere, serves them only to a credential from the post office that listed it, and says `placing` in each answer; the gateway polls its own post office and those that say `placing`, and asks the others it knows at each refresh and after their users' sessions. | Users name the gateways they call, whoever registered them. The gateway sits behind a home router (D12), so only it can open the connection, and only the placing post office knows it places. Copies come without a user's session (D11's exception), so they go only to the station its own post office vouches for. | Polling every post office known (a long poll for each in the network); the user's post office handing copies to the gateway's post office to pass on (one more server that must be up, holding other post offices' mail); a flag in the session's answer only (a `via` gateway, or one named before its first session, never hears it); any known post office's credential for the callsign (any of them could collect a gateway's copies). |
| D38 | **A post office knows another only by its operators' choice** (RP-1 §7.5): it finds others as mail crosses and keeps them as seen; its operators accept or block each; for those accepted it follows the DNS records and documents, as a gateway does. | Knowing a post office lets its users' mail past the accept lists and onto the air unflagged, on its word that they are licensed. A gateway can trust from DNS because the user calling it is on the air under their own licence (D32); at the door, anyone can publish a DNS record. Following DNS keeps rotated keys and revocations current, which a typed key does not. | Trust from DNS, as a gateway's (any domain's mail past the accept lists, unflagged onto the air); one hop of lists (trust two steps from an operator's choice); a list kept by the project (a centre); keys typed by the operator only (no rotation, no revocations). |
| D39 | **Modem names are a registry, and an unknown one is ignored** (RP-0 §9.4, RP-5 §4.4): the names in gateway records and forwarding windows are kept in RP-0's registries, each one modem's air interface; a reader skips a channel whose modem it does not know. An FM channel states its carrier and its width. | A new modem (Mercury, Aether FM) must be listable without a new version of every client, and a client must not offer a channel it cannot call. A modem behind an FM radio's audio cannot measure its deviation, so the channel is the one thing it can state. | The six names fixed in RP-5's text (no way to add one); any string, unregistered (two programs name one modem differently); a name per adapter (one air interface listed twice); the occupied band measured, as on HF (impossible through FM audio). |
| D40 | **Callsigns are compared by their base** (RP-0 §6.1, RP-1 §6.3): a statement's `operator` passes when it shares its base with the credential's, so a station on the air portable or under an SSID (`VE3/KK4ODA/P`, `KK4ODA-7`) proves itself with its one credential; a client called checks the callsign called by its base, so it answers under any SSID of its callsign; a gateway called still checks its own callsign exactly, since callers choose it by that name. The base is the longest part between the `/`, the SSID off, of two as long the last, as Aether reads it. (The author, 2026-11-15, before RP-0 to RP-6 are frozen at 1.0; gaps G10, G12.) | A licensee on the air portable, mobile or as a second station is the same licensee; a credential for each form would be a credential for each trip. An older verifier refuses such a statement, so nothing is taken that should not be. | Exact comparison, each on-air form its own credential. |
| D41 | **RP-0 to RP-6 are Stable at 1.0.0** (RP-0 §8): radiopost.org's pilot runs them; a change an implementation cannot ignore comes only with a new protocol version, and every change to them is announced. The open gaps were settled first: G1 (a trimmed message points to the one it answers), G4 (no transport between machines), G7 (dictionary 1 an option, never a requirement), G9 (one session a link), G10 and G12 (D40), G17 (a reply's thread from the email sent), G20 (a gateway's own post office named by URL). RP-7 stays a Draft. (The author, 2026-11-15.) | Implementers need a target that holds still; each settled gap was cheapest to change before it. | Waiting for a second implementation first (Candidate, RP-0 §8.1): none is in sight, and the pilot already runs them. |
| D42 | **Alerts are tagged by a circle's shared keyword, sent as broadcasts** (RP-8, wishlist W52): the keyword makes a key (PBKDF2-HMAC-SHA256), every alert and answer carries an 8-byte HMAC tag under it, and the text stays plain; an alert goes as an RP-4 broadcast, answered by `heard`, `seen` and a reply. (The author, 2026-11-18.) | Two operators can share a keyword by voice in a minute, in an outage, with no credential exchanged; a tag of 8 bytes against Ed25519's 64 keeps an alert to three tone frames on Aether (16 s). A broadcast needs no call, so it reaches a path too weak for a session, and a whole circle at once. Signing hides nothing (§97.113(a)(4)). | Per-person Ed25519 signatures (they prove who sent it, but 56 bytes more make the alert five tone frames, 26.8 s, and the receiver must hold the sender's credential beforehand); the keyword sent in the alert (anyone listening learns it); a session for each alert (11–40 s to connect, and none on a weak path); encryption (not allowed). |
| D43 | **What RadioPostKit's questions settled** (GitHub issues 3 to 8, 2026-11-19; RP-0 1.2.0, RP-1 1.1.0, RP-2 1.2.0, RP-3 1.1.0, RP-4 1.3.1, RP-5 1.3.0). A client calls and answers stations (RP-3 §10), as the tester graded it. Of three callsign parts the base is the middle one, as the grammar has it; the length rule stays for two (which departs from D40's "as Aether reads it" for three parts). Two addresses are one when they differ only in the case of ASCII letters, local part included. Two `t=api` records with different URLs leave a domain with no API. A receiver refuses a message missing a required key or with one of the wrong type, but takes one with no recipient, which a post office makes of an email sent by `Bcc` alone. Every station inflates to 16 MiB, and may refuse more as `too-large`. A station-to-station report may carry the caller's challenge-form statement with its `HELLO` nonce. A gateway list that names a callsign twice counts once, by its first record. A TCP adapter's name mapped to a bare address calls the name as the callsign. (The author, 2026-11-19.) | A second implementation found where the specifications said less than the programs did, or the programs differed from each other; each choice keeps what conforming programs already send, and refuses nothing a conforming sender makes. | The length rule for three parts (gave `W4/K1A/QRP` the base `QRP`); local parts compared exactly; the first API record DNS gives (DNS has no order); receivers checking nothing, or refusing messages with no recipient; a 1 MiB floor (RadioPostKit's), or none; leaving such station-to-station sessions unreported; a repeated callsign ambiguous; a name mapped to an address calling `*` (the test service's guide maps two callsigns to one address). |
| D44 | **A gateway is chosen by when this call's mail is likely to be done** ([choosing a gateway](04-gateway-selection.md); W17, W55 to W58): the client ranks each gateway on each channel by the time the transaction is done four times in five, from a propagation or terrain model read in the modem's own terms and corrected by its own records of every call, each failure classified before it counts. Everything is learned on the user's computer; the client never calls, retries or probes by itself. (The author, 2026-11-20.) | Distance and a generic prediction say where a signal can go, not whether this mail gets through or how soon: a reliable slow gateway is right for a short message and wrong for a large one. A model alone is a month's climate; a station's own calls say how its antenna, its noise and each gateway really do. Classifying failures keeps a dead cable from being blamed on a gateway. | Distance only (today's list); VOACAP's reliability at one required SNR, as Winlink Express and Pat rank (the modem connects 20 dB lower); a weighted score with unpublished weights; outcomes collected centrally (a privacy and governance question, left open); the client retrying other gateways by itself (the author's answer: it suggests, the operator calls). |
| D45 | **A gateway says whether it is on the air, to its own post office, which publishes it** (RP-5 1.6.0 §4.6, §5.9; RP-0 1.4.0 §9.7): the gateway reports its state (listening, in a session, opening, stopped), whether it listens on each channel, the problems it knows of by registered name, and the hour its last session ended, on change and at least every 5 minutes; its post office takes the report only from a credential it issued for that gateway, keeps the times to the minute and the last session to the hour, and publishes its gateways' last reports in a signed list beside the gateway list. A report is current for 15 minutes (RP-7 §4.1's cut-off). RadioPost Gateway reports unless its operator turns it off. (The author, 2026-11-20.) | A record in the gateway list says only that a gateway was registered, and `seen` only that its computer was on: a caller, and radiopost.org's directory, could not tell a gateway answering now from one stopped or with its modem gone. The gateway alone knows what it is doing, and its post office already checks its credential and signs its list. | Status inferred by the post office from logins and polls (it says the computer is on, not the radio); a status service of the website's own (a second trust root, and a gateway would need another credential); free-text problems (anything an operator typed, signed and published); the time of the last session to the second, and who it was with (more than a caller needs, and it says who uses the gateway when); reporting off by default (most directories would show nothing). |
| D46 | **An alert reaches a station whose gateway scans** (RP-8 0.2.0, RP-4 1.5.0; Aether's ADR-0129 §14, §15): an alert to a station with a listed gateway goes on that gateway's best predicted channel, else on the circle's watch dial (optional, agreed with the keyword), else where the radio is, and the sender tunes there and stays; a sender that knows the station scans that dial sends copies of the frame for the gateway's `scan_s`, stopped by a `heard` (for an alert to the circle, the longest `scan_s` of any listed gateway on the dial); every answer goes on the dial the alert was heard on, which the modem says and a scanning modem goes back to; a `heard` is sent again unless the last has not gone out; at a station whose gateway scans, the watch dial is one of the gateway's channels, which the client checks, and at one that is not a gateway the operator keeps the radio on it. (The author, 2026-11-21.) | A scanning station stays 4–5 s on a dial and an alert takes about 16 s, so each try was heard about one time in N dials, and the station's later answers went out on whatever dial its scan had reached. The gateway list already says each gateway's channels and `scan_s`, as a call uses them. | Two copies back to back (misses with four dials); leaving the timing as it was; the client tuning the radio to a watch dial by itself; the gateway scanning the circles' watch dials (a link between the two programs, and a longer round); a scanning station's late answers sent where the scan is, or not at all. |
| D47 | **P2P made plain** (RP-4 1.6.0; Aether's ADR-0026 §4, ADR-0126 §11; the author's decisions of 2026-11-24, from the portable's sessions of 2026-11-23): a station listening for P2P calls runs the widest bandwidth, 2300 Hz, which answers 500 Hz calls too, and gives it back when it stops (below an external program's own); **Listen for P2P** tunes to the P2P dial typed unless the station scans its gateway's channels, and says where and how it answers (`status`'s `dial_hz`, `answers`, `scanning`); a P2P call to a listed gateway's callsign is not placed, the station's own callsign offered; a P2P call shows the band predicted from the station's gateway's site. Not done: an unanswered 2300 Hz call retried at 500 Hz, which listeners at 2300 Hz make needless. |
| D48 | **Addresses are written in lowercase, both parts** (RP-0 1.5.0 §6.2, RP-1 1.2.0, RP-2 1.3.0, RP-5 1.7.0, RP-6 1.2.0, RP-7 0.12.0): every program lowercases an address where it enters (typed, imported, read from an email, given in a code, a setting or a request) and before it stores, signs or sends it, and shows addresses as it keeps them; what was signed keeps its bytes, so a receiver compares addresses without regard to case (a statement's against its credential's, a message's `from` against its statement's) and refuses nothing for capitals. A post office folds two spellings of one account in its state into one; a client's address list does the same. (The author, 2026-11-24.) | Capitals made one person two addresses: the client kept `Ana@…` and `ana@…` as two entries, a code typed with capitals gave a credential the post office's own mail lookups did not match, and a station called compared exactly. One spelling everywhere removes the class of mistake; comparing without case keeps older programs' signed messages and credentials working. | Comparing without case alone (D43, which left two spellings stored and shown); refusing capitals on receipt (a new protocol version, and older programs' mail refused); keeping the local part as written, as RFC 5321 allows (mail systems in use do not tell local parts apart by case). |
| D49 | **Forms for most jobs, as data** ([the forms design](06-forms.md); RP-2 1.4.0 §8; wishlist W32, W33): the template format gains the types `position` (ten-millionths of a degree, and how far off it may be), `datetime`, `multi`, `rows` and `heading`, and a `number`'s `scale` and `unit`, so that nearly every form groups use is a template, not program code; templates hold no scripts; a post office serves templates by their fingerprint; the public originals are published (FEMA's ICS forms, the National Weather Service's), the ARRL's and the Red Cross's only with their permission, which the author asks; a position goes as it is shown, exactly by default; a form with a position may go by broadcast to a circle, tagged like an alert, once or again every few minutes while the operator is at the station (RP-8 0.3.0). (The author, 2026-11-24.) A report to one station is answered with `heard` by that station, at once and by itself, as an alert for it is; one to the whole circle is not answered (RP-8 0.5.0; the author, 2026-11-30). | Groups work with dozens of forms, and those that carry a position are mapped where reports are gathered. Five shapes cover nearly all of them, so six additions make each new form a file anyone can write. A position costs 11 bytes at any precision. The sender of a Damage Report to net control needs to know it arrived, and one `heard` is 51 bytes, 10.7 s on the air. | A type per form, or forms as HTML with scripts (Winlink's way: anyone can write one, and they break); reading Winlink's forms or their XML (W32, decided); floating-point numbers; a position rounded by default (the author chose exact); templates passed only as files (a post office without a group's template writes its email by field number); no report answered (the 2026-11-24 rule: the sender of a report to net control could not tell it arrived); a report to the whole circle answered too (every member's `heard` on the air for each report, every 10 minutes when it repeats). |
| D50 | **A gateway call goes at its channel's bandwidth** (RP-4 §4 `bandwidth`, §9.1; RP-5 §4.4 `bandwidth_hz`; the author's decision of 2026-11-24): the client asks the modem for the bandwidth listed with the channel picked, as a station call asks for its **Bandwidth**, so the channel's words (*7.101 MHz, 2300 Hz*) say what the call does and the prediction that ranked the channel is for the call made. Aether moves the station for the call and back (`keep_bandwidth`). Left out, and said in the log, when the modem cannot be asked for it (not in `caps.bandwidths`); never an FM channel's width. A link that comes up at another bandwidth is said. From the portable's call to KK4ODA-1 on *7.101 MHz, 2300 Hz*, which went at the 500 Hz its Aether was set to: Aether's own bandwidth no longer decides anything RadioPost does, but a call Aether moves after four unanswered tries (its ADR-0058). |
| D51 | **P2P stations heard, and beacons with a position** ([finding, beaconing and calling P2P stations](07-p2p-stations.md); RP-4 1.7.0; wishlist W59; Aether's A1 to A4): the client lists the stations its modem hears in **Call**, by where and how long ago they were heard, and beacons through the modem's own beacon, once or on a timer that the operator starts at the station and that runs four hours at most, by default only while listening for P2P, the interval counted from the station's last callsign on the air; the client keeps the schedule and the modem the clear-channel wait; the beacon carries whether calls to it are answered now and the station's position, exactly by default, in the frame Aether already sends; a beacon is identified as today. The one exception, beside D49's reports, to W57's "no automatic transmission". (The author, 2026-11-28.) | P2P is what works with no Internet, and its operator had to find the other station in Aether's window or by voice. Aether already hears, measures and beacons; RPMI lacked the road. The beacon's spare bytes carry a position for no extra air time. | Aether's own repeating beacon (the station's, under Setup's callsign, without jitter, on one modem); a RadioPost presence broadcast (11 to 27 s a time, only on modems with broadcasts); a grid by default; an identifier after every beacon; restarting the repeat by itself after a restart. |
| D52 | **A circle's keyword kept, shown when asked** (RP-8 0.4.0 §2, §7; the author, 2026-11-28): the client keeps each circle's normalised keyword beside its key in `circles.json`, hidden behind **Show** in the circle's row and given to the page only on that request; a circle kept before gets its keyword when the keyword is typed again; **Delete** removes the circle, its key and keyword with it, and what was still to go for it. | Whoever set a circle up must be able to tell its keyword in person to someone who joins later, and the key alone cannot give it back. The key on disk already makes any alert the keyword makes, so keeping the keyword beside it adds only this: a keyword the operator uses elsewhere can be read from the file. | Keeping only the key (the keyword lost once typed); the keyword in the list the page polls (it would sit in the page whether shown or not); checking a kept keyword against its key at each start (600 000 iterations a circle, for a file the program writes itself). |
| D53 | **A station heard as one of the client's own callsigns is listed** (design 07 §5.2; the author, 2026-11-29): **Call**'s list in P2P leaves out only the listed gateways' callsigns (D47); a station heard under a callsign this client also has stays in. | A modem never reports what its own station sent, so a callsign of this client's heard on the air is another station of the same operator: on 2026-11-28 and 11-29 the home station's client beaconed as KK4ODA, which the mobile's client also has as its first callsign, and the mobile's Aether heard every beacon while **Call** showed none. The first callsign cannot be removed, so the operator had no way round it. | Leaving out only the callsigns the station listens as (the listener claims them all); a setting to show them (one more box for a case that has one answer); marking such a line as the operator's own (it is a station to call like any other). |
| D54 | **Lists: an address whose mail goes to its members, written to by its senders** ([lists, for instructions to a group](08-lists.md); RP-5 1.9.0 §5.4, §5.8, §6.9, §7.8; RP-7 0.13.0 §4.4; wishlist W60; the author, 2026-11-30): the post office's operators make a list and name its owners, who keep its senders, members and gateways; a message naming a list goes to every member (one content ID, a serial in each mailbox, sent on to members elsewhere) when its `from` is a sender, and is refused whole, `not-authorized`, otherwise; its copies are placed at the list's gateways as well as each member's usual ones; `list` items in the copies stream tell the gateways in a list's reach who is on it, so a cut-off gateway expands a sender's list address for local delivery and refuses anyone else's; a sender sees who has picked up each message. | An emergency coordinator's instructions must reach members who check their mail during an event, wherever they connect; one roster kept at the post office, one address on the air (about 20 bytes against 815 for 40 addresses), and the members who have not picked up named. | The client's groups alone (W2: every address on the air, a roster per client, anyone may write to all); bulletins (W34: the same air time a member, and nothing that mail does not already carry); a signed list document fetched every six hours (a new timer, and a change before the cut missed); holding a non-sender's message for an owner (moderation, nobody at the desk in an event). |
| D55 | **Email to a list** ([lists](08-lists.md) §9; RP-6 1.5.0 §2.7; the author, 2026-11-30): each list has a mailbox at the mail server, made with it, that keeps nothing (the door's answer leaves the list out of the mail server's delivery); the door takes a list's email from its senders alone, shown by DMARC or a DKIM signature for the `From:` domain, and a submission from a sender signed in as its `From:` address; the post office makes one RadioPost message for every account it reaches and delivers it as list mail; each member who did not have the email gets the list's copy, the email as it came from the list's address, the sender in `Reply-To:`, sent from `postmaster@`. | A coordinator with the Internet and no radio could not write to a list, and a member's reply to all by email lost it: the mail server refused the address. The copy comes from the list because the post office's server cannot sign for the sender's domain, and a copy in the sender's name fails DMARC at the member's provider. | An alias of the post office's own account (one more thing to change in Stalwart, and the mail lands there); Stalwart's own mailing lists (it would deliver to the members itself, past the radio and who has it); an account's accept-list rule for a list's senders (a `From:` named but not shown would write to every member); the copy remade from the RadioPost message (held attachments lost, a radio footer on mail that never went by radio). |
| D56 | **The programs run the modems' adapters themselves** (RP-4 §9; the author, 2026-12-06: "the tools should be updated automatically with each RadioPost update"): a modem named by its own port with its RP-0 §9.4 name in front (`mercury://127.0.0.1:8400`, `data2g://`, `vara-hf://`, `vara-fm://`, `ardop://`, `ax25://`), in the client's **Modem** or the gateway's **Modem** and **More modems**, is reached through that modem's adapter run inside the program on a loopback port, one for each address (`adapters/builtin`), as Aether's (`ws://…`) already was; an address with no name in front is an adapter program's, as before. | A gateway on Aether, Mercury and Data2G ran two adapter programs from a tools folder that RadioPost Gateway's updates did not touch: KK4ODA-1's were from before 0.1.0-beta.50, so its scan could not hold for their calls, and the operator found out from the log. Inside the program an adapter is its own release, and there is nothing to start or keep running. | The gateway updating a tools folder it is told of (the adapters it did not start still run their old code until restarted); the adapters in the installer, started by the gateway as programs (an installer blocked by programs still running, and a supervisor for each); an adapter announcing its version (the operator still updates it by hand). |
| D57 | **A device adds a device; a test post office approves by itself** (RP-5 1.11.0 §6.1, §6.7, §6.10; RP-0 1.8.0 §9.2; the author, 2026-12-14, with RadioPostKit's author): an enrolled device signs a **device grant** (its credential, 16 random bytes, an expiry at most an hour on, the post office's base URL, under `RadioPost-device-grant-v1`), and a new device enrolls with it at `POST /enroll` in place of a code, getting the granting credential's address, operator and flags; one use, no gateway credential, the post office's to turn off (`device_grants`, on by default); the operators see `granted_by` and revoke as before. A test post office (`approval` `automatic`, published nowhere) approves every application as it arrives. | A second device, and every client a developer starts for a test, waited for an operator's code: Georges Auberger builds an iOS client and starts new simulator clients often. The user already proved the callsign once; the post office checks the grant with keys it holds, and the grant needs no Internet at the granting device. | A code the enrolled device asks the post office for (a round trip from both devices, and the old one must be online); a grant naming the new device's key (a second exchange between the devices, for an hour's bearer secret); revoking with a device the devices it added (one lost device would take the user's others); automatic approval on a real post office (credentials for any callsign typed). |
| D58 | **RadioPost never speaks B2F; a RadioPost client may also be a Winlink client** (the author, 2026-12-22): RadioPost's protocols, post offices and gateways never speak Winlink's B2F. A RadioPost program may also be a Winlink client, with a Winlink account, password and mailbox of its own, kept apart from RadioPost's, so that an operator needs one program for both systems. The Android app is the first: over the Internet to Winlink's CMS first, then packet. The B2F code (`core/winlink`) is written from Pat's and wl2k-go's published behaviour, none of their code copied. | An operator who uses Winlink keeps a second program beside RadioPost's; Winlink's Android client is hard to use. | No Winlink at all (the decision of 2026-11-09, which this narrows); B2F inside RadioPost's network (rejected: it would tie RadioPost to Winlink's protocol). |
| D59 | **An account by radio, through a station** ([enrolling by radio](09-enrolling-by-radio.md); RP-1 1.4.0 §7.6, RP-3 1.2.0 §5.11, RP-5 1.12.0 §6.11; the author, 2026-12-24): a user with no Internet applies, or uses a code, in an RP-3 session with no credential, and the gateway passes it to its post office. The code is proven by an HMAC tag and never sent; the post office's key is checked by a fingerprint the user types from a card. | A user at a station with no Internet could not join at all. | No enrollment by radio (the plan's first mark, reversed by the author); sending the code on the air (nothing on the air is encrypted). |
| D60 | **Station mode** ([station mode](10-station-mode.md); the author, 2026-12-24): RadioPost Gateway runs a post office in its own process, made from its window with no Internet, with users, codes, backups to a folder, start with the computer, a `.local` name announced by mDNS, the local link on the station's Wi-Fi and accounts shared at the station's computer. | An off-grid group needs one program on one computer, set up by one person. | A post office set up by hand beside the gateway (kept, as the off-grid guide's chapter 10); a separate installer. |
| D61 | **A new post office key, and a stolen one** ([key rotation](11-key-rotation.md); RP-1 1.5.0 §7.3, RP-5 1.13.0 §3.2; the author, 2026-12-24 and 2026-12-25): the operators replace a key with `key --new` and revoke a stolen one with `key --revoke`; clients follow their post office's keys at each contact; a credential the post office issued with a revoked key renews once under the new key, with no code. | A stolen key would have cut every user off until each typed a new code. | Every user enrolling again with a code (the users away from email are cut off); trusting any credential the old key signed (the thief's too). |
| D62 | **A warm standby with recent mail** ([mail copies](12-mail-copies.md) option A; the author, 2026-12-24 and 2026-12-25): a second server takes the main one's sealed backup hourly, with recent mail for accounts the operators choose; a take-over is by hand, refused while the main server answers, and a main server whose DNS names the standby stays stopped. | A dead or lost server would have kept mail away for days. | Two live main servers (W39, dropped for good on 2026-12-25); a take-over by itself (a split network could run two). |
| D63 | **Copies of recent mail at another, independent post office** ([held copies](14-held-copies.md), design 12 option B; RP-5 1.15.0 §6.12; the author, 2026-12-25): users who opt in have their recent mail held, sealed to their devices, at a post office their own names; their client reads it while home does not answer. | Mail stays readable when the home post office and its standby are both gone. | Plain copies a holder could read; a copy of every account (more than users asked). |
| D64 | **Mail that waits while the Internet comes and goes** ([intermittent Internet](13-intermittent-internet.md); RP-5 1.14.0; the author, 2026-12-24 and 2026-12-25): the operators hold, retry and drop mail in **Mail out**; a station with no mail server queues no copies for one; a credential that ran out less than 30 days ago renews over the Internet. | Storms and cyberattacks cut the Internet for hours or days, not for good. | Grace only after the post office's own outage (misses a user's own cut); a grace by radio too (a gateway checks credentials offline and keeps the rule simple). |
| D65 | **Country rules from files** ([country rules](14-country-rules.md); RP-6 1.8.0, RP-7 0.15.0; the author, 2026-12-25): RadioPost reads copies of Aether's rules files; a file not yet checked by a local ham allows everything it says, with a warning on screen; a country with no file runs in safe mode. The US file is checked (KK4ODA); the UK file is a draft. | A new operator abroad found the rules daunting, and RadioPost had only US tables. | Only checked files (none would ship); an unchecked file allowing attended operation only (the author chose the full file with a warning). |
| D66 | **A radio link between post offices** (RP-1 1.6.0, RP-5 §7.10, RP-7 §4.5; the author, 2026-12-25, decisions D1 to D7 of its design): a post office known by its key's fingerprint, typed at the desk; the gateway calls its partner's in every window and one RP-7 session carries mail both ways; mail tries the Internet first and goes by radio after 15 minutes; one hop, RadioPost users only. | Two stations' post offices with no Internet could not exchange mail; a station's post office has no mail server. | A link that is radio only (the author chose the Internet first); relaying over several hops. |
| D67 | **A trustee manages a role mailbox** (W11, RP-5 1.16.0 §6.13; the author, 2026-12-25): accounts the operators name as trustees of a role mailbox, such as a shelter's, make its volunteers' codes and revoke their credentials from their own RadioPost, at most 20 trustees a mailbox. | Every volunteer added or removed went through the post office's operators. | The operators alone (slow in an emergency); the mailbox managing itself (a volunteer could add others). |

---

## 4. A session end to end

![A session as specified](../../spec/fig/rp3-session.svg)

*The RP-3 figure.* Facundo calls N1CALL-10 in Texas.

1. **The client** builds its session statement (its address, its callsign, the gateway called,
   the time, a random nonce, the IDs of the two messages it will send) and signs it with its device
   key (RP-1 §6). It sends `HELLO` with the statement's parts, the signature, the hash of its
   credential (it has called N1CALL-10 before) and where its last pickup ended.
2. **The gateway** finds the credential in its cache, checks it and the signature (RP-1 §5,
   §6.3), and, while the modem turns the link around, calls Facundo's post office:
   `POST /sessions` (RP-5 §5.2). The post office checks the statement again and answers with the
   waiting list and its view of the offers.
3. **The gateway** sends `WELCOME` and the one waiting message small enough to send unasked.
4. **The client** sends its two messages, a `RECEIPT` for the one it got, and a `REQUEST` for one
   more. The gateway hands the two messages to the post office (RP-5 §5.4), reports the pickup
   (§5.5) and fetches the requested message.
5. **The gateway** sends `RECEIPT`s, the requested message and `DONE`.
6. **The client** sends its `RECEIPT` and `DONE`, and hangs up. The gateway reports the last
   pickup and closes the session at the post office.
7. **The post office** turns Facundo's messages into ordinary email and sends them, DKIM-signed for
   `radiopost.org`, with a `Radio-Path` header naming KK4ODA and N1CALL-10 (RP-6 §3).

**Offline**, steps 2, 4 and 6 change: the gateway checks the credential and statement against the
keys and revocation list it holds, lists the copies placed ahead for Facundo, keeps his messages in
its queue, and reports everything with `POST /reports` when the Internet returns (RP-5 §5.6). The
client sees the same protocol, with `online` false and a `NOTICE` saying why. It shows Facundo's
messages as queued at KK4ODA-1 until a gateway that is online confirms them (RP-7 §3.6).

---

## 5. Inside each program

### 5.1 The client

| Part | Does | Spec |
|---|---|---|
| Keys and credentials | Generates the device key, enrolls, renews, remembers which gateways hold its credential. | RP-1, RP-5 §6 |
| Message store | Each message's canonical encoding (RP-2 §3), the bytes its content ID names, with its air form. It exports messages as `.eml` files, written as RP-6 §3.1 writes email, and reads them back as RP-6 §2.4 reads email (W5); the files are copies, never the store. | RP-2 |
| Session engine | The client side of RP-3: `HELLO`, transfers, receipts, resume; mail queued at cut-off gateways, offered again until confirmed. | RP-3, RP-7 §3.6 |
| Modem host | Talks RPMI to an adapter; or embeds one. | RP-4 |
| Gateway list | From its post office's gateway document and those of the post offices it knows (D36); ranked by when this call's mail is likely to be done (D44), by distance until that is built. | RP-5 §4.4 |
| Interface | Folders, compose, attachments, the waiting list, where each message is. | — |

### 5.2 The gateway

| Part | Does | Spec |
|---|---|---|
| Session engine | The gateway side of RP-3. | RP-3 |
| Verifier | Checks credentials and statements, online or not. | RP-1 §5, §6 |
| Key cache | Post office keys, info documents, revocation lists, refreshed every 6 hours: from DNS and one hop of lists, or for a post office named in its settings with no DNS, from the key that signed its own credential. | RP-1 §7, RP-5 §4 |
| Post office client | Sessions, submissions, pickups, reports; copies from its own post office and each other that says it places them (D37); its status, to its own post office, unless its operator turns it off (D45). | RP-5 §5 |
| Store | The outgoing queue, copies placed ahead, partial uploads, the replay cache, credentials seen. | RP-3 §7 |
| Modem host | Talks RPMI to one adapter per radio. | RP-4 |
| Rules check | Bands and segments for automatic control, when the modem does not check them. | RP-4 §8 |
| Interface | RadioPost Gateway, the gateway's own desktop application: setup, registration, start and stop, the session under way, the sessions carried, the post offices' answers; the same panel served for a browser on a gateway with no screen. | RP-5 §6.4 |
| Forwarder | When cut off: calls partners in their windows, offers session records with `PROOF`, takes inward mail and checks its placements, and hands mail between its own users. As a partner: takes records, reports them or forwards them on, holds forward items. | RP-7 |

### 5.3 The post office

**The mail server** (Stalwart): SMTP in and out, IMAP and JMAP for users' mail programs, storage,
spam filtering, DKIM signing, Sieve. Its Community edition (AGPL-3.0) is enough: clustering and high
availability are in it, and only read replicas and sharded storage are Enterprise features
([stalw.art/compare](https://stalw.art/compare), 2026-11-09). An operator who runs it unchanged has
nothing to publish; the RadioPost service talks to it over the network (hooks, JMAP, SMTP), so its
own licence is unaffected.

**The RadioPost service** beside it:

| Part | Does | Spec |
|---|---|---|
| Identity | Accounts, enrollment codes once the callsign is shown (D33), credentials, the post office's keys, revocation, the DNS and JWS documents; the post offices it knows, followed in DNS, and those seen (D38). | RP-1 |
| API | The HTTPS interface for gateways and clients. | RP-5 |
| Door | Answers the mail server's MTA hooks at `RCPT TO` and `DATA` (D29): the accept list, encryption, size. | RP-6 §2.1 |
| Converter | Email to RadioPost message and back; serials; the content-ID-to-Message-ID map. | RP-6 §2.4, §3 |
| Copies | Places and drops copies at users' usual gateways, registered with it or with a post office it knows (D37). | RP-5 §5.8 |
| Gateway status | Takes its own gateways' status reports and publishes their last, signed, beside the gateway list (D45). | RP-5 §4.6, §5.9 |
| Registry | Gateway records and radio routes; the gateway lists of the post offices it knows (D36). | RP-5 §4.4, §6.4, RP-7 |

The service reaches the mailboxes through JMAP and sends through SMTP submission, so another mail
server with those interfaces could replace Stalwart (concept §8.1).

### 5.4 Modem adapters

| Adapter | Modem's interface | Notes |
|---|---|---|
| Aether | Control API, WebSocket | Delivery receipts, quality, busy, rules checked by the modem. Could become native RPMI. Shareable from 0.2.0-beta.146: each program claims its callsigns (its ADR-0106, RP-4 §9.1). While the client runs it holds one connection to the adapter with `hello` alone, so Aether names it between calls without a claim (its ADR-0114, RP-4 §3, §9.1): through RPMI rather than a WebSocket of its own, so the adapter stays the one place that speaks Aether's API, and the same `hello` serves any shared modem that shows its programs. |
| Aether FM | Control API, WebSocket, as Aether | In design: Aether's own air interface for FM radios, listed as `aether-fm` (RP-0 §9.4). The Aether adapter serves it once it reads the modem's name from Aether rather than assuming Aether HF. |
| VARA HF, VARA FM | Published TNC commands, two TCP ports (RP-4 §9.2) | Built, `adapters/vara`: Mercury's bridge speaking VARA's published commands. No delivery receipts: VARA's `BUFFER` counts what is not yet sent. One program at a time; checks no band rules. The station identifies as its operator sets VARA up; the adapter sends nothing for it. |
| Mercury | VARA-style TNC commands, two TCP ports (RP-4 §9.6) | Built, `adapters/mercury`. Delivery from its `BUFFER`, which counts what the other station has not confirmed. One program at a time; checks no band rules. Mercury does not identify the station, so the adapter sends `CQFRAME` with the station's callsign after each session. |
| ARDOP | Host command and data ports (RP-4 §9.3) | Built, `adapters/ardop`, checked against ardopcf's host interface. Commands answered by their echo; `DISCONNECT` once `BUFFER` is 0; `ABORT` says nothing more, so the adapter reports the end. No delivery receipts. One program at a time; ARDOP identifies the station itself. |
| AX.25 | AGWPE (Dire Wolf, TNCs; RP-4 §9.4) | Built, `adapters/packet`. VHF and UHF packet. Callsigns registered only while the host listens; `disconnect` waits until the TNC holds nothing; no delivery receipts, no broadcasts yet. One program at a time. |
| TCP | Another TCP adapter (RP-4 §9.5) | The Internet over TLS; an amateur mesh such as AREDN in plain TCP, since it is on the air; tests. |

---

## 6. Reference implementations

Decided (D27, D28):

* **A shared core library** in Rust: the encodings, content IDs, credentials, statements and the
  session state machines (RP-1, RP-2, RP-3), used by all three programs and checked against the
  test vectors. Rust matches Aether, builds single binaries for Windows, macOS, Linux and the
  Raspberry Pi, and can be wrapped for other languages later.
* **The gateway and the RadioPost service** in Rust, as services.
* **The client** as a desktop application, built like the Aether app (Tauri, a panel with no build
  step), later a phone.
* **Adapters** in whatever language suits the modem; the Aether adapter first, then VARA and AGWPE.

They live in this repository beside the specifications and vectors: `core/`, a Cargo workspace (the
library, the gateway and the service), `app/` (the client) and `adapters/`. CI builds them and runs
the core against `vectors/` on every push, with the checks that run today.

---

## 7. Testing and conformance

* **Test vectors** in `vectors/` (started): messages and their content IDs and air forms (RP-2);
  credentials, their verification and session statements made with published test keys (RP-1);
  every PDU and three sessions, byte for byte: an ordinary one, uploads and downloads broken and
  resumed, and station to station (RP-3); modem interface lines, and conversations between hosts
  and a simulated modem, shared and not (RP-4); signed documents, and the post office API's
  requests and answers through a reference post office, from enrollment to an offline gateway's
  report (RP-5); email at the door, emails that become messages and messages that become email,
  between post offices too (RP-6); deterministic
  CBOR and DNS records (RP-0, RP-1). They are made by a small reference in Python, standard
  library only (`tools/vectors/`), written to read like the specifications rather than to be
  fast. `python tools/vectors/make.py` writes them and `--check` compares the reference with the
  files. Every implementation checks itself against them; a specification change updates them in
  the same pull request. Writing them found five gaps in the drafts, fixed in RP-0 0.2.0, RP-1
  0.2.0, RP-2 0.1.2, RP-3 0.1.2 and RP-5 0.2.0. The resumed and station-to-station sessions
  found three more, fixed in RP-1 0.3.0, RP-3 0.2.0 and RP-5 0.3.0: a partial download was never
  said to be sent unasked; nothing kept a resumed air form the same bytes; and the station called
  never proved who it was (D20). The modem interface's conversations found seven unwritten rules,
  fixed in RP-4 0.3.0: what a bad line gets, that a host ignores what it does not know, `refused`
  before `hello`, which `connect` errors come at once, what `ok` carries, `failed`'s codes with a
  new `aborted`, and that `received` keeps no `send` boundaries. The post office's exchanges found
  RP-5 0.4.0's: the HTTP status of each code, 401 against 403, the order of a session's checks,
  the codes of a refused message, unknown serials, a report's answer, and login and enrollment
  failures; and RP-0 0.3.0's: signed documents are plain JWS, with no context. The email vectors
  found RP-6 0.2.0's and RP-5 0.5.0's: a delivery report has a null sender, which no accept list
  matches, so bounces were refused at the door; `Radio-Path` needed the gateway's session ID, which
  RP-5 never sent; attachments were decided by limits that depend on the gateway, though the message
  is made once (now the account's `attach_bytes`); a message part could be any message of the
  session, not one for its recipient; and the door's order, encryption, executables, accept-list
  matching, quoted history, the date's form and the signature line were unwritten. Renewal and the
  accept list found RP-5 0.6.0's: a gateway could not renew its own credential (gateways were kept
  off client endpoints), what a renewed credential holds and what becomes of the old one, the
  accept list's answer and spelling, and no setting turned off the list's filling by mail sent.
  RP-7's vectors (a forwarding session, placements, records, the post office's side) found RP-7
  0.2.0's: which flags a forwarding caller's credential needs, and a record's; the placement's
  checks in order with their codes; that copies still wait for a cut-off gateway; and RP-5 0.8.0's
  refusal of a report whose path does not end at the reporter. Later decisions came with their own:
  local delivery, mail queued at a cut-off gateway, the credential's hash in `PROOF`, windows and
  the bands, choosing a partner, credentials as COSE_Sign1, station-to-station reports,
  third-party traffic and which post offices a gateway trusts. Every specification has vectors.
* **A conformance tester** that plays the other side: a client to test a gateway, a gateway to
  test a client, over its own test adapter, including broken links, resumes and wrong signatures.
  Its outline, with the tests by role and the order they are written in, is
  [the conformance tester](01-conformance.md).
* **A loopback adapter** joining two hosts through RPMI with delays and losses, for tests with no
  radio. Aether's simulated channel can carry the same sessions with real modem timing.
* **Interoperation before Candidate:** a specification becomes Candidate only when two independent
  implementations pass its vectors and complete sessions with each other (RP-0 §8.1).

---

## 8. Security, in brief

| Threat | Answer |
|---|---|
| Someone calls as another user | Every session is signed with the user's device key; the gateway and the post office both check it (RP-1 §6). |
| A lost or stolen device | The post office revokes its credential; gateways fetch the list; credentials expire within 90 days (RP-1 §4.2, §8). |
| A gateway alters or forges mail | It cannot: content IDs are hashes, and the signed statement lists them (RP-1 §6.4). |
| A gateway reads mailboxes | Only inside a user's own signed session (RP-5 §5.1). |
| Replay of a session's start | Time window and replay cache, or a challenge (RP-1 §6.3). |
| Forged email from a RadioPost domain | DKIM, SPF and DMARC (RP-6 §1). |
| Spam to radio users | Accept lists at the SMTP door (RP-6 §2). |
| A dishonest post office | Gateways and other post offices choose which post offices' keys they keep (RP-1 §7.3, §7.5). Copies placed ahead go only to the credential of the post office that listed the gateway (RP-5 §5.8). |

---

## 9. Order of work

| Phase | Delivers | Specs |
|---|---|---|
| 0 | These documents brought to complete drafts; test vectors; the conformance tester's outline. | All |
| 1 | The core library; the client; the TCP and Aether adapters; station-to-station sessions between two clients; the conformance tester's first half ([its §6](01-conformance.md)). | RP-1–RP-4 |
| 2 | The RadioPost service with Stalwart; the gateway, online; ordinary email both ways. The pilot: `radiopost.org` with KK4ODA-1. | RP-5, RP-6 |
| 3 | Copies placed ahead; the offline queue; reports; the sender's client following queued mail. | RP-5 §5.6, §5.8, RP-7 §3.6 |
| 4 | Forwarding by radio. | RP-7 |
| 5 | More adapters (VARA, ARDOP, AGWPE); forms; the phone. | RP-4, new |

Phases 0 to 2 and Phase 3's core are built. The author set the next stages on 2026-11-14:

| Stage | Builds | Wishes |
|---|---|---|
| 1 | Protecting the pilot's mail: backups sent off the server by themselves; blocking a caller by address or callsign; the rest of one mailbox (mail sent by radio in the mail program's Sent folder, radio pickups marked read there); DKIM keys rotated. **Built** (2026-11-15); the Sent folder, the read marks and the DKIM rotation tried against stand-ins, to be tried on the pilot's Stalwart. | W38, W24, W36 |
| 2 | Phase 3's last part, local delivery at a cut-off gateway (RP-7 §4.4), with the tests waiting on it (C-10, G-06, the rest of P-05 and P-06). **Built** (2026-11-15): C-10, G-06 and P-05's local pickups; P-05's paths and P-06's forward items come with stage 3, being forwarding's. | W31 |
| 3 | Phase 4, the forwarding session: gateway to gateway, `PROOF`, session records and the partner's checks (RP-7 §2, §3). **Built** (2026-11-15): both session engines, placements checked, `session-04` byte for byte through each gateway's own store; partners named by their operators, forwarding on the operator's word (the app's *Forward now*), the partner reporting with the path; P-05's paths. F-01 to F-06 come with stage 5. | W30 |
| 4 | Phase 4, mail for a cut-off area: the post office decides a gateway is cut off, signs placements, and partners carry forward items (RP-7 §4.1 to §4.3). **Built** (2026-11-15): routes set from the server, the copies a gateway never acknowledged forwarded along with what arrives after (RP-7 0.11.0), the vectors' post office stories replayed exactly; P-06's forward items (with `--slow`). | W30 |
| 5 | Phase 4, windows and routes (RP-7 §5, §6), F-01 to F-06, and a first trial on the air between two gateways **on one shared channel**, so no radio is retuned. **Built** (2026-11-15): a gateway's windows in its settings and its record, only inside its country's segments; routes published at `GET /routes`; a cut-off gateway calling its partners inside their windows by itself (three tries a minute apart, never on a busy channel), with the windows read from the gateway lists it keeps, and choosing between partners as RP-7 §6.2 says; F-01 to F-06; [the trial's guide](../user/on-air-forwarding.md). The trial on the air is deferred by the author (2026-11-15): too early in the process. | W30 |
| 6 | The dial: an optional RP-4 addition to read and set the radio's frequency (§13 of the wishlist, G3 and G8), so a gateway can call a partner on another channel; choosing a gateway tunes the radio; the gateway checks the band rules itself for modems other than Aether. **Built** (2026-11-15): RP-4 0.8.0 §4.1 with its vectors, the Aether adapter's mapping, the client's **Channel** and `--dial`, a gateway tuning to its partner's window and back, and a gateway judging its dial against its country's segments when the modem checks no rules. | W14, W40 |
| 7 | RP-0 to RP-6 frozen as version 1.0 once forwarding is built: the open gaps settled first, changes afterwards careful and announced; a public test service for other implementers. **Built** (2026-11-15): RP-0 to RP-6 Stable at 1.0.0 (D41), the open gaps settled; `radiopost-test-service`, a test post office, gateway and station on the Internet with a report of each session. | W43 |
| 8 | Phase 5: VARA (W20), one gateway on several modems (W26), AX.25 packet (W22), ARDOP (W21), forms (W32); the phone later. **VARA built** (2026-11-15); **one gateway on several modems built** (2026-11-15), one session at a time; **packet built** (2026-11-15); **ARDOP built** (2026-11-15); **forms built** (2026-11-15), RP-2 1.1.0 §8. Phase 5 is built but for the phone. | W20 to W23, W26, W32 |
| 9 | Resilience (2026-12-24 and 2026-12-25): enrolling by radio (D59), station mode (D60), key rotation and a stolen key (D61), a warm standby with recent mail (D62), copies held at another post office (D63), intermittent Internet (D64), country rules (D65), a radio link between post offices (D66). **Built** (all of it in RadioPost 0.1.0-beta.87); tried in automated tests. The standby takes its hourly copies on radiopost.org's servers; its take-over drill is planned for late January 2027. Nothing of it has run on the air. | W11 |

Enrollment with an LoTW certificate (W10) is built when the author supplies a certificate to test
with; LoTW's RSA-1024 and SHA-1 are accepted, since the certificate proves a licence at enrollment
and protects no mail.

What the author and users ask for, inside this order and beyond it, is kept in
[the wishlist](02-wishlist.md): each wish grouped, given a proposed priority, and checked against
the specifications, with what has been set aside and why.

---

## 10. Open questions

Collected from the specifications and the concept, each to be settled in the document named.

| Question | Where |
|---|---|
| The dictionary's corpus, written and measured. | RP-2 §4 |
| Third-party traffic and segments: rules files for more countries, and a local ham's check of the UK draft (design 14). | RP-6 §5.1, RP-7 §8 |

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0. |
| 0.1.2 | 2026-11-09 | Test vectors started (§7). |
| 0.1.3 | 2026-11-09 | D19: a modem may be shared (RP-4 0.2.0). |
| 0.1.4 | 2026-11-09 | D20: the station called proves itself in a station-to-station session; the resumed and station-to-station test vectors (§7). |
| 0.1.5 | 2026-11-09 | The modem interface's test vectors (§7). |
| 0.1.6 | 2026-11-09 | The post office API's test vectors (§7). |
| 0.1.7 | 2026-11-09 | The email test vectors (§7). |
| 0.1.8 | 2026-11-09 | §5.4: Aether is shareable from 0.2.0-beta.146 (its ADR-0106). |
| 0.1.9 | 2026-11-09 | Renewal and accept-list test vectors (§7). |
| 0.1.10 | 2026-11-09 | D21–D23: forwarding (RP-7 0.1.0); the forwarder's part; open questions moved to RP-7 §8. |
| 0.1.11 | 2026-11-09 | RP-7's test vectors (§7). |
| 0.1.12 | 2026-11-09 | D24: local delivery at a cut-off gateway (RP-7 0.3.0); the forwarder's part; its vectors (§7). |
| 0.1.13 | 2026-11-09 | D25: mail dropped unsent is the sender's client's to track (RP-7 0.4.0). |
| 0.1.14 | 2026-11-09 | D6 covers `PROOF` (RP-7 0.5.0). |
| 0.1.15 | 2026-11-09 | D23: gateways announce nothing, and how a cut-off gateway chooses among its partners (RP-7 0.6.0). |
| 0.1.16 | 2026-11-09 | D26: the bands open to unattended forwarding (RP-7 0.7.0). |
| 0.1.17 | 2026-11-09 | The author's decisions: D27 Rust throughout, D28 one repository, D29 MTA hooks; §6 decided; Stalwart's edition and AGPL (§5.3). |
| 0.1.18 | 2026-11-09 | D4: credentials and placements as COSE_Sign1 (RP-0 0.5.0, RP-1 0.4.0, RP-7 0.8.0). |
| 0.1.19 | 2026-11-09 | D30: station-to-station mail reported over the Internet (RP-5 0.10.0). |
| 0.1.20 | 2026-11-09 | D31: third-party traffic (RP-6 0.3.0, RP-3 0.7.0, RP-5 0.11.0). |
| 0.1.21 | 2026-11-09 | D17: the dictionary's rule (RP-2 0.2.0); D32: trusting post offices (RP-1 0.5.0); D33: radiopost.org's enrollment. Phase 0's open questions settled but the data still owed. |
| 0.1.22 | 2026-11-09 | §7: the conformance tester's outline, in its own document. |
| 0.1.23 | 2026-11-09 | The TCP adapter: TLS on the Internet only; plain TCP on an amateur mesh, which is on the air (RP-4 0.5.0). |
| 0.1.24 | 2026-11-10 | §5.2: the gateway's interface, an application of its own with its own installer, as the author chose. |
| 0.1.25 | 2026-11-11 | D34: the programs update themselves from a signed update channel, as the author asked. |
| 0.1.26 | 2026-11-11 | §9: the wishlist, in its own document. |
| 0.1.27 | 2026-11-12 | The purpose, stated (written 2026-11-10 on a branch, merged now): not a replacement for Winlink, but a common protocol to experiment with and build on. D19's reason reworded to match: a station runs both systems, not a move from one to the other. |
| 0.1.28 | 2026-11-12 | D35: applications from the client, decided by the operators over the API with their own credentials (RP-5 0.14.0). |
| 0.1.29 | 2026-11-12 | §5.4: the Mercury adapter (RP-4 §9.6). |
| 0.1.30 | 2026-11-12 | §5.4: the Mercury adapter identifies the station after each session (RP-4 0.6.5). |
| 0.1.31 | 2026-11-12 | D35: nobody becomes an operator by applying, and a code that makes one is confirmed (RP-5 0.15.0). |
| 0.1.32 | 2026-11-12 | More than one post office, drafted for the author: D36, gateway lists from every post office the home knows; D37, copies placed ahead at gateways of other post offices; D38, a post office knows another by its operators' choice (RP-1 0.6.0, RP-5 0.16.0, RP-6 0.6.1, RP-7 0.9.0). The parts of §5 and §8 that change with them. |
| 0.1.33 | 2026-11-12 | D36 to D38 decided by the author. D38 built: the post office's known, seen and blocked post offices (RP-1 §7.5), followed in DNS. |
| 0.1.34 | 2026-11-12 | D36 built: the client's gateway list read from every post office its own knows (RP-5 §4.4). |
| 0.1.35 | 2026-11-12 | D37 built on the post office's side: copies at gateways of other post offices, `placing`, items only to the listing post office's credential; the gateway's polling comes with Phase 3. |
| 0.1.36 | 2026-11-13 | D39, drafted for the author: modem names as a registry (RP-0 0.7.0 §9.4), an unknown one ignored, and what an FM channel states (RP-5 0.17.0 §4.4); `mercury` and `aether-fm` registered. Aether FM in §5.4's adapters. |
| 0.1.37 | 2026-11-13 | Phase 3's core built: copies placed ahead (the gateway's side), the offline queue and its reports, and the sender's client following queued mail (RP-7 §3.6). The key cache anchors a post office named in a gateway's settings, with no DNS, on the key that signed the gateway's own credential (gap G20). |
| 0.1.38 | 2026-11-14 | §5.4: the client's connection to Aether between calls, through RPMI with `hello` alone (RP-4 0.7.0), so Aether's header names the app while it is open. |
| 0.1.39 | 2026-11-14 | §9: the next stages, as the author set them: the pilot's mail protected first, then local delivery, then Phase 4 in three parts with its first trial on one shared channel, the dial, RP-0 to RP-6 frozen as 1.0 after forwarding, then Phase 5; LoTW enrollment with RSA-1024 and SHA-1 accepted. |
| 0.1.40 | 2026-11-15 | §9: stage 1 built. The DKIM keys are rotated by hand on the desk, one checked step at a time, as Stalwart's own rotation goes: Stalwart rotates only when it manages the DNS too. |
| 0.1.41 | 2026-11-15 | §9: stage 2 built, local delivery at a cut-off gateway (W31). |
| 0.1.42 | 2026-11-15 | §9: stage 3 built, the forwarding session between gateways (W30, RP-7 0.10.1). |
| 0.1.43 | 2026-11-15 | §9: stage 4 built, mail for a cut-off area by its route (W30, RP-7 0.11.0). |
| 0.1.44 | 2026-11-15 | §9: stage 5 built, windows, published routes and calls in partners' windows, with F-01 to F-06 and the guide for the first trial on the air (W30). |
| 0.1.45 | 2026-11-15 | §9: the forwarding trial on the air deferred by the author until later. |
| 0.1.46 | 2026-11-15 | §9: stage 6 built, the dial (W14, W40; RP-4 0.8.0). |
| 0.1.47 | 2026-11-15 | D40: callsigns compared by their base (RP-0 0.8.0 §6.1, RP-1 0.7.0 §6.3; gaps G10, G12). |
| 0.1.48 | 2026-11-15 | D41: RP-0 to RP-6 Stable at 1.0.0, the open gaps settled; §5.1: the client keeps each message's canonical encoding (G6). |
| 0.1.49 | 2026-11-15 | §9: stage 7 built, with the public test service (W43). |
| 0.1.50 | 2026-11-15 | §5.4, §9: the VARA adapter built (W20, RP-4 1.0.1 §9.2), Phase 5's first step. |
| 0.1.51 | 2026-11-15 | §9: one gateway on several modems (W26), one session at a time. |
| 0.1.52 | 2026-11-15 | §5.4, §9: the packet adapter (W22, RP-4 1.0.2 §9.4). |
| 0.1.53 | 2026-11-15 | §5.4, §9: the ARDOP adapter (W21, RP-4 1.0.3 §9.3); §10: ARDOP's host interface checked, no longer open. |
| 0.1.54 | 2026-11-15 | §9: forms (W32), RP-2 1.1.0 §8; Phase 5 built but for the phone. |
| 0.1.55 | 2026-11-18 | D42: alerts tagged by a circle's keyword, sent as broadcasts (RP-8, W52). |
| 0.1.56 | 2026-11-19 | D43: what RadioPostKit's questions settled (GitHub issues 3 to 8). |
| 0.1.57 | 2026-11-20 | D44: a gateway chosen by when the mail is likely to be done ([choosing a gateway](04-gateway-selection.md), accepted); §5.1's gateway list says so. |
| 0.1.58 | 2026-11-21 | D45: a gateway says whether it is on the air, to its own post office, which publishes it (RP-5 1.6.0). |
| 0.1.59 | 2026-11-21 | D46: an alert reaches a station whose gateway scans (RP-8 0.2.0, RP-4 1.5.0). |
| 0.1.60 | 2026-11-24 | D47: P2P made plain: a listener at 2300 Hz, its dial and where it answers said, no P2P call to a gateway's callsign, the band predicted (RP-4 1.6.0). |
| 0.1.61 | 2026-11-24 | D48: addresses written in lowercase, both parts, everywhere; compared without case where something signed keeps capitals. |
| 0.1.62 | 2026-11-24 | D49: forms for most jobs, as data ([the forms design](06-forms.md), RP-2 1.4.0). |
| 0.1.63 | 2026-11-24 | D50: a gateway call goes at its channel's bandwidth. |
| 0.1.64 | 2026-11-24 | D49: reports by broadcast to a circle ([the forms design](06-forms.md) step 5, RP-8 0.3.0). |
| 0.1.65 | 2026-11-28 | D51: P2P stations heard, and beacons with a position ([finding, beaconing and calling P2P stations](07-p2p-stations.md)). |
| 0.1.66 | 2026-11-28 | D52: a circle's keyword kept, shown when asked, and a circle deleted with what was to go for it. |
| 0.1.67 | 2026-11-29 | D53: a station heard as one of the client's own callsigns is listed in **Call**; only listed gateways are left out. |
| 0.1.68 | 2026-11-30 | D49: a report to one station is answered with `heard`, one to the whole circle is not (RP-8 0.5.0; the author's decision). |
| 0.1.69 | 2026-11-30 | D54: lists, an address whose mail goes to its members ([lists, for instructions to a group](08-lists.md)). |
| 0.1.70 | 2026-11-30 | D55: email to a list ([lists](08-lists.md) §9). |
| 0.1.71 | 2026-12-06 | D56: the client and the gateway run the modems' adapters themselves, named `mercury://…`, `data2g://…`, so they update with the program. |
| 0.1.72 | 2026-12-14 | D57: device grants, and a test post office's automatic approval. |
| 0.1.73 | 2026-12-22 | D58: RadioPost never speaks B2F; a RadioPost client may also be a Winlink client, with its own account and mailbox. |
| 0.1.74 | 2026-12-25 | §5.1: the client keeps its canonical store and exports and imports `.eml` (W5, gap G6). |
| 0.1.75 | 2026-12-25 | D59 to D67: enrolling by radio, station mode, key rotation, the warm standby, held copies, intermittent Internet, country rules, the radio link between post offices, trustees. §9: stage 9, resilience. §10: other countries' tables come from rules files; what is open is more files and a check of the UK draft. |
