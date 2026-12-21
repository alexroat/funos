# ADR-0104: process-handle delegation and POSIX process server foundation

- Status: Implemented foundation (POSIX process server, single-threaded polling)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0086, ADR-0101, ADR-0102

## Context

ADR-0101 requires POSIX PIDs, the process graph and wait state to be owned
by the POSIX personality/process module, not by libc or by native process ids.
The kernel's process object exists, but process capabilities are intentionally
not transferable and the creator handle has no TRANSFER right. The C bring-up
libc currently keeps a child-handle table and treats native kernel process ids
as POSIX PIDs.

## Decision

- Generic kernel mechanism: allow an authorised process to delegate a child
  process handle to another capability endpoint.
  - Process handles remain capability-controlled.
  - Process creator handles gain the existing `TRANSFER` and `SIGNAL` rights;
    process objects become transferable (they were previously rejected by the
    generic endpoint-send-cap path). `SIGNAL` permits the generic upcall-signal
    mechanism (ADR-0105), not POSIX signal policy.
  - No POSIX PID, wait policy, credential or process-group semantics is added
    to the kernel.
- POSIX process server (logical module in the co-located personality service):
  - owns a POSIX PID namespace and process records (native pid, POSIX pid,
    parent, child handle, exited/status, pending wait);
  - assigns POSIX PIDs independent of native ids;
  - receives the child handle from the parent with `MSG_POSIX_FORK_CHILD`;
  - responds to `MSG_POSIX_GETPID` with POSIX pid/ppid;
  - implements `MSG_POSIX_WAIT` by non-blocking wait polling on owned child
    handles and replying to the parent when the child exits (or immediately for
    WNOHANG);
  - the event loop blocks on POSIX requests when there are no pending waits and
    polls non-blockingly while at least one parent is waiting. This is a
    temporary single-threaded design; a generic wait-any/user-thread mechanism
    may replace the polling later;
  - `MSG_POSIX_EXIT` releases fd/cwd/reply state but retains a forked child's
    process record and handle until the parent reaps it.
- C bring-up libc:
  - no local child-handle table; `fork()` delegates the handle, `getpid()` and
    `getppid()` use cached POSIX values fetched from the process server,
    `waitpid()` sends a wait request and blocks on the reply;
  - message client ids remain native process/thread identifiers for routing;
    they are not POSIX PIDs.
- Native and C programs that do not use POSIX continue to work through the
  native kernel process mechanisms.

## Current limits

- Process groups/sessions, credentials, signal dispositions, `exec` state
  notifications, orphan/reparent handling, PID reuse and multi-threaded
  processes are not implemented.
- The process server busy-polls only while a wait is pending; no generic
  wait-any mechanism exists yet.
- A child's fd/cwd state is still cloned lazily from its parent on the child's
  first POSIX request; the process record/handle is created at fork.
- POSIX PIDs may be reclaimed only through the simple record table; no PID
  cycling policy.
- No kernel-enforced per-process quotas yet.

## Verification target

- C `getpid` returns a process-server-assigned POSIX PID, not a native kernel id.
- C `fork` transfers the child handle; `waitpid` observes exit status through
  the process server; existing C shell `forktest`, `exectest`, `shmemtest`,
  utilities and `perfquick` remain green.
- `make ci` green on all targets.

## Evidence

- Kernel process handles are transferable only through capability transfer;
  process creator rights include TRANSFER and SIGNAL; no POSIX policy is added.
- C `fork`, `getpid`/`getppid` and `waitpid` route through the process server;
  C shell tests `shmemtest`, `exectest`, `forktest` (including child
  `getppid() == parent getpid()`), file I/O and `perfquick` pass.
- POSIX PIDs are allocated by the process server; native ids remain internal
  message routing.
- CI: 328.99 s, 158 smoke OK, 0 warnings, 105 host tests. Full QEMU initrd
  517,120 bytes; H618 base 391,048 bytes; native image 296,376 bytes.
