# ADR-0036: Cross-core notification wakeup and locking inventory (M3.5f2b)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: cross-core blocked-thread wakeup on arm64, lock/ordering inventory,
  and concurrent reference-count verification
- Related: ADR-0009 (SMP gate), ADR-0028 (per-CPU scheduler), ADR-0034
  (cross-core TLB shootdown), ADR-0035 (arm32 per-CPU IRQ stacks)

## Context

The SMP gate requires cross-core IPC and wakeups, concurrency-safe
capability/object reference counts, and documented locking. The existing
`smp-sched-smoke` verifies per-CPU scheduling, IPIs, and TLB shootdowns, but
not a thread that is blocked on an IPC object and woken by another CPU.

## Decision

1. **Arm64 blocking path.** A user thread on CPU0 creates a notification and
   calls the native notification-wait syscall with `block=true`. The syscall
   registers the thread on the notification's wait queue and returns the
   internal blocked sentinel; the trap handler stores `WouldBlock` in the user
   frame and calls `block_current`.
2. **Cross-core signal.** A kernel worker pinned to CPU1 observes the user
   thread's scheduler state as `Blocked`, then signals the last-created
   notification through a test-only kernel helper. The signal removes the
   waiter and calls `wake_thread`, which makes the thread ready on CPU0 and
   kicks CPU0 with a reschedule IPI.
3. **Wakeup verification.** CPU0 resumes the blocked user thread. The payload
   retries the wait, observes the notification bit, prints
   `capax-user: smp ipc ok`, and exits with code 42. `make smp-ipc-smoke` runs
   this with 2 and 4 vCPUs and requires:
   `capax: smp ipc signal cpu=1` -> `capax-user: smp ipc ok` ->
   `capax: task exit code=42`.
4. **Locking inventory.** `docs/locking.md` records the lock types, the
   `KERNEL -> SCHEDULER` ordering, leaf locks (`CONSOLE_LOCK`,
   `FRAME_ALLOCATOR`, `tlb::LOCK`), the rule that the scheduler is not held
   across console or user teardown, and the fact that `KERNEL`/`SCHEDULER` are
   still transitional global locks.
5. **Reference counts.** `RefCount` remains atomic. Object-table and
   capability-table retain/release operations are serialized by `KERNEL`, and
   host tests cover round-trip, concurrent adds/releases, and a concurrent
   last-release race with exactly one winner.
6. **Documentation fix.** `wake_thread` now documents that it kicks the target
   CPU with a reschedule IPI rather than waiting for a timer tick.

## Limitations

- Blocking waits are arm64-first; other targets retain the nonblocking M3
  syscall behavior.
- The wakeup test signals the notification from a kernel test worker, not from
  a second user process. It verifies a real notification object and the
  cross-core blocked-thread wakeup path, not a two-process IPC exchange.
- `KERNEL` and `SCHEDULER` remain global locks.

## Verification

- `make smp-ipc-smoke`: arm64, 2/4 vCPUs, signal-on-CPU1 -> wake/user-ok ->
  exit 42.
- `make test-host`: 95 tests (23 ABI + 72 kernel-core), including the new
  concurrent last-release test.
- `make ci`: exit 0 in 95 s, no warnings.

## Remaining gate work

- Scheduler lock split.
- Per-AP x86 TSS/user-mode scheduling and cross-target blocking IPC.
- Parallel loader/exec/exit and final IRQ/TLB stress. M4a remains blocked.
