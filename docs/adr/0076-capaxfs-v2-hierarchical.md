# ADR-0076: CAPAXFS v2 hierarchical filesystem and path-aware shell

- Status: Superseded by ADR-0094 (FAT32); kept as history. Implemented milestone (2026-12-18); POSIX API still not implemented
- Date: 2026-12-18
- Related: ADR-0066, ADR-0075

## Context

CAPAXFS v1 was a flat 16-file store with 512-byte files and a message protocol
that carried a single short name. It was enough for the shell demo but cannot
support directories, paths, cwd or POSIX file descriptors. The POSIX objective
makes the filesystem/VFS layer the first dependency.

## Decision

Replace the on-disk format with **CAPAXFS v2**:

- sector 0: superblock (`CAPAXFS2`, version 2, layout fields);
- sectors 1..8: 64 x 64-byte inodes;
- sector 9: data-block bitmap;
- sectors 10..2047: data blocks (512 bytes each);
- inode: mode, size, parent, 8 direct data-block pointers; file/directory modes
  use POSIX-style bits;
- directory entries: 32 bytes (name[16], inode u16, type u8, name length u8).

The service supports path resolution (absolute/relative, `.` and `..`), a
global cwd, create/truncate/read/write files, mkdir, remove (file or empty
directory), listing and getcwd. Data and path bytes cross the shared page:
data at offset 0, paths at offset 2048. The old flat tags are retired; the
shell now speaks the path protocol with `ls [path]`, `cat <path>`,
`save <path> <text>`, `rm <path>`, `mkdir <path>`, `cd <path>` and `pwd`.
The format is persistent and is initialised on a blank block image.

## Evidence

- The extended `m4b-fs-smoke` creates `docs`, writes `docs/note`, reads it from
  the root via a relative path after `cd`, and verifies `docs/note` survives a
  QEMU reboot with a fresh process. The host check validates the v2 magic and
  the persisted content; the previous flat-file save/cat/ls tests still pass.
- Full `make ci`: exit 0 in 63.7 s incremental, 0 warnings, 105 host tests,
  144 smoke OK results. The terminal line buffer was raised to 256 bytes so the
  longer shell help string is emitted intact.

## Limits and next

- No POSIX API yet: no `open/read/write/close` file descriptors, no `stat`
  metadata, permissions, hard links, symlinks, rename, or per-process cwd.
  The filesystem service owns a single global cwd; a POSIX personality server
  will own per-process cwd/fds later.
- Maximum 4 KiB per file (8 direct blocks), 16-byte names, 16-byte path
  components, 128 directory entries in practice; no indirect blocks, fsck,
  journal or concurrent writers.
- The old flat CAPAXFS protocol has been retired; existing tests were updated.
- Next: POSIX VFS/fd protocol and server, then the C toolchain/libc and
  `capax-cc` so POSIX applications can be rebuilt and run.
