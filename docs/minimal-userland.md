# Capax minimal Linux-like userland

Capax is a microkernel (threads, address spaces, IPC/capabilities, timers,
IRQ/MMIO/DMA); the POSIX personality, shell and utilities are user-space
services/processes. The QEMU full and desktop initrds use `u-full.elf` as the
`u` utility image, giving a BusyBox-style multicall userland.

## Boot it

- `make userland-demo` — interactive desktop/terminal running the POSIX shell
  on a writable rootfs with `/bin` and `/Applications`; the disk persists
  between runs as `out/arm64/userland-demo.img` (`make userland-demo-reset`
  reinitializes it from `rootfs.img`).
- `make fs-exec-demo` — scripted terminal session that executes those `/bin`
  ELFs, producing `out/arm64/fs-exec-demo.png`:
  ![fs-exec demo](fs-exec-demo.png)
- `make apps-demo` — Launchpad and app-launch screenshots:
  ![Launchpad](launchpad.png)
  ![About from Launchpad](apps-launch.png)
- `make unix-demo` — scripted shell/tool session driven through QMP, producing
  `out/arm64/unix-demo.png` (see [unix-demo.md](unix-demo.md)).
- `make posix-shell-smoke-arm64` — CI shell smoke, including the new tools.
- `make posix-fs-exec-smoke-arm64` — CI filesystem ELF execution, argv,
  PATH lookup, `/bin/sh -c` and `/bin/hello`;
- `make posix-apps-smoke-arm64` and `make desktop-apps-smoke-arm64` — CLI and
  desktop Launchpad application tests.

The initial terminal cwd is `/` on the FAT32 data disk. Type commands directly
at `capax-sh>`; `help` shows the shell builtins and static utility list.

## Filesystem execution

QEMU full/desktop initrds use `u-full`, whose fallback executes static ELF files
from the mounted filesystem. A command with a slash is used as a path; a bare
name searches `$PATH` (default `/bin`). The rootfs image contains:

- `/bin/fshello` — test UI program with argv and exit status;
- `/bin/hello` — the existing C hello program;
- `/bin/sh` — the full POSIX shell ELF.

Examples:

```sh
/bin/fshello one two
fshello only
/bin/sh -c 'echo from-bin-sh'
ls /bin
```

The kernel adopts the new image in the same process via `SYSCALL_EXEC_IMAGE`;
shell redirection, pipelines and wait status therefore continue to work. The
writer currently accepts 8.3 names and the loader accepts static ELF up to
128 KiB (ADR-0184).

## Capax Apps

Bundles live under `/Applications` as `.app` directories with
`Contents/Info.capax` and `Contents/MacOS/<executable>` (see
[capax-apps.md](capax-apps.md)). The rootfs ships About, Calculator and Notes.
The desktop **Apps** icon opens a Launchpad discovered at runtime through
`apps --catalog`, with Refresh and clickable tiles; `open` handles bundles and
file-type associations.

```sh
apps
open /Applications/About.app
open /hello.txt
```

The FAT32 writer now emits long-name entries, so bundle directories and
`Info.capax` are real long names rather than 8.3 aliases.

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
- `/bin` and `/Applications` execution uses `u-full` for static ELF files up
  to 128 KiB; `execv` still uses initrd names, and there is no shebang, dynamic
  linker/shared libraries or executable permissions;
- apps run in the terminal window; there is no separate native window per
  bundle, code signing, sandbox/entitlements or update service;
- no dynamic linker/shared libraries, and the libc/POSIX surface is the subset
  described in [posix-conformance.md](posix-conformance.md);
- no POSIX terminal/display stack: the terminal/desktop are native services.

Common tools can be added incrementally as C utilities to `u-full`; the `/bin`
loader now makes standalone static C programs practical as well. A real
GNU-style port still needs a fuller libc and dynamic loading. Porting guidance
is in [c-porting.md](c-porting.md).

## H618 constraint

The 512 KiB H618 base initrd keeps the lean `u.elf` because it has only an
880-byte margin. The QEMU full/desktop images use `u-full.elf` without that
limit; filesystem ELF execution and `/bin` are currently QEMU full/desktop
features. Adding them to H618 requires first reducing the H618 image (for
example a production shell without test-only builtins and/or a smaller service
set).
