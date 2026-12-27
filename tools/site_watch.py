# SPDX-License-Identifier: MIT OR Apache-2.0
"""Say whether radiopost.org shows the gateway lists as the post offices publish them now.

radiopost.org is a static site: it reads the post offices' signed gateway lists when it is built
(its scripts/sync-directory.mjs) and its pages read only the status lists live. A gateway whose
operator changes its channels updates its record, and the record's `updated` moves (RP-5 §6.4);
the site shows the old channels until its next build. This compares each record's `updated` in
every list the site read with what the site's own data/directory.json holds, and prints a
fingerprint of the lists when they differ, so .github/workflows/site-watch.yml can ask the site
to build again. It reads only what is public; it verifies nothing, since the build does.

Exit status: 0 the site is current (nothing printed), 1 the site is behind (the fingerprint
printed), 2 the comparison could not be made (the site or a list did not answer): no build is
asked for then, and the site's daily build remains the backstop.
"""

import base64
import hashlib
import json
import sys
import urllib.request

SITE = "https://radiopost.org"
TIMEOUT_S = 30


def fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "radiopost-site-watch"})
    with urllib.request.urlopen(req, timeout=TIMEOUT_S) as res:
        return res.read()


def payload(jws: str) -> dict:
    """The JWS's payload, unverified (RP-0 §5: compact serialization, base64url)."""
    part = jws.strip().split(".")[1]
    return json.loads(base64.urlsafe_b64decode(part + "=" * (-len(part) % 4)))


def published(sources: list[dict]) -> dict[str, set[int]]:
    """Each callsign's `updated` values across the lists the site read and verified."""
    seen: dict[str, set[int]] = {}
    for src in sources:
        if not src.get("verified") or not src.get("api"):
            continue  # a list the site could not verify is not on its pages either
        doc = payload(fetch(f"{src['api']}/gateways").decode())
        for g in doc.get("gateways", []):
            seen.setdefault(str(g.get("callsign")).upper(), set()).add(g.get("updated"))
    return seen


def shown(directory: dict) -> dict[str, int]:
    return {str(g["callsign"]).upper(): g.get("updated") for g in directory.get("gateways", [])}


def behind(lists: dict[str, set[int]], site: dict[str, int]) -> list[str]:
    """What the site shows wrongly: a callsign added, gone, or with another record."""
    said = [f"{c} is listed and not on the site" for c in sorted(lists.keys() - site.keys())]
    said += [f"{c} is on the site and no longer listed" for c in sorted(site.keys() - lists.keys())]
    said += [
        f"{c}'s record changed"
        for c in sorted(lists.keys() & site.keys())
        if site[c] not in lists[c]
    ]
    return said


def main() -> int:
    try:
        directory = json.loads(fetch(f"{SITE}/data/directory.json"))
        lists = published(directory.get("sources", []))
    except (OSError, ValueError, KeyError, IndexError) as e:
        print(f"could not compare: {e}", file=sys.stderr)
        return 2
    said = behind(lists, shown(directory))
    if not said:
        return 0
    for line in said:
        print(line, file=sys.stderr)
    state = sorted((c, sorted(u for u in lists[c] if u is not None)) for c in lists)
    print(hashlib.sha256(json.dumps(state).encode()).hexdigest()[:16])
    return 1


if __name__ == "__main__":
    sys.exit(main())
