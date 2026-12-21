# ADR-0108: POSIX pipes and shell pipelines

- Status: Implemented (user-space pipe ring, blocking read/write, shell `|`)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0077, ADR-0080, ADR-0101, ADR-0104, ADR-0107

## Context

The process server owned file and socket descriptors but had no byte-stream
object. A POSIX shell needs `pipe()`, blocking reads/writes, EOF semantics and
fd inheritance across fork/exec to build pipelines.

## Decision

- Pipes are user-space objects in the process server, not kernel mechanisms:
  - a fixed table of 8 pipes, each with a 512-byte ring buffer, reader/writer
    reference counts and one pending read and one pending write slot;
  - app fds carry a pipe kind (read/write) and a pipe id;
  - `handle_read`/`handle_write` block by storing a pending reply when the pipe
    is empty (with writers still open) or full (with readers still open);
    messages from other clients complete them;
  - when the last writer closes, a pending read gets EOF (zero-length data);
    when the last reader closes, a pending write gets an error;
  - pipe fds are inherited across fork and exec. The server now clones a
    forked child's Client (fds/cwd/stdio) when it receives the child handle,
    so inheritance does not depend on the child making a POSIX request before
    the parent closes its own descriptors.
- C libc adds `pipe(int fds[2])`; existing `read`/`write`/`close`/`dup2`
  operate on pipe fds through the same POSIX file path. `dup2(pipe_fd, 1/0)`
  therefore composes with shell redirection.
- `cat` with no path reads stdin. Shell `cmd1 | cmd2` (two external utility
  commands) creates a pipe, forks both children via POSIX fork/exec, sets
  stdout/stdin with `dup2`, closes the parent copies and waits for both.
- No kernel policy is introduced: the kernel still sees only endpoints,
  capabilities and the process upcall mechanism.

## Current limits

- One pending read and one pending write per pipe; concurrent readers/writers
  beyond that can receive EBUSY-like failure rather than queuing.
- SIGPIPE is generated for pipe writes with no readers (ADR-0111); socket write paths do not yet generate it.
- No non-blocking descriptors, `select`/`poll`, pipe-size configuration,
  FIFOs/named pipes, splice/tee or file-descriptor passing.
- Shell pipelines support exactly two external utility commands; shell
  builtins, `run` images, chains (`a | b | c`) and combination with `>`
  redirection are not supported yet.
- The shell parser is space/token based; no quoting or escaping.
- Fork/exec preclone creates a server Client for each POSIX fork child and is
  currently bounded by the 16-client table.
- The one-shared-mapping-per-process limit is unrelated and remains.

## Verification

- `pipetest` in `posix-shell-smoke`: parent creates a pipe, forks, blocks in
  `read`; child closes the read end, writes `capax-pipe`, closes and exits;
  parent receives the bytes, closes the write end, sees EOF, waits.
- `echo pipe-test | cat` runs through the shell pipeline path and the harness
  observes `pipe-test`.
- Existing C shell file, signal, upcall, redirection, perf and all-target
  smokes remain green.

## Evidence

- `pipetest` in `posix-shell-smoke`: blocking parent read, child write, EOF,
  parent wait.
- `echo pipe-test | cat` in `posix-shell-smoke`; harness observes `pipe-test`.
- CI: 207.98 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  566,416 bytes; H618 base 411,672 bytes (under 512 KiB); native image
  296,376 bytes.
