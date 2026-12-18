# ADR-0064: M4b.1 virtio-blk block-service probe

- Status: Accepted milestone (2026-12-18); extended by M4b.2 (ADR-0066)
- Date: 2026-12-18
- Scope: first block-device slice on arm64 QEMU virt
- Related: ADR-0006, ADR-0059, ADR-0063

## Context

M4b requires virtio-blk, an async block service, a filesystem, and a handle-based
file API. Before implementing request I/O and a filesystem, the device path must
be proven: init must discover the block Device, transfer its capability to a
separate service, and the service must initialize the modern virtio transport
and queue and read the device capacity. QEMU arm64 `virt` exposes virtio-mmio;
the target is arm64 first (H618 route in ADR-0063).

## Decision

1. Init's device probe recognizes VirtIO device id 2 (block) alongside GPU 16 and
   input 18. It retains the Device capability and spawns a separate `block`
   service with the block Device as cap0 and a control endpoint as cap1.
2. `user/block-service` maps the Device, reads `DeviceDescription`, selects the
   mmio/pci transport, negotiates modern virtio, sets up queue 0 with a 4-page
   DMA buffer, enables the device, and reads the virtio-blk config `capacity`
   (u64, 512-byte sectors). It prints `funos-block: capacity <sectors>` and
   `funos-block: ready`, then remains alive waiting on its control endpoint.
3. QEMU runner gains `--block PATH`; for arm64 it attaches a raw image with
   `-drive ... -device virtio-blk-device`. The M4b.1 smoke uses a 1 MiB raw image
   (2048 sectors) and asserts init discovery, service startup and capacity.
4. The block service is included in the arm64 initrd. Existing arm64 smokes
   without a block device are unaffected; block-service is arm64-only in this
   first slice.

## Verification

- `make m4b-block-smoke` passes on QEMU arm64 virt: `funos-init: block device
  found`, `funos-init: block started`, `funos-block: virtio mmio ok`,
  `queue ok`, `capacity 2048`, `ready`.
- Final `make ci`: exit 0 in 51.2 s (incremental), 0 warnings, 105 host tests,
  138 smoke OK results including `m4b-block-smoke-arm64`.
- Existing arm64 init/shell/visual and all other target smokes remain green.

## Extension

M4b.2 (ADR-0066) extended this probe with sector write/read I/O, shared-page
data transfer, a persistent filesystem service and graphical shell file
commands. The probe target remains as the direct block-service self-test.

## Limits / next

- No virtio-blk request/response I/O yet; no block read/write API, no filesystem,
  no persistent file operations, no shell file commands.
- The block service holds the queue and device but only prints capacity. The next
  M4b increment adds request buffers, sector read/write, a filesystem service and
  a handle-based file API; then repeat on x86_64/H618.
