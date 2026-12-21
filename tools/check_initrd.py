#!/usr/bin/env python3
"""Check entry names in a capax initrd image."""
import argparse
import struct
import sys


def read_entries(path):
    with open(path, "rb") as handle:
        data = handle.read()
    if len(data) < 16 or data[:8] != b"CAPXIRD1":
        raise ValueError("not a Capax initrd")
    version, count = struct.unpack_from("<II", data, 8)
    if version != 1:
        raise ValueError("unsupported Capax initrd version {}".format(version))
    names = []
    for index in range(count):
        entry = data[16 + index * 24 : 16 + (index + 1) * 24]
        names.append(entry[:16].split(b"\0", 1)[0].decode("ascii"))
    return len(data), names


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", required=True)
    parser.add_argument("--require", action="append", default=[])
    parser.add_argument("--forbid", action="append", default=[])
    args = parser.parse_args()
    length, names = read_entries(args.image)
    missing = [name for name in args.require if name not in names]
    present = [name for name in args.forbid if name in names]
    if missing:
        print("capax-initrd-check: missing entries: {}".format(", ".join(missing)), file=sys.stderr)
        return 1
    if present:
        print("capax-initrd-check: forbidden entries present: {}".format(", ".join(present)), file=sys.stderr)
        return 1
    print("capax-initrd-check: {} bytes, {} entries, required/forbidden entries OK".format(length, len(names)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
