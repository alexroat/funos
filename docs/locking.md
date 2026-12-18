# Locking and concurrency inventory

This document records the locks used by the M3.5 SMP kernel, their ordering
rules, and the current transitional limits. It is part of the M3.5 gate's
"documented locking" requirement.

## Lock types

- `IrqLock<T>` (`crates/kernel/src/sync.rs`) disables local interrupts, then
  takes a spinlock. It is required for any lock that can also be taken from an
  interrupt handler on the same CPU.
- `SpinLock<T>` (`crates/kernel-core/src/sync.rs`) is the underlying
  cross-CPU mutual exclusion primitive. It provides no interrupt discipline of
  its own.
- The lock order below must be respected by every path. Locks must not be held
  across operations that can block or return to user mode.

## Lock inventory

| Lock | Kind | Protects | Notes |
| --- | --- | --- | --- |
| `KERNEL` | `IrqLock<Option<KernelState>>` | Process table, capability tables, object table, endpoints, notifications, shared-memory records, process waiters | Global transitional lock. Syscalls and process helpers take it. It may call `wake_thread`, which takes `THREADS` and then the target `RUNQUEUES[cpu]`. |
| `THREADS` | `IrqLock<ThreadTable<64>>` | Thread metadata: state, priority, kind, context, stack, entry/arg, address-space/process binding, owner CPU | Narrower global thread-table lock. May be followed only by a per-CPU run-queue lock. |
| `RUNQUEUES[cpu]` | `IrqLock<RunQueue>` | Per-CPU ready queues, round-robin cursors, current thread, idle thread, ticks, need-resched | Per-CPU lock. Taken only after `THREADS` when both are required. Never followed by `THREADS` or `KERNEL`. |
| `CONSOLE_LOCK` | `IrqLock<()>` | Serial console output | Leaf lock. Used from thread and interrupt context. |
| `FRAME_ALLOCATOR` | `IrqLock<FrameAllocator>` | Physical frame free list | Leaf lock. Frame zeroing happens after the allocator lock is released; reclaim frees frames under it. |
| `tlb::LOCK` | `SpinLock<()>` | One in-flight TLB shootdown request | Independent of `SCHEDULER`: the timer hook performs shootdowns before `preempt`/`activate`. Target CPUs never take it. Waiters poll pending TLB IPIs while spinning. |
| `PENDING` | `PendingIpis` atomics | Pending IPI bits per CPU/kind | Lock-free. |
| Per-CPU state | Atomics / banked registers | Online/timer state, IRQ stacks, current hardware id | No shared lock. |
| x86 TSS/GDT | Per-CPU static data | TSS descriptors, ESP0/RSP0, IST1, TSS selector in TR | One TSS per CPU; BSP builds descriptors before SIPI; APs load their own TR. |

## Ordering

The valid nesting orders are:

```
KERNEL -> THREADS -> RUNQUEUES[cpu]
KERNEL -> (leaf locks, when not returning to user or faulting)
THREADS -> RUNQUEUES[cpu]
RUNQUEUES[cpu] alone for current/ticks queries
FRAME_ALLOCATOR / CONSOLE_LOCK / tlb::LOCK: leaves, never ordered against KERNEL
```

Rules in force:

1. `KERNEL` may call `wake_thread`, which takes `THREADS`, then the owner
   CPU's `RUNQUEUES[cpu]`, before kicking the CPU. No path takes `KERNEL` while
   holding `THREADS` or a run-queue lock.
2. Process teardown drops `KERNEL` before destroying an address space, so
   frame-free paths do not nest `KERNEL -> FRAME_ALLOCATOR`.
3. No scheduling path prints while `THREADS` or a run-queue lock is held.
   Debug/evidence prints happen after releasing the scheduler locks.
4. The TLB shootdown lock is never taken while `THREADS` or a run-queue lock is
   held. The local test hook runs after the timer tick but before
   `preempt`/`activate`, while the target address space is still active. Target
   handlers are lock-free with respect to the scheduler and process locks.
5. IRQ handlers run with the `IrqLock` discipline for `THREADS`,
   `RUNQUEUES[cpu]`, and `CONSOLE_LOCK`; other kernel locks are not taken from
   IRQ context.
6. On arm32 the IRQ handler runs in IRQ mode on a per-CPU IRQ stack
   (ADR-0035), so concurrent handlers cannot corrupt one another's stacks.
7. `RefCount` (`crates/kernel-core/src/object.rs`) is atomic and supplies the
   last-release signal used by object slots. Retain/release of object-table
   entries is serialized by `KERNEL`; capability lookup/duplicate/revoke and
   process-table mutations are likewise under `KERNEL`. Host tests exercise
   concurrent adds/releases and a concurrent last-release race.

## Transitional limits

`KERNEL` remains a global process/capability/object lock. `THREADS` is a
narrower global thread-table lock; per-CPU run-queue state is now protected by
per-CPU locks. Scheduling decisions still serialize on `THREADS`; this is the
approved narrower thread-table lock, not a per-thread metadata lock. The
process/capability/object split is the next reopened-gate increment (M3.5i),
followed by concurrent TLB hardening (M3.5j).

The TLB stress uses CPU0 as a single initiator. The global shootdown lock's
multi-initiator polling path is a post-gate hardening item; the lock still
serializes requests and target CPUs are lock-free with respect to it. These
limits were reviewed and accepted at M3.5 gate closure (ADR-0041).

## Evidence

- Host tests: 96 total, including `refcount_roundtrip`,
  `concurrent_adds_and_releases`, `concurrent_last_release_has_one_winner`, and
  the new block-only-running thread-state test.
- Kernel stress: `make smp-sched-smoke`, `make smp-tlb-smoke`,
  `make smp-ipc-smoke` (all-target cross-core notification wakeup), and the
  `ap-smoke`/`task-*` matrices.
