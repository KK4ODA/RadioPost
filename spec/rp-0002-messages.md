# RP-2: Messages

| | |
|---|---|
| **Status** | Stable |
| **Version** | 1.6.0 |
| **Updated** | 2026-12-18 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Depends on** | RP-0 |

What a RadioPost message is, how it is encoded and compressed for the air, and how its content ID
is computed. How a message is converted to and from ordinary email is RP-6's; how it is carried is
RP-3's and RP-5's.

---

## 1. The message

A RadioPost message is a mail message cut down to what is worth radio time: addresses, a date, a
subject, plain text and attachments. It carries nothing that changes on the way, so its content ID
(§3) is the same at every station that holds it.

---

## 2. Encoding

A message is a CBOR map (RP-0 §4.1):

| Key | Name | Type | Required | Meaning |
|---|---|---|---|---|
| 1 | `v` | uint | yes | Format version: 1. |
| 2 | `from` | text | yes | The sender's address. |
| 3 | `to` | array of text | yes | Recipients. A client puts at least one address in `to` or `cc`; a message a post office makes of an email sent by `Bcc` alone has none (RP-6 §2.4). |
| 4 | `cc` | array of text | no | Copy recipients. |
| 5 | `date` | uint | yes | When the sender wrote it. |
| 6 | `subject` | text | yes | May be empty. |
| 7 | `body` | text | yes | Plain text, may be empty (RP-0 §4.3). |
| 8 | `files` | array of file | no | Attachments carried in the message. |
| 9 | `priority` | uint | no | 0 routine (default), 1 priority, 2 emergency. |
| 10 | `reply_to` | bstr .size 12 | no | The content ID of the message this answers. |
| 11 | `flags` | uint | no | Bits: 1 `trimmed` (quoted history was removed; the full text is held at the post office), 2 `held` (some attachments are held at the post office; see key 12). |
| 12 | `held` | array of held-file | no | Attachments not carried, which the recipient may ask for. |
| 13 | `form` | map | no | A filled-in form: its template's fingerprint and its values (§8). |

A **file** is a map: `1` `name` (text), `2` `type` (text, an Internet media type such as
`image/jpeg`), `3` `data` (bstr).

A **held-file** is a map: `1` `name` (text), `2` `type` (text), `3` `size` (uint, bytes), `4` `ref`
(bstr, the post office's reference for asking for it; RP-5 §5.3), and, when true, `5` `too_large`
(bool: the post office judged that it cannot travel by radio even alone, RP-6 §2.4 step 5; asking
for it is refused, so a client does not offer to). A receiver that does not know key 5 keeps it and
offers to ask, as before.

Keys 0 and 14–63 are reserved. Receivers MUST ignore keys they do not know (RP-0 §4.1) but MUST
keep them: they are part of the message and of its content ID.

**What a receiver checks.** A receiver MUST refuse as `malformed` (RP-0 §9.3) a message that lacks
a key this table requires, or that has a key it defines of another type than the table gives: a
file or held-file that is not a map holding its keys of their types, a `reply_to` that is not 12
bytes, a `form` that is not a map whose key 1 is 8 bytes and key 2 a map with integer keys (the
values are §8's, and fill their template or not). It checks nothing more: a message with no address
in `to` or `cc`, a `priority` above 2, or text not in NFC is taken as it is.

**Priority.** `priority` orders transfers (RP-3 §6) and is shown to the recipient. `2` is for
emergency traffic only, as in the operator's traffic-handling practice.

**Addresses** follow RP-0 §6.2: a sender MUST write `from`, `to` and `cc` in lowercase. A receiver
keeps them as they came, like the text, and compares them by RP-0 §6.2. **Text** follows RP-0 §4.3:
a sender MUST normalise `subject`, `body` and file names to NFC with LF line endings before
encoding, turning CR LF, and then a CR alone, into LF first. A receiver neither checks nor changes
the text: it is part of the canonical encoding and of the content ID (§3). NFC is as the sender's
version of Unicode has it; text in NFC stays in NFC under later versions (Unicode's normalization
stability policy), and no receiver normalises again, so a version never changes a content ID.

---

## 3. The content ID

A message's **canonical encoding** is its deterministic CBOR encoding (RP-0 §4.1), uncompressed.

```
content_id = SHA-256(canonical encoding)[0:12]
```

A station that receives a message MUST decode it, re-encode it deterministically, and check that
the content ID matches the one it was told (RP-3 §5.4, RP-5 §5.4). A message whose encoding is not
already canonical MUST be rejected (`malformed`), so that every station computes the same ID.

The content ID is what the session statement lists (RP-1 §6), what stations use to recognise a
message they already hold, and how a reply refers to the message it answers.

---

## 4. The air form

A message travels as its **air form**: one byte naming the compression, then the compressed
canonical encoding.

```
air_form = compression (1 byte) || compressed bytes
```

| Byte | Compression | Requirement |
|---|---|---|
| 0 | None | MUST be supported. |
| 1 | DEFLATE, raw (RFC 1951), no zlib or gzip header | MUST be supported. |
| 2 | Zstandard (RFC 8878), no dictionary | MAY be supported. |
| 3 | Zstandard with RadioPost dictionary 1 | Reserved: the dictionary is not yet published. |

A sender chooses a compression both ends support (RP-3 §5.1, `caps`) and SHOULD choose the one that
gives the fewest bytes, including `0` when compression would not help (photos already compressed).

With compression 1, the bytes after the first are exactly one raw DEFLATE stream. A stream that
does not end, or that has bytes after its final block, is `malformed`.

The content ID is computed on the uncompressed encoding, so a station may recompress a message
without changing its ID.

**Why DEFLATE is the baseline:** every platform has it, and it is the method Aether's link already
uses.

**Dictionary 1.** Zstandard with a dictionary should do much better on the short messages that
make up most HF traffic. A dictionary holds verbatim strings from what it was trained on, and is
published like every encoding on the air, so it is trained only on a corpus RadioPost writes and
publishes with this specification, never on real mail: the CBOR structure of messages, common
domains and words, forms in the style of ICS-213, and short notes in English and Spanish. It is
adopted only if, on a held-out part of that corpus, it makes messages of under 1 000 bytes at least
20 % smaller than DEFLATE at their median. Then a MINOR version of this specification publishes the
dictionary and its SHA-256, and code 3 is an option a station uses only with one that says it
supports it (`caps`, RP-3 §5.1), like code 2: never a requirement, so a station without it keeps
working. Until then code 3 is not used.

---

## 5. Size

| Limit | Value |
|---|---|
| A station MUST be able to handle an air form of at least | 64 KiB |
| A station MUST be able to inflate an air form to a canonical encoding of at least | 16 MiB |
| A post office states its own limit for radio delivery | RP-5 §4.1, `max_air_bytes` |

A station MAY refuse an air form whose canonical encoding would pass 16 MiB, as `too-large`
(RP-0 §9.3), and stop inflating it there. Raw DEFLATE packs a lot into little: zlib at level 9
makes 16 MiB of zeros into 16 310 bytes, so a 64 KiB air form could otherwise ask a station for
some 64 MiB.

Larger attachments are **held**: the post office keeps them, the message lists them under `held`,
and the recipient asks for them only if it wants them (RP-3 §6, RP-5 §5.3).

---

## 6. Text shown for a message *(informative)*

Clients show `from`, `subject`, `date` and `priority` in lists, and the `body` with any attachments
when opened. A message with `trimmed` set SHOULD say so, and SHOULD show the message its `reply_to`
names when the client holds it: that is the history the post office trimmed. The full text stays
at the post office, where the user reads it by email (RP-6). Content IDs SHOULD be shown, if at all, as the first 6 base32 characters (RP-0 §6.3).

---

## 7. Example *(informative)*

The message Facundo sends Maria from the concept document, written as diagnostic notation. Its
`reply_to` is the content ID of Maria's message (`maria-419` in the vectors):

```
{
  1: 1,
  2: "facundo@radiopost.org",
  3: ["maria@example.com"],
  5: 1794234600,
  6: "Re: Are you safe?",
  7: "We are fine. Power is out, but the radio works.\n",
  10: h'47342a407f37d3189af7f7c1'
}
```

Its canonical encoding is 136 bytes and its content ID `kdj2eowb2e7wqq4y5ttq`. Uncompressed, its
air form is 137 bytes; DEFLATE saves a single byte (136). A longer message shrinks much more: the
shelter roster (`eoc-420`) is 1 297 bytes, and 547 as a DEFLATE air form.

Test vectors: `vectors/messages.json` holds these and other messages with their exact encodings,
content IDs and air forms, and air forms that must be refused.

---

## 8. Forms

A form, such as an ICS-213 General Message, travels as its **values alone**. Its wording, the labels
and the order of its fields, stays in a **template** each station holds, named in the message by
the template's fingerprint. Each end makes the form's text from the template (§8.4), so the labels
never go on the air.

Measured on `shelter3-213` (`vectors/messages.json`), an ICS-213 with five fields filled in: 253
bytes on the air with DEFLATE as a form, against 320 for the same text sent as a message's `body`
(333 and 513 bytes uncompressed). The longer a form's wording and the shorter its answers, the more
it saves.

### 8.1 The template

A template is a CBOR map:

| Key | Name | Type | Required | Meaning |
|---|---|---|---|---|
| 1 | `name` | text | yes | The form's name, as shown: `ICS-213 General Message`. |
| 2 | `fields` | array of field | yes | In the order the form shows them. |
| 3 | `note` | text | no | Where the form comes from. |

A **field** is a map:

| Key | Name | Type | Required | Meaning |
|---|---|---|---|---|
| 1 | `n` | uint | yes | Its number, 1 to 255, used once in the template. |
| 2 | `label` | text | yes | As shown. |
| 3 | `type` | uint | yes | Below. |
| 4 | `required` | bool | no | `true`: the form is not filled in without it. |
| 5 | `choices` | array of text | for `choice` and `multi` | The choices, in order. |
| 6 | `bound` | uint | no | 1: the message's `subject`; 2: the date of its `date`; 3: the time of its `date`. A bound field's value is the message's own, and is never among the values. |
| 7 | `max` | uint | no | The most characters (Unicode code points) of a `line` or `text` value; the most rows of a `rows` value. |
| 8 | `scale` | uint | no | A `number`'s decimal places, 1 to 9: the value is the integer divided by 10 to that power. |
| 9 | `unit` | text | no | A `number`'s unit, shown after it: `in`, `mph`. |
| 10 | `columns` | array of field | for `rows` | A `rows` field's columns, in the order shown. |

| Type | Name | A value is |
|---|---|---|
| 0 | `line` | text with no line break |
| 1 | `text` | text, lines joined by LF, not ending with one |
| 2 | `date` | uint: days since 1970-01-01, UTC |
| 3 | `time` | uint: minutes after midnight UTC, 0 to 1439 |
| 4 | `number` | int |
| 5 | `choice` | uint: the index of a choice |
| 6 | `check` | bool |
| 7 | `position` | array of two or three ints: the latitude and the longitude in ten-millionths of a degree (WGS 84), north and east positive; then, if the sender gives it, how far the true position may be from it, in metres |
| 8 | `datetime` | uint: minutes since 1970-01-01 00:00 UTC |
| 9 | `multi` | uint: the choices chosen, choice *i* (from 0) as the bit of value 2 to the power *i* |
| 10 | `rows` | array of rows, each a map of uint to value: a column's number, and a value of its column's type |
| 11 | `heading` | none: a heading has no value. It names the fields after it, up to the next heading. |

A position takes 11 bytes at any precision from 10⁻⁴ to 10⁻⁷ degree, each coordinate a 5-byte
integer: its precision is whatever its sender rounds it to.

A template keeps these rules, or a station does not hold it:

* A field's number is used once in the template, and a column's once among its field's columns.
* `choices` is on a `choice` or a `multi` field only: a `choice` field has at least one, a `multi`
  field 1 to 64.
* `scale` and `unit` are on a `number` only, and `scale` is 1 to 9.
* `columns` is on a `rows` field only, and a `rows` field has at least one column. A column is a
  field of any type but `text`, `rows` and `heading`, and is never bound.
* A `heading` has none of `required`, `choices`, `bound` and `max`.

The template's **fingerprint** is the first 8 bytes of SHA-256 of its deterministic CBOR encoding
(RP-0 §4.1). Any change to a template makes another template, with another fingerprint: a published
template is never changed, a new one is published.

**A template as JSON** is an object with the members `name`, `fields` and, when it has one, `note`;
a field's (and a column's) members are the field table's names, a `type` and a `bound` by name, and
a member not set is left out: `required` is written only when `true`. It becomes the CBOR map by
those names alone, so a template written either way has one fingerprint.

RadioPost publishes its templates in its repository's `forms/` directory, as JSON, each with its
fingerprint in `vectors/forms.json`. The first is ICS-213, after FEMA's public-domain form. A
client SHOULD hold every published template, and MAY hold others: a group's own forms (§8.3).

### 8.2 The form in a message

Key 13, `form`, is a map:

| Key | Name | Type | Meaning |
|---|---|---|---|
| 1 | `template` | bstr .size 8 | The template's fingerprint. |
| 2 | `values` | map of uint to value | Each field filled in, by its number, a value of its type. |

The values **fill the template** when:

* every number is a field of it that is neither bound nor a heading, and every value is of its
  field's type;
* no value is empty: not empty text, not a `multi` of 0, not an array of no rows, and no row an
  empty map (an empty field is left out);
* a `line` value has no line break, a `text` value does not end with one, and neither is longer
  than its field's `max`;
* a `time` is at most 1439, a `choice` names a choice its field has, and a `multi` only choices its
  field has;
* a `position`'s latitude is within ±900 000 000, its longitude within ±1 800 000 000, and its
  distance, if it has one, at least 1;
* a `rows` value has at most its field's `max` rows; each row's keys are columns of its field, each
  cell fills its column as a field's value would, and every required column has a cell;
* every required field that is not bound has a value.

A client MUST NOT send values that do not fill their template.

A form message's `subject` is the form's subject, whether or not a field is bound to it, so that
lists of messages read as usual. Its `body` holds anything the sender adds to the form, and is
usually empty.

A station that does not hold the template, or finds values that do not fill it, keeps the message
as it is: RP-2's rules for the message do not change, and the content ID covers the form. It shows
the form as §8.4 says.

### 8.3 Templates and the air

Only the fingerprint and the values go on the air. A station gets a template:

* published with the programs;
* from a post office, by its fingerprint (RP-5 §4.7): the station's own, or the sender's, where the
  sender's client handed it in (RP-5 §6.8);
* as a file, by hand or attached to a message (`files`, §2): the template as JSON (§8.1), or its
  CBOR encoding.

Whichever way it comes, a station keeps a template only when it reads as one (§8.1's rules) and,
come by fingerprint, only when it hashes to that fingerprint. A station that receives a form it has
no template for shows its values by number (§8.4) until it has the template.

### 8.4 The text a form shows as

With its template, a form message shows as this text, which is also what a post office writes in
the email it makes of it (RP-6 §3.1):

```
<the template's name>

<label>: <value>
<label>:
<a text value, its lines as they are>
```

One line for each field in the template's order that has a value: a bound field the message's
(the subject when it is not empty; the date as `YYYY-MM-DD`; the time as `HH:MM UTC`), any other its
value from `values`. A `text` field's label stands alone and its value follows on the lines after.
A field with no value is left out. A value is written:

* a `date` as `YYYY-MM-DD`, a `time` as `HH:MM UTC`, a `datetime` as `YYYY-MM-DD HH:MM UTC`;
* a `choice` as its choice's text, and a `multi` as the texts of its choices in their order, joined
  by `, `;
* a `check` as `Yes` or `No`;
* a `number` in decimal, with a `-` when it is negative. With a `scale`, it has exactly that many
  digits after a `.`, and at least one before it (`0.05`). With a `unit`, a space and the unit
  follow (`1.25 in`);
* a `position` as its latitude, `, `, its longitude, a space and its locator in parentheses; then,
  if it has a distance, a space, `±` and the distance (`33.78123, -84.38765 (EM73ts)`). Each
  coordinate is written in decimal degrees, with a `-` when it is negative and with seven digits
  after the `.` less any trailing zeros, but at least one (`34.0`). The locator is the position's
  6-character Maidenhead locator, worked out from the integers: with *x* the longitude plus
  1 800 000 000 and *y* the latitude plus 900 000 000 (*x* at most 3 599 999 999 and *y* at most
  1 799 999 999), and every division rounding down, it is the letter `A`–`R` numbered *x* ÷
  200 000 000 (from 0), the same for *y* ÷ 100 000 000, the digit (*x* mod 200 000 000) ÷ 20 000 000,
  the digit (*y* mod 100 000 000) ÷ 10 000 000, the letter `a`–`x` numbered (*x* mod 20 000 000) ×
  24 ÷ 20 000 000, and the same for (*y* mod 10 000 000) × 24 ÷ 10 000 000. A distance under
  1000 m is written in metres (`±25 m`); one of 1000 m or more in kilometres to one decimal place,
  *k* = (metres + 50) ÷ 100 in tenths, its `.0` dropped (`±1.1 km`, `±108 km`);
* a `rows` value as a `text` value is: its label stands alone, and on the lines after it come the
  labels of all the field's columns joined by ` | `, then one line for each row: its cells in the
  columns' order, each written as a field's value would be and an empty one for a column it has no
  cell for, joined by ` | `, the line's trailing spaces removed.

A heading is shown, as its label alone on a line of its own, when a field after it and before the
next heading shows a line. It follows an empty line, unless it is the first line after the
template's name and its empty line. The text ends with a line break, and a non-empty `body` follows
after an empty line.

Without its template, or with values that do not fill it, the form shows as:

```
Form <the fingerprint in lowercase hex>

Field <n>: <value>
Field <n>:
<a value with line breaks, its lines as they are>
```

the values in the order of their numbers, text as it is, an integer in decimal, a bool `Yes` or
`No`, and any other value (a list or a map) in CBOR diagnostic notation (RFC 8949 §8), as the test
vectors write it: `[1, -2]`, `{1: "a", 2: true}`, map keys in their encoded order, text in double
quotes with `\`, `"` and line breaks escaped. Then the `body` in the same way.

Test vectors: `vectors/forms.json`: each published template's encoding and fingerprint, `shelter3-213`'s text with
and without its template, and ten sets of values checked against ICS-213; under `every_type`,
a test template that uses every type, two messages filled in with it, their text with and without the
template, values written as §8.4 says, values checked against it, and templates that break §8.1's
rules.

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-09 | First draft. |
| 0.1.1 | 2026-11-09 | Licence stated: CC BY 4.0. |
| 0.1.2 | 2026-11-09 | The example is the test vector's, its sizes measured; test vectors. |
| 0.2.0 | 2026-11-09 | Dictionary 1: trained only on a published corpus, adopted only if it beats DEFLATE by 20 % on short messages (§4). |
| 1.0.0 | 2026-11-15 | Stable (D41). §4: dictionary 1, if adopted, is an option both ends say they support, never a requirement (gap G7). §6: a trimmed message points to the one it answers; nothing on the air asks for the full text (gap G1). |
| 1.1.0 | 2026-11-15 | Forms (§8, key 13, wishlist W32): a form travels as its template's fingerprint and its values by field number, the template held by each station; the template's CBOR map, its fingerprint, the values that fill it and the text a form shows as. An implementation that does not show forms keeps key 13 as before: nothing it must do. Test vectors: `forms.json`, and `shelter3-213` in `messages.json`. |
| 1.2.0 | 2026-11-19 | From RadioPostKit, a second implementation (GitHub issue 5; D43). §2: a receiver refuses as `malformed` a message missing a required key or with a key of the wrong type (no receiver had checked); "at least one in `to` or `cc`" binds clients, since a post office makes `to: []` of an email sent by `Bcc` alone (RP-6 §2.4); how a sender turns CR into LF; a receiver neither checks nor changes text, so Unicode versions never change a content ID. §4: compression 1 is exactly one DEFLATE stream, as `messages.json` already had it. §5: a station inflates to 16 MiB at least, and may refuse more as `too-large` (the Rust library had refused past 16 MiB as `malformed`, and the reference had no bound). Test vectors (`messages.json`). MINOR, announced (RP-0 §8.4): no conforming sender makes what is now refused, and a station that takes more refuses nothing it should take. Implementations should check the keys and inflate to 16 MiB. |
| 1.3.0 | 2026-11-24 | §2: a sender writes `from`, `to` and `cc` in lowercase (RP-0 1.5.0 §6.2); a receiver keeps them as they came and compares them without regard to case. MINOR, announced (RP-0 §8.4): nothing is refused that was taken before; implementations should lowercase addresses as they make a message. |
| 1.4.0 | 2026-11-24 | Forms for most jobs ([the forms design](../docs/design/06-forms.md), wishlist W32): §8.1's types `position`, `datetime`, `multi`, `rows` and `heading`, a `number`'s `scale` and `unit`, a `rows` field's `columns`, and the rules a template keeps; §8.2's checks for each, written as a list; §8.4's text for each, and a list or a map shown without its template in CBOR diagnostic notation. Test vectors: `forms.json`'s `every_type`. MINOR, announced (RP-0 §8.4): a program that does not know the new types holds no template that uses them, and shows such a form by number as before; only the diagnostic notation for a list or a map is new there. Implementations should show lists and maps so, and may read the new types. |
| 1.4.1 | 2026-11-24 | §8.4: the test vectors give every published template's encoding and fingerprint: FEMA's ICS 202, 204, 205, 205A, 206, 208, 210, 211, 213RR and 214 and RadioPost's own seven forms joined ICS-213 ([the forms design](../docs/design/06-forms.md), step 2). Nothing to do: templates are published as files (§8.1). |
| 1.5.0 | 2026-11-24 | Templates by fingerprint ([the forms design](../docs/design/06-forms.md), step 4). §8.1: `choices` only on a `choice` or `multi` field, and a template as JSON written out, so that a template written as JSON and as CBOR has one fingerprint (a `line` with an empty `choices` had been two templates); §8.3: a template from a post office by its fingerprint (RP-5 §4.7, §6.8), or as a file, its JSON or its CBOR, kept only when it reads and, come by fingerprint, hashes to it. Test vectors: `forms.json`'s `every_type` templates. MINOR, announced (RP-0 §8.4): no published template has `choices` elsewhere; implementations should refuse such a template. |
| 1.6.0 | 2026-12-18 | §2: a held-file's key 5, `too_large`, set by the post office when an attachment cannot travel by radio even alone (RP-6 1.6.0 §2.4 step 5). A 450 kB PDF held at radiopost.org (`max_air_bytes` 65 536) had been offered as something to ask for, and the request was refused on the next call with only a gateway `NOTICE` to say so. Test vectors: `email-in.json`'s `maria-too-large`. MINOR, announced (RP-0 §8.4): an older receiver keeps the key and offers to ask, as before; clients should not offer an attachment marked so. |
