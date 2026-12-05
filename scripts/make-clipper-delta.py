#!/usr/bin/env python3
"""Create the pinned offline M-Flasher recipe from the two official packages."""

import argparse
import hashlib
from pathlib import Path
import struct


OLD_SHA = "cb976dff03c73032d1265be2a925bf0ec703565096c03aba3c72a818ab4628f1"
NEW_SHA = "b29d53498a7bc40eb6d8409270b15b53576a6d116c2839217ac6210bf96e752a"
BLOCK = 32
MAGIC = b"MFLASH-D1"


def read_package(path, expected):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"{path} does not match the official release SHA-256")
    return data


def make_delta(old, new):
    # Index source blocks. Scan the target byte by byte so moved blocks can
    # still be copied even when their new offsets are not block-aligned.
    offsets = {}
    for addr in range(0, len(old) - BLOCK + 1, BLOCK):
        offsets.setdefault(old[addr:addr + BLOCK], addr)

    delta = bytearray(MAGIC)
    pos = start = 0
    while pos + BLOCK <= len(new):
        addr = offsets.get(new[pos:pos + BLOCK])
        if addr is None:
            pos += 1
            continue
        if start < pos:
            delta.extend(struct.pack("<BI", 0, pos - start))
            delta.extend(new[start:pos])
        length = BLOCK
        while addr + length < len(old) and pos + length < len(new) and old[addr + length] == new[pos + length]:
            length += 1
        delta.extend(struct.pack("<BII", 1, addr, length))
        pos += length
        start = pos
    if start < len(new):
        delta.extend(struct.pack("<BI", 0, len(new) - start))
        delta.extend(new[start:])
    return delta


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("clipper_13", type=Path)
    parser.add_argument("clipper_131", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()

    try:
        old = read_package(args.clipper_13, OLD_SHA)
        new = read_package(args.clipper_131, NEW_SHA)
        delta = make_delta(old, new)
        with args.output.open("xb") as output:
            output.write(delta)
    except (ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")

    print(f"{hashlib.sha256(delta).hexdigest()}  {args.output} ({len(delta)} bytes)")


if __name__ == "__main__":
    main()
