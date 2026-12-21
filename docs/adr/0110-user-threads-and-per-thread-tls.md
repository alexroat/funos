# ADR-0110: user threads and per-thread TLS pointer

- Status: Foundation implemented (arm64 thread create/exit, TLS pointer, minimal pthread)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0101, ADR-0102, ADR-0105, ADR-0106

## Context

The kernel had thread objects but user space had exactly one user thread per
process. The POSIX objective requires basic threads and TLS. A second thread
must share the process address space and capabilities, have a distinct TLS
pointer, exit without automatically killing the process, and allow the main
thread to observe completion.

## Decision

- Generic kernel mechanisms (no POSIX policy):
  - `SYSCALL_THREAD_CREATE(entry, user_stack, tls)` creates another user
    thread in the current process and address space. It returns 0 or an error;
    no POSIX thread id or scheduling policy is embedded.
  - `SYSCALL_THREAD_EXIT(status)` terminates only the calling thread. If it was
    the last live thread of the process, the process is marked exited first.
  - `SYSCALL_THREAD_TLS_SET(value)` / `SYSCALL_THREAD_TLS_GET` manage an opaque
    per-thread TLS/thread pointer.
  - A thread-table entry has a per-thread TLS field. On every activation the
    scheduler restores it; arm64 writes TPIDR_EL0, other targets currently use
    a no-op.
  - Additional threads do not own the shared address space; the main/root
    user thread remains the address-space owner so reclaiming a worker kernel
    stack cannot destroy the process tree.
- C bring-up library:
  - a minimal `pthread.h`/implementation with `pthread_create`, `pthread_join`,
    `pthread_self`, `pthread_exit`;
  - up to four static TCB slots and 16 KiB stacks per C image (BSS), avoiding
    a dependency on malloc/mmap;
  - the kernel sets TPIDR_EL0 to the TCB for a new thread; the trampoline reads
    it, invokes the start routine, stores the result and calls thread exit;
  - `pthread_join` polls the user-space done flag with `usleep` rather than
    relying on a kernel thread handle;
  - `_start` installs a main-thread TCB/TLS pointer before `main`.
- Verification: `threadtest` in `posix-shell-smoke` creates a worker, checks
  that `pthread_self()` differs from the main thread, joins and verifies the
  returned result; the process remains alive and the shell continues.

## Current limits

- No kernel thread handles, kernel join, detach or priority API. Join is a
  user-space poll.
- Only one thread may own the address space; if the main thread calls
  `pthread_exit` while workers live, address-space lifetime is not yet safely
  transferred. Main return/exit with live workers terminates the process while
  worker kernel threads may still exist.
- A process exit with live worker threads does not yet kill all of them
  atomically; worker threads are not counted as process waitable objects.
- No thread-directed signals or `pthread_sigmask`; signals remain process-level
  and may be delivered on any selected thread of the process.
- No TLS variable/ELF `__thread` support; only the opaque TLS/thread pointer and
  `pthread_self` are exposed.
- No mutex/condition/once/keys, errno, cancellation or cleanup handlers.
- POSIX service calls from multiple threads of one process are not serialized;
  the shared POSIX reply endpoint is process-level.
- Static thread pool (four) and static stacks in every C image; no dynamic
  stack creation.
- Hardware TLS restore is arm64-only; other targets keep the mechanism but do
  not expose TPIDR equivalent.
- C toolchain remains arm64.

## Evidence

- `threadtest` in `posix-shell-smoke`: worker `pthread_self()` differs from the
  main thread, join returns 0x1234, shell process continues.
- CI: 318.70 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  586,896 bytes; H618 base 419,864 bytes (under 512 KiB); native image
  300,472 bytes.
