# ADR-0027: Per-CPU AP timer interrupts and shared GIC/timer path (M3.5c1)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: shared arm64 GICv2/generic-timer code, AP-local timer PPI setup,
  minimal AP vector table, per-CPU timer tick state, and boot evidence
- Related: ADR-0009 (SMP gate), ADR-0026 (AP bring-up), ADR-0012
  (scheduler/timer), and the successor M3.5c2 per-CPU scheduler work

## Context

M3.5b brings arm64 APs online with a private stack and the shared kernel
mapping, but each AP parks in WFE with interrupts masked. A per-CPU scheduler
needs local timer interrupts and an exception path on every CPU. The boot CPU
scheduler already used a GICv2/generic-timer path; that code lived only in the
feature-gated scheduler module.

## Decision

1. **Shared timer module.** A QEMU-virt GICv2 and EL1 generic-timer
   implementation is extracted into `arch/arm64/timer.rs`, compiled in every
   arm64 build. It exposes distributor/CPU-interface setup, local timer start,
   and timer IRQ acknowledgement/rearm. The scheduler module uses the same
   path.
2. **Per-CPU PPI setup.** GICv2 PPI enable/priority/group registers are banked
   per CPU. The boot CPU enables the global distributor and its own timer PPI;
   every AP also calls `init_local_ppi`, `init_cpu_interface`, and
   `start_local_timer` before unmasking IRQ delivery.
3. **AP vectors.** APs install a small 2 KiB-aligned vector table
   (`arm64_ap_vectors`) whose current-EL SPx IRQ entry saves/restores the full
   GPR/FP trap frame and calls a Rust AP IRQ dispatcher. Other vectors park in
   a diagnostic WFE loop. APs do not install or use the EL0/user vector table
   in this increment.
4. **Per-CPU tick state.** `percpu` keeps hardware-id to BootInfo-index
   mapping and per-CPU timer tick counters plus a timer-ready bitmask. Each AP
   prints `capax: cpu N timer ok` after three timer ticks and marks ready. The
   boot CPU waits for success and prints `capax: smp ap_timers=N`.
5. **Scheduler scope.** Only IRQ acknowledge, timer rearm, and tick accounting
   happen on APs. The per-CPU run queues/current-thread scheduler remains the
   next increment; APs still do not run user or kernel scheduler threads.

## Verification

- `make ap-smoke`: arm64 `-smp 2` and `-smp 4` require CPU1..3 `timer ok`,
  `capax: smp online=2/4`, and `capax: smp ap_timers=1/3`.
- `make ap-init-smoke`: initrd/shared-memory/notification/shell still pass with
  two vCPUs while AP1 takes timer interrupts.
- `make sched-smoke` and the full timer/task matrix continue to pass through
  the shared timer module.
- `make ci` remains the gate.

## Deferred

- Per-CPU run queues, current-thread pointers, idle/migration policy, and
  reschedule IPIs (M3.5c2).
- AP scheduler threads and cross-core wakeups.
- x86 LAPIC/timer and arm32 generic timer bring-up.
- TLB shootdown, cross-core capability/object stress, and the M3.5 gate
  review. M4a remains blocked.
