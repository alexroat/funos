# ADR-0053: M4a.4 modern virtio-mmio transport, virtio-gpu 2D and display service

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: user-space VirtIO MMIO transport, virtio-gpu 2D first render, QMP screendump verification
- Related: ADR-0008 (visual stack), ADR-0050 (device capabilities),
  ADR-0051 (DMA/surface buffers), ADR-0052 (per-device IRQ)

## Context

M4a.3 gave user space Device capabilities, an arm64 MMIO window, DMA/surface
buffers, and a Device-tied GIC SPI wait/ack path. The next step is to prove
those mechanisms with a real device: a user-space driver must negotiate a
device, build DMA queues, submit a VirtIO request, wait for the device IRQ,
and put a GPU scanout on screen. The kernel must remain free of video and
virtio drivers.

QEMU `virt` exposes its 32 built-in virtio-mmio transports as **legacy version
1** by default. The M4a plan targets the modern transport, so the test runner
must opt into modern virtio-mmio (`-global virtio-mmio.force-legacy=false`).
The GPU's default scanout is 1280x800, which exceeds the 512-page surface
window; the display test uses 640x480.

## Decision

1. Add `user/virtio`, a no_std user-space transport library. It:
   - checks magic/version/DeviceID and resets the modern virtio-mmio device;
   - accepts only `VIRTIO_F_VERSION_1`, writes both feature words, and verifies
     `FEATURES_OK`;
   - configures split queues with a power-of-two size, 64-bit descriptor,
     available, and used ring physical addresses, and `QUEUE_READY`;
   - provides a `VirtQueue` with one in-flight descriptor chain, two-buffer
     request/response and one-buffer submissions at head descriptor 0,
     descriptor/ring volatile access, DSB ordering, queue notification, and
     used-entry consumption;
   - exposes interrupt status/ack and device-config read/write accessors.
2. Add `user/display` (`capax-display-service`), a static arm64 user image:
   - The init bootstrap device manager claims the GPU, then spawns display
     with the GPU Device capability as bootstrap cap 0 and revokes its own GPU
     capability. Display is the only process holding the GPU Device.
   - Display maps the GPU MMIO page, creates a 4-page DMA queue and a
     `width*height*4` surface (640x480x4 = 300 pages), maps both, and obtains
     their physical bases.
   - It selects control queue 0, negotiates the modern transport, and uses the
     real Device IRQ wait/ack path for every command. Each command waits for a
     GIC SPI, reads/writes `InterruptStatus`/`InterruptACK`, calls
     `SYS_DEVICE_IRQ_ACK`, and checks the response type.
   - It implements the 2D subset: `GET_DISPLAY_INFO`, `RESOURCE_CREATE_2D`
     (B8G8R8A8_UNORM), `RESOURCE_ATTACH_BACKING`, `SET_SCANOUT`,
     `TRANSFER_TO_HOST_2D`, and `RESOURCE_FLUSH`.
   - It draws a deterministic four-quadrant test pattern (red, green, blue,
     white in BGRA byte order) into the surface before transfer and flush.
   - It stays alive after the first render, retaining the GPU Device and
     surface for later terminal-service work.
3. Extend the QEMU runner:
   - arm64 commands force modern virtio-mmio; `--visual` uses a 640x480
     `virtio-gpu-device` plus `virtio-keyboard-device`;
   - a QMP Unix-socket client supports `-qmp-screendump`, `--expect-screen`,
     and repeating `--expect-pixel` checks. The runner parses the PPM directly
     (no host image library) and fails on the wrong dimensions or pixel value;
   - the screenshot is captured after all required markers are observed and
     after a short settle delay.
4. Add `m4a-display-smoke` to CI. It requires the init GPU/handoff markers, the
   display service's MMIO/queue/IRQ/display-info/resource/backing/scanout/
   transfer/flush/ready markers, a 640x480 screendump, and four quadrant pixel
   checks. The existing `m4a-probe-smoke` also runs with the modern transport.

## Verification

- `make ci`: exit 0 in 31 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, 125 `capax-smoke: OK`
  results.
- `m4a-display-smoke` captured a 640x480 QMP screendump and verified four
  pixels: top-left red `(255,0,0)`, top-right green `(0,255,0)`, bottom-left
  blue `(0,0,255)`, bottom-right white `(255,255,255)`. The display service
  printed `capax-display: irq ok` on its first real device interrupt.
- The screenshot is also available as a PPM in `out/arm64/display.ppm` for
  local inspection; it is a generated CI artifact, not committed.
- Init/shell/exec/AP-init tests still pass without a GPU; the display image is
  loaded only when the init device manager finds a GPU.

## Limits

- arm64 modern virtio-mmio only in this increment. The runner must start QEMU
  with `virtio-mmio.force-legacy=false`; x86_64 uses virtio-pci in M4a.7.
- The display service renders a fixed test pattern. The terminal-facing
  surface capability, shared-surface mapping, and per-region damage/commit
  protocol are deferred to M4a.6. The current commit is a full-screen
  transfer/flush.
- Input is not implemented yet: the init manager retains the input Device
  capability for M4a.5, the QMP runner does not yet send keys, and there is no
  input service.
- One in-flight queue chain, sequential commands, no cursor/3D/virgl, no
  error recovery beyond reset, and the GPU scanout is limited to the 512-page
  surface window (640x480 here).
- The display service has no control endpoint yet; it blocks after the first
  render so the GPU Device, queue DMA, and surface remain alive. The terminal
  service will add the control/damage path.
- QEMU's `virtio-gpu-device` is configured at 640x480 by the runner; the
  default 1280x800 would not fit the M4a surface window.
