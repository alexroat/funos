# ADR-0080: POSIX personality/VFS service and mediated C file I/O

- Status: Implemented bring-up milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0075, ADR-0077, ADR-0079

## Context

ADR-0079 exposed raw FS request/reply/shared capabilities to C children so the
first `open/read/write/close` path could be exercised. That let the shell loader
grant filesystem access directly and displaced the child's console input
endpoint. POSIX policy (fd tables, stdio, cwd) belongs in a user-space
personality server, not in the kernel and not as raw FS capabilities in every
application.

## Decision

Add a separate user-space service, `user/posix-service`, spawned by the shell
after the filesystem is attached. It receives, via its bootstrap slots:

- cap0 FS request endpoint;
- cap1 FS reply endpoint;
- cap2 POSIX request endpoint;
- cap3 POSIX reply endpoint.

The shell transfers the FS shared page to the service over the POSIX request
endpoint as a `MSG_POSIX_SETUP` capability message and waits for
`MSG_POSIX_READY`. The shell then passes only mediated capabilities to each
`run` child:

| child slot | capability |
|------------|------------|
| cap 0 | console/terminal output endpoint |
| cap 1 | console/terminal input endpoint (restored) |
| cap 2 | POSIX requests |
| cap 3 | POSIX replies |

The POSIX service owns the application fd table (fds 3..18) and maps it to FS
service fds. It implements a small message protocol:

- `MSG_POSIX_OPEN`: path (max 48 bytes) and flags -> `MSG_POSIX_FD`;
- `MSG_POSIX_READ`: fd and maximum (max 52) -> `MSG_POSIX_DATA` or error
  `MSG_POSIX_DONE`;
- `MSG_POSIX_WRITE`: fd, length (max 48) and data -> `MSG_POSIX_DONE`;
- `MSG_POSIX_CLOSE`: fd -> `MSG_POSIX_DONE`.

Paths are currently resolved from the root; there is no `chdir` yet. Before each
`run`, the shell sends `MSG_POSIX_BEGIN`; after the child exits it sends
`MSG_POSIX_END`. Both close the service's app fds. The shell still uses the FS
service directly for its own built-in commands, and runs one child at a time,
so the shared FS page is used sequentially.

The C libc now talks only to the POSIX endpoints for file operations (no local
fd table, no shared-page mapping, no raw FS capabilities). It also implements
console `read(0)` from the restored input endpoint, returning after newline or
the requested count. `user/posix/examples/file.c` (`cfiletest`) exercises file
creation/write/read through the service; `user/posix/examples/stdin.c`
(`stdintest`) exercises `read(0)`.

## Evidence

- Serial QEMU with a block disk: `run cfiletest` prints `capax-cfile: read:
  capax-cfile: written from C`, exits 0, and the host image contains the
  persisted text.
- Serial QEMU: `run stdintest` prints `capax-stdin: ready`, receives
  `hello from stdin` from the console and echoes it; exit 0.
- Both new targets are in `make ci`, which passed in 69.04 s incremental with
  147 smoke OK, 0 warnings and 105 host tests. The existing C hello, shell,
  terminal/desktop, FS and H618 check targets remain green.

## Limits and next

- The service owns one **active** process fd table, reset on BEGIN/END; it does
  not yet identify concurrent clients or keep per-process tables for multiple
  simultaneous processes. There are no fork/exec/signals/PIDs.
- The service resolves paths from the root, has no per-process cwd/chdir or
  permission checks, and the shell still talks to FS directly for its own
  commands. The shell transfers raw FS endpoints/shared page to the service;
  applications no longer receive them.
- Message payloads limit paths to 48 bytes and read/write chunks to 48/52
  bytes; libc loops for larger files. The C library remains a minimal subset
  (no stdio/printf, malloc, errno, stat, lseek, signals, or process APIs).
- Next: turn the service into a real process server (multiple clients, PIDs,
  per-process fd/cwd/stdio), add fork/exec/wait and signal machinery at the
  user-space layer, and grow the C library/shell utilities.
