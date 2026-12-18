# ADR-0031: x86_64 LAPIC timer, per-CPU scheduler, and ICR IPIs (M3.5d2)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: AP-local LAPIC timer, shared GDT/IDT loading, x86_64 per-CPU
  scheduler entry, LAPIC ICR reschedule IPIs, and SMP scheduler smoke
- Related: ADR-0009 (SMP gate), ADR-0028 (per-CPU scheduler), ADR-0029
  (reschedule IPI), ADR-0030 (x86_64 AP bring-up)

## Context

M3.5d1 brings x86_64 APs online but they park in `cli; hlt`. To run the
per-CPU scheduler they need an IDT, a local timer, an entry into the scheduler,
and a way for the boot CPU to wake an idle AP.

## Decision

1. **Shared GDT/IDT.** In scheduler-enabled builds the BSP initializes the
   kernel GDT/TSS and IDT before SIPI. APs load the same GDT (with an LGDT plus
   far return to selector 0x08, so CS uses the kernel code64 descriptor) and
   the same IDT. Per-AP TSS/GDT state is not yet created; APs run kernel
   threads only.
2. **AP LAPIC timer.** Each AP enables its local APIC (SVR, TPR, LINT0/LINT1
   masked) and starts a periodic LAPIC timer on vector 0x20. The QEMU xAPIC
   timer counts virtual nanoseconds at divide-by-1, so an initial count of
   10,000,000 represents 100 Hz on QEMU. Real-hardware calibration is future
   work.
3. **Per-CPU scheduler.** AP timer interrupts call `on_timer` through the
   existing per-CPU scheduler. In scheduler builds each AP creates an idle
   thread and enters `start_cpu(index)` using the shared x86_64 context
   machinery. The BSP waits for AP online/timer evidence before feature
   dispatch.
4. **IRQ/EOI classification.** Vector 0x20 on the BSP acknowledges the PIC and
   LAPIC and schedules. Vector 0x20 on an AP acknowledges only the LAPIC,
   records per-CPU timer evidence after three ticks, and schedules.
5. **Reschedule IPIs.** Vector 0x21 is an IPI. The sender writes the target
   APIC id and vector into the LAPIC ICR; the receiver acknowledges the LAPIC
   and calls the shared pending-IPI/reschedule path. `kick_cpu` in thread
   creation/wakeup uses this path. `smp-sched-smoke` runs on x86_64 as well as
   arm64 and requires exact `capax: smp ipi=1/3` markers plus pinned workers.

## Verification

- `make smp-sched-smoke` runs x86_64 with `-smp 2` and `-smp 4`, requiring
  pinned AP workers, `capax: cpu N timer ok`, `capax: smp sched ok`, and exact
  `capax: smp ipi=1/3`.
- `make ap-smoke` still verifies x86_64 INIT/SIPI online; x86_64 PIT scheduler
  and task/timer smoke paths remain green.
- `make ci` is the gate. Host tests remain 94.

## Deferred

- Per-AP TSS/GDT and user-task scheduling on x86_64 APs. Current AP workers are
  kernel threads.
- Real-hardware LAPIC timer calibration, x2APIC/IPI variants.
- arm32/x86_32 AP bring-up, cross-core TLB shootdown, scheduler lock split, and
  final parallel loader/exec/exit stress. M4a remains blocked.
