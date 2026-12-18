# ADR-0079: C file I/O over the native FS protocol (bring-up bridge)

- Status: Implemented bring-up milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0075, ADR-0077, ADR-0078

## Context

The C toolchain could only write to the console. POSIX applications need
`open`/`read`/`write`/`close`; the FS service already exposes those operations
through its fd message protocol. There is no POSIX personality process yet to
arbitrate per-process fds/cwd/stdio, so a bridge is needed to exercise the
whole C -> FS stack.

## Decision

Use the native shell as a temporary loader that gives a spawned child four
bootstrap capabilities:

| slot | capability |
|------|------------|
| cap 0 | console/terminal output endpoint |
| cap 1 | FS request endpoint |
| cap 2 | FS reply endpoint |
| cap 3 | FS shared page (map with syscall `0x1a`) |

The FS service sends its shared page with `RIGHTS_DUPLICATE` so the shell can
forward it to the child. This replaces the previous cap1 console-input
forwarding for `run` children; native test children only use cap0. `run hello`
without a filesystem still works with zero FS slots. `exec` keeps the shell's
own cap layout and is not a C file-I/O path.

The C libc now contains a **local application fd table** (16 entries, fds 3..):

- `open(path, flags)` writes the path to shared offset 2048, sends
  `MSG_FS_OPEN`, receives `MSG_FS_FD` and returns a local fd;
- `read(fd, buf, count)` sends `MSG_FS_READ_FD` and copies `MSG_FS_DATA` from
  shared offset 0, consuming the done message;
- `write(fd, buf, count)` copies into shared offset 0 and sends
  `MSG_FS_WRITE_FD`;
- `close(fd)` sends `MSG_FS_CLOSE`;
- fd 1/2 still use the console output endpoint; fd 0 is not readable yet.
- `_exit` closes open local fds, then exits via the native syscall.

`user/posix/examples/file.c` creates `cfile`, writes a line, closes it, reopens
it read-only, reads it back and prints the result through fd 1. The file is
included in both normal and desktop initrds. A new serial QEMU smoke target
(`posix-file-smoke`) boots the normal initrd with a block disk, runs
`run cfiletest`, checks output/exit 0 and verifies the persisted string in the
host image.

## Evidence

- QEMU: `funos> run cfiletest`, `funos-cfile: read: funos-cfile: written from
  C`, `exit 0`; host image contains `written from C\n`; smoke OK.
- Full `make ci`: exit 0 in 62.95 s incremental, 0 warnings, 105 host tests,
  146 smoke OK results.

## Limits and next

- This is a bring-up bridge, not the final POSIX VFS/personality model. The
  shell grants raw FS request/reply/shared capabilities to children, and the
  FS service's fd table is global, so per-process fd ownership, cwd, access
  control and cleanup are not enforced. The C libc only maps local application
  fds to that service table.
- There is no console input (`read(0)`), stdio/printf, errno, `lseek`, `stat`
  or `dup`; file and directory paths still use the FS service's global cwd.
- `exec` of a C file-I/O program is not supported with this cap layout.
- Next: the POSIX personality/VFS server will own per-process fd tables, cwd,
  stdio and spawn, and will grant only mediated capabilities to applications.
  Then C libc can drop the raw FS bootstrap path and add `read(0)`/stdio.
