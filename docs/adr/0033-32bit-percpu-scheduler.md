# ADR-0033: arm32/x86_32 per-CPU timer, scheduler, and IPI (M3.5e2)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: x86_32 LAPIC timer/ICR IPIs, arm32 GIC timer/SGI IPIs, shared
  GDT/IDT or vectors on APs, and 32-bit per-CPU scheduler entry
- Related: ADR-0009 (SMP gate), ADR-0028 (per-CPU scheduler), ADR-0029
  (reschedule IPI), ADR-0032 (32-bit AP bring-up)

## Context

M3.5e1 brings arm32 and x86_32 APs online, but those APs park with interrupts
masked. The SMP gate needs per-CPU timers, scheduler entry, and cross-core
wakeup IPIs on the 32-bit targets as well.

## Decision

1. **x86_32.** In scheduler builds the BSP initializes the kernel GDT/TSS and
   IDT before SIPI. APs load the shared GDT (far return to selector 0x08) and
   IDT, enable their LAPIC (LINT0/LINT1 masked), start a periodic vector-0x20
   LAPIC timer, and enter `start_cpu(index)`. Vector 0x20 on an AP sends LAPIC
   EOI, records timer evidence after three ticks, and schedules; BSP PIT uses
   PIC+LAPIC EOI. Vector 0x21 is an ICR-delivered reschedule IPI integrated
   with the shared pending-IPI path.
2. **arm32.** The BSP enables the GIC distributor before PSCI. Each AP installs
   the shared arm32 vector table, programs its banked GICv2 timer/SGI PPIs and
   CPU interface, starts the physical generic timer, and enters the per-CPU
   scheduler. SGI 0 is the reschedule IPI via `GICD_SGIR`; the IRQ entry
   distinguishes timer and SGI at `GICC_IAR`.
3. **arm32 timer evidence.** The timer IRQ marks `timer_ok` after three ticks,
   but the console `timer ok` line is announced from the AP idle thread. Direct
   console output inside the arm32 timer IRQ stalled other APs in the 4-vCPU
   QEMU matrix; keeping IRQ handlers print-free is the chosen discipline.
4. **Coverage.** `make smp-sched-smoke` now runs arm64, x86_64, x86_32, and
   arm32 with `-smp 2` and `-smp 4`, requiring pinned AP workers,
   `capax: smp sched ok`, and exact `capax: smp ipi=1/3` markers. The BSP waits
   for AP online/timer evidence before feature dispatch.
5. **Scope limit.** AP scheduler workers are kernel threads. Per-AP TSS/GDT
   user-mode scheduling on x86 is still outstanding.

## Verification

- `make smp-sched-smoke` passes on all four targets with 2 and 4 vCPUs.
- `make ap-smoke` AP-online checks remain green; x86_32 PIT scheduling works
  with the LAPIC enabled.
- `make ci` remains the gate. Host tests remain 94.

## Deferred

- Per-AP x86 TSS/user-mode scheduling.
- Cross-core TLB shootdown, the scheduler lock split, and cross-core
  capability/object stress.
- Parallel loader/exec/exit and IRQ/TLB stress, then the M3.5 gate review.
  M4a remains blocked.
