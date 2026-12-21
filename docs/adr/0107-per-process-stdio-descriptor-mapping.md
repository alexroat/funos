# ADR-0107: per-process stdio descriptor mapping and file redirection

- Status: Stage 1 implemented (0/1/2 mapping, `dup2`, fork/exec inheritance, shell stdout file redirection)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0077, ADR-0080, ADR-0101, ADR-0104, ADR-0106, ADR-0108

## Context

The C bring-up libc special-cases fds 0/1/2 by talking directly to its
bootstrap console capabilities. The process server owns only descriptors 3+.
That makes redirection, per-process stdout/stderr and eventually pipes
impossible: there is no server-side state saying where descriptor 1 points.

The POSIX ownership ADR already assigns the fd table and per-process stdio to
the user-space process server. This ADR starts moving 0/1/2 into that table
without turning the console fast path into a blocking server round trip.

## Decision

- The process server stores a per-client three-entry stdio target map
  `stdio_fd[0..3]`:
  - `0` means the process's direct console capability (the fast path used by
    the C bring-up libc);
  - a non-zero value is a server-owned app fd (currently only a file
    descriptor) that the C library uses for that stream.
- The mapping is returned in the registration reply and is inherited across
  fork and exec (the server Client for a forked child clones it; exec keeps the
  same client record).
- New POSIX message `MSG_POSIX_DUP2(old, new)` updates the mapping when
  `new` is 0/1/2 and `old` is a console stream or an open server app fd.
  The C libc exposes `dup2` and mirrors the mapping locally; no server round
  trip is required on the default direct-console fast path.
- C `read`/`write` on 0/1/2:
  - if the stream map is 0 and the stream is the relevant console direction,
    use the existing direct console endpoint;
  - otherwise translate to the mapped server fd and use the normal POSIX
    file request path.
  - if the POSIX service is unavailable, fall back to direct console for the
    console directions so C apps without a personality keep working.
- `redirtest` in the C shell forks a child, redirects the child's stdout to a
  file with `dup2`, execs `hello`, and verifies the file content; this proves
  that descriptor state survives both fork and exec without passing any new
  capability to the exec image.
- Default stdin remains direct console; redirected stdin is a server file fd.
  The server does not yet implement pipes or terminal job control.

## Current limits

- Pipes are implemented separately in ADR-0108; no polling/select, non-blocking descriptors, `dup` (only `dup2` for
  new 0/1/2), or general `dup2` for new fds >=3.
- The stdio map points at a server fd number; closing that fd while it is
  still referenced by the map is not refcounted and can leave a stale target.
  The shell/test closes the underlying fd after the consumer exits.
- Shell stdout file redirection (`run <image> > path`, `<utility> > path`) is
  implemented through POSIX fork/exec + `dup2`; shell stdin/stderr redirection
  and pipelines are not. Redirection parsing is simple (no quoting/escaping).
- Console operations on the default path are still direct capabilities; the
  server owns the redirection *policy* for 0/1/2, not a console device
  capability.
- No controlling terminal, job control, process groups or foreground pgid.
- The existing one-shared-mapping-per-process limit is unrelated and remains.

## Verification

- `redirtest` in `posix-shell-smoke`: open file, fork, child `dup2(file,1)`,
  `execv("hello")`; child output must land in the file, not the console;
  parent waits and verifies file contents and prints `capax-redir: ok`.
- Existing shell/C file/perf/signal tests remain green; all targets build.

## Evidence

- Process server `Client.stdio_fd[3]`, registration reply fields, `MSG_POSIX_DUP2`.
- C `dup2` and stdio-aware `read`/`write`; default console fast path preserved.
- `redirtest`, `echo > file`, `cat file` in `posix-shell-smoke`.
- CI: 203.36 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  558,224 bytes; H618 base 403,480 bytes (under 512 KiB); native image
  296,376 bytes. See `docs/status.md` and `docs/metrics.md`.
