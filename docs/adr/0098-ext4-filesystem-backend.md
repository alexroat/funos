# ADR-0098: Standard ext4 filesystem backend

- Status: Implemented (basic read/write; no journal)
- Date: 2026-12-20
- Related: ADR-0094, ADR-0096, ADR-0097

## Context

ADR-0094/0096 delivered standard FAT32 with LFN and long POSIX paths. The
remaining filesystem gap was ext4. The user asked for standard ext4 as well as
FAT32, and authorized a Rust update when needed. ADR-0097 moved the toolchain
to Rust 1.80.0 so `ext4_rs 1.3.3` could be integrated.

## Decision

- Vendor `ext4_rs 1.3.3` (MIT) and a separate `bitflags 2.13.2` for it; the
  FAT32 backend keeps its `bitflags 1.3.2`. Local changes:
  - path dependencies for `bitflags`/`log`;
  - re-export `FileAttr`, `Ext4DirEntry` and `Ext4InodeRef`;
  - fix the allocator to start at block group 0 (a 64 MiB/4 KiB image has one
    group, so starting at group 1 returned ENOSPC);
  - accept full mode bits in `fuse_mkdir`.
- The FS service detects ext4 by the `0xEF53` superblock magic at offset
  `0x438`; otherwise it mounts FAT32. The existing path/fd/shared-page protocol
  is unchanged.
- Implement `BlockDevice` over the existing block service with a 4 KiB
  read/write byte path and a 64-sector write-through cache. Test images use a
  4 KiB block size; other block sizes are not supported by this adapter.
- Widen resources required by the crate: `USER_STACK_PAGES_64` is 32 pages
  (128 KiB) because `ext4_rs` allocates ~32 KiB of block-group cache on the
  stack; the FS service heap is 256 KiB.
- Branch every FS operation (`mount`, stat/open/list/read/write/save/mkdir/
  chdir/remove/fd read/fd write) to the ext4 implementation when active. FAT32
  code and its on-disk tooling are unchanged.
- Test images are created on the host with:
  `mke2fs -q -t ext4 -b 4096 -O ^has_journal,^metadata_csum -F -L CAPAX <img> 64M`.
  `ext4_rs` does not implement journal replay or full metadata checksum
  maintenance, so journaled/checksummed images are not validated for writes.
- Tests and CI:
  - `m4b-fs-ext4-smoke`: native shell save/list/cat, long name, screenshot and
    reboot persistence;
  - `posix-file-ext4-smoke`: C `open`/`write`/`read` with a 63-byte name;
  - `posix-dir-ext4-smoke`: C/readdir long names, 58-byte directory CWD,
    mkdir/rmdir;
  - FAT32 smoke tests remain in the same CI run.
- H618 reduced serial initrd base: 341,864 bytes; full QEMU initrd: 392,384
  bytes. Both remain below the 512 KiB serial-initrd region.

## Limits

- No journal replay; test images disable the journal. Metadata checksums are
  not validated as a crash-consistency mechanism.
- No mkfs-on-mount: images are prepared by the host (`mke2fs`).
- The block adapter is 4 KiB-only; 1 KiB/2 KiB ext4 volumes are not supported.
- No POSIX ACLs/xattrs/symlinks at the FS protocol level; file/directory
  read/write and namespace operations are the defined surface.
- ext4 host-side verification uses QEMU reboot/readback, not `debugfs` (the
  development host currently ships only `mke2fs`).
- H618 physical validation remains deferred.

## Evidence

- Host `ext4_rs` regression on a 64 MiB image: create, write, read, mkdir,
  nested mkdir, unlink and rmdir all succeed after the group-0 allocator fix.
- QEMU ext4 POSIX file/dir tests and native shell reboot tests pass.
- Clean CI with ext4 tests: 385.78 s, 154 smoke OK, 0 warnings, 105 host tests.
