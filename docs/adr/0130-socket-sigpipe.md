# ADR-0130: socket SIGPIPE/EPIPE and MSG_NOSIGNAL

- Status: Implemented (libc send failure semantics)
- Date: 2026-12-30
- Related: ADR-0111, ADR-0114, ADR-0129

## Context

A failed TCP send after the peer/write half is gone must behave like POSIX:
return EPIPE and raise SIGPIPE unless MSG_NOSIGNAL. Pipes already had SIGPIPE,
sockets did not.

## Decision

- `MSG_NOSIGNAL` is defined in `<sys/socket.h>`.
- On a failed `send`, the libc wrapper sets `errno = EPIPE` and calls
  `raise(SIGPIPE)` unless MSG_NOSIGNAL was set. A provided handler observes the
  signal; default/ignored dispositions follow the existing POSIX signal
  machinery.
- `sendto` (UDP) does not raise SIGPIPE; only connection-oriented `send`.
- `nettest` (posix-net-smoke):
  - connects to the host TCP server, sends "ping", calls shutdown(SHUT_WR);
  - a further send must return -1/EPIPE and set the SIGPIPE handler flag;
  - a send with MSG_NOSIGNAL must return -1/EPIPE without invoking the handler;
  - the original host reply "capax-net-ok" must still be received;
  - UDP echo remains unchanged.
- No server/POSIX-service ABI change; signal delivery uses the existing
  process-server signal path.

## Current limits

- Any `MSG_POSIX_SEND` failure is treated as EPIPE/SIGPIPE; invalid fd or
  malformed requests would also raise it. Distinct server error codes are a
  future refinement.
- No ECONNRESET/ENOTCONN/EPIPE classification, no `MSG_MORE`, no `SO_NOSIGPIPE`.
- SIGPIPE is only for `send`; `write` on a closed socket and `sendto` remain
  unchanged.
- Readiness race from the non-blocking front-end still applies; `send` with a
  peer that vanished between poll and call raises SIGPIPE as usual.
- Signal disposition/mask semantics are the minimal ones from ADR-0106; no
  SA_RESTART, siginfo, thread-directed SIGPIPE or per-thread signal masks.
- No socket shutdown associated with SIGPIPE; caller still closes the fd.

## Verification

- `posix-net-smoke`: `capax-nettest: sigpipe`, `capax-nettest: nosignal`,
  `capax-nettest: reply capax-net-ok`, `capax-udptest: reply capax-udp`.
- Existing pipe SIGPIPE/exec-reset tests and all-target CI remain green.

## Evidence

- `posix-net-smoke` prints `capax-nettest: sigpipe`, `capax-nettest: nosignal`,
  `capax-nettest: reply capax-net-ok`, `capax-udptest: reply capax-udp`.
- CI: 239.07 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  756,856 bytes; H618 base 486,024 bytes; native image 304,568 bytes.
