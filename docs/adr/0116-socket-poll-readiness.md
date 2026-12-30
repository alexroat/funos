# ADR-0116: socket readiness and C `poll`

- Status: Implemented for sockets
- Date: 2026-12-30
- Related: ADR-0099, ADR-0114, ADR-0115

## Context

TCP server code needed readiness checks for incoming connections and socket
I/O. Without `poll`, the only pattern was a blocking/retrying `accept` or
`recv`, which cannot express "wait for this socket among others". The net
service is single-threaded, so readiness checks must not block it.

## Decision

- Net service `MSG_NET_POLL` reports readiness bits without blocking:
  - TCP listener: readable when a connection is established;
  - TCP connected: readable when data is available or the receive half ended,
    writable when the transmit buffer can accept data;
  - UDP: readable when a packet is available, writable when it can send.
- POSIX service `MSG_POSIX_POLL` maps an app fd to its net socket and returns
  readiness bits.
- C `poll(fds, nfds, timeout)`:
  - supports socket fds; non-socket fds are reported as `POLLNVAL` for now;
  - timeout 0 does one non-blocking pass, positive timeout polls with short
    `usleep` backoff, negative timeout waits indefinitely;
  - uses the existing POSIX request/reply path and does not add kernel state.
- The TCP server smoke uses `poll(listener, POLLIN)` before each `accept` and
  also checks that a fresh listener is not readable with timeout 0.
- No kernel mechanism or POSIX policy was added.

## Current limits

- Only socket readiness is implemented; pipes, files, console and pseudo
  devices are not pollable (`POLLNVAL`).
- No `select`, `epoll`, `POLLPRI`, edge-triggered modes, multi-fd atomic wait
  inside the service or event notification.
- Readiness is obtained by one request per fd and C-side retries; net service
  remains single-threaded.
- `POLLERR`/`POLLHUP` are not synthesized beyond mapping EOF to readability.
- POLLOUT uses smoltcp `can_send` (buffer capacity), not a protocol-level
  guarantee.
- Timeout resolution is bounded by `usleep`/kernel tick granularity.

## Verification

- `tcpserver` polls the listener with timeout 0 before printing `listening`,
  then `poll(..., POLLIN)` for each of two sequential host connections.
- `posix-tcp-server-smoke-arm64` confirms `listening`, `peer`, `second`, `ok`;
  all other socket, signal, thread, shell and target tests remain green.

## Evidence

- `posix-tcp-server-smoke-arm64` passes with `poll` timeout 0 before listen
  readiness and blocking `poll` for two host connections.
- CI: 217.53 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  615,592 bytes; H618 base 432,176 bytes; native image 300,472 bytes.
