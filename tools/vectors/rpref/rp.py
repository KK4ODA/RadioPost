# SPDX-License-Identifier: MIT OR Apache-2.0
"""RadioPost's objects, as the specifications define them, for making and checking test vectors.

This is a reference for the vectors, not a deployable implementation: it does what RP-1, RP-2,
RP-3 and RP-5 say, as plainly as possible, and nothing about networking, storage or time.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import re
import unicodedata
import zlib
from collections.abc import Callable
from typing import Any

from . import cbor, ed25519

# RP-0 §9.2: signature contexts.
CTX_CREDENTIAL = "RadioPost-credential-v1"
CTX_SESSION = "RadioPost-session-v1"
CTX_LOGIN = "RadioPost-api-login-v1"
CTX_ENROLL = "RadioPost-api-enroll-v1"
CTX_GATEWAY = "RadioPost-api-gateway-v1"
CTX_APPLY = "RadioPost-api-apply-v1"  # RP-5 §6.7
CTX_PLACEMENT = "RadioPost-placement-v1"  # RP-7 §4.2
CTX_GRANT = "RadioPost-device-grant-v1"  # RP-5 §6.10
CTX_APPLY_RADIO = "RadioPost-apply-radio-v1"  # RP-3 §5.11
CTX_APPLY_CODE = "RadioPost-apply-code-v1"  # RP-5 §6.11: a code's tag, a MAC

# RP-1 §4.1: credential flags.
FLAGS = {"send": 1, "receive": 2, "role": 4, "gateway": 8}

# RP-2 §2: message keys.
MESSAGE_KEYS = {
    "v": 1,
    "from": 2,
    "to": 3,
    "cc": 4,
    "date": 5,
    "subject": 6,
    "body": 7,
    "files": 8,
    "priority": 9,
    "reply_to": 10,
    "flags": 11,
    "held": 12,
    "form": 13,
}

# RP-3 §4: PDU types.
PDU_TYPES = {
    "HELLO": 1,
    "WELCOME": 2,
    "AUTH": 3,
    "MSG": 4,
    "RECEIPT": 5,
    "REQUEST": 6,
    "DONE": 7,
    "ERROR": 8,
    "CREDENTIAL": 9,
    "NOTICE": 10,
    "PROOF": 11,  # RP-7 §3
    "APPLY": 12,
    "APPLIED": 13,
}

# RP-0 §9.3: error codes, shared by RP-3 and RP-5.
ERRORS = {
    name: code
    for code, name in enumerate(
        [
            "unsupported-version",
            "malformed",
            "credential-invalid",
            "credential-expired",
            "credential-revoked",
            "credential-required",
            "unknown-post-office",
            "signature-invalid",
            "time-skew",
            "not-authorized",
            "too-large",
            "quota-exceeded",
            "refused-by-policy",
            "already-have",
            "unknown-message",
            "post-office-unreachable",
            "busy",
            "timeout",
            "internal",
        ],
        start=1,
    )
}

TIME_WINDOW_S = 600  # RP-1 §6.3
REPLAY_S = 1200  # RP-1 §6.3
FUTURE_ISSUE_S = 600  # RP-1 §5, step 4


# -- RP-0 ----------------------------------------------------------------------------------------


def kid(public: bytes) -> bytes:
    """RP-0 §5: a key's ID is the first 4 bytes of SHA-256 of the public key."""
    return hashlib.sha256(public).digest()[:4]


def fingerprint(public: bytes) -> str:
    """RP-1 §7.6: the first 8 bytes of SHA-256 of a key, in four groups of four hex digits.

    Its first two groups are the key's ID, so the ID a user reads elsewhere is its start.
    """
    h = hashlib.sha256(public).digest()[:8].hex()
    return " ".join(h[i : i + 4] for i in range(0, 16, 4))


def code_tag(code: str, device: bytes, address: str, operator: str) -> bytes:
    """RP-5 §6.11: proof of an enrollment code without sending it, the first 16 bytes of
    HMAC-SHA256 keyed with the code over the context, the device key and the account."""
    data = device + f"{address}\n{operator}".encode()
    message = CTX_APPLY_CODE.encode("ascii") + b"\x00" + data
    return hmac.new(code.encode("utf-8"), message, hashlib.sha256).digest()[:16]


def apply_signed(gateway: str, address: str, operator: str) -> bytes:
    """RP-3 §5.11: what a new application's signature covers."""
    return f"{address}\n{operator}\n{gateway}".encode()


def signed_input(context: str, data: bytes) -> bytes:
    """RP-0 §5: context, one zero byte, then the signed bytes."""
    return context.encode("ascii") + b"\x00" + data


def sign(context: str, data: bytes, secret: bytes) -> bytes:
    return ed25519.sign(secret, signed_input(context, data))


def verify(context: str, data: bytes, signature: bytes, public: bytes) -> bool:
    return ed25519.verify(public, signed_input(context, data), signature)


COSE_ED25519 = -19  # RFC 9864: EdDSA with Ed25519


def protected_header(key_id: bytes) -> bytes:
    """RP-0 §5: a COSE_Sign1's protected header, exactly {1: Ed25519, 4: kid}."""
    return cbor.encode({1: COSE_ED25519, 4: key_id})


def to_be_signed(context: str, protected: bytes, payload: bytes) -> bytes:
    """RP-0 §5: COSE's Sig_structure (RFC 9052 §4.4), the context as external data."""
    return cbor.encode(["Signature1", protected, context.encode("ascii"), payload])


def cose_sign1(context: str, payload: bytes, secret: bytes) -> tuple[bytes, bytes, bytes]:
    """RP-0 §5: an untagged COSE_Sign1 by `secret`'s key. Returns protected, signature, object."""
    protected = protected_header(kid(ed25519.public_key(secret)))
    signature = ed25519.sign(secret, to_be_signed(context, protected, payload))
    return protected, signature, cbor.encode([protected, {}, payload, signature])


def cose_open(obj: bytes) -> tuple[bytes, bytes, bytes, bytes] | None:
    """RP-0 §5: kid, protected header, payload and signature, or None if not in RadioPost's form."""
    try:
        outer = cbor.decode(obj)
        if not (isinstance(outer, list) and len(outer) == 4):
            return None
        protected, unprotected, payload, signature = outer
        if unprotected != {} or not all(isinstance(x, bytes) for x in (protected, payload)):
            return None
        header = cbor.decode(protected)
    except cbor.NotCanonical:
        return None
    if not (isinstance(signature, bytes) and len(signature) == 64 and isinstance(header, dict)):
        return None
    key_id = header.get(4)
    if set(header) != {1, 4} or header[1] != COSE_ED25519 or not isinstance(key_id, bytes):
        return None
    if len(key_id) != 4:
        return None
    return key_id, protected, payload, signature


def cose_verify(context: str, opened: tuple[bytes, bytes, bytes, bytes], public: bytes) -> bool:
    _, protected, payload, signature = opened
    return ed25519.verify(public, to_be_signed(context, protected, payload), signature)


def id_text(content_id: bytes) -> str:
    """RP-0 §6.3: base32, lowercase, RFC 4648 alphabet, no padding."""
    return base64.b32encode(content_id).decode("ascii").rstrip("=").lower()


def id_bytes(text: str) -> bytes | None:
    """A content ID from its text (RP-0 §6.3), or None when the text is not one."""
    if not re.fullmatch(r"[a-z2-7]{20}", text):
        return None
    raw = base64.b32decode(text.upper() + "====")
    return raw if id_text(raw) == text else None


def normalise(text: str) -> str:
    """RP-0 §4.3: NFC, LF line endings."""
    return unicodedata.normalize("NFC", text.replace("\r\n", "\n").replace("\r", "\n"))


# -- RP-2: messages ------------------------------------------------------------------------------


def message_map(fields: dict[str, Any]) -> dict[int | str, Any]:
    """Named fields (as the vectors write them) to the CBOR map RP-2 §2 defines."""
    out: dict[int | str, Any] = {}
    for name, value in fields.items():
        key = MESSAGE_KEYS.get(name)
        if key is None:
            key = int(name)  # an experimental key, written as its number
        out[key] = value
    return out


def content_id(canonical: bytes) -> bytes:
    """RP-2 §3."""
    return hashlib.sha256(canonical).digest()[:12]


def air_form(canonical: bytes, compression: int) -> bytes:
    """RP-2 §4. Compression 1 is raw DEFLATE; any valid stream is correct, this is one."""
    if compression == 0:
        return b"\x00" + canonical
    if compression == 1:
        packer = zlib.compressobj(9, zlib.DEFLATED, -15)
        return b"\x01" + packer.compress(canonical) + packer.flush()
    raise ValueError(f"compression {compression} is not made by this reference")


MAX_CANONICAL = 16 * 1024 * 1024  # RP-2 §5: a station inflates to this at least


def _uint(v: Any) -> bool:
    return isinstance(v, int) and not isinstance(v, bool) and v >= 0


def _texts(v: Any) -> bool:
    return isinstance(v, list) and all(isinstance(t, str) for t in v)


def _maps_of(v: Any, kinds: dict[int, Callable[[Any], bool]]) -> bool:
    """An array of maps, each holding every key of `kinds`, of its kind."""
    return isinstance(v, list) and all(
        isinstance(m, dict) and all(k in m and ok(m[k]) for k, ok in kinds.items()) for m in v
    )


def _is_form(v: Any) -> bool:
    return (
        isinstance(v, dict)
        and isinstance(v.get(1), bytes)
        and len(v[1]) == 8
        and isinstance(v.get(2), dict)
        and all(_uint(k) for k in v[2])
    )


# RP-2 §2: each key the table defines, and what its value must be; `True` marks the required.
MESSAGE_KINDS: dict[int, tuple[bool, Callable[[Any], bool]]] = {
    2: (True, lambda v: isinstance(v, str)),
    3: (True, _texts),
    4: (False, _texts),
    5: (True, _uint),
    6: (True, lambda v: isinstance(v, str)),
    7: (True, lambda v: isinstance(v, str)),
    8: (
        False,
        lambda v: _maps_of(
            v,
            {
                1: lambda x: isinstance(x, str),
                2: lambda x: isinstance(x, str),
                3: lambda x: isinstance(x, bytes),
            },
        ),
    ),
    9: (False, _uint),
    10: (False, lambda v: isinstance(v, bytes) and len(v) == 12),
    11: (False, _uint),
    12: (
        False,
        lambda v: _maps_of(
            v,
            {
                1: lambda x: isinstance(x, str),
                2: lambda x: isinstance(x, str),
                3: _uint,
                4: lambda x: isinstance(x, bytes),
            },
        ),
    ),
    13: (False, _is_form),
}


def air_decode(air: bytes) -> bytes:
    """An air form back to its canonical encoding; ValueError with the RP-0 §9.3 name
    (`malformed`, or `too-large` past RP-2 §5's bound) when it is not one."""
    if not air:
        raise ValueError("malformed")
    if air[0] == 0:
        canonical = air[1:]
    elif air[0] == 1:
        unpacker = zlib.decompressobj(-15)
        try:
            canonical = unpacker.decompress(air[1:], MAX_CANONICAL + 1)
            if len(canonical) > MAX_CANONICAL:
                raise ValueError("too-large")
            canonical += unpacker.flush()
        except zlib.error as err:
            raise ValueError("malformed") from err
        if not unpacker.eof or unpacker.unused_data or unpacker.unconsumed_tail:
            raise ValueError("malformed")
    else:
        raise ValueError("malformed")
    try:
        message = cbor.decode(canonical)
    except cbor.NotCanonical as err:
        raise ValueError("malformed") from err
    if not isinstance(message, dict) or message.get(1) != 1:
        raise ValueError("malformed")
    for key, (required, ok) in MESSAGE_KINDS.items():
        if (key in message and not ok(message[key])) or (required and key not in message):
            raise ValueError("malformed")
    return canonical


# -- RP-1: credentials ---------------------------------------------------------------------------


def make_credential(body: dict[int, Any], po_secret: bytes) -> tuple[bytes, bytes, bytes, bytes]:
    """Payload, protected header, signature and the credential, a COSE_Sign1 (RP-1 §4.1)."""
    payload = cbor.encode(body)
    protected, signature, credential = cose_sign1(CTX_CREDENTIAL, payload, po_secret)
    return payload, protected, signature, credential


def credential_body(credential: bytes) -> dict[int, Any]:
    """RP-1 §4.1: the body a credential's payload holds, unverified."""
    return cbor.decode(cbor.decode(credential)[2])


def credential_hash(credential: bytes) -> bytes:
    """RP-1 §4.3."""
    return hashlib.sha256(credential).digest()[:8]


def verify_credential(
    credential: bytes,
    post_offices: dict[str, list[dict[str, Any]]],
    revoked: dict[str, dict[str, list[Any]]],
    now: int,
    need: list[str],
) -> tuple[str, dict[int, Any] | None]:
    """RP-1 §5, in its order. Returns ("ok", body) or (the RP-0 §9.3 error name, body or None).

    ``post_offices`` maps a domain to its keys: each {"public": bytes, "not_before", "not_after"},
    the period left out for a key known only from DNS.
    ``revoked`` maps a domain to {"serials": [...], "kids": [bytes, ...]}.
    """
    opened = cose_open(credential)
    if opened is None:
        return "credential-invalid", None
    key_id = opened[0]
    try:
        body = cbor.decode(opened[2])
    except cbor.NotCanonical:
        return "credential-invalid", None
    if not isinstance(body, dict) or body.get(1) != 1:
        return "credential-invalid", None
    domain = str(body.get(3, "")).rpartition("@")[2].lower()
    keys = post_offices.get(domain)
    if not keys:
        return "unknown-post-office", body
    matching = [
        k
        for k in keys
        # a key known only from DNS has no validity period (RP-1 §5 step 3)
        if kid(k["public"]) == key_id
        and k.get("not_before", 0) <= body.get(6, -1) < k.get("not_after", float("inf"))
    ]
    if not any(cose_verify(CTX_CREDENTIAL, opened, k["public"]) for k in matching):
        return "credential-invalid", body
    if now >= body[7]:
        return "credential-expired", body
    if body[6] > now + FUTURE_ISSUE_S:
        return "credential-invalid", body
    gone = revoked.get(domain, {})
    if body[2] in gone.get("serials", []) or key_id in gone.get("kids", []):
        return "credential-revoked", body
    if any(not body[9] & FLAGS[f] for f in need):
        return "not-authorized", body
    return "ok", body


def trusts(
    domain: str, found: dict[str, str], blocked: set[str], only: set[str] | None = None
) -> bool:
    """RP-1 §7.3: does a gateway trust this post office?

    `found` says how the gateway learned each post office: `dns` (looked up while online) or
    `list:<domain>` (named in that post office's list). `blocked` and `only` are its operator's.
    """
    if domain in blocked or (only is not None and domain not in only):
        return False
    how = found.get(domain, "")
    if how == "dns":
        return True
    publisher = how.removeprefix("list:")
    return how.startswith("list:") and found.get(publisher) == "dns" and publisher not in blocked


def meets(
    domain: str, records: list[str], own: set[str], accepted: set[str], blocked: set[str]
) -> str:
    """RP-1 §7.5: what a post office makes of a domain it meets, given its `_radiopost` records.

    `known` when its operators accepted it and have not blocked it; `seen` when it has a valid
    API record (§7.1) and is not the post office's own, known or blocked; else `ignored`. Where it
    was met (the door, mail its users send, a credential, a known post office's list) does not
    change the answer.
    """
    if domain in own or domain in blocked:
        return "ignored"
    if domain in accepted:
        return "known"
    return "seen" if api_of(records) is not None else "ignored"  # §7.1: one API, not two


# -- RP-1: session statements --------------------------------------------------------------------


def statement(
    address: str,
    operator: str,
    gateway: str,
    messages: list[bytes],
    *,
    time: int | None = None,
    nonce: bytes | None = None,
    challenge: bytes | None = None,
) -> dict[int, Any]:
    """RP-1 §6.1, in time form (time and nonce) or challenge form (challenge)."""
    out: dict[int, Any] = {1: address, 2: operator, 3: gateway, 6: list(messages)}
    if challenge is None:
        out[4], out[5] = time, nonce
    else:
        out[7] = challenge
    return out


def base_callsign(callsign: str) -> str:
    """RP-0 §6.1: the callsign without its SSID, prefix and suffix. Of the parts its `/` separate,
    the SSID taken off: of three, the middle one; of two, the longer, or of two as long the last."""
    parts = callsign.strip().upper().split("-", 1)[0].split("/")
    if len(parts) == 3:
        return parts[1]
    best = ""
    for part in parts:
        if len(part) >= len(best):
            best = part
    return best


def address(a: str) -> str:
    """RP-0 §6.2: an address as a program writes it, its ASCII capitals made small; nothing
    else is folded (`bytes.lower` touches ASCII alone)."""
    return a.encode().lower().decode()


def same_address(a: str, b: str) -> bool:
    """RP-0 §6.2: one address when they differ only in the case of ASCII letters."""
    return address(a) == address(b)


def among(address: str, addresses: list[str]) -> bool:
    """RP-0 §6.2: whether `address` is one of `addresses`, for "addressed to"."""
    return any(same_address(address, a) for a in addresses)


def same_base(a: object, b: object) -> bool:
    """RP-0 §6.1: two callsigns with one base."""
    return isinstance(a, str) and isinstance(b, str) and base_callsign(a) == base_callsign(b)


def verify_statement(
    stmt: dict[int, Any],
    signature: bytes,
    body: dict[int, Any],
    *,
    me: str,
    now: int,
    challenge: bytes | None = None,
    seen: list[tuple[str, bytes]] = (),  # type: ignore[assignment]
    sent_nonce: bytes | None = None,
    verifier: str = "gateway",
) -> str:
    """RP-1 §6.3 steps 2 to 6, once the credential (step 1) has passed. ``body`` is its body.

    ``verifier`` is ``gateway`` or ``client``: step 3 has a gateway find its own callsign exactly,
    and a client one that shares its base. With ``sent_nonce``, the statement is a called
    station's (RP-1 §6.5), checked by the caller: its nonce must be the one the caller sent, and
    the clocks are not compared.
    """
    address = stmt.get(1)
    if not isinstance(address, str) or not same_address(address, body[3]):
        return "not-authorized"
    if not same_base(stmt.get(2), body[4]):
        return "not-authorized"
    named = stmt.get(3) == me if verifier == "gateway" else same_base(stmt.get(3), me)
    if not named:
        return "not-authorized"
    if not verify(CTX_SESSION, cbor.encode(stmt), signature, body[5]):
        return "signature-invalid"
    if sent_nonce is not None:
        return "ok" if 7 not in stmt and stmt.get(5) == sent_nonce else "signature-invalid"
    if 7 in stmt:
        return "ok" if stmt[7] == challenge else "signature-invalid"
    if abs(stmt[4] - now) > TIME_WINDOW_S or (stmt[1], stmt[5]) in seen:
        return "time-skew"
    return "ok"


# -- RP-3: PDUs ----------------------------------------------------------------------------------


def frame(pdu: dict[int, Any]) -> bytes:
    """RP-3 §2: two bytes of length, big-endian, then the PDU."""
    raw = cbor.encode(pdu)
    if not 0 < len(raw) < 0x10000:
        raise ValueError("a PDU is 1 to 65535 bytes")
    return len(raw).to_bytes(2, "big") + raw


def unframe(data: bytes, max_pdu: int = 0xFFFF) -> dict[int, Any]:
    """RP-3 §2: one framed PDU back to its map, at a receiver that takes PDUs of up to `max_pdu`
    bytes; ValueError("too-large") for a longer one, ValueError("malformed") for one that is not a
    PDU."""
    if len(data) < 2:
        raise ValueError("malformed")
    n = int.from_bytes(data[:2], "big")
    if n == 0:
        raise ValueError("malformed")
    if n > max_pdu:
        raise ValueError("too-large")
    if len(data) != 2 + n:
        raise ValueError("malformed")
    try:
        pdu = cbor.decode(data[2:])
    except cbor.NotCanonical as err:
        raise ValueError("malformed") from err
    if not isinstance(pdu, dict) or pdu.get(0) not in PDU_TYPES.values():
        raise ValueError("malformed")
    return pdu


def statement_from_hello(hello: dict[int, Any]) -> dict[int, Any]:
    """RP-3 §5.1: the statement a called station rebuilds from HELLO."""
    return statement(
        hello[3], hello[4], hello[5], [o[0] for o in hello[8]], time=hello[6], nonce=hello[7]
    )


def statement_from_welcome(hello: dict[int, Any], welcome: dict[int, Any]) -> dict[int, Any]:
    """RP-1 §6.5, RP-3 §10: the statement a caller rebuilds from a called station's WELCOME."""
    body = credential_body(welcome[13])
    return statement(
        body[3], body[4], hello[4], [w[1] for w in welcome[7]], time=welcome[10], nonce=hello[7]
    )


# -- RP-1 §7.1: DNS records ----------------------------------------------------------------------


def api_of(records: list[str]) -> str | None:
    """RP-1 §7.1: a domain's API, from its `_radiopost` TXT records: the one `url` its valid API
    records give, or None when they give none, or more than one."""
    urls = {t["url"] for t in map(parse_txt, records) if t is not None and t["t"] == "api"}
    return urls.pop() if len(urls) == 1 else None


def parse_txt(txt: str) -> dict[str, str] | None:
    """One `_radiopost` TXT record, or None when it must be ignored."""
    tags: dict[str, str] = {}
    for raw in txt.split(";"):
        part = raw.strip()
        if not part:
            continue
        name, eq, value = part.partition("=")
        name, value = name.strip(), value.strip()
        if not eq or not name or name in tags:
            return None
        tags[name] = value
    if tags.get("v") != "RP1":
        return None
    if tags.get("t") == "api":
        return tags if re.fullmatch(r"https://[^\s]+", tags.get("url", "")) else None
    if tags.get("t") == "key":
        try:
            public = base64.b64decode(tags.get("p", ""), validate=True)
        except ValueError:
            return None
        if len(public) != 32 or tags.get("kid") != kid(public).hex():
            return None
        return tags
    return None


GRANT_MOST_S = 3600  # RP-5 §6.10: a grant lasts an hour at most


def make_grant(
    credential: bytes, grant_id: bytes, expires: int, base_url: str, device_secret: bytes
) -> bytes:
    """RP-5 §6.10: a device grant's CBOR (its text is this in base64url), signed by the granting
    device's key."""
    body = {1: 1, 2: credential, 3: grant_id, 4: expires, 5: base_url}
    signature = sign(CTX_GRANT, cbor.encode(body), device_secret)
    return cbor.encode([body, signature])


def read_grant(raw: bytes) -> tuple[dict[int, Any], bytes] | None:
    """RP-5 §6.10: a grant's body and signature, or None when it does not have the form
    (deterministic CBOR, the five keys and their types, a 64-byte signature)."""
    try:
        value = cbor.decode(raw)
    except ValueError:
        return None
    if not (isinstance(value, list) and len(value) == 2):
        return None
    body, signature = value
    if not (isinstance(body, dict) and isinstance(signature, bytes) and len(signature) == 64):
        return None
    if set(body) != {1, 2, 3, 4, 5} or body[1] != 1:
        return None
    if not (
        isinstance(body[2], bytes)
        and isinstance(body[3], bytes)
        and len(body[3]) == 16
        and isinstance(body[4], int)
        and not isinstance(body[4], bool)
        and body[4] >= 0
        and isinstance(body[5], str)
    ):
        return None
    return body, signature
