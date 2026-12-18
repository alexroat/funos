#!/usr/bin/env python3
"""Build a bootable-looking H618 SD image using only Python stdlib.

Layout: MBR, U-Boot/SPL at byte 8 KiB, and one FAT16 partition at 1 MiB with
CAPAX.BIN, CAPAX1G/2G/4G.DTB and BOOT.SCR. This script never writes a device;
it only creates a regular image file under out/.
"""

import argparse
import datetime
import struct
import sys
from pathlib import Path

SECTOR = 512
PART_START = 2048
IMAGE_MIB = 64
CLUSTER_SECTORS = 8
RESERVED = 1
FATS = 2
ROOT_ENTRIES = 512
ROOT_SECTORS = ROOT_ENTRIES * 32 // SECTOR
PART_SECTORS = (IMAGE_MIB - 1) * 1024 * 1024 // SECTOR


def fat_layout():
    fat_sectors = 1
    for _ in range(8):
        data_sectors = PART_SECTORS - RESERVED - ROOT_SECTORS - FATS * fat_sectors
        clusters = data_sectors // CLUSTER_SECTORS
        fat_sectors = ((clusters + 2) * 2 + SECTOR - 1) // SECTOR
    if clusters < 4085 or clusters > 65524:
        raise SystemExit("FAT16 cluster count out of range: {}".format(clusters))
    return fat_sectors, clusters


def dos_datetime():
    now = datetime.datetime.now()
    date = ((now.year - 1980) << 9) | (now.month << 5) | now.day
    time = (now.hour << 11) | (now.minute << 5) | (now.second // 2)
    return time, date


def dir_entry(name, data, cluster, time, date):
    if len(name) != 11:
        raise ValueError(name)
    base, ext = name[:8], name[8:]
    entry = bytearray(32)
    entry[0:8] = base
    entry[8:11] = ext
    entry[11] = 0x20
    struct.pack_into("<HH", entry, 16, date, time)
    struct.pack_into("<HH", entry, 18, date, time)
    struct.pack_into("<H", entry, 20, cluster >> 16)
    struct.pack_into("<HH", entry, 22, time, date)
    struct.pack_into("<H", entry, 26, cluster & 0xFFFF)
    struct.pack_into("<I", entry, 28, len(data))
    return bytes(entry)


def build_fat(files):
    fat_sectors, clusters = fat_layout()
    part = bytearray(PART_SECTORS * SECTOR)
    boot = bytearray(SECTOR)
    boot[0:3] = b"\xeb\x3c\x90"
    boot[3:11] = b"CAPAX   "
    struct.pack_into("<H", boot, 11, SECTOR)
    boot[13] = CLUSTER_SECTORS
    struct.pack_into("<H", boot, 14, RESERVED)
    boot[16] = FATS
    struct.pack_into("<H", boot, 17, ROOT_ENTRIES)
    struct.pack_into("<H", boot, 19, 0)
    boot[21] = 0xF8
    struct.pack_into("<H", boot, 22, fat_sectors)
    struct.pack_into("<H", boot, 24, 63)
    struct.pack_into("<H", boot, 26, 255)
    struct.pack_into("<I", boot, 28, PART_START)
    struct.pack_into("<I", boot, 32, PART_SECTORS)
    boot[36] = 0x80
    boot[38] = 0x29
    struct.pack_into("<I", boot, 39, 0x48463136)
    boot[43:54] = b"CAPAX H618 "
    boot[54:62] = b"FAT16   "
    struct.pack_into("<H", boot, 510, 0xAA55)
    part[0:SECTOR] = boot

    fat = bytearray(fat_sectors * SECTOR)
    struct.pack_into("<H", fat, 0, 0xFFF8)
    struct.pack_into("<H", fat, 2, 0xFFFF)
    root = bytearray(ROOT_SECTORS * SECTOR)
    data_start = (RESERVED + FATS * fat_sectors + ROOT_SECTORS) * SECTOR
    cluster_bytes = CLUSTER_SECTORS * SECTOR
    next_cluster = 2
    time, date = dos_datetime()
    for index, (name, data) in enumerate(files):
        count = max(1, (len(data) + cluster_bytes - 1) // cluster_bytes)
        if next_cluster + count > clusters + 2:
            raise SystemExit("FAT partition is full")
        first = next_cluster
        for cluster_index in range(count):
            cluster = first + cluster_index
            link = cluster + 1 if cluster_index + 1 < count else 0xFFFF
            struct.pack_into("<H", fat, cluster * 2, link)
            start = data_start + (cluster - 2) * cluster_bytes
            chunk = data[cluster_index * cluster_bytes : (cluster_index + 1) * cluster_bytes]
            part[start : start + len(chunk)] = chunk
        root[index * 32 : index * 32 + 32] = dir_entry(name, data, first, time, date)
        next_cluster += count

    part[(RESERVED * SECTOR) : (RESERVED + fat_sectors) * SECTOR] = fat
    part[((RESERVED + fat_sectors) * SECTOR) : ((RESERVED + FATS * fat_sectors) * SECTOR)] = fat
    root_offset = (RESERVED + FATS * fat_sectors) * SECTOR
    part[root_offset : root_offset + ROOT_SECTORS * SECTOR] = root
    return part, fat_sectors, clusters


def mbr():
    sector = bytearray(SECTOR)
    entry = 446
    sector[entry] = 0x80
    sector[entry + 1 : entry + 4] = bytes([0xFE, 0xFF, 0xFF])
    sector[entry + 4] = 0x0E
    sector[entry + 5 : entry + 8] = bytes([0xFE, 0xFF, 0xFF])
    struct.pack_into("<I", sector, entry + 8, PART_START)
    struct.pack_into("<I", sector, entry + 12, PART_SECTORS)
    struct.pack_into("<H", sector, 510, 0xAA55)
    return sector


def verify(image, uboot, files, fat_sectors):
    if image[510:512] != b"\x55\xaa":
        raise SystemExit("MBR signature missing")
    lba, count = struct.unpack_from("<II", image, 446 + 8)
    if (lba, count) != (PART_START, PART_SECTORS):
        raise SystemExit("MBR partition layout mismatch")
    if image[PART_START * SECTOR : PART_START * SECTOR + 3] != b"\xeb\x3c\x90":
        raise SystemExit("FAT boot sector missing")
    if image[8192 : 8192 + len(uboot)] != uboot:
        raise SystemExit("U-Boot is not at the 8 KiB offset")
    # Walk root entries and compare the first cluster of each file.
    root = PART_START * SECTOR + (RESERVED + FATS * fat_sectors) * SECTOR
    for name, data in files:
        base = name[:8].decode("ascii").rstrip()
        ext = name[8:].decode("ascii").rstrip()
        found = None
        for index in range(ROOT_ENTRIES):
            entry = image[root + index * 32 : root + index * 32 + 32]
            if entry[0] == 0:
                break
            if entry[0:8].decode("ascii").rstrip() == base and entry[8:11].decode("ascii").rstrip() == ext:
                found = entry
                break
        if found is None:
            raise SystemExit("FAT file missing: {}".format(name))
        cluster = struct.unpack_from("<H", found, 26)[0]
        size = struct.unpack_from("<I", found, 28)[0]
        data_start = PART_START * SECTOR + (RESERVED + FATS * fat_sectors + ROOT_SECTORS) * SECTOR
        off = data_start + (cluster - 2) * CLUSTER_SECTORS * SECTOR
        if image[off : off + min(size, 64)] != data[: min(size, 64)]:
            raise SystemExit("FAT file data mismatch: {}".format(name))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--uboot", required=True)
    parser.add_argument("--kernel", required=True)
    parser.add_argument("--dtb-dir", required=True)
    parser.add_argument("--bootscr", required=True)
    parser.add_argument("--initrd", default=None)
    parser.add_argument("--output", required=True)
    args = parser.parse_args()

    uboot = Path(args.uboot).read_bytes()
    files = [
        (b"CAPAX   BIN", Path(args.kernel).read_bytes()),
        (b"CAPAX1G DTB", (Path(args.dtb_dir) / "capax-h618-1g.dtb").read_bytes()),
        (b"CAPAX2G DTB", (Path(args.dtb_dir) / "capax-h618-2g.dtb").read_bytes()),
        (b"CAPAX4G DTB", (Path(args.dtb_dir) / "capax-h618-4g.dtb").read_bytes()),
        (b"BOOT    SCR", Path(args.bootscr).read_bytes()),
    ]
    if args.initrd is not None:
        files.append((b"INITRD  BIN", Path(args.initrd).read_bytes()))
    if len(uboot) > PART_START * SECTOR - 8192:
        raise SystemExit("U-Boot overlaps the FAT partition")
    bytes_total = IMAGE_MIB * 1024 * 1024
    fat_sectors, clusters = fat_layout()
    part, fat_sectors, _ = build_fat(files)
    if len(part) != PART_SECTORS * SECTOR:
        raise SystemExit("unexpected partition size")
    image = bytearray(bytes_total)
    image[0:SECTOR] = mbr()
    image[8192 : 8192 + len(uboot)] = uboot
    image[PART_START * SECTOR : PART_START * SECTOR + len(part)] = part
    verify(image, uboot, files, fat_sectors)
    Path(args.output).write_bytes(image)
    print(
        "capax-h618-sd: {} ({} MiB, FAT16 {} clusters, U-Boot at 8 KiB, partition at 1 MiB)".format(
            args.output, IMAGE_MIB, clusters
        )
    )


if __name__ == "__main__":
    sys.exit(main())
