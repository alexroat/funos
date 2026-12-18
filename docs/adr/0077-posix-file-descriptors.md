# ADR-0077: POSIX-style file descriptors over CAPAXFS v2

- Status: Implemented milestone (2026-12-18); service-local, not yet a POSIX personality
- Date: 2026-12-18
- Related: ADR-0075, ADR-0076

## Context

CAPAXFS v2 added paths and directories, but the shell still used stateless
path read/save messages. The POSIX base needs open/read/write/close semantics.
A per-process POSIX personality server does not exist yet, so the first step is
a service-local descriptor table that later can be owned/forwarded by that
server.

## Decision

The FS service now owns a 32-entry descriptor table (inode, offset, flags) and
implements:

- `MSG_FS_OPEN` with a path and flags (`O_RDONLY`, `O_WRONLY`, `O_RDWR`,
  `O_CREAT`, `O_TRUNC`), returning `MSG_FS_FD`;
- `MSG_FS_READ_FD` with a maximum length; data is returned in the shared page,
  the file position advances, and EOF returns a zero-length data reply plus
  done;
- `MSG_FS_WRITE_FD` with a length; data is copied from the shared page, the
  file position advances and the inode size is updated;
- `MSG_FS_CLOSE`.

The shell's `cat` now performs open → repeated read (512-byte chunks) → close;
`save` performs open with create/truncate → write → close. The path stateless
read/save messages remain for compatibility but are no longer used by the
shell. `ls`, `mkdir`, `cd`, `pwd`, and `rm` continue to use the path protocol.

## Evidence

- The extended `m4b-fs-smoke` (root file save/cat/ls, `docs/note`, cwd changes,
  `pwd`, path reads) passes both boots and the host image check while `cat`/
  `save` use the descriptor path.
- Full `make ci`: exit 0 in 72.2 s incremental, 0 warnings, 105 host tests,
  144 smoke OK results.
- The FS service image includes the descriptor table; no kernel change was
  needed.

## Limits and next

- The descriptor table is global to the FS service, not per-process. There is
  no POSIX personality server, `fork`/`dup`/`dup2`, `fcntl`, `stat`/`fstat`,
  `lseek` message/API, access permissions or user/group ownership yet.
- File offsets are maintained per open; the shell's `read` is currently a
  512-byte chunk loop. FDs are service-local handles, not process fd 0/1/2.
- The 4 KiB/8-direct-block limits and global cwd from ADR-0076 remain.
- Next: C toolchain/libc (`capax-cc`, sysroot, minimal libc) and a POSIX
  personality/process server that owns per-process fd tables, cwd and stdio.
