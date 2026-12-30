# ADR-0121: TCP `shutdown` and half-close

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0099, ADR-0114, ADR-0116

## Context

TCP servers and clients need to close one direction of a connection while
still receiving. Without `shutdown`, closing a socket removed the whole
connection and the test path never exercised a TCP FIN/half-close.

## Decision

- Net service:
  - `MSG_NET_SHUTDOWN` accepts SHUT_RD/WR/RDWR for TCP:
    - SHUT_WR/ RDWR call smoltcp `tcp::Socket::close()` (send FIN, keep socket);
    - SHUT_RD/RDWR mark a per-socket `read_closed` flag;
  - `MSG_NET_RECV` returns 0 bytes for a read-closed socket;
  - `MSG_NET_SEND` fails immediately when smoltcp `may_send()` is false
    instead of spinning until timeout;
  - shutting down a listener/closed socket is rejected.
- POSIX service exposes `MSG_POSIX_SHUTDOWN`; C `shutdown(fd, how)` with
  `SHUT_RD/WR/RDWR`.
- `nettest` sends its TCP request, calls `shutdown(fd, SHUT_WR)`, then reaps
  the reply. The host test server now reads until EOF before replying, so the
  test fails if FIN/half-close is not actually delivered.
- UDP shutdown remains unsupported; no `SO_LINGER`/RST path.

## Current limits

- SHUT_RD is a local EOF marker, not a wire-level discard/RST.
- No socket SIGPIPE on send-after-shutdown/peer reset.
- No non-blocking mode, `setsockopt`, `SO_LINGER`, `SO_REUSEADDR` or
  `getpeername`/`getsockname` after shutdown specifics.
- Half-close after accepted connections is tested; listener shutdown and
  simultaneous shutdown races are not.
- Net service remains single-threaded.
- No TCP server backlog/concurrent accept queue.

## Verification

- `posix-net-smoke-arm64`: host server waits for EOF; guest receives
  `capax-net-ok` after `shutdown(SHUT_WR)`; UDP test still passes.
- All existing TCP server, select/poll, signals, threads, shell and all-target
  tests remain green.

## Evidence

- `posix-net-smoke-arm64`: guest sends, `shutdown(SHUT_WR)`, host waits for
  EOF and replies `capax-net-ok`.
- CI: 217.92 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  631,976 bytes; H618 base 440,368 bytes; native image 300,472 bytes.
