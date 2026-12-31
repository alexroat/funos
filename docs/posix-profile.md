# POSIX profile and conformance

**Status: bring-up target defined; CAPAXFS v2, service-local file descriptors,
a first C toolchain, C open/read/write/close and a POSIX personality/VFS
service mediating fds and console input for C children are implemented
(2026-12-18). No POSIX interface or conformance is claimed.** The user made a POSIX base the current objective after
M4e.2: a hierarchical filesystem, POSIX file descriptors/process APIs, a C
toolchain/libc that can recompile POSIX applications, and base utilities.
The kernel stays mechanism-only; POSIX policy lives in a user-space personality
server (ADR-0075). The profile below remains the long-term baseline; an
explicit, smaller first declared subset and its conformance matrix will be
published before any compatibility claim.

## Ownership target

Kernel native process ids are not POSIX PIDs; the POSIX personality/process
module owns POSIX PID/process/fd/cwd/stdio state (ADR-0101). A process server
module now owns POSIX PIDs, the process graph and child handles, routing
fork/getpid/getppid/waitpid (ADR-0104). Native ids are used only for internal
message routing.

## Planned baseline

- POSIX.1-2017 (Base Definitions and System Interfaces), tracking
  POSIX.1-2024 where practical.
- POSIX Threads and POSIX sockets are required.
- Required optional features and explicit omissions will be selected and listed
  in this file at M6, with a conformance matrix naming every mandatory
  interface in the declared profile. The profile will prefer a smaller,
  fully implemented and tested surface over a broad, unverified one.
- POSIX is an optional user-space layer over native capax services. The kernel
  never implements POSIX paths, file descriptors, PIDs, UIDs, signal
  dispositions, sockets, or errno. A POSIX-agnostic capability-controlled
  thread upcall mechanism is allowed (ADR-0105 foundation implemented), while POSIX signal policy stays in the
  personality (ADR-0102). Binary Linux compatibility and the Linux syscall ABI
  are parked (ADR-0007).

## Required functional areas (planning checklist)

These are areas that must be addressed by the profile; the precise interface
list is part of the M6 profile declaration.

| Area | Planned coverage / dependency |
| --- | --- |
| Processes | `fork`, `execve`, `exit`, `wait`/`waitpid`, process groups/sessions, credentials (real/effective/saved UIDs/GIDs, umask), environment, cwd, resource limits, wait statuses. Requires address-space clone/CoW, exec into a new address space, and a process/personality server. |
| Files/VFS front end | Path resolution, root/mount points, `stat`, permissions, hard links, symlinks, atomic rename, unlink, directories, file descriptors, shared offsets across fork/dup, `dup`/`dup2`, `O_CLOEXEC`, pipes/FIFOs, basic file locking. Requires the native storage service and POSIX VFS server. |
| Signals | `sigaction`, masks, delivery to running/blocked threads, stop/continue, default actions, `SIGCHLD`, `SIGPIPE`, fault-to-signal mapping (`SIGSEGV`/`SIGBUS`/`SIGFPE`/`SIGILL`), async-signal-safe behavior, restartable calls per the declared profile. |
| Threads | `pthread_create`/`join`/`detach`, TLS per thread, errno per thread, mutexes, condition variables, rwlocks, barriers, thread-specific data, cancellation/cleanup, thread signal masks, scheduling-policy subset. |
| Memory | Anonymous-private `mmap`/`munmap` with bitmap reuse (arm64), fixed-arena libc `brk`/`sbrk`; `mprotect` read/write, no shared/file-backed mappings, guard pages, ASLR or dynamic brk growth. |
| I/O and timers | Clocks, `nanosleep`, POSIX timers, `sigwait`, `select`/`poll`, non-blocking descriptors, timeouts, pipe/socket readiness. Current: monotonic `clock_gettime`, `nanosleep`, `sleep`, `usleep` at 10 ms resolution via the kernel sleep-until mechanism (ADR-0100); no signals/timer objects/select yet. |
| Sockets | `AF_INET` and `AF_INET6` over the native network service, `AF_UNIX` local sockets, socket/bind/listen/accept/connect/send/recv/shutdown, `getsockopt`/`setsockopt`, resolver/`getaddrinfo`, blocking and non-blocking modes. No second network stack in the POSIX layer. Current bring-up: AF_INET TCP client (`socket/connect/send/recv/close`), TCP server (`bind/listen/accept` with peer address, sequential connections, socket `poll`/`select`, names, pipe/file poll readiness, TCP shutdown/half-close) and UDP client (`socket/bind/sendto/recvfrom` plus connected send/recv) over the smoltcp net service (ADRs 0099/0109/0114); accept peer addressing, options, select and IPv6 are planned. |
| C library | Required libc surface, stdio, malloc/free, strings, C/POSIX locale, errno, `setjmp`/`longjmp`, pthread and signal glue, exact C ABI and headers, documented sysroot and `capax-cc`. |
| Shell/utilities | A POSIX shell and a small set of permissively licensed utilities for scripts, redirection, fork/exec, pipes, and interactive job control/terminal semantics. |

## Progress note

CAPAXFS v2 and a path-aware shell (`mkdir`, `cd`, `pwd`, path `ls/cat/save/rm`)
are implemented (ADR-0076), the FS service has a service-local
open/read/write/close descriptor table (ADR-0077), a first C toolchain
(`capax-cc` + crt0 + minimal libc) builds a C hello (ADR-0078), C file I/O
goes through the POSIX personality/VFS service (ADR-0080), C `read(0)` is
available, and cwd/chdir plus mkdir/unlink/rmdir are available for the active
C child (ADR-0081). A minimal C shell with `cd`/`run`/`forktest`/`help`/`exit` builtins and a
multicall utility image `u` (`echo`, `pwd`, `ls`, `cat`, `wc`, `head`, `grep`, `touch`, `mkdir`, `rmdir`, `rm`,
`echoargs`, `true`, `false`) is available; non-builtin commands are executed
as external processes with argv. A fifth
bootstrap capability now carries argv for C images launched by the C shell
(`run <image> [args...]`), with `main(argc, argv)` and an `echoargs` example
(ADR-0083). An arm64 fork mechanism now has native process IDs and full capability-table
inheritance; libc exposes `fork()`, `getpid()` and `waitpid()` with a 1:1
POSIX-PID/native-PID mapping and a local child table (ADR-0084, ADR-0086).
C `execv()` can replace the current image with an initrd image and pass argv
through the exec path (ADR-0087). The POSIX service now keeps fd/cwd state per
PID and clones the parent's state lazily for fork/spawn/exec children, with
reference-counted shared FS open descriptions and exit cleanup (ADR-0088). This
is not yet an authoritative POSIX process server, but each client now registers
its own reply endpoint while sharing the request endpoint, so parent/child
replies are routed separately (ADR-0089); fork uses CoW for writable private
pages and inherits shared/device mapping windows (ADR-0091). `/dev/null` and
`/dev/zero` are available as the first POSIX pseudo-device front-end
(ADR-0113); real device-manager devices are not exposed as POSIX nodes yet.
The C POSIX shell is reachable from the graphical terminal with the POSIX icon
or the native `posix` command (ADR-0092). The project is now Capax; CAPAXFS is
retired and the filesystem service uses standard FAT32 and ext4 with LFN names and POSIX
paths up to 255 bytes via chunked IPC (ADR-0094/0096/0098); POSIX CWD/getcwd
 are also 255 bytes via chunked data; ext4 currently has no journal support. Standalone utilities beyond that,
scripts/job control, full per-process stdio and credential ownership, an
advanced signal semantics (async SIGCHLD/SIGPIPE, stop/continue, siginfo, exec-time handler reset), process groups/credentials, stat/fstat, dup/dup2, lseek, static-heap/mmap-fallback malloc/free, basic/extended stdio/printf, per-thread errno, static __thread TLS, nonblocking fcntl, socket SIGPIPE/EPIPE, permissions, the wider libc
and the declared conformance subset remain to be built. The working status matrix is
[docs/posix-conformance.md](posix-conformance.md); no POSIX conformance is
claimed.

## Initial bring-up subset (target; not implemented)

The first subset will be declared and tested before expanding. It focuses on
what a set of simple POSIX applications needs:

- files: `open`, `read`, `write`, `close`, `lseek`, `stat`, `fstat`, `dup`, `dup2`, `pipe`, `mkdir`,
  `rmdir`, `unlink`, `rename`, `getcwd`, `chdir`, `opendir`, `readdir`,
  `closedir`;
- process basics: `exit`, `execve`, `waitpid`, `fork`, `getpid`, `dup`,
  `dup2`, `pipe`;
- basic signals (`kill`/`raise`, handlers, masks, default terminate/ignore,
  pipe SIGPIPE, exec caught-disposition reset) are present on arm64 via the
  generic upcall mechanism; socket SIGPIPE, stop/continue,
  siginfo and full signal semantics are still open;
- IPv4 TCP clients and UDP clients (`bind`/`sendto`/`recvfrom`) are present;
  TCP server sockets, DNS, options, non-blocking/select and IPv6 remain open;
- pipes are present in the process server (`pipe()`, blocking read/write, EOF);
  shell pipelines up to four external utilities and stdin file redirection
  exist; select/poll, non-blocking and socket SIGPIPE are still open;
- memory: `brk`/`mmap`/`munmap`;
- threads: basic `pthread_create`/`pthread_join`/`pthread_self`, per-thread
  TLS pointer, mutex and condition variables are present on arm64; spin/backoff
  synchronization, no TLS variables, and full process exit semantics remain open;
- time: `clock_gettime`/`nanosleep` are present (monotonic, 10 ms ticks); POSIX timer objects remain planned, while basic POSIX signals now exist;
- C library: startup, strings, allocation, stdio over the file-descriptor
  layer, and a `capax-cc` clang wrapper/sysroot.

Threads/TLS, sockets, dynamic linking and the wider profile follow after the
subset passes. `/dev` nodes are added only as a VFS front-end over native
device services; they are not required for the first file/process tests.

## Conformance method

- The profile will be an explicit list, not "POSIX-like". Every mandatory
  interface in it gets a matrix row and at least one conformance test.
- Tests will include a published POSIX test suite (for example the Open POSIX
  Test Suite), custom tests for capax-specific gaps, and real C programs built
  with `capax-cc`/the documented sysroot.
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
