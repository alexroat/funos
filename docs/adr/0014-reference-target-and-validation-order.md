# ADR-0014: arm64 reference target and validation order

- Status: Accepted
- Date: 2026-12-16
- Scope: Primary development target, target priority order, CI parity, and M3/M4
  validation order
- Related: ADR-0006 (hardware/board roadmap), ADR-0008 (visual stack),
  ADR-0009 (SMP gate), ADR-0013 (M3 handle/capability constraints)

## Context

M2 kept all four targets in lockstep because the security boundary, MMU, and
trap-frame work had to be proven everywhere before the kernel could be called
portable. That was the right M2 strategy. For M3 (capabilities, IPC, init,
text shell) and M4a (GIC, virtio-gpu/input, full-screen native terminal), a
four-target lockstep would delay the first usable vertical slice and spend time
on x86 paths that are not the primary hardware direction.

The hardware roadmap is ARM: the first board track is ARMv7, while x86_64 is
currently a QEMU target. GIC plus the generic timer is reusable infrastructure
for the ARM boards. On x86, PIC/PIT is a legacy bring-up path that must later
be replaced by APIC/ACPI. On Apple Silicon, arm64 guests can also use HVF for
local validation, whereas x86 guests are TCG-only. virtio-mmio devices are
already discoverable through the device tree arm64 parses; an x86 display stack
would first need PCI/ACPI discovery. Choosing a 32-bit reference would carry
M3's address-space and ABI constraints into the core.

## Decision

1. **Reference target: arm64 QEMU virt.** M3 capability/IPC/init and M4a
   virtio-gpu/virtio-input/full-screen terminal work is developed and validated
   on arm64 first.
2. **Validation order:** arm64, then x86_64, then arm32 (board bring-up), then
   x86_32. x86_64 remains the second target and is the place to validate
   PCI/APIC/ACPI and the non-ARM boot path. x86 work already completed remains
   supported; this decision does not remove it.
3. **CI parity stays explicit.** All four targets continue to compile and pass
   boot smoke tests. Features not yet ported to a target are skipped with an
   explicit, visible target list and recorded status; they are not silently
   removed. M4a is not blocked by feature parity on all four targets.
4. **M3.5 SMP:** arm64 is the first bring-up target for secondary cores, per-CPU
   timer/scheduler, and GIC CPU-interface testing. The formal M3.5 gate remains
   ADR-0009: at least 2 and preferably 4 vCPUs on all four targets before M4
   device services.
5. **Local acceleration is optional.** TCG remains the default and the only CI
   accelerator. An explicit local arm64 run may use `-accel hvf -cpu host` to
   check GIC/timer behavior under hardware virtualization; no test result or
   performance claim depends on HVF.

## Consequences

- Status, plan, README, and future M3/M4a work must name arm64 as the reference
  target rather than x86_64.
- The other targets are expected to keep building and booting, but not to have
  every M3/M4 feature in lockstep. Skip visibility is required.
- x86_64 validation remains valuable for PCI/ACPI and the x86 boot path, and
  arm32 remains the first real-board direction.
- The optional HVF runner must not weaken the TCG-based CI contract.
