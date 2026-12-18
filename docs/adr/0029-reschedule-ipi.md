# ADR-0029: Reschedule IPI and idle-target wakeup (M3.5c3)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: GICv2 SGI reschedule IPI, pending-IPI routing, remote create/wake
  kicks, and IPI evidence
- Related: ADR-0009 (SMP gate), ADR-0027 (AP timers/GIC), ADR-0028 (per-CPU
  scheduler), ADR-0012 (scheduler/timer)

## Context

M3.5c2 runs a per-CPU scheduler, but a newly created or woken thread on an
idle CPU is only noticed at the target's next 100 Hz timer tick. Cross-core
wakeup therefore has up to ~10 ms latency and no actual IPI path is used. The
SMP gate needs cross-core wakeups and a tested inter-processor interrupt.

## Decision

1. **SGI transport.** GICv2 SGI 0 is reserved for reschedule IPIs. Each CPU
   enables SGI 0 in its banked PPI/SGI configuration (`init_local_ppi`) with
   Group 0 and priority 0x80. A sender writes `GICD_SGIR` with the target CPU
   interface ID in `CPUTargetList`; QEMU virt CPU interface IDs match BootInfo
   CPU indices.
2. **Coalesced pending state.** The existing `capax_kernel_core::smp::PendingIpis`
   router holds per-CPU pending bits. `send_reschedule_ipi` posts the
   `Reschedule` bit and sends an SGI only when the bit transitions from clear
   to set. The receiver clears its pending mask and processes the reschedule.
3. **Remote kicks.** `create_thread_on`, user-thread creation on a target CPU,
   and `wake_thread` call `kick_cpu(target)` after releasing the scheduler lock.
   A kick is skipped for the current CPU; it sends the IPI only to an online
   target. This makes a remote thread runnable immediately instead of waiting
   for a timer tick.
4. **IRQ classification.** Boot-CPU and AP IRQ entries now read `GICC_IAR`,
   write the EOI, and classify the interrupt: timer PPI -> rearm and
   `on_timer_cpu`; reschedule SGI -> `smp::handle_ipi` ->
   `sched::reschedule_cpu` (preempt without advancing the timer tick); other
   IDs -> return the current frame.
5. **Observability.** A global reschedule-IPI counter increments when a CPU
   handles the pending bit. `smp-sched-smoke` prints `capax: smp ipi=N`; it
   requires `N=1` with 2 vCPUs and `N=3` with 4 vCPUs (one per remotely created
   AP worker). This verifies actual SGI delivery, not merely timer polling.

## Verification

- `make smp-sched-smoke` passes with `-smp 2` and `-smp 4` and requires exact
  `capax: smp ipi=1` / `=3` markers.
- GIC/timer, AP online, scheduler, init/shell, and all existing smoke paths
  continue to pass through the timer and SGI IRQ classification.
- `make ci` remains the gate.

## Deferred

- AP-to-boot IPI and cross-core wakeup of a blocked user thread (the IRQ path
  exists but is not yet exercised in that direction).
- TLB shootdown and function-call IPI work using the same pending-bit/SGI
  transport.
- x86 LAPIC IPIs and arm32 AP interrupt routing.
- Splitting the global scheduler lock and cross-core capability/object stress.
  M4a remains blocked.
