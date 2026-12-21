# ADR-0113: POSIX `/dev` pseudo-device front-end (`/dev/null`, `/dev/zero`)

- Status: First front-end implemented
- Date: 2026-12-21
- Related: ADR-0075, ADR-0101, ADR-0102, ADR-0104

## Context

The objective allows `/dev` as an optional POSIX front-end over user-space
device handlers discovered through the device manager. The process server
currently owns fd state and can represent files, sockets and pipes, but had no
pseudo-device front-end. A small, privilege-free first step is useful and
verifiable without putting device policy or capabilities in the kernel.

## Decision

- POSIX VFS/process-server fd table gains a `special` kind:
  - `1` = `/dev/null`: reads return EOF, writes are accepted and discarded;
  - `2` = `/dev/zero`: reads return zero bytes, writes are accepted and
    discarded.
- `open()` checks the absolute path against these exact names before any FS
  service request. Special fds allocate an app fd with no backing FS handle;
  read/write are handled in the process server.
- Fork copies special fds (no service reference), `dup2` can compose them,
  and close simply clears the app fd. No kernel capability or device
  capability is granted.
- The POSIX service still never receives device capabilities; these are
  software pseudo-devices, not hardware device access.
- Test `devtest` in `posix-shell-smoke`: `/dev/null` write=3/read=0;
  `/dev/zero` read=4 with four zero bytes.

## Current limits

- Only exact `/dev/null` and `/dev/zero`; no `/dev/console`, `/dev/random`,
  `/dev/full`, block/char devices or directory listing of `/dev`.
- No stat/fstat metadata, permissions, ownership or device numbers.
- Not yet a bridge to the native device manager/device handlers; real
  devices still lack a POSIX `/dev` front-end and capability broker.
- The name check is a POSIX VFS policy; kernel mechanisms and POSIX ownership
  boundaries are unchanged.
- No `/dev/fd`, symlinks or path aliases.

## Verification

- `devtest` passes in `posix-shell-smoke`; all existing filesystem, fd,
  fork, dup2, network, signal, thread and shell tests remain green.

## Evidence

- `devtest` in `posix-shell-smoke` verifies `/dev/null` write=3/read=0 and
  `/dev/zero` read=4 zeros.
- CI: 216.56 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  591,016 bytes; H618 base 423,984 bytes (under 512 KiB); native image
  300,472 bytes.
