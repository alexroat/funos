# ADR-0039: Cross-target blocking IPC and arm32 SVC blocking frame (M3.5f2e)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: blocking waits on all four targets, arm32 SVC trap-frame repair,
  all-target cross-core notification wakeup smoke
- Related: ADR-0009 (SMP gate), ADR-0015 (native IPC), ADR-0024 (blocking IPC),
  ADR-0028 (per-CPU scheduler), ADR-0036 (cross-core notification wakeup)

## Context

The M3.5 gate requires cross-core IPC and wakeups. Through M3.5f2b the native
blocking wait path was arm64-first: `syscall::blocking_requested` ignored the
block flag on the other targets. x86_64/x86_32 trap handlers already converted
`SYSCALL_BLOCKED` into `WouldBlock` and called `block_current`, but the arm32
SVC handler only wrote `WouldBlock` and returned to user. The arm32 SVC frame
also saved only r0-r12/LR, not the full scheduler `TrapFrame`, so it could not
be resumed after another CPU woke the thread.

## Decision

1. **Enable blocking on all targets.** `syscall::blocking_requested` honors the
   native block flag on all four targets. The trap handlers convert
   `SYSCALL_BLOCKED` to `WouldBlock` in the saved user frame and block the
   current thread.
2. **arm32 full SVC frame.** The SVC handler now builds the full 80-byte
   scheduler `TrapFrame` on the thread's SVC stack: r0-r12, LR_svc/PC, SPSR,
   SP_svc, USR SP/LR, and the pad word. It briefly switches to USR mode with
   interrupts masked to read the banked USR SP/LR. Non-blocking syscalls branch
   through `arm32_restore_frame`; a blocking syscall passes the full frame to
   `block_current` and switches to the next frame with `sched_switch_to_frame`.
3. **Shared test worker.** The cross-core notification signal worker moved to
   `sched::smp_ipc_worker` so all targets use the same blocked-state check,
   signal, wake, and reschedule-IPI path.
4. **Per-target notification payloads.** x86_64, x86_32, and arm32 gain native
   notification-wait payloads using their normal interrupt syscall ABI. The
   payload creates a notification, blocks in the wait syscall, retries after
   `WouldBlock`, verifies the signal bit, prints `funos-user: smp ipc ok`, and
   exits 42. Payload bounds are selected per `smp-ipc-smoke`.
5. **All-target smoke.** `make smp-ipc-smoke` now runs on arm64, x86_64, x86_32,
   and arm32 with 2 and 4 vCPUs. It requires the CPU1 worker marker ->
   user-ok -> exit-42 sequence.

## Limitations

- The wakeup source is still a kernel test worker; a second user process
  signaling across cores is not yet exercised.
- The test covers notification wait, not cross-core endpoint send/receive
  blocking.
- `KERNEL` and `SCHEDULER` remain global locks.

## Verification

- `make smp-ipc-smoke`: all four targets, 2/4 vCPUs.
- arm32 `task-smoke`, `task-timer-smoke`, `task-multi-smoke`,
  `task-stress-smoke`, and `task-guard-smoke` remain green after the SVC frame
  change.
- `make ci`: exit 0 in 39 s, 95 host tests, no warnings.

## Remaining gate work

- Scheduler lock split.
- Final IRQ/TLB stress and gate review. M4a remains blocked.
