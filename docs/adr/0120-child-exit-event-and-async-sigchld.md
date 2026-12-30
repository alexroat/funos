# ADR-0120: generic child-exit process event and async SIGCHLD

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0102, ADR-0105, ADR-0106, ADR-0110

## Context

POSIX SIGCHLD could only be observed when the process server happened to poll
child process handles (for example inside waitpid). There was no asynchronous
notification. The kernel already tracks the native parent id of each process
and provides the opaque per-process upcall mechanism; the POSIX signal
disposition must remain user-space policy.

## Decision

- Reserved one generic upcall event bit (`1 << 31`) for process lifecycle
  events. Signals 1..31 occupy bits 0..30; signal number 32 is now rejected by
  libc/server validation.
- Kernel behavior:
  - when a process transitions to exited, find the active native parent by
    `ppid` and set the child-exit event bit on the parent through a new
    `upcall::signal_event` helper;
  - only wake a blocked parent when its upcall vector is armed;
  - process lifecycle event bits are not maskable by POSIX signal masks.
- POSIX C library mapping:
  - event bit is mapped to SIGCHLD in `capax_signal_dispatch`;
  - SIGCHLD waits for the parent's POSIX signal mask; if blocked, it remains
    pending locally and is delivered when `sigprocmask` unblocks it;
  - normal SIGCHLD disposition/action lookup still comes from the process
    server; default SIGCHLD remains ignore;
  - no status is carried by the event; waitpid still reaps status through the
    process server.
- Validation: `sigchldtest` installs a SIGCHLD handler, forks a child that
  exits 7, does not wait first, polls with usleep, observes the handler
  asynchronously, then waitpid returns the child status 7.
- Kernel remains free of POSIX policy: it emits a generic child-exit event;
  only the C POSIX personality assigns it SIGCHLD semantics.

## Current limits

- Signal 32 is reserved/unavailable.
- One event bit coalesces multiple child exits; handler must reap with waitpid.
- No siginfo/child pid/status in the event.
- Handler dispatch while a POSIX RPC is pending remains unsafe/reentrancy-limited.
- No SIGCHLD for thread exits (only process exit).
- No SIGCHLD stop/continue events or SA_NOCLDSTOP semantics.
- Signal masks remain process-wide, not per-thread.
- No kernel event queue; repeated events with the bit pending coalesce.
- Kernel process parent lookup is by native ppid, not POSIX PID/process groups.

## Verification

- `sigchldtest` passes in `posix-shell-smoke`; all existing process, signal,
  socket, thread, filesystem and all-target tests remain green.

## Evidence

- `sigchldtest` in `posix-shell-smoke`: handler runs while parent only
  usleeps; child exit 7 reaped afterwards.
- CI: 283.13 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  623,784 bytes; H618 base 440,368 bytes; native image 300,472 bytes.
