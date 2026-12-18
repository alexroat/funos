# ADR-0085: multicall base utilities and external shell commands

- Status: Implemented utility milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0078, ADR-0082, ADR-0083

## Context

The C shell implemented echo/pwd/ls/cat/mkdir/rmdir/rm as builtins. That
covered basic use but did not exercise standalone POSIX utilities, argv or the
process path for ordinary commands. Separate ELF images for every utility would
not fit the H618 256 KiB initrd (currently about 248.6 KiB).

## Decision

Use one **multicall C utility image** `u` and make the C shell dispatch
non-builtin commands to it:

- `u` is compiled with the same `capax-cc`/libc and compact C linker as other C
  programs. It reads `argv` from the fifth capability and dispatches on
  `argv[1]`:
  `echo`, `echoargs`, `pwd`, `ls`, `cat`, `mkdir`, `rmdir`, `rm`,
  `true`, `false`.
- The C shell keeps only `cd`, `run`, `forktest`, `help` and `exit` as builtins.
  A command that is not one of these is executed by spawning `u` with argv
  `[u, command, arguments...]` through `capax_spawn_caps`, wait and release.
- `ls`/`cat`/`mkdir`/`rmdir`/`rm`/`pwd` use the active POSIX service state
  (the child shares the service cwd/fd table in this bridge); `cd` remains a
  shell builtin because it modifies that shared cwd.
- The `echoargs` command was moved from a separate ELF into `u`; the old
  `echoargs.elf` is removed and the initrd stays at 248,592 bytes.
- `run <image> [args...]` remains available for launching initrd images
  directly; file utilities are ordinary external commands now.

## Evidence

- C-shell QEMU smoke now runs `ls`, `mkdir box`, `ls` (shows `box`), `cd box`,
  `pwd` (`/box`), `cd ..`, `rmdir box`, `run hello`, `echoargs one two`,
  `forktest`, `exit`, with each non-builtin executed as a separate `u` process.
- `echoargs one two` prints `capax-args: 3 echoargs one two`; `forktest` still
  proves the native arm64 fork path; all existing C/POSIX, native, desktop, FS,
  all-target and H618 checks remain green.
- Full `make ci`: exit 0 in 69.43 s incremental, 0 warnings, 105 host tests,
  149 smoke OK results.

## Limits and next

- One multicall image `u`, no `/bin` PATH lookup, aliases, symlinks,
  pipelines, redirection, subshells, scripts or environment. Utilities are
  basic (no options beyond a single path where applicable), no stdio/printf,
  no `stat/fstat`, no exit-status shell variable.
- The shell's `cd` and child utilities share the POSIX service cwd/fd table;
  process creation is native `spawn`, not POSIX fork+exec. The C shell itself
  is minimal and not a POSIX.1 shell.
- C fixtures remain in the initrd; the H618 256 KiB limit is tight. The
  conformance matrix is docs/posix-conformance.md and is not a POSIX claim.
- Next: per-process POSIX service/process server and fd/cwd/stdio ownership,
  C `stat/fstat`, then exec/wait/signals and more utilities/options.
