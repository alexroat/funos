# ADR-0024: Blocking endpoint, notification, and process waits (M3.2c3b)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: blocking registration/wakeup for endpoint send/recv, notification wait,
  and process wait; blocked-syscall trap-frame handoff
- Related: ADR-0012/0015 (scheduler/IPC), ADR-0017 (user-pointer IPC),
  ADR-0020 (process objects/wait), ADR-0021 (runtime/shell), ADR-0023 (shared
  memory)

## Context

Endpoint/notification/process waits returned `WouldBlock` immediately, so the
shell, init, and console service had to spin. The host IPC models already had
fixed wait queues and scheduler wake helpers, but the kernel did not exercise
them from user syscalls.

## Decision

1. **Flags on existing syscalls.** The existing syscall numbers stay stable.
   The previously unused argument carries a block flag (`bit 0`):
   endpoint send/recv arg2, notification wait arg3, process wait arg1.
   `block=0` preserves the old nonblocking behaviour.
2. **Registration and wakeup.** On `WouldBlock` with `block=1`, the kernel
   registers the current thread on the object's fixed wait queue and returns
   an internal `SYSCALL_BLOCKED` outcome. Endpoint send wakes one receiver;
   endpoint recv wakes one sender; notification signal wakes all notification
   waiters; process exit wakes all process waiters.
3. **Trap-frame blocking.** Each architecture syscall dispatcher recognizes the
   internal sentinel, writes `Error::WouldBlock` into the saved user result
   register, and calls `sched::block_current(frame)`. The scheduler marks the
   thread Blocked, records the current trap frame, activates the next thread,
   and returns that thread's frame. A wake makes the blocked thread ready; it
   resumes in user mode with `WouldBlock` and the runtime reissues the syscall.
   This is a block-then-retry contract, not a transparent restart in the
   kernel.
4. **Runtime retry.** The native runtime adds `endpoint_send_blocking`,
   `endpoint_recv_blocking`, `wait_blocking`, and `notification_wait`; they
   loop on `WouldBlock`. The shell uses blocking endpoint I/O and process wait;
   init uses blocking process/notification waits. The console service keeps
   nonblocking endpoint operations because it must also poll serial input.
5. **Locking.** Object operations hold the object/state lock while registering
   the current thread and waking peers. The M3 single-core syscall path runs
   with interrupts disabled, preventing a lost wake between registration and
   the scheduler switch. The object lock→scheduler lock ordering is accepted
   for M3 and must be revisited for SMP.
6. **Scope.** Blocking waits are arm64-first; other targets ignore the block
   flag and remain nonblocking while still compiling/booting. Timeouts, reply
   ordering, priority inheritance, and a non-polling serial input path are
   deferred.

## Verification

- `make init-smoke` runs a notifier child that signals a notification while
  init blocks in `notification_wait`; init verifies bits `0b101` and the
  child's exit 7.
- The shell uses blocking endpoint send/recv and blocking child waits;
  `shell-smoke` and `exec-smoke` continue to pass through real QEMU serial
  input. No wait-queue deadlock or lost wake was observed.
- All other target builds fail over to nonblocking behaviour and their smokes
  still pass; `make ci` is green.

## Consequences

- The shell/init no longer busy-spin while waiting for input, endpoint capacity,
  a child exit, or a notification. The console service still polls serial
  because the M3 notification set has no serial-input event source.
- Blocking semantics are explicit and retry-based; user runtimes loop on
  `WouldBlock`. A later ABI can add timeout arguments or a direct-restart
  continuation without changing object wait queues.
