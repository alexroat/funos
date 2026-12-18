# ADR-0043: Scheduler lock split (M3.5h)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: replace the global scheduler lock with a thread-table lock and per-CPU
  run-queue/current/tick locks
- Related: ADR-0028 (per-CPU scheduler, transitional global lock), ADR-0042
  (M3.5 reopened), ADR-0036 (cross-core wakeup), ADR-0041 (initial gate review)

## Context

ADR-0028 documented the single `IrqLock<SmpScheduler>` as a deliberate
transitional global scheduler lock. ADR-0042 reopened M3.5 to remove that
temporary lock and to harden concurrent TLB initiation.

## Decision

1. **Split state.** The kernel scheduler now owns:
   - `THREADS: IrqLock<ThreadTable<KERNEL_THREADS>>` for thread metadata
     (state, priority, kind, saved context, stack, entry/arg, address/process
     binding, owner CPU);
   - `RUNQUEUES: [IrqLock<RunQueue>; MAX_CPUS]` for per-CPU ready bitsets,
     round-robin cursors, current thread, idle thread, tick count, and
     need-reschedule state.
   The combined `SmpScheduler` type remains in `funos-kernel-core` for its host
   tests, but the kernel now uses the split `ThreadTable`/`RunQueue` components
   directly.
2. **Lock order.** `KERNEL -> THREADS -> RUNQUEUES[cpu]`. No path takes a
   run-queue lock and then the thread-table lock. `current_thread`, `ticks`,
   and `need_resched` use only the per-CPU run-queue lock; thread metadata
   queries use only `THREADS`.
3. **Thread blocking.** `ThreadTable::block` marks the running thread blocked.
   `block_current_on` holds `THREADS` and the current CPU's `RUNQUEUE` while it
   blocks, saves the context, picks the next frame, and activates it.
4. **Wakeups.** `wake_thread` takes `THREADS`, validates the owner CPU,
   transitions the thread from Blocked to Ready, and enqueues it on the owner
   CPU's `RUNQUEUE` under the documented lock order before kicking the CPU.
5. **Reaping.** The timer/IPI path holds `THREADS`, reads current/idle from
   each `RUNQUEUE` to build exclusions, reclaims one dead thread, and removes it
   from its owner run queue. The thread-table lock prevents a dead thread from
   becoming current on another CPU while it is reclaimed.
6. **Verification.** All existing SMP smokes (scheduler, TLB, IPC, user,
   loader/exec, IRQ/TLB) pass on all four targets at 2/4 vCPUs; host tests cover
   the new `ThreadTable::block` transition.

## Current limits

- `THREADS` is still a global lock: scheduling decisions and state transitions
  serialize on it. It is the documented narrower thread-table lock requested by
  the reopened scope; per-thread metadata locks are not implemented.
- `KERNEL` remains a global process/capability/object lock; its split is the
  next increment (M3.5i).
- Concurrent TLB initiators remain the following increment (M3.5j).

## Verification

- `make test-host`: 96 tests (23 ABI + 73 kernel-core), including the new
  block-only-running test.
- Full SMP suite on arm64/x86_64/x86_32/arm32: `smp-sched`, `smp-tlb`,
  `smp-ipc`, `smp-user`, `smp-exec`, `smp-irq-tlb` at 2/4 vCPUs.
- `make ci`: exit 0 in 116 s, 0 warnings, 96 host tests.
