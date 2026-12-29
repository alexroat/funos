# ADR-0115: TCP accept peer address and sequential listener replacement test

- Status: Implemented
- Date: 2026-12-29
- Related: ADR-0114

## Context

ADR-0114 added the first TCP server foundation but left two visible gaps:
`accept` did not fill the peer sockaddr, and only one accepted connection was
tested. A usable server needs source addressing and must be able to accept a
second connection after the listener handoff.

## Decision

- Net service `MSG_NET_ACCEPT` now returns the accepted socket id plus the peer
  IPv4 address and port from smoltcp `remote_endpoint()`.
- POSIX service sends the accepted fd with peer address/port metadata
  (`MSG_POSIX_FD` words 2/3); `send_fd`/C open/socket paths still ignore those
  words.
- C `accept(fd, address, length)` fills `sockaddr_in` when provided and large
  enough, sets `sin_family=AF_INET`, peer port and peer address, and updates
  `*length`.
- Smoke test accepts two sequential host connections through QEMU hostfwd:
  first connection checks `peer.sin_family`/non-zero port, echoes `host-ping`;
  the replacement listener accepts the second connection and echoes
  `second-ping`; only then does the guest print `capax-tcpserver: ok`.
- No kernel mechanism or POSIX policy changed.

## Current limits

- `accept` backlog is still ignored; no accept queue depth.
- No `getsockname`/`getpeername`/`shutdown`, non-blocking/select/poll, socket
  options, IPv6, DNS or AF_UNIX.
- Only two sequential host connections are tested; concurrent backlog behavior
  is untested.
- Net service remains single-threaded; accept is polled with C retry.
- The second listener reuses the same port and consumes another net socket
  entry per accepted connection.

## Verification

- `posix-tcp-server-smoke-arm64` output includes `listening`, `peer`, `second`
  and `ok`, with two host TCP exchanges (`host-ping`, `second-ping`).
- Existing TCP client, UDP, signal, thread, shell and all-target tests remain
  green.

## Evidence

- `posix-tcp-server-smoke-arm64` emits `listening`, `peer`, `second`, `ok` and
  completes two host TCP exchanges (`host-ping`, `second-ping`).
- CI: 159 smoke OK, 105 host tests, 0 warnings (3921.54 s under host load);
  full QEMU initrd 611,496 bytes; H618 base 432,176 bytes; native 300,472 bytes.
