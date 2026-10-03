#!/usr/bin/env python3
"""Fetch a pinned Arm-produced BSD specification through its transport mirror.

The original Arm download URL is recorded by inventory_aarch32.py. Its CDN
requires access unavailable on some development machines. This mirror retains
the source bytes, metadata and licensing, and every file is checked by SHA-256.
Files remain in gitignored refs/ and are never a library/build dependency.
"""

import argparse
import base64
import hashlib
from pathlib import Path
from urllib.request import urlopen


BASE = (
    "https://kernel.googlesource.com/pub/scm/linux/kernel/git/maz/AARCHMRS/"
    "+/47b5446cf08ef6a46c86147c7deb0d56caf99d93/"
)
HASHES = {
    "Instructions.json": "d4664a2ee00f684dcedee32e30b9891bc8fd962a03ca25d2498dd307a704cbe6",
    "Features.json": "5beafa572ee9d034504295bd85cd7cdb3ce0059df7f1168dbc17db052fbaf933",
    "Registers.json": "27510f6db0e9df5d42e110116f0a283dbd8d332364c97c428a6eec5935f35a79",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", type=Path, default=Path("refs"))
    parser.add_argument("--all", action="store_true", help="also fetch feature and register descriptions")
    args = parser.parse_args()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    names = list(HASHES) if args.all else ["Instructions.json"]
    for name in names:
        destination = args.output_dir / name
        if destination.is_file() and hashlib.sha256(destination.read_bytes()).hexdigest() == HASHES[name]:
            print(f"{name}: verified cached file")
            continue
        with urlopen(BASE + name + "?format=TEXT", timeout=60) as response:
            payload = base64.b64decode(response.read(), validate=True)
        if hashlib.sha256(payload).hexdigest() != HASHES[name]:
            raise ValueError(f"{name}: source hash mismatch; existing output preserved")
        destination.write_bytes(payload)
        print(f"{name}: downloaded and SHA-256 verified")


if __name__ == "__main__":
    main()
