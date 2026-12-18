# ADR-0058: x86_64 PCI INTx/PIC completion and shared-line device IRQs

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: x86_64 virtio-pci interrupt completion after the M4a.7 port
- Related: ADR-0052, ADR-0056, ADR-0057

## Context

M4a.7 accepted x86_64 virtio-pci with polling completion because the tree had
no PCI/MSI/IOAPIC route. The accepted limitations called that a performance
debt. QEMU's virtio-gpu-pci and virtio-keyboard-pci both present the legacy
INTx line (the firmware-assigned line was 11 for both in the QEMU test
machine), so a per-device interrupt implementation also has to handle a
shared PCI INTx line and service drivers that can be woken spuriously.

## Decision

1. **Use the 8259 PIC, not MSI-X.** The x86_64 kernel already remaps the two
   PICs to vectors 0x20..0x2f and delivers them through the local APIC's
   ExtINT LINT0. PCI INTx delivery uses that established path. The PCI scan
   clears the PCI Interrupt Disable bit and records the firmware-assigned
   interrupt line in `DeviceInfo.irq`. MSI-X and a general IOAPIC framework are
   not enabled.
2. **PIC helpers.** `arch/x86_64/sched.rs` provides unmask, mask and EOI
   helpers. Unmasking a slave-PIC line also unmasks the master cascade line
   (IRQ2). EOI goes to both PICs for slave interrupts and then to the local
   APIC.
3. **IDT vectors 0x28..0x2f.** Eight assembly stubs cover PIC IRQ8..IRQ15.
   The x86_64 interrupt dispatcher calls the generic device IRQ handler, sends
   the PIC EOI, acknowledges the local APIC, and returns the same frame.
4. **One device IRQ state for both architectures.** `device_irq.rs` now
   compiles for aarch64 and x86_64. On x86_64 the stored `intid` is a PIC line;
   claim/release/wait/ack use PIC helpers instead of GIC helpers. The IRQ
   handler runs in interrupt context, takes only `DEVICE_IRQS`, masks the line,
   marks every active device on that line pending, and wakes its registered
   waiter. It takes no process/capability/object locks.
5. **Shared-line semantics.** A driver wake can be caused by another device on
   the same PIC line. Display and input services re-check their own used ring
   and device ISR before treating an interrupt as completion. Display loops on
   shared wakes instead of failing a command. Input prints its `irq ok` marker
   only after consuming a real used event. The x86_64 ack leaves the PIC line
   enabled so a waiter belonging to the other device is not starved; the next
   interrupt handler masks the line again.
6. **Fallback and markers.** `Transport::polls()` is true only when the kernel
   reports no usable IRQ source. With a usable line, display/input wait on the
   Device capability and print `irq ok`; init verifies the wait/ack path and
   prints `funos-init: device irq path ok`. Polling remains only as a fallback
   for devices without an IRQ route.

## Verification

- `make ci`: exit 0 in 178 s (full rebuild of all kernel variants after the
  arch import change), 0 warnings, 105 host tests, all four kernel builds, 136
  `funos-smoke: OK` results.
- x86_64 `m4a-terminal-smoke-x86_64` and the shift/scrollback tests pass with
  `funos-display: irq ok` and `funos-input: irq ok`; no polling markers.
- x86_64 and arm64 `m4a-display-smoke` verify the 640x480 test pattern; input
  and terminal QMP tests pass. The m4a probe/input/terminal smokes cover the
  shared-line interrupt path.
- arm64 GIC path unchanged and all M4a arm64 smokes remain green.

## Limits

- No MSI-X, IOAPIC, PCIe MSI, hotplug, or per-vector affinity. Legacy PIC INTx
  is a transition mechanism, not the final interrupt framework.
- The x86_64 interrupt path is validated on the QEMU `pc` machine and its
  firmware-assigned legacy lines. The line may be shared; drivers must tolerate
  spurious wakes, as display/input now do.
- The PIC path is BSP-oriented for the current uniprocessor visual tests. A
  future IOAPIC/MSI framework is needed before performance-gate acceptance and
  multi-CPU device interrupts.

## Follow-up

This ADR supersedes the expected polling limitation in ADR-0056/ADR-0057.
M4a remains accepted; these are post-acceptance improvements.
