#!/usr/bin/env python3
"""Build the small read-only funos initrd archive.

Format: magic FUNOIRD1, u32 version, u32 count, then 24-byte entries
(name[16], u32 offset, u32 size), followed by file bytes.
"""

import argparse
import struct
import sys

MAGIC = b"FUNOIRD1"
VERSION = 1
NAME_BYTES = 16
HEADER_BYTES = 16
ENTRY_BYTES = 24


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True)
    parser.add_argument("entry", nargs="+", help="name=path")
    args = parser.parse_args()

    files = []
    names = set()
    for item in args.entry:
        if "=" not in item:
            parser.error("entries must be name=path")
        name, path = item.split("=", 1)
        encoded = name.encode("ascii")
        if not encoded or len(encoded) > NAME_BYTES or b"\0" in encoded:
            parser.error("invalid entry name: {}".format(name))
        if name in names:
            parser.error("duplicate entry name: {}".format(name))
        names.add(name)
        with open(path, "rb") as handle:
            data = handle.read()
        files.append((encoded, data))

    table_end = HEADER_BYTES + len(files) * ENTRY_BYTES
    image = bytearray(table_end)
    image[0:8] = MAGIC
    image[8:12] = struct.pack("<I", VERSION)
    image[12:16] = struct.pack("<I", len(files))
    for index, (name, _data) in enumerate(files):
        entry = HEADER_BYTES + index * ENTRY_BYTES
        image[entry : entry + len(name)] = name
    for index, (name, data) in enumerate(files):
        offset = len(image)
        if offset > 0xFFFF_FFFF or len(data) > 0xFFFF_FFFF:
            parser.error("initrd too large")
        entry = HEADER_BYTES + index * ENTRY_BYTES
        image[entry + 16 : entry + 20] = struct.pack("<I", offset)
        image[entry + 20 : entry + 24] = struct.pack("<I", len(data))
        image.extend(data)
        while len(image) % 8:
            image.append(0)

    with open(args.output, "wb") as handle:
        handle.write(image)
    print("funos-initrd: {} bytes, {} entries".format(len(image), len(files)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
