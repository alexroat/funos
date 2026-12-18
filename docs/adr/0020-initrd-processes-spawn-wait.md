# ADR-0020: Initrd archive, process lifecycle, and spawn/wait capabilities (M3.3b2a)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: named initrd images, process exit status, `Process` object
  capability, spawn from the initrd, and nonblocking wait
- Related: ADR-0013/0016 (handles/process objects), ADR-0015 (IPC),
  ADR-0018 (static ELF/initrd handoff), ADR-0019 (address-space teardown)

## Context

M3.3a loaded one anonymous init ELF from the boot module and M3.3b1 made its
address space reclaimable. M3 still needs a way for that init process to start
named children, observe/collect their exit status, and release child process
objects without exposing raw process/thread ids in the syscall ABI.

## Decision

1. **Initrd archive.** The boot module is a read-only archive with magic
   `CAPXIRD1`, version 1, entry count, and 24-byte entries
   (`name[16]`, little-endian `offset`, `size`) followed by file bytes. The
   host-tested parser rejects bad magic/version, truncated tables, out-of-range
   files, and empty names. `tools/make_initrd.py` packages `init` and `child`
   ELFs; the arm64 init path finds the `init` entry.
2. **Process lifecycle.** The host-tested process table records `Running`/
   `Exited` state and a 32-bit exit code. User exit records the code; user
   fault termination records 139. A process can exit once; `wait` returns
   `WouldBlock` until then (nonblocking polling for now).
3. **Process object capability.** `ObjectKind::Process` names a process-table
   slot. Spawn creates the child process object and installs one capability in
   the parent with `WAIT|DUPLICATE|MANAGE` rights. `SYS_SPAWN(name_ptr,
   name_len)` loads a named static ELF, creates process + private address space
   + user thread, and returns the process handle. `SYS_WAIT(handle)` returns the
   child exit status or `WouldBlock`; no raw process id crosses the ABI.
4. **Lifetime.** While a parent-held `Process` capability exists, an exited
   child remains a zombie so `wait` can observe its status. Revoking the last
   process capability destroys an exited process slot. If the parent revokes
   while the child is running, the object is released and the slot is reclaimed
   at child exit. The address space remains owned by the thread and is freed by
   the reaper after switch (ADR-0019).
5. **Verification.** The kernel process self-test creates a parent/child pair,
   attaches a `Process` object, observes `WouldBlock` while running, records
   exit 7, observes `Ok(7)`, revokes the handle, and checks that the child slot
   is reclaimed. `capax: process self-test ok` is required by task-smoke,
   task-ipc-smoke, and init-smoke. The arm64 initrd contains `init` and `child`;
   init spawns `child`, prints its status 7, revokes, and exits 42.

## Deferred

- `exec` (replace the current image while preserving process identity) and
  address-space ownership on the process rather than the thread.
- Init capabilities/manifest and service restart policy.
- Blocking `wait` on a process object; current wait polls with `WouldBlock`.
- User-space console service, minimal native runtime, and serial shell
  (M3.3b3/M3.4).
- Parent-caps destruction cleanup for any process handles held by that parent
  still needs a callback sweep; current revoke path handles the normal
  wait-then-revoke case.

## Consequences

- Named child images can be started from the initrd with capability-mediated
  wait/exit-status collection, and process slots are recycled in the normal
  wait/revoke path.
- The ABI remains opaque: process ids are internal object payloads.
- `spawn` currently supports only the arm64 static ELF loader; other targets
  compile with the syscall returning `InvalidArgument`/`NotFound` until their
  loaders exist.
