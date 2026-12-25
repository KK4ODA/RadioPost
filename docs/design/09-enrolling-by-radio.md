# RadioPost: enrolling by radio

| | |
|---|---|
| **Status** | Accepted and built (RadioPost 0.1.0-beta.81) |
| **Version** | 0.4.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [RP-1](../../spec/rp-0001-identity.md) §7; [RP-3](../../spec/rp-0003-session.md) §4, §5; [RP-5](../../spec/rp-0005-post-office-api.md) §6.1, §6.7, §7.3, §7.5; the off-grid post office proposal (2026-12-24) |

A licensed amateur with no account and no Internet enrolls with a RadioPost post office over the
air: their client calls a gateway, sends an application, and takes its credential back, in the
same call when the operator gave them a code and on a later call when the operator decides. The
author kept it on 2026-12-24 as the main way to enroll at an off-grid station.

The work is three MINOR changes, each announced under RP-0 §8.4: RP-1 1.4.0 gains a key
fingerprint (§2), RP-3 1.2.0 gains two PDUs (§3), RP-5 1.12.0 gains one gateway endpoint and a
code proven by a tag (§4). The session protocol stays at version 1: a gateway that does not know
the new PDUs answers the first one `ERROR` `malformed`, as RP-3 §2 already requires, and the
client tells its user that this gateway does not take applications by radio.

---

## 1. What has to hold

* **Nothing on the air is secret.** The application carries a public key and a signature; the
  credential that comes back is signed. A listener learns who applied and nothing that lets them
  enroll in the applicant's place.
* **The applicant's private key never leaves their device.** The post office issues the
  credential for the key the application names and was signed with.
* **The applicant gets the post office's true key.** Off the Internet there is no DNS (RP-1
  §7.1), so the gateway hands the key over and the client shows its fingerprint for the user to
  compare with the station's card, its web page or the operator's voice before trusting it.
* **A code is never sent.** A code heard on the air would let the listener enroll their own key
  first. The application proves the code with a tag over the applicant's own key.

## 2. RP-1: the fingerprint of a key

A new §7.6, *Checking a key by hand*:

> A key's **fingerprint** is the first 8 bytes of SHA-256 of its 32-byte public key, written as
> 16 lowercase hexadecimal digits in four groups of four: `3f9a 1c22 7b10 e4d5`. Its first two
> groups are the key's ID (RP-0 §5). A client that takes a post office's key from anything other
> than DNS or an info document signed by a key from DNS (RP-1 §7.2), such as a gateway's answer
> to an application (the new RP-3 `APPLIED`), SHOULD show the fingerprint and keep the key only once its user
> has compared it with one the post office published another way. A key so kept is trusted as one
> from DNS.

64 bits is what an attacker must match to pass a false key off as the true one; making a key whose
fingerprint matches a given one takes about 2^64 tries.

## 3. RP-3 1.2.0: an applicant's session

Two PDU types join §4:

| Type | Name | Sent by | Section |
|---|---|---|---|
| 12 | `APPLY` | Caller, as its first PDU | §5.11 |
| 13 | `APPLIED` | Called | §5.12 |

### 3.1 APPLY

A caller with no credential sends `APPLY` in place of `HELLO`, as its first PDU. It carries a new
application, or asks after one sent earlier.

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `versions` | [uint, uint] | yes | As in `HELLO`. |
| 2 | `gateway` | text | yes | The callsign of the station called. |
| 3 | `as` | text | yes | The caller's callsign as on the air. |
| 4 | `address` | text | for a new one | The account asked for, as RP-5 §6.7's `address`. |
| 5 | `operator` | text | for a new one | The applicant's base callsign, as RP-5 §6.7's `operator`. |
| 6 | `name` | text | for a new one without a tag | As RP-5 §6.7's `name`. |
| 7 | `device` | bstr .size 32 | for a new one | The device's public key. |
| 8 | `signature` | bstr .size 64 | for a new one | The device key's signature (below). |
| 9 | `tag` | bstr .size 16 | no | Proof of an enrollment code (§4.2). |
| 10 | `application` | bstr .size 16 | to ask after one | An application's ID, as the gateway gave it. |

**The signature**, with context `RadioPost-apply-radio-v1`, is over the UTF-8 bytes of
`address`, a line feed, `operator`, a line feed and `gateway`. Asking after an application needs
only its ID, as over the Internet: the ID is heard on the air, and a credential heard is no use
without the device's private key. It proves the caller
holds the key, and ties the application to the gateway that relays it (an online application
signs the post office's base URL instead, which an applicant off the Internet does not know).

The called station answers `APPLY` with `APPLIED` or `ERROR`, and the caller hangs up (§8).

### 3.2 APPLIED

| Key | Name | Type | Req. | Meaning |
|---|---|---|---|---|
| 1 | `status` | uint | yes | 0 `pending`, 1 `approved`, 2 `declined`, 3 `postcard`, as RP-5 §6.7. |
| 2 | `application` | bstr .size 16 | yes | The application's ID. |
| 3 | `expires` | uint | when `pending` | When the post office forgets it. |
| 4 | `credential` | bstr | when `approved` | The applicant's credential (RP-1 §4). |
| 5 | `text` | text | no | For the applicant: why it was declined, or what to do next. |
| 6 | `keys` | array of bstr .size 32 | yes | The post office's current public keys, as the gateway holds them (RP-1 §7.3). |
| 7 | `api` | text | no | The post office's base URL, for the client's use when it reaches it. |
| 8 | `time` | uint | yes | The gateway's clock. |

The client checks the credential against `keys` (RP-1 §5), shows the fingerprint (§2) and
stores the credential once the user has accepted the key. It then calls with `HELLO` as any
enrolled client does.

**What a gateway refuses**, with `ERROR`: an application for a post office it does not serve
(`refused-by-policy`), one it cannot pass on now (`post-office-unreachable`), and more than four
new applications an hour from one base callsign (`busy`). The post office's own refusals reach
the caller with their codes (`already-have`, `signature-invalid`, `refused-by-policy`).

### 3.3 Sizes *(informative)*

Measured from `vectors/applications-radio.json`, with framing: `APPLY` 168 bytes (175 with a
code's tag and no name, 45 asking after one), `APPLIED` 106 pending and 267 approved with the
credential and one key. On Aether's slowest rungs (36
bit/s) each way takes under a minute; on a fair 500 Hz path (100 to 400 bit/s) under 20 seconds.

## 4. RP-5 1.12.0: the gateway relays it

### 4.1 `POST /radio-applications`

With a gateway token (§3). The body is `APPLY`'s members as JSON (`address`, `operator`, `name`,
`device`, `signature`, `tag`, base64url for bytes), with `as` and no `contact`. The post office
checks them as §6.7 does, in its order, with three differences:

1. The signature is `APPLY`'s, over the gateway's callsign from the token's credential.
2. `contact` is not required.
3. With a `tag` that proves a code (§4.2), it approves at once, as an enrollment with that code
   would (§6.1), and answers `approved` with the credential, whether or not applications are open.
   Without one, applications must be open (§4.1, `applications`).

It answers as §6.7 does (`202`, `pending` or `approved`). `GET /applications/{id}` serves an
application made this way as any other, and §7.3's operators see it there with `"by_radio":
"<gateway callsign>"`.

### 4.2 The code's tag

The tag is the first 16 bytes of HMAC-SHA256 keyed with the code (its UTF-8 bytes, uppercase, the
hyphen kept) over the `RadioPost-apply-code-v1` context, the device key, `address`, a line feed and
`operator`.

**A code whose tag appears in any application is used**, whatever becomes of that application.
The tag is heard on the air with the device key and the address, so a listener with a fast
computer could find an 8-character code from it offline. Spending the code at the first sight of
its tag leaves them nothing to use it for.

## 5. What is not changed

* Online applications (`POST /applications`) and enrollment by code or grant over the Internet.
* `HELLO`, `WELCOME` and every session that follows enrollment.
* The credential format and its lifetime.

## 6. What building it takes, once approved

The reference (`tools/vectors/rpref/`) and new vectors for `APPLY`, `APPLIED`, the tag and the
endpoint; the core library's PDUs; the gateway engine and both upstreams (in-process and HTTPS);
the post office's endpoint; the client's **By radio, through a station** in Getting started (built under that name; the user's manual §5.6),
with the fingerprint check; conformance tests G-xx and P-xx; the manual and the off-grid guide.

## 7. Pass criteria, set before building

Each holds before the step ships; a step that fails one does not ship until it is explained.

* **V1, the vectors.** `vectors/applications-radio.json` is generated by `make.py`, every case's
  verdict written out in `confirm` from this text, and `make.py --check` passes. A fault planted
  in a scratch copy of the reference stops `make.py`.
* **V2, the port.** The core library encodes and decodes every `APPLY` and `APPLIED` of the
  vectors byte for byte, computes each fingerprint and tag, and checks each signature; the post
  office answers every `/radio-applications` exchange exactly.
* **E1, end to end.** Over the loopback channel, against a gateway with its post office in the
  same process: a new client with a code is enrolled in one call; one without a code is `pending`,
  the operator approves, and a second call brings the credential; each then sends and picks up
  mail in an ordinary session.
* **E2, an older gateway.** A gateway without these PDUs answers `ERROR` `malformed`, and the
  client tells its user in plain words that this gateway does not take applications by radio.
* **S1, the code.** A tag replayed with another device key is refused; a code is spent at the
  first application that shows its tag, even one refused for another reason.
* **S2, the key.** The client stores no credential and trusts no key until its user has accepted
  the fingerprint, and Setup shows a key accepted without the check as such.
* **Sizes.** RP-3 §11 gives `APPLY` and `APPLIED` sizes measured from the vectors, not
  estimated.

Not claimed by these: anything on the air. The first on-air enrollment is the author's test.

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-12-24 | First draft, for the author's approval. |
| 0.2.0 | 2026-12-24 | Approved as drafted; §7, the pass criteria, set before building. |
| 0.3.0 | 2026-12-24 | Written into RP-0 1.9.0, RP-1 1.4.0 §7.6, RP-3 1.2.0 §5.11–§5.12 and RP-5 1.12.0 §6.11, with `vectors/applications-radio.json` (V1 met: verdicts written out, `--check` passes, two planted faults stop `make.py`). Asking after an application needs only its ID; sizes measured; a radio application carries no contact, and `name` only without a tag. |
| 0.4.0 | 2026-12-25 | Status: built, in RadioPost 0.1.0-beta.81. §6 names the Getting started choice as built, **By radio, through a station**. Tried in automated tests only, not yet on the air. |
