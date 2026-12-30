# ADR-0129: non-blocking sockets with `fcntl`/`O_NONBLOCK`

- Status: Implemented (libc front-end; server remains blocking)
- Date: 2026-12-30
- Related: ADR-0114, ADR-0115, ADR-0117, ADR-0119

## Context

Sockets supported blocking operations, poll/select and readiness, but programs
using `fcntl(F_SETFL, O_NONBLOCK)` still blocked in accept/recv/send.

## Decision

- C libc keeps a per-process 16-entry non-blocking flag table for app fds.
- `fcntl`:
  - `F_GETFL` returns `O_NONBLOCK` when set;
  - `F_SETFL` updates only O_NONBLOCK;
  - other commands return EINVAL; fds below 3/above 18 return EBADF.
- `accept`: if the fd is non-blocking and the POSIX service reports “no
  connection” (status 2), returns EAGAIN instead of sleeping/retrying.
- `recv`/`recvfrom`: poll for POLLIN with timeout 0 first; only requested
  events or HUP/ERR/NVAL proceed to the net call.
- `send`/`sendto`: poll for POLLOUT with timeout 0 first.
- The POSIX/net services stay unchanged and blocking: readiness is a libc
  front-end check and the server does not hold descriptor flags.
- `nonblocktest` runs in the network-enabled TCP server target:
  - fcntl GET/SET flags survive;
  - accept on an idle listener returns EAGAIN;
  - recv on an idle bound UDP socket returns EAGAIN (and must not wait for the
    net service's 10-second receive timeout).
- The test is in the TCP-server smoke because the plain shell smoke has no
  network capability.

## Current limits

- Non-blocking flag state is local to the C process, not a POSIX service file
  description flag; dup/fork/exec semantics are only those of the address-space
  copy, and it cannot be queried server-side.
- Race window: readiness is checked before the operation; another consumer can
  take data before the blocking net call in theory.
- read/write on sockets and file I/O ignore O_NONBLOCK; only socket send/recv/
  recvfrom/sendto/accept honor it.
- No O_NONBLOCK on stdio fds 0..2, no nonblocking connect, no select-specific
  EINTR semantics.
- No other fcntl commands (F_DUPFD, FD_CLOEXEC, F_GETFD/F_SETFD, locks).
- No SIGPIPE/ECONNRESET classification on a failed send yet.
- Server-side nonblocking net calls would remove the readiness race and are a
  future refinement.

## Verification

- `nonblocktest` passes in `posix-tcp-server-smoke` before tcpserver; both host
  TCP sessions, peer address, poll/select and shutdown tests still pass.
- The plain shell smoke stays green without network.

## Evidence

- `nonblocktest` passes in `posix-tcp-server-smoke` (fcntl flags, accept EAGAIN,
  UDP recv EAGAIN); tcpserver host sessions and shutdown tests remain green.
- CI: 238.72 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  756,856 bytes; H618 base 486,024 bytes; native image 304,568 bytes.
