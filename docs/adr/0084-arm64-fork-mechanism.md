# ADR-0084: arm64 fork mechanism and capability inheritance

- Status: Implemented native mechanism (2026-12-18); not a POSIX process server
- Note: ADR-0086 adds native PIDs and full capability-table inheritance and
  layers POSIX `fork`/`waitpid`/`getpid` wrappers over this mechanism. It still
  does not make this a POSIX process server.
- Date: 2026-12-18
- Related: ADR-0011, ADR-0013, ADR-0075, ADR-0080, ADR-0083

## Context

The POSIX base still lacked a way to duplicate a running process. POSIX fork
needs an address-space copy, a continuation of the same user context in the
child, process wait bookkeeping and inheritance of the capabilities the C
runtime uses. The kernel must provide the mechanisms; PIDs, process groups,
signals and POSIX fd tables belong to a user-space personality server. That
server does not exist yet, so this milestone implements a native fork
mechanism and a C wrapper, not a declared POSIX fork.

## Decision

Add `SYSCALL_FORK` (native ABI `0x2a`), implemented for arm64:

- **Address space:** `mmu::clone_current_user_address_space` creates a new
  `UserAddressSpace` and copies every present private user page into freshly
  allocated frames, preserving writable/executable permissions. Shared,
  device, DMA and surface windows are not copied in this bring-up. This is a
  full copy, not copy-on-write.
- **User context:** the saved 816-byte arm64 trap frame is copied to a new
  kernel stack; the child resumes at the same user PC with `x0 = 0`. The
  parent returns a native process handle (the syscall result is set in its
  saved frame).
- **Process/capabilities:** a child process is created, the parent's fixed
  bootstrap slots 1..8 are retained and installed in the child, a process
  handle is attached for the parent, and a child user thread is created from
  the cloned frame. The child receives no non-bootstrap capabilities.
- **C API:** libc exposes `capax_fork()`; it returns 0 in the child and a
  native process handle in the parent. The parent can `capax_wait`/release it.
  This is deliberately not named `fork()` yet: it does not return a POSIX PID.
- **Test:** the C shell has a `forktest` builtin. The child changes a local
  marker to 456, prints `capax-fork: child marker=456` and exits 7. The parent
  verifies its own marker is still 123, waits for status 7, prints
  `capax-fork: parent marker=123 status=7` and releases the handle.

## Evidence

- QEMU C-shell smoke: `capax-fork: child marker=456`,
  `capax-fork: parent marker=123 status=7`, shell continues, exit 0.
- Full rebuild CI after the kernel change: 210.27 s, 0 warnings, 105 host
  tests, 149 smoke OK; incremental follow-up: 73.01 s, 149 smoke, 0 warnings.
  The existing C/POSIX, native, desktop, FS, all-target and H618 check targets
  remain green.

## Limits and next

- arm64 only kernel implementation. The syscall is not exposed by other
  architectures; no cross-target fork smoke exists beyond the arm64 C shell.
- The result is a native process handle, not a POSIX PID; no `waitpid`, process
  groups, sessions, `fork` error/`errno` conventions, or signals.
- Only bootstrap capability slots 1..8 are inherited; arbitrary user-created
  capabilities are not copied. The active POSIX fd table/cwd/argv state lives
  in the separate POSIX service and is shared, not forked. Shared/DMA/device
  mappings are not copied; no copy-on-write.
- No `exec` with argv/POSIX process image replacement, no per-process fd table,
  no per-process cwd, no thread/TLS cloning beyond the forking user thread.
- Next: turn the POSIX service into a process server (per-process fd/cwd/stdio
  and PID handles), then wire fork/exec/wait/signal policy in user space on top
  of this mechanism; add CoW or shared-page handling for real workloads.
