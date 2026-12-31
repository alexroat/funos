# ADR-0146: POSIX rename / mv over FAT32 and ext4

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0094, ADR-0096, ADR-0098, ADR-0132

## Context

The conformance matrix listed `rename/link/symlink` as not implemented. The
VFS protocol had one path slot per FS request, so commands such as `mv` could
not move files or directories. FAT32 already exposes rename in the vendored
`fatfs` crate; ext4 has directory-entry primitives but no high-level rename.

## Decision

### Protocol

- Added `MSG_FS_RENAME` (45) and `MSG_POSIX_RENAME` (125) /
  `MSG_POSIX_RENAME_PART` (126).
- The FS shared page now has two path slots: `FS_PATH_OFFSET` (2048) and
  `FS_PATH2_OFFSET` (2304). Each is up to 255 bytes.
- The POSIX service owns two rename path buffers per client. The C library
  stages each path with `MSG_POSIX_RENAME_PART` in chunks of at most 32 bytes
  (words 12/13 are reserved for client IDs), then sends `MSG_POSIX_RENAME`.
- Relative old/new paths are resolved against the client's cwd before reaching
  the FS service. The FS service normalizes them again.

### Backends

- **FAT32:** uses `fatfs::Dir::rename`; files and directories, same-parent and
  cross-parent moves, long names.
- **ext4:** implements rename with the existing low-level
  `Ext4::dir_add_entry`/`dir_remove_entry` primitives. Same-parent files and
  directories and cross-parent files work without link-count changes.
  Cross-parent directory moves update the moved directory's `..` entry and the
  old/new parent link counts. Moving a directory inside its own subtree is
  rejected.
- Both reject a destination that already exists, matching the documented
  partial scope below.
- On success, the POSIX service updates a client's cwd if it is the renamed
  directory or a descendant (prefix rewrite), so `getcwd` follows the rename.

### Userland

- C `rename()` is declared in `<stdio.h>` and implemented over the new
  protocol.
- The multicall utility gained `mv` (files and directories).
- The C shell help lists `mv`.

### Bug fixes found while testing

- `MAX_INLINE_PATH` was 48, but inline path messages have only 40 data bytes
  before `fill_client_ids` overwrites words 12/13. Paths of 41-48 bytes were
  silently corrupted. The inline limit is now 40.
- `<stdio.h>` now defines `ssize_t` itself (needed by its existing `getline`
  declaration) so it is self-contained.

## Evidence

- `make posix-file-smoke-arm64`: 64-byte file renamed to a 48-byte name on
  FAT32, old name gone, content intact, prints `capax-rename: ok`; the host
  verifies the image under the new name.
- `make posix-file-ext4-smoke-arm64`: same test on ext4.
- `make posix-dir-smoke-arm64` and `make posix-dir-ext4-smoke-arm64`: directory
  rename, cross-parent directory move, and renamed-cwd `getcwd` check.
- `make posix-shell-smoke-arm64`: `mv` of a file and of a directory through the
  C shell and `u`.

CI remains the full TCG correctness gate; see `docs/status.md` for the current
run summary and image sizes.

## Limits

- No replacement of an existing destination (POSIX rename overwrite semantics).
- No hard links or symbolic links (`link`/`symlink`), and no cross-filesystem
  rename (there is one mounted filesystem).
- FAT32 case-only renames are rejected because destination lookup is
  case-insensitive.
- `rename` currently maps backend failure to `EEXIST`; more precise errno
  mapping is future work.
- Open descriptors store paths; an open file renamed while open is not
  guaranteed to remain usable through the old descriptor. Rename also does not
  update the FS service's own cwd, which is irrelevant for the absolute paths
  sent by the POSIX service.
- No crash-consistency/atomic replacement semantics and no ext4 journal.

## Later change

ADR-0154 adds non-atomic file-to-file destination replacement on FAT32 and
ext4; directory replacement, hard links and symlinks remain unsupported.
