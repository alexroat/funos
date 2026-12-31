# ADR-0159: directory replacement in `rename`/`mv`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0146, ADR-0154

## Context

ADR-0154 allowed a file to replace a file but rejected all directory targets.
POSIX `rename` may replace an empty directory with another directory; directory
and file types must still match.

## Decision

- Both backends now require source and destination types to match when the
  destination exists:
  - file over file (ADR-0154) or directory over directory;
  - file over directory and directory over file are rejected.
- FAT32:
  - the existing first-rename/remove/retry path now also handles directories;
  - `fatfs::Dir::remove` rejects non-empty directories, so a non-empty target
    fails and is not replaced;
  - removing the empty target frees its cluster chain and directory entries.
- ext4:
  - destination emptiness is checked with `fuse_readdir` (only `.` and `..`
    allowed);
  - a directory target is removed with `fuse_rmdir`, a file target with
    `fuse_unlink`;
  - `fuse_rmdir` does not maintain the parent link count, so the parent's
    link count is decremented after removing the empty directory;
  - the existing move logic then updates `..`, parent links and entries for
    the source directory as before.
- Replacement remains non-atomic remove-then-rename; the destination must be
  empty for a directory replacement.

## Evidence

`dir.c` now creates a non-empty source directory and an empty destination
directory, renames source over target, verifies the source disappeared and the
child exists under the replacement, then checks that a non-empty destination
is rejected. Both `posix-dir-smoke` (FAT32) and `posix-dir-ext4-smoke` pass
with `capax-dir: ok`.

## Limits

- Destination must be empty; non-empty directory replacement is rejected.
- No hard links/symlinks, no cross-filesystem rename, no atomic replacement.
- ext4 link-count maintenance remains partial outside this path (notably
  standalone `rmdir`), and open file descriptors stay path-based.
- FAT case-only directory renames may be a no-op; generic errno mapping
  remains.
