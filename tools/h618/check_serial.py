#!/usr/bin/env python3
"""Check the H618 serial-initrd boot variant (no hardware claim)."""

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
    parser.add_argument("--initrd", required=True)
    parser.add_argument("--boot", required=True)
    parser.add_argument("--bootscr", required=True)
    args = parser.parse_args()
    with open(args.elf, "rb") as handle:
        elf = handle.read(64)
    if elf[:4] != b"\x7fELF" or struct.unpack_from("<Q", elf, 24)[0] != 0x40200000:
        print("H618 serial ELF entry is not 0x40200000", file=sys.stderr)
        return 1
    with open(args.bin, "rb") as handle:
        raw = handle.read()
    if len(raw) < 4096 or raw[:4] == b"\x7fELF":
        print("H618 serial raw image is invalid", file=sys.stderr)
        return 1
    with open(args.initrd, "rb") as handle:
        initrd = handle.read()
    if len(initrd) != 0x40000 or initrd[:8] != b"FUNOIRD1":
        print("H618 serial initrd is not a 0x40000 FUNOIRD1 archive", file=sys.stderr)
        return 1
    dtc = shutil.which("dtc")
    if dtc is None:
        print("dtc is required", file=sys.stderr)
        return 1
    expected = {
        "1g": "reg = <0x00 0x40000000 0x00 0x40000000>;",
        "2g": "reg = <0x00 0x40000000 0x00 0x80000000>;",
        "4g": "reg = <0x00 0x40000000 0x01 0x00>;",
    }
    for name, memory in expected.items():
        path = "{}/funos-h618-{}.dtb".format(args.dtb_dir, name)
        text = subprocess.check_output([dtc, "-I", "dtb", "-O", "dts", path], stderr=subprocess.DEVNULL).decode("utf-8", "replace")
        if "funos.initrd=0x4f000000,0x40000" not in text or memory not in text:
            print("{} lacks the serial initrd bootargs or memory map".format(path), file=sys.stderr)
            return 1
    with open(args.boot, "r", encoding="utf-8") as handle:
        script = handle.read()
    for needed in ("fatload", "FUNOS.BIN", "FUNOS1G.DTB", "INITRD.BIN", "0x4f000000", "go 0x40200000"):
        if needed not in script:
            print("H618 serial boot script is missing {!r}".format(needed), file=sys.stderr)
            return 1
    with open(args.bootscr, "rb") as handle:
        scr = handle.read(8)
    if len(scr) < 8 or scr[:4] != b"\x27\x05\x19\x56":
        print("H618 serial boot.scr is not a U-Boot script image", file=sys.stderr)
        return 1
    print("funos-h618-serial: ok (init-smoke ELF/raw, 256 KiB initrd, 1g/2g/4g DTBs, serial boot script/scr)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
