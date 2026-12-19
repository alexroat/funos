# ADR-0094: Standard FAT32 filesystem backend

- Status: Implemented; LFN extended by ADR-0096
- Date: 2026-12-19
- Related: ADR-0093, ADR-0076, ADR-0066, ADR-0011, ADR-0018

## Context

ADR-0093 retired CAPAXFS/FUNOFS as a future target and set FAT32 as the first
standard filesystem. The service must keep the existing Capax FS protocol used
by the native shell, POSIX VFS and C library, while replacing the proprietary
on-disk format. The toolchain was Rust 1.62.0 when this ADR was written; ADR-0097 now pins
Rust 1.80.0. The target set remains
x86_32, x86_64, arm32 and arm64; the arm64 QEMU target is the current board
validation target.

## Decision

- The filesystem service (`user/fs-service`) is backed by a vendored
  `fatfs` 0.3.0 crate in `no_std` mode (initially no-alloc; ADR-0096 adds the
  alloc/LFN path with a heap). The service still speaks the same
  path/fd/shared-page protocol; no POSIX or shell caller changed.
- The disk is a seekable byte device implemented over the existing block
  service. A 16-sector write-through cache reduces repeated block IPC; writes
  still reach the block device immediately.
- `tools/fat32.py` creates standard FAT32 images: BPB, two FATs, FSInfo,
  backup boot sector, root cluster and volume label. Host verification reads
  files through the FAT chain. Tests use 64 MiB images so a 512-byte cluster
  still produces a real FAT32 volume (>65525 clusters).
- Path resolution and existence checks scan the parent directory instead of
  probing a file with `open_dir` (and vice versa). This also avoids the no-alloc
  fatfs cross-type probe path.
- The 64-bit user ELF stack was raised to 8 pages (32 KiB) for this milestone,
  later 32 pages (ADR-0098); the
  guard page at `USER_STACK_TOP_64` is unchanged. The larger service stack is
  needed by fatfs and avoids stack-overflow faults on the FS task. Both arm64
  and x86_64 ELF loaders use the new constant.
- CAPAXFS code and `CAPAXFS2` host magic checks are removed from the service
  and its tests. Existing CAPAXFS images are not readable; test/demo targets
  create or replace them with FAT32 volumes.

## Compatibility patches

The upstream crate assumes a newer compiler and LFN/alloc support:

- `core_io` 0.1.20210325 used compiler-commit-gated source snapshots; the build
  falls back to the bundled snapshot when Rust 1.62 is not listed, and removed
  compiler features were stripped. `RUSTC_BOOTSTRAP=1` (already required by the
  user services) enables `specialization`.
- `fatfs` 0.3.0 no longer enables the obsolete `alloc` feature and does not pull
  `std` features from `byteorder`/`log`. In no-alloc mode upstream generated
  malformed `.` and `..` directory entries; the vendored copy writes the
  canonical FAT short names. Alloc-only imports remain gated.
- All third-party warnings are suppressed in the vendored copies; the local FS
  service builds with zero warnings.

See `vendor/README.md` for versions/licenses and all local patches.

## Limitations (honest)

- ADR-0096 adds FAT32 LFN support through an `alloc` sysroot, a 64 KiB heap (later 256 KiB, ADR-0098) and
  chunked IPC. Names, POSIX paths and CWD up to 255 bytes are addressable. The
  original 8.3-only limitation is resolved.
- The OS does not run `mkfs` at mount. A disk must be prepared by
  `tools/fat32.py` (or another FAT32 formatter) before boot.
- ext4 is not implemented. It is the next filesystem decision.
- H618 still has no persistent block driver; its boot partition remains the
  standard FAT16 SD layout. Physical validation is still deferred.

## Evidence

- FAT32 graphical shell test: mount, save, cat, mkdir, cd, pwd, ls, reboot with
  the same disk, host FAT32 verification of `hello` and `docs/note`.
- POSIX file/directory/shell tests and desktop tests use 64 MiB FAT32 images.
- The generated image passes macOS `fsck_msdos -n` (0 files, 64495 KiB free).
- No CAPAXFS magic or formatter remains in the service/Makefile host checks.
- Full CI after the FAT32 backend: 115.65 s, 150 smoke OK, 0 warnings, 105 host
  tests (including H618 check with the 512 KiB serial initrd, ADR-0095).
