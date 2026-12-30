# ADR-0123: general `dup`/`dup2` for application fds

- Status: Implemented (files, pipes, pseudo devices; sockets rejected)
- Date: 2026-12-30
- Related: ADR-0088, ADR-0107, ADR-0112

## Context

`dup2` only mapped stdin/stdout/stderr; there was no `dup` and no way to
duplicate a regular application fd. Pipes and FS descriptors already have
reference counts in the POSIX service, so general duplication can share the
same backend descriptor.

## Decision

- POSIX service:
  - `MSG_POSIX_DUP` finds the lowest free app fd and copies the source
    `AppFd`, incrementing the FS/pipe reference;
  - `MSG_POSIX_DUP2`:
    - new fd <3 keeps the existing stdio mapping behavior;
    - new fd >=3 (3..18) copies the source AppFd into that exact slot, closing
      any old target entry first, and increments references;
    - oldfd == newfd succeeds when the target is used;
  - source resolution accepts app fds and stdio targets that already point at
    an app fd; direct-console stdio targets (no app fd) are rejected.
  - sockets are rejected for now because the net service has no fd reference
    count for shared socket descriptors.
- C `dup` and `dup2` send the requests; `dup2` only updates the local stdio
  cache when the destination is 0..2.
- Validation: `duptest` opens `/dup.out`, duplicates it via `dup` and
  `dup2(fd, 18)`, writes through all three aliases (offset is shared), verifies
  fstat size 6 and unlinks.

## Current limits

- Sockets cannot be duplicated; a future net reference count is required.
- Direct-console stdio (server value 0) cannot be duplicated into an app fd.
- No `dup3`, `O_CLOEXEC`/`FD_CLOEXEC`, `fcntl` or descriptor flags.
- Fd allocation is fixed at 3..18; no dynamic fd table.
- Shared offset applies to FS descriptors and pipes as already implemented by
  their backends.
- No close-on-exec; exec currently keeps the client fd table.

## Verification

- `duptest` passes in `posix-shell-smoke`; `polltest`, `stat`/`fstat`, shell
  redirection and all-target tests remain green.

## Evidence

- `duptest` in `posix-shell-smoke` writes 6 bytes through three aliases and
  checks fstat size.
- CI: 219.76 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  656,552 bytes; H618 base 448,560 bytes; native image 300,472 bytes.
