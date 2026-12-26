# RP-0: Conventions

| | |
|---|---|
| **Status** | Stable |
| **Version** | 1.10.1 |
| **Updated** | 2026-12-26 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |

This document holds what every other RadioPost specification relies on: the words that make a
requirement, the data formats, the cryptography, how identifiers are written, how the
specifications themselves change, and what each kind of program must implement.

---

## 1. Requirement words

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD**, **SHOULD
NOT**, **RECOMMENDED**, **NOT RECOMMENDED**, **MAY** and **OPTIONAL** are used as described in BCP 14
(RFC 2119, RFC 8174) when, and only when, they appear in capitals.

Sections marked *informative* explain and give examples; they set no requirements.

---

## 2. The specifications

| Number | Title | What it governs |
|---|---|---|
| RP-0 | Conventions | This document. |
| RP-1 | Identity | Accounts, keys, credentials, how a post office publishes its keys, revocation. |
| RP-2 | Messages | The message object, its encoding on the air, its content ID, compression. |
| RP-3 | Session protocol | What a client and a gateway (or two gateways) say over a radio link. |
| RP-4 | Modem interface | How a RadioPost program drives a modem through an adapter. |
| RP-5 | Post office API | HTTPS between gateways or clients and a post office. |
| RP-6 | Email interoperation | How a post office meets ordinary email in both directions. |
| RP-7 | Forwarding | Store-and-forward between gateways by radio. |
| RP-8 | Alerts | One station alerting another, or a circle, by broadcast. |

---

## 3. Roles and conformance

A program conforms to RadioPost in one or more **roles**. Each role names what it must implement;
anything else is the implementer's choice. A program may take several roles (a gateway that is also
a post office, a client that talks to a modem directly).

| Role | MUST implement | MAY implement |
|---|---|---|
| **Client** | RP-1 §4–§6, §7.1, §7.2 and §8 (credentials and statements; a post office's keys and revocations), RP-2, RP-3 (client side: calling a gateway, and calling and answering a station, §10) | RP-4 (as host), RP-5 §3, §4 and §6 (logging in, public documents, client endpoints) |
| **Gateway** | RP-1, RP-2 §2–§5, RP-3 (gateway side), RP-5 §5 (gateway endpoints, as caller) | RP-4 (as host), RP-7 |
| **Post office** | RP-1 (issuer side), RP-2, RP-5 (server), RP-6 | — |
| **Modem adapter** | RP-4 (adapter side) | — |

The reference programs (the RadioPost client, gateway and post office service) are one
implementation each. They have no special standing: where a reference program and a specification
disagree, the specification is right and the program has a bug.

---

## 4. Data formats

### 4.1 CBOR on the air and in signed objects

Everything sent over the air (RP-3), and every object that is signed (RP-1), is encoded in **CBOR**
(RFC 8949) using the **core deterministic encoding** of RFC 8949 §4.2.1:

* integers and lengths in their shortest form;
* definite lengths only;
* map keys sorted by their encoded bytes;
* no duplicate map keys;
* no floating-point values, no tags, unless a specification allows them.

Objects are CBOR **maps with small unsigned-integer keys**. A key from 0 to 23 costs one byte; names
would cost several on every message.

**Extension rule.** A receiver MUST ignore map keys it does not know, unless the specification for
that object says otherwise. Keys 0–63 are assigned by the specifications; keys from 64 upward are
for experiments and MUST NOT be relied on between independent implementations.

### 4.2 JSON elsewhere

The post office API (RP-5) and the modem interface (RP-4) use **JSON** (RFC 8259), UTF-8, because
they run over fast links and are easy to read and debug. Binary values in JSON are written in
**base64url without padding** (RFC 4648 §5), except where a specification says plain base64.

A receiver MUST ignore JSON members it does not know.

### 4.3 Text

Text is UTF-8, normalised to Unicode NFC. Line endings inside text are a single LF (U+000A).

### 4.4 Time

Times are **Unix seconds** (seconds since 1970-01-01T00:00:00Z, ignoring leap seconds), as unsigned
integers in CBOR and as integers in JSON. Human-readable times in documents use ISO 8601 in UTC.

---

## 5. Cryptography

RadioPost **signs; it never encrypts** anything sent over the air (§7).

| Use | Algorithm |
|---|---|
| Signatures | **Ed25519** (RFC 8032), pure, no prehash. Public keys 32 bytes, signatures 64 bytes. |
| Hashes | **SHA-256** (FIPS 180-4). |
| Tags of a shared key (RP-8) | **HMAC-SHA256** (RFC 2104), cut to the length the specification says. |
| A key from a keyword (RP-8) | **PBKDF2** with HMAC-SHA256 (RFC 8018 §5.2). |
| Signed CBOR objects | **COSE_Sign1** (RFC 9052), untagged, with `alg` Ed25519 (-19, RFC 9864). |
| Signed JSON documents | **JWS** compact serialisation (RFC 7515) with `alg` `EdDSA` (RFC 8037). |
| Transport over the Internet | **TLS** 1.2 or later (HTTPS). |

**Domain separation.** Every signature in RadioPost is made over a fixed ASCII context string, one
zero byte, then the signed bytes:

```
signed_input = context || 0x00 || bytes
```

The contexts are registered in §9.2. A signature made for one purpose can then never be accepted
for another.

A **tag** (RP-8 §3) is made the same way: HMAC-SHA256 under a shared key over the context, one
zero byte, then the bytes. Its contexts are registered in §9.2 with the signatures', so no tag
can be taken for another, nor for a signature.

**Signed CBOR objects** (a credential, RP-1 §4; a placement, RP-7 §4.2) are COSE_Sign1 structures
(RFC 9052 §4.2), untagged:

```
object    = [ protected, unprotected, payload, signature ]
protected = bstr .cbor { 1: -19, 4: kid }     ; alg Ed25519 (RFC 9864), the key's ID
```

`unprotected` is the empty map, `payload` a byte string, and `signature` the 64-byte Ed25519
signature over COSE's `Sig_structure` (RFC 9052 §4.4), `["Signature1", protected, context,
payload]`, deterministically encoded, with the object's context as the external data (`context`,
its ASCII bytes). The context is not sent. That encoding begins with an array and the text
`Signature1`, never with a context, so it cannot be taken for another RadioPost signature. A
verifier refuses, as the object's decoding error, any other `alg`, any other header, a non-empty
`unprotected` or a tag.

**Signed JSON documents** are plain JWS, with no context: the signature is over the JWS signing
input of RFC 7515, which is base64url text and a dot. It never holds the zero byte that ends every
context, so it cannot be taken for any other RadioPost signature, and any JWS library can check it.
The protected header has `alg` `EdDSA` and `kid`, the key's ID in hex. A verifier answers
`malformed` for a JWS that is not three base64url parts with a JSON header and payload, and
`signature-invalid` for any other `alg`, a `crit` header, a `kid` it does not accept (RP-1 §7.2),
or a signature that does not verify. Test vectors: `vectors/jws.json`.

**Key ID.** A key's ID (`kid`) is the first 4 bytes of SHA-256 of its 32-byte public key. It is
written as 8 lowercase hexadecimal digits in text (`3f9a1c22`).

---

## 6. Identifiers

### 6.1 Callsigns

A callsign is written in uppercase ASCII letters and digits, optionally with a prefix or suffix
separated by `/`, and optionally an SSID from `-0` to `-15`:

```
callsign = [prefix "/"] base ["/" suffix] ["-" ssid]
```

`base`, `prefix` and `suffix` are 1 to 10 letters and digits; the whole is at most 20 characters.
Comparison is case-insensitive. A program MUST store and send callsigns in uppercase.

A callsign's **base** is the callsign without its SSID, prefix and suffix. Once the SSID is taken
off, the `/` separate one, two or three parts. Of three, the base is the middle one, as the grammar
places it. Of two, it is the longer, or of two as long the last: a prefix is written before the
base and a suffix after it, and the one or the other is usually the shorter. `VE3/KK4ODA`,
`KK4ODA/P`, `KK4ODA-7` and `W4/KK4ODA/M-2` all have the base `KK4ODA`, and `W4/K1A/QRP` the base
`K1A`. Where a check compares **base callsigns** (RP-1 §6.3), two callsigns pass when their bases
are equal; the station is the same licensee on the air another way. Test vectors:
`vectors/statements.json`, `base_callsigns`.

### 6.2 Addresses

A RadioPost address is an Internet mail address (RFC 5321 `Mailbox`, the `addr-spec` of RFC 5322).
**An address is written in lowercase, both parts.** A program MUST turn the ASCII capitals `A` to
`Z` of an address into small letters where the address enters it (typed by a user, imported, read
from an email, given on a command line, in a setting or in an API request) and before it stores,
signs or sends it. Nothing else is folded: a letter outside ASCII stays as it is. A program shows
addresses as it keeps them, so a user sees one address one way.

Two addresses are the **same address** when they differ only in the case of ASCII letters, in
either part: the domain as DNS compares names (RFC 4343), and the local part because RadioPost
writes it in lowercase. Wherever a specification asks whether a message is addressed to an account,
or whether two addresses are one, it compares them so. A receiver keeps an address it received as
it came, since it is part of what was signed and of a message's content ID (RP-2 §3), and MUST NOT
refuse it for its capitals: a program written before this rule may have sent them.

RFC 5321 leaves the case of a local part to the mail system it names. RadioPost lowercases it all
the same, at its own post offices and elsewhere: mail systems in use do not tell local parts apart
by case, and two addresses that look alike to a person are one address to RadioPost.

For accounts a post office creates, the local part SHOULD use only letters, digits, `.`, `-` and
`_`, so that it is short on the air and cannot be confused.

### 6.3 Content IDs

A message's **content ID** is the first **12 bytes** of SHA-256 of the message's canonical encoding
(RP-2 §3). In text it is written in **base32**, lowercase, RFC 4648 alphabet (`a` to `z`, `2` to
`7`), no padding: 20 characters (`i42cuqd7g7jrrgxx67aq`). The last character carries 4 bits that
are not the ID's; they are zero, so each ID has one text, and a text with them set, or of another
length, case or alphabet, is not a content ID. A display MAY show the first 6 characters. Test
vectors: `vectors/messages.json`, `invalid_ids`.

Why 12 bytes: 16 would be safer than needed and cost 4 bytes per message in every list sent on the
air; 8 would allow collisions once a network carried billions of messages. With 96 bits, a
collision is not expected before about 10^14 messages.

---

## 7. Amateur radio rules *(informative)*

RadioPost is designed to be used under amateur radio rules: in the US, 47 CFR Part 97. In
particular:

* nothing sent over the air is encrypted, and every encoding is published, so that anyone can
  decode any transmission (§97.113(a)(4), §97.309(a)(4));
* every transmission is made by a licensed operator's station, and every message sent by radio can
  be traced to the licensee who sent it (§97.219);
* stations under automatic control keep to the bands and segments the rules allow (§97.221).

Each specification says what it does toward these. None of this is legal advice, and other
countries' rules differ.

---

## 8. How these specifications change

These are **living documents**. Each one carries a status, a version and a change log.

### 8.1 Status

| Status | Meaning |
|---|---|
| **Draft** | Being written. Anything may change. Implement it to try it out, not to deploy. |
| **Candidate** | Complete, and being tried by at least two independent implementations. Changes only for problems those implementations find. |
| **Stable** | Deployed. Changes only as §8.3 allows. |
| **Outline** | A placeholder: the scope is known, the content is not written yet. |

### 8.2 Document versions

Each document has a version `MAJOR.MINOR.PATCH`:

* **PATCH**: wording, examples or explanations; no requirement changes.
* **MINOR**: an addition an existing implementation can ignore (a new optional key, a new error
  code, a new optional endpoint).
* **MAJOR**: a change an existing implementation cannot ignore.

While a document is a **Draft** its version stays below 1.0.0: a change to its requirements
raises MINOR, anything else PATCH. A Draft's next MINOR may break what the last one allowed.

A **Stable** document is at 1.0.0 or above, and its version moves as the list above says: a
MAJOR comes only with a new protocol version (§8.3). RP-0 to RP-6 became Stable at 1.0.0 on
2026-11-15, as radiopost.org's pilot runs them; RP-7 stays a Draft.

### 8.3 Protocol versions

The protocols themselves carry small integer versions, negotiated by the programs:

| Protocol | Where negotiated | Current |
|---|---|---|
| Session protocol (RP-3) | `HELLO` / `WELCOME` | 1 |
| Post office API (RP-5) | the URL path, `/rp/v1/` | 1 |
| Modem interface (RP-4) | `hello` | 1 |
| Credential format (RP-1) | the credential's `v` key | 1 |
| Message format (RP-2) | the message's `v` key | 1 |

Once a specification is Stable, a change that an implementation of the current protocol version
cannot ignore MUST come with a new protocol version, and programs SHOULD keep speaking the previous
version for at least a year.

### 8.4 Proposing a change

Changes are proposed as pull requests to the RadioPost repository, as described in
`CONTRIBUTING.md`. A change to a protocol must update, in the same pull request: the specification,
its change log, the affected registries (§9), and the test vectors (§8.6).

A change to a **Stable** document is announced: its pull request says so in its title, its
change-log row says what an implementation must do (nothing, for a MINOR one), and the release
notes of the programs that carry it name it.

### 8.5 Licence

The specifications are published under the Creative Commons Attribution 4.0 International licence
(CC BY 4.0). Anyone may implement them, copy them, adapt them and build on them, for any purpose,
commercial or not, without asking, as long as they credit the RadioPost project. Code in the
RadioPost repository is under the MIT licence or the Apache License 2.0, at the user's option.

### 8.6 Test vectors

The files in `vectors/` hold exact inputs and outputs for RP-1 to RP-8, made from published
test keys by a reference written for the purpose
(`tools/vectors/`, standard library only). Every implementation SHOULD check itself against
them. A change that alters any vector updates the files in the same pull request, and
`python tools/vectors/make.py --check` must pass. Where a vector and a specification disagree,
the specification is right and the reference has a bug.

---

## 9. Registries

Numbers and names that more than one specification uses are kept here. A new entry is added by
a MINOR version change of this document.

### 9.1 Specification numbers

As in §2. Numbers are never reused.

### 9.2 Signature contexts

| Context string | Signs | Defined in |
|---|---|---|
| `RadioPost-credential-v1` | A credential's payload, as COSE external data | RP-1 §4 |
| `RadioPost-session-v1` | A session statement | RP-1 §6 |
| `RadioPost-api-login-v1` | A post office API login | RP-5 §3.2 |
| `RadioPost-api-enroll-v1` | A new device's enrollment | RP-5 §6.1 |
| `RadioPost-api-gateway-v1` | A gateway's registration | RP-5 §6.4 |
| `RadioPost-api-apply-v1` | An application for an account, from a new device | RP-5 §6.7 |
| `RadioPost-device-grant-v1` | A device grant: an enrolled device's leave for a new device of its account to enroll | RP-5 §6.10 |
| `RadioPost-apply-radio-v1` | An application for an account sent by radio, from a new device | RP-3 §5.11 |
| `RadioPost-apply-code-v1` | Not signed: a code's tag, a MAC keyed with an enrollment code | RP-5 §6.11 |
| `RadioPost-held-copies-v1` | A holding post office's request for copies of recent mail | RP-5 §6.12 |
| `RadioPost-placement-v1` | A post office's placement of mail for a cut-off gateway, as COSE external data | RP-7 §4.2 |
| `RadioPost-circle-v1` | Not signed: the salt of a circle's key, made from its keyword | RP-8 §2 |
| `RadioPost-circle-id-v1` | A circle's ID, a tag under its key | RP-8 §2 |
| `RadioPost-alert-v1` | An alert's tag, under its circle's key | RP-8 §3 |

### 9.3 Error codes

One numbering is shared by the session protocol (RP-3) and the post office API (RP-5), so a code
means the same thing wherever it appears.

| Code | Name | Meaning |
|---|---|---|
| 1 | `unsupported-version` | No protocol version in common. |
| 2 | `malformed` | A message could not be decoded. |
| 3 | `credential-invalid` | The credential's format or signature is wrong. |
| 4 | `credential-expired` | The credential is past its expiry. |
| 5 | `credential-revoked` | The credential or its key has been revoked. |
| 6 | `credential-required` | The receiver does not hold the sender's credential; send it. |
| 7 | `unknown-post-office` | No key is known for the credential's post office. |
| 8 | `signature-invalid` | A signature does not verify: a session statement's, or a signed document's (§5). |
| 9 | `time-skew` | The statement's time is outside the accepted window; sign a challenge instead. |
| 10 | `not-authorized` | The account or station may not do this. |
| 11 | `too-large` | A message or request is over the limit. |
| 12 | `quota-exceeded` | A mailbox, queue or store is full. |
| 13 | `refused-by-policy` | Refused by the post office's or gateway's policy (the text says why). |
| 14 | `already-have` | The receiver already has this message. |
| 15 | `unknown-message` | No such message or serial. |
| 16 | `post-office-unreachable` | The gateway cannot reach the post office now; work goes on from its store. |
| 17 | `busy` | Try again later. |
| 18 | `timeout` | Nothing arrived in time. |
| 19 | `internal` | Something failed inside the sender of the error. |

### 9.4 Modem names

A gateway's record names the modem of each channel it listens on (RP-5 §4.4), and a forwarding
window the modem of its channel (RP-7 §5). The name says which signal a station must send to be
heard there: one modem's air interface, whatever adapter drives it (RP-4 §9).

| Name | Modem | Its adapter (informative) |
|---|---|---|
| `aether` | Aether HF | RP-4 §9.1 |
| `aether-fm` | Aether FM: Aether's air interface for FM radios | RP-4 §9.1 |
| `ardop` | ARDOP | RP-4 §9.3 |
| `ax25` | AX.25 packet | RP-4 §9.4 |
| `data2g` | Data2G 1.0 and later (0.x does not hear 1.x) | RP-4 §9.7 |
| `mercury` | Mercury, Rhizomatica's HF modem | RP-4 §9.6 |
| `tcp` | No radio: TCP adapters linked over a network | RP-4 §9.5 |
| `vara-fm` | VARA FM | RP-4 §9.2 |
| `vara-hf` | VARA HF | RP-4 §9.2 |

A name is lower case: letters, digits and `-`. A program that meets a name it does not know
ignores what carries it (RP-5 §4.4): a modem added after the program was written is not an error.

### 9.5 Broadcast types

A RadioPost broadcast (RP-4 §6) is a CBOR map whose key 0 says what kind it is. A program drops a
broadcast whose key 0 it does not know, without a word: it may be another program's, or a kind
added after it was written.

| Key 0 | Kind | Defined in |
|---|---|---|
| 1 | An alert | RP-8 §3 |
| 2 | An alert, or a report for one station, heard | RP-8 §5 |
| 3 | An alert seen | RP-8 §5 |
| 4 | A reply to an alert | RP-8 §5 |
| 5 | A report: a form, such as a position report (wishlist W33) | RP-8 §3 |

Bulletins (wishlist W34) would take the next number.

### 9.6 Antenna kinds

A gateway's record may say, for each channel, what kind of antenna it transmits and receives on
(RP-5 §4.4, a channel's `station`). The kind is a name from this list, so that a program can take
a pattern and a typical gain for it when the record gives none.

| Name | Antenna |
|---|---|
| `vertical` | A vertical monopole or ground plane: omnidirectional, low angles |
| `dipole` | A half-wave dipole, or an inverted V |
| `yagi` | A Yagi-Uda or other beam: directional |
| `j-pole` | A J-pole or slim Jim: omnidirectional |
| `collinear` | A collinear vertical: omnidirectional, gain at low angles |
| `loop` | A loop, small or full-wave |
| `nvis` | An antenna made for near-vertical incidence: high angles, at HF |
| `whip` | A whip on a vehicle |
| `other` | Anything else |

A name is lower case: letters, digits and `-`. A program that meets a name it does not know
ignores it, as if the kind were not given: a kind added after the program was written is not an
error.

### 9.7 Gateway problems

A gateway's status report names what keeps it from working fully (RP-5 §5.9, `problems`), so
that anyone reading its post office's status list (RP-5 §4.6) can tell why it answers on fewer
channels, or none. The name is from this list.

| Name | Problem |
|---|---|
| `modem-away` | A modem it uses does not answer. It is trying to reach it again, and meanwhile does not listen on that modem's channels. |
| `outside-segment` | Its radio is on a dial where it may not answer calls by itself under its country's rules (RP-4 §8): it does not answer there. |
| `setup-error` | It stopped itself: its settings or its modem cannot work as they are set, and its operator must change them. |

A name is lower case: letters, digits and `-`, at most 32 characters. A program that meets a name
it does not know takes it as a problem all the same, and shows it by its name: a problem added
after the program was written is not an error.

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0 (§8.5). |
| 0.2.0 | 2026-11-09 | Three API signature contexts in place of one (§9.2); Draft versions stay below 1.0.0 (§8.2); test vectors (§8.6). |
| 0.2.1 | 2026-11-09 | §8.6: the vectors cover RP-4 too. |
| 0.3.0 | 2026-11-09 | Signed JSON documents are plain JWS, with no context, and how one is checked (§5); `signature-invalid` covers them (§9.3); §8.6: the vectors cover RP-5. |
| 0.3.1 | 2026-11-09 | §8.6: the vectors cover RP-6 too. |
| 0.4.0 | 2026-11-09 | The context `RadioPost-placement-v1` (§9.2); RP-7 is a draft (§2). |
| 0.4.1 | 2026-11-09 | §8.6: the vectors cover RP-7 too. |
| 0.5.0 | 2026-11-09 | Signed CBOR objects are untagged COSE_Sign1 with Ed25519 (-19), the context as external data (§5, §9.2). |
| 0.5.1 | 2026-11-09 | §6.3: the example was not base32; each ID has one text, its unused bits zero; test vectors |
| 0.6.0 | 2026-11-12 | The context `RadioPost-api-apply-v1` (§9.2), for RP-5's applications. |
| 0.7.0 | 2026-11-13 | Modem names (§9.4): the six RP-5 §4.4 listed with no registry, and `mercury` and `aether-fm` added; a program ignores a name it does not know. |
| 0.8.0 | 2026-11-15 | A callsign's base (§6.1), for RP-1 §6.3's checks (gaps G10, G12). |
| 1.0.0 | 2026-11-15 | Stable, with RP-1 to RP-6 (D41): §8.2 says how a Stable document's version moves, §8.4 that its changes are announced. |
| 1.1.0 | 2026-11-18 | RP-8, alerts (§2): HMAC-SHA256 tags and PBKDF2 keys (§5); the contexts `RadioPost-circle-v1`, `RadioPost-circle-id-v1` and `RadioPost-alert-v1` (§9.2); broadcast types (§9.5); §8.6: the vectors cover RP-8. MINOR, announced (§8.4): nothing for an implementation to do. |
| 1.2.0 | 2026-11-19 | From RadioPostKit, a second implementation (GitHub issue 3; D43). §3: a client implements RP-1 §7.1, §7.2 and §8 too, which RP-1 §5 already needed, and RP-3 §10 both ways, as the conformance tester had graded it; its MAY column names RP-5 §3 and §4. §6.1: of three parts, the base is the middle one (the length rule had made `W4/K1A/QRP`'s base `QRP`). §6.2: two addresses are one when they differ only in the case of ASCII letters, in either part (only the domain had been said, and programs compared local parts both ways). Test vectors (`statements.json`, `base_callsigns`). MINOR, announced (§8.4): a verifier that keeps the old base refuses some statements `not-authorized`, and a station that compares local parts exactly refuses a message `refused-by-policy`; nothing is taken that should not be. Implementations should take the new base and compare addresses so. |
| 1.3.0 | 2026-11-21 | §9.6: the kinds of antenna a gateway's channel may name (RP-5 1.5.0 §4.4, a channel's `station`). From choosing a gateway (the gateway selection design's §7.2). MINOR, announced (§8.4): nothing for an implementation to do. |
| 1.4.0 | 2026-11-21 | §9.7: the problems a gateway's status report may name (RP-5 1.6.0 §5.9): `modem-away`, `outside-segment`, `setup-error`; a name a program does not know is a problem all the same. For radiopost.org's gateway directory, which could say only that a gateway was registered (D45). MINOR, announced (§8.4): nothing for an implementation to do. |
| 1.5.0 | 2026-11-24 | §6.2: an address is written in lowercase, both parts: a program lowercases the ASCII letters of an address where it enters (typed, imported, read from an email, given in a setting or a request) and before it stores, signs or sends it, and shows addresses as it keeps them. Only the domain had been sent in lowercase, and a client kept `Ana@…` and `ana@…` as two addresses. A receiver keeps what it received and refuses nothing for its capitals. MINOR, announced (§8.4): nothing a conforming program sends is refused; implementations should lowercase addresses where they enter. |
| 1.6.0 | 2026-11-24 | §9.5: broadcast type 5, a report (RP-8 0.3.0 §3), for position reports and other forms sent to a circle. MINOR, announced (§8.4): a program that does not know it drops it without a word, as before. |
| 1.6.1 | 2026-11-30 | §9.5: type 2 is the `heard` to a report for one station too (RP-8 0.5.0 §5). PATCH, announced (§8.4): no number added, nothing for an implementation of RP-0 to do. |
| 1.7.0 | 2026-12-05 | §9.4: the modem name `data2g`, Data2G 1.0 and later (RP-4 1.10.0 §9.7), so that a gateway can list a channel it answers on with Data2G. MINOR, announced (§8.4): a program that does not know the name ignores the channel, as before. |
| 1.8.0 | 2026-12-14 | §9.2: the context `RadioPost-device-grant-v1`, for RP-5 1.11.0's device grants. MINOR, announced (§8.4): a program that makes or takes no grants has nothing to do. |
| 1.9.0 | 2026-12-24 | §9.2: the contexts `RadioPost-apply-radio-v1` and `RadioPost-apply-code-v1`, for enrolling by radio (RP-3 1.2.0 §5.11, RP-5 1.12.0 §6.11). MINOR, announced (§8.4): a program that takes no applications by radio has nothing to do. |
| 1.10.0 | 2026-12-25 | §9.2: the context `RadioPost-held-copies-v1`, for copies of recent mail held at another post office (RP-5 1.15.0 §6.12). MINOR, announced (§8.4): a program that takes no part has nothing to do. |
| 1.10.1 | 2026-12-26 | §9.4: `aether-fm` no longer says "in design": Aether FM is in public beta. PATCH: wording only. |
