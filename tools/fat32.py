#!/usr/bin/env python3
"""Format and inspect standard FAT32 volumes used by Capax tests.

No custom filesystem: the generated image has a normal FAT32 BPB, FSInfo,
backup boot sector, two FATs and a root directory cluster. It is readable by
Linux/BSD/Windows. The host reader understands LFN directory entries; the
current kernel service supports LFN names up to 255 bytes.

Usage:
  tools/fat32.py format --output out/arm64/disk.img --size-mb 64
  tools/fat32.py write IMAGE PATH --from LOCAL
  tools/fat32.py mkdir IMAGE PATH
  tools/fat32.py verify IMAGE PATH --contains TEXT
  tools/fat32.py read IMAGE PATH
  tools/fat32.py ls IMAGE [PATH]

The writer creates parent directories as needed and emits LFN entries when a
name does not fit 8.3; short names retain their historical uppercase short
entries so existing images keep the same on-disk layout.
"""
import argparse
import struct
import sys
from pathlib import Path

SECTOR = 512
FAT32_MIN_CLUSTERS = 65525


def u16(data, offset):
    return struct.unpack_from("<H", data, offset)[0]


def u32(data, offset):
    return struct.unpack_from("<I", data, offset)[0]


def put16(data, offset, value):
    struct.pack_into("<H", data, offset, value)


def put32(data, offset, value):
    struct.pack_into("<I", data, offset, value)


def format_volume(path, size_mb):
    total_sectors = size_mb * 1024 * 1024 // SECTOR
    sectors_per_cluster = 1
    reserved = 32
    fats = 2
    fat_sectors = 1
    while True:
        data_sectors = total_sectors - reserved - fats * fat_sectors
        clusters = data_sectors // sectors_per_cluster
        needed = ((clusters + 2) * 4 + SECTOR - 1) // SECTOR
        if needed <= fat_sectors:
            break
        fat_sectors = needed
    if clusters < FAT32_MIN_CLUSTERS:
        raise SystemExit("image too small for FAT32: %d clusters" % clusters)
    root_cluster = 2
    boot = bytearray(SECTOR)
    boot[0:3] = b"\xeb\x58\x90"
    boot[3:11] = b"MSDOS5.0"
    put16(boot, 11, SECTOR)
    boot[13] = sectors_per_cluster
    put16(boot, 14, reserved)
    boot[16] = fats
    put16(boot, 17, 0)       # root entries (FAT32 always 0)
    put16(boot, 19, 0)
    boot[21] = 0xF8
    put16(boot, 22, 0)       # FAT size 16 (FAT32 uses 32)
    put16(boot, 24, 32)      # sectors per track (geometry only)
    put16(boot, 26, 64)      # heads (geometry only)
    put32(boot, 28, 0)       # hidden sectors
    put32(boot, 32, total_sectors)
    put32(boot, 36, fat_sectors)
    put16(boot, 40, 0)       # extended flags
    put16(boot, 42, 0)       # filesystem version
    put32(boot, 44, root_cluster)
    put16(boot, 48, 1)       # FSInfo sector
    put16(boot, 50, 6)       # backup boot sector
    boot[64] = 0x80          # drive number
    boot[66] = 0x29          # boot signature
    put32(boot, 67, 0x43415058)  # volume id "CAPX"
    boot[71:82] = b"CAPAX      "
    boot[82:90] = b"FAT32   "
    boot[510:512] = b"\x55\xaa"

    fsinfo = bytearray(SECTOR)
    put32(fsinfo, 0, 0x41615252)
    put32(fsinfo, 484, 0x61417272)
    put32(fsinfo, 488, clusters - 1)
    put32(fsinfo, 492, 3)
    put32(fsinfo, 508, 0xaa550000)

    fat = bytearray(fat_sectors * SECTOR)
    put32(fat, 0, 0x0FFFFFF8)
    put32(fat, 4, 0x0FFFFFFF)
    put32(fat, 8, 0x0FFFFFFF)  # root directory cluster

    root = bytearray(SECTOR * sectors_per_cluster)
    root[0:11] = b"CAPAX      "
    root[11] = 0x08  # volume label

    with open(path, "wb") as handle:
        handle.truncate(total_sectors * SECTOR)
        handle.seek(0)
        handle.write(boot)
        handle.seek(SECTOR)
        handle.write(fsinfo)
        handle.seek(6 * SECTOR)
        handle.write(boot)
        handle.seek(7 * SECTOR)
        handle.write(fsinfo)
        for index in range(fats):
            handle.seek((reserved + index * fat_sectors) * SECTOR)
            handle.write(fat)
        data_start = (reserved + fats * fat_sectors) * SECTOR
        handle.seek(data_start + (root_cluster - 2) * SECTOR * sectors_per_cluster)
        handle.write(root)


class Volume:
    def __init__(self, path):
        self.handle = open(path, "rb")
        self.boot = self.handle.read(SECTOR)
        if len(self.boot) != SECTOR or self.boot[510:512] != b"\x55\xaa":
            raise ValueError("not a FAT volume (missing boot signature)")
        self.bytes_per_sector = u16(self.boot, 11)
        self.sectors_per_cluster = self.boot[13]
        self.reserved = u16(self.boot, 14)
        self.fats = self.boot[16]
        self.fat_sectors = u32(self.boot, 36)
        self.root_cluster = u32(self.boot, 44)
        self.total_sectors = u32(self.boot, 32)
        if self.bytes_per_sector != SECTOR:
            raise ValueError("unsupported sector size")
        if self.fat_sectors == 0:
            raise ValueError("not FAT32 (no 32-bit FAT size)")
        if self.boot[82:90] != b"FAT32   ":
            raise ValueError("boot sector is not labelled FAT32")
        self.fat_offset = self.reserved * SECTOR
        self.data_offset = (self.reserved + self.fats * self.fat_sectors) * SECTOR
        self.cluster_size = self.bytes_per_sector * self.sectors_per_cluster

    def close(self):
        self.handle.close()

    def fat_entry(self, cluster):
        self.handle.seek(self.fat_offset + cluster * 4)
        raw = self.handle.read(4)
        if len(raw) != 4:
            raise ValueError("FAT entry out of range")
        return u32(raw, 0) & 0x0FFFFFFF

    def cluster_chain(self, cluster):
        seen = set()
        while 2 <= cluster < 0x0FFFFFF8:
            if cluster in seen:
                raise ValueError("FAT cluster loop")
            seen.add(cluster)
            yield cluster
            cluster = self.fat_entry(cluster)

    def read_cluster(self, cluster):
        self.handle.seek(self.data_offset + (cluster - 2) * self.cluster_size)
        return self.handle.read(self.cluster_size)

    def read_chain(self, cluster):
        data = bytearray()
        for item in self.cluster_chain(cluster):
            data.extend(self.read_cluster(item))
        return bytes(data)

    @staticmethod
    def short_name(raw, offset):
        name = bytearray(raw[offset:offset + 11])
        if not name or name[0] == 0:
            return None
        if name[0] == 0xE5 or raw[offset + 11] == 0x0F:
            return None
        attrs = raw[offset + 11]
        if attrs & 0x08:
            return None
        base = bytes(name[:8]).rstrip(b" ").decode("ascii", "replace")
        ext = bytes(name[8:11]).rstrip(b" ").decode("ascii", "replace")
        if not base:
            return None
        return base + (("." + ext) if ext else "")

    @staticmethod
    def lfn_piece(raw):
        chars = bytearray(raw[1:11] + raw[14:26] + raw[28:32])
        text = chars.decode("utf-16le", "replace")
        return text

    def entries(self, cluster):
        data = self.read_chain(cluster)
        lfn_parts = {}
        for offset in range(0, len(data), 32):
            raw = data[offset:offset + 32]
            if not raw:
                break
            if raw[0] == 0:
                lfn_parts.clear()
                break
            if raw[0] == 0xE5:
                lfn_parts.clear()
                continue
            attrs = raw[11]
            if attrs == 0x0F:
                order = raw[0] & 0x3F
                if order:
                    lfn_parts[order] = self.lfn_piece(raw)
                continue
            name = self.short_name(raw, 0)
            if lfn_parts:
                long_name = "".join(lfn_parts[key] for key in sorted(lfn_parts))
                long_name = long_name.split("\x00", 1)[0].rstrip("\uffff")
                if long_name:
                    name = long_name
                lfn_parts.clear()
            if name is None or name in (".", ".."):
                continue
            first = (u16(raw, 20) << 16) | u16(raw, 26)
            size = u32(raw, 28)
            yield name, bool(attrs & 0x10), first, size

    def find(self, path):
        current = self.root_cluster
        parts = [part for part in path.strip("/").split("/") if part]
        entry = None
        for index, part in enumerate(parts):
            entry = None
            for name, is_dir, first, size in self.entries(current):
                if name.lower() == part.lower():
                    entry = (name, is_dir, first, size)
                    break
            if entry is None:
                raise FileNotFoundError(path)
            if index + 1 < len(parts):
                if not entry[1]:
                    raise NotADirectoryError(path)
                current = entry[2]
            elif entry[1] and entry[2] != 0:
                current = entry[2]
        if entry is None:
            if current == self.root_cluster:
                return None
            raise FileNotFoundError(path)
        return entry

    def read_file(self, path):
        entry = self.find(path)
        if entry is None or entry[1]:
            raise IsADirectoryError(path)
        if entry[2] == 0:
            return b""
        data = self.read_chain(entry[2])
        return data[:entry[3]]

    def list_dir(self, path):
        if path.strip("/"):
            entry = self.find(path)
            if entry is None or not entry[1]:
                raise NotADirectoryError(path)
            cluster = entry[2]
        else:
            cluster = self.root_cluster
        return [(name, is_dir, size) for name, is_dir, _, size in self.entries(cluster)]


class Fat32Writer:
    """Small FAT32 writer for rootfs images (stdlib only, 8.3 + LFN)."""

    def __init__(self, path):
        self.handle = open(path, "r+b")
        self.boot = self.handle.read(SECTOR)
        if len(self.boot) != SECTOR or self.boot[510:512] != b"\x55\xaa":
            raise ValueError("not a FAT volume (missing boot signature)")
        self.bytes_per_sector = u16(self.boot, 11)
        self.sectors_per_cluster = self.boot[13]
        self.reserved = u16(self.boot, 14)
        self.fats = self.boot[16]
        self.fat_sectors = u32(self.boot, 36)
        self.root_cluster = u32(self.boot, 44)
        self.total_sectors = u32(self.boot, 32)
        if self.bytes_per_sector != SECTOR or self.fat_sectors == 0:
            raise ValueError("unsupported FAT32 volume")
        self.fat_offset = self.reserved * SECTOR
        self.data_offset = (self.reserved + self.fats * self.fat_sectors) * SECTOR
        self.cluster_size = SECTOR * self.sectors_per_cluster
        data_sectors = self.total_sectors - (self.reserved + self.fats * self.fat_sectors)
        self.clusters = data_sectors // self.sectors_per_cluster
        if self.clusters < FAT32_MIN_CLUSTERS:
            raise ValueError("not FAT32 (too few clusters)")

    def close(self):
        self.handle.close()

    def fat_entry(self, cluster):
        self.handle.seek(self.fat_offset + cluster * 4)
        raw = self.handle.read(4)
        if len(raw) != 4:
            raise ValueError("FAT entry out of range")
        return u32(raw, 0) & 0x0FFFFFFF

    def write_fat_entry(self, cluster, value):
        for index in range(self.fats):
            offset = self.fat_offset + index * self.fat_sectors * SECTOR + cluster * 4
            self.handle.seek(offset)
            raw = self.handle.read(4)
            if len(raw) != 4:
                raise ValueError("FAT entry out of range")
            old = u32(raw, 0)
            self.handle.seek(offset)
            self.handle.write(struct.pack("<I", (old & 0xF0000000) | (value & 0x0FFFFFFF)))

    def cluster_chain(self, cluster):
        seen = set()
        while 2 <= cluster < 0x0FFFFFF8:
            if cluster in seen:
                raise ValueError("FAT cluster loop")
            seen.add(cluster)
            yield cluster
            cluster = self.fat_entry(cluster)

    def read_cluster(self, cluster):
        self.handle.seek(self.data_offset + (cluster - 2) * self.cluster_size)
        return self.handle.read(self.cluster_size)

    def write_cluster(self, cluster, data):
        if len(data) > self.cluster_size:
            raise ValueError("cluster data too large")
        self.handle.seek(self.data_offset + (cluster - 2) * self.cluster_size)
        self.handle.write(data + bytes(self.cluster_size - len(data)))

    def allocate_chain(self, count):
        free = []
        for cluster in range(2, self.clusters + 2):
            if self.fat_entry(cluster) == 0:
                free.append(cluster)
                if len(free) == count:
                    break
        if len(free) < count:
            raise ValueError("rootfs image is full")
        for index, cluster in enumerate(free):
            next_cluster = free[index + 1] if index + 1 < len(free) else 0x0FFFFFFF
            self.write_fat_entry(cluster, next_cluster)
        return free

    def read_chain(self, cluster):
        data = bytearray()
        for item in self.cluster_chain(cluster):
            data.extend(self.read_cluster(item))
        return data

    def write_chain(self, chain, data):
        for index, cluster in enumerate(chain):
            start = index * self.cluster_size
            chunk = data[start:start + self.cluster_size]
            self.write_cluster(cluster, chunk)

    @staticmethod
    def is_short_name(name):
        upper = name.upper()
        if not name or name in (".", "..") or any(ord(char) < 0x20 or ord(char) > 0x7e for char in upper):
            return False
        if upper.count(".") > 1:
            return False
        base, _, ext = upper.partition(".")
        return bool(base) and len(base) <= 8 and len(ext) <= 3 and not any(char in base + ext for char in '"/\\:*?<>| ')

    @staticmethod
    def short_name(name):
        if not Fat32Writer.is_short_name(name):
            raise ValueError("name does not fit 8.3: %r" % name)
        upper = name.upper()
        base, _, ext = upper.partition(".")
        return (base.ljust(8) + ext.ljust(3)).encode("ascii")

    @staticmethod
    def lfn_checksum(short):
        total = 0
        for byte in short:
            total = (((total & 1) << 7) + (total >> 1) + byte) & 0xFF
        return total

    @classmethod
    def lfn_entries(cls, name, short):
        encoded = [ord(char) for char in name] + [0]
        entries = []
        pieces = [encoded[index:index + 13] for index in range(0, len(encoded), 13)]
        for piece_index in range(len(pieces) - 1, -1, -1):
            piece = pieces[piece_index]
            entry = bytearray(32)
            entry[0] = (piece_index + 1) | (0x40 if piece_index == len(pieces) - 1 else 0)
            entry[11] = 0x0F
            entry[13] = cls.lfn_checksum(short)
            chars = piece[:13]
            while len(chars) < 13:
                chars.append(0xFFFF)
            for char_index, value in enumerate(chars):
                if char_index < 5:
                    offset = 1 + char_index * 2
                elif char_index < 11:
                    offset = 14 + (char_index - 5) * 2
                else:
                    offset = 28 + (char_index - 11) * 2
                struct.pack_into("<H", entry, offset, value)
            entries.append(bytes(entry))
        return entries

    def unique_short(self, directory, name):
        if self.is_short_name(name):
            return self.short_name(name), []
        upper = name.upper()
        base, _, ext = upper.partition(".")
        clean_base = "".join(char for char in base if char.isalnum() or char in "_~!#$%&'()-@^") or "APP"
        clean_ext = "".join(char for char in ext if char.isalnum() or char in "_~!#$%&'()-@^")[:3]
        for suffix in range(1, 10):
            alias_base = (clean_base[:6].ljust(6) + "~" + str(suffix))[:8]
            short = (alias_base.ljust(8) + clean_ext.ljust(3)).encode("ascii")
            if self.find_entry(directory, short) is None:
                return short, self.lfn_entries(name, short)
        raise ValueError("too many long-name collisions: %r" % name)

    @staticmethod
    def make_entry(short, attr, first_cluster, size):
        entry = bytearray(32)
        entry[0:11] = short
        entry[11] = attr
        struct.pack_into("<HH", entry, 16, 0x0021, 0)
        struct.pack_into("<H", entry, 20, (first_cluster >> 16) & 0xFFFF)
        struct.pack_into("<HH", entry, 22, 0, 0x0021)
        struct.pack_into("<H", entry, 26, first_cluster & 0xFFFF)
        struct.pack_into("<I", entry, 28, size)
        return bytes(entry)

    def find_entry(self, directory, short):
        for cluster in self.cluster_chain(directory):
            data = self.read_cluster(cluster)
            for offset in range(0, len(data), 32):
                entry = data[offset:offset + 32]
                if entry[0] == 0:
                    return None
                if entry[0] == 0xE5 or entry[11] == 0x0F or entry[11] & 0x08:
                    continue
                if entry[0:11] == short:
                    first = (u16(entry, 20) << 16) | u16(entry, 26)
                    return bool(entry[11] & 0x10), first, u32(entry, 28)
        return None

    def find_name(self, directory, name):
        lfn_parts = {}
        for cluster in self.cluster_chain(directory):
            data = self.read_cluster(cluster)
            for offset in range(0, len(data), 32):
                raw = data[offset:offset + 32]
                if raw[0] == 0:
                    return None
                if raw[0] == 0xE5:
                    lfn_parts.clear()
                    continue
                attrs = raw[11]
                if attrs == 0x0F:
                    order = raw[0] & 0x3F
                    if order:
                        lfn_parts[order] = Volume.lfn_piece(raw)
                    continue
                if attrs & 0x08:
                    lfn_parts.clear()
                    continue
                short = bytes(raw[0:11])
                base = short[:8].rstrip(b" ").decode("ascii", "replace")
                ext = short[8:11].rstrip(b" ").decode("ascii", "replace")
                entry_name = base + (("." + ext) if ext else "")
                if lfn_parts:
                    long_name = "".join(lfn_parts[key] for key in sorted(lfn_parts))
                    long_name = long_name.split("\x00", 1)[0].rstrip("\uffff")
                    if long_name:
                        entry_name = long_name
                    lfn_parts.clear()
                if entry_name.lower() == name.lower():
                    first = (u16(raw, 20) << 16) | u16(raw, 26)
                    return bool(attrs & 0x10), first, u32(raw, 28)
        return None

    def add_entries(self, directory, entries):
        if not entries:
            return
        chain = list(self.cluster_chain(directory))
        need = len(entries)
        for cluster in chain:
            data = bytearray(self.read_cluster(cluster))
            for offset in range(0, len(data), 32):
                end = offset + need * 32
                if end > len(data):
                    break
                if all(data[offset + slot * 32] in (0, 0xE5) for slot in range(need)):
                    for index, entry in enumerate(entries):
                        start = offset + index * 32
                        data[start:start + 32] = entry
                    self.write_cluster(cluster, data)
                    return
        slots_per_cluster = self.cluster_size // 32
        if need > slots_per_cluster:
            raise ValueError("too many directory entries for one cluster")
        new_cluster = self.allocate_chain(1)[0]
        self.write_fat_entry(chain[-1], new_cluster)
        data = bytearray(self.cluster_size)
        for index, entry in enumerate(entries):
            data[index * 32:(index + 1) * 32] = entry
        self.write_cluster(new_cluster, data)

    def mkdir(self, parent, name):
        found = self.find_name(parent, name)
        if found is not None:
            is_dir, first, _ = found
            if not is_dir:
                raise ValueError("path component is a file: %s" % name)
            return first
        short, lfn = self.unique_short(parent, name)
        cluster = self.allocate_chain(1)[0]
        data = bytearray(self.cluster_size)
        data[0:32] = self.make_entry(b".          ", 0x10, cluster, 0)
        parent_for_dotdot = 0 if parent == self.root_cluster else parent
        data[32:64] = self.make_entry(b"..         ", 0x10, parent_for_dotdot, 0)
        self.write_cluster(cluster, data)
        self.add_entries(parent, lfn + [self.make_entry(short, 0x10, cluster, 0)])
        return cluster

    def write_file(self, parent, name, data):
        for suffix in range(1, 100):
            if self.is_short_name(name):
                short = self.short_name(name)
                lfn = []
            else:
                upper = name.upper()
                base, _, ext = upper.partition(".")
                clean_base = "".join(char for char in base if char.isalnum() or char in "_~!#$%&'()-@^") or "APP"
                clean_ext = "".join(char for char in ext if char.isalnum() or char in "_~!#$%&'()-@^")[:3]
                alias_base = (clean_base[:6].ljust(6) + "~" + str(suffix))[:8]
                short = (alias_base.ljust(8) + clean_ext.ljust(3)).encode("ascii")
                lfn = self.lfn_entries(name, short)
            if self.find_entry(parent, short) is None:
                break
            lfn = []
        else:
            raise ValueError("too many long-name collisions: %r" % name)
        if self.find_name(parent, name) is not None:
            raise ValueError("file already exists: %s" % name)
        count = (len(data) + self.cluster_size - 1) // self.cluster_size
        chain = self.allocate_chain(count) if count else []
        if chain:
            self.write_chain(chain, data)
        first = chain[0] if chain else 0
        self.add_entries(parent, lfn + [self.make_entry(short, 0x20, first, len(data))])

    def mkdir_path(self, path):
        parts = [part for part in path.strip("/").split("/") if part]
        if not parts or any(part in (".", "..") for part in parts):
            raise ValueError("invalid rootfs path: %r" % path)
        directory = self.root_cluster
        for part in parts:
            directory = self.mkdir(directory, part)
        return directory

    def write_path(self, path, data):
        parts = [part for part in path.strip("/").split("/") if part]
        if not parts or any(part in (".", "..") for part in parts):
            raise ValueError("invalid rootfs path: %r" % path)
        directory = self.root_cluster
        for part in parts[:-1]:
            directory = self.mkdir(directory, part)
        self.write_file(directory, parts[-1], data)


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    fmt = sub.add_parser("format")
    fmt.add_argument("--output", required=True)
    fmt.add_argument("--size-mb", type=int, default=64)
    fmt.add_argument("--if-needed", action="store_true")
    write = sub.add_parser("write")
    write.add_argument("image")
    write.add_argument("path")
    write.add_argument("--from", dest="source", required=True)
    mkdir = sub.add_parser("mkdir")
    mkdir.add_argument("image")
    mkdir.add_argument("path")
    verify = sub.add_parser("verify")
    verify.add_argument("image")
    verify.add_argument("path")
    verify.add_argument("--contains", required=True)
    read = sub.add_parser("read")
    read.add_argument("image")
    read.add_argument("path")
    ls = sub.add_parser("ls")
    ls.add_argument("image")
    ls.add_argument("path", nargs="?", default="/")
    args = parser.parse_args()

    if args.command == "format":
        if args.if_needed:
            try:
                existing = Volume(args.output)
                existing.close()
                print("capax-fat32: keeping existing FAT volume %s" % args.output)
                return 0
            except Exception:
                pass
        format_volume(args.output, args.size_mb)
        print("capax-fat32: formatted %s (%d MiB)" % (args.output, args.size_mb))
        return 0

    if args.command == "write":
        data = Path(args.source).read_bytes()
        writer = Fat32Writer(args.image)
        try:
            writer.write_path(args.path, data)
        finally:
            writer.close()
        print("capax-fat32: wrote %s (%d bytes)" % (args.path, len(data)))
        return 0

    if args.command == "mkdir":
        writer = Fat32Writer(args.image)
        try:
            writer.mkdir_path(args.path)
        finally:
            writer.close()
        print("capax-fat32: mkdir %s" % args.path)
        return 0

    volume = Volume(args.image)
    try:
        if args.command == "read":
            sys.stdout.buffer.write(volume.read_file(args.path))
            return 0
        if args.command == "verify":
            data = volume.read_file(args.path)
            needle = args.contains.encode("utf-8")
            if needle not in data:
                raise SystemExit(
                    "fat32 verify failed: %s does not contain %r (got %r)"
                    % (args.path, args.contains, data)
                )
            print("capax-fat32: %s contains %r" % (args.path, args.contains))
            return 0
        for name, is_dir, size in volume.list_dir(args.path):
            print("%s%s" % (name, "/" if is_dir else ""))
        return 0
    finally:
        volume.close()


if __name__ == "__main__":
    sys.exit(main())
