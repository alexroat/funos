# ADR-0099: smoltcp network stack, DHCP and POSIX TCP/UDP sockets

- Status: Implemented (client sockets; TCP tested end-to-end)
- Date: 2026-12-20
- Related: ADR-0067, ADR-0075, ADR-0098

## Context

M4c.1 proved the virtio-net data path with a hand-built ARP request and ICMP
echo, then idled on a control endpoint. There was no DHCP, IP stack, socket
API or POSIX network surface. The user asked to complete the POSIX and network
layers beyond ext4 so a user-space Unix environment can run on capax.

The network service remains the only process with the net Device capability;
POSIX never receives driver privileges. A POSIX socket layer therefore needs a
request/reply channel and a data page between the POSIX personality server and
the network service.

## Decision

- Replace the manual ARP/ICMP self-test with `smoltcp 0.11.0` in the net
  service:
  - virtio-net setup, MAC negotiation, RX/TX virtqueues and DMA remain in the
    user-space service;
  - a smoltcp `Device` adapter maps one RX/TX descriptor pair and injects the
    12-byte virtio-net header;
  - the stack runs a DHCP client against QEMU user-mode networking and prints
    the assigned address (`capax-net: dhcp 10.0.2.15`);
  - the old `arp ok`/`icmp ok` markers are removed; `m4c-net-smoke` now checks
    the stack and DHCP.
- Add the kernel's only new network-enabling mechanism: a monotonic 100 Hz
  global tick counter exposed by `SYSCALL_CLOCK` (0x2e) as
  `rt::monotonic_ticks()` / `monotonic_millis()`. It is a time source, not
  network policy.
- Net service protocol and capability plumbing:
  - init creates net request/reply endpoints and passes them to the net service
    as caps 1/2; the net Device is cap 0;
  - net caps are forwarded through terminal/desktop and shell to the POSIX
    service as caps 4/5;
  - the POSIX service attaches the shared page to the net service with a
    capability transfer (`MSG_NET_ATTACH`); socket data uses the same 4 KiB
    page as FS data because the POSIX service is single-threaded;
  - `MSG_NET_SOCKET`, `CONNECT`, `SEND`, `RECV`, `CLOSE` and `REPLY` implement
    the native socket RPC. The POSIX service allocates socket fds in the shared
    app-fd table and exposes `MSG_POSIX_SOCKET`, `CONNECT`, `SEND`, `RECV`.
- C libc/header surface:
  - `sys/socket.h`, `netinet/in.h`, `arpa/inet.h`;
  - `socket`, `connect`, `send`, `recv` plus `htons`/`ntohs`/`htonl`/`ntohl`
    and `inet_addr`; existing `close` handles socket fds;
  - `socket(AF_INET, SOCK_STREAM|SOCK_DGRAM, 0)` returns an app fd.
- Test:
  - `posix-net-smoke` runs a C client that opens a TCP socket, connects to
    10.0.2.2:18080 (host/QEMU user-mode gateway), sends `ping`, receives
    `capax-net-ok` from a host Python test server, prints it and closes;
  - QEMU user-mode networking reaches the host server; the test is included in
    `make ci`.
- H618 reduced serial initrd base is 386,944 bytes after the stack change
  (under the 512 KiB region). The full QEMU initrd is 454,224 bytes.

## Limits

- Socket API is client-side only: `socket`, `connect`, `send`, `recv`,
  `close`; no `bind`, `listen`, `accept`, `sendto`, `recvfrom`, `shutdown`,
  `select`/`poll`, non-blocking mode, socket options, IPv6, DNS resolver or
  `AF_UNIX`. TCP is tested end-to-end; the UDP path is implemented but not yet
  covered by a POSIX UDP smoke.
- `send` transfers at most 40 bytes and `recv` returns at most 52 bytes per
  call; callers loop for larger buffers. At most eight sockets are open.
- Socket fds are not inherited by `fork` children (the POSIX fd clone skips
  socket entries) and socket creation is not yet used by the C POSIX shell
  utilities.
- DHCP is the only IPv4 configuration path; there is no static fallback,
  renewal handling beyond smoltcp's internal timers, DNS client, HTTP client,
  or TCP server service. ICMP echo is no longer a standalone self-test.
- x86_64/H618 networking is not validated; net service remains arm64 QEMU virt
  in the current tests. H618 GMAC/Ethernet and physical board validation remain.

## Evidence

- `m4c-net-smoke`: smoltcp stack ready and DHCP lease acquired.
- `posix-net-smoke`: C TCP client ↔ POSIX service ↔ net service ↔ host test
  server, with `capax-nettest: reply capax-net-ok`.
- H618 serial initrd base 386,944 bytes; h618-serial-check passes.
- CI with network/socket tests: 195.47 s, 155 smoke OK, 0 warnings, 105
  host tests.
