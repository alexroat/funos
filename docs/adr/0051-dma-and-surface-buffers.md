# ADR-0051: M4a.3b1 DMA and surface buffers

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: physically contiguous DMA/surface objects and fixed user mapping windows
- Related: ADR-0006 (resource graph), ADR-0008 (surfaces/display), ADR-0048
  (capability transport), ADR-0050 (device capabilities/MMIO)

## Context

The VirtIO transport needs physically contiguous queue/control memory and a
device-visible physical address. The display service needs a scanout surface
that is large (a 640x480x4 surface is 300 pages) and can be shared with the
terminal service. The existing shared-memory object is capped at four pages and
does not expose physical addresses; it also has a single fixed shared window.
The M4a surfaces must remain capabilities and must not be copied through
control messages.

## Decision

1. Add `ObjectKind::DmaBuffer` and a bounded `DmaBufferRecord` table (8 slots)
   under the existing `OBJECTS` lock. A record owns one physically contiguous,
   page-aligned allocation (`alloc_zeroed_pages`) plus page count, surface flag,
   mapping count, release flag, and in-use flag.
2. Add three syscalls:
   - `SYSCALL_DMA_CREATE` (`0x23`) with a page count and flags. Only
     `DMA_FLAG_SURFACE` (bit 0) is defined. Non-surface buffers are limited to
     64 pages (256 KiB); surface buffers are limited to 512 pages (2 MiB).
   - `SYSCALL_DMA_MAP` (`0x24`) maps the buffer into the calling process at its
     fixed window and returns the window base.
   - `SYSCALL_DMA_PHYS` (`0x25`) returns the physical base and requires
     `MANAGE`, so only the owner (the display service later) can program a
     device with it. The terminal receives a duplicate without `MANAGE`.
3. Add two fixed user mapping windows:
   - DMA window at 128 MiB (`USER_DMA_OFFSET = 1 << 27`), 64 pages.
   - Surface window at 256 MiB (`USER_SURFACE_OFFSET = 1 << 28`), 512 pages.
   A process can map at most one buffer in each window, tracked by
   `ProcessMeta.dma`/`ProcessMeta.surface`; a second mapping returns `Busy`.
   Mappings are first-map-only and there is no unmap syscall yet. The windows
   are normal-cacheable user memory.
4. Mapping is arm64-only in this increment. The map function checks that the
   window is empty, maps all pages with normal user attributes, and rolls back
   already-installed leaves on a page-table allocation failure. Other targets
   return `NotSupported` for the map syscall while still supporting buffer
   creation and teardown.
5. Buffer lifetime:
   - A mapping increments the record's mapping count. Releasing the final
     capability marks the record released; frames are freed only when the
     mapping count is also zero.
   - Process teardown and `exec` detach the shared, DMA, and surface mapping
     counts. Address-space teardown skips DMA/surface windows so device-visible
     frames are not freed as private user pages.
   - Normal mappings reject the DMA/surface windows; user-copy validation still
     accepts them because they are normal memory. The device window remains the
     only special non-normal user mapping (ADR-0050).
6. `DmaBuffer` is transferable. The expected display flow is: display service
   creates a surface buffer, maps it, keeps `MANAGE`/physical access, duplicates
   a reduced capability for the terminal service, and the terminal maps the
   same buffer in its own surface window. The display service remains the only
   process that programs the GPU scanout.
7. Self-tests:
   - Kernel self-test creates/releases a one-page DMA buffer and a four-page
     surface buffer, checks frame counts and cleanup on all four targets.
   - User init creates a one-page DMA buffer and a 300-page surface, maps both,
     obtains their physical bases, and writes/reads the first and last mapped
     pages (`dma buffer mapping ok`, `surface mapping ok`). The 300-page surface
     is 640x480x4.

## Verification

- Host tests: 105 total (26 ABI + 79 kernel-core), including the DMA/surface ABI
  window layout and the transfer whitelist.
- Kernel self-test: `capax: dma self-test ok` on all four targets.
- arm64 init/shell/exec/AP-init and `m4a-probe-smoke` require the user
  `dma buffer mapping ok` and `surface mapping ok` markers; the visual probe
  also requires GPU/input discovery.
- `make ci`: exit 0 in 58 s (incremental final run after the unused-helper
  gate), 0 warnings, 105 host tests, all four builds, and the full smoke/SMP
  matrix.

## Limits

- No unmap syscall; one buffer per window per process. The mappings live until
  `exec` or process teardown.
- The surface window holds at most 2 MiB: 640x480x4 (300 pages) and 800x600x4
  (469 pages) fit; 1024x768x4 (768 pages) does not.
- The DMA map path is implemented on arm64 only; x86_64 and the 32-bit targets
  return `NotSupported` until the transport/port work.
- Physical memory is contiguous; allocation can fail under fragmentation and
  returns `OutOfMemory`. No IOMMU/DMA-domain isolation yet.
- There is no per-device IRQ delivery yet, and no surface format/damage
  protocol yet; those are M4a.3b2/M4a.4 work.
