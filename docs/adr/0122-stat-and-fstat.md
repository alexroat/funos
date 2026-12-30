# ADR-0122: C `stat`/`lstat`/`fstat` and FS stat-by-fd

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0077, ADR-0079, ADR-0080, ADR-0094, ADR-0098

## Context

The FS service already had internal path stat (`MSG_FS_STAT_PATH`), but C had
no `struct stat`, `stat`, `lstat` or `fstat`. Base utilities and POSIX programs
need file type/size metadata without reopening by path.

## Decision

- FS service adds `MSG_FS_STAT_FD`; open FDs already store their root-relative
  path, so stat-by-fd reuses the existing path stat logic and works on FAT32
  and ext4.
- POSIX service:
  - `MSG_POSIX_STAT` resolves a client path through the existing path protocol
    and calls `fs_stats`;
  - `MSG_POSIX_FSTAT` dispatches by fd kind:
    - regular file -> FS stat-by-fd;
    - `/dev/null` and `/dev/zero` -> character-device mode;
    - pipes -> FIFO mode;
    - sockets -> socket mode;
  - result returns status, mode and size.
- C `struct stat` (mode, size, basic identity/block fields), `stat`, `lstat`
  and `fstat`; path stat uses the existing chunked path staging for long paths.
- `polltest` creates a regular file, writes two bytes, verifies both `fstat`
  and path `stat` report regular-file type and size 2, then removes it.
- No kernel mechanism or POSIX ownership boundary changed.

## Current limits

- No symlink semantics; `lstat` is currently an alias of `stat`.
- No timestamps, permissions/ownership enforcement, blocks accounting, device
  numbers or rdev; only type/size plus minimal fields.
- `struct stat` is a compact private ABI, not the full Linux/BSD/Musl layout.
- fstat of pipes/sockets/pseudo devices returns synthesized modes, not a full
  FS stat.
- No open-file descriptor duplication/offset sharing APIs (`dup`/`lseek`) yet.
- No directory seek/tell; no errno values (failures return -1).
- Long path stat is chunked; no `fstatat`/`newfstatat`/fd-relative paths.

## Verification

- `polltest` in `posix-shell-smoke` checks fstat/stat of a written regular file
  on the FAT32 test volume; ext4 file/dir smokes remain green.
- CI: all four targets, H618 build/serial checks, 159 smoke and 105 host tests.

## Evidence

- `polltest` checks fstat and path stat on a written two-byte file.
- CI: 261.07 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  644,264 bytes; H618 base 440,368 bytes; native image 300,472 bytes.
