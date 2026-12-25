# RP-1: Identity

| | |
|---|---|
| **Status** | Stable |
| **Version** | 1.6.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Depends on** | RP-0 |

How RadioPost knows who is who: accounts, the keys of devices and post offices, the credential a
post office issues, the statement a client signs at the start of a session, how a post office
publishes its keys, and how credentials are revoked. Requirement words, CBOR rules, Ed25519 and the
signature contexts are those of RP-0.

The design goal: **a gateway can check any user of any post office it knows, with no Internet
connection**, and no server ever holds a user's secret.

---

## 1. Accounts *(informative)*

A post office holds **accounts**. Each has an address (`facundo@radiopost.org`). There are three
kinds:

* **Personal**: owned by one licensed amateur.
* **Role**: `shelter3@`, `eoc@`. Owned by a licensed trustee, who authorises the licensed operators
  that may use it.
* **Email only**: a member who does not transmit. They use ordinary mail programs (RP-6) and hold no
  credential.

How a post office creates accounts and checks a licence is its own business. It SHOULD check that
the operator holds the callsign it puts in a credential, for example with an ARRL Logbook of the
World certificate or by the sysop's own check.

---

## 2. Keys

| Key | Held by | Purpose |
|---|---|---|
| **Device key** | Each client device or gateway, generated there | Signs session statements (§6) and API logins (RP-5 §3). The private half never leaves the device. |
| **Post office key** | The post office | Signs credentials (§4) and the post office's published documents (§7). |

All are Ed25519 keys (RP-0 §5). A post office MAY hold several keys at once, to rotate them (§7.4).

---

## 3. Who a credential can describe

A credential binds together:

* an **address** (the account);
* an **operator callsign** (the licensee who uses this device for this account);
* a **device key**;
* what the holder may do (**flags**);
* a validity period.

A role mailbox has one credential per authorised operator, each with that operator's callsign and
device key. A gateway has a credential too, with the `gateway` flag, its station callsign as the
operator, and its operator's account as the address.

---

## 4. The credential

### 4.1 Format

A credential is a COSE_Sign1 signed by the post office (RP-0 §5), untagged:

```
credential = [ protected, {}, payload, signature ]
protected  = bstr .cbor { 1: -19, 4: kid }   ; Ed25519; the ID of the post office key that signed
payload    = bstr .cbor credential-body
signature  = bstr .size 64
```

`credential-body` is a CBOR map:

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `v` | uint | Format version: 1. |
| 2 | `serial` | uint | Unique among the credentials this post office has issued. |
| 3 | `address` | text | The account (RP-0 §6.2). |
| 4 | `operator` | text | The operator's callsign (RP-0 §6.1). |
| 5 | `device` | bstr .size 32 | The device's Ed25519 public key. |
| 6 | `issued` | uint | Time of issue. |
| 7 | `expires` | uint | The credential is not valid at or after this time. |
| 8 | — | — | Not used: the key's ID is in the protected header. |
| 9 | `flags` | uint | Bits: 1 `send` (may send mail), 2 `receive` (may pick up mail), 4 `role` (a role mailbox), 8 `gateway` (may act as a gateway: relay sessions and forward mail). |

The signature is the post office key's, over COSE's `Sig_structure` with the context
`RadioPost-credential-v1` as external data (RP-0 §5): the `protected` and `payload` bytes as they
are, not re-encoded.

A credential is 161 to 169 bytes in the test vectors.

### 4.2 Lifetime

A post office SHOULD issue credentials valid for no more than **90 days**. A client renews its
credential whenever it can reach its post office, by the Internet (RP-5 §6) or during a radio
session (RP-3 §5.8). Short lifetimes bound how long a revoked credential can still be accepted by
a gateway that has been offline (§8).

### 4.3 The credential hash

Where a credential is referred to rather than sent, it is identified by the first 8 bytes of
SHA-256 of the whole credential (the COSE_Sign1 array's encoding). Gateways index the credentials they hold by it.

---

## 5. Verifying a credential

A verifier (a gateway, a post office, a client checking a gateway) MUST check, in order, and reject
the credential at the first failure:

1. It decodes as §4.1, a COSE_Sign1 in RP-0 §5's form, and `v` is a version it supports.
   Otherwise `credential-invalid`.
2. The address's domain names a post office whose keys the verifier holds (§7). Otherwise
   `unknown-post-office`.
3. One of that post office's keys has the protected header's `kid`, is in its validity period at
   `issued`, and its signature verifies (RP-0 §5). Otherwise `credential-invalid`. A key's
   validity period is the one its info document gives (`not_before`, `not_after`, §7.2); a key
   known only from DNS has none, and is taken as valid.
4. The verifier's clock is before `expires`, and not more than 600 seconds before `issued`.
   Otherwise `credential-expired` (or `credential-invalid` for a future `issued`).
5. The `serial`, and the header's `kid`, are not in the post office's revocation list the verifier holds
   (§8). Otherwise `credential-revoked`.
6. The flags allow what is being asked. Otherwise `not-authorized`.

A verifier that is offline uses the keys and revocation list it last fetched.

---

## 6. The session statement

At the start of each session (RP-3) the client proves who it is by signing a **session
statement** with its device key. The same statement later proves, to the post office and to anyone
who carries the messages onward, that this account sent these messages through this gateway.

### 6.1 Format

A CBOR map:

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `address` | text | The account. |
| 2 | `operator` | text | The operator's callsign, as on the air. |
| 3 | `gateway` | text | The callsign of the gateway called; in a statement by the station called, the caller's (§6.5). |
| 4 | `time` | uint | The client's clock when it built the statement. Absent in challenge form. |
| 5 | `nonce` | bstr .size 8 | Random. Absent in challenge form. |
| 6 | `messages` | array of bstr .size 12 | The content IDs of every message the client offers in this session, in the order offered. May be empty. |
| 7 | `challenge` | bstr .size 16 | The gateway's challenge. Present only in challenge form. |

There are two forms:

* **Time form** (keys 4 and 5): built before the session starts and sent in the client's first
  transmission. Needs the two clocks to agree within the window of §6.3.
* **Challenge form** (key 7): used when the gateway asks for it, because the clocks disagree or the
  first transmission was unsigned.

### 6.2 Signature

The device key's Ed25519 signature with context `RadioPost-session-v1` over the statement's
deterministic CBOR encoding (RP-0 §4.1).

A statement and its signature are carried on the air in pieces (RP-3 §5.1); the receiver rebuilds
the map from them and checks the signature over the rebuilt encoding.

### 6.3 Verifying a statement

A verifier MUST check, in this order, and stop at the first failure:

1. The credential, by §5, with the flags `send` if `messages` is not empty, and `receive` if mail
   is to be handed over. Otherwise the error §5 gives.
2. `address` is the credential's, the same address by RP-0 §6.2 (so one written in lowercase
   stands under a credential issued with capitals), and `operator` shares its base with the
   credential's (RP-0 §6.1): a station on the air as `VE3/KK4ODA/P` or `KK4ODA-7` signs with that
   callsign under a credential for `KK4ODA`. Otherwise `not-authorized`.
3. `gateway` names the verifier, when the verifier is the station the statement names: a gateway
   called checks that it is its own callsign exactly, since callers choose a gateway by that name
   (RP-5 §4.4); a client, called (RP-3 §10) or the caller in §6.5, checks that it shares its base
   with its own, so a client answers under any SSID or portable form of its callsign. Otherwise
   `not-authorized`.
4. The signature, with the credential's device key. Otherwise `signature-invalid`.
5. In time form: `time` is within **600 seconds** of the verifier's clock (600 is within), and the
   pair (`address`, `nonce`) has not been seen in the last 1 200 seconds; the gateway keeps a replay
   cache for that long. Otherwise `time-skew`: the gateway asks for a challenge (RP-3 §5.2).
6. In challenge form: `challenge` is the one the verifier issued for this session. Otherwise
   `signature-invalid`: a signature over another challenge is a signature over another statement.

A post office verifying a statement relayed later (RP-5 §5.6, §6.6) checks 1, 2 and 4, and checks
`time` against the reported session time instead of its own clock. A challenge-form statement
relayed later holds no `time`: the station called issued its challenge and checked it by step 6,
and the post office takes it so (RP-5 §6.6). A post office opening a
session for a gateway (RP-5 §5.2) takes a challenge-form statement's challenge as the gateway's
own, which the gateway checked by step 6, and only once.

Test vectors: `vectors/credentials.json` (§4, §5) and `vectors/statements.json` (§6.1–§6.3,
§6.5).

### 6.4 Proof of submission

When a message enters RadioPost by radio, the gateway keeps its **proof**: the sender's
credential, the statement, the statement's signature, and the session's start time. When the
station called asked for a challenge (RP-3 §5.3), the statement is the one in challenge form, with
the `AUTH` signature, on both sides: the caller keeps that one as its own proof too, not its
`HELLO`'s. Anyone holding
the message and its proof can check that the account in the statement sent it, because the
statement lists the message's content ID and the content ID is a hash of the message (RP-2 §3).
Gateways pass the proof on with the message (RP-5 §5.4, RP-7) so that a forwarding station can
carry a message but never alter it or forge its sender.

### 6.5 A statement by the station called

In a station-to-station session (RP-3 §10) the station called is a client too, and it proves
itself to the caller with a statement of its own, in time form:

| Key | Holds |
|---|---|
| `address`, `operator` | Its own, as in its credential. |
| `gateway` | The caller's callsign (`HELLO` `operator`): the station it answers. |
| `time` | Its clock (`WELCOME` `time`). |
| `nonce` | The caller's nonce (`HELLO` `nonce`), not a new one. |
| `messages` | The content IDs of the messages it lists in `waiting`, in that order. |

It signs the statement as in §6.2. The caller verifies it by §6.3, steps 1 to 4, as the station
step 3 names; then, in place of steps 5 and 6, it checks that `nonce` is the nonce it sent.
Otherwise `signature-invalid`. The clocks are not compared: the caller's own nonce, new for this
session, shows that the statement was made for it. The statement and its signature are the proof
(§6.4) of the messages the caller receives.

---

## 7. How a post office publishes its keys

### 7.1 DNS records

A post office publishes TXT records at `_radiopost.<domain>` for every domain it serves:

```
_radiopost.radiopost.org.  TXT  "v=RP1; t=api; url=https://po.radiopost.org/rp/v1"
_radiopost.radiopost.org.  TXT  "v=RP1; t=key; kid=3f9a1c22; p=Hk3sW…9Q="
```

| Record | Tags |
|---|---|
| `t=api` | `url`: the base URL of the post office API (RP-5). Exactly one: the same `url` twice is one record, and two records with different `url`s leave the domain with no API, as though it had none. |
| `t=key` | `kid`: the key ID in hex; `p`: the 32-byte public key in standard base64. One per current key. |

Tags are separated by `;`; spaces around a tag, its name and its value are ignored. Unknown tags
MUST be ignored. A whole record MUST be ignored when:

* its `v` is not `RP1`, or its `t` is missing or unknown;
* a tag appears more than once;
* an API record's `url` does not begin `https://`;
* a key record's `p` is not 32 bytes in base64, or its `kid` is not that key's ID (RP-0 §5).

The domain SHOULD be signed with DNSSEC, and a verifier that validates DNSSEC SHOULD use it.

Test vectors: `vectors/dns.json`.

### 7.2 The info document

`GET {api}/info` (RP-5 §4.1) returns a JWS (RP-0 §5) signed by one of the keys in DNS, whose
payload lists, among other things, every current key with its validity period:

```json
{
  "keys": [
    { "kid": "3f9a1c22", "public": "Hk3sW…9Q", "not_before": 1794268800, "not_after": 1857340800 }
  ]
}
```

A verifier MUST accept a key only if it appears in DNS **or** in an info document signed by a key
that appears in DNS. This lets a post office announce a new key before the DNS change has spread.

### 7.3 What gateways keep

A gateway SHOULD keep, for every post office it knows: its keys, its info document, and its
revocation list. It refreshes them at least every **6 hours** while online, and keeps using what it
holds while offline. It learns a post office:

* when one of its users first calls while the gateway is online (it looks up the address's domain);
* from the **post office lists** that post offices publish (RP-5 §4.3), which it merges for the
  post offices it trusts.

**Which it trusts.** Like email, RadioPost has no gatekeeper. By default a gateway trusts:

* a post office it looked up in DNS when one of that post office's users called (§7.1, §7.2);
* while offline, a post office named in the list of one it trusts that way: one hop only, so a list
  learned from a list does not count.

A gateway whose own post office does not publish its records in DNS reaches it at a URL its
operator gives. For that post office it trusts the key that signed the gateway's own credential,
fetched over HTTPS when the gateway registered (RP-5 §6.4), and the keys an info document signed by
that key adds (§7.2), as it would from DNS.

A client checks the stations it calls or is called by (RP-3 §10) with the same keys. When DNS gives
none for its own post office, it MAY do as such a gateway does: take the key that signed its own
credential from the info document at the URL it enrolled at (RP-5 §6.1), and the keys that document,
signed by that key, adds. A document fetched from elsewhere adds nothing, since its signer would
have to have signed the client's credential. This trusts no more than HTTPS to that URL gave when
the credential was issued. It covers the client's own post office only; another's keys still come
from DNS or from a key its user adds.

A client SHOULD refresh its own post office's keys at each contact with that post office over the
Internet (enrolment, renewal, the gateway list): the keys DNS gives, with the keys an info document
signed by one of them adds (§7.2), replace those it held, so it follows a new key (§7.4) and drops
a key no longer listed, a revoked one included (§8). With no keys in DNS, only an info document
signed by a key it holds, or by the key that signed its current credential, changes them; so a
client that learns its keys that way follows a new key once a renewal hands it a credential the
new key signed. When neither can be read, it keeps what it holds. A key its user added by hand is
the user's choice and is not replaced.

Its operator can block any post office, which the gateway then treats as unknown
(`unknown-post-office`), or limit the gateway to the post offices the operator names. Anyone can
set up a post office, and a dishonest one could issue credentials for callsigns its users do not
hold. Every message carries the credential of the post office that vouched for its sender (§6.4),
so such a post office is found out, and its operators' neighbours block it.

Test vectors: `vectors/dns.json`, `trust_cases`.

### 7.4 Rotating keys

To rotate, a post office adds the new key (in DNS and its info document), signs new credentials
with it, and keeps the old key listed until every credential it signed has expired. A key that is
compromised is revoked at once (§8).

### 7.5 What post offices keep

A post office **knows** another only when its operators have accepted it. For each it knows, it
keeps what a gateway keeps (§7.3): the API record and keys (§7.1, §7.2), the info document and the
revocation list, refreshed at least every **6 hours**. It takes them from the other post office's
DNS records and documents, so that a key rotated there (§7.4) is followed here, and keeps using
what it holds when a refresh fails.

Knowing another post office means:

* its credentials are checked here (§5): its gateways log in (RP-5 §2), and its users' proofs are
  checked in station-to-station reports and in email between post offices (RP-5 §6.6, RP-6 §4);
* mail from its users needs no accept-list entry, and mail that keeps its user's proof is not
  third-party mail (RP-6 §2.1, §2.2, §5.1);
* its gateways' records are read for gateway lists and copies placed ahead (RP-5 §4.4, §5.8);
* it is named in this post office's `/post-offices` (RP-5 §4.3), so the gateways and clients that
  trust this post office reach it one hop on (§7.3).

**Finding others.** A post office SHOULD keep, as **seen**, each domain with a valid API record
(§7.1) that it meets: one whose mail reaches its door, one its users write to, the domain of a
credential it is shown, and those named in the lists of the post offices it knows (RP-5 §4.3). With
each it keeps what it found: the records, whether DNSSEC signed them, the info document. Its
operators accept a seen post office, or block it so that it is not offered again. A post office
only seen is unknown (`unknown-post-office`), and its mail is ordinary email.

**Known by fingerprint.** A post office that cannot reach the other's DNS may know it by the
fingerprint of its key instead (§7.6). It then holds what it hears on the air in place of the DNS
records, until DNS confirms or stops it.

**Why an operator decides here.** A gateway trusts a post office it finds in DNS (§7.3), because
the user who called is on the air, under their own licence. Mail at the door comes from the
Internet, where anyone can publish a record. Knowing a post office takes its word that its users
are licensed, and lets their mail past the accept lists and onto the air unflagged (RP-6 §5.1). A
post office trusted from DNS alone would give that to anyone who published a record.

Test vectors: `vectors/dns.json`, `office_cases`.

### 7.6 Checking a key by hand

A station off the Internet can learn a post office's key only from what it hears, and a gateway
that answers it could give any key. So the user checks the key against a copy that came another
way: a printed card, the operator's voice on a net, a web page read at a library.

A key's **fingerprint** is the first 8 bytes of SHA-256 of the public key, written as 16 lowercase
hex digits in four groups of four:

```
fbbd 5f5c 4b59 770c
```

Its first two groups are the key's ID (RP-0 §5), so a user who knows the ID reads it at the start.
A fingerprint of 64 bits leaves a gateway no way to make a key of its own that reads the same.

A client that is given a key it found neither in DNS (§7.1) nor in an info document signed by one
(§7.2) SHOULD show its fingerprint and keep the key, and anything checked with it, only after the
user says it matches. A key kept so is trusted as one from DNS, for its own post office, until the
client reaches DNS or the info document and finds the keys there. A client that cannot show the
fingerprint MUST NOT keep the key.

**A post office known by fingerprint.** Two post offices cut off from the Internet may still know
each other (§7.5) and pass mail by radio. Their operators then exchange their keys'
fingerprints another way, and each operator types the other's, with its domain. A post office known
so:

1. holds no key for it at first, so nothing of it is checked;
2. keeps a key offered for that domain on the air only when the key's fingerprint is one
   typed, or when an info document (§7.2) signed by a key it already holds lists the key; it
   refuses every other key, and says so to its operators;
3. trusts the keys it kept as keys from DNS, for that domain alone (§7.5);
4. looks the domain up in DNS (§7.1) whenever it can, as for any post office it knows. When DNS
   lists every key it kept, and at least one key it lists has a typed fingerprint, DNS **confirms**
   them, and the domain is from then on known as by DNS. When DNS gives keys of which none matches,
   the post office MUST stop: it checks nothing with that domain's keys, and keeps no key offered
   for it, until its operators type the fingerprint again or forget the domain. It tells them so at
   once (its health check fails). A domain with no API record, or DNS not reached, changes nothing.

A post office its operators know by DNS is never also known by fingerprint: typing a fingerprint
replaces what it held for the domain.

Test vectors: `vectors/applications-radio.json`, `fingerprints`.

---

## 8. Revocation

A post office publishes a **revocation list** at `GET {api}/revocations` (RP-5 §4.2): a JWS whose
payload is

```json
{
  "issued": 1794312000,
  "next": 1794333600,
  "serials": [ 1041, 1077 ],
  "kids": [ ]
}
```

* `serials`: credentials revoked (a lost device, an operator removed from a role mailbox).
* `kids`: post office keys revoked; every credential they signed is revoked with them.
* `next`: when the list will next be updated; verifiers SHOULD fetch it again by then when online.

A serial MAY be dropped from the list once the credential it names has expired.

---

## 9. Security considerations *(informative)*

* **What a stolen device can do.** Send and pick up mail as its account until the credential is
  revoked and gateways have fetched the list, or until it expires (§4.2).
* **What a gateway can do.** It sees all traffic it carries (as does anyone listening on the air).
  It cannot forge a sender, because it does not hold the device key, and it cannot alter a message,
  because the content ID would no longer match the statement.
* **What a post office can do.** It vouches for its users. A dishonest post office could issue
  credentials for callsigns its users do not hold; gateways and other post offices trust a post
  office by choosing to keep its keys (§7.3, §7.5).
* **Replay.** A statement in time form can be replayed only within its window and only before the
  gateway's replay cache has seen it (§6.3); a challenge-form statement only in its own session; a
  statement by the station called only in the session whose nonce it carries (§6.5).

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0. |
| 0.2.0 | 2026-11-09 | Each statement check names its error, a replay answers `time-skew` (§6.3); when a DNS record is ignored (§7.1); test vectors. |
| 0.3.0 | 2026-11-09 | A statement by the station called, in a station-to-station session, over the caller's nonce (§6.5); §6.1 and §6.3 step 3 say whose callsign `gateway` holds. |
| 0.4.0 | 2026-11-09 | A credential is an untagged COSE_Sign1 (RP-0 §5): the key's ID moves from the body (key 8, now unused) to the protected header, which names Ed25519; 161 to 169 bytes (§4.1, §4.3, §5). |
| 0.5.0 | 2026-11-09 | Which post offices a gateway trusts: by DNS, or one hop of post office lists; its operator may block or limit (§7.3). |
| 0.5.1 | 2026-11-10 | §6.3: a post office opening a session takes a challenge-form statement's challenge as the gateway's, once (RP-5 0.12.0). |
| 0.6.0 | 2026-11-12 | Which post offices a post office knows (§7.5): those its operators accept, their records and documents fetched and refreshed as a gateway's are; what knowing means; others found as mail crosses and kept as seen, for the operators; why it differs from a gateway's trust. §7.3 had covered gateways only, and the door, RP-5 §2 and RP-6 §4 rested on a list each operator typed, with no key rotation followed. Test vectors (`dns.json`, `office_cases`). |
| 0.7.0 | 2026-11-15 | §6.3 steps 2 and 3 compare base callsigns (RP-0 §6.1), so a station on the air as `VE3/KK4ODA/P` or `KK4ODA-7` proves itself with its `KK4ODA` credential, and a client answers under an SSID of its callsign; a gateway called still checks its own callsign exactly (gaps G10, G12). An earlier verifier refuses such a statement `not-authorized`, so nothing is taken that should not be. |
| 1.0.0 | 2026-11-15 | Stable (D41). §7.3: the keys a gateway trusts for its own post office when its operator names it by URL (gap G20). |
| 1.1.0 | 2026-11-19 | From RadioPostKit, a second implementation (GitHub issue 4; D43). §5 step 3: a key known only from DNS has no validity period and passes; an info document's period applies to a key it lists. §6.3: a challenge-form statement relayed later, in a station-to-station report, is taken without a `time` (RP-5 1.3.0 §6.6). §6.4: after `AUTH`, the caller's proof is its challenge-form statement, on both sides. §7.1: two API records with different URLs leave a domain with no API (the Rust programs had taken whichever DNS gave first). Test vectors (`credentials.json`, `dns.json`, `direct.json`). MINOR, announced (RP-0 §8.4): a post office that does not take such a statement refuses the report, and nothing else changes. Implementations should keep the challenge-form proof and refuse two API URLs. |
| 1.2.0 | 2026-11-24 | §6.3 step 2: the statement's `address` is the credential's by RP-0 §6.2, whatever the case of its ASCII letters; it had read as exact equality, so a statement written in lowercase (RP-0 1.5.0 §6.2) under a credential issued with capitals would have been refused. Test vectors: the credential `issued-in-capitals` and a `statements.json` case. MINOR, announced (RP-0 §8.4): a verifier should compare the addresses so; nothing is taken that is not the credential's account. |
| 1.3.0 | 2026-12-14 | §7.3: a client whose DNS gives no keys for its own post office may take them from the info document at the URL it enrolled at, anchored on the key that signed its credential, as a gateway does. From the FM trial of 2026-12-14, where DNS over HTTPS failed on one computer and a station of its own post office was refused `unknown-post-office`. MINOR, announced (RP-0 §8.4): nothing on the air or in the API changes. |
| 1.4.0 | 2026-12-24 | §7.6: a key's fingerprint, and a client that keeps a key heard from a gateway only once its user has checked the fingerprint against a copy that came another way. For enrolling by radio (RP-3 1.2.0 §5.11; design `09-enrolling-by-radio.md`). Test vectors: `applications-radio.json`. MINOR, announced (RP-0 §8.4): nothing changes for a client that learns its keys from DNS. |
| 1.5.0 | 2026-12-25 | §7.3: a client refreshes its own post office's keys at each contact: it follows a new key and drops one no longer listed, a revoked key included; without DNS, a new key once a renewal hands it a credential that key signed; a key its user added by hand stays. Until now a client never replaced a key it held. For key rotation (design `11-key-rotation.md`). MINOR, announced (RP-0 §8.4): a client that does not refresh works until its post office drops the old key. |
| 1.6.0 | 2026-12-25 | §7.5, §7.6: a post office known by the fingerprint of its key, for two post offices cut off from the Internet that pass mail by radio: it keeps a key heard on the air only when the fingerprint matches or a key it holds signed it, and DNS, once reached, confirms the keys or stops the domain. MINOR, announced (RP-0 §8.4): nothing changes for a post office known by DNS. |
