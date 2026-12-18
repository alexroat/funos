#!/usr/bin/env python3
"""Verify the H618 build artifacts without pretending to replace hardware."""

import argparse
import shutil
import struct
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--elf", required=True)
    parser.add_argument("--bin", required=True)
    parser.add_argument("--dtb-dir", required=True)
    parser.add_argument("--boot", required=True)
    parser.add_argument("--bootscr", required=True)
    args = parser.parse_args()

    with open(args.elf, "rb") as handle:
        elf = handle.read(64)
    if elf[:4] != b"\x7fELF" or struct.unpack_from("<Q", elf, 24)[0] != 0x40200000:
        print("H618 ELF entry is not 0x40200000", file=sys.stderr)
        return 1
    with open(args.bin, "rb") as handle:
        raw = handle.read()
    if len(raw) < 4096 or raw[:4] == b"\x7fELF":
        print("H618 raw image is not a flattened kernel", file=sys.stderr)
        return 1

    dtc = shutil.which("dtc")
    if dtc is None:
        print("dtc is required for the H618 DTB check", file=sys.stderr)
        return 1
    expected = {
        "1g": "reg = <0x00 0x40000000 0x00 0x40000000>;",
        "2g": "reg = <0x00 0x40000000 0x00 0x80000000>;",
        "4g": "reg = <0x00 0x40000000 0x01 0x00>;",
    }
    for name, memory in expected.items():
        path = "{}/capax-h618-{}.dtb".format(args.dtb_dir, name)
        with open(path, "rb") as handle:
            header = handle.read(8)
        if header[:4] != b"\xd0\x0d\xfe\xed":
            print("{} is not an FDT".format(path), file=sys.stderr)
            return 1
        text = subprocess.check_output(
            [dtc, "-I", "dtb", "-O", "dts", path], stderr=subprocess.DEVNULL
        ).decode("utf-8", "replace")
        if text.count("cpu@") != 4 or 'method = "smc";' not in text:
            print("{} lacks four CPUs or SMC PSCI".format(path), file=sys.stderr)
            return 1
        if "memory@40000000" not in text or memory not in text:
            print("{} has the wrong memory map".format(path), file=sys.stderr)
            return 1

    with open(args.boot, "r", encoding="utf-8") as handle:
        script = handle.read()
    for needed in ("fatload", "CAPAX.BIN", "CAPAX1G.DTB", "0x40200000", "0x4e000000", "go 0x40200000"):
        if needed not in script:
            print("H618 boot script is missing {!r}".format(needed), file=sys.stderr)
            return 1
    with open(args.bootscr, "rb") as handle:
        scr = handle.read(64)
    if len(scr) < 64 or scr[:4] != b"\x27\x05\x19\x56":
        print("H618 boot.scr is not a U-Boot legacy script image", file=sys.stderr)
        return 1
    print(
        "capax-h618: artifacts ok (ELF entry 0x40200000, {} raw bytes, 1g/2g/4g DTB, boot script/scr)".format(
            len(raw)
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
