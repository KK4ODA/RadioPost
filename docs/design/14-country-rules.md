# RadioPost: country rules from files, and safe mode where there is none

| | |
|---|---|
| **Status** | Accepted and built (the author's choices of 2026-12-25) |
| **Version** | 0.2.0 |
| **Updated** | 2026-12-25 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [RP-6](../../spec/rp-0006-email.md) §5.1; [RP-7](../../spec/rp-0007-forwarding.md) §5.1; Aether's [ADR-0167](https://github.com/KK4ODA/aether-hf/blob/master/docs/adr/0167-country-rules-files.md) |

RadioPost knows one country's rules, written into its code: which stations a US gateway may hand
third-party mail to (`radiopost::thirdparty`, RP-6 §5.1's table) and where a US gateway may run
unattended (`radiopost::forwarding::segments`, RP-7 §5.1). A gateway anywhere else hands Internet
mail to nobody and may answer, publish a window or call unattended nowhere, and its Setup does not
say why. This design takes both tables from the rules files Aether keeps (ADR-0167), adds safe
mode where no file exists, and shows the operator what the station may do.

## 1. Pass criteria

* **C1.** With the US file, every vector and test that touches third-party mail or segments gives
  the same answer as today's code.
* **C2.** A gateway whose country has a file hands third-party mail by that file's `third_party`
  block and judges its windows and answering dials by its `automatic` block.
* **C3.** A gateway whose country has no file hands third-party mail to nobody and runs nothing
  unattended, and its Setup says so in plain words: *No rules file for <country>: safe mode. This
  gateway hands no Internet mail over the air and runs nothing unattended.*
* **C4.** A draft file works fully, and every place that shows the country shows *Draft: not yet
  checked by a local ham*.
* **C5.** RadioPost's copies of the files are byte-identical to Aether's `master`; CI fails
  otherwise.

## 2. The files

The files are Aether's (`core/aetherd/data/regulatory/*.json`, ADR-0167 §2.1). RadioPost carries
copies in `core/radiopost/rules/`, compiled in, and `tools/rules_sync.py` copies them (`--check`
in CI compares with Aether's `master` over HTTPS). RadioPost reads three blocks and ignores the
rest:

* `check`: `status` (`draft` or `checked`) and `checked_by`;
* `automatic`: `allowed` (`segments`, `data` or `none`) and `segments`; for `data`, the file's
  `data_segments`;
* `third_party`: `allowed` (`none`, `arrangements` or `any`), `own_prefixes` and `arrangements`.

`radiopost::rules` reads them once (`Rules::for_country("GB")`, `Rules::all`). `thirdparty::may_hand`,
`forwarding::segments` and `forwarding::window_allowed` keep their country code and read the rules
inside, so no caller changed. A country with no file gets `Rules::safe(country)`: no third-party
mail, no segments. The automatic segments are the file's `automatic.segments` within its
`data_segments`, or every data segment for `data`, less `automatic.excluded_bands`.

A gateway's `country` stays its ISO 3166-1 code. `UK`, which is not one, reads as `GB`.

## 3. Specification changes

* **RP-6 §5.1** (Stable, MINOR): the table of each country is its rules file's `third_party`
  block; the US table moves there unchanged. The sentence that a gateway with no table hands
  third-party mail to its own country's stations "as its operator enters its prefixes" describes
  nothing built and goes: with no file it hands none.
* **RP-7 §5.1** (Draft): the segments open to unattended forwarding are the file's `automatic`
  block.

## 4. Setup

RadioPost Gateway's Setup keeps **Country** as two letters, with the countries that have a file
offered as the operator types; any other code is safe mode. Below it, the box *What this gateway
may do*, for the code typed: the file's name and regulator, whether a local ham checked it, whom
it may hand Internet mail to, and where it may run unattended; or C3's sentence.
The client shows nothing new: what a client may send is Aether's to judge.

## 5. The server guide

The server guide gains two short sections for a post office outside the United States:

* **A regulator checklist**: questions to settle with the national regulator or society before
  the post office passes Internet mail to radio (third-party traffic, unattended stations,
  identification, keeping records), each with where the rules file answers it;
* **A GDPR note** for a post office in the European Union or the United Kingdom: the post office
  holds names, addresses and mail, so it needs a lawful basis, a privacy notice, a retention rule
  and a way to answer a request for a person's data. The note points to the regulator's guidance;
  it is not legal advice.

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.1.0 | 2026-12-25 | Proposed: the tables from the rules files, safe mode, Setup's box, the server guide's two sections. |
| 0.2.0 | 2026-12-25 | Built: the functions keep their country code and read the rules inside; Setup's Country stays two letters, the countries with a file offered as the operator types. RP-6 1.8.0, RP-7 0.15.0. |
