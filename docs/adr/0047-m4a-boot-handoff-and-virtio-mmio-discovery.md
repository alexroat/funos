# ADR-0047: M4a boot handoff and virtio-mmio discovery

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: M4a.1 boot/resource foundation for the arm64 QEMU virt visual stack
- Related: ADR-0004 (BootInfo), ADR-0006 (resource graph), ADR-0008
  (user-space services/visual stack), ADR-0014 (arm64 reference target)

## Context

M4a needs the real QEMU `virt` device tree: the virtio-mmio transports are
described there, including their MMIO windows and interrupts. The earlier arm64
initrd harness replaced QEMU's device tree with a minimal synthetic tree that
contained only memory, CPUs, and `/chosen`, so device discovery could not be
validated.

QEMU's arm ELF direct-boot path does not add an initrd to `/chosen` for this
kernel; the kernel must receive the initrd range another way when the real DTB
is used. The standard `/chosen/linux,initrd-start/end` path remains supported.

## Decision

1. Keep QEMU's real DTB for arm64 boots. For initrd images, load the archive
   with QEMU's loader device and pass its range through `/chosen/bootargs` as
   `funos.initrd=<start>,<size>`. The FDT parser prefers the standard DT initrd
   properties and falls back to the bootarg only when they are absent. This
   fallback is a QEMU ELF direct-boot test-harness mechanism, not the primary
   firmware interface.
2. Extend `BootInfo` with a bounded `MAX_DEVICES = 32` platform-device table.
   Each entry contains a typed device class, MMIO base/length, and the resolved
   GIC INTID. The parser currently recognizes root-level `virtio,mmio` nodes and
   converts the three-cell GICv2 specifier to an INTID (SPI number + 32). It
   does not claim, probe, or drive any device.
3. Expose the discovered count and first descriptor in the boot summary. The
   arm32 and arm64 smoke harness requires `devices=32 virtio_mmio=32` and
   `device[0] ... base=0xa000000 len=0x200 irq=48`.
4. Keep device matching, probing, MMIO mapping, IRQ delivery, DMA, and the
   VirtIO driver in user space; those mechanisms are later M4a increments.

## Verification

- `make ci`: exit 0 in 133 s, 0 warnings, 100 host tests (24 ABI + 76
  kernel-core), all four kernel builds, and the complete smoke/SMP matrix.
- arm32 and arm64 boot summaries report 32 virtio-mmio transports; the first
  transport is at `0xa000000` with length `0x200` and GIC INTID `48`.
- arm64 init, shell, exec, SMP exec, and AP-init tests pass with the real DTB
  and `funos.initrd` bootarg.
- The existing standard `/chosen` initrd path is retained for firmware that
  provides it.

## Limits

- Only the QEMU `virt` GICv2 three-cell interrupt encoding and root-level
  `virtio,mmio` nodes are recognized in this increment.
- x86_64 PCI enumeration and the virtio-pci transport are later work.
- Device data is kernel boot information only; user-space exposure, resource
  capabilities, and drivers are not implemented here.
- The device table is a bounded boot snapshot; dynamic hotplug and ACPI/PCI
  discovery are outside M4a.1.
