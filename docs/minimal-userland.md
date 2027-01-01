# Capax minimal Linux-like userland

Capax is a microkernel (threads, address spaces, IPC/capabilities, timers,
IRQ/MMIO/DMA); the POSIX personality, shell and utilities are user-space
services/processes. The QEMU full and desktop initrds use `u-full.elf` as the
`u` utility image, giving a BusyBox-style multicall userland.

## Boot it

- `make userland-demo` — interactive desktop/terminal running the POSIX shell
  with the full utility image (same as `desktop-demo`).
- `make unix-demo` — scripted session driven through QMP, producing
  `out/arm64/unix-demo.png` (see [unix-demo.md](unix-demo.md)).
- `make posix-shell-smoke-arm64` — CI shell smoke, including the new tools.

The initial terminal cwd is `/` on the FAT32 data disk. Type commands directly
at `capax-sh>`; `help` shows the shell builtins and static utility list.

## Tools

Shell and user-space utilities run above the POSIX service; the desktop and
terminal services remain native user space.

Already present before the full-image expansion:

- shell builtins: `cd`, `export`/`unset`, `run`, `save`, `mkdir`, `set`,
  `read`, `eval`, functions, `return`, `shift`, `case`, `if`/`while`/`until`/
  `for`, `break`/`continue`;
- core/text/file utilities: `echo`, `printf`, `pwd`, `ls`, `cat`, `wc`, `head`,
  `tail`, `grep`, `cp`, `touch`, `mkdir`, `rmdir`, `rm`, `mv`, `seq`, `sleep`,
  `basename`, `dirname`, `env`, `printenv`, `test`/`[`, `sort`, `uname`,
  `tr`, `true`, `false`, `echoargs`.

Added in the full QEMU userland image:

- text: `cut`, `uniq`, `tee`, `od`, `rev`, `tac`, `fold`, `nl`, `paste`, `yes`,
  `sed` (BRE subset, `s///`, `p`, `d`, `q`, addresses/ranges, `-n`, `-e`);
- files/processes: `find` (`-name`, `-type`), `xargs` (`-n`, runs `u`
  utilities in child processes), `date`, `expr`, `stat`, `kill`;
- existing program test beyond the shell: a separately compiled C
  `portcheck` image (see [c-porting.md](c-porting.md)).

## What is still missing

This is intentionally a minimal BusyBox-like userland, not a Linux
distribution:

- no `awk`, `vi`, `less`, `diff`, `tar`, `gzip`, `make`, `ps`, `curl`/`wget`,
  `chmod`, `ln`;
- `sed`/`date`/`expr`/`stat`/`kill` are intentionally limited subsets described
  in ADR-0183;
- no `/bin` tree of executable files and no filesystem ELF loader/`PATH`; tools
  are initrd images invoked by name (`u` multicall and `run` for other images);
- no dynamic linker/shared libraries, and the libc/POSIX surface is the subset
  described in [posix-conformance.md](posix-conformance.md);
- no POSIX terminal/display stack: the terminal/desktop are native services.

Common tools can be added incrementally as C utilities to `u-full`; a real
GNU-style port would need a fuller libc and filesystem executable loading.
Porting guidance is in [c-porting.md](c-porting.md).

## H618 constraint

The 512 KiB H618 base initrd keeps the lean `u.elf` because it has only an
880-byte margin. The QEMU full/desktop images use `u-full.elf` without that
limit. Adding these tools to H618 requires first reducing the H618 image (for
example a production shell without test-only builtins and/or a smaller service
set).
