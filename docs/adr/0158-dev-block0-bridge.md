# ADR-0158: read-only `/dev/block0` POSIX device bridge

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0113, ADR-0132, ADR-0053

## Context

The device manager claims devices and hands them to init; block service is a
native user-space handler discovered that way and already serves the FS
service through request/reply endpoints and a shared page. POSIX `/dev` only
exposed synthetic null/zero/console nodes; there was no POSIX front-end for a
device-manager-classified handler.

## Decision

Add the first POSIX device bridge, deliberately narrow:

- FS service exposes a special `/dev/block0` file descriptor backed by its block
  request/reply capabilities (the block service owns the actual virtio-block
  handler):
  - open only with read-only flags; create/exclusive/truncate/append and
    read-write opens are rejected;
  - `stat`/`fstat` report a block device (`S_IFBLK`, mode 0444, size 0);
  - reads fetch one 512-byte sector from the block service, copy the requested
    slice, and advance the fd offset;
  - `lseek` supports `SEEK_SET`/`SEEK_CUR`; `SEEK_END` has no known size and is
    rejected;
  - writes are rejected.
- POSIX service lists `block0` under `/dev` and synthesizes its block stat;
  open/read/lseek are routed through the existing FS protocol.
- This is **not** a generic device-manager registry: it is a single hardcoded
  bridge for the block handler, with no dynamic enumeration or POSIX device
  capability model.

## Evidence

- `devtest` now stats `/dev/block0`, confirms `S_IFBLK`, opens read-only, reads
  eight bytes, seeks to zero, reads again, and verifies an `O_RDWR` open fails;
  still prints `capax-dev: ok`.
- Shell `ls /dev` output is asserted to contain `null`, `zero`, `console`,
  `block0`.
- FAT32 shell smoke passes; FS-service block reads use the same path regardless
  of FAT32/ext4 mode.

## Limits

- Read-only, no ioctl/size/capacity/partition table, no raw writes.
- Only `/dev/block0`; no dynamic device discovery in POSIX, no `/dev` node
  creation, no devfs metadata, no permissions/ownership.
- `SEEK_END` unsupported for the block node; offsets are 32-bit.
- FS service and POSIX service remain the only front-end path; other native
  device handlers (display/input/net/audio) are not exposed as POSIX nodes.
