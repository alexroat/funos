# ADR-0117: `select` over socket `poll` and socket names

- Status: Implemented for sockets
- Date: 2026-12-30
- Related: ADR-0099, ADR-0116

## Context

After adding socket readiness, the next missing standard APIs were
`getpeername`/`getsockname` and `select`. Applications commonly use `select`
over read/write fd sets, and accept already exposed peer metadata internally
after ADR-0115.

## Decision

- Net service `MSG_NET_NAME` answers local/peer endpoints:
  - TCP connected: local/remote endpoint from smoltcp;
  - TCP listener: local interface IPv4 + bound port for local, peer unavailable;
  - UDP: bound local endpoint and stored peer.
- POSIX service maps fd -> net socket and returns address/port in
  `MSG_POSIX_DONE`; C `getpeername`/`getsockname` fill `sockaddr_in`.
- C `select(nfds, readfds, writefds, exceptfds, timeout)` is implemented on top
  of C `poll`:
  - `FD_SETSIZE = 64`; fd sets use one 64-bit mask on arm64;
  - timeout conversion to poll milliseconds; NULL waits indefinitely;
  - POLLIN/POLLHUP/POLLERR map to read readiness, POLLOUT to write,
    POLLERR/POLLHUP to except;
  - non-socket fds report `POLLNVAL` and cause select to return -1.
- Tests:
  - idle listener has both `poll(timeout=0)` and `select(timeout=0)` return 0;
  - first host connection waits with `select`, second with `poll`;
  - accepted connection passes `getsockname` (port 19002) and `getpeername`
    (peer family, non-zero port) checks before echoing.
- No kernel mechanism or POSIX policy changed.

## Current limits

- Socket fds only; files, pipes, console and pseudo devices are not selectable
  and return -1 (POLLNVAL) rather than being silently ignored.
- No `pselect`, `poll` on non-socket fds, `epoll`, `POLLPRI`, edge modes.
- `FD_SETSIZE` is 64 (larger than max app fds today).
- `timeval` is not updated to reflect remaining time.
- Read/write readiness is the same service-reported bits as ADR-0116.
- No `shutdown`, `setsockopt`, peer-credential or security checks.

## Verification

- `posix-tcp-server-smoke-arm64` performs two host connections with one select
  and one poll wait and validates getsockname/getpeername before both echoes.
- All existing socket, signal, thread, shell and target tests remain green.

## Evidence

- `posix-tcp-server-smoke-arm64`: first host connection waited via select,
  second via poll; getsockname/getpeername checks pass; two echoes complete.
- CI: 254.87 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  619,688 bytes; H618 base 436,272 bytes; native image 300,472 bytes.
