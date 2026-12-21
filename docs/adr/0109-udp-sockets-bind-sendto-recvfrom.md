# ADR-0109: UDP sockets with bind/sendto/recvfrom

- Status: Implemented (IPv4 UDP client with explicit source)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0080, ADR-0099, ADR-0101

## Context

The POSIX socket layer exposed stream TCP clients and basic connected UDP
send/recv, but no `bind`, `sendto` or `recvfrom`. A UDP client needs an
explicit source port and source address on receive; otherwise it cannot be
used for request/response protocols without `connect`.

## Decision

- Network service:
  - `MSG_NET_BIND` binds a UDP socket to a requested local port (or its
    preallocated port when the request is zero) and reports conflicts.
  - `MSG_NET_SENDTO` sends a datagram from the shared page to an explicit
    IPv4 endpoint, binding the socket on demand if needed.
  - `MSG_NET_RECV` already returns the datagram endpoint for UDP; the POSIX
    service now preserves it in `recvfrom` replies.
  - UDP `connect` keeps its existing behaviour and does not rebind an already
    open socket.
- POSIX service:
  - new `MSG_POSIX_BIND`, `MSG_POSIX_SENDTO`, `MSG_POSIX_RECVFROM` and
    `MSG_POSIX_DATA_FROM` forwarding;
  - `recvfrom` returns the source IPv4 address/port in the reply (data is
    capped at 44 bytes so the two source words fit beside the inline data).
- C libc:
  - `bind`, `sendto`, `recvfrom` prototypes/implementations for
    `AF_INET`/`SOCK_DGRAM`; `sendto` data is capped at 32 bytes by the current
    64-byte message layout;
  - source address is converted back to `sockaddr_in`.
- Test: `nettest` first runs the existing TCP request/response then a UDP
  `bind(19001)`, `sendto(10.0.2.2:19000)`, `recvfrom` against a host UDP echo
  server; the harness checks the reply and the returned source port.
- No kernel mechanism is added: UDP stays in the user-space smoltcp service.

## Current limits

- IPv4 UDP client only; no TCP `bind`/`listen`/`accept` queued sockets.
- Inline limits: `sendto` 32 bytes, `recvfrom` 44 bytes, `recv` 52 bytes.
- No socket options, non-blocking mode, `select`/`poll`, `MSG_PEEK`, broadcast,
  multicast, IPv6, DNS or Unix-domain sockets.
- No datagram truncation/error reporting beyond the current receive cap; no
  UDP receive timeout control beyond the service's internal poll timeout.
- No UDP server socket acceptance semantics (binding a port is supported, but
  there is no separate accept/listen API for datagrams).
- The network service remains single-threaded and polls smoltcp.

## Verification

- `posix-net-smoke` runs `nettest`; expected lines include
  `capax-nettest: reply capax-net-ok` and
  `capax-udptest: reply capax-udp`.
- Existing DHCP/TCP and all-target/CI smokes remain green.

## Evidence

- `nettest` in `posix-net-smoke`: TCP request/response followed by UDP
  `bind(19001)`, `sendto(10.0.2.2:19000)`, `recvfrom`; harness checks
  `capax-udptest: reply capax-udp` and the returned source port.
- CI: 206.21 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  574,608 bytes; H618 base 419,864 bytes (under 512 KiB); native image
  300,472 bytes.
