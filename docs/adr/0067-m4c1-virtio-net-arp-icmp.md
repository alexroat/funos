# ADR-0067: M4c.1 virtio-net service with ARP and ICMP

- Status: Accepted milestone (2026-12-18); M4c in progress
- Date: 2026-12-18
- Scope: first network data-path slice on QEMU arm64 virt
- Related: ADR-0063, ADR-0065, ADR-0066

## Context

The target board has wired Ethernet, and M4c requires a user-space network
stack. Before writing DHCP/TCP/HTTP, the virtio-net device path and Ethernet
data path must be proven on the QEMU arm64 `virt` pre-hardware platform. QEMU
9.2.1 has no H618 model, so this is the same common-stack approach used for
storage.

## Decision

1. The arm64 init device probe recognizes VirtIO device id 1 (net) alongside
   GPU 16, input 18 and block 2, retains its Device capability and spawns a
   separate `net` service. The service owns the device; the kernel has no
   network stack.
2. `user/net-service` maps the Device, selects MMIO or PCI transport, reads the
   MAC from virtio-net config, and uses a single 8-page DMA buffer for both
   virtqueues:
   - queue 0 (RX): descriptor/avail/used at 0x0000/0x1000/0x2000, 2048-byte
     receive buffer at 0x3000;
   - queue 1 (TX): descriptor/avail/used at 0x4000/0x5000/0x6000, transmit
     buffer at 0x7000.
   The service uses the existing device IRQ path and separate RX/TX
   `VirtQueue`s. The virtio-net feature word requests `VIRTIO_NET_F_MAC`; the
   transport gained `mmio_features`/`pci_features` and initialize-with-features
   helpers. A zero MAC falls back to `52:54:00:12:34:56`.
3. The first data-path proof uses QEMU user-mode networking (`10.0.2.0/24`,
   guest `10.0.2.15`, gateway `10.0.2.2`):
   - send an ARP request for the gateway and parse the reply MAC;
   - send an IPv4 ICMP echo request to the gateway with checksums and parse the
     echo reply.
   Markers are `funos-net: mac ...`, `arp ok`, `gateway mac ...`, `icmp ok` and
   `io ok`.
4. QEMU runner gains `--net` (arm64 `virtio-net-device`, x86_64
   `virtio-net-pci` behind `-netdev user,id=funosnet`). The
   `m4c-net-smoke` target asserts the markers on QEMU arm64 virt.

## Evidence

- `make m4c-net-smoke` passes: MAC `52:54:00:12:34:56`, ARP reply from
  `52:55:0a:00:02:02`, ICMP echo reply and `funos-net: io ok`.
- Final `make ci`: exit 0 in 58.8 s (incremental), 0 warnings, 105 host tests,
  141 smoke OK results; all baseline targets, visual/filesystem tests and the
  new net smoke pass.

## Limits and next

- This is a device/self-test slice, not a network API. There is no control
  endpoint consumer, shell `ping`, DHCP client, DNS, UDP or TCP/http client yet;
  guest addressing is static and QEMU user-mode specific. No IPv6, multicast,
  checksum offload, retransmission or socket layer.
- The net service is arm64 QEMU virt only in CI; x86_64 virtio-net-pci has
  transport support but no x86_64 net smoke yet. H618 GMAC/Ethernet and its
  clocks/PHY are not implemented.
- Next: M4c.2 network control API and DHCP/UDP/TCP stack, then audio and H618
  U-Boot/SPL/DTB plus physical drivers.
