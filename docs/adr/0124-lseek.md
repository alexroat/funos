# ADR-0124: `lseek` on files

- Status: Implemented (regular files; 32-bit offsets)
- Date: 2026-12-30
- Related: ADR-0077, ADR-0079, ADR-0112, ADR-0122, ADR-0123

## Context

FS descriptors already tracked an offset internally, but POSIX had no
`lseek`. Base utilities and file readers need SEEK_SET/SEEK_CUR/SEEK_END and
seekable files with shared offsets across `dup`.

## Decision

- FS service `MSG_FS_SEEK`:
  - validates the open fd and its stored path;
  - derives file size from FAT32 lookup or ext4 attributes (directories are
    rejected);
  - computes SEEK_SET (0), SEEK_CUR (current offset), SEEK_END (size);
  - rejects negative or >u32 offsets and updates the descriptor offset used by
    read/write (shared through dup refcounts);
  - replies with the new offset.
- POSIX service maps app fd to FS fd and exposes `MSG_POSIX_LSEEK`; pipes and
  sockets fail, `/dev/null`/`/dev/zero` return 0, regular files use FS seek.
- C `lseek` and SEEK_SET/CUR/END in `<unistd.h>`.
- `seektest` writes `abcdef`, seeks to 2 and reads `cdef`, seeks -2 from end
  and reads `ef`, then checks SEEK_CUR at 6 and unlinks the file.
- No kernel mechanism or fd ownership change.

## Current limits

- 32-bit offsets only; no `off_t` 64-bit or sparse/large files.
- `lseek` on character devices returns 0; pipes/sockets fail (no ESPIPE errno).
- No `O_APPEND`, `ftruncate`/`truncate`, `pread`/`pwrite`, `mmap` or directory
  seek/tell.
- FS fd offset is per service fd and shared by dup/fork as expected; no
  independent per-descriptor offsets.
- No errno value on failure.

## Verification

- `seektest` passes in `posix-shell-smoke`; `duptest`, `polltest`,
  `stat`/`fstat`, shell redirection and all-target tests remain green.

## Evidence

- `seektest` in `posix-shell-smoke` verifies SEEK_SET/SEEK_CUR/SEEK_END.
- CI: 231.22 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  664,744 bytes; H618 base 456,752 bytes; native image 304,568 bytes.
