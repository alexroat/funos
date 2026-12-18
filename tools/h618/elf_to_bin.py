#!/usr/bin/env python3
"""Flatten a loadable ELF64 into the raw image U-Boot `go` can jump to."""

import argparse
import struct
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--expect-entry", default="0x40200000")
    args = parser.parse_args()
    expected_entry = int(args.expect_entry, 0)
    with open(args.input, "rb") as handle:
        data = handle.read()
    if data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
        print("not a little-endian ELF64", file=sys.stderr)
        return 1
    entry = struct.unpack_from("<Q", data, 24)[0]
    phoff = struct.unpack_from("<Q", data, 32)[0]
    phentsize = struct.unpack_from("<H", data, 54)[0]
    phnum = struct.unpack_from("<H", data, 56)[0]
    segments = []
    for index in range(phnum):
        base = phoff + index * phentsize
        p_type, p_flags, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz, p_align = struct.unpack_from(
            "<IIQQQQQQ", data, base
        )
        if p_type == 1:  # PT_LOAD
            segments.append((p_paddr, p_offset, p_filesz, p_memsz))
    if not segments:
        print("no PT_LOAD segments", file=sys.stderr)
        return 1
    load_base = min(segment[0] for segment in segments)
    if entry != expected_entry or load_base != expected_entry:
        print(
            "unexpected entry/load base: entry={:#x} load={:#x} expected={:#x}".format(
                entry, load_base, expected_entry
            ),
            file=sys.stderr,
        )
        return 1
    end = max(address + filesz for address, _offset, filesz, _memsz in segments)
    image = bytearray(end - load_base)
    for address, offset, filesz, _memsz in segments:
        start = address - load_base
        image[start : start + filesz] = data[offset : offset + filesz]
    with open(args.output, "wb") as handle:
        handle.write(image)
    print(
        "capax-h618: raw image {} bytes, entry {:#x}, {} load segments".format(
            len(image), entry, len(segments)
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
