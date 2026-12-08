# RadioPost: gateways that scan (a proposal)

| | |
|---|---|
| **Status** | Accepted, built |
| **Version** | 0.3.1 |
| **Updated** | 2026-12-08 |
| **Editor** | KK4ODA |
| **Licence** | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| **Follows** | [The wishlist](02-wishlist.md), W50 |

A gateway with one radio could listen on several channels, a while on each, as many Winlink
gateways do with RMS Trimode, and a client could find it on any of them. This document proposes
how. The author accepted it on 2026-11-17 (§8). RP-4 and RP-5, both Stable, change by RP-0 §8.4:
announced MINOR changes, each with its test vectors, once Aether's scan has passed its harness.

---

## 1. Why not Trimode's way

Trimode is a program separate from the modem. It tunes the radio and turns the modem's answering
off and on every 3.5 s or so, deaf for about half a second each time, even on one channel. Run
through Aether's VARA-compatible port, that design has needed five fixes in Aether (the
handshake between a held `CONNECTED`, `PENDING`, `PTT` and the program's `LISTEN`), and it still
loses calls that land in the deaf half second. Some modems end a call under way when answering is
turned off (Mercury's does, RP-4 §9.6).

The cause is that the scanner sits outside the modem. It cannot see a frame arriving. It cannot
see audio from the last channel still in the receiver. It can only switch answering off. RPMI has
the same view of the modem: `busy` and `incoming`, but no "a frame is arriving now". A RadioPost
gateway that scanned by cycling `listen` and `tune` would rebuild the same races.

Aether's ADR-0129
([docs/adr/0129-the-station-scans-for-a-program.md](https://github.com/KK4ODA/aether-hf/blob/master/docs/adr/0129-the-station-scans-for-a-program.md))
gives the analysis, the rules and their timing.

## 2. Who does what

* **The modem scans.** It moves the radio itself, on the same thread that hears frames and keys
  the radio. It never leaves a dial while a frame is arriving or anything is owed there. It stays
  on each dial for a time computed from its own call, and lingers after a frame it could not read.
  Answering stays on throughout.
* **The gateway says where.** It hands the modem its channels, publishes how long a call must
  keep trying to find it, and stops the scan for calls of its own.
* **The client calls long enough.** It asks its modem to keep calling for the time the gateway
  publishes.

In Aether's timing model (its `docs/research/scanning/00-timing.md`), a call of *n* + 2 tries
finds a gateway scanning *n* channels every time on a good path. On a path where each part of a
try decodes half the time, 98–99 % of calls are found. Aether's default of two tries finds such a
gateway 26–63 % of the time. The cost is in the call: at four channels a call nobody answers lasts
about 91 s, not about 42.

## 3. The drafts

### 3.1 RP-4, the modem interface

**§3, `caps`.** Two rows:

> | `caps` member | Meaning |
> |---|---|
> | `scan` | The adapter scans the radio over a list of dials (§4.2). Absent means false. Only with `dial`. |
> | `call_s` | The adapter keeps a call going as long as `connect`'s `call_s` asks (§4). Absent means false. |

**§4, requests.** One row, and a member for `connect`:

> | `op` | Members | What the adapter does |
> |---|---|---|
> | `scan` | `dials` (list), `id` | Listens on each dial in turn (§4.2); an empty list stops it. Answered with `scan`. |
> | `connect` | `remote`, `as`?, `bandwidth`?, `call_s`?, `id` | … With `call_s` and `caps.call_s`, the call's tries keep starting for at least `call_s` seconds. |

*Types:* `dials` is a list of integers, each above 0. `call_s` is an integer, 0 or above.

**§1.1, the bullet *The dial is the station's*,** gains a sentence:

> A scan (§4.2) is the host's that asked. One host scans at a time, and a `tune` from another host
> ends it.

**A new section after §4.1:**

> ### 4.2 Scanning
>
> An adapter with `caps.scan` listens on several dials with one radio, a while on each. The host
> asks:
>
> ```json
> {"op": "scan", "id": 9, "dials": [3590000, 7101000, 10145000]}
> ```
>
> and is answered with the scan as it runs:
>
> ```json
> {"op": "scan", "id": 9, "dials": [3590000, 7101000, 10145000], "scan_s": 27}
> ```
>
> The first dial is the **home** dial. `scan_s` is how long a call's tries must keep starting for
> one of them to be heard, whichever of these dials it is on. A host publishes it (RP-5 §4.4).
>
> The modem chooses how long it stays on each dial, from its own calls. It never leaves a dial
> while a frame is arriving, while an answer, a link or a call is up, or while something owed on
> that dial has not gone, such as the station's identification. Answering is still each host's
> `listen`: scanning changes nothing about it.
>
> A `scan` is refused with `unsupported` without `caps.scan`, and with `busy` while another host's
> scan runs. It is refused with `refused` when a dial is outside rules the modem checks (§8), or
> the radio cannot be tuned there; `text` names the dial.
>
> A `scan` with no dials stops the host's scan, and the radio goes to the home dial once nothing
> holds it. A scan also ends:
>
> * when the host leaves (§1.1);
> * when another host's `tune`, the radio's own knob, or the modem's own operator moves the radio
>   or stops the scan: the operator always wins, and the host does not start the scan again by
>   itself;
> * when fewer than two of its dials are left that the radio will take.
>
> Each end is a `scan` event without an `id`, with no dials and a `why`: `asked`, `left`, `tuned`,
> `knob`, `operator` or `radio`. A dial the radio will not take is dropped from the scan. A `scan` event
> without an `id` then carries the dials left and the new `scan_s`. Every move is a `dial` event
> (§4.1) to every host.
>
> A host that judges the dial itself, because the modem checks no rules (§8), judges every dial
> before it asks. It does not change `listen` on the scan's `dial` events.

**§5, events.** One row:

> | `op` | Members | When |
> |---|---|---|
> | `scan` | `dials`, `scan_s`?, `why`?, `id`? | The answer to `scan`; and, without an `id`, when the scan's dials change or it ends (no dials, and `why`). Only with `caps.scan`. |

**§9.1, Aether.** Rows:

> | RPMI | Aether |
> |---|---|
> | `scan` | `scan.start {dials}`, or `scan.stop` for no dials. `scan_s` is the answer's. `caps.scan` and `caps.call_s` are true when `status` has `scan` (a version with Aether's ADR-0129) and `can_tune`. Aether's `claimed` is `busy`, and its `regulatory` and `unsupported` are `refused` and `unsupported`. |
> | `scan` event | Aether's `scan` event, with its `why` (`connection closed` is `left`; `tuned by another program` is `tuned`; `operator`, the panel's Stop, is `operator`). |
> | `connect` | … `call_s` is passed on as Aether's `connect {call_s}`. |

**The change log:**

> | Version | Date | Change |
> |---|---|---|
> | 1.1.0 | … | Scanning (§4.2, wishlist W50): `caps.scan`, the `scan` request and event, a scan the host's that asked (§1.1); `connect`'s `call_s` and `caps.call_s`; §9.1 Aether's scan (its ADR-0129). MINOR: nothing for an implementation to do. |

**The vectors:** `rpmi-conversations` gains a scan (started, a dial dropped, ended by another
host's `tune`, and ended by the host leaving). The simulated channel of `rpref/rpmi.py` gains a
scan of its own. Each station there already has a dial (`StationConfig.dial_hz`); stations would
hear each other only while on the same dial.

### 3.2 RP-5, the post office API

**§4.4.** A channel may carry `scan_s`:

> ```json
> "channels": [{"dial_hz": 3590000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300, "scan_s": 14},
>              {"dial_hz": 7101000, "mode": "USB", "modem": "aether", "bandwidth_hz": 2300, "scan_s": 14}]
> ```
>
> A channel with `scan_s` is one of several the gateway listens on in turn with one radio. A call
> on it is heard if its tries keep starting for at least `scan_s` seconds. A client calling the
> gateway there SHOULD ask its modem to keep calling that long (RP-4 §4, `call_s`). A gateway
> SHOULD list only channels it listens on: the dials it scans, and otherwise the dial each modem's
> radio sits on.

**The change log:**

> | Version | Date | Change |
> |---|---|---|
> | 1.1.0 | … | §4.4: a channel's `scan_s`; a gateway lists only channels it listens on (wishlist W50, gap G21). MINOR: nothing for an implementation to do. |

**The vectors:** a gateway with scanned channels in `gateway-lists` and in `api-exchanges`'
registration.

## 4. The gateway

* **Setup.** Setup's channel list (what the gateway registers, RP-5 §6.4) gains **Scan these
  channels** for a modem with `caps.scan` and two or more channels. The first channel is home.
* **Starting.** At start, and whenever the list changes, the gateway sends `scan` with the
  channels' dials. It takes `scan_s` from the answer onto each of those channels, and registers
  again (`PUT /gateways/{callsign}`) when the dials or `scan_s` change, a dial the radio dropped
  included. The log says when a scan starts, changes and ends, but not every move. The panel's
  status shows *Scanning 3 channels, on 7.101 MHz*.
* **Its own calls.** A call in a partner's window (RP-7 §5) stops the scan, tunes, calls, and
  starts the scan again. This replaces tuning back. Its own windows, when they name a dial, take
  the radio for their length the same way.
* **An end it did not ask for** (`tuned`, `knob`, `radio`) is shown and logged. The gateway does
  not start the scan again by itself: the operator moved the radio.
* **Several modems (W26).** Only a modem with `caps.scan` scans. While a session runs on one modem
  the others' `listen` is held, as today. A scan keeps moving while held, and that is harmless.
* **Its own rules check (W40).** With a modem that checks no rules, the gateway judges every dial
  before `scan`, and refuses the list naming the dial outside the segments. During the scan it
  does not change `listen` on `dial` events.

## 5. The client

* **The call.** For a gateway channel with `scan_s`, `connect` carries `call_s` = `scan_s`. The
  panel says *This gateway scans 3 channels: the call may take up to a minute and a half.*
* **A modem without `caps.call_s`.** The client says the call may end before the gateway comes
  round, and calls as today.

## 6. The conformance tester

When this is accepted, `01-conformance.md` gains:

| Test | Checks |
|---|---|
| A-06 | A scan: answered with `scan_s`; a dial outside the rules refused (with `caps.regulatory`); ended by another host's `tune` and by the host leaving, each with its `scan` event. |
| G-10 | A scanning gateway: its record lists only the dials it scans, each with `scan_s`; it stops the scan for a call in a partner's window and starts it again after. |
| C-13 | A client calling a channel with `scan_s` passes it as `call_s`. |

The test adapter needs stations that hear each other only on the same dial.

## 7. What it costs, and what it removes

* **Cost.** Aether's scan and the harness work behind it (its ADR-0129 §6); RP-4 and RP-5 1.1.0
  with their vectors; the gateway; the client; three tests.
* **It removes the listen dance from RadioPost's road.** Nothing tunes a station from outside its
  modem, and RPMI never needs a "do not answer while I tune".
* **It removes channels nobody listens on.** Today a gateway can register channels it never sits
  on (gap G21).
* **It adds no setting to the gateway** but **Scan these channels**. The modem computes the time on
  each dial, and the client takes the call's length from the record.

## 8. The author's answers (2026-11-17)

All four as proposed:


1. **The split:** the modem scans, the gateway says where, the client calls long enough.
2. **G21 is a SHOULD**, so that the change stays MINOR. As a MUST it would be a change a gateway
   cannot ignore, and so a new protocol version (RP-0 §8.3).
3. **The operator wins:** another host's `tune`, or the knob, ends a scan. This is the same
   question as Aether's ADR-0129 §7.
4. **The order:** Aether's scan first, judged on its harness; then RP-4 and RP-5 1.1.0 with their
   vectors; then the gateway, the client and the tests.

## 9. As built (2026-11-17)

* **The specifications.** RP-4 1.1.0 and RP-5 1.1.0, as §3 drafted them, with three details the
  building settled: `scan_s` is whole seconds; the Aether adapter answers a host's empty `scan`
  itself when the host has no scan, since Aether's `scan.stop` from a connection with no claim is
  the operator's Stop; `caps.call_s` needs only an Aether that knows `status.scan`, `caps.scan`
  also a radio Aether can tune. `rpmi-conversations` has the scanning conversation, and the
  gateway record of `api-exchanges` and `gateway-lists` scans its two channels.
* **The record is updated with `PUT /gateways/{callsign}`** (RP-5 1.10.0 §6.4), from the client's
  home it was last registered from (kept with the record in `record.json`). A gateway registered
  before it ever scanned gains its `scan_s` at its first scan this way. Until 2026-12-02 neither
  the post office nor the reference offered `PUT`, so the gateway registered again with `POST
  /gateways`, and each registration issued another credential: sixteen for KK4ODA-1 at
  radiopost.org in two weeks, which the desk listed one a line. A post office that still answers
  `PUT` `404` while its list names the gateway is registered with again, as before.
* **The gateway** keeps *Scan these channels* in `gateway.json` (`scan`), and what the modem last
  answered in its store (`scan_dials`, `scan_s`), from which every registration fills `scan_s`.
  Its own windows (RP-7 §5) do not take the radio yet: they are published, and a partner's call
  in one is answered on whatever dial the radio is on.
* **The client** takes `call_s` from its kept gateway list, on the channel it calls or, with none
  named, the longest of the gateway's.
* **The tester** has A-06. C-13 and G-10 need the test post office to serve a gateway list and the
  test adapter's stations to hear each other only on the same dial (the outline, §6).
* **Aether's scan was amended before any of this reached `main`** (its ADR-0129 §11): its first
  design sat a caller's whole gap (about 20 s) on every dial and lost weak calls a fixed gateway
  took (11 of 20 against 19 of 20). The author's design: about 4 s on a dial where nothing is heard,
  and the caller's gap only where a call is heard under way, measured first on the detector. Aether
  scans at most four dials, and the gateway takes four at most.

## 10. Other modems on the scanned radio (2026-12-05)

KK4ODA-1 answered on Aether, Mercury and Data2G at once on one radio, the other two keying it
through the same rigctld, and the author asked for the gateway to scan with all three listening.
Aether's scan hears none of Mercury's or Data2G's frames, and a move under a call or a session of
theirs ends it. Three parts keep the radio still for them, each with a reason the others do not
cover:

* **The adapters say a call is arriving** (RP-4 1.11.0, `caps.arriving` and the `arriving`
  event). Mercury, VARA, Data2G and ARDOP each say `PENDING` before a call is answered and
  `CANCELPENDING` when it came to nothing; the adapters pass them on to a host that listens and has
  no call or link of its own. Data2G's comes earliest, from a CONNECT frame's header naming the
  host's callsign; Mercury's as it keys its acceptance.
* **The gateway holds the scan** (`ScanHold` in `core/gateway/src/station.rs`). On `arriving` true,
  or a call one of them answered without it, it stops the scan with `stay` (the radio left where
  it is), quiets its other modems, and starts the scan again 15 s after the call or session ends,
  so a caller's next try is heard there; an `arriving` left 60 s with nothing after it is taken as
  over. Setup's scan list is the dials of Aether's channels, each once, so the other modems may list
  the same dials, and the record gives every channel on a scanned dial its `scan_s`.
* **Aether keeps the radio still while it transmits for another program** (its ADR-0129 §18), read
  from the radio twice a second where Aether keys it by CAT, rigctld or FLRig, and for 10 s after.
  It covers the gap between another modem's first transmission and the gateway's stop, and the way
  home, which the gateway's `stay` cannot.

Word of a call can come after the scan has moved the radio away from it (2026-12-08, from
KK4ODA-1's sessions with KG9NI of 2026-12-07). Data2G says `PENDING` a second or more after the
audio it heard: 6 of its 20 notices that day came 0.14 to 0.42 s after a move and were about the
dial left, and those 1.7 s or more after a move were about the new one. And a move under way when
the gateway's stop arrives still ends: Aether's run loop waits about 0.65 s for rigctld to answer
a move, and answers the stop after it. 8 of the day's 145 holds left the radio on the wrong dial,
and the session at 21:03 was lost. So the gateway keeps when it learned of each move
(`Modem::dial_is`); word of a call less than 1 s after one (`NOTICE_LAG`, between the two
groups) is taken to be about the dial left (`heard_on`), and when the radio is elsewhere once
the scan has stopped, the gateway tunes it to the dial the call was heard on (RP-4 §4.1) and says
so. RP-4 and Aether are unchanged.

A Data2G caller keeps trying as long as the record says: its adapter turns `call_s` into Data2G's
`RETRIES`, from Data2G's tries timed on 1.0.0-beta1 (`caps.call_s`). Mercury has no such command,
and a client calling on it says the call may end too soon.

Tested: the bridges' tests for each modem's `PENDING`; `several_modems.rs`'s
`the_scan_holds_while_another_modems_call_arrives_and_while_it_is_carried` (a scanning loopback
beside a second, the hold, the 15 s, a carried session, every stop with `stay`) and
`the_scan_holds_on_the_dial_the_call_was_heard_on_when_word_of_it_follows_a_move` (word 0.2 s
after a move tunes the radio back, 1.5 s after does not); Aether's
`the_radio_stays_while_another_program_keys_it_and_a_while_after`; the scan conversation's stop
with `stay`. On real Data2G 1.0.0-beta1, `arriving` came 0.8 s before `connected`. Not yet on the
air.

---

## Change log

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 2026-11-17 | First draft: the author's question how the gateway should scan, as Winlink gateways do with Trimode. The modem scans (Aether's ADR-0129), the gateway says where, the client calls long enough; drafts for RP-4 (`caps.scan`, `scan`, `call_s`) and RP-5 (`scan_s`, gap G21); the gateway, the client, three tests. |
| 0.1.1 | 2026-11-17 | §8: the author accepted it, all four answers as proposed. |
| 0.1.2 | 2026-11-17 | §3.1: a sixth end of a scan, `operator`, as Aether built it: its panel's Stop ends any program's scan and leaves the radio where it is. |
| 0.2.0 | 2026-11-17 | Built (§9), after Aether's scan passed its harness: RP-4 and RP-5 1.1.0 with their vectors, the simulated channel's scan, the Aether adapter, the gateway, the client and A-06. |
| 0.2.1 | 2026-12-02 | §9: the record is updated with `PUT /gateways/{callsign}` (RP-5 1.10.0), no longer registered again with `POST`, which issued a credential at each change of the scan. |
| 0.3.0 | 2026-12-05 | §10: other modems on the scanned radio. RP-4 1.11.0's `arriving` and `scan` `stay`, the gateway's hold, Aether's scan kept still while the radio transmits for another program (its ADR-0129 §18), and Data2G's `call_s` by `RETRIES`. |
| 0.3.1 | 2026-12-08 | §10: the hold puts the radio back on the dial a call was heard on when word of it came less than 1 s after a move, or a move under way ended after the stop. From KK4ODA-1's sessions of 2026-12-07. |
