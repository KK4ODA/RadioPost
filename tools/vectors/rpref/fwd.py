# SPDX-License-Identifier: MIT OR Apache-2.0
"""Forwarding between gateways (RP-7) as a reference: session records, PROOF, placements.

Each function is one paragraph of RP-7, in its order, and returns an RP-0 §9.3 error name or "ok".
"""

from __future__ import annotations

import hashlib
from typing import Any

from . import cbor, rp

MAX_PATH = 8  # RP-7 §3.3
LOCAL_DAYS = 30  # RP-7 §4.4: how long a copy makes its address a local user
KEEP_DAYS = 30  # RP-7 §3.6, §7: how long a record is kept, and a message passed on remembered
HOLD_S = 3600  # RP-7 §6.2: how long records wait for a partner that reaches the post offices
SEGMENTS = {  # RP-7 §5.1: where automatic control may start a data transmission, hertz
    "US": [
        (3_585_000, 3_600_000),
        (7_100_000, 7_105_000),
        (10_140_000, 10_150_000),
        (14_095_000, 14_099_500),
        (14_100_500, 14_112_000),
        (18_105_000, 18_110_000),
        (21_090_000, 21_100_000),
        (24_925_000, 24_930_000),
        (28_120_000, 28_189_000),
        (50_100_000, 54_000_000),
        (144_100_000, 148_000_000),
        (222_000_000, 225_000_000),
        (430_000_000, 450_000_000),
    ],
}
PROOF = 11  # RP-3 §4


# -- §3: outward ---------------------------------------------------------------------------------


def record_id(statement: bytes) -> bytes:
    """RP-7 §3.1: the first 12 bytes of SHA-256 of the statement's encoding."""
    return hashlib.sha256(statement).digest()[:12]


def proof_pdu(record: dict[str, Any], *, hashed: bool = False) -> dict[int, Any]:
    """RP-7 §3.2: one session record, without its messages; the credential by its hash if held."""
    pdu: dict[int, Any] = {
        0: PROOF,
        2: record["statement"],
        3: record["signature"],
        4: record["started"],
        5: record["session"],
        6: list(record["path"]),
    }
    if hashed:
        pdu[9] = rp.credential_hash(record["credential"])
    else:
        pdu[1] = record["credential"]
    if record.get("pickups"):
        pdu[7] = list(record["pickups"])
    if record.get("local"):
        pdu[8] = list(record["local"])
    return pdu


def check_proof(
    pdu: dict[int, Any],
    caller: str,
    me: str,
    post_offices: dict[str, list[dict[str, Any]]],
    revoked: dict[str, dict[str, list[Any]]],
    *,
    held: dict[bytes, bytes] | None = None,
) -> tuple[str, dict[int, Any]]:
    """RP-7 §3.3: the proof as a statement relayed later, then the path.

    `held` maps the hashes of the credentials the partner holds to them; a credential that
    verifies joins it (§3.2). Returns the verdict and the statement (empty when it does not
    decode).
    """
    try:
        stmt = cbor.decode(pdu[2])
        signature, started, path = pdu[3], pdu[4], pdu[6]
    except (cbor.NotCanonical, KeyError):
        return "malformed", {}
    if (1 in pdu) == (9 in pdu):
        return "malformed", stmt
    held = {} if held is None else held
    credential = pdu[1] if 1 in pdu else held.get(pdu[9])
    if credential is None:
        return "credential-required", stmt
    need = (["send"] if stmt.get(6) else []) + (["receive"] if pdu.get(7) or pdu.get(8) else [])
    result, body = rp.verify_credential(credential, post_offices, revoked, started, need)
    if result != "ok" or body is None:
        return result, stmt
    held[rp.credential_hash(credential)] = credential
    address = stmt.get(1)
    if not isinstance(address, str) or not rp.same_address(address, body[3]):
        return "not-authorized", stmt
    if stmt.get(2) != body[4]:
        return "not-authorized", stmt
    if not rp.verify(rp.CTX_SESSION, pdu[2], signature, body[5]):
        return "signature-invalid", stmt
    if 4 in stmt and abs(stmt[4] - started) > rp.TIME_WINDOW_S:
        return "time-skew", stmt
    if not path or path[0] != stmt.get(3) or path[-1] != caller:
        return "refused-by-policy", stmt
    if len(path) > MAX_PATH or me in path:
        return "refused-by-policy", stmt
    return "ok", stmt


def check_forwarded(canonical: bytes, statements: list[dict[int, Any]]) -> str:
    """RP-7 §3.3: a forwarded message is in a record taken, and from that record's address."""
    cid = rp.content_id(canonical)
    sender = cbor.decode(canonical).get(2)
    for stmt in statements:
        if (
            cid in stmt.get(6, [])
            and isinstance(sender, str)
            and isinstance(stmt.get(1), str)
            and rp.same_address(sender, stmt[1])
        ):
            return "ok"
    return "not-authorized"


# -- §3.6: the sender's side -------------------------------------------------------------------


def offer_again(queued_at: int, calling: str, cut_off_then: dict[str, bool], now: int) -> bool:
    """RP-7 §3.6: does the client offer a queued message again to the gateway it calls?

    `cut_off_then` holds, for each gateway the client has called, whether its last `WELCOME`
    said `online` false.
    """
    return now - queued_at >= KEEP_DAYS * 86400 or not cut_off_then.get(calling)


def answer_offer(cid: bytes, queue: set[bytes], passed_on: dict[bytes, int], now: int) -> str:
    """RP-7 §3.6: a cut-off gateway's answer to an offer, `accept` or `already-have`."""
    if cid in queue or now - passed_on.get(cid, now - KEEP_DAYS * 86400) < KEEP_DAYS * 86400:
        return "already-have"
    return "accept"


def sender_view(queued_at: int, confirmed: bool, now: int) -> str:
    """RP-7 §3.6: what the client shows of a message it handed to a cut-off gateway."""
    if confirmed:
        return "sent"
    return "queued" if now - queued_at < KEEP_DAYS * 86400 else "may have been dropped"


# -- §4: inward ----------------------------------------------------------------------------------


def make_placement(body: dict[int, Any], secret: bytes) -> bytes:
    """RP-7 §4.2: a COSE_Sign1 by the post office (RP-0 §5)."""
    return rp.cose_sign1(rp.CTX_PLACEMENT, cbor.encode(body), secret)[2]


def check_placement(
    placement: bytes,
    cid: bytes,
    me: str,
    now: int,
    post_offices: dict[str, list[dict[str, Any]]],
) -> tuple[str, dict[int, Any] | None]:
    """RP-7 §4.3: the cut-off gateway's checks, in order."""
    opened = rp.cose_open(placement)
    if opened is None:
        return "malformed", None
    try:
        body = cbor.decode(opened[2])
    except cbor.NotCanonical:
        return "malformed", None
    if not isinstance(body, dict) or body.get(1) != 1:
        return "malformed", None
    domain = str(body.get(2, "")).rpartition("@")[2].lower()
    keys = [k["public"] for k in post_offices.get(domain, []) if rp.kid(k["public"]) == opened[0]]
    if not any(rp.cose_verify(rp.CTX_PLACEMENT, opened, k) for k in keys):
        return "signature-invalid", body
    if body.get(4) != cid or body.get(5) != me:
        return "not-authorized", body
    if now >= body.get(6, 0):
        return "refused-by-policy", body
    return "ok", body


# -- §4.4: local delivery -----------------------------------------------------------------------


def local_users(copies_seen: dict[str, int], now: int) -> set[str]:
    """The addresses a gateway received a copy for in the last 30 days (RP-7 §4.4)."""
    return {a for a, t in copies_seen.items() if now - t < LOCAL_DAYS * 86400}


def local_recipients(canonical: bytes, local: set[str]) -> list[str]:
    """The message's `to` and `cc` that are local users, in the message's order."""
    message = cbor.decode(canonical)
    return [a for a in message.get(3, []) + message.get(4, []) if a in local]


def lists_held(items: list[dict[str, Any]]) -> dict[str, dict[str, list[str]]]:
    """RP-7 §4.4: the lists a gateway holds after these `list` items (RP-5 §5.8), in the order
    they came: the last for each address, an address dropped on one with no members."""
    held: dict[str, dict[str, list[str]]] = {}
    for item in items:
        if item.get("kind") != "list":
            continue
        if item["members"]:
            held[item["address"]] = {"senders": item["senders"], "members": item["members"]}
        else:
            held.pop(item["address"], None)
    return held


def local_kept(
    canonical: bytes, local: set[str], lists: dict[str, dict[str, list[str]]]
) -> list[str] | str:
    """RP-7 §4.4: the local users a cut-off gateway keeps a message for, its own addresses first
    and then its lists' members, each once and in lowercase, the sender left out; or
    `not-authorized` when it names a list the gateway holds whose senders leave out its `from`."""
    message = cbor.decode(canonical)
    sender = str(message.get(2, ""))
    written = [rp.address(a) for a in message.get(3, []) + message.get(4, [])]
    named = [a for i, a in enumerate(written) if a in lists and a not in written[:i]]
    if any(not rp.among(sender, lists[a]["senders"]) for a in named):
        return "not-authorized"
    out: list[str] = []
    for a in written:
        if a in local and a not in out:
            out.append(a)
    for name in named:
        for member in lists[name]["members"]:
            if member in local and member not in out and not rp.same_address(member, sender):
                out.append(member)
    return out


# -- §4.5: between post offices ------------------------------------------------------------------


def keep_keys(offered: list[bytes], typed: list[str], held: list[bytes]) -> list[bytes]:
    """RP-1 §7.6 step 2, for a post office link (RP-3 §5.1 key 16): the keys offered that a
    post office keeps, those whose fingerprint was typed, added to those it held."""
    kept = list(held)
    for key in offered:
        if rp.fingerprint(key) in typed and key not in kept:
            kept.append(key)
    return kept


def check_link_proof(
    pdu: dict[int, Any],
    sender: str,
    me: str,
    post_offices: dict[str, list[dict[str, Any]]],
    revoked: dict[str, dict[str, list[Any]]],
    *,
    inward: bool = False,
    held: dict[bytes, bytes] | None = None,
) -> tuple[str, dict[int, Any]]:
    """RP-7 §4.5: a `PROOF` from the caller (outward), or a `MSG` key 7 from the partner
    (inward, the credential whole), checked as §3.3 with `sender` in the caller's place."""
    if not isinstance(pdu, dict):
        return "malformed", {}
    if inward and (1 not in pdu or 7 in pdu or 8 in pdu or 9 in pdu):
        return "malformed", {}
    verdict, stmt = check_proof(pdu, sender, me, post_offices, revoked, held=held)
    if verdict == "ok" and (pdu.get(7) or pdu.get(8)):
        return "refused-by-policy", stmt
    return verdict, stmt


def check_link_message(canonical: bytes, stmt: dict[int, Any], domains: list[str]) -> str:
    """RP-7 §4.5: a message carried in a post office link is in its record, from its address,
    and names in `to` or `cc` an address at one of the receiver's domains."""
    if check_forwarded(canonical, [stmt]) != "ok":
        return "not-authorized"
    message = cbor.decode(canonical)
    named = [a.rpartition("@")[2].lower() for a in message.get(3, []) + message.get(4, [])]
    if not any(d.lower() in named for d in domains):
        return "refused-by-policy"
    return "ok"


# -- §5, §6.2: windows and partners --------------------------------------------------------------


def next_window(window: dict[str, Any], now: int) -> int:
    """RP-7 §5: when the window open at `now` opened, or else when the next one opens."""
    every, at = window["every_s"], window["at_s"]
    start = (now - at) // every * every + at
    return start if now < start + window["length_s"] else start + every


EDGE_MARGIN_HZ = 50  # RP-7 §5: the room a window's signal keeps from each end of its segment


def window_allowed(occupied: list[int], country: str) -> bool:
    """RP-7 §5: the signal lies inside one segment of the country's table, 50 Hz from each end."""
    low, high = occupied
    m = EDGE_MARGIN_HZ
    return low <= high and any(a + m <= low and high + m <= b for a, b in SEGMENTS.get(country, []))


def records_to(partner: str, partners: dict[str, dict[str, Any]], now: int) -> bool:
    """RP-7 §6.2: in `partner`'s window, does a cut-off gateway send it its records?

    `partners` maps each partner to its `window` and, once called, the `online` of its last
    `WELCOME`.
    """
    if partners[partner].get("online", True):
        return True
    return not any(
        p != partner and s.get("online") and next_window(s["window"], now) - now <= HOLD_S
        for p, s in partners.items()
    )
