# SPDX-License-Identifier: MIT OR Apache-2.0
"""Keep RadioPost's copies of Aether's rules files byte for byte (design 14, C5).

`python tools/rules_sync.py --from ../aether-hf` copies each file from an Aether checkout;
`--check` compares the copies with Aether's master on GitHub (or `--from`, when given) and
fails on any difference. Standard library only.
"""

import argparse
import pathlib
import sys
import urllib.request

FILES = ["us-fcc-part97.json", "uk-ofcom-ofw611.json"]
HERE = pathlib.Path(__file__).resolve().parent.parent / "core" / "radiopost" / "rules"
AETHER = "core/aetherd/data/regulatory"
RAW = "https://raw.githubusercontent.com/KK4ODA/aether-hf/master/" + AETHER + "/"


def aether_copy(name: str, checkout: pathlib.Path | None) -> bytes:
    if checkout is not None:
        return (checkout / AETHER / name).read_bytes()
    with urllib.request.urlopen(RAW + name, timeout=30) as answer:
        return answer.read()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--from", dest="checkout", type=pathlib.Path, help="an Aether checkout")
    parser.add_argument("--check", action="store_true", help="compare, change nothing")
    args = parser.parse_args()
    if not args.check and args.checkout is None:
        parser.error("copying needs --from")
    differ = []
    for name in FILES:
        theirs = aether_copy(name, args.checkout)
        ours = HERE / name
        if args.check:
            if not ours.exists() or ours.read_bytes() != theirs:
                differ.append(name)
        else:
            ours.write_bytes(theirs)
            print(f"copied {name}")
    for name in differ:
        print(f"{name}: differs from Aether's", file=sys.stderr)
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
