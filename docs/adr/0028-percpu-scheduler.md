# ADR-0028: Per-CPU scheduler and current-thread state (M3.5c2)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: global thread table + per-CPU run queues/current threads, owner CPU
  pinning, AP idle/worker scheduling, and documented scheduler locking
- Related: ADR-0009 (SMP gate), ADR-0026 (AP bring-up), ADR-0027 (AP
  timer/IRQ), ADR-0012 (scheduler/timer)

## Context

M3.5c1 gives APs timer interrupts, but the scheduler still held a single
`RunQueue`/current thread and ran only on CPU0. APs could acknowledge ticks but
never selected a thread. The SMP gate requires per-CPU run queues, current
threads, and APs that execute real threads.

## Decision

1. **Scheduler split.** `funos_kernel_core::smp_sched::SmpScheduler<N, C>`
   owns one global `ThreadTable<N>` and `C` independent `RunQueue`s. Each
   thread records an owner CPU. `reserve_on`/`publish_on` publish to a CPU's
   ready queue; `wake` enqueues back on the owner CPU; `block_current`,
   `preempt`, `tick`, and `reclaim_one_dead` are per-CPU aware. The reclaimer
   excludes every CPU's current and idle thread before freeing a thread.
2. **Pinning, no migration.** A thread is pinned to the CPU that created it in
   this increment. Existing user/kernel test threads are created on CPU0, so
   their behavior is unchanged. Worker threads can be created explicitly on
   APs. Wakeups on an idle target CPU are noticed at its next timer tick; an
   IPI wakeup is still pending.
3. **Kernel entry points.** The kernel uses `SmpScheduler<64, MAX_CPUS>` and
   derives the executing CPU from `percpu::current_index` (MPIDR/APIC hardware
   id matched to BootInfo). Timer, block, terminate, start, and thread-start
   paths are CPU-parameterized. In scheduler-enabled arm64 builds each AP
   creates an idle thread and enters `start_cpu(index)`, so its local timer IRQ
   drives its own scheduler. Non-scheduler builds keep APs timer-only.
4. **Locking.** The current implementation wraps the whole `SmpScheduler` in
   one `IrqLock`. It is taken with local interrupts disabled and never across
   context activation or resource release; object-lock callers may call
   `wake_thread` while holding their lock, and the scheduler does not call back
   into object/process locks. This is a deliberate **transitional global
   scheduler lock**: per-CPU state exists and APs run real threads, but
   scheduling decisions serialize across CPUs until the metadata/runqueue lock
   split and IPI wakeups land.
5. **Verification smoke.** `smp-sched-smoke` creates a worker pinned to every
   online AP and a CPU0 waiter. Workers print `funos: cpu N sched worker`; the
   waiter prints `funos: smp sched ok`. It runs arm64 with `-smp 2` and `-smp 4`
   and is part of CI.

## Verification

- Host tests cover independent per-CPU currents, owner-CPU wakeups, per-CPU
  round-robin queues, and reclamation excluding current/idle on every CPU.
- `make smp-sched-smoke` passes with 2 and 4 vCPUs; `make ap-init-smoke` still
  runs init/shared-memory/notification/shell while APs schedule idle threads.
- Existing scheduler/task/timer smokes pass with the new state split.

## Deferred

- Reschedule/IPI wakeup of an idle target CPU; cross-core wakeup latency is
  currently bounded by the target's timer tick.
- Thread migration/load balancing and per-CPU thread-object lock splitting to
  remove the global scheduler lock.
- x86 LAPIC/APIC and arm32 AP bring-up.
- TLB shootdown, parallel loader/exec/exit stress, and the M3.5 gate review.
  M4a remains blocked.

## M3.5 closure scope note (2026-12-18)

The transitional global scheduler lock described here is accepted for M3.5
closure under ADR-0041. The metadata/runqueue lock split is deferred to
post-gate performance work. Target APs still run per-CPU schedulers and the
global lock is documented and stress-tested; the stricter no-global-lock
criterion is not enforced by the explicit M3.5 goal.
