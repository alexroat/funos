# ADR-0154: file replacement in `rename`/`mv`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0146

## Context

ADR-0146 implemented `rename` but rejected an existing destination. POSIX
`mv file existing-file` is a common operation and `rename` is expected to
replace a file target. Directory replacement and hard-link semantics were not
implemented.

## Decision

Only **file-to-file** replacement is supported; directory targets and replacing
a directory with a file remain rejected.

- **FAT32**: lookup source and destination types. If either is a directory,
  reject. Try the normal rename first:
  - if it succeeds, return success (this also safely handles a case-insensitive
    or short/long alias that resolves to the same entry, without removing it);
  - if it fails and the destination existed, remove the target file and retry
    the rename.
  The retry is intentionally non-atomic.
- **ext4**: resolve the destination; reject if source or destination is a
  directory. Remove the existing target file with `fuse_unlink` in its parent,
  then run the existing add/remove rename path. This is also non-atomic.
- Both backends leave directory replacement, hard links and symlinks out of
  scope. The POSIX error remains a generic failure/`EEXIST` at the libc layer.
- The same-path case remains a success without changes.

## Evidence

`user/posix/examples/file.c` now creates `/rename-replace-source` (`new`) and
`/rename-replace-target` (`old`), renames source onto target, checks that the
source disappeared and the target now contains `new`, and prints
`capax-rename-replace: ok`. Both `posix-file-smoke` (FAT32) and
`posix-file-ext4-smoke` pass, alongside the existing long-name rename test and
host FAT32 image verification.

## Limits

- No replacement of an existing directory, no directory-over-file replacement,
  no hard links/symlinks.
- Replacement is remove-then-rename, not atomic; a failure between the two
  phases can lose the old target.
- FAT case-only renames may be a no-op; short/long alias handling is protected
  by trying the rename before deleting a destination.
- Generic errno mapping and the lack of open-file path tracking remain.

## Later change

ADR-0159 extends replacement to an empty destination directory via the
same non-atomic remove-then-rename model.
