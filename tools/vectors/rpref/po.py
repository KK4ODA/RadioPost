# SPDX-License-Identifier: MIT OR Apache-2.0
"""A post office's API (RP-5) as a reference: one domain, its mailboxes and sessions, in memory.

`PostOffice.handle` takes a request (method, path, JSON body, bearer token) at the post office's
clock and returns the status and JSON body RP-5 says. It does what RP-5, with RP-1 and RP-2,
requires, as plainly as possible, and nothing about storage, mail or real time.
"""

from __future__ import annotations

import hashlib
import hmac
import re
import urllib.parse
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any

from . import cbor, forms, fwd, jws, mail, rp

# RP-5 §1: the HTTP status of each RP-0 §9.3 code. `not-authorized` is 401 when the request has
# no valid token, and 403 when the token may not do what is asked.
HTTP_STATUS = {
    "unsupported-version": 400,
    "malformed": 400,
    "credential-invalid": 422,
    "credential-expired": 422,
    "credential-revoked": 422,
    "credential-required": 422,
    "unknown-post-office": 422,
    "signature-invalid": 422,
    "time-skew": 422,
    "not-authorized": 403,
    "too-large": 413,
    "quota-exceeded": 507,
    "refused-by-policy": 403,
    "already-have": 409,
    "unknown-message": 404,
    "post-office-unreachable": 502,
    "busy": 429,
    "timeout": 504,
    "internal": 500,
}

SESSION_S = 3600  # how long a session lasts (RP-5 §5.2)
TOKEN_S = 3600  # how long a token lasts, at most (RP-5 §3.2)
NONCE_S = 300  # how long a login nonce is good for (RP-5 §3.1)
CREDENTIAL_S = 90 * 86400  # RP-1 §4.2
CUT_OFF_S = 900  # RP-7 §4.1: no copies poll for this long, and a gateway is cut off
ENTRY = re.compile(r"(?:[^@\s]+)?@[a-z0-9-]+(?:\.[a-z0-9-]+)+")  # RP-5 §6.5, in lowercase
CODE_S = 7 * 86400  # an enrollment code's life (RP-5 §8: within days)
POSTCARD_S = 30 * 86400  # a code sent by post (RP-5 §7.3: at least 30 days)
APPLICATION_S = 30 * 86400  # a pending application is kept (RP-5 §6.7: at least 14 days)
DECIDED_S = 7 * 86400  # a decided one is answered (RP-5 §6.7: at least 7 days)
CODE_ALPHABET = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ"  # read out by people: no 0, O, 1 or I
ACCOUNT = re.compile(r"[a-z0-9._-]{1,64}@[a-z0-9-]+(?:\.[a-z0-9-]+)+")  # RP-5 §6.7
CONTACT = re.compile(r"[^@\s]{1,64}@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+")
BASE_CALL = re.compile(r"[A-Z0-9]{1,10}")  # RP-0 §6.1's base
CALLSIGN = re.compile(
    r"(?:[A-Z0-9]{1,10}/)?[A-Z0-9]{1,10}(?:/[A-Z0-9]{1,10})?(?:-(?:1[0-5]|[0-9]))?"
)
GRANTABLE = {"send", "receive", "role"}  # RP-5 §7.3: an operator never grants `gateway`
STATES = ("listening", "session", "opening", "stopped")  # RP-5 §5.9
PROBLEM = re.compile(r"[a-z0-9-]{1,32}")  # RP-0 §9.7's names
MOST_PROBLEMS = 16  # RP-5 §5.9
LIST_MEMBERS = 1000  # RP-5 §6.9: a list's members, at most
LIST_OTHERS = 100  # RP-5 §6.9: its owners, senders and gateways, each at most
LIST_KEPT_S = 30 * 86400  # RP-5 §6.9: a list's messages are told for 30 days
LIST_SETS = ("owners", "senders", "members", "gateways")
ROLES = (("owner", "owners"), ("sender", "senders"), ("member", "members"))  # RP-5 §6.9

Response = tuple[int, dict[str, Any] | None]


def problem(name: str, status: int | None = None) -> Response:
    """RFC 9457 problem details with RP-5 §1's `code` and `name`."""
    code = status or HTTP_STATUS[name]
    title = name.replace("-", " ").capitalize()
    return code, {
        "type": "about:blank",
        "title": title,
        "status": code,
        "code": rp.ERRORS[name],
        "name": name,
    }


def operates(callsign: str) -> Response:
    """RP-5 §7.1: refused because it would make someone an operator; `operates` names the call."""
    status, body = problem("refused-by-policy")
    assert body is not None
    return status, {**body, "operates": callsign}


def refused(cid: str, name: str, text: str) -> dict[str, Any]:
    return {"id": cid, "status": "refused", "code": rp.ERRORS[name], "name": name, "text": text}


def _integer(v: Any) -> bool:
    return isinstance(v, int) and not isinstance(v, bool)


def status_report(body: Any, record: dict[str, Any], now: int) -> dict[str, Any] | None:
    """RP-5 §5.9: a gateway's report as its post office keeps it, or None when it is malformed.

    The record's channels only, matched by `dial_hz` and `modem`, each once, in the report's
    order; the problems each once, unknown names kept; `carried` to the hour, no later than `now`;
    empty lists and absent members left out; members it does not know ignored.
    """
    if not isinstance(body, dict) or body.get("state") not in STATES:
        return None
    channels = body.get("channels", [])
    problems = body.get("problems", [])
    carried = body.get("carried")
    if not isinstance(channels, list) or not isinstance(problems, list):
        return None
    for c in channels:
        if not (
            isinstance(c, dict)
            and _integer(c.get("dial_hz"))
            and isinstance(c.get("modem"), str)
            and isinstance(c.get("up"), bool)
        ):
            return None
    if len(problems) > MOST_PROBLEMS or not all(
        isinstance(n, str) and PROBLEM.fullmatch(n) for n in problems
    ):
        return None
    if carried is not None and not (_integer(carried) and carried >= 0):
        return None
    listed = {(c.get("dial_hz"), c.get("modem")) for c in record.get("channels", [])}
    kept_channels: list[dict[str, Any]] = []
    for c in channels:
        key = (c["dial_hz"], c["modem"])
        if key in listed and all((k["dial_hz"], k["modem"]) != key for k in kept_channels):
            kept_channels.append({"dial_hz": c["dial_hz"], "modem": c["modem"], "up": c["up"]})
    kept: dict[str, Any] = {"state": body["state"]}
    if kept_channels:
        kept["channels"] = kept_channels
    named = list(dict.fromkeys(problems))
    if named:
        kept["problems"] = named
    if carried is not None:
        kept["carried"] = min(carried, now) // 3600 * 3600
    return kept


def listens(record: dict[str, Any]) -> list[dict[str, int]] | None:
    """RP-5 §4.4: the windows a record lists in `listens`, those that do not hold left out.

    A window holds with integer `every_s` of 1 or more, `at_s` below it and `length_s` from 1 to
    `every_s`. None when no window holds or there is no `listens`: `hours` says, for people.
    """
    windows = record.get("listens")
    if not isinstance(windows, list):
        return None
    kept = []
    for w in windows:
        if not isinstance(w, dict):
            continue
        n = [w.get(k) for k in ("every_s", "at_s", "length_s")]
        if not all(isinstance(x, int) and not isinstance(x, bool) for x in n):
            continue
        every, at, length = n
        if every >= 1 and 0 <= at < every and 1 <= length <= every:
            kept.append({"every_s": every, "at_s": at, "length_s": length})
    return kept or None


# RP-0 §9.6: the kinds of antenna a gateway's channel names in its `station`
ANTENNAS = ("vertical", "dipole", "yagi", "j-pole", "collinear", "loop", "nvis", "whip", "other")


def _number(v: Any, lo: float, hi: float, *, above: bool = False, below: bool = False) -> Any:
    """`v` when it is a JSON number from `lo` to `hi` (strictly above `lo` with `above`, strictly
    below `hi` with `below`); None otherwise. A boolean is not a number."""
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        return None
    if (v <= lo if above else v < lo) or (v >= hi if below else v > hi):
        return None
    return v


def site(record: dict[str, Any]) -> dict[str, Any] | None:
    """RP-5 §4.4: where a gateway's antennas are, `site` read.

    `lat` from -90 to 90 and `lon` from -180 to 180, both needed; `agl_m` from 0 to 1000 kept when
    it holds and left out when it does not. None when there is no `site` or it does not hold.
    """
    s = record.get("site")
    if not isinstance(s, dict):
        return None
    lat, lon = _number(s.get("lat"), -90, 90), _number(s.get("lon"), -180, 180)
    if lat is None or lon is None:
        return None
    out: dict[str, Any] = {"lat": lat, "lon": lon}
    agl = _number(s.get("agl_m"), 0, 1000)
    if agl is not None:
        out["agl_m"] = agl
    return out


def station(channel: dict[str, Any]) -> dict[str, Any]:
    """RP-5 §4.4: how a gateway transmits and receives on a channel, its `station` read.

    Each member kept when it holds: `power_w` above 0, `antenna` a name of RP-0 §9.6, `agl_m` from
    0 to 1000, `gain_dbi` from -30 to 60, `azimuth_deg` from 0 to below 360. The others are left
    out, and `{}` when none holds or there is no `station`.
    """
    s = channel.get("station")
    if not isinstance(s, dict):
        return {}
    kept = {
        "power_w": _number(s.get("power_w"), 0, float("inf"), above=True),
        "antenna": s.get("antenna") if s.get("antenna") in ANTENNAS else None,
        "agl_m": _number(s.get("agl_m"), 0, 1000),
        "gain_dbi": _number(s.get("gain_dbi"), -30, 60),
        "azimuth_deg": _number(s.get("azimuth_deg"), 0, 360, below=True),
    }
    return {k: v for k, v in kept.items() if v is not None}


def _open_until(w: dict[str, int], t: int) -> int | None:
    """When the window open at `t` closes; None when it is not open then."""
    start = t - (t - w["at_s"]) % w["every_s"]
    return start + w["length_s"] if t < start + w["length_s"] else None


def _opens(w: dict[str, int], t: int) -> int:
    """When the window next opens after `t`."""
    start = t - (t - w["at_s"]) % w["every_s"]
    return start + w["every_s"] if start <= t else start


def listening(record: dict[str, Any], now: int) -> dict[str, Any]:
    """RP-5 §4.4: whether a gateway listens at `now`, and when that changes (`changes`).

    A gateway that lists no `listens` listens as `hours` says: `open` true and `changes` None.
    Windows that follow on, or overlap, are one stretch of listening; windows that cover every
    moment never close, and `changes` is None.
    """
    windows = listens(record)
    if windows is None:
        return {"open": True, "changes": None}
    t = now
    for _ in range(64):
        ends = [e for e in (_open_until(w, t) for w in windows) if e is not None]
        if not ends:
            break
        t = max(ends)
    else:
        # the windows cover every moment (one as long as its period, or several end to end)
        return {"open": True, "changes": None}
    if t > now:
        return {"open": True, "changes": t}
    return {"open": False, "changes": min(_opens(w, now) for w in windows)}


def gateway_list(
    home: str,
    home_gateways: list[dict[str, Any]],
    home_listed: bool,
    entries: list[dict[str, Any]],
    served: dict[str, dict[str, str]],
) -> dict[str, Any]:
    """RP-5 §4.4: the gateway list a reader (a client, or a post office for its users) makes.

    `home_gateways` is the home's own list, already checked; `home_listed` is its info document's
    `gateways: "listed"`; `entries` are the home's `/post-offices` (§4.3); `served` holds, by API,
    the `info` and `gateways` documents each post office answers with (an API missing from it is
    unreachable). Returns the APIs asked (`fetched`, each once), the records, each with the
    `post_office` that listed it, the `ambiguous` callsigns, and the lists `left_out`, by domain,
    with why.
    """
    result: dict[str, Any] = {
        "fetched": [],
        "gateways": [dict(g, post_office=home) for g in firsts(home_gateways)],
        "ambiguous": [],
        "left_out": {},
    }
    if home_listed:
        return result  # the home lets no other gateway in (§2)
    entries = [e for e in entries if e["domain"] != home]  # the home's list is taken already
    others: list[tuple[str, list[dict[str, Any]]]] = []
    for api in dict.fromkeys(e["api"] for e in entries):  # each API once, in order
        sharing = [e for e in entries if e["api"] == api]  # one post office, several domains
        result["fetched"].append(api)
        documents = served.get(api)
        verdict, payload = "unreachable", None
        if documents is not None:
            keys = {}
            for entry in sharing:  # a key of any of its entries
                for k in entry["keys"]:
                    public = jws.unb64u(k["public"])
                    good = public is not None and len(public) == 32
                    if good and rp.kid(public).hex() == k["kid"]:
                        keys[k["kid"]] = public
            verdict, payload = jws.verify(
                documents["gateways"], jws.accepted_keys(keys, documents.get("info"))
            )
        if verdict != "ok" or payload is None:
            for entry in sharing:
                result["left_out"][entry["domain"]] = verdict
            continue
        others.append((sharing[0]["domain"], payload["gateways"]))
    result["gateways"], result["ambiguous"] = merge_lists(home, home_gateways, others)
    return result


def firsts(records: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """RP-5 §4.4: a list that names a callsign twice counts once, by its first record."""
    seen: set[str] = set()
    out = []
    for g in records:
        if g["callsign"] not in seen:
            seen.add(g["callsign"])
            out.append(g)
    return out


def merge_lists(
    home: str, home_gateways: list[dict[str, Any]], others: list[tuple[str, list[dict[str, Any]]]]
) -> tuple[list[dict[str, Any]], list[str]]:
    """RP-5 §4.4: the home's records, then each other list's, each with the `post_office` that
    listed it; a callsign the home lists comes only from the home, and one in two other lists is
    ambiguous."""
    out = [dict(g, post_office=home) for g in firsts(home_gateways)]
    home_calls = {g["callsign"] for g in home_gateways}
    counted: dict[str, int] = {}
    for domain, records in others:
        for g in firsts(records):
            if g["callsign"] not in home_calls:  # the home's record wins
                counted[g["callsign"]] = counted.get(g["callsign"], 0) + 1
                out.append(dict(g, post_office=domain))
    return out, sorted(c for c, n in counted.items() if n > 1)


@dataclass
class Waiting:
    """A message in a mailbox, with the air form the post office made for it once (RP-5 §5.3)."""

    serial: int
    air: bytes
    sender: str
    subject: str
    priority: int
    picked: bool = False
    third_party: bool = False  # RP-6 §5.1: the sender is not shown to be licensed
    picked_at: int = 0  # when the post office learned it was picked up (RP-5 §6.9)

    @property
    def cid(self) -> bytes:
        return rp.content_id(rp.air_decode(self.air))

    def entry(self) -> dict[str, Any]:
        return {
            "serial": self.serial,
            "id": rp.id_text(self.cid),
            "from": self.sender,
            "subject": self.subject,
            "size": len(self.air),
            "priority": self.priority,
            "held": bool(cbor.decode(rp.air_decode(self.air)).get(11, 0) & 2),
            "third_party": self.third_party,
        }


@dataclass
class Session:
    sid: str
    gateway: str
    address: str
    statement: dict[int, Any]
    waiting: list[int]
    expires: int
    gateway_session: str  # RP-3's session ID, for the Radio-Path header (RP-6 §3.2)


@dataclass
class PostOffice:
    domains: list[str]
    base_url: str
    secret: bytes  # the key that signs credentials
    public: bytes
    known: dict[str, list[dict[str, Any]]]  # every post office's keys, for RP-1 §5
    draw: Callable[[str, int], bytes]  # published randomness, so the answers repeat
    revoked: dict[str, dict[str, list[Any]]] = field(default_factory=dict)
    now: int = 0
    mailboxes: dict[str, list[Waiting]] = field(default_factory=dict)
    had: set[bytes] = field(default_factory=set)
    settings: dict[str, dict[str, Any]] = field(default_factory=dict)
    accept: dict[str, list[str]] = field(default_factory=dict)  # accept lists (RP-5 §6.5)
    routes: list[dict[str, Any]] = field(default_factory=list)  # radio routes (RP-7 §6)
    last_poll: dict[str, int] = field(default_factory=dict)  # gateway -> its last copies poll
    forwarded: dict[str, list[tuple[str, str, int]]] = field(default_factory=dict)  # RP-7 §4.1
    cut: set[str] = field(default_factory=set)  # gateways counted cut off (RP-7 §4.1)
    picked_locally: dict[str, set[bytes]] = field(default_factory=dict)  # RP-7 §4.4, not yet here
    gateways: dict[str, dict[str, Any]] = field(default_factory=dict)
    # RP-5 §4.4: the gateway lists of the post offices it knows, as fetched and checked, by
    # domain: `api` and `gateways`
    listed: dict[str, dict[str, Any]] = field(default_factory=dict)
    acked: dict[str, int] = field(default_factory=dict)  # each gateway's acknowledged items
    copies: dict[str, list[dict[str, Any]]] = field(default_factory=dict)
    codes: dict[str, dict[str, Any]] = field(default_factory=dict)
    challenges: dict[bytes, int] = field(default_factory=dict)
    tokens: dict[str, dict[str, Any]] = field(default_factory=dict)
    sessions: dict[str, Session] = field(default_factory=dict)
    replay: dict[tuple[str, bytes], int] = field(default_factory=dict)
    held: dict[bytes, bytes] = field(default_factory=dict)  # RP-6 §2.5: attachments by ref
    max_air_bytes: int = 65536  # RP-5 §4.1
    issued: int = 0  # how many random values drawn, so each draw is new
    next_serial: int = 1  # the serial of the next credential this post office issues
    operators: list[str] = field(default_factory=list)  # RP-5 §7.1; none, no operator endpoints
    applications_open: bool = False  # RP-5 §4.1 `applications`
    approval: str | None = None  # RP-5 §4.1, §6.7: `automatic` on a test post office
    device_grants: bool = False  # RP-5 §4.1 `device_grants`, §6.10
    grants_used: dict[bytes, int] = field(default_factory=dict)  # RP-5 §6.10: id -> expires
    applications: dict[str, dict[str, Any]] = field(default_factory=dict)  # RP-5 §6.7, by ID
    accounts: set[str] = field(default_factory=set)
    names: dict[str, str] = field(default_factory=dict)  # display names (RP-6 §3.1)
    credentials: dict[int, dict[str, Any]] = field(default_factory=dict)  # issued, by serial
    serials_of: dict[bytes, list[int]] = field(default_factory=dict)  # by device key (RP-5 §6.2)
    # RP-5 §4.4: when each registered gateway last reached it, its own credential's login, poll
    # or status report
    seen: dict[str, int] = field(default_factory=dict)
    # RP-5 §5.9: each registered gateway's last status report, as kept, and when it came
    status: dict[str, dict[str, Any]] = field(default_factory=dict)
    # RP-5 §4.7, §6.8: templates by fingerprint, as their CBOR: the published ones, and those
    # handed in
    published: dict[bytes, bytes] = field(default_factory=dict)
    templates: dict[bytes, bytes] = field(default_factory=dict)
    # RP-5 §6.9: its lists by address, each `name` and the four sets
    lists: dict[str, dict[str, Any]] = field(default_factory=dict)
    # RP-5 §6.9: the messages its lists took, oldest first: `list`, `id`, `from`, `subject`,
    # `taken`, `members`
    list_messages: list[dict[str, Any]] = field(default_factory=list)
    # RP-5 §5.8: the last `list` item placed at each gateway for each list, as (senders, members)
    list_placed: dict[str, dict[str, tuple[list[str], list[str]]]] = field(default_factory=dict)
    # RP-5 §6.13, §7.9: each role mailbox's trustees, by its address
    trustees: dict[str, list[str]] = field(default_factory=dict)

    # -- what happens outside the API --------------------------------------------------------------

    def fresh(self, what: str, n: int) -> bytes:
        self.issued += 1
        return self.draw(f"post office {what} {self.issued}", n)

    def deliver(
        self,
        address: str,
        serial: int,
        air: bytes,
        *,
        sender: str,
        subject: str,
        priority: int,
        third_party: bool,
        also: list[str] | None = None,
    ) -> None:
        """Mail arrives for a user (RP-6); copies go to the user's usual gateways (§5.8), and to
        `also`, the gateways of the lists it came through (§6.9), each gateway once."""
        self._sweep()
        waiting = Waiting(serial, air, sender, subject, priority, third_party=third_party)
        self.mailboxes.setdefault(address, []).append(waiting)
        gateways = list(self.settings.get(address, {}).get("usual_gateways", []))
        gateways += [g for g in also or [] if g not in gateways]
        for callsign in gateways:
            found = self._record_of(callsign)
            record = found[0] if found is not None else None
            if record is None or not record.get("copies"):
                continue
            item = self._copy_item(address, waiting, record)
            self.copies.setdefault(callsign, []).append(item)
            if self._cut_off(callsign):
                self._place_forward(callsign, address, waiting, item)

    def _copy_item(self, address: str, waiting: Waiting, record: dict[str, Any]) -> dict[str, Any]:
        item = {"kind": "copy", "address": address, **waiting.entry()}
        del item["held"]
        if len(waiting.air) <= record["copies"]["max_air_bytes"]:
            item["air"] = jws.b64u(waiting.air)
        item["expires"] = self.now + record["copies"]["days"] * 86400
        return item

    def _cut_off(self, callsign: str) -> bool:
        """RP-7 §4.1: a gateway that has polled before, but not for 15 minutes."""
        last = self.last_poll.get(callsign)
        return last is not None and self.now - last >= CUT_OFF_S

    def _sweep(self) -> None:
        """RP-7 §4.1: a gateway counted cut off for the first time has the copies it never
        acknowledged forwarded: it may not hold them. Those it acknowledged, it holds."""
        for callsign in sorted(self.last_poll):
            if callsign in self.cut or not self._cut_off(callsign):
                continue
            self.cut.add(callsign)
            for item in self.copies.get(callsign, [])[self.acked.get(callsign, 0) :]:
                if item["kind"] != "copy":
                    continue
                address = item["address"]
                waiting = next(
                    (
                        w
                        for w in self.mailboxes.get(address, [])
                        if w.serial == item["serial"] and not w.picked
                    ),
                    None,
                )
                if waiting is not None:
                    self._place_forward(callsign, address, waiting, item)
        self._place_lists()

    def _reach(self, name: str) -> list[str]:
        """RP-5 §5.8: the gateways a list's members are told to: its own `gateways`, then its
        members' usual gateways, each once, those whose records hold copies."""
        lst = self.lists[name]
        named = list(lst["gateways"])
        for member in lst["members"]:
            named += self.settings.get(member, {}).get("usual_gateways", [])
        out: list[str] = []
        for callsign in named:
            found = self._record_of(callsign)
            if callsign not in out and found is not None and found[0].get("copies"):
                out.append(callsign)
        return out

    def _place_lists(self) -> None:
        """RP-5 §5.8: a `list` item wherever the last one placed would differ from the list as it
        stands, and one with no senders or members where a gateway left the reach or the list
        went."""
        for name in sorted(self.lists):
            lst = self.lists[name]
            now = (list(lst["senders"]), list(lst["members"]))
            for callsign in self._reach(name):
                if self.list_placed.get(callsign, {}).get(name) != now:
                    self._list_item(callsign, name, *now)
        for callsign in sorted(self.list_placed):
            for name, (_, members) in sorted(self.list_placed[callsign].items()):
                if members and (name not in self.lists or callsign not in self._reach(name)):
                    self._list_item(callsign, name, [], [])

    def _list_item(self, callsign: str, name: str, senders: list[str], members: list[str]) -> None:
        item = {"kind": "list", "address": name, "senders": senders, "members": members}
        self.copies.setdefault(callsign, []).append(item)
        self.list_placed.setdefault(callsign, {})[name] = (senders, members)

    def _place_forward(
        self, cut: str, address: str, waiting: Waiting, copy: dict[str, Any]
    ) -> None:
        """RP-7 §4.1, §4.2: a forward item, with its signed placement, at each route's `via`."""
        for route in self.routes:
            if cut not in route["users_at"] or self._record_of(route["via"]) is None:
                continue  # RP-7 §6.1: a `via` no list names, or an ambiguous one, places nothing
            body = {
                1: 1,
                2: address,
                3: waiting.serial,
                4: waiting.cid,
                5: cut,
                6: copy["expires"],
            }
            placement = fwd.make_placement(body, self.secret)
            item = {**copy, "kind": "forward", "gateway": cut, "placement": jws.b64u(placement)}
            self.copies.setdefault(route["via"], []).append(item)
            self.forwarded.setdefault(cut, []).append((route["via"], address, waiting.serial))

    def _add_code(
        self, code: str, address: str, operator: str, flags: int, life: int = CODE_S
    ) -> None:
        """An enrollment code (RP-5 §6.1); the account exists from now, for mail to arrive."""
        self.accounts.add(address)
        self.codes[code] = {
            "address": address,
            "operator": operator,
            "flags": flags,
            "expires": self.now + life,
        }

    def _new_code(self) -> str:
        """Eight characters from a 32-letter alphabet, in two groups: `7Q4F-AZ9K`."""
        raw = self.fresh("code", 8)
        chars = "".join(CODE_ALPHABET[b % len(CODE_ALPHABET)] for b in raw)
        return f"{chars[:4]}-{chars[4:]}"

    def issue(self, address: str, operator: str, device: bytes, flags: int) -> bytes:
        serial = self.next_serial
        self.next_serial += 1
        self.accounts.add(address)
        self.serials_of.setdefault(device, []).append(serial)
        self.credentials[serial] = {
            "address": address,
            "operator": operator,
            "device": device,
            "flags": flags,
            "expires": self.now + CREDENTIAL_S,
        }
        body = {
            1: 1,
            2: serial,
            3: address,
            4: operator,
            5: device,
            6: self.now,
            7: self.now + CREDENTIAL_S,
            9: flags,
        }
        return rp.make_credential(body, self.secret)[3]

    # -- requests ----------------------------------------------------------------------------------

    def handle(
        self, method: str, path: str, body: dict[str, Any] | None, token: str | None
    ) -> Response:
        route, _, query = path.partition("?")
        parts = route.strip("/").split("/")
        self._sweep()
        if (method, route) == ("POST", "/auth/challenge"):
            return self.challenge()
        if (method, route) == ("POST", "/auth/token"):
            return self.login(body or {})
        if (method, route) == ("POST", "/enroll"):
            return self.enroll(body or {})
        if (method, route) == ("POST", "/applications"):
            return self._apply(body or {})
        if method == "GET" and len(parts) == 2 and parts[0] == "applications":
            return self._application(parts[1])
        if method == "GET" and len(parts) == 2 and parts[0] == "forms":
            return self._form(parts[1])
        if parts[0] == "office" and not self.operators:
            return problem("unknown-message", 404)  # RP-5 §7.1: not offered
        user = self.authorise(token)
        if isinstance(user, tuple):
            return user
        if parts[0] == "office":
            if not self._is_operator(user):
                return problem("not-authorized")
            return self._office(method, parts[1:], body or {}, (user[3], user[4]))
        is_gateway = bool(user[9] & rp.FLAGS["gateway"])
        gateway_routes = {
            "sessions",
            "reports",
            "copies",
            "status",
            "radio-applications",
            "relayed",
        }
        anyone = {"/credentials"}  # gateways renew their credentials too (§6.2)
        if route not in anyone and (parts[0] in gateway_routes) != is_gateway:
            return problem("not-authorized")
        if (method, route) == ("POST", "/sessions"):
            return self.open_session(user, body or {})
        if parts[0] == "sessions" and len(parts) >= 2:
            return self.in_session(user, method, parts[1], parts[2:], body or {})
        if (method, route) == ("POST", "/reports"):
            return self.reports(user, body or {})
        if (method, route) == ("POST", "/relayed"):
            return self._relayed(body or {})
        if (method, route) == ("POST", "/radio-applications"):
            return self._radio_apply(user[4], body or {})
        if (method, route) == ("GET", "/copies"):
            return self.poll(user, query)
        if (method, route) == ("POST", "/copies/ack"):
            return self._ack(user, body or {})
        if route == "/status" and method in {"PUT", "DELETE"}:
            return self._status(user, method, body)
        if route == "/settings":
            if method == "PUT":
                self.settings[user[3]] = dict(body or {})
                return 204, None
            return 200, self.settings.get(user[3], {})
        if (method, route) == ("POST", "/gateways"):
            return self.register(user, body or {})
        if method == "PUT" and len(parts) == 2 and parts[0] == "gateways":
            return self._update_own(user, parts[1], body or {})
        if method == "DELETE" and len(parts) == 2 and parts[0] == "gateways":
            return self._withdraw_own(user, parts[1])
        if (method, route) == ("POST", "/credentials"):
            return 200, {"credential": jws.b64u(self.renewed(user))}
        if (method, route) == ("POST", "/direct"):
            return self.direct(user, body or {})
        if route == "/accept-list":
            return self.accept_list(user[3], method, body or {})
        if method == "PUT" and len(parts) == 2 and parts[0] == "forms":
            return self._hand_in(parts[1], body or {})
        if parts[0] == "lists":
            return self._lists(user, method, parts[1:], body or {})
        if parts[0] == "roles":
            return self._roles(user, method, parts[1:], body or {})
        return problem("unknown-message", 404)

    @staticmethod
    def _fingerprint(text: str) -> bytes | None:
        """RP-5 §4.7: a fingerprint as the path writes it, 16 lowercase hex digits."""
        if len(text) != 16 or any(c not in "0123456789abcdef" for c in text):
            return None
        return bytes.fromhex(text)

    def _form(self, text: str) -> Response:
        """RP-5 §4.7: a template by its fingerprint."""
        fp = self._fingerprint(text)
        if fp is None:
            return problem("malformed")
        held = self.published.get(fp) or self.templates.get(fp)
        if held is None:
            return problem("unknown-message", 404)
        return 200, {"template": jws.b64u(held)}

    def _hand_in(self, text: str, body: dict[str, Any]) -> Response:
        """RP-5 §6.8: a template handed in, kept when it is one and is the one named."""
        fp = self._fingerprint(text)
        given = body.get("template")
        if fp is None or not isinstance(given, str):
            return problem("malformed")
        data = jws.unb64u(given)
        if data is None:
            return problem("malformed")
        if len(data) > 65536:
            return problem("too-large")
        if forms.read_template(data) is None or hashlib.sha256(data).digest()[:8] != fp:
            return problem("malformed")
        if fp not in self.published:
            self.templates[fp] = data
        return 200, {"fingerprint": text}

    def authorise(self, token: str | None) -> dict[int, Any] | Response:
        """RP-5 §2: the credential body behind a valid bearer token, or 401."""
        held = self.tokens.get(token or "")
        if held is None or held["expires"] <= self.now:
            return problem("not-authorized", 401)
        return held["body"]

    def challenge(self) -> Response:
        nonce = self.fresh("nonce", 32)
        self.challenges[nonce] = self.now + NONCE_S
        return 200, {"nonce": jws.b64u(nonce), "expires": self.now + NONCE_S}

    def login(self, body: dict[str, Any]) -> Response:
        nonce = jws.unb64u(body.get("nonce", ""))
        if nonce is None or self.challenges.pop(nonce, 0) <= self.now:
            return problem("not-authorized", 401)
        credential = jws.unb64u(body.get("credential", ""))
        signature = jws.unb64u(body.get("signature", ""))
        if credential is None or signature is None:
            return problem("malformed")
        result, cbody = rp.verify_credential(credential, self.known, self.revoked, self.now, [])
        if result != "ok" or cbody is None:
            return problem(result)
        signed = nonce + self.base_url.encode("utf-8")
        if not rp.verify(rp.CTX_LOGIN, signed, signature, cbody[5]):
            return problem("signature-invalid")
        token = "tok_" + jws.b64u(self.fresh("token", 18))
        expires = min(self.now + TOKEN_S, cbody[7])
        self.tokens[token] = {"body": cbody, "expires": expires}
        answer = {
            "token": token,
            "expires": expires,
            "address": cbody[3],
            "operator": cbody[4],
            "flags": cbody[9],
        }
        if self.operators and self._is_operator(cbody):
            answer["office"] = True  # RP-5 §3.2
        if cbody[9] & rp.FLAGS["gateway"]:
            self._saw(cbody)
        return 200, answer

    def _own_gateway(self, cbody: dict[int, Any]) -> str | None:
        """RP-5 §5.9: the callsign a gateway is registered under here, when this credential is its
        own: its `operator` registered here, its `address` at one of this post office's domains."""
        found = self._registered(cbody[4])
        mine = cbody[3].rpartition("@")[2].lower() in self.domains
        return found if found is not None and mine else None

    def _saw(self, cbody: dict[int, Any]) -> None:
        """RP-5 §4.4: a registered gateway reached this post office now, with its own credential."""
        found = self._own_gateway(cbody)
        if found is not None:
            self.seen[found] = self.now

    def _status(
        self, gateway: dict[int, Any], method: str, body: dict[str, Any] | None
    ) -> Response:
        """RP-5 §5.9: a gateway's status report, or its withdrawal, from its own credential."""
        found = self._registered(gateway[4])
        if found is None:
            return problem("unknown-message", 404)
        if self._own_gateway(gateway) is None:
            return problem("not-authorized")
        if method == "DELETE":
            self.status.pop(found, None)
            return 204, None
        kept = status_report(body, self.gateways[found], self.now)
        if kept is None:
            return problem("malformed")
        self.status[found] = {"report": kept, "reported": self.now}
        self._saw(gateway)
        return 204, None

    def _is_operator(self, cbody: dict[int, Any]) -> bool:
        """RP-5 §7.1: a credential this post office issued, to one of its operators, no gateway."""
        return (
            cbody[3].rpartition("@")[2] in self.domains
            and cbody[4] in self.operators
            and not cbody[9] & rp.FLAGS["gateway"]
        )

    def check_session(
        self, body: dict[str, Any], gateway: str, clock: int
    ) -> tuple[dict[int, Any], dict[int, Any], Response | None]:
        """RP-5 §5.2, §5.6: the credential (at `clock`) and the statement (RP-1 §5, §6.3).

        Returns the statement, the credential's body and None, or empty maps and the problem to
        answer with.
        """
        raw = [jws.unb64u(body.get(k, "")) for k in ("statement", "signature", "credential")]
        statement_raw, signature, credential = raw
        if statement_raw is None or signature is None or credential is None:
            return {}, {}, problem("malformed")
        try:
            stmt = cbor.decode(statement_raw)
        except cbor.NotCanonical:
            return {}, {}, problem("malformed")
        started = body["started"]
        need = ["receive"] + (["send"] if stmt.get(6) else [])
        result, cbody = rp.verify_credential(credential, self.known, self.revoked, clock, need)
        if result != "ok" or cbody is None:
            return {}, {}, problem(result)
        seen = [k for k, t in self.replay.items() if started - t < rp.REPLAY_S]
        # RP-5 §5.2: the gateway issued a challenge-form statement's challenge and checked it
        # (RP-1 §6.3 step 6); the post office takes it as issued, once.
        challenge = stmt.get(7)
        if challenge is not None and (stmt[1], challenge) in seen:
            challenge = None
        result = rp.verify_statement(
            stmt, signature, cbody, me=gateway, now=started, challenge=challenge, seen=seen
        )
        if result != "ok":
            return {}, {}, problem(result)
        return stmt, cbody, None

    def open_session(self, gateway: dict[int, Any], body: dict[str, Any]) -> Response:
        stmt, cbody, failed = self.check_session(body, gateway[4], self.now)
        if failed is not None:
            return failed
        if abs(body["started"] - self.now) > rp.TIME_WINDOW_S:
            return problem("time-skew")
        if 5 in stmt or 7 in stmt:
            self.replay[stmt[1], stmt.get(5, stmt.get(7))] = body["started"]
        mailbox = self.mailboxes.get(stmt[1], [])
        waiting = sorted(
            (w for w in mailbox if not w.picked), key=lambda w: (-w.priority, w.serial)
        )
        accept, decline = [], []
        for cid in stmt.get(6, []):
            if cid in self.had:
                decline.append({"id": rp.id_text(cid), "code": 14, "name": "already-have"})
            else:
                accept.append({"id": rp.id_text(cid), "offset": 0})
        sid = "s_" + jws.b64u(self.fresh("session", 12))
        session = Session(
            sid,
            gateway[4],
            stmt[1],
            stmt,
            [w.serial for w in waiting],
            self.now + SESSION_S,
            body.get("gateway_session", ""),
        )
        self.sessions[sid] = session
        answer = {
            "session": sid,
            "expires": session.expires,
            "waiting": [w.entry() for w in waiting],
            "more": 0,
            "accept": accept,
            "decline": decline,
        }
        if body.get("renew"):
            answer["credential"] = jws.b64u(self.renewed(cbody))
        return 201, answer

    def in_session(
        self,
        gateway: dict[int, Any],
        method: str,
        sid: str,
        rest: list[str],
        body: dict[str, Any],
    ) -> Response:
        session = self.sessions.get(sid)
        if session is None or session.gateway != gateway[4] or session.expires <= self.now:
            return problem("unknown-message", 404)
        mailbox = {w.serial: w for w in self.mailboxes.get(session.address, [])}
        if method == "DELETE" and not rest:
            del self.sessions[sid]
            return 204, None
        if method == "GET" and len(rest) == 2 and rest[0] == "messages":
            serial = int(rest[1])
            if serial not in session.waiting:
                return problem("unknown-message")
            w = mailbox[serial]
            return 200, {"serial": serial, "id": rp.id_text(w.cid), "air": jws.b64u(w.air)}
        if method == "POST" and rest == ["messages"]:
            return 200, {"results": self.take(session.statement, body.get("messages", []))}
        if method == "POST" and rest == ["pickups"]:
            serials = body.get("serials", [])
            if any(s not in session.waiting for s in serials):
                return problem("unknown-message")
            self.picked_up(session.address, serials)
            return 204, None
        if method == "POST" and rest == ["files"]:
            return self._files(session, mailbox, body)
        return problem("unknown-message", 404)

    def _files(
        self, session: Session, mailbox: dict[int, Waiting], body: dict[str, Any]
    ) -> Response:
        """RP-5 §5.3, RP-6 §2.5: held attachments asked for, sent in new messages."""
        asked = body.get("files")
        if not isinstance(asked, list) or not asked:
            return problem("malformed")
        by_message: dict[int, list[dict[int, Any]]] = {}  # serial -> held entries, in order
        for entry in asked:
            serial = entry.get("serial") if isinstance(entry, dict) else None
            ref = jws.unb64u(entry.get("ref", "")) if isinstance(entry, dict) else None
            if not isinstance(serial, int) or isinstance(serial, bool) or not ref:
                return problem("malformed")
            if serial not in mailbox:  # picked up or not: the user reads the list once it came
                return problem("unknown-message")
            original = cbor.decode(rp.air_decode(mailbox[serial].air))
            listed = next((h for h in original.get(12, []) if h.get(4) == ref), None)
            if listed is None or ref not in self.held:
                return problem("unknown-message")
            chosen = by_message.setdefault(serial, [])
            if listed not in chosen:
                chosen.append(listed)
        made: list[tuple[Waiting, bytes]] = []
        for serial, entries in by_message.items():
            original_waiting = mailbox[serial]
            original = cbor.decode(rp.air_decode(original_waiting.air))
            group: list[dict[int, Any]] = []
            for listed in entries:
                if self._held_air(session.address, original, [*group, listed]) is not None:
                    group.append(listed)
                    continue
                if not group:
                    return problem("too-large", 413)
                made.append((original_waiting, self._held_air(session.address, original, group)))
                group = [listed]
                if self._held_air(session.address, original, group) is None:
                    return problem("too-large", 413)
            made.append((original_waiting, self._held_air(session.address, original, group)))
        for original_waiting, air in made:
            serial = max((w.serial for w in self.mailboxes.get(session.address, [])), default=0) + 1
            message = cbor.decode(rp.air_decode(air))
            self.deliver(
                session.address,
                serial,
                air,
                sender=message[2],
                subject=message[6],
                priority=message.get(9, 0),
                third_party=original_waiting.third_party,
            )
        return 202, None

    def _held_air(
        self, address: str, original: dict[int, Any], listed: list[dict[int, Any]]
    ) -> bytes | None:
        """RP-6 §2.5: the message bringing these held attachments, or None when its air form is
        over `max_air_bytes`."""
        files = [{"name": h[1], "type": h[2], "data": self.held[h[4]]} for h in listed]
        fields: dict[str, Any] = {
            "v": 1,
            "from": "postmaster@" + address.rpartition("@")[2],
            "to": [address],
            "date": self.now,
            "subject": "Attachments: " + original.get(6, ""),
            "body": "".join(f"{f['name']}, {len(f['data'])} bytes\n" for f in files),
            "files": files,
            "reply_to": rp.content_id(cbor.encode(original)),
        }
        if original.get(9):
            fields["priority"] = original[9]
        air = rp.air_form(mail.encode_fields(fields), 0)
        return air if len(air) <= self.max_air_bytes else None

    def take(self, stmt: dict[int, Any], messages: list[dict[str, Any]]) -> list[dict[str, Any]]:
        """RP-5 §5.4, in its order: in the statement, decodes to its ID, from the address."""
        results = []
        for m in messages:
            text = m["id"]
            air = jws.unb64u(m.get("air", ""))
            cid = rp.id_bytes(text)
            if cid is None or cid not in stmt.get(6, []):
                results.append(refused(text, "not-authorized", "not in the session's statement"))
                continue
            try:
                canonical = rp.air_decode(air or b"")
            except ValueError:
                canonical = b""
            if rp.content_id(canonical) != cid:
                results.append(refused(text, "malformed", "the air form is not this message"))
                continue
            if not rp.same_address(str(cbor.decode(canonical).get(2)), stmt[1]):
                results.append(refused(text, "not-authorized", "not from the statement's address"))
                continue
            barred = self._barred_list(cbor.decode(canonical))
            if barred is not None:
                results.append(
                    refused(text, "not-authorized", f"only its senders write to {barred}")
                )
                continue
            status = "duplicate" if cid in self.had else "accepted"
            self.had.add(cid)
            if status == "accepted":
                self.written_to(stmt[1], cbor.decode(canonical))
                self._deliver_here(canonical)
            results.append({"id": text, "status": status})
        return results

    def _deliver_here(self, canonical: bytes, has_it: str = "") -> None:
        """Mail between this post office's own accounts goes to their radio mailboxes at once."""
        message = cbor.decode(canonical)
        air = rp.air_form(canonical, 0)
        named = self._named_lists(message)
        written = [rp.address(a) for a in message.get(3, []) + message.get(4, [])]
        # RP-5 §6.9: a list's members after the message's own addresses, each once, not the sender
        expanded: list[str] = []
        gateways: dict[str, list[str]] = {}  # each member's lists' gateways (§5.8)
        for name in named:
            for member in self.lists[name]["members"]:
                if rp.same_address(member, message[2]):
                    continue
                if member not in written and member not in expanded:
                    expanded.append(member)
                held = gateways.setdefault(member, [])
                held += [g for g in self.lists[name]["gateways"] if g not in held]
        for address in written + expanded:  # accounts are kept in lowercase (RP-0 §6.2)
            if address.rpartition("@")[2] not in self.domains or rp.same_address(address, has_it):
                continue
            if address not in self.accounts and address not in self.mailboxes:
                continue  # postmaster@, an email-only member, a list: no radio mailbox (RP-6 §2.6)
            serial = max((w.serial for w in self.mailboxes.get(address, [])), default=0) + 1
            fields = {"sender": message[2], "subject": message[6], "priority": message.get(9, 0)}
            also = gateways.get(address)
            self.deliver(address, serial, air, **fields, third_party=False, also=also)
            self._picked_locally_here(address)
        for name in named:
            members = [m for m in self.lists[name]["members"] if not rp.same_address(m, message[2])]
            self.list_messages.append(
                {
                    "list": name,
                    "id": rp.id_text(rp.content_id(canonical)),
                    "from": message[2],
                    "subject": message[6],
                    "taken": self.now,
                    "members": members,
                }
            )

    def _picked_locally_here(self, address: str) -> None:
        """RP-5 §5.6 `local_pickups`: mark what the user already picked up at a gateway."""
        cids = self.picked_locally.get(address, set())
        serials = [w.serial for w in self.mailboxes.get(address, []) if w.cid in cids]
        self.picked_up(address, serials)

    def direct(self, user: dict[int, Any], body: dict[str, Any]) -> Response:
        """RP-5 §6.6: the user's station-to-station sessions (RP-3 §10), checked, then filed."""
        out: list[dict[str, Any]] = []
        for s in body.get("sessions", []):
            checked = self._check_direct(user, s)
            if isinstance(checked, str):
                out.append({"code": rp.ERRORS[checked], "name": checked})
                continue
            mine, theirs = checked
            results = [self._sent_direct(mine, theirs, m) for m in s.get("sent", [])]
            results += [self._received_direct(mine, theirs, m) for m in s.get("received", [])]
            out.append({"results": results})
        return 200, {"sessions": out}

    def _check_direct(
        self, user: dict[int, Any], s: dict[str, Any]
    ) -> str | tuple[dict[int, Any], dict[int, Any]]:
        """RP-5 §6.6's checks, in order: the error name, or the two statements."""
        started, role = s.get("started", 0), s.get("role")
        proofs = self._direct_proofs(s)
        if proofs is None or role not in {"caller", "called"}:
            return "malformed"
        caller, called = (0, 1) if role == "caller" else (1, 0)
        caller_nonce = self._caller_nonce(s, proofs[caller][1])
        if caller_nonce is None:
            return "malformed"
        need = (["send"] if s.get("sent") else []) + (["receive"] if s.get("received") else [])
        bodies = []
        for (credential, _, _), flags in zip(
            proofs, [need, ["send"] if s.get("received") else []], strict=True
        ):
            result, cbody = rp.verify_credential(
                credential, self.known, self.revoked, started, flags
            )
            if result != "ok" or cbody is None:
                return result
            bodies.append(cbody)
        if bodies[0][3] != user[3] or user[3].rpartition("@")[2] not in self.domains:
            return "not-authorized"
        (_, cstmt, csig), (_, dstmt, dsig) = proofs[caller], proofs[called]
        # station to station, both sides clients: callsigns compared by their base (RP-1 §6.3);
        # in challenge form, the challenge is the station called's, which checked it
        result = rp.verify_statement(
            cstmt,
            csig,
            bodies[caller],
            me=bodies[called][4],
            now=started,
            challenge=cstmt.get(7),
            verifier="client",
        )
        if result == "ok":
            result = rp.verify_statement(
                dstmt,
                dsig,
                bodies[called],
                me=bodies[caller][4],
                now=started,
                verifier="client",
                sent_nonce=caller_nonce,
            )
        if result != "ok":
            return result
        return proofs[0][1], proofs[1][1]

    @staticmethod
    def _caller_nonce(s: dict[str, Any], stmt: dict[int, Any]) -> bytes | None:
        """The caller's HELLO nonce: its statement's, or in challenge form, which holds none, the
        report's `nonce` (RP-5 §6.6). None when it has none of 8 bytes."""
        if 7 not in stmt:
            return stmt.get(5)
        given = s.get("nonce")
        nonce = jws.unb64u(given) if isinstance(given, str) else None
        return nonce if nonce is not None and len(nonce) == 8 else None

    @staticmethod
    def _direct_proofs(s: dict[str, Any]) -> list[tuple[bytes, dict[int, Any], bytes]] | None:
        """Each side's credential, statement and signature, decoded; None if one does not."""
        proofs = []
        for side in ("mine", "theirs"):
            p = s.get(side, {})
            raw = [jws.unb64u(p.get(k, "")) for k in ("credential", "statement", "signature")]
            if raw[0] is None or raw[1] is None or raw[2] is None:
                return None
            try:
                proofs.append((raw[0], cbor.decode(raw[1]), raw[2]))
            except cbor.NotCanonical:
                return None
        return proofs

    @staticmethod
    def _direct_message(stmt: dict[int, Any], m: dict[str, Any]) -> tuple[str, bytes] | None:
        """The message's text ID and canonical encoding, if its statement lists it and it is it."""
        cid = rp.id_bytes(m.get("id", ""))
        try:
            canonical = rp.air_decode(jws.unb64u(m.get("air", "")) or b"")
        except ValueError:
            return None
        if cid is None or cid not in stmt.get(6, []) or rp.content_id(canonical) != cid:
            return None
        if not rp.same_address(str(cbor.decode(canonical).get(2)), stmt[1]):
            return None
        return m["id"], canonical

    def _sent_direct(
        self, mine: dict[int, Any], theirs: dict[int, Any], m: dict[str, Any]
    ) -> dict[str, Any]:
        """Sent by the user: taken as mail it sent, sent on to all but the station that has it."""
        found = self._direct_message(mine, m)
        if found is None:
            return refused(m.get("id", ""), "not-authorized", "not this user's, in its statement")
        text, canonical = found
        cid = rp.content_id(canonical)
        barred = self._barred_list(cbor.decode(canonical))
        if barred is not None:
            return refused(text, "not-authorized", f"only its senders write to {barred}")
        if cid in self.had:
            return {"id": text, "status": "duplicate"}
        self.had.add(cid)
        message = cbor.decode(canonical)
        self.written_to(mine[1], message)
        self._deliver_here(canonical, has_it=theirs[1])
        others = [
            a for a in message.get(3, []) + message.get(4, []) if not rp.same_address(a, theirs[1])
        ]
        return {"id": text, "status": "accepted", "sent_on": others}

    def _received_direct(
        self, mine: dict[int, Any], theirs: dict[int, Any], m: dict[str, Any]
    ) -> dict[str, Any]:
        """Received by the user: filed in its mailbox, picked up already."""
        found = self._direct_message(theirs, m)
        if found is None:
            return refused(m.get("id", ""), "not-authorized", "not the other station's, signed")
        text, canonical = found
        message = cbor.decode(canonical)
        if not rp.among(mine[1], message.get(3, []) + message.get(4, [])):
            return refused(text, "not-authorized", "not addressed to this user")
        box = self.mailboxes.setdefault(mine[1], [])
        if any(w.cid == rp.content_id(canonical) for w in box):
            return {"id": text, "status": "duplicate"}
        serial = max((w.serial for w in box), default=0) + 1
        air = rp.air_form(canonical, 0)
        waiting = Waiting(serial, air, message[2], message[6], message.get(9, 0), picked=True)
        box.append(waiting)
        return {"id": text, "status": "accepted", "serial": serial}

    def written_to(self, address: str, message: dict[int, Any]) -> None:
        """RP-5 §6.5: the recipients of mail a user sent join the user's accept list."""
        if not self.settings.get(address, {}).get("accept_on_send", True):
            return
        entries = self.accept.setdefault(address, [])
        for recipient in message.get(3, []) + message.get(4, []):
            if not mail.on_list(recipient, entries):
                entries.append(recipient.lower())

    def renewed(self, held: dict[int, Any]) -> bytes:
        """RP-5 §6.2: a new credential for the same account, operator, device key and flags."""
        return self.issue(held[3], held[4], held[5], held[9])

    def accept_list(self, address: str, method: str, body: dict[str, Any]) -> Response:
        """RP-5 §6.5: one list for the account, shared by every operator of a role mailbox."""
        entries = self.accept.setdefault(address, [])
        if method == "POST":
            given = [*body.get("add", []), *body.get("remove", [])]
            if not all(isinstance(e, str) and ENTRY.fullmatch(e.lower()) for e in given):
                return problem("malformed")
            add = [e.lower() for e in body.get("add", [])]
            remove = [e.lower() for e in body.get("remove", [])]
            entries.extend(e for i, e in enumerate(add) if e not in entries and e not in add[:i])
            entries[:] = [e for e in entries if e not in remove]
        return 200, {"entries": list(entries)}

    # -- RP-5 §6.9, §7.8: lists -----------------------------------------------------------------

    def _named_lists(self, message: dict[int, Any]) -> list[str]:
        """The lists of this post office a message's `to` and `cc` name, in its order, each once."""
        out: list[str] = []
        for written in message.get(3, []) + message.get(4, []):
            name = rp.address(written)
            if name in self.lists and name not in out:
                out.append(name)
        return out

    def _barred_list(self, message: dict[int, Any]) -> str | None:
        """RP-5 §5.4: the first list the message names whose senders do not include its `from`."""
        sender = str(message.get(2, ""))
        for name in self._named_lists(message):
            if not rp.among(sender, self.lists[name]["senders"]):
                return name
        return None

    def _list_view(self, name: str, address: str | None) -> dict[str, Any]:
        """RP-5 §6.9: the list as `address` sees it (an operator, with None: whole, no roles)."""
        lst = self.lists[name]
        view: dict[str, Any] = {"address": name, "name": lst["name"]}
        roles = [] if address is None else [r for r, k in ROLES if rp.among(address, lst[k])]
        if address is not None:
            view["roles"] = roles
        if address is None or "owner" in roles or "sender" in roles:
            view.update({k: list(lst[k]) for k in LIST_SETS})
        return view

    @staticmethod
    def _list_body(body: dict[str, Any]) -> dict[str, Any] | Response:
        """RP-5 §6.9: a list's name and sets as `PUT` gives them, checked and written out."""
        name = body.get("name")
        given = {k: body.get(k) for k in LIST_SETS}
        if not isinstance(name, str) or not all(
            isinstance(v, list) and all(isinstance(x, str) for x in v) for v in given.values()
        ):
            return problem("malformed")
        out: dict[str, Any] = {"name": name}
        for k in LIST_SETS:
            kept: list[str] = []
            for written in given[k]:
                x = written.upper() if k == "gateways" else rp.address(written)
                good = (
                    len(x) <= 20 and CALLSIGN.fullmatch(x)
                    if k == "gateways"
                    else ENTRY.fullmatch(x) and not x.startswith("@")
                )
                if not good:
                    return problem("malformed")
                if x not in kept:
                    kept.append(x)
            out[k] = kept
        if not out["owners"]:
            return problem("malformed")
        if len(out["members"]) > LIST_MEMBERS or any(
            len(out[k]) > LIST_OTHERS for k in ("owners", "senders", "gateways")
        ):
            return problem("too-large")
        return out

    def _list_messages(self, name: str) -> list[dict[str, Any]]:
        """RP-5 §6.9: the list's messages of the last 30 days, newest first, each member's state."""
        out = []
        for m in reversed(self.list_messages):
            if m["list"] != name or self.now - m["taken"] >= LIST_KEPT_S:
                continue
            members = []
            for address in m["members"]:
                held = next(
                    (w for w in self.mailboxes.get(address, []) if rp.id_text(w.cid) == m["id"]),
                    None,
                )
                if held is None:
                    members.append({"address": address, "state": "sent-on"})
                elif held.picked:
                    members.append({"address": address, "state": "picked", "at": held.picked_at})
                else:
                    members.append({"address": address, "state": "waiting"})
            entry = {k: m[k] for k in ("id", "from", "subject", "taken")}
            out.append({**entry, "members": members})
        return out

    def _lists(
        self, user: dict[int, Any], method: str, rest: list[str], body: dict[str, Any]
    ) -> Response:
        """RP-5 §6.9: the lists the token's account is in, an owner's change, who has the mail."""
        me = user[3]
        if method == "GET" and not rest:
            mine = [n for n in sorted(self.lists) if self._list_view(n, me)["roles"]]
            return 200, {"lists": [self._list_view(n, me) for n in mine]}
        name = rp.address(urllib.parse.unquote(rest[0])) if rest else ""
        if method == "PUT" and len(rest) == 1:
            if name not in self.lists:
                return problem("unknown-message", 404)
            if not rp.among(me, self.lists[name]["owners"]):
                return problem("not-authorized")
            return self._keep_list(name, body, me)
        if method == "GET" and rest[1:] == ["messages"]:
            if name not in self.lists:
                return problem("unknown-message", 404)
            lst = self.lists[name]
            if not (rp.among(me, lst["owners"]) or rp.among(me, lst["senders"])):
                return problem("not-authorized")
            return 200, {"messages": self._list_messages(name)}
        return problem("unknown-message", 404)

    def _keep_list(self, name: str, body: dict[str, Any], me: str | None) -> Response:
        """RP-5 §6.9 `PUT`: the list replaced whole, as `me` sees it (None: an operator)."""
        checked = self._list_body(body)
        if isinstance(checked, tuple):
            return checked
        self.lists[name] = checked
        return 200, self._list_view(name, me)

    def _office_lists(self, method: str, rest: list[str], body: dict[str, Any]) -> Response:
        """RP-5 §7.8: every list, made, changed and removed by the operators."""
        if method == "GET" and not rest:
            return 200, {"lists": [self._list_view(n, None) for n in sorted(self.lists)]}
        if method == "POST" and not rest:
            address, name, owners = body.get("address"), body.get("name"), body.get("owners")
            if isinstance(address, str):
                address = rp.address(address)
            if not (
                isinstance(address, str)
                and ENTRY.fullmatch(address)
                and not address.startswith("@")
                and address.rpartition("@")[2] in self.domains
                and isinstance(name, str)
                and isinstance(owners, list)
                and owners
                and all(isinstance(o, str) and ENTRY.fullmatch(rp.address(o)) for o in owners)
                and not any(rp.address(o).startswith("@") for o in owners if isinstance(o, str))
            ):
                return problem("malformed")
            coded = any(c["address"] == address for c in self.codes.values())
            if (
                address in self.accounts
                or address in self.mailboxes
                or coded
                or address in self.lists
            ):
                return problem("already-have")
            kept: list[str] = []
            for o in owners:
                if rp.address(o) not in kept:
                    kept.append(rp.address(o))
            if len(kept) > LIST_OTHERS:
                return problem("too-large")
            lst = {"name": name, "owners": kept, "senders": [], "members": [], "gateways": []}
            self.lists[address] = lst
            return 201, self._list_view(address, None)
        name = rp.address(urllib.parse.unquote(rest[0])) if len(rest) == 1 else ""
        if method in {"PUT", "DELETE"} and len(rest) == 1:
            if name not in self.lists:
                return problem("unknown-message", 404)
            if method == "PUT":
                return self._keep_list(name, body, None)
            del self.lists[name]
            return 204, None
        return problem("unknown-message", 404)

    def _roles(
        self, user: dict[int, Any], method: str, rest: list[str], body: dict[str, Any]
    ) -> Response:
        """RP-5 §6.13: a trustee's role mailboxes, a volunteer's code, a volunteer revoked."""
        me = user[3]
        mine = user[3].rpartition("@")[2] in self.domains  # a credential it issued
        if method == "GET" and not rest:
            held = [a for a in sorted(self.trustees) if mine and me in self.trustees[a]]
            return 200, {"roles": [self._role_view(a) for a in held]}
        if method != "POST" or len(rest) != 2 or rest[1] not in {"codes", "revoke"}:
            return problem("unknown-message", 404)
        address = rp.address(urllib.parse.unquote(rest[0]))
        if not self.trustees.get(address):
            return problem("unknown-message", 404)
        if not mine or me not in self.trustees[address]:
            return problem("not-authorized")
        given = body.get("operator")
        operator = given.upper() if isinstance(given, str) else ""
        if not (len(operator) <= 20 and CALLSIGN.fullmatch(operator)):
            return problem("malformed")
        if operator in self.operators:
            return operates(operator)  # RP-5 §6.13: never an operator's, either way
        if rest[1] == "codes":
            code = self._new_code()
            flags = rp.FLAGS["send"] | rp.FLAGS["receive"] | rp.FLAGS["role"]
            self._add_code(code, address, operator, flags)
            return 200, {
                "code": code,
                "address": address,
                "operator": operator,
                "flags": flags,
                "expires": self.now + CODE_S,
            }
        serials = [
            s
            for s, c in sorted(self.credentials.items())
            if c["address"] == address and c["operator"] == operator
        ]
        listed = self.revoked.setdefault(self.domains[0], {"serials": [], "kids": []})
        listed["serials"].extend(s for s in serials if s not in listed["serials"])
        self.tokens = {k: v for k, v in self.tokens.items() if v["body"][2] not in serials}
        self.codes = {
            k: c
            for k, c in self.codes.items()
            if not (c["address"] == address and c["operator"] == operator)
        }
        return 200, {"revoked": serials}

    def _role_view(self, address: str) -> dict[str, Any]:
        """RP-5 §6.13: a role mailbox as its trustees see it."""
        view: dict[str, Any] = {"address": address}
        if address in self.names:
            view["name"] = self.names[address]
        view["trustees"] = list(self.trustees[address])
        view["credentials"] = self._account(address)["credentials"]
        view["codes"] = [
            {"operator": c["operator"], "expires": c["expires"]}
            for c in self.codes.values()
            if c["address"] == address and c["expires"] > self.now
        ]
        return view

    def _office_trustees(self, address: str, body: dict[str, Any]) -> Response:
        """RP-5 §7.9: the operators name a role mailbox's trustees."""
        address = rp.address(urllib.parse.unquote(address))
        if address not in self.accounts:
            return problem("unknown-message", 404)
        given = body.get("trustees")
        if not isinstance(given, list) or len(given) > 20:
            return problem("malformed")
        kept: list[str] = []
        for g in given:
            if not isinstance(g, str):
                return problem("malformed")
            a = rp.address(g)
            if not (
                ENTRY.fullmatch(a)
                and not a.startswith("@")
                and a.rpartition("@")[2] in self.domains
                and a != address
            ):
                return problem("malformed")
            if a not in kept:
                kept.append(a)
        if kept:
            self.trustees[address] = kept
        else:
            self.trustees.pop(address, None)
        return 200, {"address": address, "trustees": kept}

    def picked_up(self, address: str, serials: list[int]) -> None:
        """RP-5 §5.5: mark them, and have every copy placed ahead dropped (§5.8)."""
        for w in self.mailboxes.get(address, []):
            if w.serial in serials and not w.picked:
                w.picked = True
                w.picked_at = self.now
                for items in self.copies.values():
                    if any(i["address"] == address and i.get("serial") == w.serial for i in items):
                        items.append({"kind": "drop", "address": address, "serial": w.serial})

    def reports(self, gateway: dict[int, Any], body: dict[str, Any]) -> Response:
        """RP-5 §5.6: each session checked at its own `started`, one answer each, in order."""
        out: list[dict[str, Any]] = []
        for s in body.get("sessions", []):
            path = s.get("path", [])
            called = path[0] if path else gateway[4]
            if path and path[-1] != gateway[4]:
                prob = problem("not-authorized")[1]
                assert prob is not None
                out.append({"code": prob["code"], "name": prob["name"]})
                continue
            stmt, _, failed = self.check_session(s, called, s["started"])
            if failed is not None:
                prob = failed[1]
                assert prob is not None
                out.append({"code": prob["code"], "name": prob["name"]})
                continue
            results = self.take(stmt, s.get("messages", []))
            self.picked_up(stmt[1], s.get("pickups", []))
            local = {rp.id_bytes(t) for t in s.get("local_pickups", [])} - {None}
            self.picked_locally.setdefault(stmt[1], set()).update(local)  # type: ignore[arg-type]
            self._picked_locally_here(stmt[1])
            out.append({"results": results})
        return 200, {"sessions": out}

    def _relayed(self, body: dict[str, Any]) -> Response:
        """RP-5 §5.10: messages another post office's users sent, handed in by this post office's
        gateway from a post office link (RP-7 §4.5), each with its sender's session record."""
        out: list[dict[str, Any]] = []
        for m in body.get("messages", []):
            air = jws.unb64u(m.get("air", "")) or b""
            try:
                canonical = rp.air_decode(air)
            except ValueError:
                canonical = b""
            text = rp.id_text(rp.content_id(canonical)) if canonical else ""
            proof = self._relayed_proof(m.get("proof"))
            if proof is None:
                out.append(refused(text, "malformed", "no proof of its sender"))
                continue
            path = proof[6]
            verdict, stmt = fwd.check_link_proof(
                proof, path[-1] if path else "", "", self.known, self.revoked, inward=True
            )
            if verdict == "ok" and not canonical:
                verdict = "malformed"
            if verdict == "ok":
                verdict = fwd.check_link_message(canonical, stmt, self.domains)
            if verdict != "ok":
                out.append(refused(text, verdict, "its sender's proof does not cover it here"))
                continue
            status = self._file_relayed(canonical)
            if status is None:
                out.append(refused(text, "refused-by-policy", "for no account here"))
                continue
            out.append({"id": text, "status": status})
        return 200, {"results": out}

    @staticmethod
    def _relayed_proof(given: Any) -> dict[int, Any] | None:
        """A relayed message's `proof` (RP-5 §5.10) as RP-7 §3.2's keys 1 to 6."""
        if not isinstance(given, dict):
            return None
        raw = {k: jws.unb64u(given.get(k, "")) for k in ("credential", "statement", "signature")}
        session = given.get("session")
        if any(v is None for v in raw.values()) or not isinstance(session, str):
            return None
        if not _integer(given.get("started")) or not isinstance(given.get("path"), list):
            return None
        return {
            1: raw["credential"],
            2: raw["statement"],
            3: raw["signature"],
            4: given["started"],
            5: bytes.fromhex(session),
            6: list(given["path"]),
        }

    def _file_relayed(self, canonical: bytes) -> str | None:
        """Filed for each account here it names whose mailbox does not hold it yet: `duplicate`
        when every one does, as when it came by email first (RP-6 §4); None when it names none."""
        cid = rp.content_id(canonical)
        message = cbor.decode(canonical)
        own: list[str] = []
        for address in [rp.address(a) for a in message.get(3, []) + message.get(4, [])]:
            here = address.rpartition("@")[2] in self.domains
            if here and address not in own and address in self.accounts:
                own.append(address)
        if not own:
            return None
        fresh = [a for a in own if not any(w.cid == cid for w in self.mailboxes.get(a, []))]
        if not fresh:
            return "duplicate"
        air = rp.air_form(canonical, 0)
        for address in fresh:
            serial = max((w.serial for w in self.mailboxes.get(address, [])), default=0) + 1
            fields = {"sender": message[2], "subject": message[6], "priority": message.get(9, 0)}
            self.deliver(address, serial, air, **fields, third_party=False)
        return "accepted"

    def _record_of(self, callsign: str) -> tuple[dict[str, Any], list[str]] | None:
        """RP-5 §4.4, §5.8: a gateway's record, from this post office's registry or the lists of
        the post offices it knows, and the domains of the post office that listed it. None for a
        callsign no list names, or an ambiguous one."""
        by_api: dict[str, list[str]] = {}
        for domain in sorted(self.listed):
            if domain in self.known and domain not in self.domains:
                by_api.setdefault(self.listed[domain]["api"], []).append(domain)
        others = [(ds[0], self.listed[ds[0]]["gateways"]) for ds in by_api.values()]
        records, ambiguous = merge_lists(self.domains[0], list(self.gateways.values()), others)
        if callsign in ambiguous:
            return None
        for r in records:
            if r["callsign"] == callsign:
                by = r["post_office"]
                domains = self.domains if by == self.domains[0] else by_api[self.listed[by]["api"]]
                return {k: v for k, v in r.items() if k != "post_office"}, domains
        return None

    def _theirs(self, gateway: dict[int, Any]) -> bool:
        """RP-5 §5.8: a gateway's items go only to a credential with its callsign as `operator`,
        issued by the post office whose list gave its record."""
        found = self._record_of(gateway[4])
        return found is not None and gateway[3].rpartition("@")[2].lower() in found[1]

    def _placing(self, callsign: str) -> bool:
        """RP-5 §5.8: whether this post office places items at the gateway, or may."""
        found = self._record_of(callsign)
        if found is not None:
            usual = any(callsign in s.get("usual_gateways", []) for s in self.settings.values())
            if usual and found[0].get("copies"):
                return True
            named = any(callsign in lst["gateways"] for lst in self.lists.values())
            if named and found[0].get("copies"):
                return True  # a list of it names the gateway (§6.9)
            if any(r["via"] == callsign for r in self.routes):
                return True
        return len(self.copies.get(callsign, [])) > self.acked.get(callsign, 0)

    def poll(self, gateway: dict[int, Any], query: str) -> Response:
        """RP-5 §5.8: the items for this gateway after the cursor. Cursors here are `c_<count>`.

        A poll from a gateway that was cut off ends its forwarding (RP-7 §4.1). A poll answered
        `placing` false is not counted: a gateway that polls no more after it is not cut off. A
        credential from a post office that did not list the gateway gets nothing, uncounted.
        """
        callsign = gateway[4]
        self._saw(gateway)
        if not self._theirs(gateway):
            return 200, {"cursor": "c_0", "placing": False, "items": []}
        self.cut.discard(callsign)
        for via, address, serial in self.forwarded.pop(callsign, []):
            drop = {"kind": "drop", "address": address, "serial": serial}
            self.copies.setdefault(via, []).append(drop)
        args = dict(p.partition("=")[::2] for p in query.split("&") if p)
        after = args.get("after", "")
        start = int(after[2:]) if after.startswith("c_") else 0
        items = self.copies.get(callsign, [])
        placing = self._placing(callsign)
        if placing:
            self.last_poll[callsign] = self.now
        else:
            self.last_poll.pop(callsign, None)  # RP-7 §4.1: not counted until it polls again
        return 200, {"cursor": f"c_{len(items)}", "placing": placing, "items": items[start:]}

    def _ack(self, gateway: dict[int, Any], body: dict[str, Any]) -> Response:
        """RP-5 §5.8: the gateway holds everything up to the cursor; another's ack counts not."""
        cursor = str(body.get("cursor", ""))
        if self._theirs(gateway) and cursor.startswith("c_") and cursor[2:].isdigit():
            held = min(int(cursor[2:]), len(self.copies.get(gateway[4], [])))
            self.acked[gateway[4]] = max(self.acked.get(gateway[4], 0), held)
        return 204, None

    def enroll(self, body: dict[str, Any]) -> Response:
        """RP-5 §6.1: a one-time code, and a signature that proves the new device holds its key."""
        if "grant" in body:
            return self._enroll_granted(body)
        code = self.codes.get(body.get("code", ""))
        if (
            code is None
            or code.get("expires", self.now + 1) <= self.now
            or (code["address"], code["operator"]) != (body.get("address"), body.get("operator"))
        ):
            return problem("not-authorized")
        device = jws.unb64u(body.get("device", ""))
        signature = jws.unb64u(body.get("signature", ""))
        if device is None or signature is None or len(device) != 32:
            return problem("malformed")
        signed = body["code"].encode("utf-8") + self.base_url.encode("utf-8")
        if not rp.verify(rp.CTX_ENROLL, signed, signature, device):
            return problem("signature-invalid")
        del self.codes[body["code"]]  # used: only by an enrollment that succeeds
        credential = self.issue(code["address"], code["operator"], device, code["flags"])
        return 200, {"credential": jws.b64u(credential)}

    def _enroll_granted(self, body: dict[str, Any]) -> Response:
        """RP-5 §6.1 with a grant (§6.10), its eight checks in their order."""
        text, device_text, sig_text = body.get("grant"), body.get("device"), body.get("signature")
        raw = jws.unb64u(text) if isinstance(text, str) else None
        device = jws.unb64u(device_text) if isinstance(device_text, str) else None
        signature = jws.unb64u(sig_text) if isinstance(sig_text, str) else None
        grant = rp.read_grant(raw) if raw is not None else None
        if (
            "code" in body
            or grant is None
            or device is None
            or len(device) != 32
            or signature is None
        ):
            return problem("malformed")  # 1
        assert isinstance(text, str)
        if not self.device_grants:
            return problem("refused-by-policy")  # 2
        gbody, gsig = grant
        result, cbody = rp.verify_credential(gbody[2], self.known, self.revoked, self.now, [])
        if result != "ok" or cbody is None:
            return problem(result)  # 3
        if (
            cbody[3].rpartition("@")[2].lower() not in self.domains
            or cbody[9] & rp.FLAGS["gateway"]
            or gbody[5] != self.base_url
        ):
            return problem("not-authorized")  # 4
        if not rp.verify(rp.CTX_GRANT, cbor.encode(gbody), gsig, cbody[5]):
            return problem("signature-invalid")  # 5
        if (
            gbody[4] <= self.now
            or gbody[4] > self.now + rp.GRANT_MOST_S
            or gbody[3] in self.grants_used
        ):
            return problem("not-authorized")  # 6
        address, operator = body.get("address"), body.get("operator")
        if (
            address is not None
            and not (isinstance(address, str) and rp.same_address(address, cbody[3]))
        ) or (operator is not None and operator != cbody[4]):
            return problem("not-authorized")  # 7
        signed = text.encode("utf-8") + self.base_url.encode("utf-8")
        if not rp.verify(rp.CTX_ENROLL, signed, signature, device):
            return problem("signature-invalid")  # 8
        self.grants_used[gbody[3]] = gbody[4]  # used: only by an enrollment that succeeds
        credential = self.issue(cbody[3], cbody[4], device, cbody[9])
        self.credentials[self.next_serial - 1]["granted_by"] = cbody[2]
        return 200, {"credential": jws.b64u(credential)}

    def register(self, user: dict[int, Any], body: dict[str, Any]) -> Response:
        """RP-5 §6.4: a user registers a gateway they operate, and gets its credential."""
        record = dict(body.get("record", {}))
        if record.get("operator") != user[4]:
            return problem("not-authorized")
        device = jws.unb64u(body.get("device", ""))
        signature = jws.unb64u(body.get("signature", ""))
        if device is None or signature is None or len(device) != 32:
            return problem("malformed")
        signed = record["callsign"].encode("utf-8") + self.base_url.encode("utf-8")
        if not rp.verify(rp.CTX_GATEWAY, signed, signature, device):
            return problem("signature-invalid")
        record.pop("seen", None)  # the post office's to say (RP-5 §6.4)
        record["updated"] = self.now
        self.gateways[record["callsign"]] = record
        flags = rp.FLAGS["send"] | rp.FLAGS["gateway"]
        credential = self.issue(user[3], record["callsign"], device, flags)
        return 201, {"credential": jws.b64u(credential)}

    def _registered(self, callsign: str) -> str | None:
        """The callsign a record is kept under, compared without regard to case (RP-0 §6.1)."""
        return next((c for c in self.gateways if c.upper() == callsign.upper()), None)

    def _update_own(self, user: dict[int, Any], callsign: str, body: dict[str, Any]) -> Response:
        """RP-5 §6.4: the record's operator replaces it, in §6.4's order of checks; no credential
        is issued, and the gateway's stay as they are."""
        found = self._registered(callsign)
        if found is None:
            return problem("unknown-message", 404)
        record = body.get("record")
        if not (
            isinstance(record, dict)
            and isinstance(record.get("callsign"), str)
            and record["callsign"].upper() == found.upper()
        ):
            return problem("malformed")
        if self.gateways[found].get("operator") != user[4] or record.get("operator") != user[4]:
            return problem("not-authorized")
        kept = {k: v for k, v in record.items() if k != "seen"}
        kept["callsign"] = found  # the spelling first registered
        kept["updated"] = self.now
        self.gateways[found] = kept
        return 204, None

    def _withdraw_own(self, user: dict[int, Any], callsign: str) -> Response:
        """RP-5 §6.4: the user whose callsign is the record's `operator` withdraws it."""
        found = self._registered(callsign)
        if found is None:
            return problem("unknown-message", 404)
        if self.gateways[found].get("operator") != user[4]:
            return problem("not-authorized")
        return self._withdraw(found)

    def _withdraw(self, callsign: str) -> Response:
        """RP-5 §6.4, §7.7: the record gone from the list, every gateway credential issued for the
        callsign revoked with its tokens, the items placed there dropped, and forward items placed
        for it elsewhere dropped as when it polls again (RP-7 §4.1)."""
        found = self._registered(callsign)
        if found is None:
            return problem("unknown-message", 404)
        del self.gateways[found]
        serials = [
            s
            for s, c in sorted(self.credentials.items())
            if c["operator"] == found and c["flags"] & rp.FLAGS["gateway"]
        ]
        listed = self.revoked.setdefault(self.domains[0], {"serials": [], "kids": []})
        listed["serials"].extend(s for s in serials if s not in listed["serials"])
        self.tokens = {k: v for k, v in self.tokens.items() if v["body"][2] not in serials}
        self.copies.pop(found, None)
        self.acked.pop(found, None)
        self.list_placed.pop(found, None)  # what it was told of the lists goes with its copies
        self.last_poll.pop(found, None)
        self.seen.pop(found, None)
        self.status.pop(found, None)  # RP-5 §6.4: its report goes with it
        self.cut.discard(found)
        for via, address, serial in self.forwarded.pop(found, []):
            drop = {"kind": "drop", "address": address, "serial": serial}
            self.copies.setdefault(via, []).append(drop)
        return 200, {"callsign": found, "revoked": serials}

    # -- applications (RP-5 §6.7) -----------------------------------------------------------------

    def _alive(self, app: dict[str, Any]) -> bool:
        """A pending application is kept 30 days; a decided one answered 7 days on."""
        until = (
            app["received"] + APPLICATION_S if "decided" not in app else app["decided"] + DECIDED_S
        )
        return self.now < until

    def _apply(self, body: dict[str, Any]) -> Response:
        """RP-5 §6.7: checked in its order; a pending application waits for the operators."""
        address, operator = body.get("address"), body.get("operator")
        name, contact = body.get("name"), body.get("contact")
        device = jws.unb64u(body.get("device", "")) if isinstance(body.get("device"), str) else None
        signature = (
            jws.unb64u(body.get("signature", ""))
            if isinstance(body.get("signature"), str)
            else None
        )
        if not (
            isinstance(address, str)
            and ACCOUNT.fullmatch(address)
            and isinstance(operator, str)
            and BASE_CALL.fullmatch(operator)
            and isinstance(name, str)
            and 1 <= len(name) <= 64
            and name.strip()
            and isinstance(contact, str)
            and len(contact) <= 254
            and CONTACT.fullmatch(contact)
            and device is not None
            and len(device) == 32
            and signature is not None
        ):
            return problem("malformed")
        if not self.applications_open or address.rpartition("@")[2] not in self.domains:
            return problem("refused-by-policy")
        if operator in self.operators:
            return operates(operator)  # RP-5 §7.1: nobody becomes an operator by applying
        pending = any(
            a["address"] == address and a["status"] == "pending" and self._alive(a)
            for a in self.applications.values()
        )
        if address in self.accounts or address in self.lists or pending:
            return problem("already-have")
        signed = f"{address}\n{operator}\n{self.base_url}".encode()
        if not rp.verify(rp.CTX_APPLY, signed, signature, device):
            return problem("signature-invalid")
        aid = "ap_" + jws.b64u(self.fresh("application", 16))
        self.applications[aid] = {
            "application": aid,
            "status": "pending",
            "address": address,
            "operator": operator,
            "name": name,
            "contact": contact,
            "device": jws.b64u(device),
            "received": self.now,
        }
        if self.approval == "automatic":  # RP-5 §6.7: a test post office decides at once
            self._decide(aid, {"decision": "approve"})
            return 202, self._application(aid)[1]
        return 202, {
            "application": aid,
            "status": "pending",
            "expires": self.now + APPLICATION_S,
        }

    def _radio_apply(self, gateway: str, body: dict[str, Any]) -> Response:
        """RP-5 §6.11: an application heard by radio and passed on by the gateway `gateway`.

        Checked as §6.7, but signed over the gateway's callsign, with no contact, and with a tag
        that proves a code approved at once. A code is spent when its tag is seen, before any
        other check: the tag was heard on the air, and could be searched for the code offline.
        """
        address, operator, name, call = (
            body.get("address"),
            body.get("operator"),
            body.get("name"),
            body.get("as"),
        )

        def raw(key: str, size: int) -> bytes | None:
            given = body.get(key)
            data = jws.unb64u(given) if isinstance(given, str) else None
            return data if data is not None and len(data) == size else None

        device, signature = raw("device", 32), raw("signature", 64)
        tag = raw("tag", 16)
        if not (
            isinstance(address, str)
            and ACCOUNT.fullmatch(address)
            and isinstance(operator, str)
            and BASE_CALL.fullmatch(operator)
            and isinstance(call, str)
            and CALLSIGN.fullmatch(call)
            and (
                (name is None and "tag" in body)
                or (isinstance(name, str) and 1 <= len(name) <= 64 and name.strip())
            )
            and "contact" not in body
            and device is not None
            and signature is not None
            and ("tag" not in body or tag is not None)
        ):
            return problem("malformed")
        code = None
        if tag is not None:
            code = next(
                (
                    c
                    for c, held in self.codes.items()
                    if held.get("expires", self.now + 1) > self.now
                    and (held["address"], held["operator"]) == (address, operator)
                    and hmac.compare_digest(rp.code_tag(c, device, address, operator), tag)
                ),
                None,
            )
            if code is None:
                return problem("not-authorized")
            held = self.codes.pop(code)  # spent at its first tag, whatever happens next
        signed = rp.apply_signed(gateway, address, operator)
        if code is None:
            if not self.applications_open or address.rpartition("@")[2] not in self.domains:
                return problem("refused-by-policy")
            if operator in self.operators:
                return operates(operator)
            pending = any(
                a["address"] == address and a["status"] == "pending" and self._alive(a)
                for a in self.applications.values()
            )
            if address in self.accounts or address in self.lists or pending:
                return problem("already-have")
        if not rp.verify(rp.CTX_APPLY_RADIO, signed, signature, device):
            return problem("signature-invalid")
        aid = "ap_" + jws.b64u(self.fresh("application", 16))
        app: dict[str, Any] = {
            "application": aid,
            "status": "pending",
            "address": address,
            "operator": operator,
            "device": jws.b64u(device),
            "received": self.now,
            "by_radio": gateway,
            "as": call,
        }
        if name is not None:
            app["name"] = name
        self.applications[aid] = app
        if code is not None:  # as an enrollment with the code would (RP-5 §6.1)
            credential = self.issue(address, operator, device, held["flags"])
            app.update(
                status="approved",
                decided=self.now,
                flags=held["flags"],
                credential=jws.b64u(credential),
            )
            if name is not None:
                self.names[address] = name
            return 202, self._application(aid)[1]
        if self.approval == "automatic":
            self._decide(aid, {"decision": "approve"})
            return 202, self._application(aid)[1]
        return 202, {"application": aid, "status": "pending", "expires": self.now + APPLICATION_S}

    def _application(self, aid: str) -> Response:
        """RP-5 §6.7: what the applicant may see of it."""
        app = self.applications.get(aid)
        if app is None or not self._alive(app):
            return problem("unknown-message", 404)
        answer: dict[str, Any] = {"application": aid, "status": app["status"]}
        if app["status"] == "pending":
            answer["expires"] = app["received"] + APPLICATION_S
        if app["status"] == "approved":
            answer["credential"] = app["credential"]
        if app["status"] == "declined":
            answer["text"] = app["text"]
        return 200, answer

    # -- the operator endpoints (RP-5 §7) ---------------------------------------------------------

    def _office(
        self, method: str, rest: list[str], body: dict[str, Any], asking: tuple[str, str]
    ) -> Response:
        """RP-5 §7; `asking` is the token's account and callsign."""
        if (method, rest) == ("GET", ["status"]):
            return 200, {
                "accounts": len(self.accounts),
                "applications": sum(
                    a["status"] == "pending" and self._alive(a) for a in self.applications.values()
                ),
                "codes": sum(
                    c.get("expires", self.now + 1) > self.now for c in self.codes.values()
                ),
                "sessions": sum(s.expires > self.now for s in self.sessions.values()),
            }
        if (method, rest) == ("GET", ["applications"]):
            alive = [a for a in self.applications.values() if self._alive(a)]
            return 200, {"applications": [self._entry(a) for a in alive]}
        if method == "POST" and len(rest) == 2 and rest[0] == "applications":
            return self._decide(rest[1], body)
        if (method, rest) == ("GET", ["accounts"]):
            return 200, {"accounts": [self._account(a) for a in sorted(self.accounts)]}
        if (method, rest) == ("POST", ["codes"]):
            return self._make_code(body, asking)
        if (method, rest) == ("POST", ["revoke"]):
            device = (
                jws.unb64u(body.get("device", "")) if isinstance(body.get("device"), str) else None
            )
            if device is None or len(device) != 32:
                return problem("malformed")
            return 200, {"revoked": self._revoke_device(device)}
        if method == "DELETE" and len(rest) == 2 and rest[0] == "gateways":
            return self._withdraw(rest[1])  # RP-5 §7.7: whoever registered it
        if rest and rest[0] == "lists":
            return self._office_lists(method, rest[1:], body)
        if method == "PUT" and len(rest) == 2 and rest[0] == "trustees":
            return self._office_trustees(rest[1], body)
        return problem("unknown-message", 404)

    @staticmethod
    def _entry(app: dict[str, Any]) -> dict[str, Any]:
        entry = {k: v for k, v in app.items() if k != "credential"}
        if app["status"] == "pending":
            entry["expires"] = app["received"] + APPLICATION_S
        return entry

    @staticmethod
    def _flags(given: Any) -> int | None:
        """RP-5 §7.3: `send`, `receive`, `role` by name; none given, `send` and `receive`."""
        if given is None:
            return rp.FLAGS["send"] | rp.FLAGS["receive"]
        if not isinstance(given, list) or not all(f in GRANTABLE for f in given):
            return None
        return sum(rp.FLAGS[f] for f in set(given))

    def _decide(self, aid: str, body: dict[str, Any]) -> Response:
        app = self.applications.get(aid)
        if app is None or not self._alive(app):
            return problem("unknown-message", 404)
        decision = body.get("decision")
        flags = self._flags(body.get("flags")) if decision == "approve" else 0
        text = body.get("text")
        if (
            decision not in {"approve", "decline", "postcard"}
            or flags is None
            or (decision == "decline" and not (isinstance(text, str) and text))
        ):
            return problem("malformed")
        if app["status"] != "pending" or (
            decision != "decline"
            and (app["address"] in self.accounts or app["address"] in self.lists)
        ):
            return problem("already-have")
        if decision != "decline" and app["operator"] in self.operators:
            return operates(app["operator"])  # RP-5 §7.3: its callsign became an operator's since
        app["decided"] = self.now
        if decision == "approve":
            device = jws.unb64u(app["device"])
            assert device is not None
            credential = self.issue(app["address"], app["operator"], device, flags)
            self.names[app["address"]] = app["name"]
            app.update(status="approved", flags=flags, credential=jws.b64u(credential))
        elif decision == "decline":
            app.update(status="declined", text=text)
        else:
            code = self._new_code()
            both = rp.FLAGS["send"] | rp.FLAGS["receive"]
            self._add_code(code, app["address"], app["operator"], both, POSTCARD_S)
            self.names[app["address"]] = app["name"]
            app.update(status="postcard", code=code, code_expires=self.now + POSTCARD_S)
        return 200, self._entry(app)

    def _account(self, address: str) -> dict[str, Any]:
        """RP-5 §7.4: the account, its waiting mail and its credentials not yet expired."""
        revoked = set(self.revoked.get(self.domains[0], {}).get("serials", []))
        creds = [
            {
                "serial": serial,
                "operator": c["operator"],
                "device": jws.b64u(c["device"]),
                "flags": c["flags"],
                "expires": c["expires"],
                "revoked": serial in revoked,
            }
            | ({"granted_by": c["granted_by"]} if "granted_by" in c else {})
            for serial, c in sorted(self.credentials.items())
            if c["address"] == address and c["expires"] > self.now
        ]
        entry: dict[str, Any] = {
            "address": address,
            "waiting": sum(not w.picked for w in self.mailboxes.get(address, [])),
            "credentials": creds,
        }
        if address in self.names:
            entry["name"] = self.names[address]
        if self.trustees.get(address):
            entry["trustees"] = list(self.trustees[address])
        return entry

    def _make_code(self, body: dict[str, Any], asking: tuple[str, str]) -> Response:
        """RP-5 §7.5: a code for a new account or a new device of one."""
        address, operator, name = body.get("address"), body.get("operator"), body.get("name")
        if isinstance(address, str):
            address = rp.address(address)  # RP-0 §6.2: the account in lowercase
        flags = self._flags(body.get("flags"))
        confirmed = body.get("operates", False)
        if not (
            isinstance(address, str)
            and ENTRY.fullmatch(address)
            and not address.startswith("@")
            and address.rpartition("@")[2] in self.domains
            and isinstance(operator, str)
            and len(operator) <= 20
            and CALLSIGN.fullmatch(operator)
            and flags is not None
            and (name is None or (isinstance(name, str) and 1 <= len(name) <= 64 and name.strip()))
            and isinstance(confirmed, bool)
        ):
            return problem("malformed")
        if address in self.lists:
            return problem("already-have")  # RP-5 §7.8: a list's address is taken
        gives = operator in self.operators  # RP-5 §7.1: whoever enrolls with it is an operator
        if gives and not confirmed and (address, operator) != asking:
            return operates(operator)
        code = self._new_code()
        self._add_code(code, address, operator, flags)
        if name is not None:
            self.names[address] = name
        answer: dict[str, Any] = {
            "code": code,
            "address": address,
            "operator": operator,
            "flags": flags,
            "expires": self.now + CODE_S,
        }
        if gives:
            answer["operates"] = True
        return 200, answer

    def _revoke_device(self, device: bytes) -> list[int]:
        """RP-1 §8: every serial issued for the key, and the tokens they gave."""
        serials = self.serials_of.get(device, [])
        listed = self.revoked.setdefault(self.domains[0], {"serials": [], "kids": []})
        listed["serials"].extend(s for s in serials if s not in listed["serials"])
        self.tokens = {k: v for k, v in self.tokens.items() if v["body"][2] not in serials}
        return list(serials)


def gateways_list(office: PostOffice) -> dict[str, Any]:
    """RP-5 §4.4: the payload of `GET /gateways` at the post office's clock: each record as
    registered, by callsign, with `seen` to the minute once the gateway has reached the post
    office with its own credential."""
    out = []
    for callsign, record in sorted(office.gateways.items()):
        entry = dict(record)
        if callsign in office.seen:
            entry["seen"] = office.seen[callsign] // 60 * 60
        out.append(entry)
    return {"issued": office.now, "gateways": out}


def status_list(office: PostOffice) -> dict[str, Any]:
    """RP-5 §4.6: the payload of `GET /gateways/status` at the post office's clock: each registered
    gateway that holds a report, `seen` and `reported` to the minute."""
    return {
        "issued": office.now,
        "status": [
            {
                "callsign": callsign,
                "seen": office.seen[callsign] // 60 * 60,
                "reported": s["reported"] // 60 * 60,
                "report": s["report"],
            }
            for callsign, s in sorted(office.status.items())
        ],
    }
