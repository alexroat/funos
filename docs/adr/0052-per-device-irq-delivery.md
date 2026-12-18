# ADR-0052: M4a.3b2 per-device IRQ delivery and GICv2 SPI routing

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: capability-gated device IRQ wait/ack and GICv2 SPI mask/unmask on arm64
- Related: ADR-0048 (capability transport), ADR-0050 (device capabilities),
  ADR-0051 (DMA/surface buffers)

## Context

VirtIO drivers are user-space services. They must sleep until their device
raises an interrupt and must clear the device themselves. The kernel must not
become a driver: it may route and mask the device's GIC SPI, record a pending
event, and wake a waiting thread, but it must never acknowledge the
device-side interrupt. Device capabilities already carried the `WAIT` right;
M4a.3b2 gives that right meaning.

The IRQ path also has a lock-domain constraint. M3.5i forbids taking
`PROCESSES`, `CAPS[p]`, or `OBJECTS` from interrupt context. The IRQ handler
therefore cannot look up the Device object or capability. A separate route
table keyed by device index is required.

## Decision

1. Add `device_irq`, an arm64/task-smoke module with a static
   `DEVICE_IRQS` table indexed by device index (`MAX_DEVICES = 32`). Each entry
   records whether the route is active, the GIC INTID, a software pending bit,
   and the registered waiter. There is one waiter per device in this increment.
2. A Device object claim reserves the route (`device_irq::claim`) using the
   boot DeviceInfo IRQ; the route is released when the Device object reaches
   its final reference. Claim and release disable and clear the SPI; the SPI is
   never enabled until a driver waits for it.
3. Add `SYS_DEVICE_IRQ_WAIT` (`0x26`) and `SYS_DEVICE_IRQ_ACK` (`0x27`), both
   requiring the Device capability's `WAIT` right:
   - `WAIT` has a blocking flag. Non-blocking wait returns `WouldBlock` unless a
     software pending event exists. Blocking wait registers the calling thread
     as the device's waiter, enables the GIC SPI targeted at the waiting CPU,
     and returns `Blocked`; the trap handler resumes it with `WouldBlock` after
     wake and the runtime retries. On retry the pending flag is consumed and
     the syscall returns success.
   - The GIC handler masks the SPI when it fires, records pending, and wakes the
     registered waiter. The `WAIT` retry consumes the pending flag. The driver
     then reads and clears the device-side interrupt and calls `ACK`.
   - `ACK` clears the GIC pending bit and leaves the SPI disabled until the next
     blocking wait. The kernel never reads or writes the device's interrupt
     status/ack register.
4. GICv2 SPI programming (`enable_device_spi`): clear the interrupt's Group 0
   group bit, set priority `0x80`, program a 32-bit read-modify-write target
   byte to the waiting CPU, clear pending, and enable the SPI. `disable` writes
   the disable register; `clear_pending` writes the clear-pending register.
   SPI trigger remains the reset/default level setting, which matches the
   virtio-mmio IRQ lines. On QEMU's uniprocessor GICv2 the `ITARGETSR` registers
   are RAZ/WI, so the target is implicitly CPU0; multi-CPU configurations must
   return the programmed target mask.
5. Extend the arm64 IRQ dispatcher: INTIDs >= 32 go to
   `device_irq::handle_spi`. The handler takes only `DEVICE_IRQS`, masks that
   SPI, sets pending, and wakes the waiter through `THREADS -> RUNQUEUES`.
   Unknown SPIs are acknowledged/EOI'd and ignored. The device capability and
   object tables are never touched in IRQ context.
6. Locking:
   - syscall paths take `CAPS[p] -> OBJECTS -> DEVICE_IRQS` (the current-thread
     query happens before `DEVICE_IRQS`);
   - Device final-release takes `OBJECTS -> DEVICE_IRQS`, then may wake after
     dropping `DEVICE_IRQS`;
   - the IRQ handler takes `DEVICE_IRQS -> THREADS -> RUNQUEUES[cpu]` via
     `wake_thread`.
   No path takes `DEVICE_IRQS` before `CAPS`/`OBJECTS`, and no IRQ path takes
   process/capability/object locks. The added order is documented in
   `docs/locking.md`.
7. Self-testing:
   - The kernel device self-test claims device 0, calls the real
     `handle_spi` path through a test-only software injection, verifies the
     non-blocking wait consumes pending, and ACKs. It then enables the SPI and
     reads back the GIC distributor enable bit; on multi-CPU configurations it
     also reads back the target mask. The boot self-test initializes the GIC
     distributor/CPU interface because the normal scheduler-start path runs
     later; `sched::start` reinitializes both before running threads.
   - The init device manager exercises the user wait/ack path on its first
     claimed transport: a non-blocking wait must return `WouldBlock`, then ACK
     must succeed. Init/shell/exec/AP-init and the visual probe require the user
     marker.
8. The first live device-generated interrupt and blocking wake are validated
   with the first VirtIO control-queue request in M4a.4. This increment's
   evidence covers route lifetime, wait/ack state, the handler's pending path,
   and GIC SPI enable/disable/target configuration, not a VirtIO device IRQ.

## Verification

- `make ci`: exit 0 in 149 s, 0 warnings, 105 host tests (26 ABI + 79
  kernel-core), all four kernel builds, and the full smoke/SMP matrix with 124
  `capax-smoke: OK` results.
- `capax: device irq self-test ok` appears on all aarch64 task-smoke boots (22
  markers in the CI log); the multi-CPU `smp-tlb-smoke` runs exercise the target
  readback.
- `capax-init: device irq path ok` appears in init, shell, exec, AP-init, and
  `m4a-probe-smoke` arms (5 markers in the CI log).
- The GIC enable/disable and target programming are verified through QEMU's
  GICv2 distributor registers. QEMU's uniprocessor `ITARGETSR` RAZ/WI behavior
  was confirmed from `hw/intc/arm_gic.c` and is treated as a platform
  constraint, not a failure.

## Limits

- arm64/GICv2 only. Other target arches and GICv3 return `NotSupported` for the
  IRQ wait/ack syscalls; Device objects still work for MMIO/probing there.
- One waiter per device, no IRQ sharing, no waiter queue, fixed priority
  `0x80`, SPI-only, and default level trigger. No MSI/PCI/APIC support yet;
  x86_64 VirtIO/PCI interrupt delivery comes with the M4a.7 port.
- The blocking-wait/wake path and live SPI delivery were first validated by the
  first VirtIO device interrupt in M4a.4 (ADR-0053).
- A Device capability is expected to remain valid while its driver waits.
  Device release wakes a registered waiter, but revoking a Device capability as
  a concurrent cancellation mechanism is not a supported M4a driver pattern.
- The IRQ route is acquired at Device claim time, so an arm64 Device claim
  fails if the boot IRQ is not a valid GIC SPI. All QEMU virt virtio-mmio
  transports have valid SPIs.

## Follow-up (M4a.4, 2026-12-18)

The first live device-generated GIC SPI and blocking wake were validated by the
display service's virtio-gpu control requests in M4a.4 (ADR-0053).
