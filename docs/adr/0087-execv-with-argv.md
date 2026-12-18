# ADR-0087: C `execv` with argv over the native exec mechanism

- Status: Implemented mechanism + C-library layer (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0078, ADR-0083, ADR-0086

## Context

The C shell could fork and wait with native PIDs, but a forked C program could
not replace itself with another image while passing arguments. The native
`exec` syscall replaces the image and retains the capability table; the
argv-channel capability from `spawn_caps` already exists. No kernel argv stack
setup is therefore required.

## Decision

- Keep `SYSCALL_EXEC` and add a **third argument convention**: the optional
  argv-endpoint capability handle. Existing callers pass 0; native `exec` is
  unchanged.
- On arm64, `arm64_exec` preserves the third argument and delivers it in `x0`
  to the new image's entry when resetting the user context. The capability
  remains in the process cap table across exec.
- The C runtime `_start` now receives that register value. If it is nonzero it
  reads argv chunks from that endpoint; otherwise it falls back to the fifth
  bootstrap capability (the `spawn_caps` path) or has no arguments.
- Libc provides `execv(const char *path, char *const argv[])`: it builds the
  NUL-separated argv stream, creates an argv endpoint via `capax_setup_argv`,
  and calls `EXEC` with the endpoint handle. Only initrd image names are
  supported; there is no PATH lookup. On failure the endpoint is released and
  `-1` is returned.
- The C shell has an `exectest` builtin: it forks, the child `execv`s `u` with
  `[u, echoargs, exec, ok]`, and the parent waits for exit 0. The resulting
  `u` process prints `capax-args: 3 echoargs exec ok`.

## Evidence

- C-shell QEMU smoke: `exectest` prints `capax-args: 3 echoargs exec ok` and
  `capax-exec: ok`; `forktest`, external utilities and argv tests still pass.
- Full rebuild CI after the kernel change: 93.51 s, 149 smoke, 0 warnings,
  105 host tests; incremental follow-up: 68.02 s, 149 smoke, 0 warnings.

## Limits and next

- `execv` supports only initrd image names (no filesystem path, PATH,
  shebang/interpreter, environment or dynamic loader); `execve` and
  `execvp` are absent.
- Only arm64 implements the exec-argv register convention; other targets keep
  the old exec behavior. `exec` failure semantics are minimal (-1).
- The process still shares the active POSIX service fd/cwd table; exec does not
  close/duplicate POSIX fds or create a new process credential/namespace.
- No process groups/sessions, signals, process server, or per-process POSIX
  state. Fork remains full-copy and arm64-only; shared/device mappings and CoW
  are still open.
