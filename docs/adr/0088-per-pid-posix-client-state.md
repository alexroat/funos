# ADR-0088: per-PID POSIX client state, lazy parent clone and exit cleanup

- Status: Implemented bridge (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0077, ADR-0080, ADR-0081, ADR-0086, ADR-0087

## Context

The POSIX VFS service had one active app fd table and cwd shared by the shell and
all C children. Fork now exposes native PIDs and full capability inheritance,
and the kernel can report a parent PID, but the POSIX service could not identify
clients or give a child an independent fd/cwd state. The user listed this as a
remaining fork limit.

## Decision

- The kernel tracks each process's native `ppid`; `spawn` and `fork` set it.
  `SYSCALL_GETPPID` and C `getppid()` expose it. Kernel still has no POSIX
  policy.
- Every C POSIX request carries the client's native **pid and ppid** in message
  words 12 and 13. Path/data payload is reduced to 40 bytes so the fixed 64-byte
  message keeps all fields.
- The POSIX service keeps up to 16 `Client` records (`pid`, `ppid`, 16 app fds,
  dcwd). On the first POSIX request from an unknown PID it allocates a record,
  clones the parent's fds/cwd if the parent state exists, otherwise starts at
  root with no fds. This lazy clone covers fork, spawn (`u` utilities) and
  fork+exec children: they keep the same PID across exec and therefore the same
  client state.
- App fds share the FS open-file description and offset; a per-FS-fd reference
  count means a child closing its copy does not close the parent's descriptor.
  `close`/process exit only call `FS_CLOSE` when the last reference goes away.
- C `_exit` sends `MSG_POSIX_EXIT` before the kernel exit syscall; the service
  closes that client's fds (decrementing refs) and releases the client record.
- The C shell's external `u` utilities and fork/fork+exec children therefore
  inherit cwd and open fds from their parent. The C shell remains a normal C
  process whose state is created on its first POSIX request.
- The native shell no longer sends global POSIX BEGIN/END resets; the service
  ignores legacy BEGIN/END if received.

## Evidence

- C-shell `forktest` creates `/pdir`, forks, the child chdirs to `/pdir` and
  exits; the parent verifies its own cwd is still the pre-fork directory
  (`capax-fork: cwd-ok`) and removes `/pdir`.
- External utilities after shell `cd` (e.g. `pwd` → `/box`, `ls`, `mkdir`,
  `rmdir`) work with per-process state; all POSIX file/dir/stdin smokes pass.
- `fork`, `exectest`, external argv, waitpid and native services still pass.
- Initrd is 260,096 bytes (H618 262,144-byte limit; 2,048 bytes headroom).
- Full rebuild CI after the kernel/ppid change: 112.32 s, 149 smoke, 0 warnings,
  105 host tests; incremental follow-up: 102.45 s, 149 smoke, 0 warnings.

## Limits

- Clone is **lazy at first POSIX request**, not atomic at fork; if the parent
  changes POSIX state before the child's first request, the child sees the later
  state. Parent/child POSIX operations are not safe concurrently because all
  clients still share one POSIX reply endpoint: do not use POSIX from parent and
  child simultaneously without an external protocol. A true process server with
  per-client reply endpoints/badges is still required.
- 16 client records, 16 app fds; POSIX stdio 0..2 still maps to console
  capabilities rather than per-process fds; no dup `FD_CLOEXEC`, permissions,
  credentials or signals.
- Fork remains arm64-only full-copy without CoW or shared/device mapping copy;
  no process groups/sessions, wait statuses beyond exit, signalled wait status
  or process server. Exec remains initrd-name-only.
