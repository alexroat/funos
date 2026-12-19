# ADR-0093: Capax rename, standard filesystems and POSIX-first UI direction

- Status: Rename implemented; FAT32 implemented by ADR-0094; ext4/UI migration pending
- Date: 2026-12-18
- Related: ADR-0075, ADR-0076, ADR-0079, ADR-0080, ADR-0092

## Context

The user renamed the project from funos to **Capax** and set two larger
directions:

- the UI/userland should sit above the POSIX personality (microkernel and
  system services below), with the visible experience closer to a small
  Linux/Unix/BSD system;
- filesystems should use standard formats, not a new proprietary format:
  FAT32 first and ext4 next, reusing existing implementations/specs where
  possible.

The previous CAPAXFS/FUNOFS was a deliberately minimal, project-specific
filesystem. It was useful for bring-up but is not a compatibility target.

## Rename executed

- Project/display name and all source/doc/test references: funos → capax.
- Rust packages/imports (`capax-abi`, `capax-kernel`, `capax-kernel-core`,
  `capax-runtime`), target JSONs, C symbols (`capax_*`), C header
  `user/posix/include/capax.h`, tool `tools/capax-cc`, image names, logs,
  Makefile variables/targets and QMP test expectations were renamed.
- H618 filenames/DTB names/FAT 8.3 names and boot arguments were renamed.
  `CAPAX.BIN`, `CAPAX1G.DTB`, `capax.initrd`; U-Boot legacy script CRCs were
  recomputed and verified.
- Format identifiers keep their fixed widths: initrd `CAPXIRD1` (8 bytes),
  filesystem `CAPAXFS1`/`CAPAXFS2` (8 bytes). The legacy filesystem magic is a
  temporary compatibility detail until standard FS migration.
- The host workspace directory was intentionally not moved during this session
  to keep the active build/CI paths valid; only project-internal references
  were renamed.

## Filesystem direction

- Do **not** extend CAPAXFS/FUNOFS as the target format.
- Move the persistent filesystem behind the existing POSIX VFS/protocol to:
  1. **FAT32** — standard on-disk format, SD/removable/Linux/BSD readable;
  2. **ext4** — root/general Unix filesystem.
- Prefer porting/reusing an existing implementation (for example FatFs/lwext4
  or a compatible Rust implementation) over reinventing format code; keep
  on-disk images standard and host-inspectable.
- CAPAXFS remains only as the current bring-up fallback until the FAT32 VFS
  backend and tests replace it. This ADR records the direction, not a completed
  migration.

## UI/userland direction

- Kernel stays minimal mechanisms; device/display/input/FS/network/audio
  services stay user space.
- POSIX is the userland ABI. The C POSIX shell is reachable from the graphical
  terminal by the POSIX icon/`posix` command; the next architecture step is an
  authoritative POSIX process server plus signals/groups and a POSIX
  display/input/window service so the UI itself can be a POSIX client rather
  than only hosting a POSIX shell.
- The current terminal/desktop are native user-space **system services** (not
  kernel code). Moving the window server/terminal to POSIX requires a stable
  display/input API; this is a target, not an accomplished change.

## Implementation update (2026-12-19)

FAT32 is now implemented by ADR-0094: standard 64 MiB FAT32 images,
`tools/fat32.py`, `fatfs` 0.3.0 no_std, the same FS protocol and the
16-sector write-through disk cache. CAPAXFS was removed from the FS service.
ADR-0096 adds LFN names and POSIX paths up to 255 bytes via chunked IPC; ext4 remains a target. The
UI/userland POSIX migration is still not complete.

## Remaining gaps (honest)

Process server/PID authority, signals/process groups, per-process
stdio/credentials, sockets, POSIX threads/timers, `/dev`, full libc/utilities,
arm64-only fork/CoW/exec, and H618 physical validation remain open. FAT32 and
ext4 are not implemented by this ADR; they are the next filesystem work.
