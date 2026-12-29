# ADR-0114: TCP server sockets (`bind`/`listen`/`accept`)

- Status: Foundation implemented (arm64/QEMU hostfwd test)
- Date: 2026-12-29
- Related: ADR-0099, ADR-0109, ADR-0111

## Context

Capax had TCP client and UDP client sockets but no way for a POSIX process to
listen for incoming TCP connections. The net service is a single-threaded
user-space smoltcp service; blocking inside an `accept` request would also block
the client that is trying to connect. The kernel must remain free of socket
policy.

## Decision

- Net service (`user/net-service`):
  - new `MSG_NET_LISTEN` and `MSG_NET_ACCEPT`; TCP `bind` records a local port
    and rejects conflicts with another listener;
  - `listen` calls smoltcp `tcp::Socket::listen` on the bound port;
  - `accept` polls once and returns status 2 (`WouldBlock`) when no connection
    is established, keeping the single-threaded service responsive;
  - on acceptance, the established smoltcp handle becomes the accepted
    connection and a fresh TCP socket is created as the replacement listener
    on the same port.
- POSIX service:
  - `MSG_POSIX_LISTEN` mirrors listen through the net service;
  - `MSG_POSIX_ACCEPT` retries/returns WouldBlock to C; successful acceptance
    allocates a normal socket app fd.
- C library:
  - `listen(fd, backlog)` and `accept(fd, address, length)`;
  - C `accept` retries after a short `usleep` when the service reports
    WouldBlock, so the single-threaded net/POSIX services remain free to serve
    the connecting client;
  - `accept` currently ignores the peer `sockaddr` output and backlog.
- QEMU test support:
  - `tools/qemu.py` accepts `--hostfwd` and a script `tcp` action that opens a
    real host TCP connection to a QEMU hostfwd listener and exchanges bytes;
  - `posix-tcp-server-smoke` runs a C shell `tcpserver` builtin in the guest
    against a host client through hostfwd.
- No kernel syscall, capability type or POSIX policy was added.

## Current limits

- Backlog is ignored; no listen queue depth enforcement.
- Peer `sockaddr` is filled (`ADR-0115`); there is no `getsockname`/`getpeername`.
- Listener replacement consumes a net socket entry per accepted connection;
  the accepted connection and replacement listener coexist.
- The net service remains single-threaded; accept is non-blocking at the
  service level and polled by C with `usleep`.
- No non-blocking sockets, `select`/`poll`, shutdown/half-close, socket
  options, TCP_NODELAY, SO_REUSEADDR, IPv6, DNS or AF_UNIX.
- The smoke test now accepts two sequential host connections and checks peer
  IPv4/port (`ADR-0115`); concurrent backlog behavior remains untested.
- Hostfwd is test infrastructure, not part of the OS.
- H618 physical validation remains deferred.

## Verification

- New target `posix-tcp-server-smoke-arm64` boots the POSIX shell with
  virtio-net and hostfwd `tcp:127.0.0.1:18081-:19002`; the guest
  `tcpserver` prints `listening`, the host client sends `host-ping`, the
  guest echoes it and prints `capax-tcpserver: ok`.
- Existing TCP client and UDP tests, all targets and CI remain green.

## Evidence

- `posix-tcp-server-smoke-arm64`: host TCP client connects through QEMU
  hostfwd to guest port 19002, sends `host-ping`, receives the echo and the
  guest prints `capax-tcpserver: ok`.
- CI: 218.35 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  611,496 bytes; H618 base 432,176 bytes (under 512 KiB); native image
  300,472 bytes.
