# RadioPost: a new post office key, and a stolen one

| | |
|---|---|
| **Status** | Accepted (the author, 2026-12-24, Phase 2 of the post office resilience plan); being built |
| **Version** | 0.1.0 |
| **Updated** | 2026-12-24 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [RP-1](../../spec/rp-0001-identity.md) §5, §7.2 to §7.5, §8; [RP-5](../../spec/rp-0005-post-office-api.md) §4.1, §4.2 |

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

## 3. Still to build

* **The client follows its post office's keys** (K2): at each contact it reads DNS and the info
  document signed by a key from DNS, adds the keys listed, drops keys no longer listed or revoked,
  and keeps what it holds when DNS cannot be reached. RP-1 §7.3 gains a paragraph for clients.
* **A conformance case** (K4): a gateway shown a credential signed by a revoked key refuses it.
  Gateways honour `kids` already (`gateway/src/keys.rs`).
* **Enrolling again without a code** (K3). This changes what the post office trusts, so it waits on
  a branch with a recommendation for the author.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-24 | First version: the criteria, and the post office's side built (`radiopost-po key`, former and revoked keys, `check`). |
