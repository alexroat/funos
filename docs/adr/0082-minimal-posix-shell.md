# ADR-0082: minimal C POSIX shell, builtins and directory listing

- Status: Implemented first shell/utility milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0078, ADR-0080, ADR-0081

## Context

The POSIX profile asks for a POSIX shell and base utilities. The native Rust
shell already exposes filesystem and run commands, but C applications need a
shell built on the POSIX personality service, with directory listing and a way
to launch another image from C. A full POSIX shell also needs process creation
with argv, pipes/redirection, job control and scripts; those depend on process
and capability work not yet present.

## Decision

Add a minimal C shell (`user/posix/examples/sh.c`) that the native shell can
launch with `run sh`. It reads lines from the restored console input endpoint
and implements:

- `help`, `echo`, `pwd`, `cd`;
- `ls [path]` through `opendir`/`readdir`/`closedir`;
- `cat <path>`;
- `mkdir <path>`, `rmdir <path>`, `rm <path>`;
- `run <image>` through kernel `spawn` + `wait`, passing the shell's four
  bootstrap capabilities (output, input, POSIX request/reply); and
- `exit`.

Supporting pieces added:

- Runtime: `MSG_POSIX_LIST` / `MSG_POSIX_NAME`. The POSIX service forwards FS
  directory names from `MSG_FS_LIST_PATH` to the application; `opendir` in the
  C libc collects up to 32 names into a small static directory table. Names
  are limited to 16 bytes and `d_type` is `DT_UNKNOWN` (no directory fd/stat
  protocol yet).
- C libc: `strlen`, `strcmp`, `strncmp`, `memcpy`, `memset`; `capax_spawn`,
  `capax_wait` and `capax_release` wrappers over the kernel spawn/wait/revoke
  syscalls.
- The shell does **not** send POSIX BEGIN/END around its own `run`; the child
  shares the active POSIX file table/cwd so cwd is inherited in this bridge.
  The native shell still owns process launch and sends BEGIN/END for the shell
  itself. There is no argv passing, so external commands are image names only
  and utilities are the shell builtins.

A CI target `posix-shell-smoke` boots with a block disk, runs `run sh`, creates
`box`, lists it, enters it, checks `pwd` is `/box`, returns, removes it, runs
the C `hello` image through the shell and exits. It also exercises the
`opendir/readdir` path and nested process spawn/wait.

## Evidence

- QEMU: `capax-sh: ready`, prompt, `box`, `/box`, `capax-hello: hello from C`,
  `capax-sh: exit 0`; smoke OK.
- Full `make ci`: exit 0 in 72.80 s incremental, 0 warnings, 105 host tests,
  149 smoke OK results. Existing C hello/cfile/stdin/dir, shell/terminal/desktop,
  FS and H618 checks remain green.

## Limits and next

- Builtin-only utilities; no standalone utilities, argv, pipes, redirection,
  globbing, scripts, environment, job control or quoting rules.
- No `fork`, process groups/PIDs, signals, multiple simultaneous POSIX clients
  or per-process fd/cwd/stdio ownership. `run` inherits the current POSIX state
  rather than forking it; child fd leaks are possible until the next reset.
- No C `stat`/`fstat`, `readdir` d_type, `lseek`, `dup`, permissions, links or
  rename. `opendir` supports at most 32 names and two simultaneous DIRs.
- The documented conformance matrix is `docs/posix-conformance.md`; it is a
  working-status matrix, not a POSIX conformance claim.
- Next: process server with per-process fd/cwd/stdio and argv, C `stat/fstat`,
  then fork/exec/wait and signal policy in user space.
