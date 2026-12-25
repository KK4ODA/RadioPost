# RadioPost: a new post office key, and a stolen one

| | |
|---|---|
| **Status** | Accepted (the author, 2026-12-24, Phase 2 of the post office resilience plan); built |
| **Version** | 0.5.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [RP-1](../../spec/rp-0001-identity.md) §5, §7.2 to §7.5, §8; [RP-5](../../spec/rp-0005-post-office-api.md) §3.2, §4.1, §4.2, §6.2 |

A post office replaces its signing key when someone may hold a copy, and revokes the old key when
it was stolen. RP-1 §7.4 and §8 have said how since 1.0.0; until this work the post office could do
neither: it signed with one key, its info document listed that key alone, and its revocation list's
`kids` was always empty. Clients take their post office's keys from DNS once and never again, so a
new key leaves them unable to check its documents.

## 1. What has to hold

The resilience plan's pass criteria for Phase 2, numbered here:

* **K1.** After a rotation on a test post office, gateways refuse a credential signed by the old key
  within one key refresh (6 hours), once the key is revoked.
* **K2.** A client that goes online learns the new key at that contact and goes on working.
* **K3.** Users whose credentials the stolen key signed get new ones without typing a code.
* **K4.** The conformance tester has a case for each.

A rotation with no theft must change nothing for anyone: the old key stays listed, and what it
signed stays good, until the last of its credentials has expired (RP-1 §7.4).

## 2. The post office (built)

`key.hex` stays the key the post office signs with. A key replaced goes into the settings'
`info.former_keys` with its public half and its dates only: nothing is signed with it again, so its
private half is not kept. It is listed in DNS and the info document until `not_after`, set to the
replacement time plus the longest a credential lasts (90 days, `office::CREDENTIAL_S`). A key revoked
goes into `info.revoked_keys` by its ID: the info document and `dns` stop listing it, and the
revocation list's `kids` names it.

A revoked key stays among the post office's own keys in its trust. RP-1 §5 checks the signature
before the revocation list, so a key dropped from trust would make its credentials
`credential-invalid`; kept, they are `credential-revoked`, which is what happened to them. Other post
offices and gateways drop the key once they fetch again, and say `credential-invalid`.

The operator replaces and revokes through the operator's port (`POST /keys`, `radiopost-po key
--new` and `--revoke KID`). The service writes `config.json` first and `key.hex` second, through a
temporary file and a rename, then signs with the new key and rebuilds its trust: no restart, and a
crash between the two writes leaves the old key signing with the new one already listed. `--revoke`
refuses the key that signs. `radiopost-po check` fails while a revoked key is still published in
DNS. The server guide's chapter 12 has the steps.

The key is in every backup and the standby's hourly copy, so a new key reaches both within a day
and within an hour.

Tested: `keys.rs` (the settings' rules) and `tests/keys.rs`, two post offices in one process: a key
replaced is listed beside the new one, the old credential logs in at both, a credential issued after
signs with the new key, a restart keeps it all, and after the revoke the old credential is refused
at home at once and at the other post office once it fetches. Each assertion on the lists was seen
to fail with its rule taken out.

## 3. The client's side, as built

RP-1 1.5.0 §7.3. At each contact with its own post office (enrolment, the hourly renewal, a refresh
of the gateway list) the client (`online::trust_post_office`, `follow`) reads the DNS keys and the
info document. `credential::followed_keys` decides with no I/O: with DNS, the DNS keys plus those an
info document signed by one of them adds, with the document's validity; without DNS, only a
document signed by a held key changes anything, and failing that the key that signed the home's
current credential anchors it (`anchored_keys`), so the new key is followed once a renewal brings a
credential it signed. The result replaces what `trust.json` holds for the domain. A key added with
`radiopost trust` or Setup is marked `pinned` and never replaced. Tested in
`tests/online.rs`: a home enrolled before a new key fails the new-key-signed gateway list, renews,
holds both keys and checks the list, and after the revoke holds only the new key. With the follow
taken out the test fails.

## 4. The conformance case, as built

G-12 (K4, [the conformance tester](01-conformance.md)) shows a gateway a credential signed by a
revoked key. Online, the post office refuses it `credential-revoked`, and the same account's
credential from the new key is welcomed. Cut off, the gateway refuses it with what it kept. A
gateway that found its post office's keys in DNS while DNS still named the old key holds the key
and the revocation list, so it says `credential-revoked`. One that took the keys from the info
document, which lists no revoked key, no longer holds the key, so it says `credential-invalid`
(RP-1 §5 step 3). The tester's own gateway is the second kind: in conformance mode it reaches the
test post office by a plain `http://` URL, which RP-1 §7.1 ignores in DNS. G-12 fails on two
planted faults: a post office that ignores a revoked key's ID, and a gateway that keeps the key
but not the revocation list.

## 5. Enrolling again without a code (K3), built

This changes what a post office trusts, so it waited for the author, who approved it on
2026-12-25. RP-5 1.13.0 §3.2 has the rule.

**What it must do.** After the operators replace a stolen key and revoke it, every user whose
credential the stolen key signed gets a credential signed by the new key without a code, and
nobody else gets one:

* **R1.** A credential the post office issued with the revoked key renews, through the device's own
  login, once, with no operator.
* **R2.** A credential the revoked key signed that the post office never issued (the thief's) is
  refused, and so is one changed in any field: serial, address, callsign, device key, flags, or
  expiry.
* **R3.** A credential of a revoked device, or a revoked serial, is refused, whichever key signed it.
* **R4.** The token such a login gives serves renewal alone.
* **R5.** A client renews by itself within the hour, not in its credential's last month.

**How it is built.** The post office already keeps a record of every credential it issued
(`state.credentials`, RP-5 §7.4). At `POST /auth/token`, a credential refused as revoked because its
key is in the post office's own `kids` is checked again without that key revoked, and taken when
the record of its serial names the same address, callsign, device key, flags and expiry
(`PostOffice::renewable`). The device's login signature is checked as for any
login. The token carries `renew_only`, and every request but `POST /credentials` is answered
`credential-revoked`. The client (`renewal::key_withdrawn`) renews when its post office no longer
lists the key that signed its credential among the keys it follows, or its revocation list names
it; the revocation list is read unchecked there, since the new key signed it and the worst a false
one does is a renewal early. The panel's hourly round follows the keys first, then renews.

**Why the record and the device's signature are enough.** A thief with the stolen key alone makes
credentials that are in no record (R2). A thief who also took `state.json` has the records but not
the devices' private keys, and every login is signed by the device. A server broken into is not
trusted with its own state: the operators restore a backup made before the break-in, then replace
and revoke the key (the server guide's *A stolen key*), so a record the intruder added is gone.

**Tested.** `postoffice/tests/keys.rs`: R1, R2 (a serial not issued, another device key), R3 (the
device revoked), R4 (`GET /settings` refused), and the renewed credential signed by the new key.
A planted fault that skips the record check fails it. `app/client/tests/online.rs`
`a_home_renews_at_once_when_its_post_office_revokes_the_key_that_signed_it`: R5 with no DNS (the
revocation list names the key), the home holding only the new key after, the gateway list checked.
A planted fault that refuses the renewal fails it.

**Not done.**

* **By radio.** A gateway passes a user's credential to the post office, which refuses it
  (`credential-revoked`); the user renews once over the Internet. Renewal by radio for such a
  credential would let a gateway's session carry a renewal-only login: left out until asked for.
* **Test vectors.** `rpref/po.py` and `vectors/api-account.json` have no case for it yet; they are
  owed with the merge.
* **The tester.** G-12 checks only that such a credential is refused at a gateway; a client test
  for R5 in conformance mode is owed with the merge.

**Recommendation.** Merge it. The other way is to email a code to every account (`codes --all`,
not built): each user types it, and a user away from email is cut off. This way costs the users
nothing, and trusts nothing the post office did not already hold: its own record and the devices'
signatures.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-24 | First version: the criteria, and the post office's side built (`radiopost-po key`, former and revoked keys, `check`). |
| 0.2.0 | 2026-12-25 | §3: the client follows its post office's keys (K2), RP-1 1.5.0 §7.3. |
| 0.3.0 | 2026-12-25 | §4: the conformance case G-12 (K4). |
| 0.4.0 | 2026-12-25 | §5: renewal after a revoked key (K3), RP-5 1.13.0 §3.2, built on a branch awaiting the author. |
| 0.5.0 | 2026-12-25 | Status: built. §5 (K3) approved by the author and merged on 2026-12-25. |
