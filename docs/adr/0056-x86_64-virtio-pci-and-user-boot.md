# ADR-0056: M4a.7 x86_64 user boot and virtio-pci visual port

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: x86_64 user-space boot path, PCI discovery, VirtIO PCI transport,
  DeviceDescription, and the x86_64 visual-stack test path
- Related: ADR-0008 (visual stack), ADR-0050 (device capabilities),
  ADR-0053 (virtio-gpu/display), ADR-0054 (virtio-input),
  ADR-0055 (terminal/surface handoff)

## Context

M4a.1-M4a.6 implemented the visual stack on arm64 QEMU virt using real DTB
virtio-mmio discovery. The x86_64 target already had scheduler/user-mode smokes
and an ABI, but no initrd init path, no full user-space images, no PCI
discovery, and no virtio-pci transport. QEMU `pc` exposes virtio devices as
PCI functions (vendor 0x1af4, GPU 0x1050, input 0x1052) with a modern BAR4
(common/ISR/device/notify) and a separate MSI-X BAR. The tree has no general
PCI/MSI/IOAPIC interrupt framework yet.

## Decision

1. **x86_64 user image target.** Add `targets/x86_64-user-capax.json` (large
   code model, static relocation, no redzone) and `targets/x86_64-user.ld`
   linked at `USER_CODE_64`. Build init, child, console, shell, shared,
   notifier, display, input, and terminal for x86_64, plus an x86_64 initrd.
   The arm64 image target/linker remain unchanged.
2. **x86_64 syscall ABI.** The user runtime selects the native ABI by target:
   arm64 uses `svc #0` with x8/x0..x3; x86_64 uses `int 0x80` with
   rax/rdi/rsi/rdx/r10/r8/r9. The x86_64 kernel trap dispatcher and process,
   initrd, ELF, shared-image, and spawn path are now exercised by an initrd
   `init` process rather than only embedded smoke payloads.
3. **x86_64 loader and mapping.** Port the ELF loader/init-smoke path
   (machine type 62), shared-memory mapping, DMA/surface mapping, and device
   mapping to x86_64. Device mappings use a fixed stride of 8 pages per device
   (32 slots, 256 pages total) so the 16 KiB modern BAR fits; device pages use
   PCD|PWT and are rejected as ordinary syscall buffers.
4. **Device ABI.** Add `DeviceKind::VirtioPci`, PCI metadata to `DeviceInfo`,
   and a C-layout `DeviceDescription` returned by `SYSCALL_DEVICE_INFO` (0x28).
   The descriptor carries the VirtIO device id and modern capability offsets /
   notify multiplier. The arm64 DTB path keeps its existing fields and still
   reads the virtio-mmio DeviceID in the init device manager.
5. **PCI discovery.** Add a kernel x86_64 PCI mechanism-#1 scan. It finds
   firmware-assigned modern virtio-gpu/input BAR4 functions, parses the
   vendor-specific common/ISR/device/notify capabilities (and notify
   multiplier), enables memory space and bus mastering, and appends `DeviceInfo`
   entries to the boot device table. BAR assignment is left to QEMU/SeaBIOS;
   the kernel does not assign BARs.
6. **VirtIO PCI transport.** Add `capax_virtio::Pci` and a `Transport` enum
   (Mmio/Pci) with the same queue, feature, notify, ISR, and device-config
   operations. Display and input services select the transport from
   `DeviceDescription`. The surface, damage, terminal, shell, and input-event
   capability contracts are unchanged.
7. **Polling completion.** This first x86_64 slice has no PCI/MSI interrupt
   route. The PCI transport polls the used ring; the display service waits for
   GPU command completions with a bounded poll, and the input service polls
   indefinitely for keyboard events. `device_irq_wait` returns `WouldBlock` for
   a non-blocking x86_64 wait and `NotSupported` for a blocking wait; `ack`
   validates the Device capability and returns success. Markers distinguish
   `virtio pci ok`, `poll ok`, and `capax-init: device polling path ok`.
8. **QEMU x86_64 visual test path.** `--visual` attaches
   `virtio-gpu-pci,xres=640,yres=480` and `virtio-keyboard-pci`; `-vga none`
   removes the default BIOS VGA so QMP screendump captures the virtio-gpu
   640x480 scanout. `--gpu-only` keeps the static display test on x86_64.
   Existing arm64 visual options and device names are unchanged.
9. **CI.** Add x86_64 init-smoke, shell-smoke, and M4a probe/display/input/
   terminal smokes. The all-target CI keeps the four kernel builds and the
   pre-existing arm64/arm32/x86_32/x86_64 base smokes.

## Verification

- `make ci`: exit 0 in 56 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), four kernel builds, 133 `capax-smoke: OK` results.
- x86_64 `m4a-terminal-smoke-x86_64`: QMP keys (`help`, then `echo hi`),
  terminal transcript lines, three prompt markers, and a 640x480 screendump with
  two pixel checks. The framebuffer image is pixel-identical to the arm64
  terminal image.
- x86_64 `m4a-display-smoke-x86_64`: GPU-only display service, QMP 640x480
  test pattern with four quadrant pixel checks; no terminal is started.
- x86_64 `m4a-input-smoke-x86_64`: input service polling, QMP `send-key` qcode
  `a`, raw KEY_A code 30 down/up. x86_64 `m4a-probe-smoke-x86_64` verifies the
  capability handoff and both services; x86_64 init-smoke and shell-smoke
  verify initrd init/console/shell.
- arm64 M4a display/input/probe/terminal, init, shell, exec, and all base
  smokes remain green.

## Limits

- At M4a.7, x86_64 virtio-pci had no hardware interrupt path; completion was
  polled. Follow-up: ADR-0058 adds PCI INTx/PIC completion with shared-line
  handling; polling remains only as a fallback for devices without an IRQ route.
  A general PCI/MSI/IOAPIC framework remains future work.
- No PCI BAR assignment by the kernel, no hotplug, no IOMMU, and no bridge
  configuration beyond the bus scan; QEMU/SeaBIOS must assign the modern BARs.
- The x86_64 visual slice is QEMU `pc`/modern BAR4 only. Legacy virtio-pci I/O
  BARs and MSI-X are not used.
- x86_64 does not yet have an exec-smoke; exec/execstress and some SMP/user
  smokes remain arm64-only, which is documented in the CI matrix. All four
  targets build and boot.
- The init service remains the user-space device manager (ADR-0050); a separate
  restartable manager is not part of this port. One full-screen surface/terminal,
  ASCII glyphs, no mouse/resize/compositor, and no multi-screen scrollback
  navigation remain as recorded for M4a.6.
