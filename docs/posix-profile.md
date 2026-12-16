# POSIX profile and conformance

**Status: not yet declared. No POSIX interface is implemented or claimed as of
the M1 baseline (2026-12-16).** This document records the planned baseline and
the rules for turning it into a testable profile. It must not be read as a
compatibility claim.

## Planned baseline

- POSIX.1-2017 (Base Definitions and System Interfaces), tracking
  POSIX.1-2024 where practical.
- POSIX Threads and POSIX sockets are required.
- Required optional features and explicit omissions will be selected and listed
  in this file at M6, with a conformance matrix naming every mandatory
  interface in the declared profile. The profile will prefer a smaller,
  fully implemented and tested surface over a broad, unverified one.
- POSIX is an optional user-space layer over native funos services. The kernel
  never implements POSIX paths, file descriptors, PIDs, UIDs, signals, sockets,
  or errno. Binary Linux compatibility and the Linux syscall ABI are parked
  (ADR-0007).

## Required functional areas (planning checklist)

These are areas that must be addressed by the profile; the precise interface
list is part of the M6 profile declaration.

| Area | Planned coverage / dependency |
| --- | --- |
| Processes | `fork`, `execve`, `exit`, `wait`/`waitpid`, process groups/sessions, credentials (real/effective/saved UIDs/GIDs, umask), environment, cwd, resource limits, wait statuses. Requires address-space clone/CoW, exec into a new address space, and a process/personality server. |
| Files/VFS front end | Path resolution, root/mount points, `stat`, permissions, hard links, symlinks, atomic rename, unlink, directories, file descriptors, shared offsets across fork/dup, `dup`/`dup2`, `O_CLOEXEC`, pipes/FIFOs, basic file locking. Requires the native storage service and POSIX VFS server. |
| Signals | `sigaction`, masks, delivery to running/blocked threads, stop/continue, default actions, `SIGCHLD`, `SIGPIPE`, fault-to-signal mapping (`SIGSEGV`/`SIGBUS`/`SIGFPE`/`SIGILL`), async-signal-safe behavior, restartable calls per the declared profile. |
| Threads | `pthread_create`/`join`/`detach`, TLS per thread, errno per thread, mutexes, condition variables, rwlocks, barriers, thread-specific data, cancellation/cleanup, thread signal masks, scheduling-policy subset. |
| Memory | `mmap`/`munmap`/`mprotect`, `brk`, shared anonymous mappings, file-backed mappings, guard pages, strict isolation. |
| I/O and timers | Clocks, `nanosleep`, POSIX timers, `sigwait`, `select`/`poll`, non-blocking descriptors, timeouts, pipe/socket readiness. |
| Sockets | `AF_INET` and `AF_INET6` over the native network service, `AF_UNIX` local sockets, socket/bind/listen/accept/connect/send/recv/shutdown, `getsockopt`/`setsockopt`, resolver/`getaddrinfo`, blocking and non-blocking modes. No second network stack in the POSIX layer. |
| C library | Required libc surface, stdio, malloc/free, strings, C/POSIX locale, errno, `setjmp`/`longjmp`, pthread and signal glue, exact C ABI and headers, documented sysroot and `funos-cc`. |
| Shell/utilities | A POSIX shell and a small set of permissively licensed utilities for scripts, redirection, fork/exec, pipes, and interactive job control/terminal semantics. |

## Conformance method

- The profile will be an explicit list, not "POSIX-like". Every mandatory
  interface in it gets a matrix row and at least one conformance test.
- Tests will include a published POSIX test suite (for example the Open POSIX
  Test Suite), custom tests for funos-specific gaps, and real C programs built
  with `funos-cc`/the documented sysroot.
- Each target runs the suite where its toolchain/libc is available. A skipped
  feature must have a documented reason in the profile/matrix, never silent
  omission.
- A matrix row is "implemented" only after the test passes under QEMU (and, when
  applicable, on the declared board). Formal certification is not an MVP goal.
- POSIX blocking behavior is implemented in user space by parking threads on
  notifications/timers; the kernel does not get blocking data-path syscalls or
  POSIX policy for this.

## Limitations and open decisions

- The exact optional feature set and omissions are undecided until M6. Do not
  infer them from this planning checklist.
- GUI/windowing is not part of the POSIX profile. POSIX applications use
  terminal/serial streams; framebuffer/display services are native.
- Dynamic linking, the libc port (musl is the candidate), C++ runtime, shell and
  utility selection are M6/M7 work and require ADRs/provenance records.
- Interactive shell job control and terminal line discipline may land after
  scripts/redirection/fork/exec/pipes, as allowed by the MVP plan.
