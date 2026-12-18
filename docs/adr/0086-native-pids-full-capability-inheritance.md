# ADR-0086: native process IDs, full capability inheritance and POSIX fork/waitpid wrappers

- Status: Implemented mechanism + C-library layer (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0013, ADR-0075, ADR-0084

## Context

ADR-0084 gave the kernel an arm64 fork mechanism but left two explicit limits:
the parent received only a native process handle rather than a PID, and the
child inherited only bootstrap capability slots. The user asked whether POSIX
PIDs should map 1:1 to native process ids and asked for the limits to be
resolved. In a design where POSIX policy belongs in user space, the kernel must
not implement POSIX PID semantics. The simplest sound model is:

- the kernel exposes a stable native process id and a way to query it from a
  process handle;
- the POSIX personality chooses an identity mapping (POSIX PID == native pid);
- capability creation/duplication is inherited uniformly by fork, not through a
  special four/five-slot bootstrap shortcut.

This round implements those kernel mechanisms and a POSIX-shaped C-library
layer; a full multi-client POSIX process server remains future work.

## Implementation

- **Native PID:** each process slot gets a monotonic native `pid` when created.
  `SYSCALL_GETPID` returns the caller's native pid (via the current process),
  and `SYSCALL_PROCESS_PID(handle)` resolves a process handle to its native pid.
  The kernel never treats this value as a POSIX PID.
- **Full capability inheritance:** the capability table supports
  `clone_for_fork`, which retains every referenced object and copies slot
  generations, rights and badges; the child table is replaced with the clone.
  This replaces the previous bootstrap-only inheritance. The process fork path
  uses this clone before creating the child thread.
- **POSIX C layer:** libc provides `pid_t`, `fork()`, `getpid()` and
  `waitpid(pid, &status, options)`. `fork()` invokes the native fork; the parent
  converts the child handle to its native pid and records a per-process child
  table entry; the child clears the inherited child table and returns 0.
  `waitpid()` waits (blocking or `WNOHANG`) on the recorded native handle,
  releases it and encodes a POSIX-like `(exit_code << 8)` status.
  `getpid()` returns the native pid unchanged, implementing the 1:1 mapping.
- **Shell test:** `forktest` now uses `fork()`, `getpid()` and `waitpid()`
  rather than the native handle API. It verifies a distinct parent/child PID,
  marker isolation and exit status 7.

## Evidence

- C-shell QEMU smoke: `forktest` prints
  `funos-fork: child marker=456` and
  `funos-fork: parent marker=123 status=7`, then the shell continues and exits
  0. All existing C/POSIX, external utility, argv, FS, desktop, all-target and
  H618 checks remain green.
- Full rebuild CI after the kernel change: 205.14 s, 149 smoke, 0 warnings,
  105 host tests. Incremental follow-up: 67.23 s, 149 smoke, 0 warnings.

## Remaining limits (honest)

- PID policy is a **libc-library child table** in this bridge, not yet a
  user-space process server. The 1:1 mapping is therefore local policy, not an
  authoritative printable PID namespace; no `getppid`, process groups,
  sessions, `waitpid` options beyond `WNOHANG`, stopped/continued status or
  signals.
- Fork is still arm64-only; address-space copy is full-copy (no CoW); shared/
  device/DMA/surface mappings are not carried; the POSIX service fd/cwd table is
  still shared, not forked. Full capability inheritance does not by itself make
  file descriptors per-process.
- `exec` with argv, signal delivery, sockets, POSIX threads/timers and `/dev`
  remain. A real process server (per-process fd/cwd/stdio, process groups,
  signals, wait policy) is the next architectural step; it can retain the 1:1
  PID-to-native mapping.
