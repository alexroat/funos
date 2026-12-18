# ADR-0081: per-process cwd/chdir and directory operations in the POSIX VFS

- Status: Implemented milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0076, ADR-0080

## Context

The POSIX personality service (ADR-0080) resolved every C path from the root
and offered only file open/read/write/close. The declared POSIX VFS needs
current-working-directory semantics and directory operations, and it must not
push path/cwd policy into the kernel or FS device layer.

## Decision

Extend the FS service with a `stat` operation for a path:
`MSG_FS_STAT_PATH` returns a `MSG_FS_STAT` reply carrying status, POSIX-style
mode and size. The POSIX service uses this only to validate operations; the
shell does not need a new command.

The POSIX service now keeps a cwd for the active process:

- cwd is a NUL-free byte string up to 48 bytes, reset to `/` on
  `MSG_POSIX_BEGIN`/`MSG_POSIX_END`;
- application paths are combined with cwd and lexically normalised (`.` and
  `..`, clamped at root) before being sent to FS; there are no symlinks;
- `MSG_POSIX_CHDIR` resolves and stats the target, requires a directory and
  updates cwd;
- `MSG_POSIX_GETCWD` returns the cwd bytes;
- `MSG_POSIX_MKDIR`, `MSG_POSIX_UNLINK` and `MSG_POSIX_RMDIR` resolve paths
  against cwd. `unlink` rejects directories and `rmdir` rejects files; FS
  enforces that a directory is empty.

The C libc exposes `chdir`, `getcwd`, `mkdir` (mode ignored), `unlink` and
`rmdir`; the headers are `unistd.h` and `sys/stat.h`. `user/posix/examples/
dir.c` builds as `dirtest`: it creates `cdir`, enters it, confirms `/cdir` via
`getcwd`, creates and removes a file with relative paths, returns to root and
removes the directory. A serial QEMU target (`posix-dir-smoke`) runs it with a
block disk and checks the output and exit 0.

## Evidence

- QEMU: `funos-dir: cwd /cdir`, `funos-dir: ok`, `exit 0`.
- The new target is in CI; full `make ci`: exit 0 in 74.10 s incremental, 0
  warnings, 105 host tests, 148 smoke OK results. Existing C hello, cfile,
  stdin, shell, desktop, FS and H618 checks remain green.

## Limits and next

- cwd is held for the one active POSIX process and is reset on each `run`; C
  children do not inherit the shell's cwd yet. Paths in POSIX messages remain
  limited to 48 bytes (52 for getcwd), cwd to 48 bytes.
- No `stat`/`fstat` C API, permissions/ownership, rename/link/symlink, open
  directory handles/readdir, or multiple concurrent clients/PIDs.
- The C library still lacks stdio/printf, malloc/errno and the process APIs;
  fork/exec/wait and signals remain the major next blocks, along with the
  multi-process fd/cwd ownership needed for them.
