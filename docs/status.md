# capax status

**Current objective (2026-12-19): POSIX base (ADR-0075), Capax rename and standard filesystems (ADR-0093/0094).** The user requested a
POSIX layer, filesystem/VFS, C toolchain to rebuild POSIX applications, and base
utilities, with an architecture simpler than Linux. CAPAXFS v2 (hierarchical filesystem + path shell), service-local POSIX-style
open/read/write/close descriptors, a first source-level C toolchain
(`capax-cc`, crt0, minimal libc) C file I/O over the native FS protocol, a separate POSIX
personality/VFS service mediating fds and console input, and per-process
cwd/chdir plus mkdir/unlink/rmdir, a minimal C POSIX shell with builtins
and directory listing, native `spawn_caps` with a fifth argv capability and
C `main(argc, argv)`, an arm64 native fork mechanism, a multicall utility image
`u` with external shell dispatch, native process IDs, full capability-table
inheritance, C `fork`/`getpid`/`waitpid` with 1:1 native-PID mapping, and C `execv` with argv over the native exec mechanism, per-PID POSIX client
fd/cwd state with lazy parent cloning, and per-client POSIX reply endpoints are
implemented (ADR-0076 through ADR-0089); a reduced H618 serial initrd is used
(ADR-0090); an authoritative POSIX process server, signals, per-process stdio,
CoW fork, full libc and a POSIX.1 shell are **not** implemented or claimed yet.
H618 physical validation is deferred until the user tests the prepared images.
Capax is the current project name; the filesystem service now uses standard
FAT32 and ext4 through the existing VFS protocol (ADR-0094/0096/0098), with LFN names, POSIX paths and CWD up to 255 bytes via chunked IPC, and the H618 serial initrd region is 512 KiB (ADR-0095). A full POSIX-first UI remains open.

As of 2026-12-19. This is the authoritative list of what has been built and
verified; it is not a roadmap promise. Milestones are in `docs/plan.md`.

## Standard FAT32 backend and 512 KiB H618 serial initrd (2026-12-19)

- `user/fs-service` now mounts and serves a standard FAT32 volume through the
  existing path/fd protocol. CAPAXFS code and host `CAPAXFS2` checks were removed
  (ADR-0094). The no_std `fatfs` 0.3.0 path is vendored and patched for the pinned
  Rust toolchain (`vendor/README.md`).
- `tools/fat32.py` creates 64 MiB standard FAT32 images (BPB, FSInfo, backup
  boot, two FATs, root cluster) and verifies files by following FAT chains.
  Generated images pass `fsck_msdos -n`.
- A 16-sector write-through disk cache and directory-parent lookup keep the
  block IPC overhead bounded: `posix-dir` ~4.7 s, `posix-shell` ~8.2 s vs the
  initial >20 s runs; cache writes still reach the block device.
- ADR-0096 adds FAT32 LFN support: `alloc` in the custom sysroot, a 64 KiB heap
  in the FS service, `fatfs` LFN enabled, chunked names up to 255 bytes,
  staged POSIX paths up to 255 bytes and chunked getcwd for CWD up to 255
  bytes, plus LFN parsing in `tools/fat32.py`. The prior 8.3/52-byte limits
  are resolved.
- `require mkfs`: the OS does not format a blank disk at mount; test/demo targets
  create FAT32 volumes with `tools/fat32.py`.
- 64-bit user ELF stacks are 32 pages (128 KiB) with the same top guard page; the
  larger stack is needed by the FS service (ADR-0094).
- H618 serial initrd is padded to 512 KiB (`0x80000`) because the FAT32-sized
  userland archive grew to 279,872 bytes; serial DTS, checker and boot-script
  CRC-comment were updated. Physical H618 boot is still deferred (ADR-0095).
- Full CI at the FAT32-only milestone: **115.65 s**, **150 smoke OK**, **0 warnings**, **105 host tests**;
  `h618-check`/`h618-serial-check` pass. Ext4, LFN, POSIX process/signals and a
  POSIX-first UI remain next.

## FAT32 long file names (2026-12-19)

- `tools/build-sysroot.sh` now builds `alloc` from rust-src for every target;
  `fatfs` runs with LFN/alloc on; the FS service has a 256 KiB free-list heap and
  uses `DirEntry::file_name()`.
- Chunked protocol: FS/POSIX names, POSIX paths and CWD up to 255 bytes;
  inline limits 52 (name) and 48 (path) bytes; `MSG_FS_NAME_PART`,
  `MSG_POSIX_NAME_PART`, `MSG_POSIX_PATH_PART` and `MSG_POSIX_DATA_PART` use
  the same 64-byte message without overwriting client IDs.
- C `posix-file-smoke` uses a 63-byte name; C `posix-dir-smoke` uses a 67-byte
  name, verifies it through `opendir/readdir`, and `chdir`/`getcwd`/`rmdir` a
  58-byte directory; native terminal smoke uses a 57-byte name and
  host-verifies it after reboot. Host `tools/fat32.py` parses LFN entries.
- H618 reduced initrd is 444,944 bytes (below the 512 KiB limit at this
  checkpoint; section GC restored headroom).
- Full CI with full LFN/path/CWD chunking: **140.16 s**, **150 smoke OK**, **0
  warnings**, **105 host tests**.

## I1: POSIX ownership foundation and native-only image (2026-12-21)

- Added [ADR-0101](adr/0101-posix-ownership-security-and-optionality.md)
  (sole owner for PID/process/fd/cwd/stdio, native ids are not POSIX PIDs,
  credentials in the personality/VFS, POSIX optional, TCB limits, measured
  hot-path budgets) and [ADR-0102](adr/0102-generic-kernel-mechanisms.md)
  (capability-controlled thread upcall/interruption, TLS, VM, quotas/revocation;
  no POSIX policy in the kernel).
- Emended ADR-0075: generic thread notification/upcall and VM/TLS mechanisms
  are allowed only after their own ADR; POSIX signal disposition, PID namespace,
  fd/path and credential policy stay in user space.
- Native-only arm64 initrd: **296,376 bytes, 15 entries**, without `posix`, `sh`,
  `u` or C images. It boots the native shell, prints `help` and exits through
  CI (`native-smoke`). The POSIX image is 471,144 bytes / 24 entries.
- `native-smoke` depends only on the kernel build and native service images;
  it no longer builds the POSIX initrd. `init-smoke-kernel-arm64` is the
  separated kernel build target.
- No new kernel syscall or POSIX-policy change in this increment. The parked
  UDP `bind/sendto/recvfrom` WIP remains in a git stash and is not part of the
  tree.
- CI with `native-smoke`: **189.54 s**, **157 smoke OK**, **0 warnings**,
  **105 host tests**. Native-only image 296,376 bytes/15 entries; POSIX image
  471,144 bytes/24 entries; H618 base 386,944 bytes.
- **Performance baseline is not yet measured.** The next sub-increment is the
  HVF/KVM baseline harness and hop/copy counters; no performance number is
  claimed from QEMU TCG.


## I81: Capax Apps and Launchpad (2027-01-02)

- Added a macOS-inspired bundle model under `/Applications`: `Name.app` with
  `Contents/Info.capax` (name/version/executable/icon/description/types) and
  `Contents/MacOS/<executable>`. The FAT32 writer now emits LFN entries so
  bundle paths and `Info.capax` are real long names.
- Added `apps` (list), `apps --catalog` (desktop protocol) and `open`
  (bundle launch, file-type association, `CAPAX_APP*` environment) to
  `u-full`. Example apps: About, Calculator and Notes (`.txt`/`.md` viewer and
  note writer).
- Added a dynamic desktop Launchpad: the Apps icon queries the shell with
  `apps --catalog`, captures the response without displaying it, drops the
  prompt, renders clickable app tiles with icons, supports Refresh,
  mouse/number-key launch and Esc/outside close. Launching an app echoes
  `open <bundle>` into the terminal and replaces the `u` helper with the app.
- Added `posix-apps-smoke` (CLI apps/catalog/open, runtime-installed `Hello.app`,
  Notes/Calculator, file association) and `desktop-apps-smoke` (Rust desktop
  QMP mouse: Apps → catalog → Refresh → About). Added `apps-demo` screenshots
  and a persistent `userland-demo.img` with `userland-demo-reset`.
- Fixed the PPM converter's whitespace handling (it ate a leading `0x0a` data
  byte in screenshots), needed by the Launchpad demo.
- CI (TCG): **335.51 s, 162 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~134 s; full initrd 717,384, desktop 653,312, H618 523,408 (**880-byte
  margin**); u-full.elf 82,560, about/calc/notes ELFs 8,776/12,864/12,864,
  desktop.elf 24,928, rootfs.img 64 MiB.
- Limits: apps are terminal-hosted in the single terminal window; static arm64
  ELF <=128 KiB; no signing, sandbox/entitlements, native app windows, bitmap
  icons or update service. Bundle discovery is runtime through the POSIX shell
  and assumes an idle shell for Refresh. H618 remains lean.

## I80: filesystem ELF execution and `/bin` (2027-01-01)

- Added arm64 `SYSCALL_EXEC_IMAGE` (0x3d): copy at most 128 KiB of ELF bytes
  from user memory into a BSS staging buffer (atomic single-exec guard), load
  it with the normal image loader, switch the address space/context, preserve
  capabilities and deliver the optional argv endpoint in x0.
- Reset the process upcall vector when replacing an image, in both the named
  `SYSCALL_EXEC` and new memory exec paths. Without this, a filesystem `/bin/sh`
  received its child-exit SIGCHLD at the previous `u` image's upcall entry and
  faulted.
- `u-full` now resolves explicit filesystem paths and bare names via `$PATH`
  (default `/bin`), reads a static ELF, builds argv/environment and adopts it
  with `SYSCALL_EXEC_IMAGE`. The shell, libc and lean `u.elf` are unchanged.
- Added `fshello`, a stdlib-only FAT32 writer (`tools/fat32.py write`, 8.3
  names), rootfs `/bin/fshello`, `/bin/hello`, `/bin/sh`, and the
  `posix-fs-exec-smoke`, `userland-demo` (rootfs), `fs-exec-demo` targets plus
  the `fs-exec-demo` screenshot.
- CI (TCG): **337.17 s, 160 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~137 s; full initrd 709,192, desktop 636,928, H618 523,408 (**880-byte
  margin**); u-full.elf 74,368, fshello.elf 8,768, rootfs.img 64 MiB.
- Limits: arm64 only; static ELF <=128 KiB; no dynamic loader/shebang/ET_DYN;
  filesystem exec is exposed through `u-full`, not direct shell `exec file` or
  arbitrary `execve`; no POSIX signal-disposition reset for filesystem exec;
  rootfs writer supports 8.3 names and not FSInfo; H618 remains lean.

## I79: basic `sed` and core utilities (2027-01-01)

- Added a self-contained `sed` to `u-full`: BRE-like regex (literals, `.`, `*`,
  `^`, `$`, byte classes/ranges/negation, escapes), `s///` with `g`/`p`,
  `p`/`d`/`q`, line/`$`/regex addresses, comma ranges, `!`, `-n` and repeated
  `-e`; replacement supports `&` and backslash escapes.
- Added UTC `date` with `+%Y/%m/%d/%H/%M/%S/%s/%%` formats, integer `expr`
  (`+ - * / %`, parentheses, unary minus, comparisons), `stat` (`-c
  %n/%s/%F/%%` plus a default form), and `kill` (`-SIGNAL`/`-s SIGNAL`,
  numeric/common names). Added shell smoke coverage for sed/date/expr/stat.
- CI (TCG): **334.87 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~139 s; full initrd 705,096, desktop 632,832, H618 523,408 (**880-byte
  margin**); u-full.elf 70,272.
- Limits: `sed` has no hold space, labels, captures/backrefs, `a/i/c/y`, `n/N/D/P`,
  `-f` or arbitrary occurrence counts; `date` is UTC-only with a small format
  subset; `expr` is integer-only; `stat`/`kill` are minimal. Still missing
  `awk`, `vi`, `less`, `diff`, `tar`, `gzip`, `make`, `ps`, network clients,
  `/bin` filesystem ELF execution/PATH, dynamic linking and other CPU C
  toolchains. H618 remains lean.

## I78: minimal full userland with common tools (2027-01-01)

- Split the multicall utility image: QEMU full/desktop initrds now use
  `u-full.elf` as `u`; the 512 KiB H618 base keeps the lean `u.elf`.
- Added full-image tools: `cut`, `uniq`, `tee`, `find`, `xargs`, `od`, `rev`,
  `tac`, `fold`, `nl`, `paste`, `yes`.
  - `find -name/-type`, `xargs -n` (child `u` execution);
  - cut character/field lists, uniq counts, tee append, od hex/char, line
    reversal/folding/numbering/pasting.
- Added shell smoke coverage for the new tools, the interactive
  `make userland-demo` alias, and `docs/minimal-userland.md` documenting the
  tool set, missing tools, and the full/lean split.
- CI (TCG): **314.92 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~124 s; full initrd 688,712 (28 entries), desktop initrd 616,448, H618 base
  523,408 (**880-byte margin**), native 312,760; u-full.elf 53,888, u.elf
  37,448, sh.elf 99,128, portcheck.elf 25,160.
- Limits: these are Capax C implementations in the multicall image, not GNU or
  BusyBox sources; still no sed/awk/vi/less/diff/tar/gzip/make/date/expr/stat/
  kill/ps/network clients, no `/bin` ELF tree/filesystem exec/PATH, no dynamic
  loader, and H618 remains lean.

## I77: C portability harness (2027-01-01)

- Added `user/posix/examples/portcheck.c`, compiled standalone by `capax-cc` and
  included only in the QEMU initrd (H618 unchanged): stdio/snprintf/malloc,
  environment APIs, file/stat/directory operations, cwd/getpid, signal+raise,
  fork+pipe+wait with status, and pthread create/join.
- Added `run portcheck demo` to the full POSIX shell smoke (checks the final
  `capax-portcheck: ok` marker) and wrote `docs/c-porting.md` with the supported
  subset, compile/run flow, porting checklist and limits.
- CI (TCG): **335.46 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  672,272 bytes (28 entries), H618 base 523,408 bytes (**880-byte margin**),
  portcheck.elf 25,160, sh.elf 99,128, u.elf 37,448, terminal.elf 16,736. Shell
  smoke ~123 s in CI.
- Limits: static arm64 only; no dynamic linker/shared libraries; no filesystem
  exec/PATH; incomplete libc/POSIX (no qsort/getopt/isatty/scanf, locale,
  floating-point printf, termios/ioctl); fork arm64 only; basic pthreads/signals;
  no GUI-over-POSIX or other CPU C toolchains.

## I76: command substitution, pipeline redirections and Unix demo (2027-01-01)

- Added POSIX shell `$(...)`: nested/quoted/escaped command substitution via
  fork+pipe+drain+wait, trailing-newline removal, quote-aware field protection,
  unquoted-newline folding, 511-byte command and 1023-byte output limits.
- Added per-stage pipeline redirections (`<`, `>`, `>>`) for up to four external
  utility stages, with explicit redirection overriding pipe wiring.
- Added native-terminal local input echo (printable/newline/CR/backspace) so
  interaction and screenshots show typed commands; serial output logging is
  unchanged.
- Added the reproducible `make unix-demo` target: it boots the arm64 desktop,
  types a scripted Unix/POSIX session, verifies outputs and captures
  `out/arm64/unix-demo.png`; session and screenshot are in
  `docs/unix-demo.md` and `docs/unix-demo.png`.
- Tests: command substitution forms (quotes, spaces, parenthesized `)`, nested,
  trim, assignment/positional), pipeline `>`/`<`/3-stage/append redirection;
  desktop, desktop-posix, desktop-mouse and m4a-terminal smoke tests remain
  green.
- CI (TCG): **328.70 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  647,088 bytes, desktop initrd 600,008, H618 base 523,408 bytes (**880-byte
  margin**), native 312,760; sh.elf 99,128, u.elf 37,448, terminal.elf 16,736.
  Shell smoke ~128 s in CI.
- Limits: no backticks/arithmetic/status propagation for `$()`; command
  substitution is text/1023-byte limited and its lexical parenthesis scan can be
  confused by shell constructs containing `)`. Pipeline stages remain external
  `u` utilities only, one `<`/`>` per stage, no stderr/here-doc. H618 has under
  1 KiB of initrd headroom, so further shell/terminal growth needs an image-size
  reduction (e.g. a production shell without test-only builtins).

## I75: `tr` base utility (2027-01-01)

- Added `u tr`: translation, `-d` delete, `-s` squeeze (including `-ds`),
  `--`, ranges `a-z`, escapes (`\n`, `\t`, `\xHH`, octal, `\\`), SET2 padding
  and byte-wide mapping with 256-byte stream buffers.
- Tests via shell pipelines: translation, ranges, deletion, squeeze, digit
  deletion, escapes, set-to-set mapping and `--`.
- CI (TCG): **314.75 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  642,992 bytes, H618 base 519,312 bytes (**4,976-byte margin** under 512 KiB),
  native 312,760; sh.elf 95,032, u.elf 37,448. Shell smoke ~116 s in CI.
- Limits: no complement `-c`, file operands (stdin only), character/equivalence
  classes, locale/multibyte or set options; sets max 511 expanded bytes; H618
  initrd headroom is now only ~4.9 KiB.

## I74: shell `case` and pattern matching (2027-01-01)

- Added `case WORD in PATTERN [| PATTERN]...) ... ;; ... esac` with same-line
  pattern/command, multi-line branches, final branch without `;;`, and inline
  commands after `)`.
- Pattern matching supports `*`, `?`, bracket classes with ranges and `!`/`^`
  negation, alternation, and default `*`; quoted glob metacharacters are now
  protected in expansion and match literally. WORD/pattern expansion and branch
  status are handled.
- Raw parsing recognizes `;;` as a distinct terminator; control-depth/dispatch
  and skip logic recognize `case`/`esac`; nested if/while/for/until/case are
  tracked. Tests cover exact/wildcard/bracket/alternation/default, quoted
  wildcard and spaces, variable patterns, status/no-match/empty branches,
  same-line/multi-line, case-in-if, branch-body-if and nested cases.
- CI (TCG): **301.32 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  638,896 bytes, H618 base 515,216 bytes (~9 KiB margin), native 312,760;
  sh.elf 95,032, u.elf 33,352. Shell smoke ~111 s in CI.
- Limits: no `;&`/`;;&`, no POSIX character classes/collating symbols, no glob
  expansion in command words, and compound commands cannot start immediately
  after a same-line `)`; non-final branches require `;;`.

## I73: heap-backed environment storage (2026-12-31)

- Replaced the fixed 1 KiB environment arena with `malloc`/`free` entries and a
  parallel ownership bit per `environ` slot. Startup pointers and `putenv`
  strings remain caller-owned; `setenv` allocations are freed on replacement,
  `unsetenv`/`clearenv`, with allocation-before-free for self-referential values.
- Added `envstress` (200 updates of a 120-byte variable, then unset) and extended
  `putenvtest` to `clearenv` both caller-owned and owned entries.
- CI (TCG): **365.30 s, 159 smoke OK, 0 warnings, 107 host tests**; images
  unchanged (full 634,800, H618 511,120 (~13 KiB margin), native 312,760,
  sh.elf 90,936, u.elf 33,352); shell smoke ~124 s in CI.
- Limits: no environment lock/thread safety; 32 entries; ownership tracking
  excludes direct `environ` mutation/caller mutation of putenv strings; startup
  environment stays in `argument_storage`.

## I72: assignments and `read` (2026-12-31)

- Shell command parsing now recognises leading `NAME=value` words:
  - assignment-only lines persist via `setenv` (multiple assignments supported);
  - command prefixes save the old environment, run with the temporary values,
    and restore in reverse order while preserving the command status.
  - quoted/spaced values work; limits are 8 assignments, 63-byte names and
    511-byte values.
- Added `read`: variable-name parsing (default `REPLY`), `-r` accepted as a
  no-op, stdin/stdout redirection via the shared helper, CR/LF trimming, space/tab
  splitting with the last variable taking the remainder, EOF returning 1 and
  empty lines returning 0.
- Tests: standalone/multiple/quoted assignments, temporary prefix values and
  restoration, temporary absent variables, `read` one/multi-variable, default
  `REPLY`, EOF status and `-r`.
- CI (TCG): **330.34 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  634,800 bytes, H618 base 511,120 bytes (~13 KiB margin), native 312,760;
  sh.elf 90,936, u.elf 33,352. Shell smoke ~119 s in CI.
- Limits: all shell variables are environment variables (setenv), no local
  distinction; prefix assignments are not supported before pipelines; unquoted
  assignment RHS values undergo normal field splitting; environment storage was a
  fixed arena (ADR-0147); resolved by I73 with heap-backed owned entries. `read` has no
  IFS/backslash continuation/prompt options, 16 vars and a 511-byte line.

## I71: `printf`, `set --` and positional lists (2026-12-31)

- Added `u printf`: `%s/%b/%c/%d/%i/%u/%o/%x/%X/%%`, `- + space # 0` flags,
  width/precision, format escapes, `%b` escapes, decimal/hex/octal and
  character-constant numbers, missing-argument defaults, format reuse, and a
  1024-byte output buffer.
- Shell `set [--] ARG...` sets/clears positional parameters (quoted values
  preserved, 16 slots, unsupported options rejected); `$*`/`$@` and `${*}`/
  `${@}` expand positionals, with quoted `$*` as one field and quoted `$@` as
  separate fields under space-based splitting.
- Tests: `set --`, shift, clear, quoted values; `echoargs` with quoted/unquoted
  `$*`/`$@`; printf conversions, flags, precision, hex input, `%b`, format
  reuse and multi-line output to files.
- CI (TCG): **324.09 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  630,704 bytes, H618 base 507,024 bytes (~17 KiB margin), native 312,760 bytes;
  sh.elf 86,840, u.elf 33,352. Shell smoke ~114 s in CI.
- Limits: printf has no floating point, `*` width/precision, locale, `%q` or
  overflow checks; `set` has no variable listing/options; no IFS and no
  empty-`"$@"` boundary handling; `$@`/`$*` use spaces only.

## I70: shell `elif` and control-flow status (2026-12-31)

- `if` scanner now collects multiple branches (`if` plus up to 8 `elif`),
  optional `else`, and matching `fi`, tracking nested if/while/for/until depth.
  Execution evaluates branches in order, stops at the first true condition, and
  runs `else` only if none match; break/continue/return/exit flags propagate.
- Control blocks now update `shell_last_status` from their final result, so
  `$?` after `if`/`while`/`for`/`until` is correct (no-match `if` with no
  `else` returns 0; a matched body's false returns 1).
- Tests cover first-true `elif`, multiple `elif`, `else`, no-match status,
  false body status, nested `elif`, standalone `if` status, and multi-line
  `/elif-multi.sh`.
- CI (TCG): **314.89 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 626,608, H618 502,928, native 312,760, sh.elf 86,840); shell
  smoke ~101 s standalone / ~108 s in CI.
- Limits: max 8 branches, each `then` a separate raw segment, no `case`,
  `elif` outside `if`, or `[[ ... ]]`; syntax-error/signal paths keep historical
  best-effort status.

## I69: eval, function-call redirection and restorable stdio (2026-12-31)

- Shell functions now support `<`/`>`/`>>` on calls through a shared save/restore
  helper; nested function/eval redirects restore in stack order. Added an `eval`
  builtin (decoded argument joining, list/if/status/nested function calls,
  direct redirection). Tests: `outfunc` output redirect with `$?=4`; `showin`
  stdin+stdout redirect producing `input-data`; `eval` plain/sequence/if/false/
  function-call cases and direct eval redirect (`eval-redir`).
- POSIX stdio ownership: implicit default stdio can now be duplicated; `dup2`
  into 0/1/2 allocates an owned stdio app fd and returns it, libc caches that fd,
  and `MSG_POSIX_STDIO_RESET` restores implicit default (fixing shell stdin line
  reads after redirect). An explicit `dup2` source can be closed safely.
- CI (TCG): **316.41 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  626,608 bytes, H618 base 502,928 bytes (~21 KiB margin), native 312,760 bytes;
  sh.elf 86,840. Shell smoke ~101 s.
- Limits: stderr redirection, direct redirection on builtins other than
  eval/functions, pipeline function calls, eval >1023-byte command text and
  command substitution/arithmetic remain unimplemented.

## I68: shell functions and fork COW/barrier (2026-12-31)

- Shell functions: definitions `name() { ...; }` with standalone `}` closing,
  body reconstruction preserving `;`/`&&`/`||`, a table of 8 functions (2048-byte
  bodies), positional arguments per call (16 max) with save/restore, and
  `return [N]` valid only inside a function. Calls reject redirection and are
  not accepted in pipelines; no `function` keyword, `local`, `$@`/`$*` or
  exported functions.
- Fork robustness: arm64 syscall user-write validation and copy now break COW
  pages (`user_page_make_writable` -> `handle_cow_write_fault`) before copying;
  a notification barrier prevents the child from returning from `fork()` before
  the parent's POSIX fd-table registration completes. Child registration
  failure exits 125; success/failure is signalled with notification bits 1/2.
- Tests: sync `hello` inline function with arguments/`$#`/`return 7`; `args`
  multi-argument function; multi-line `/func.sh` with `greet()`, `return 3`,
  `result=$?`; existing control-block redirect, for/while, fork and pipeline
  tests cover the COW/barrier path. The shell smoke runs ~94 s under TCG.
- CI (TCG): **395.84 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  622,512 bytes, H618 base 498,832 bytes (~25 KiB margin), native 312,760 bytes;
  sh.elf 82,744.
- Limits: no `function` keyword/local/export; no redirection on calls or
  pipeline function calls; first `}` closes a function body; multi-line brace
  accumulation requires a standalone `{` token; no recursion depth check.

## I67: shell positional parameters and shift (2026-12-31)

- Added global positional state: `$0` program/script name, `$1`..`$9` and
  `${0}`..`${9}`, `$#`/`${#}`, populated by `sh FILE [ARG...]` and
  `sh -c COMMAND [NAME [ARG...]]`; interactive startup defaults to
  `capax-sh`/none.
- Added `shift` (single shift; errors with no positionals); expansion happens
  per command through the existing protected-value path.
- Tests: `/params.sh` with literal `$0/$1/$#` and `shift` run as
  `run sh /params.sh alpha beta`; `$0=/params.sh`, `$1=alpha`, `$#=2`, then
  `$1=beta`, `$#=1`; `sh -c ... name alpha beta` gives `$0=name`, `$1=alpha`,
  `$#=2`.
- CI (TCG): **278.84 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  618,416 bytes, H618 base 494,736 bytes (~29 KiB margin), native 312,760 bytes;
  sh.elf 78,648.
- Limits: no functions/return/`set --`, no `$@`/`$*`/`${10}`, `source FILE`
  ignores extra args, 16 positionals/95-byte values, no `shift N` or local
  variables.

## I66: base utility expansion (2026-12-31)

- `wc` gained `-l/-w/-c` (combined flags; no options keeps all fields).
- Added `sort` (bytewise insertion sort, `-r`), `uname` (fixed Capax identity,
  `-s/-n/-r/-v/-m`/`-a`), `mkdir -p` and `rm -r`.
- The shell builtin `mkdir` now supports `-p` so it does not shadow the
  utility. `rm -r` closes each directory before recursing because libc has only
  two DIR slots; arbitrary depth works.
- Tests: `wc` counts `1/2/8`; sorted `c/a/b` head/tail, reverse sort and
  `3 3 6`; `mkdir -p /tree/a/b`, test, `rm -r /tree`, test absence; `uname` and
  `uname -m`.
- Shell smoke timeout raised to 300 s (standalone run about 73 s).
- CI (TCG): **279.41 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 618,320; H618 494,640; native 312,760; sh.elf 78,552;
  u.elf 29,256).
- Limits: sort is O(n²) with no numeric/key/multi-input options; wc prints no
  filename and accepts one input; mkdir -p/rm -r take one path; rm has no -f or
  symlink handling; uname is hardcoded.

## I65: break, continue and until (2026-12-31)

- Added `break`/`continue` builtins with a shell loop-depth counter:
  - outside-loop use is an error; inside loops they set request flags;
  - the range executor stops at flag boundaries, and `if`/loop bodies skip
    ranges when a keyword-rest command set a flag;
  - the owning loop consumes break/continue; nested loops let the innermost
    loop consume its flags.
- Added `until CONDITION; do BODY; done` as control kind 6 (same scanner/depth
  matching as while, inverted condition).
- Tests: break over three values writes only two entries (`2 2 16`), continue
  writes only `a`/`c` (`2 2 14`), and `until test -f /until.txt` runs one
  iteration; prior for/while/nested tests stay green.
- CI (TCG): **264.03 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  618,320 bytes, H618 base 494,640 bytes (~29 KiB margin), native 312,760 bytes;
  sh.elf 78,552.
- Limits: no numeric break/continue levels, no return/functions, no
  select/arithmetic, flags are process-global and loops still lack IFS/globbing/
  positional parameters.

## I64: shell for loops (2026-12-31)

- Added `for NAME in WORDS; do BODY; done` using the per-command expansion
  path; raw word lists are tokenized with quote/escape awareness, each token is
  expanded and decoded to one loop value, and the loop variable is set via
  `setenv` before each iteration.
- `for` is control kind 5; type-stack scanners handle for/while `done` and if
  `fi`, so nested for/if/while blocks work. Nested detection and short-circuit
  skipping cover for blocks; `shell_control_depth` counts for openers.
- Tests: a 3-value loop produces 3 lines/18 bytes and contains `for-c`; a
  nested loop produces 4 lines/12 bytes and `b2`; a quoted `"a b"` is one value
  producing `[a b]`. Shell timeout raised to 180 s.
- CI (TCG): **260.21 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 614,224; H618 490,544; native 312,760; sh.elf 74,456).
- Limits: no positional parameters (`for NAME; do` is an empty list), no IFS
  field splitting, globbing, command substitution or arithmetic; no
  break/continue; 1024-byte header/word list; 4096-byte block and 2048-byte
  single-command caps.

## I63: per-command shell expansion (2026-12-31)

- Added `shell_split_raw`: splits raw text on unquoted newline/`;`/`&&`/`||`,
  respects quotes/escapes, strips word-start `#` comments, leaves single `|`
  for pipelines.
- The control parser now works on raw segments; `shell_execute_simple` expands
  one command immediately before execution. Conditions and `then`/`else`/`do`
  commands use it; while conditions and bodies are re-expanded every iteration.
- Keyword recognition is now pre-expansion (quoted/variable-produced `if` is not
  a keyword), matching POSIX lexical rules.
- Shell smoke timing checks: `if true; then false; echo $?; fi` -> `1`; a
  variable changed inside an if body is visible to the following echo; a while
  condition changing in the body terminates the loop.
- Fixed intermittent shell-smoke timeouts: `tools/qemu.py --strip-task-exit`
  now blanks task-exit text with same-length spaces instead of deleting it, so
  the script matching offset no longer shifts when a partial line completes.
  Four consecutive standalone shell runs and the full CI passed.
- CI (TCG): **250.86 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 614,224; H618 490,544; native 312,760; sh.elf 74,456).
- Limits: no `for`/`elif`/functions/subshells; conditions remain one segment;
  no backslash-newline or fully general multiline quotes; 32-segment and
  4096-byte limits.

## I62: nested shell control blocks (2026-12-31)

- Normalize `then CMD` / `else CMD` / `do CMD` into a bare keyword plus a
  following body segment, preserving operators; this makes `then if ...` and
  `else if ...` nested blocks and fixes operator handling after the keyword.
- Raise command-list capacity from 16 to 32 segments.
- Replace flat control parsing with a recursive range executor and type-stack
  scanners for matching `if`/`while`/`fi`/`done`; nested bodies execute through
  the same range executor, and short-circuited nested blocks are scanned
  without execution.
- Tests: nested if-then, nested if-else and an if inside a while body all print
  their markers; prior single-line/multi-line control tests remain green.
- CI (TCG): **249.17 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  614,224 bytes, H618 base 490,544 bytes (~33 KiB margin), native 312,760 bytes;
  sh.elf 74,456.
- Limits: expansion timing remains block-start (variable/$? changes inside a
  block are not re-expanded); conditions are one segment; no elif/for/functions/
  subshells; 32 segments and 4096-byte block/expansion caps; fi/done must be
  bare.

## I61: multi-line shell control blocks (2026-12-31)

- Added `shell_control_depth`: counts `if`/`while` openers and `fi`/`done`
  closers only at command starts, respecting quotes, escapes and comments.
- `shell_run_file` accumulates raw lines in a 4096-byte block until depth 0
  (4096 expanded limit); interactive input uses the same accumulator and a
  `> ` continuation prompt.
- `execute_text` now splits input into lines, expands each line independently,
  joins non-empty results with `;`, and runs the existing control-list parser;
  this makes comments line-local inside blocks.
- Shell smoke timeout raised to 120 s.
- Tests: multi-line if script with a comment line, multi-line while script
  driven by a file, and interactive multi-line if with `> ` prompts; existing
  single-line control tests remain green.
- CI (TCG): **248.74 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 610,128; H618 486,448; native 312,760; sh.elf 70,360).
- Limits: no nested control parsing, no elif/for/functions/subshells; block
  lines expand when the block starts (variable/$? changes inside the block do
  not affect later line expansions); no quoted multiline strings or
  backslash-newline; 4096-byte block and expansion caps.

## I60: single-line if and while (2026-12-31)

- Added `if CONDITION; then BODY; [else BODY;] fi` and
  `while CONDITION; do BODY; done` parsed over the command-list segments.
- `then`/`else`/`do` may carry a following command; `fi`/`done` must be bare.
  Conditions are one simple command/pipeline; bodies honor `;`/`&&`/`||`.
- Top-level short-circuit skips whole control blocks; status semantics follow
  the body/else or 0 when nothing ran.
- Tests: if-true, if-false-with-else, if-test, while-false, and a file-driven
  while loop that prints once and removes `/while.txt`.
- CI (TCG): **224.16 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  610,128 bytes, H618 base 486,448 bytes (~37 KiB margin), native 312,760 bytes;
  sh.elf 70,360.
- Limits: single-line only, no nesting/elif/for/functions/subshells, conditions
  cannot contain their own command lists, no multi-line blocks, no arithmetic
  or positional parameters.

## I59: shell command lists and `test`/`[` (2026-12-31)

- Shell command lists: `;`, `&&`, `||` with short-circuit after expansion on
  the protected representation; single `|` remains a pipeline. `;`/`&` now
  belong to the protected syntax set, so quoted/escaped/expanded values stay
  literal; comments after separators work.
- Added multicall `test`/`[` (unary -e/-f/-d/-r/-w/-z/-n, string =/!=, integer
  comparisons, `!`, one-string form, bracket closing requirement).
- `tools/qemu.py --strip-task-exit` ignores asynchronous
  `capax: task exit code=N` lines only during shell-script matching; shell
  smoke uses it. An initial CI run failed because one such line split the
  two-file `cat` output; the test now counts `cat file1 file2 | wc` and the
  runner option prevents recurrence.
- Tests: `test -d /dev && echo test-ok`, `[ -d /dev ] && echo bracket-ok`,
  `false || echo or-ok`, `true && echo and-ok`, suppressed `true ||`/`false &&`
  branches, `false; echo semicolon-ok`, literal quoted/escaped semicolons.
- CI (TCG): **227.34 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  606,032 bytes, H618 base 482,352 bytes (~41 KiB margin), native 312,760 bytes;
  u.elf 29,256, sh.elf 66,264.
- Limits: no `if`/`while`/`for`, functions, subshells, background, multiline
  blocks; `test` lacks -a/-o, `[[ ]]`, regex and signed/overflow parsing; 16
  command-list segments and 4 pipeline stages.

## I58: directory replacement in rename/mv (2026-12-31)

- `rename`/`mv` now replace an empty destination directory with a source
  directory on FAT32 and ext4; file/directory type mismatches are rejected and
  a non-empty destination directory is not replaced.
- FAT32 uses its existing type/remove/retry path; `fatfs` directory removal
  rejects non-empty targets.
- ext4 checks destination emptiness with `fuse_readdir`, removes via
  `fuse_rmdir`, decrements the parent link count (the crate's `fuse_rmdir`
  does not), and then runs the existing move logic.
- Tests: `dir.c` creates a non-empty source and empty destination, renames,
  checks the source disappeared and child survived, and checks that a non-empty
  destination is rejected. Both FAT32 and ext4 dir targets pass.
- CI (TCG): **238.63 s** (host load; shell smoke 41 s), **159 smoke OK, 0
  warnings, 107 host tests**; image sizes unchanged (full 601,936; H618
  478,256; native 312,760; fs.elf 128,704).
- Limits: destination must be empty, non-atomic replacement, no links, no
  cross-filesystem rename, ext4 standalone rmdir link-count accounting remains
  partial, FAT case-only may no-op, open FDs path-based.

## I57: read-only `/dev/block0` POSIX bridge (2026-12-31)

- FS service exposes a special read-only `/dev/block0` fd backed by the block
  service (the device-manager-classified block handler).
- `stat`/`fstat` report `S_IFBLK` 0444; read fetches 512-byte sectors through
  the block service; `lseek` supports `SEEK_SET`/`SEEK_CUR`; writes and
  non-read-only opens are rejected.
- POSIX service lists `block0` under `/dev` and synthesizes its block stat;
  open/read/lseek route through the existing FS protocol.
- Tests: `ls /dev` asserts `null/zero/console/block0`; `devtest` checks block
  stat, read, lseek-to-zero read and `O_RDWR` rejection.
- CI (TCG): **201.13 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 601,936; H618 478,256; native 312,760; fs.elf 128,704).
- Limits: hardcoded single node, read-only, no capacity/ioctl/partitions, no
  generic POSIX device registry or writes, no other device classes, 32-bit
  offsets, no `SEEK_END`.

## I56: pthread detach, keys and timed wait (2026-12-31)

- Added `pthread_detach`/`pthread_equal`; joins reject detached/unused slots;
  a later `pthread_create` reclaims done detached slots.
- Added eight thread-specific keys with optional destructors, per-slot values
  (including the main thread), runner on thread exit up to four rounds.
- Added `pthread_cond_timedwait`: current clock deadline, 1 ms polling,
  `ETIMEDOUT`, mutex reacquisition.
- `pthreadtest` verifies equal/self, keys, destructor, retained main value,
  timed wait and detached-join rejection; shell smoke runs it after threadtest.
- CI (TCG): **199.97 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 601,936; H618 478,256; native 312,760; sh.elf 66,264).
- Limits: no cancellation/attributes/rwlocks/once; key creation is not
  synchronized with running threads; main-thread destructors do not run;
  polling join/mutex/cond; still four static slots.

## I55: putenv/clearenv and utility option polish (2026-12-31)

- libc gained pointer-based `putenv` and `clearenv`; shell test builtin
  `putenvtest` verifies putenv/getenv/clearenv and the missing lookup.
- `u` gained `env`, all/multiple-name `printenv`, multi-file `cat`, and
  `echo -n`; shell help updated.
- Tests: `env|grep CAPAX_ENV`, `printenv|grep QUOTED`, `cat` two 3-line files,
  `echo -n nonl > /nonl.txt` + `wc` -> `0 1 4`, and `putenvtest` at the end.
- CI (TCG): **187.99 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  601,936 bytes, H618 base 478,256 bytes (~45 KiB margin), native 312,760 bytes;
  sh.elf 66,264, u.elf 25,160.
- Limits: putenv stores caller pointer; env only prints; no cat options; echo
  only `-n`; no default environment/PATH.

## I54: `O_APPEND`, `O_EXCL` and shell `>>` (2026-12-31)

- Added `O_EXCL`/`O_APPEND` to `fcntl.h` and the FAT32/ext4 FS service.
- `O_CREAT|O_EXCL` rejects an existing file; `O_APPEND` writes at end of file
  (FAT seek, ext4 current size) and updates the service fd offset.
- `fopen("a")` now sets `O_APPEND`.
- Shell redirection recognizes unquoted `>>` and passes an append flag to the
  redirected child (append instead of truncate).
- Tests: C opens an existing file `O_APPEND`, verifies `ab`, checks O_EXCL
  failure/success and prints `capax-append: ok` on FAT32 and ext4; shell smoke
  appends two lines with `>>` and verifies `cat`.
- CI (TCG): **198.36 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  597,824 bytes, H618 base 474,144 bytes (~49 KiB margin), native 312,760 bytes.
- Limits: no O_SYNC/O_DIRECTORY/O_CLOEXEC; append uses FS size, not an atomic
  protocol; `>>` is outside pipeline stages; no append for special devices.

## I53: file replacement in rename/mv (2026-12-31)

- `rename`/`mv` now replace an existing regular file on FAT32 and ext4.
- FAT32 first tries the rename; if a different target exists, it removes the
  target file and retries (a same-entry/alias success is never destroyed).
- ext4 removes the target file with `fuse_unlink` in its parent, then runs the
  existing add/remove path. Both paths are non-atomic remove-then-rename.
- Directory replacement, hard links and symlinks remain unsupported.
- Tests: C creates source (`new`) and target (`old`), renames source onto
  target, verifies source gone and target content, prints
  `capax-rename-replace: ok`; FAT32 and ext4 targets both pass.
- CI (TCG): **195.75 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 593,728; H618 474,144; native 312,760; fs.elf 128,704).
- Limits: non-atomic replacement; no directory or link semantics; generic
  errno; FAT case-only may no-op; open FDs remain path-based.

## I52: base utilities and shell comments (2026-12-31)

- Shell expansion now treats an unquoted `#` at a word start as a comment;
  quoted, escaped, in-word and expansion-produced `#` remain literal.
- Added `u` utilities: `cp`, `tail [-n N]`, `seq`, `sleep`, `basename`,
  `dirname`. Help and the shell utility list were updated.
- Shell smoke gained seq/tail/cp/basename/dirname/sleep/comment tests and its
  target timeout was raised from 60 to 90 seconds for TCG headroom.
- CI (TCG): **195.11 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  593,728 bytes, H618 base 474,144 bytes (~49 KiB margin), native image 312,760
  bytes; sh.elf 62,152 bytes, u.elf 25,160 bytes.
- Limits: `cp` is single-file/no options; `tail` buffers the whole input;
  `seq` has no negative/step forms; `sleep` is whole seconds only; comments do
  not imply control flow or shebang support.

## I51: non-interactive `sh FILE` and `sh -c` (2026-12-31)

- Factored the script loop into `shell_run_file`; `source`/`.` now reuse it.
- C shell entry point accepts argv: `sh FILE` runs a script; `sh -c STRING`
  executes one string; no argv remains interactive. Non-interactive modes print
  no ready banner or prompt and return the command status.
- C shell `run sh FILE` / `run sh -c STRING` exercise these modes with
  environment propagation and normal child caps.
- Tests: saved `/script.sh` run via `run sh /script.sh > /sh.out` and
  `run sh -c "echo sh-c-ok" > /sh.out`, verified with `cat`; source/`$?` tests
  remain green.
- CI (TCG): **186.21 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 589,632; H618 470,048; native 312,760; sh.elf 62,152).
- Limits: no shebang/direct script exec, no positional parameters/`$0`,
  `-c` ignores extra arguments, no `sh -s`/stdin scripts, control flow,
  comments, functions or line continuation.

## I50: HVF performance budget gate (2026-12-31)

- Added `tools/perf-hvf-budgets.json` and `tools/perf-gate.py`, plus
  `make perf-hvf-check` / `perf-hvf-check-arm64`. The target builds into
  `out/arm64`, runs the full HVF perftest, and fails on p50/p99, timer-overhead
  or full-duration budget violations.
- The gate is intentionally not part of `make ci` (CI is TCG and must stay
  host-independent). The parser strips the kernel's interleaved task-exit line
  so split `waitpid` digits are rejoined before matching.
- Final HVF run: **PASS**; full perftest **702 ms**, open 9.2 us, read 9.7 us,
  close 7.9 us, socket 8.5 us, write 1.54 ms, fork 0.47 ms, waitpid 5.4 us;
  p99 values also within budget; timer overhead 2 ticks.
- CI (TCG): **200.36 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full initrd 589,632; H618 470,048; native 312,760).
- Limits: one run per check, wide order-of-magnitude budgets, HVF/macOS only;
  no KVM/physical H618 coverage and no median/statistical protocol.

## I49: shell `$?` and `source` scripts (2026-12-31)

- Split command execution from the interactive reader (`execute_line` /
  `execute_text`); `main` now prompts, reads and dispatches.
- Track the last command status; expand `$?` and `${?}`. External utilities
  report their exit status (masked to 8 bits), builtins return 0/1 and empty
  input preserves the previous status.
- Added `source FILE` and `. FILE`. Scripts are read with stdio, each line goes
  through the same expansion/quoting/redirection/pipeline path, cwd/environment/
  fds are shared, and `exit` unwinds the shell.
- `run_external` now returns status; help lists `source` and `.`.
- Tests: failing `printenv` -> `$?` 1; successful `printenv` -> 0;
  `save /script.sh "echo script-ok"` + `source /script.sh` -> `script-ok` + `$?` 0.
- CI (TCG): **186.19 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 589,632; H618 470,048; native 312,760; sh.elf 62,152).
- Limits: no shebang/argv script execution, control flow, functions, comments,
  line continuation, positional parameters or globbing; pipeline `$?` is
  success/failure, not the last stage's status.

## I48: shell quoting and backslash escaping (2026-12-31)

- Combined quoting, escaping and environment expansion into one pass with
  internal markers for literal characters and empty quoted words.
- Single quotes suppress expansion; double quotes allow `$NAME`/`${NAME}` and
  escapes for `"`, `\`, `$`; unquoted backslash escapes the next character.
- Pipeline/redirection/argument scanners skip markers; argv construction and
  argument-interpreting builtins decode them. Unquoted expansion protects
  operator characters but keeps field splitting; quoted expansion protects all.
- Tests: quoted arguments with spaces, single-quote suppression, double-quote
  expansion, quoted `|`/`>`, quoted paths (mkdir/cd/pwd/rmdir), backslash space,
  empty quotes, metacharacters in an unquoted variable value, and a quoted
  redirection path.
- CI (TCG): **179.62 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  589,632 bytes, H618 base 470,048 bytes (~53 KiB margin), native image 312,760
  bytes; sh.elf 62,152 bytes, u.elf 21,064 bytes.
- HVF spot-check on the same kernel: 0.75-0.82 s full `perftest` across two
  runs versus 0.61 s in I44; shell changes are user-space and do not touch the
  kernel/perftest service paths. Treat as host variance; no HVF gate exists yet.
- Limits: no globbing/IFS rules, `$?`/positional parameters, parameter
  expansion operators, command substitution, arithmetic, scripts, functions,
  subshells or job control.

## I47: shell environment expansion (2026-12-31)

- The C shell expands `$NAME` and `${NAME}` from the environment before
  pipeline/redirection/command parsing. Unset variables expand to empty; `$`
  not followed by a valid form stays literal.
- Input remains 128 bytes; the expanded line buffer is 512 bytes. Malformed
  braces, invalid names or overflow print `capax-sh: expansion`.
- Expansion is one pass and covers command names, arguments, redirection paths
  and pipeline stages. Environment values are not recursively expanded; without
  quoting/escaping, shell metacharacters in values are reparsed as syntax.
- Tests: `echo $CAPAX_ENV`, `echo ${CAPAX_ENV}`, overwrite, and after `unset`
  `echo empty-$CAPAX_ENV`; existing environment propagation tests remain green.
- CI (TCG): **177.41 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full initrd 585,536; H618 base 465,952; native 312,760; sh.elf
  58,056).
- Limits: no quoting/escaping, `$?`/positional parameters, parameter operators,
  command substitution, scripts, functions or subshells.

## I46: environment APIs and startup env propagation (2026-12-31)

- Added `environ`/`getenv`/`setenv`/`unsetenv` in `<stdlib.h>` and libc.
- `capax_setup_argv` now sends an extended startup payload: `CXA1` magic, argv
  length, argv bytes and environment bytes, still within the 8-message startup
  queue (7 chunks + END). Old argv-only payloads are still parsed.
- Environment is serialized automatically for spawn, execv, redirected commands
  and pipelines, so no kernel syscall or ABI change was needed.
- C shell gained `export NAME=VALUE` and `unset NAME`; `u` gained `printenv`.
- Tests: environment overwrite, direct printenv (spawn path), redirection/cat
  (fork+exec path), pipeline (fork+exec path), unset/missing-variable behavior,
  plus existing argv tests such as `run hello`, `exectest` and `forktest`.
- CI (TCG): **176.82 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  585,536 bytes, H618 base 465,952 bytes (~57 KiB margin), native image 312,760
  bytes; sh.elf 58,056 bytes, u.elf 21,064 bytes.
- Limits: combined startup payload <=364 bytes; no `$VAR`/`${VAR}` expansion,
  quoting, script/assignment syntax, `putenv`/`clearenv`, default PATH/HOME/TERM,
  or initial launcher environment.

## I45: POSIX rename / mv over FAT32 and ext4 (2026-12-31)

- Added the two-path FS/POSIX protocol (`MSG_FS_RENAME` 45,
  `MSG_POSIX_RENAME` 125, `MSG_POSIX_RENAME_PART` 126, `FS_PATH2_OFFSET`) and
  per-client two-path staging. No kernel syscall or ABI change.
- FAT32 uses `fatfs::Dir::rename` for files and directories. ext4 uses the
  low-level `dir_add_entry`/`dir_remove_entry` primitives; cross-parent
  directory moves update `..` and old/new parent link counts. Renamed cwd is
  prefix-updated in the POSIX service so `getcwd` follows a directory rename.
- C `rename()` is declared in `<stdio.h>`; `u` gained `mv`; the C shell help
  lists it. Destination replacement, hard links and symlinks remain unimplemented.
- Fixed a real path-corruption bug: inline path messages had only 40 data bytes
  before client IDs occupy words 12/13, so lengths 41-48 were corrupted;
  `MAX_INLINE_PATH` is now 40. `<stdio.h>` now defines `ssize_t` itself.
- Tests: C file rename on FAT32 and ext4 (old name gone, new content, host FAT32
  verify), directory rename/cross-parent/cwd rename on both filesystems, and
  shell `mv` of a file and a directory.
- CI (TCG): **165.42 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  577,328 bytes, H618 base 461,840 bytes (~61 KiB margin), native image 312,760
  bytes; fs.elf 128,704 bytes, u.elf 21,056 bytes, sh.elf 58,048 bytes.
- Remaining limits: no destination overwrite, no link/symlink, no
  cross-filesystem rename, open FDs are path-based, generic EEXIST on failure,
  ext4 journaling absent.

## I44: immediate IRQ wake rescheduling + event-driven net service (2026-12-31)

- Device IRQ wakes now set runqueue `need_resched`; the arm64 SPI path
  reschedules immediately instead of waiting for the next timer tick.
- Net service main thread blocks on its request endpoint; an internal helper
  thread (8 KiB static stack) sends a private tick message every timer tick for
  smoltcp/timer polling. Runtime gained a `thread_create` wrapper.
- HVF baseline: **0.61 s** full `perftest` (from 20.79 s after ADR-0144);
  open/read/close ~7–8 µs, fork 0.54 ms, waitpid 5.2 µs, socket 8.8 µs, write
  1.35 ms.
- CI (TCG): **251.92 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  560,432 bytes, H618 base 449,040 bytes (~75 KiB margin), native image
  308,664 bytes.
- Remaining: tick-scale network polling, console and POSIX wait polling, caches
  off, no automated HVF gate.


## I43: stop idle service busy-polling (2026-12-31)

- `net-service` and `console-service` now sleep one tick when they have no
  request/output instead of spinning. This removed the uniprocessor CPU theft
  that quantized every IPC/service hop to 10 ms.
- HVF baseline improved from 104.93 s to **20.79 s**; open/read/close/waitpid
  are 5.6–25.5 µs, fork 0.56 ms, socket 13.9 ms, write 168.8 ms. The first
  baseline's 40 ms/560 ms values were dominated by the spin loops.
- CI (TCG): **209.21 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full initrd 556,336; H618 444,944; native 304,568).
- Remaining: net/console still wake each tick, POSIX wait polling, disk write
  path, caches off.


## I42: HVF arm64 boot and first performance baseline (2026-12-31)

- Fixed HVF boot: early 2 MiB-block identity MMU before any lock (Device I/O,
  Normal RAM; atomics no longer run on Device memory), virtual timer CNTV/PPI
  27, and per-address-space ASIDs to isolate stale TLB permissions.
- Added ESR/ELR/FAR/SPSR/EL diagnostics to the unhandled-vector path.
- `perfquick` now passes under HVF (and TCG); the full `perf-baseline` under
  HVF completes in 104.93 s. Raw getpid/getppid/clock p99 stay under 100 ns;
  open/read/close/socket/fork p50 ~40.02 ms, write ~560.35 ms, waitpid ~20.01
  ms: service latency is dominated by 10 ms scheduler ticks.
- SCTLR_EL1 C/I cache bits are still off (probe values in ADR-0143); automated
  HVF regression gate, cache enablement and wakeup-latency work remain.
- CI (TCG): **265.27 s, 159 smoke OK, 0 warnings, 107 host tests**; full QEMU
  initrd 556,336 bytes, H618 base 444,944 bytes (~79 KiB margin), native image
  304,568 bytes, init-smoke kernel 233,968 bytes.
- This is a measured baseline, not efficiency sign-off.


## I41: POSIX C shell as arm64 terminal default (2026-12-31)

- New `poshell` launcher image (native shell with `auto-posix`): starts POSIX
  service, spawns C shell when POSIX setup succeeds, otherwise falls back to the
  native shell loop.
- arm64 terminal/desktop built with `posix-shell` spawn `poshell`; x86_64
  terminal stays native. Terminal falls back to native `shell` if `poshell` is
  missing (native-only/H618 images).
- C shell gained terminal-compatible `save <path> <text>` (prints `saved`),
  `mkdir`/`cd` outputs (`mkdir ok`/`cd ok`) and help entries.
- Tests updated: desktop smoke/mouse/posix, fs-terminal FAT32/ext4/reboot,
  arm64 terminal/scrollback use `capax-sh` and C shell markers; x86_64 terminal
  markers kept native. arm64 terminal/scrollback smoke now attach a FAT32 image
  so POSIX service starts; full initrd without disk and native image without
  poshell were manually verified to fall back to the native shell.
- CI: **235.08 s, 159 smoke OK, 0 warnings, 107 host tests**; full QEMU initrd
  556,336 bytes, desktop initrd 513,352, H618 base 444,944 (~79 KiB margin),
  native image 304,568, poshell 12,960, sh 58,048.
- Limits: display/input/window/terminal services remain native; full
  UI-over-POSIX is future. x86_64 terminal native. POSIX shell requires a
  mounted filesystem; otherwise native fallback.


## I40: real read/write `mprotect` (2026-12-31)

- New `SYSCALL_ANON_PROTECT` (0x3c): validates anon range/bitmap and updates
  AP_RW/AP_RO per PTE; RW requests use the existing CoW break handler for shared
  pages, then flush the range TLB.
- C mprotect enforces PROT_READ/PROT_WRITE and calls the syscall; PROT_EXEC and
  non-anonymous ranges fail.
- `mmaptest` round-trips second mapping read-only -> read/write after fork and
  writes it, while retaining map/unmap/reuse coverage.
- CI: **385.78 s, 159 smoke OK, 0 warnings, 107 host tests**; full QEMU initrd
  543,352 bytes, H618 base 444,944 bytes (~79 KiB margin), native image
  304,568 bytes.
- Limits: no PROT_EXEC/PROT_NONE, no file/shared mprotect, no per-VMA tracking,
  arm64 only.


## I39: malloc large-allocation mmap fallback (2026-12-31)

- Small malloc allocations still use the 64 KiB static heap; requests >8 KiB
  or exhausted static heap use anonymous mmap pages with a 32-byte header and
  magic. free munmaps large blocks; realloc crosses both allocation kinds.
- `malloctest` adds 40,000-byte allocation, writes, realloc 50,000, verifies and
  frees.
- CI: **234.96 s, 159 smoke OK, 0 warnings, 107 host tests**; full QEMU initrd
  543,352 bytes, H618 base 444,944 bytes (~79 KiB margin), native image
  304,568 bytes.
- Limits: per-allocation mappings, no pooling/coalescing across chunks, fixed
  8 KiB threshold, no mremap/aligned_alloc/stats; static heap remains fixed.


## I38: `brk`/`sbrk` over an anonymous mmap arena (2026-12-31)

- Libc reserves 64 anonymous pages (256 KiB) on first brk/sbrk use, tracks a
  per-process break offset and serializes updates with a spinlock.
- `sbrk` grows/shrinks within the arena; `brk` validates/sets; out-of-range
  returns ENOMEM. Shrinking leaves pages mapped until teardown.
- `brktest`: grow 4 KiB, write both ends, shrink to initial break, verify
  data and `sbrk(0)`, print `capax-brk: ok`.
- CI: **239.04 s, 159 smoke OK, 0 warnings, 107 host tests**; full QEMU initrd
  543,352 bytes, H618 base 444,944 bytes (~79 KiB margin), native image
  304,568 bytes.
- Limits: not a kernel/ELF program break, fixed 256 KiB, eager mapping, no unmap
  on shrink, no malloc integration, no ASLR, brk(0) not a query.


## I37: real `munmap` and anonymous bitmap reuse (2026-12-31)

- ProcessMeta anonymous state is now a 256-bit bitmap; mmap uses first-fit
  contiguous runs instead of append-only.
- New `SYSCALL_ANON_UNMAP` (0x3b) validates the range and bitmap, pre-validates
  PTEs, unmaps and frees frames with CoW reference handling, flushes the TLB,
  then clears the bits.
- C `munmap` calls the syscall; C `mprotect` remains a no-op stub.
- `mmaptest` now unmaps the first 8 KiB mapping and verifies a new 8 KiB mmap
  reuses the exact address with zeroed content; fork/child append coverage
  remains.
- CI: **375.45 s, 159 smoke OK, 0 warnings, 107 host tests**; full QEMU initrd
  539,256 bytes, H618 base 440,848 bytes (~83 KiB margin), native image
  304,568 bytes.
- Limits: partially unmapped ranges fail; no mprotect/brk/file-backed/shared
  mapping, ASLR, guard pages, huge pages, page-table reclamation or malloc
  integration; arm64 only.


## I36: real anonymous `mmap` (2026-12-31)

- Kernel `SYSCALL_ANON_MAP(pages)` (0x3a): allocate zeroed frames, map RW/NX at
  the fixed 384 MiB anonymous window, append-only 256-page/1 MiB per-process
  limit. ABI window helpers/tests updated.
- ProcessMeta tracks anon_pages; fork inherits (CoW clone plus counter copy),
  arm64 exec resets it, address-space teardown frees mapped pages. x86_64 and
  32-bit arch entry points are stubs.
- C `<sys/mman.h>` and `mmap` (MAP_PRIVATE|MAP_ANONYMOUS, fd -1, offset 0,
  PROT_READ/WRITE); `munmap`/`mprotect` are no-op success stubs.
- `mmaptest`: alignment, zero pages, two mappings, writes/readback, fork child
  sees parent pages and maps a third page without overlap, prints
  `capax-mmap: ok`.
- CI: **370.41 s, 159 smoke OK, 107 host tests, 0 warnings**; full QEMU initrd
  539,256 bytes, H618 base 440,848 bytes (~83 KiB margin), native image
  304,568 bytes.
- Limits: append-only, no munmap reuse, no brk/sbrk, no file/shared mappings,
  no PROT_EXEC, no ASLR/guard pages, malloc still static, arm64 only.


## I35: common string/memory helpers (2026-12-30)

- Added memcmp/memmove/memchr, strcpy/strncpy/strcat/strncat,
  strchr/strrchr/strstr and strdup (malloc).
- `stringtest` covers copy/concat, searches, bounded copy zero-padding,
  overlapping memmove, compares, memchr and duplicate/free.
- CI: **245.97 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  539,256 bytes, H618 base 440,848 bytes (margin ~83 KiB), native image
  304,568 bytes.
- Limits: no strspn/strcspn/strpbrk/strtok, case folding, locale collation,
  strnlen/stpcpy/mempcpy, wide strings or optimized word copies.


## I34: extended stdio and `strerror`/`perror` (2026-12-30)

- FILE gains one-character ungetc; added fgetc/fgets/ungetc, fseek/ftell/rewind,
  feof/ferror/clearerr, getline (malloc/realloc), strerror and perror.
- `stdio2test` writes alpha/beta, checks fgets, ftell 6/11, fseek end/start,
  fgetc/ungetc, EOF/feof/ferror and getline; errortest checks strerror(ENOENT).
- CI: **245.18 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  539,256 bytes, H618 base 440,848 bytes (margin ~83 KiB), native image
  304,568 bytes.
- Limits: unbuffered, no scanf/fgetpos/fseeko/wide stdio, one-char ungetc only,
  no binary getline NUL handling, no stdio locking, printf 1024-byte truncation.


## I33: synthetic `/dev` directory and stat (2026-12-30)

- POSIX `handle_list` recognizes `/dev`/`/dev/` and returns `null`, `zero`,
  `console`; `handle_stat` reports `/dev` as a directory and the three names as
  char devices.
- `ls /dev` works without touching FS; `devtest` checks dir/char modes plus the
  existing null/zero/console I/O.
- CI: **242.72 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  535,136 bytes, H618 base 436,728 bytes (margin ~87 KiB), native image
  304,568 bytes.
- Limits: only three names, no random/full/tty/symlinks/permissions; synthetic
  opendir/stat only, no general `/dev` filesystem, cwd-relative /dev paths not
  supported, no device-manager-backed entries.


## I32: C image section GC (2026-12-30)

- `capax-cc` now compiles with `-ffunction-sections -fdata-sections` and links
  with `--gc-sections`; entry `_start` and reachable TLS/pthread/signal/socket
  code are retained.
- Sizes: hello.elf 37,496 -> 8,768; sh.elf 58,056 -> 49,832; u.elf 41,592 ->
  21,056; full QEMU initrd 765,048 -> 535,136; H618 base 494,216 -> 436,728.
- CI: **242.80 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  535,136 bytes, H618 base 436,728 bytes (margin ~87 KiB), native image
  304,568 bytes.
- Limits: no LTO, no shared libc, no runtime performance claim; TCG timings are
  correctness only.


## I31: `/dev/console` input verified (2026-12-30)

- Added `consoleinputtest`: open `/dev/console` O_RDONLY, read one byte,
  print it, close.
- Shell smoke sends `consoleinputtest\rQ`; the queued Q is consumed by the POSIX
  service's console-input capability, printed as `capax-console-input: Q`, and
  is not parsed as a shell command.
- `/dev/console` output test remains green.
- CI: **242.89 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  765,048 bytes, H618 base 494,216 bytes (under 512 KiB; margin ~30 KiB), native
  image 304,568 bytes.
- Limits: single-byte blocking read on a single-threaded POSIX service, no
  tty/termios/job control, shared input queue, no device-manager bridge.


## I30: `/dev/console` through native console capabilities (2026-12-30)

- Native shell passes console output/input endpoint caps as POSIX bootstrap
  cap6/cap7 via spawn_caps. Helper cap slots are never zero: without network,
  FS caps fill net slots and `MSG_POSIX_SETUP.words[0]` controls net attach, so
  cap6/cap7 remain stable. (Post-spawn transfer failed because bootstrap caps
  have TRANSFER stripped.)
- POSIX service opens `/dev/console` as special kind 3; writes send <=52-byte
  output messages to the console endpoint, reads take one input byte, fstat is
  char-device mode.
- `consoletest` opens `/dev/console` O_WRONLY, writes `capax-console: ok`, closes;
  shell smoke sees the output on the native console.
- CI: **247.32 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  760,952 bytes, H618 base 490,120 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: input path implemented but not smoke-tested; POSIX service is
  single-threaded (blocking console read stalls clients); no tty/termios/job
  control, no device-manager bridge, no `/dev` listing/permissions, only three
  names.


## I29: base utilities wc/head/grep/touch (2026-12-30)

- Multicall `u` adds wc (lines/words/bytes), head (-n, default 10), grep
  (plain substring) and touch (create/open without truncating).
- Uses only existing C open/read/write/close; no kernel/POSIX-service change.
- Shell smoke tests wc on a file, head/grep, `echo one two | wc` stdin pipeline
  and file cleanup.
- CI: **242.67 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  760,952 bytes, H618 base 490,120 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: no multiple files, wc option flags, regex grep, timestamps for
  touch, PATH, general option parsing or 255+ byte grep lines.
- H618 margin is now ~34 KiB; further C utility growth must be watched.


## I28: socket SIGPIPE/EPIPE and MSG_NOSIGNAL (2026-12-30)

- C `send` failure now sets EPIPE and raises SIGPIPE unless MSG_NOSIGNAL is set;
  sendto/UDP does not raise SIGPIPE.
- Signal delivery uses the existing process-server POSIX signal path.
- `nettest` after shutdown(SHUT_WR) verifies:
  - send returns -1/EPIPE and invokes the SIGPIPE handler;
  - send with MSG_NOSIGNAL returns -1/EPIPE without invoking the handler;
  - the host TCP reply still arrives; UDP echo unchanged.
- CI: **239.07 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  756,856 bytes, H618 base 486,024 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: all send errors map to EPIPE/SIGPIPE (no distinct server error
  codes), no ECONNRESET/ENOTCONN classification, only send (not write/sendto),
  no SA_RESTART/thread-directed signals, no SO_NOSIGPIPE.


## I27: non-blocking sockets (2026-12-30)

- libc `fcntl` with F_GETFL/F_SETFL/O_NONBLOCK and a per-process 16-entry flag
  table; fds <3/out of range EBADF, unsupported commands EINVAL.
- `accept` returns EAGAIN when the POSIX service reports no connection; `recv`/
  `recvfrom` poll POLLIN, `send`/`sendto` poll POLLOUT, then treat EAGAIN when
  the requested bits are absent. HUP/ERR/NVAL proceed so EOF/errors are reported.
- The POSIX/net services remain blocking; non-blocking state is a libc front-end
  flag for now.
- `nonblocktest` runs in the network-enabled TCP-server target: fcntl get/set,
  accept on idle listener EAGAIN, recv on idle bound UDP EAGAIN without waiting
  for the net service's 10-second timeout; tcpserver host sessions still pass.
- CI: **238.72 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  756,856 bytes, H618 base 486,024 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: flag not server-side/shared file-description state, readiness race,
  no read/write socket non-blocking, no nonblocking connect, no other fcntl,
  no SIGPIPE/ECONNRESET classification.


## I26: static `__thread` TLS (2026-12-30)

- AArch64 variant I: TP points at the pthread TCB, 16-byte TCB header, TLS data
  at TP+0x10 in a 512-byte area inside each pthread slot.
- User linker script adds PT_TLS, `.tdata`/`.tbss`, linker symbols and a
  512-byte block assertion. The data segment is page-separated from text while
  `.tdata` section alignment stays 16, keeping LLD's tprel offset at 0x10.
- `_start` initializes the main TCB/TLS before setting TP; pthread_create
  initializes each worker's TLS before kernel thread creation; `.tbss` is
  zeroed. No kernel ABI change.
- `threadtest`: main sets TLS 11/44, worker must see initial 7/0, sets 22/33,
  main still sees 11/44 after join.
- CI: **223.94 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  752,760 bytes, H618 base 486,024 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: C static local-exec TLS only, 512-byte block, no dynamic TLS/DTV/
  `__tls_get_addr`/TLS destructors, private TCB ABI, fixed four pthread slots,
  AArch64-specific.


## I25: per-thread errno (2026-12-30)

- errno lives in the C pthread TCB (main TCB installed by `_start`); a worker
  gets its own errno and main is unaffected. No global variable or kernel
  mechanism.
- Common wrappers set conventional codes: open/close/read/write, stat/fstat,
  lseek, socket/pipe, malloc/calloc, fork, execv, waitpid, connect/bind/listen/
  accept/send/recv (specific values where known, EIO for service failures).
- `errortest` checks ENOENT, EBADF, ENOMEM, EINVAL and ESPIPE; `threadtest`
  checks worker/main errno isolation.
- CI: **223.17 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  747,224 bytes, H618 base 481,496 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: many failure paths still generic EIO or unchanged; no strerror/
  perror; values are libc constants, not a Linux syscall ABI; native/Rust
  services do not use errno; `__thread` TLS still separate.


## I24: minimal C stdio and printf formatting (2026-12-30)

- `FILE` descriptor wrapper, stdin/stdout/stderr, fopen/fclose/fread/fwrite/
  fputs/fputc/puts/putchar/fflush; unbuffered I/O over existing POSIX calls.
- `vsnprintf`/`snprintf`/`printf`/`fprintf` with `%d/%i/%u/%x/%X/%p/%s/%c/%%`,
  flags, width, precision and l/ll/z length modifiers.
- `stdiotest` prints `capax-stdio: 42 ok 2a`, writes/reads `123` through a
  file, unlinks.
- CI: **218.11 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  710,360 bytes, H618 base 469,208 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: unbuffered, no scanf/fgets/fgetc/fseek/ftell/locale/float/positional
  formats, 1023-byte printf truncation, no stdio locking or errno.


## I23: static heap `malloc`/`free`/`calloc`/`realloc` (2026-12-30)

- 64 KiB aligned BSS heap per C image, first-fit blocks with split/coalesce and
  atomic spinlock; C malloc/free/calloc/realloc and `<stdlib.h>`.
- No kernel syscall or mapping added. `malloctest` allocates/frees, verifies
  calloc zeroing and realloc data preservation.
- CI: **219.98 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  668,840 bytes, H618 base 456,752 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: fixed 64 KiB, no mmap/brk/grow, no thread caches/arena, invalid/double
  free unchecked, no stdio/errno/atexit integration yet.


## I22: `lseek` on regular files (2026-12-30)

- FS service `MSG_FS_SEEK` supports SEEK_SET/CUR/END, derives size from FAT32
  lookup or ext4 attributes, rejects directories/negative/>u32 offsets and
  updates the shared FS descriptor offset.
- POSIX service maps app fd -> FS fd; pipes/sockets fail, pseudo devices
  return 0. C `lseek` and SEEK_* constants.
- `seektest` writes `abcdef`, reads `cdef` after SEEK_SET 2, `ef` after
  SEEK_END -2, and verifies SEEK_CUR at 6.
- CI: **231.22 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  664,744 bytes, H618 base 456,752 bytes (under 512 KiB), native image
  304,568 bytes.
- Limits: 32-bit offsets, no O_APPEND/ftruncate/pread/pwrite/mmap, directory
  seek/tell absent, no ESPIPE errno.


## I21: general `dup`/`dup2` (2026-12-30)

- POSIX service `MSG_POSIX_DUP` returns the lowest free app fd; `MSG_POSIX_DUP2`
  supports exact app fd destinations 3..18 and existing stdio mappings.
  Duplicates share FS/pipe backends via reference counts; target entries close
  first; direct-console stdio and sockets are rejected.
- C `dup`/`dup2`; `dup2` only updates the local stdio cache for 0..2.
- `duptest`: open `/dup.out`, duplicate with `dup` and `dup2(fd, 18)`, write
  via all three aliases, fstat size 6, close and unlink.
- CI: **219.76 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  656,552 bytes, H618 base 448,560 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: no socket dup (net has no fd refcount), no direct-console dup, no
  dup3/fcntl/cloexec, fixed 3..18 fd table.


## I20: C `stat`/`lstat`/`fstat` (2026-12-30)

- FS service adds `MSG_FS_STAT_FD` using the path already stored with each open
  descriptor, serving both FAT32 and ext4.
- POSIX service exposes path stat and fd stat; fstat synthesizes modes for
  `/dev/null`/`/dev/zero` (char), pipes (FIFO) and sockets.
- C adds compact `struct stat` and `stat`, `lstat` (alias), `fstat`; long path
  stat uses the existing staged path protocol.
- `polltest` writes a two-byte regular file, verifies fstat and path stat
  report regular type and size 2, then unlinks it.
- CI: **261.07 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  644,264 bytes, H618 base 440,368 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: no symlink semantics, timestamps/owner/block/rdev unpopulated,
  compact private stat ABI, no errno, no fstatat, no dup/lseek.


## I19: TCP shutdown and half-close (2026-12-30)

- Net service `MSG_NET_SHUTDOWN` supports SHUT_RD/WR/RDWR for TCP:
  SHUT_WR/RDWR sends FIN via smoltcp close but keeps the socket; SHUT_RD
  marks a local read-closed flag; listener/closed shutdown is rejected.
- `MSG_NET_RECV` returns 0 for read-closed sockets; `MSG_NET_SEND` fails fast
  when the transmit half is no longer open.
- POSIX/C expose `shutdown()` and SHUT_*; `nettest` sends, calls
  `shutdown(SHUT_WR)`, then receives the reply. The host server now waits for
  EOF before replying, proving FIN half-close end-to-end.
- CI: **217.92 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  631,976 bytes, H618 base 440,368 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: SHUT_RD is local EOF only; no socket SIGPIPE, SO_LINGER, non-blocking,
  options, IPv6/DNS/AF_UNIX; no listener shutdown or backlog.


## I18: generic child-exit event and asynchronous SIGCHLD (2026-12-30)

- Kernel reserves upcall bit 31 as a generic process-lifecycle event and sets
  it on the active native parent when a child process exits; only armed
  upcall parents are woken. Signals 1..31 remain bits 0..30; signal 32 is
  rejected by libc and process server.
- C POSIX library maps the event to SIGCHLD, honors the parent mask, keeps a
  blocked SIGCHLD pending and dispatches it when `sigprocmask` unblocks it.
  No child status travels in the event; waitpid still reaps via the process
  server.
- `sigchldtest`: handler installed, child exits 7, parent waits with usleep
  (no waitpid first), handler runs asynchronously, waitpid returns 7.
- CI: **283.13 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  623,784 bytes, H618 base 440,368 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: event coalesces; no siginfo/status/pid; no thread-exit or
  stop/continue SIGCHLD; handler/RPC reentrancy limited; masks process-wide;
  reserved event bit means signal 32 is unavailable.


## I17: poll/select for pipes, regular files and pseudo devices (2026-12-30)

- POSIX service `handle_poll` now reports:
  - pipe read end readable when data exists or all writers are gone;
  - pipe write end writable when a reader exists and the ring has space;
  - regular file fds and `/dev/null`/`/dev/zero` ready for read/write;
  - sockets through the existing net-readiness path.
- C `poll`/`select` unchanged; console stdio still not mapped.
- `polltest` in `posix-shell-smoke`: empty pipe, data, EOF after writer close,
  select timeout 0, regular file writable, `/dev/null` readability/writability.
- CI: **216.91 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  623,784 bytes, H618 base 440,368 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: console stdio not pollable; regular files always ready; no event
  queue/level-edge; no SIGCHLD async, socket shutdown/options or peer
  credentials.


## I16: pthread mutex and condition variables (2026-12-30)

- `pthread_mutex_t` (static initializer, init/destroy/lock/trylock/unlock)
  implemented with atomic test-and-set plus `usleep` backoff; no kernel
  mechanism or futex added.
- `pthread_cond_t` uses a sequence counter: wait snapshots under the mutex,
  unlocks, waits for a sequence change, reacquires; signal/broadcast increment
  it. Callers recheck predicates.
- `threadtest` now covers TLS identity/join, two mutex workers (20 increments)
  and a condition handshake in addition to the original worker.
- CI: **214.25 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  623,784 bytes, H618 base 440,368 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: spin/backoff only, wake-all condition, no owner/recursive/robust
  mutexes, no timed waits/cancellation/once/rwlock/barrier/keys, no per-thread
  errno, no thread-directed signals, POSIX RPC state still process-global.


## I15: socket `select` and local/peer names (2026-12-30)

- Net service `MSG_NET_NAME` answers local/peer IPv4 and port for TCP/UDP;
  POSIX service returns them; C `getsockname`/`getpeername` fill `sockaddr_in`.
- C `select` is implemented over socket `poll` with FD_SETSIZE=64 and
  read/write/except mappings; non-socket fds cause select to fail.
- TCP server test now verifies idle listener with select timeout 0, waits for
  the first host connection with select and the second with poll, and checks
  getsockname (port 19002) plus getpeername before echoing.
- CI: **254.87 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  619,688 bytes, H618 base 436,272 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: sockets only; no pselect/epoll/POLLPRI/edge modes; timeval not
  updated; no shutdown/options/peer credentials; socket-only select coerces
  non-socket fds to POLLNVAL -> -1.


## I14: socket readiness and C `poll` (2026-12-30)

- Net service `MSG_NET_POLL` returns non-blocking readiness: TCP listener
  readable when established, connected TCP readable/writable via smoltcp
  can_recv/may_recv/can_send, UDP readable/writable.
- POSIX service maps app fd to net id and returns readiness; C
  `poll(fds, nfds, timeout)` supports sockets with timeout 0/positive/negative,
  reports non-socket fds as `POLLNVAL` and uses short `usleep` retries for
  blocking waits.
- TCP server smoke now uses `poll(listener, POLLIN)` for both host connections
  and checks that a fresh listener is not readable with timeout 0.
- CI: **217.53 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  615,592 bytes, H618 base 432,176 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: sockets only (pipes/files/console not pollable), no select/epoll/
  POLLPRI/edge modes, no multi-fd atomic wait in the service, no synthesized
  POLLERR/POLLHUP beyond EOF readability; timeout resolution is tick-limited.


## I13: TCP accept peer address and sequential listener replacement (2026-12-29)

- Net service `MSG_NET_ACCEPT` returns peer IPv4/port with the accepted socket.
- POSIX service forwards peer metadata in `MSG_POSIX_FD`; C `accept` fills
  `sockaddr_in` and updates the length.
- Smoke test accepts two sequential host connections through QEMU hostfwd:
  first checks peer family/non-zero port and echoes `host-ping`; the replacement
  listener accepts the second connection and echoes `second-ping`.
- CI: **159 smoke OK, 105 host tests, 0 warnings**; this run took **3921.54 s**
  with the host under load. Full QEMU initrd 611,496 bytes, H618 base 432,176
  bytes (under 512 KiB), native image 300,472 bytes.
- Limits: backlog still ignored; no getsockname/getpeername/shutdown, no
  non-blocking/select/poll/options/IPv6/DNS/AF_UNIX; concurrent backlog
  behavior untested.


## I12: TCP server sockets `bind`/`listen`/`accept` (2026-12-29)

- Net service TCP bind records the local port and rejects conflicting
  listeners; listen starts a smoltcp listener; accept polls once and returns
  WouldBlock so the single-threaded net service stays responsive.
- On accept, the established connection keeps its handle and a fresh TCP
  socket becomes the replacement listener on the same port.
- POSIX service exposes listen/accept; C `accept` retries on WouldBlock with
  `usleep`, keeping both single-threaded services free to serve the client.
- QEMU runner gains `--hostfwd` and a script TCP host-client action.
- New target `posix-tcp-server-smoke-arm64`: guest `tcpserver` listens on
  19002, host connects to QEMU hostfwd 18081, sends `host-ping`, receives echo
  and guest prints `capax-tcpserver: ok`.
- CI: **218.35 s, 159 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  611,496 bytes, H618 base 432,176 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: backlog ignored, peer sockaddr not filled, one accepted connection
  tested, no non-blocking/select/poll/shutdown/options/IPv6/DNS/AF_UNIX; net
  service remains single-threaded.


## I11: POSIX `/dev` pseudo-device front-end (2026-12-21)

- Process-server AppFd gains a `special` kind for `/dev/null` and `/dev/zero`:
  null reads EOF and discards writes; zero returns zero bytes and discards
  writes. Special fds are inherited by fork, composable by dup2 and closed
  without a backing FS service.
- `open()` checks exact absolute paths before FS requests; no kernel device
  capability is created and the POSIX service remains device-capability-free.
- Test `devtest`: `/dev/null` write=3/read=0; `/dev/zero` read=4 all zero.
- CI: **216.56 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  591,016 bytes, H618 base 423,984 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: only these two pseudo-devices; no `/dev/console`/random/full,
  stat/permissions, `/dev` listing, or bridge to native device-manager
  handlers and device capabilities.


## I10: N-stage shell pipelines, stdin redirection and endpoint capacity (2026-12-21)

- Shell pipelines support up to four external utility stages; parent creates
  all pipes before forking, children connect with dup2 and close unused ends,
  and all children are waited.
- Shell `cmd < path` uses the existing stdio mapping to redirect stdin for
  external utilities and `run` images; tested with `cat < file`.
- Kernel capacity limits raised because a 3-stage pipeline needs more argv
  endpoints: `MAX_ENDPOINTS` 16 -> 32 and `MAX_OBJECTS` 64 -> 128. This is a
  generic resource ceiling, not POSIX policy.
- Tests: `echo three-stage | cat | cat` prints `three-stage`;
  `echo redir-input > /redir4.out` followed by `cat < /redir4.out` prints
  `redir-input`.
- CI: **281.62 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  591,016 bytes, H618 base 423,984 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: pipelines limited to four external utilities; no builtins/run
  images as stages; no pipeline combination with redirection; simple parser;
  builtins do not implement redirection; fixed endpoint/object caps, no
  quotas.


## I9: SIGPIPE and exec caught-disposition reset (2026-12-21)

- Pipe core writes with zero readers now fail and set SIGPIPE (signal 13) on
  the writer through the generic upcall mechanism; pending writes whose last
  reader closes also receive SIGPIPE.
- C `execv` sends `MSG_POSIX_EXEC_RESET` before the kernel exec; the process
  server resets caught dispositions (handler > SIG_IGN) to SIG_DFL, clears
  flags/mask, preserves SIG_IGN and the signal mask. The reset is committed
  before the kernel exec result is known.
- Tests: `sigpipetest` verifies write failure + SIGPIPE handler; `execsigtest`
  installs a caught handler, forks, child execs `hello sig` which raises
  SIGUSR1, and the parent observes the default terminate status 138.
- CI: **205.36 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  586,920 bytes, H618 base 419,888 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: SIGPIPE only from pipe writes (not sockets), no errno/EPIPE, reset
  before exec result, async SIGCHLD, handler mask, restart/EINTR, thread
  signals, credentials and groups remain open.


## I8: user threads and per-thread TLS pointer (2026-12-21)

- Kernel generic mechanisms: `SYSCALL_THREAD_CREATE`, `SYSCALL_THREAD_EXIT`,
  `SYSCALL_THREAD_TLS_SET/GET`; additional threads share the process address
  space/capabilities, have their own TLS field and TLS hardware on arm64
  (TPIDR_EL0), and terminate without killing the process unless last.
- Address-space ownership stays with the main user thread: worker thread
  reclaim destroys only the kernel stack, not the shared page tables.
- C minimal pthread: `pthread_create`, `pthread_join`, `pthread_self`,
  `pthread_exit`; TCBs and 16 KiB stacks from static BSS (four slots), a
  user-space completion flag and `usleep`-based join; `_start` installs the
  main-thread TLS pointer.
- Test: `threadtest` creates a worker, verifies distinct `pthread_self()`,
  joins and receives 0x1234; the shell process stays alive.
- CI: **318.70 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  586,896 bytes, H618 base 419,864 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: no kernel thread handles/join/detach, no mutex/cond/once/keys/cancel,
  no `__thread`/ELF TLS variables (only opaque TLS pointer), no thread-directed
  signals, no serialized POSIX calls across threads, no safe address-space
  ownership transfer on main `pthread_exit` with live workers, process exit
  with live workers not atomic, static four-thread pool/stacks, arm64 hardware
  TLS restore only.


## I7: UDP sockets with bind/sendto/recvfrom (2026-12-21)

- smoltcp net service adds `MSG_NET_BIND` and `MSG_NET_SENDTO`: UDP local
  port bind, auto-bind on send, explicit IPv4 destination; UDP `recv` already
  returned the source endpoint and now the POSIX layer preserves it.
- POSIX service adds `MSG_POSIX_BIND`, `MSG_POSIX_SENDTO`,
  `MSG_POSIX_RECVFROM` and `MSG_POSIX_DATA_FROM`; C libc exposes `bind`,
  `sendto`, `recvfrom` with `sockaddr_in`, using 32-byte sendto and 44-byte
  recvfrom inline limits so source address/port fit beside data.
- `nettest` runs the existing TCP client test then UDP
  `bind(19001)`, `sendto(10.0.2.2:19000)`, `recvfrom` against a host UDP echo
  server; source port is checked. `posix-net-smoke` now expects both TCP and
  UDP replies.
- CI: **206.21 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  574,608 bytes, H618 base 419,864 bytes (under 512 KiB), native image
  300,472 bytes.
- Limits: UDP IPv4 client only; no TCP bind/listen/accept, no socket options,
  non-blocking/select/poll, broadcast/multicast, IPv6, DNS, AF_UNIX, datagram
  truncation reporting or UDP timeout control; sockets are not inherited by
  fork. Inline payload caps remain.


## I6: POSIX pipes and two-stage shell pipelines (2026-12-21)

- User-space pipe objects in the process server: 8 pipes, 512-byte ring,
  reader/writer refcounts, one pending read and one pending write, blocking
  behavior completed by other clients, EOF on last writer close, error on
  pending write when the last reader closes (ADR-0108).
- Pipe app fds are inherited across fork and exec. The process server now
  clones a forked child's Client (fds/cwd/stdio, with file/pipe refcounts) at
  the fork-handle step, so inheritance no longer depends on the child making
  a POSIX request before the parent closes descriptors.
- C `pipe()`; existing `read`/`write`/`close`/`dup2` handle pipe fds. `dup2`
  allows shell redirection onto pipes.
- Shell `cmd1 | cmd2` for two external utility commands uses POSIX fork/exec,
  `pipe`, `dup2`, closes parent copies and waits. `cat` with no path reads
  stdin; test `echo pipe-test | cat` outputs `pipe-test`.
- Tests: `pipetest` (blocking read, child write, EOF, wait) and the shell
  pipeline test in `posix-shell-smoke`.
- CI: **207.98 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  566,416 bytes, H618 base 411,672 bytes (under 512 KiB), native image
  296,376 bytes.
- Limits: one pending read/write per pipe (no queueing beyond that), no
  SIGPIPE, no select/poll/non-blocking, no FIFOs/named pipes or fd passing;
  pipeline parser supports exactly two external utility commands; no shell
  builtins/`run` images, chains (`a | b | c`) or combined `|` + `>` yet.
  Fork preclone is bounded by the 16-client table. Pipes are not filesystem
  objects and have no free-space quota beyond the fixed table.


## I5: per-process stdio descriptor mapping and redirection (2026-12-21)

- Process server now stores a three-entry per-client stdio target map for fds
  0/1/2. `0` is the direct console fast path; a non-zero target is a server
  app fd (currently file). The map is returned in registration replies and is
  inherited across fork and exec.
- New `MSG_POSIX_DUP2` updates the MAP for new fds 0/1/2; C libc exposes
  `dup2`, mirrors the mapping locally and keeps the console path direct unless
  the stream is redirected. C `read`/`write` on 0/1/2 translate to the mapped
  server fd when redirected. If the personality service is unavailable, the
  console directions fall back to the direct capability path.
- Shell: `run <image> > path` and external utility commands `<utility> > path`
  use POSIX fork/exec + `dup2`; the child output lands in the file and survives
  exec. `redirtest` forks, duplicates a file onto fd 1, execs `hello`, and the
  parent verifies the file contents; `echo shell-redirect > /redir2.out` then
  `cat /redir2.out` is also checked.
- CI: **203.36 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  558,224 bytes, H618 base 403,480 bytes (under 512 KiB), native image
  296,376 bytes.
- Limits: no pipes, no general `dup2` for new fds >=3, no `dup`, no shell
  stdin/stderr redirection, no pipelines/job control, no quote/escape parsing
  in shell redirection, no refcounted stdio map against closing the underlying
  fd, and default console operations still use direct capabilities. Shell
  builtins other than `run` ignore/do not implement redirection.


## I4: self process capability and POSIX signals foundation (2026-12-21)

- Generic kernel mechanism: `SYSCALL_PROCESS_SELF` returns a capability to the
  calling process's own process object (`SIGNAL|DUPLICATE|TRANSFER`); parent
  attach now installs a second capability for an existing process object
  instead of rejecting it (ADR-0106). A POSIX process transfers this self
  handle to the process server at registration, so the server can signal every
  registered POSIX process by POSIX PID.
- Process server owns per-process POSIX signal dispositions (32 signals), mask
  and default action (terminate/ignore; SIGCHLD default ignore; SIGKILL/SIGSTOP
  always unblocked). `MSG_POSIX_KILL`, `MSG_POSIX_SIGACTION`,
  `MSG_POSIX_SIGPROCMASK`, `MSG_POSIX_SIGNAL_ACTION` and
  `MSG_POSIX_REGISTER_PROCESS` are implemented.
- C libc: `signal.h` with 31/32 signals, `signal`, `sigaction` (handler-only),
  `sigprocmask`, `sigemptyset`/`sigaddset`/..., `kill`, `raise`; a dispatcher
  uses a temporary reply endpoint to query the authoritative action from the
  process server, invokes the handler, and returns through `UPCALL_RETURN`.
- Default terminate is executed by the target libc (`_exit(128+sig)`); ignore
  and stop/continue handling are minimal as documented.
- Tests: `signaltest` blocks SIGUSR1, raises it, verifies it is not delivered,
  unblocks it, observes the handler and continues; `killtest` installs a
  handler in the parent, forks, kills the child (which inherits the handler via
  the process-server record), and verifies wait status. Both run in
  `posix-shell-smoke`.
- CI: **307.07 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  553,984 bytes, H618 base 403,336 bytes (under 512 KiB), native image
  296,376 bytes.
- Limits: no asynchronous SIGCHLD/SIGPIPE, no SIGSTOP/SIGCONT semantics, no
  SA_SIGINFO/siginfo/alternate signal stack, handler not automatically blocked
  while active, no SA_RESTART/EINTR policy, no reentrant POSIX calls from a
  handler while an RPC is in flight, no credentials/process groups/signal
  permission checks, no exec-time reset of caught dispositions, arm64 upcall
  delivery only. Forced kernel termination is
  not present; a process that never arms the upcall vector cannot be killed by
  this user-space path. A forked/signalled POSIX process that faults without
  `_exit` can leave a server-held self handle until the parent wait path.


## I3: generic controlled thread upcall (2026-12-21)

- Kernel generic mechanism (ADR-0105): per-process armed vector
  (`entry`, `link`, bit mask), pending bits, one saved trap frame and an
  active flag. No POSIX signal number, disposition, mask semantics or
  `sigaction` policy is in the kernel.
- New syscalls: `SYSCALL_UPCALL_ARM` (current process arms/updates vector),
  `SYSCALL_UPCALL_SIGNAL` (process handle with `Rights::SIGNAL` sets pending
  bits and wakes a deliverable blocked target), `SYSCALL_UPCALL_RETURN`
  (restore the interrupted frame from the user link stub).
- Delivery is at scheduler selection: the kernel saves the full user trap
  frame, installs a synthetic frame with `x0 = bits`, `x30 = link`,
  `pc = entry`, then restores the saved frame on `UPCALL_RETURN`. Arm64 is
  implemented; other targets compile a no-op mechanism.
- Process-object creator handles now include `SIGNAL` in addition to
  `WAIT`/`DUPLICATE`/`TRANSFER`/`MANAGE`.
- Verification: C shell `upcalltest` uses a raw native fork (parent keeps the
  child handle), child arms an upcall vector and spins in user mode, parent
  signals the child, the scheduler interrupts it, the C handler runs and
  returns through `SYSCALL_UPCALL_RETURN`, child exits 0 and parent waits.
  `posix-shell-smoke` passes; CI: **327.28 s, 158 smoke OK, 0 warnings,
  105 host tests**; full QEMU initrd 517,120 bytes, H618 base 391,048 bytes,
  native image 296,376 bytes.
- Limits: scheduler-selection delivery (up to one quantum for a running
  thread), one saved context/no nesting, mask changes do not wake a blocked
  target, arm64-only delivery, one user thread per process. POSIX signal
  semantics and `kill`/`sigaction`/`sigprocmask` remain to be mapped by the
  process server and libc; no process server handle exists yet for arbitrary
  POSIX processes (self-handle/delegation is a remaining design item).


## I2: POSIX process server foundation (2026-12-21)

- Kernel generic mechanism: process objects are transferable; creator handles
  carry TRANSFER. No POSIX PID/wait policy is in the kernel (ADR-0104).
- POSIX personality service now owns a process-record table (native pid,
  POSIX pid, parent, delegated child handle, exit status, pending wait) and a
  POSIX PID namespace independent of native ids.
- C `fork` delegates the child handle with `MSG_POSIX_FORK_CHILD` and receives
  the server-assigned POSIX PID; `getpid`/`getppid` cache server values
  (`MSG_POSIX_GETPID`); `waitpid` uses the server (WNOHANG, exit status).
  Native ids are used only in internal message client fields.
- The server event loop blocks on requests when no wait is pending and
  non-blockingly polls owned child handles while a parent waits. Child exit
  state and wait replies are handled without a second process table.
- Verification: C shell `shmemtest`, `exectest`, `forktest` (including child
  `getppid() == parent getpid()`), C file I/O and `perfquick` pass.
- CI: **328.99 s, 158 smoke OK, 0 warnings, 105 host tests**; full QEMU initrd
  517,120 bytes; H618 base 391,048 bytes; native image 296,376 bytes.
- Limits: single-threaded polling while waiting; no process groups/sessions,
  credentials, signals, orphan/reparent policy, PID-reuse policy, exec
  notifications or multi-threaded processes yet. Fd/cwd state still clones
  lazily from the parent on the child's first POSIX request.


## I1b: high-resolution counter and performance harness (2026-12-21)

- Added `SYSCALL_COUNTER`/`SYSCALL_COUNTER_FREQ` (arm64 `CNTVCT_EL0`/`CNTFRQ_EL0`,
  x86 TSC, arm32 100 Hz fallback) and C `capax_counter`/`capax_counter_freq`.
  This is a generic measurement mechanism, documented in ADR-0103.
- Added `tools/qemu.py --accel tcg|hvf|kvm`; `perftest` (full samples) and
  `perfquick` (correctness subset) measure getpid/getppid/clock_gettime, file
  calls, socket creation, fork and waitpid with p50/p99 and timer-overhead
  subtraction.
- `perf-harness-smoke` runs `perfquick` under TCG as a correctness check only;
  no TCG latency is recorded as a performance claim in this status file.
- QEMU 9.2.1 + HVF on the Apple M1 host does not boot the ELF kernel (no serial
  output; a raw HVF probe prints `HVF`). A raw kernel/trampoline attempt also
  did not boot. KVM and H618 are unavailable here, so the numeric baseline
  remains blocked; this is a tooling/platform issue, not a claim of kernel
  performance.
- Source-level hop/copy inventory is recorded in ADR-0103: getpid/clock 0 user
  IPC + 1 syscall; file/socket paths 2 IPC hops today; C payloads inline 40/52;
  fork/wait use native kernel paths plus libc child bookkeeping.
- CI with perf harness: **337.64 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 513,016 bytes; native 296,376; H618 base 386,944.


## M4c.2 smoltcp network stack and POSIX sockets (2026-12-20)

- The net service runs `smoltcp 0.11.0` with DHCP/TCP/UDP over virtio-net,
  replacing the manual ARP/ICMP self-test. `m4c-net-smoke` checks stack/DHCP.
- Net caps flow init -> terminal/shell -> POSIX; the POSIX service attaches the
  shared page and exposes AF_INET TCP/UDP client sockets `socket`/`connect`/
  `send`/`recv`/`close`.
- `posix-net-smoke` is a C TCP client against a host test server at
  10.0.2.2:18080 (`capax-net-ok`).
- Limits: client-only (no bind/listen/accept/sendto/recvfrom/options/
  non-blocking/DNS/IPv6/AF_UNIX), 40-byte send/52-byte recv per call, eight
  sockets, no fork inheritance, no UDP POSIX smoke yet.
- At this milestone: full QEMU initrd 454,224 bytes, H618 base 386,944 bytes,
  CI 195.47 s / 155 smokes. The current timer milestone is above/current.


## POSIX monotonic timers and kernel sleep (2026-12-20)

- `SYSCALL_SLEEP_UNTIL` (0x2f) registers a thread in a 32-entry sleep queue
  with an absolute 100 Hz tick deadline; the timer path wakes only threads
  observed in `Blocked`, retries not-yet-blocked entries and reclaims dead
  entries. No POSIX timer policy is in the kernel.
- C `time.h`: `clock_gettime`/`nanosleep`/`sleep`/`usleep` at 10 ms resolution;
  `CLOCK_REALTIME` currently aliases the monotonic source (no RTC).
- `posix-timer-smoke` checks a 150 ms sleep with `[140, 2000]` ms elapsed.
- Limits: no signals/POSIX timer objects/interval timers/RTC, one deadline per
  thread, 32 sleepers, 10 ms granularity.
- Current sizes/CI: full QEMU initrd 471,144 bytes; H618 base 386,944 bytes;
  CI 319.02 s / 156 smokes / 0 warnings / 105 host tests.


## Current state

M0/M1/M2 and the **M3 objective list are complete**. M3 delivered the native
handle/error/object ABI, capability tables, endpoints, notifications, shared
memory, blocking waits, initrd/static ELF loading, spawn/exec/wait, a minimal
native runtime, a separate user-space console service, and a native serial
shell. **M3.5 SMP gate is CLOSED GREEN (ADR-0046); the ADR-0042 reopening is complete**: M3.5a (CPU topology discovery and the
2/4-vCPU QEMU matrix), M3.5b (per-CPU online state and arm64 PSCI AP bring-up),
M3.5c1 (per-CPU timer/GIC and AP IRQ foundation), M3.5c2 (per-CPU scheduler and
current-thread state), and M3.5c3 (reschedule IPI and idle-target wakeup) are
complete. On arm64, CPU1..3 execute the kernel trampoline, enable the shared
kernel mapping, configure their banked GICv2 timer PPI, take local timer
interrupts, run their own scheduler/run queues, execute pinned worker threads,
and receive GIC SGI reschedule IPIs. On x86_64, CPU1..3 are brought online by
LAPIC INIT/SIPI through a low-memory long-mode trampoline, load the shared
GDT/IDT, run a 100 Hz LAPIC timer, enter the per-CPU scheduler, and receive ICR
reschedule IPIs. On arm32, APs start via PSCI HVC; on x86_32, via a low-memory
INIT/SIPI trampoline and LAPIC fixmap. All four targets now boot 2-4 vCPUs and
run per-CPU schedulers, local timers, reschedule IPIs, a rendezvous TLB
shootdown with per-CPU IPI acknowledgement, and (on arm64) cross-core
notification wakeup of a blocked user thread. The arm32 four-vCPU instability
was a shared IRQ-mode stack and is fixed with per-CPU IRQ stacks. Per-AP x86
TSS, a cross-CPU user-mode smoke, a parallel initrd loader/exec/exit stress,
cross-target blocking IPC, and repeated IRQ/TLB stress are complete. The gate
was initially closed by ADR-0041, reopened by ADR-0042, and is now **CLOSED
GREEN by ADR-0046**. The scheduler split (M3.5h), process/capability/object
split (M3.5i), and multi-initiator TLB hardening (M3.5j) are complete. M4a is
in progress; M4a.1 (boot handoff and virtio-mmio discovery), M4a.2 (endpoint
capability transport), M4a.3a (device directory, device capabilities, MMIO),
M4a.3b1 (DMA/surface buffers), M4a.3b2 (per-device GIC IRQ delivery),
M4a.4 (modern VirtIO MMIO transport, virtio-gpu 2D and display service),
M4a.5 (virtio-input and input service), M4a.6 (terminal service, embedded
bitmap font and visual shell), and M4a.7 (x86_64 user boot, virtio-pci and
visual stack) are complete; M4a is accepted (ADR-0057). Post-acceptance M4a
remediation is complete: x86_64 PCI INTx/PIC completion (ADR-0058), a separate
device-manager service (ADR-0059), terminal scrollback and QMP Shift
(ADR-0060), and x86_64 native exec/exec-smoke (ADR-0061). The current board target is the **Orange Pi Zero 3 (Allwinner H618, arm64,
64-bit)** (ADR-0063). QEMU has no H618 model, so QEMU arm64 `virt` is the
pre-hardware validation platform. M4b.2 is complete on QEMU arm64 virt:
virtio-blk sector I/O, a separate CAPAXFS persistent filesystem service, and a
graphical terminal shell with `ls`/`cat`/`save`/`rm`; save + QMP screenshot +
reboot persistence are verified (ADR-0065, ADR-0066). M4c.1 adds a separate
virtio-net service on QEMU arm64 virt: MAC negotiation, RX/TX queues, ARP for
10.0.2.2 and an ICMP echo over QEMU user-mode networking (ADR-0067). M4d.1 adds
a separate virtio-snd audio service on QEMU arm64 virt: stream 0 S16/48 kHz
stereo, sixteen 440 Hz playback periods, control/TX queue verification
(ADR-0068). M4e.1 adds a desktop shell on QEMU arm64 virt with a panel, launcher
icons, taskbar and a framed 64x20 terminal window running the real shell and
filesystem (ADR-0069). M4e.2 adds an opt-in mouse, pointer, clickable launchers
and window hide/show (ADR-0074). The network stack now runs smoltcp/DHCP and provides POSIX client sockets; network servers/DNS/HTTP, process/signals, pointer/window
management UX, H618 firmware flashing/UART validation and physical drivers are
next. ADR-0070 adds the H618 early-boot kernel/DTB/boot-script scaffold,
ADR-0071 the optional mainline U-Boot/SPL/ATF build (931,409-byte combined
image), ADR-0072 a 64 MiB SD image assembled and mount-checked on macOS, and
ADR-0073 a serial-initrd variant expected to reach a UART shell; no H618
physical boot or drivers yet. The arm32 H3 QEMU target remains a board-like test, not the
target. M4b/M4c/M4d are in progress.

M2.1/M2.2 (physical frames, SMP-ready synchronization, kernel W^X) and
M2.3/M2.4/M2.5 (user mode, scheduler/timer preemption, task termination,
guard/pointer faults, local TLB shootdown, stress) remain complete on all four
targets. The reference target is arm64 QEMU virt (ADR-0014); validation order
is arm64 -> x86_64 -> arm32 -> x86_32, while all four targets keep booting in
CI. There is now per-device GIC SPI delivery for claimed Device capabilities on
arm64 (M4a.3b2), a user-space virtio-gpu 2D display service with QMP-verified
640x480 scanout (M4a.4), a virtio-input keyboard service receiving QMP-injected
keys (M4a.5), a terminal service with a native visual shell (M4a.6), and the
same visual stack on x86_64 through virtio-pci (M4a.7), now with PCI INTx/PIC
interrupt completion (ADR-0058), but still no general MSI/IOAPIC framework,
kernel framebuffer, restartable device manager or a full POSIX process/signal
layer; the network stack provides DHCP and POSIX client sockets; monotonic
POSIX clocks and blocking sleep are implemented; audio has a virtio-snd
playback self-test. The device manager is a separate service (ADR-0059); terminal scrollback
and QMP Shift are present (ADR-0060), and x86_64 exec/exec-smoke is present
(ADR-0061). M4a is accepted and the remediation is complete; M4b is in
progress. Board target is Orange Pi Zero 3 / H618, 64-bit (ADR-0063); QEMU arm64 virt is
the pre-hardware path. The arm32 H3 QEMU target boots with serial output
(ADR-0062) but is only a board-like test, not the target. M4b.2, M4c.1, M4d.1 and M4e.1 now provide
persistent FAT32/ext4 files/block I/O, a desktop shell with a terminal window,
smoltcp DHCP/TCP/UDP with POSIX client sockets and virtio-snd playback on QEMU arm64 virt
(ADR-0064..0069), the H618 early-boot scaffold is build-checked (ADR-0070), and
the optional U-Boot/SPL/ATF firmware build is verified (ADR-0071), the early SD
image is mount-checked (ADR-0072) and the serial-initrd variant is build-checked
(ADR-0073); network servers/DNS/HTTP, POSIX process/signals, mouse/window UX,
H618 flashing/UART validation and physical drivers are next. The reopened M3.5
gate is closed green by ADR-0046.

## M3.5h: scheduler lock split (complete 2026-12-18)

- Removed the single global `IrqLock<SmpScheduler>` from the kernel scheduler.
- Added `THREADS: IrqLock<ThreadTable<64>>` and per-CPU
  `RUNQUEUES: [IrqLock<RunQueue>; MAX_CPUS]`.
- At that increment the scheduler sat under the then-current `KERNEL`;
  M3.5i replaced `KERNEL` with `PROCESSES`/`CAPS[p]`/`OBJECTS`. Within the
  scheduler, `THREADS -> RUNQUEUES[cpu]`; current/ticks use only the per-CPU
  lock, thread metadata uses only `THREADS`.
- `ThreadTable::block` plus the new wake, block, start, terminate, exit, switch,
  and reaping paths all follow the split algorithm.
- Host tests: 96 (23 ABI + 73 kernel-core). Full SMP suite (`smp-sched`,
  `smp-tlb`, `smp-ipc`, `smp-user`, `smp-exec`, `smp-irq-tlb`) passes on all
  four targets at 2/4 vCPUs. `make ci`: exit 0 in 116 s, 0 warnings.
- `THREADS` remains a global narrower lock. M3.5i completed the
  process/capability/object split and M3.5j completed concurrent TLB
  hardening; the gate is closed by ADR-0046.

## M3.5i: process/capability/object lock split (complete 2026-12-18)

- Removed the global `KERNEL` lock. Process metadata, per-process capability
  spaces, and object state now have distinct locks:
  - `PROCESSES`: lifecycle state/exit code, Process-object id, shared-mapping
    slot, per-process child wait queues;
  - `CAPS[p]`: one capability space per process;
  - `OBJECTS`: object table/refcounts plus endpoint, notification, and
    shared-memory payloads.
- Documented order: `PROCESSES -> CAPS[p] -> OBJECTS`, with no path taking
  `PROCESSES` or `CAPS` while holding `OBJECTS` and no path holding two `CAPS`
  locks. Endpoint/notification wakeups take `THREADS -> RUNQUEUES` only from
  the object path; the scheduler never calls into process/capability/object
  locks.
- `mark_exited` wakes the per-process child wait queue; Process-object final
  release and exit trigger teardown. Capability revocation/teardown uses
  `release_report`, `revoke_report`, and `release_all_report` to reset final
  endpoint/notification/shared payloads and recursively reap freed child
  processes after locks are dropped.
- Host tests: 99 (23 ABI + 76 kernel-core). `make task-smoke` self-tests
  (capability, IPC, process, shared-memory, VM) pass on all four targets; full
  SMP matrix passes at 2/4 vCPUs. `make ci`: exit 0 in 80 s, 0 warnings.
- Limits: `PROCESSES` and `OBJECTS` are global domain locks and `THREADS` is
  the approved narrower global lock; endpoint/notification operations serialize
  on `OBJECTS`. Multi-initiator TLB hardening was completed by M3.5j. See
  ADR-0044 and `docs/m35i-process-lock-plan.md`.

## M3.5j: concurrent TLB initiators (complete 2026-12-18)

- Root cause: GICv2 `GICC_IAR` carries the SGI source CPUID in bits [12:10].
  The arm64/arm32 paths compared the raw IAR value with the 10-bit SGI ID, so
  SGIs from CPU1..3 were acknowledged but dispatch fell through. The
  CPU0-only stress masked the bug; x86 vectors have no source CPUID field.
- Fix: arm64 and arm32 write the raw IAR value to `GICC_EOIR` and dispatch on
  `raw & 0x3ff`. `tlb::shootdown` masks local interrupts for the whole request
  while waiting initiators poll TLB IPIs; the multi-initiator test calls the
  API without external masking. See ADR-0045.
- New `smp-tlb-multi-smoke`: every online CPU initiates; the barrier admits all
  online CPUs; 64 kernel-root shootdowns per initiator with reschedule-IPI load;
  exact ACK and matched totals are checked. All four targets pass at 2/4 vCPUs.
- `make ci`: exit 0 in 120 s, 0 warnings, 99 host tests. The final CI contains
  eight multi-initiator success lines across the four targets.

## M3.5 reopened work (complete 2026-12-18)

- **Scope (ADR-0042):** remove the temporary global `SCHEDULER` and `KERNEL`
  locks, harden concurrent TLB shootdown initiators, then re-run the full
  four-target matrix and gate review.
- **M3.5h scheduler lock split (complete 2026-12-18):** `SCHEDULER` replaced by
  `THREADS` plus per-CPU `RUNQUEUES`; scheduler order `THREADS ->
  RUNQUEUES[cpu]`. M3.5i later replaced the outer `KERNEL` lock. See ADR-0043.
- **M3.5i process/capability/object lock split (complete 2026-12-18):**
  `KERNEL` removed; `PROCESSES`, per-process `CAPS`, and `OBJECTS` locks in
  place with documented ordering. See ADR-0044.
- **M3.5j concurrent TLB initiator hardening (complete 2026-12-18):** GICv2
  IAR source CPUID mask on arm64/arm32 and all-CPU `smp-tlb-multi-smoke`
  stress. See ADR-0045.
- **M3.5k reopened gate review (complete 2026-12-18):** M3.5 is GREEN per
  ADR-0046. M4a is unblocked.

## M4a.1: boot handoff and virtio-mmio discovery (complete 2026-12-18)

- Kept QEMU's real arm64 DTB for M4a instead of the synthetic initrd DTB; the
  real tree exposes the 32 `virtio,mmio` transports and their interrupted
  resources. The initrd is loaded explicitly and passed as
  `capax.initrd=<start>,<size>` on `/chosen/bootargs`; standard
  `/chosen/linux,initrd-start/end` remains the primary path.
- `BootInfo` now carries up to 32 typed platform devices with MMIO base/length
  and resolved GICv2 INTID. The FDT parser resolves the root-level
  `virtio,mmio` nodes; the boot summary prints the count and first descriptor.
- arm32/arm64 smoke requirements now assert `devices=32 virtio_mmio=32` and the
  first transport at `0xa000000`, length `0x200`, GIC INTID `48`.
- This is boot discovery only: no kernel driver, device claim, MMIO mapping,
  IRQ delivery, DMA, or user-space device API. The device manager and drivers
  remain the next M4a increments.
- Verification: `make ci` exit 0 in 133 s, 0 warnings, 100 host tests (24 ABI +
  76 kernel-core); arm64 init, shell, exec, SMP-exec, and AP-init tests pass on
  the real DTB. See ADR-0047 and `docs/m4a-plan.md`.

## M4a.2: endpoint capability transport (complete 2026-12-18)

- Endpoints carry at most one capability per message. `SYSCALL_ENDPOINT_SEND_CAP`
  (`0x1b`) moves a capability out of the sender into the queued message;
  `SYSCALL_ENDPOINT_RECV_CAP` (`0x1c`) installs it in the receiver. The sender
  badge remains the receive result and the new capability handle is written to
  user memory (zero means no attachment). A nonblocking full receiver table
  leaves the message queued.
- Normal `SYSCALL_ENDPOINT_RECV` returns `NotSupported` and leaves a
  capability-bearing head message queued, so an old receiver cannot silently
  drop a transferred object reference.
- Endpoint, notification, and shared-memory creator capabilities include
  `TRANSFER`; process, thread, and address-space capabilities are not
  transferable. Self-transfer of the sending endpoint object is rejected.
  Spawn bootstrap capabilities still strip `MANAGE`/`TRANSFER`.
- Endpoint teardown drains queued capabilities and releases their object
  references (including shared-memory frames) recursively. Multi-endpoint
  reference cycles can leak bounded object references; see ADR-0048.
- Tests: 103 host tests (24 ABI + 79 kernel-core); the kernel self-test and the
  user init self-test cover transfer, refusal, handle use, and queued-cap
  teardown. Init, shell, exec, and AP-init smokes require the new markers.
- Found and fixed an x86_64 32 KiB boot-stack overflow when transfer metadata
  grew `ObjectState`: all boot stacks are now 128 KiB (ADR-0049). Full `make ci`
  passes in 143 s with 0 warnings and 103 host tests.
- See ADR-0048 and ADR-0049.

## M4a.3a: device directory, device capabilities and MMIO (complete 2026-12-18)

- The boot device table is copied into `ObjectState`; the arm64 init process
  receives a `DeviceDirectory` capability in bootstrap slot 1. `Device` and
  `DeviceDirectory` object kinds join the transfer whitelist; a Device object's
  final reference clears its exclusive claim.
- New syscalls: count (`0x1d`), claim (`0x1e`), and MMIO map (`0x1f`). The map
  places the device page in the arm64 device window at 768 MiB (32 pages, one
  per device index) with Device-nGnRnE attributes. The device window is skipped
  by address-space teardown, and normal user mappings/user-copy validation
  reject it. The user probe confirms a device address is rejected as a syscall
  buffer.
- The init device manager enumerates all 32 transports, claims/maps each,
  reads the VirtIO DeviceID at offset `0x008`, finds GPU (16) and input (18),
  and releases unneeded Device handles. It keeps the GPU/input capabilities for
  the driver work.
- `tools/qemu.py --visual` attaches `virtio-gpu-device` and
  `virtio-keyboard-device`; `make m4a-probe-smoke` requires the GPU/input
  markers. Normal init/shell/exec/AP-init runs require `device probe done`.
- Kernel self-test: DeviceDirectory/count/exclusive claim/reclaim on all four
  targets (`capax: device self-test ok`).
- Verification: `make ci` exit 0 in 149 s, 0 warnings, 104 host tests (25 ABI +
  79 kernel-core), all four builds, and `m4a-probe-smoke`. See ADR-0050.

## M4a.3b1: DMA and surface buffers (complete 2026-12-18)

- Added `DmaBuffer` objects backed by physically contiguous frames, with
  create/map/phys syscalls. The physical base requires `MANAGE`; mapping
  requires `MAP`/`READ` and is writable with `WRITE`.
- Added fixed user windows: DMA at 128 MiB (64 pages) and surface at 256 MiB
  (512 pages), one mapping per window per process. Mappings are normal memory;
  teardown skips the windows and normal mappings reject them. Object release
  defers freeing frames until all mappings are detached.
- The init device manager creates/maps a one-page DMA buffer and a 300-page
  (640x480x4) surface, reads their physical bases, and writes/reads the first
  and last mapped pages. The buffers remain capabilities for the display work.
- Kernel self-test creates/releases DMA and surface buffers and checks frame
  cleanup on all four targets (`capax: dma self-test ok`).
- Verification: `make ci` exit 0 in 58 s (incremental), 0 warnings, 105 host
  tests (26 ABI + 79 kernel-core), all four builds, init/shell/exec/AP-init, and
  `m4a-probe-smoke` with GPU/input markers. See ADR-0051.

## M4a.3b2: per-device IRQ delivery (complete 2026-12-18)

- Device claim reserves the device's GIC SPI in a dedicated `DEVICE_IRQS` route
  table; final Device release disables and clears it. Device capability `WAIT`
  gates `SYS_DEVICE_IRQ_WAIT`/`SYS_DEVICE_IRQ_ACK`.
- Blocking wait registers the thread, targets the waiting CPU, enables the SPI,
  and sleeps; the IRQ handler masks only that SPI, sets pending, and wakes the
  waiter without touching process/object locks. The driver clears its device
  and calls ACK; the kernel never acknowledges the device.
- GICv2 SPI enable/disable/clear-pending, Group 0, priority 0x80, and target
  programming are implemented. QEMU uniprocessor `ITARGETSR` is RAZ/WI; the SMP
  task self-tests verify the target mask. The self-test covers the real
  `handle_spi` pending path, wait/ack, and GIC enable readback.
- The init device manager verifies the user non-blocking wait/ack path on its
  first claimed transport. Live device-generated IRQ delivery and blocking wake
  were validated by M4a.4's first VirtIO control request (ADR-0053).
- Verification: `make ci` exit 0 in 149 s, 0 warnings, 105 host tests, 124
  smoke OK results, 22 aarch64 `device irq self-test ok` markers, and 5
  user `device irq path ok` markers. See ADR-0052.

## M4a.4: VirtIO MMIO transport, virtio-gpu 2D and display service (complete 2026-12-18)

- Added a no_std user-space `capax-virtio` modern virtio-mmio transport:
  version/device checks, VERSION_1 feature negotiation, split queue setup,
  descriptor/available/used rings, queue notification, interrupt status/ack,
  config accessors, and one in-flight chain helper.
- Added `capax-display-service`. Init hands it the GPU Device capability and
  revokes its own GPU capability; display is the only GPU owner. It maps MMIO,
  builds a 4-page DMA queue and a 640x480 B8G8R8A8 surface, drives control
  queue 0 through real Device IRQ wait/ack, and issues GET_DISPLAY_INFO,
  RESOURCE_CREATE_2D, ATTACH_BACKING, SET_SCANOUT, TRANSFER_TO_HOST_2D and
  RESOURCE_FLUSH. It draws a deterministic four-quadrant test pattern.
- QEMU `virt` defaults virtio-mmio to legacy version 1. The runner forces modern
  transport with `-global virtio-mmio.force-legacy=false` and configures the GPU
  at 640x480.
- Added QMP screendump support to the runner: `--qmp-screendump`,
  `--expect-screen`, and repeating `--expect-pixel`. The PPM is parsed directly;
  no host image library is used.
- `m4a-display-smoke` requires the init/display markers, a 640x480 screenshot,
  and four quadrant pixel checks. The first live device-generated GIC SPI and
  blocking wake were validated by this run (`capax-display: irq ok`).
- Verification: `make ci` exit 0 in 31 s (incremental), 0 warnings, 105 host
  tests, 125 smoke OK results, and QMP 640x480 4-pixel verification. See
  ADR-0053.
- Remaining for M4a at that point: terminal service/visual shell and
  cross-service surface/damage protocol (M4a.6), x86_64 virtio-pci port
  (M4a.7). QMP key injection and the input service followed in M4a.5.

## M4a.5: virtio-input and input service (complete 2026-12-18)

- Added `capax-input-service`. Init creates an input event endpoint, hands the
  keyboard Device capability as cap0 and the endpoint as cap1, and revokes its
  own keyboard Device capability. The shell/console never receive either.
- Added a reusable `MultiQueue` to `capax-virtio`. QEMU virtio-input consumes
  one descriptor per EV_KEY/EV_SYN event, so the service pre-posts 8 event
  buffers, consumes used entries, and re-posts each descriptor.
- The service uses the live keyboard GIC SPI through Device IRQ wait/ack,
  parses raw events, prints `capax-input: key type=1 code=30 value=1/0`, and
  forwards `MSG_INPUT_EVENT` messages on the endpoint for the future terminal.
  No key-to-text mapping is in the input service.
- QMP runner `--script` actions now support raw `qmp` commands; the runner sends
  QMP `send-key` after the input-ready marker. `m4a-input-smoke` verifies key
  code 30 down/up and the input IRQ.
- Verification: `make ci` exit 0 in 31 s (incremental), 0 warnings, 105 host
  tests, 126 smoke OK results, and the QMP send-key input run. See ADR-0054.
- Remaining for M4a at that point: terminal service/visual shell,
  surface/damage handoff, font/provenance, QMP key sequences + deterministic
  transcript (M4a.6), and x86_64 virtio-pci (M4a.7). M4a.6 now consumes the
  event endpoint; its shell output capability is send-only.

## M4a.6: terminal service and visual shell (complete 2026-12-18)

- Display service creates a private damage endpoint and sends the terminal a
  surface capability (`MAP|READ|WRITE|TRANSFER`) plus the damage endpoint
  (`SEND|TRANSFER`) over a one-way `display_control` handoff endpoint. The
  terminal maps the surface; damage rectangles return on the private endpoint.
  The display remains the only GPU/scanout owner. Partial transfers use the
  correct `(y*surface_width+x)*4` guest offset.
- Terminal service (`capax-terminal-service`) maps the 640x480 B8G8R8A8
  surface, renders an 80x30 text grid with embedded ASCII 8x16 glyphs and a
  cursor bar, handles screen-height scrolling, maps evdev codes to ASCII with
  shift state, and sends dirty rectangles to display.
- Input service events and shell output share one terminal-read endpoint. The
  shell receives only a send-only terminal output capability (`SEND|DUPLICATE`)
  and its own shell-input endpoint; it has no GPU, keyboard, surface, display,
  or raw-event receive capability. The terminal is the only receiver.
- Bitmap font: ASCII 0x20..=0x7e derived from public-domain `font8x8` by Daniel
  Hepper (based on public-domain IBM VGA fonts by Marcel Sondaar), 8x8 rows
  doubled to 8x16; attribution/license recorded in provenance.
- Init selects the visual path only when GPU and keyboard are both present;
  it starts display, input, and terminal, and the terminal spawns the native
  shell. With GPU only (M4a.4 display test), init keeps the serial path and the
  runner uses `--gpu-only` so the static test pattern remains observable.
- QMP runner `keys` action types strings as sequential `send-key` commands.
  `tools/terminal-smoke.json` types `help`, waits for the output, then types
  `echo hi`. `m4a-terminal-smoke` verifies terminal readiness, surface handoff,
  shell-ready and echoed input, help/echo output, three prompt markers, and a
  640x480 screendump with two pixel checks. The screenshot shows the prompt,
  commands, output, and cursor.
- Fixed a real M4a.6 transfer bug found by the terminal screendump: partial
  `TRANSFER_TO_HOST_2D` used offset 0 and duplicated the top-left strip into
  each damage rectangle. The display now uses the rectangle's guest offset.
- Verification: `make ci` exit 0 in 33 s (incremental final run), 0 warnings,
  105 host tests, all four kernel builds, 127 smoke OK results. See ADR-0055.
- Limits: arm64 modern virtio-mmio at this point; no multi-screen scrollback
  history navigation, mouse, resize, or compositor. The x86_64 port and
  acceptance review followed in M4a.7 (ADR-0056, ADR-0057); M4a is complete.

## M4a.7: x86_64 user boot and virtio-pci visual port (complete 2026-12-18)

- Added a dedicated x86_64 user target/linker (`targets/x86_64-user-capax.json`,
  `targets/x86_64-user.ld`), x86_64 builds of init/child/console/shell/shared/
  notifier/display/input/terminal, and an x86_64 initrd. The runtime uses
  `int 0x80` with rax/rdi/rsi/rdx/r10/r8/r9 on x86_64 and the existing
  `svc #0` arm64 ABI.
- Ported the ELF loader/init-smoke path, shared/DMA mapping, console/shell boot,
  and an initrd `init` process to x86_64. QEMU `pc` boots the x86_64
  kernel + initrd headlessly.
- Extended the Device ABI with `VirtioPci`, PCI metadata, and the stable
  `DeviceDescription` (`SYSCALL_DEVICE_INFO`). The device window uses an 8-page
  stride (32 slots, 256 pages) so the 16 KiB modern BAR fits; device pages use
  PCD|PWT and are rejected as ordinary syscall buffers.
- Added a kernel PCI scan for QEMU/SeaBIOS-assigned virtio-gpu-pci
  (1af4:1050) and virtio-keyboard-pci (1af4:1052) modern BAR4 functions. The
  kernel parses common/ISR/device/notify capabilities and the notify
  multiplier, enables memory/bus mastering, and appends DeviceInfo entries.
  BAR assignment remains firmware-owned.
- Added `capax_virtio::Pci` and a transport enum. Display and input services
  select Mmio/Pci from DeviceDescription and use the same surface, damage,
  terminal, shell, and raw-event capability contracts. x86_64 completion is
  polled; `device_irq_wait` is a non-blocking WouldBlock / blocking
  NotSupported stub and ack validates the Device capability. Markers are
  `virtio pci ok`, `poll ok`, and `capax-init: device polling path ok`.
- QEMU x86_64 visual mode attaches virtio-gpu-pci/virtio-keyboard-pci and
  passes `-vga none` so QMP screendump captures the 640x480 virtio-gpu scanout.
  `--gpu-only` keeps the static test pattern.
- Verified x86_64 with `init-smoke-x86_64`, `shell-smoke-x86_64`,
  `m4a-probe-smoke-x86_64`, `m4a-display-smoke-x86_64`,
  `m4a-input-smoke-x86_64`, and `m4a-terminal-smoke-x86_64`. The terminal QMP
  test types `help` and `echo hi`, checks the transcript and three prompts, and
  verifies a 640x480 screendump; the display test checks four quadrant pixels.
- Evidence: `make ci` exit 0 in 56 s (incremental final run), 0 warnings, 105
  host tests, all four kernel builds, 133 smoke OK results. See ADR-0056 and
  ADR-0057.
- Limits at M4a.7: x86_64 completion was polled; no general
  PCI/MSI/IOAPIC interrupt framework, hotplug, IOMMU, legacy I/O BAR, MSI-X, or
  kernel BAR assignment. One 640x480 surface/terminal, ASCII glyphs, no
  mouse/resize/compositor, and no multi-screen scrollback history. Init was the
  device manager; x86_64 had no exec-smoke; some SMP/AP smokes remain
  arm64-only. Post-acceptance: INTx/PIC replaces polling (ADR-0058), the device
  manager is separate (ADR-0059), scrollback/Shift are present (ADR-0060), and
  x86_64 exec-smoke is present (ADR-0061). A restartable manager, mouse,
  compositor, Unicode, and MSI/IOAPIC remain future work.

## Target correction, M4b.1 block probe and M4b.2 filesystem (M4b.2 complete 2026-12-18)

- **Target correction:** the user's board is Orange Pi Zero 3 / Allwinner H618,
  64-bit (1/2/4 GiB RAM, 16 MiB SPI flash). QEMU 9.2.1 has no H618 model, so the
  common OS is validated on QEMU arm64 `virt` first; the H3/Orange Pi PC QEMU
  target remains an arm32 board-like test, not the target (ADR-0063).
- **M4b.1:** init discovers VirtIO device id 2 and spawns the separate arm64
  `block` service with a control endpoint. The service maps the Device,
  initializes modern virtio, sets up queue 0, reads capacity and remains alive
  (ADR-0064). QEMU runner gained `--block`; `m4b-block-smoke` uses a 1 MiB raw
  disk (2048 sectors).
- **Evidence:** `make ci` exit 0 in 51.2 s (incremental), 0 warnings, 105 host
  tests, 138 smoke OK results including `m4b-block-smoke-arm64`. Existing arm64
  visual/init/shell smokes and all other target smokes remain green.
- **M4b.1 limits (historical):** capacity only at that checkpoint; no block
  request/response I/O, filesystem, persistent files, or shell file commands.
- **M4b.2:** the block service adds sector read/write over block request/reply
  endpoints with a shared page; the filesystem service mounts a flat persistent
  CAPAXFS v1 (superblock, 16 entries of up to 512 bytes) and the shell
  exposes `ls`, `cat`, `save`, `rm` through a four-capability contract (output,
  input, fs request, fs reply). A QMP test saves `hello`, verifies `cat`
  returns `world`, takes a 640x480 screendump, reboots QEMU with the same disk
  and verifies persistence; the host checks `CAPAXFS1` and file bytes. The
  screenshot is `docs/images/m4b2-graphical-shell-fs.png`. See ADR-0065/0066.
- **M4b.2 evidence:** `make ci` exit 0 in 231.1 s (full rebuild), 0 warnings,
  105 host tests (26 ABI + 79 kernel-core), 140 smoke OK results including
  two visual filesystem boots, block self-test, all baseline targets, and the
  x86_64 visual stack with the new four-cap spawn ABI.
- **Limits/next:** CAPAXFS is a flat 16x512-byte demo filesystem with no
  directories, permissions, free-sector allocator, fsck or journaling; the
  graphical shell is an 80x30 terminal, not a desktop; block/fs services are
  arm64 QEMU virt only. Next: network (M4c), audio, and H618 U-Boot/SPL/DTB plus
  physical drivers; QEMU has no H618 model.

## M4c.1 virtio-net ARP and ICMP (in progress 2026-12-18)

- Init recognizes VirtIO device id 1 and spawns a separate arm64 `net` service
  with its Device capability and a control endpoint. The kernel has no network
  stack.
- The service reads the negotiated MAC, uses one 8-page DMA buffer for RX/TX
  virtqueues, resolves ARP for the QEMU user-mode gateway 10.0.2.2 and completes
  an ICMP echo request/reply. Markers: `mac 52:54:00:12:34:56`, `arp ok`,
  `gateway mac 52:55:0a:00:02:02`, `icmp ok`, `io ok`.
- QEMU runner gained `--net`; `m4c-net-smoke` passes on QEMU arm64 virt with
  user-mode networking. `Transport` gained feature negotiation helpers for
  `VIRTIO_NET_F_MAC`.
- Evidence: `make ci` exit 0 in 58.8 s (incremental), 0 warnings, 105 host
  tests, 141 smoke OK results including `m4c-net-smoke-arm64`. See ADR-0067.
- Limits/next: self-test only; no control API consumer, shell `ping`, DHCP, DNS,
  UDP, TCP, HTTP, IPv6 or socket layer; x86_64 virtio-net-pci has transport
  support but no net smoke; H618 GMAC/Ethernet not implemented. Next: network
  API/DHCP and protocol stack, then audio and H618 BSP.

## M4d.1 virtio-snd playback (in progress 2026-12-18)

- Init recognizes VirtIO device id 25 and spawns a separate arm64 `audio`
  service with its Device capability. The kernel has no audio codec/mixer.
- The service sets up control/event/TX/RX queues, reads two streams from
  config, configures playback stream 0 as S16/48000/stereo (16384-byte buffer,
  4096-byte period), starts it, submits sixteen 440 Hz square-wave periods via
  the TX queue, checks all control responses and TX status, then stops and
  releases the stream.
- `m4c-audio-smoke` passes on QEMU arm64 virt with a `wav` audio backend and
  checks the captured PCM from the host (stereo/16-bit, 15,052 frames, samples
  +/-8000); markers include `streams 2`, `params ok`, `prepare ok`, `start ok`,
  `tone ok`, `stop ok`, `release ok`, `ready`. `m4c-audio-demo` uses coreaudio
  by default for an audible tone. Captured sample:
  `docs/audio/audio-tone.wav`.
- Evidence: `make ci` exit 0 in 57.1 s (incremental), 0 warnings, 105 host
  tests, 142 smoke OK results including `m4c-audio-smoke-arm64`. See ADR-0068.
- Limits/next: playback self-test only; no audio API consumer, capture, mixer,
  volume/jack, resampling, other formats, x86_64 audio smoke or H618 codec.

## M4e.1/M4e.2 desktop shell on QEMU (in progress 2026-12-18)

- The terminal crate gained a `desktop` feature: 640x480 gradient wallpaper,
  top panel, three launcher icons, bottom taskbar, and a framed 64x20 terminal
  window with title bar/buttons. It keeps the real shell, filesystem channels,
  key mapping, scrollback and display damage protocol. The terminal origin and
  dirty rectangles are parameterized.
- Init gained a `desktop-ui` feature that spawns the `desktop` image; a separate
  `initrd-desktop.img` is built. The normal terminal image/initrd remains the
  default for existing tests.
- `make desktop-smoke` types `help`, `save hello world`, `cat hello`, `ls` via
  QMP, verifies 640x480 with four pixel checks, and confirms the shell text and
  filesystem results. `make desktop-demo` opens the interactive QEMU window
  with a persistent demo disk.
- Evidence: screenshot `docs/images/m4e-desktop-shell.png`; `make ci` exit 0 in
  57.2 s (incremental), 0 warnings, 105 host tests, 143 smoke OK results
  including desktop smoke. See ADR-0069.
- M4e.2: QEMU `--mouse` attaches a virtual mouse only for desktop runs; a
  second generic input service shares the input endpoint. The terminal draws a
  save-under pointer, moves it with EV_REL, and implements clickable
  Terminal/Files/System launchers plus hide/show title buttons. Files/System
  send `ls`/`help` to the shell. `desktop-mouse-smoke` drives the pointer via
  QMP, clicks Files and verifies `capax> ls`/`mouse` with four screenshot
  pixels. Full CI: 72.80 s incremental, 0 warnings, 149 smokes. See ADR-0074.
- Limits/next: single window; no drag, maximize, multi-window compositor or
  task switcher; Files/System launch shell commands, not applications; QEMU
  arm64 only. H618 mouse/display drivers are not implemented.

## H618 early-boot scaffold (build-verified 2026-12-18; not physically booted)

- Added kernel `board-h618`: UART0 at 0x05000000 (16550), GIC-400 at
  0x03021000/0x03022000, RAM base 0x40000000 with a 2 MiB reserved boot area,
  DTB fallback 0x4e000000 and PSCI via SMC. ARM64 platform selection, UART,
  MMU/GIC mapping and PSCI dispatch are board-driven.
- The arm64 entry drops EL2->EL1 when U-Boot enters at EL2, preserves x0 and
  validates a bounded FDT magic before accepting the bootloader DTB; otherwise
  it uses the 0x4e000000 fallback.
- Artifacts: kernel ELF linked at 0x40200000, flattened raw `capax.bin` for
  U-Boot `go`, minimal 1/2/4 GiB DTBs, and `boot.cmd` loading kernel/DTB. The
  boot chain uses the board's existing U-Boot/SPL/ATF.
- `make h618-check` passes: ELF entry 0x40200000, 40,960-byte raw image, four
  CPUs with `method = "smc"` and correct memory ranges in all three DTBs.
- `make h618-firmware` builds mainline U-Boot 2027.01-rc4 (commit `2b2a68f`),
  SPL and ATF v2.16.0 (commit `87cc230`) with host clang/lld and produces
  `out/h618/firmware/u-boot-sunxi-with-spl.bin` (931,409 bytes), `u-boot.bin`,
  `sunxi-spl.bin`, `bl31.bin` (45,164 bytes) and `boot.scr`; it is optional,
  network-dependent and not part of CI. See ADR-0071.
- `make h618-sd` assembles `out/h618/capax-h618-sd.img` (64 MiB): MBR, U-Boot at
  8 KiB and a FAT16 partition with `CAPAX.BIN`, `CAPAX1G/2G/4G.DTB` and
  `BOOT.SCR`. macOS mounts it as `Windows_FAT_16` with the expected files; it
  was not written to a real SD. See ADR-0072.
- The serial-initrd variant is built with the H618 `init-smoke` kernel and a
  256 KiB initrd; its serial DTB adds
  `capax.initrd=0x4f000000,0x40000`, and `make h618-serial-sd` produces a
  second 64 MiB image with `INITRD.BIN`. The no-GPU/input init fallback to
  serial console/shell is already covered by QEMU; H618 hardware remains
  unvalidated. See ADR-0073.
- Final CI: exit 0 in 72.80 s (incremental; the full rebuild after the shared
  kernel/H618 changes was 175.1 s), 0 warnings, 105 host tests, 144 smoke OK
  results, `h618-check` ok. See ADR-0070 and ADR-0071.
- Limits: no physical H618 boot or flash, no UART validation, no storage/HDMI/
  USB/Ethernet/audio drivers, and MAX_PHYS_BYTES=4 GiB leaves 3 GiB usable on a
  4 GiB H618 board. The firmware build uses local source patches and an
  old-rust-lld workaround.

## M3.5 gate closure (historical; reopened by ADR-0042, final closure in ADR-0046)

- **Gate GREEN at that time; reopened by ADR-0042 and finally closed GREEN by ADR-0046.** The objective is satisfied with evidence on all four targets:
  2-4 vCPU boot/AP bring-up, per-CPU scheduler/timer/stacks, cross-core
  notification wakeup, TLB shootdown and stress, atomic refcount tests,
  documented locking, parallel initrd loader/exec/exit stress, and repeated
  cross-core IRQ/TLB stress.
- Final `make ci`: exit 0 in 27 s, 0 warnings, 95 host tests, all four kernel
  builds and the full smoke/SMP matrix.
- See ADR-0041 for the objective-to-evidence mapping and accepted limitations.
- M4a may begin; no M4a code has been started.

## M3.5a: CPU topology and SMP smoke matrix (complete 2026-12-17)

- `BootInfo` now carries up to four `CpuInfo` records (MPIDR affinity or
  APIC/x2APIC id), a `CpuStartMethod` (`psci`, `apic`, `spin-table`, `unknown`),
  and CPU-truncation state. CPU truncation participates in the boot-info
  truncation check.
- ARM FDT parsing tracks a node-kind stack and reads `/cpus` `#address-cells`,
  child CPU `reg`, and `enable-method`. x86 ACPI parsing validates the RSDP
  checksum, walks XSDT/RSDT, locates MADT, and records enabled Local APIC and
  x2APIC entries. PVH supplies `rsdp_paddr`; Multiboot1 scans the legacy RSDP
  window.
- The arm64 custom DTB for initrd boot now includes `/cpus` nodes because QEMU
  does not add them to an externally supplied DTB.
- `tools/qemu.py --smp N` plus `make smp-smoke` boot each target with 2 and 4
  vCPUs and require `capax: cpus=2/4` and the last CPU hardware id.
- At M3.5a, secondary vCPUs were not executing kernel code; M3.5b now brings
  arm64 APs online. Per-CPU scheduler/timer, IPIs, TLB shootdown, and SMP stress
  remain next.

## M3.5b: per-CPU online state and arm64 AP bring-up (complete 2026-12-17)

- `percpu` tracks an atomic online bitmask and boot CPU index. Early boot
  matches the executing CPU's hardware id (MPIDR affinity-0 on ARM, initial APIC
  id on x86) to BootInfo; each CPU has a hardware-id accessor on all targets.
- The arm64 secondary trampoline uses four 16 KiB BSS stacks, enables FP/SIMD,
  and calls the Rust secondary entry with the PSCI context id (BootInfo CPU
  index). PSCI `CPU_ON` uses the QEMU-virt HVC conduit and function id
  `0xc4000003`.
- The AP enables stage-1 translation with the boot CPU's shared `KERNEL_ROOT`
  (without rebuilding page tables), installs vectors on user-smoke builds,
  prints `capax: cpu N online`, marks its online bit, and parks in WFE.
- The boot CPU starts APs after boot OK, waits for all successful `CPU_ON`
  targets to report online, and prints
  `capax: smp online=N boot=<boot-index>`. Failed CPU_ON calls report the PSCI
  return code.
- `make ap-smoke` verifies CPU1..3 online with 2/4 vCPU; `make ap-init-smoke`
  runs the initrd/shared-memory/notification/shell stack with two vCPUs while
  APs are online. Other targets keep booting with only CPU0 online; their AP
  bring-up is M3.5d/M3.5e.
- Still missing at M3.5b: per-CPU GIC/timer/vector setup in normal builds;
  M3.5c1 now adds the timer/vector foundation. Per-CPU scheduler/current-thread
  state, IPIs, TLB shootdown, and cross-core stress remain.

## M3.5c1: per-CPU timer/GIC and AP IRQ foundation (complete 2026-12-17)

- GICv2/generic-timer setup is shared in an always-compiled
  `arch/arm64/timer.rs`; the boot CPU scheduler and APs use the same code.
- GICv2 PPI registers are banked per CPU. Each AP enables its own timer PPI
  (`init_local_ppi`), its banked CPU interface, and the EL1 physical timer
  before unmasking IRQ delivery.
- APs install a minimal 2 KiB-aligned vector table with a full trap-frame IRQ
  entry and a Rust AP IRQ dispatcher. The handler acknowledges GIC interrupts,
  rearms the local timer, increments a per-CPU tick counter, and prints
  `capax: cpu N timer ok` after three ticks.
- The boot CPU initializes the distributor before PSCI startup, waits for each
  AP's timer evidence, and prints `capax: smp ap_timers=N`.
- APs still do not run scheduler or user threads; per-CPU scheduler/current
  thread and reschedule IPI are M3.5c2.
- `make ap-smoke` and `make ap-init-smoke` now require `timer ok` and
  `ap_timers=1/3`, including with init/shared-memory/notification/shell on the
  boot CPU.

## M3.5c2: per-CPU scheduler and current-thread state (complete 2026-12-17)

- `SmpScheduler<64, MAX_CPUS>` separates a global thread table from per-CPU
  run queues/current threads. Each thread records an owner CPU; wakeups enqueue
  on that CPU and threads stay pinned to it.
- Kernel scheduler entry points are CPU-parameterized (`on_timer_cpu`,
  `start_cpu`, `block_current_on`, `terminate_current_on`) and derive the
  executing CPU from BootInfo hardware-id matching.
- Scheduler-enabled arm64 builds make each AP create an idle thread and enter
  its own scheduler after GIC/timer setup. AP timer IRQs drive that scheduler.
  Non-scheduler builds keep APs timer-only.
- `make smp-sched-smoke` pins a worker to CPU1..N and a waiter to CPU0; workers
  print `capax: cpu N sched worker` and the waiter prints `capax: smp sched ok`
  with 2/4 vCPUs.
- Host tests cover independent per-CPU currents, owner-CPU wakeups, per-CPU
  round-robin queues, and reclamation excluding current/idle on all CPUs.
- Locking: the whole scheduler is still under one global `IrqLock` in this
  increment. Per-CPU state and AP execution are real, but decisions serialize
  across CPUs; the thread-table/runqueue lock split and reschedule IPI are open.

## M3.5c3: reschedule IPI and idle-target wakeup (complete 2026-12-17)

- GICv2 SGI 0 is the reschedule IPI. Each CPU enables the SGI in its banked
  PPI/SGI setup; `GICD_SGIR` targets the CPU interface ID matching the BootInfo
  CPU index.
- The existing per-CPU pending-IPI router coalesces requests. Remote
  `create_thread_on`, user-thread creation, and `wake_thread` kick an idle
  target after releasing the scheduler lock; self-kicks are skipped.
- Boot-CPU and AP IRQ entries classify timer PPIs and reschedule SGIs. A
  reschedule SGI runs `sched::reschedule_cpu` without advancing the timer tick.
- `make smp-sched-smoke` now requires exact `capax: smp ipi=1` (2 vCPUs) and
  `capax: smp ipi=3` (4 vCPUs) markers, proving real SGI delivery.
- The scheduler is still serialized by one global `IrqLock`; the lock split,
  AP-to-boot IPI exercise, TLB/function-call IPIs, and x86/arm32 AP bring-up
  remain.

## M3.5d1: x86_64 INIT/SIPI AP bring-up (complete 2026-12-17)

- A real-mode/protected/long-mode trampoline is copied to physical 0x8000
  (SIPI vector 0x08); APs enter long mode through the boot identity PML4 and
  then use a kernel-text entry that switches to the W^X kernel root.
- The AP reads its APIC id via CPUID and selects a 16 KiB per-AP stack from a
  256-entry stack-top table. The BSP enables the local APIC, preserves PIC
  delivery through LINT0 ExtINT, and sends broadcast INIT + two broadcast SIPIs.
- APs print `capax: cpu N online`, mark their online bit, and park in
  `cli; hlt`. The boot CPU waits for all BootInfo CPUs; x86_64 APs do not yet
  have an IDT/TSS, LAPIC timer, IPIs, or scheduler participation.
- `make ap-smoke` now covers x86_64 with 2/4 vCPUs and requires the last AP's
  online marker + `smp online=2/4`; arm64 AP timer checks remain.
- x86_64 `sched-smoke` still passes with the LAPIC enabled and APs online;
  `timer_ack` sends both the PIC EOI and (when enabled) the LAPIC EOI.

## M3.5d2: x86_64 LAPIC timer, IPI, and per-CPU scheduler (complete 2026-12-17)

- In scheduler builds the BSP initializes the kernel GDT/TSS and IDT before
  SIPI. APs load the shared GDT (with a far return to selector 0x08) and IDT;
  per-AP TSS/GDT state is not yet created.
- APs enable their local APIC and start a periodic vector-0x20 LAPIC timer.
  QEMU's xAPIC timer counts virtual nanoseconds at divide-by-1, so 10,000,000
  counts gives 100 Hz (real-hardware calibration remains).
- Vector 0x20 is per-CPU: BSP PIT acks PIC+LAPIC, APs ack LAPIC, record timer
  evidence, and schedule. APs create an idle thread and enter the per-CPU
  scheduler; the BSP waits for online/timer evidence.
- Vector 0x21 is an ICR-delivered reschedule IPI. The shared pending-IPI path
  and `kick_cpu` now work on x86_64; `smp-sched-smoke` covers arm64 and x86_64
  with pinned AP workers and exact `capax: smp ipi=1/3` markers.
- Host tests remain 94. `make smp-sched-smoke` passes on both architectures
  with 2/4 vCPUs.

## M3.5e1: arm32 and x86_32 AP bring-up (complete 2026-12-17)

- arm32: BSP calls PSCI `CPU_ON` via HVC (`0x84000003`); APs select a 16 KiB
  BSS stack, enable the shared short-descriptor MMU root, print `online`, mark
  online, and park in WFI.
- x86_32: a real/protected-mode trampoline is copied to 0x8000 (SIPI vector
  0x08); APs read their APIC id, select a per-AP stack, jump to a kernel entry
  and enable PAE/NXE/paging with the shared kernel root.
- x86_32 LAPIC fixmap: the LAPIC page is mapped supervisor-only at virtual
  0xF0000 by splitting an entry in the existing first-2 MiB page table; user
  address spaces share the lower table. LINT0 ExtINT keeps PIC/PIT delivery.
- `make ap-smoke` now runs all four targets with `-smp 2` and `-smp 4`,
  requiring the last AP's `capax: cpu N online` and `smp online=2/4`.
- x86_32 PIT scheduler tests still pass with the LAPIC enabled.
- 32-bit APs park after online; per-CPU timers/vectors/scheduler remain next.

## M3.5e2: arm32 and x86_32 per-CPU timer, scheduler, and IPI (complete 2026-12-17)

- x86_32: BSP initializes GDT/TSS/IDT before SIPI; APs load the shared tables,
  enable LAPIC, run a periodic vector-0x20 timer, enter the per-CPU scheduler,
  and receive vector-0x21 ICR reschedule IPIs.
- arm32: BSP enables the GIC distributor before PSCI; APs install the shared
  vector table, configure banked GICv2 timer/SGI PPIs, start the physical
  generic timer, enter the per-CPU scheduler, and receive SGI 0 reschedule
  IPIs.
- On arm32 the timer IRQ only marks timer evidence; the AP idle thread prints
  `capax: cpu N timer ok` to keep timer IRQ handlers print-free.
- `make smp-sched-smoke` now covers all four targets with 2/4 vCPUs, pinned
  workers, `capax: smp sched ok`, and exact `capax: smp ipi=1/3` markers.
- Host tests remain 94. AP workers are kernel threads; per-AP x86 TSS/user-mode
  scheduling still remains.

## M3.5f1: cross-core TLB shootdown (complete 2026-12-18)

- `tlb::shootdown(root, vaddr, length)` serializes one request, publishes the
  root/range/sequence, flushes locally, sends a TLB IPI to every other online
  CPU, and waits until every online CPU acknowledges.
- Target CPUs route `TlbShootdown` through the pending-IPI router; a CPU waiting
  for the shootdown lock polls and acknowledges a pending TLB IPI even with
  interrupts masked.
- arm64 uses a full local `tlbi vmalle1`; arm32 uses full local `TLBIALL` for
  its global/ASID-0 user mappings; x86 uses `invlpg` per page.
- The timer TLB test hook now runs before `preempt`/`activate`, while the
  current root is still active.
- `make smp-sched-smoke` runs a kernel-root TLB self-test on all four targets and
  requires `acks=matched=online` with 2/4 vCPUs. At the f1 increment,
  `make smp-tlb-smoke` ran the real user-stack TLB test with 2/4 vCPUs on
  arm64, x86_64, and x86_32; f2a adds arm32.
- Shared-TSS safety: x86 TSS.RSP0 is updated only for user threads; per-AP TSS
  descriptors remain to be added before APs run user threads.
- At this increment, arm32 four-vCPU user-task TLB stress intermittently hit a
  shared IRQ-mode stack; f2a fixes it and restores arm32 to the real SMP TLB
  smoke.

## M3.5f2a: arm32 per-CPU IRQ stacks (complete 2026-12-18)

- Root cause of the four-vCPU arm32 user-task/TLB instability: the IRQ handler
  runs in IRQ mode on `SP_irq`, and every CPU shared one global 16 KiB
  `arm32_irq_stack_top`. Concurrent timer IRQ handlers corrupted each other's
  stack/context.
- Replaced it with four 16 KiB per-CPU IRQ stacks. The BSP initializes
  `SP_irq` in `start_secondary_cpus`; each AP does so before installing
  vectors or enabling its GIC timer.
- Removed the global IRQ-stack reset from the scheduler start and restore
  paths. The per-CPU stack persists across switches.
- arm32 `task-timer-smoke` and real user-page TLB stress with 4 vCPUs now pass
  repeatedly; arm32 is back in `make smp-tlb-smoke` (2/4 vCPUs).
- Host tests remain 94. `make ci`: exit 0 in 61 s, no warnings.

## M3.5f2b: cross-core notification wakeup and locking inventory (complete 2026-12-18)

- Arm64 user thread on CPU0 creates a notification and blocks in the native
  wait syscall; a kernel test worker pinned to CPU1 observes the scheduler
  `Blocked` state, signals the notification, and wakes the user thread with a
  reschedule IPI.
- The payload retries the wait, observes the notification bit, prints
  `capax-user: smp ipc ok`, and exits code 42.
- `make smp-ipc-smoke` runs with 2 and 4 vCPUs and requires
  signal-on-CPU1 -> user-ok -> task-exit.
- `docs/locking.md` records the lock inventory/order; `RefCount` has a new
  concurrent last-release host test (exactly one winner).
- `wake_thread` documentation now states that it kicks the target CPU.
- Blocking waits remain arm64-first; the test helper signals from a kernel
  worker, not a second user process.

## M3.5f2c: per-AP x86 TSS and cross-CPU user mode (complete 2026-12-18)

- x86_32 GDT gains four per-CPU TSS descriptors; x86_64 GDT gains four
  16-byte TSS descriptors and per-CPU double-fault IST1 stacks. APs load the
  shared tables and `ltr` their selector; scheduler activation updates per-CPU
  `esp0`/`rsp0`.
- GDT/TSS and IDT initialization is idempotent on the BSP, avoiding a rewrite
  of descriptors whose TSS busy bit was set by an AP.
- arm64 APs switch to the shared user vector table at timer tick 3 before
  timer-ok is recorded.
- `make smp-user-smoke` creates one user thread per online CPU (separate
  process/address space each) on all four targets with 2/4 vCPUs and requires
  N hello and N exit-code markers. All four targets pass.

## M3.5f2d: parallel loader/exec/exit stress (complete 2026-12-18)

- `user/execstress` is a static ELF that writes a start marker and calls
  `exec("child")`; the existing `child` image prints and exits 7.
- The arm64 initrd now includes `execstress` alongside `child`.
- `make smp-exec-smoke` creates two processes per online CPU, each with a
  freshly loaded address space from the initrd, and runs 2/4 vCPUs.
- With 2 vCPUs it requires 4 execstress starts, 4 child messages, and 4 exit-7
  markers; with 4 vCPUs it requires 8 of each. All pass.
- This exercises ELF loading, the native exec syscall, address-space teardown,
  and exit across CPUs. The init/shell/exec smokes still pass with the extended
  initrd.

## M3.5f2e: cross-target blocking IPC and arm32 SVC frame (complete 2026-12-18)

- Native blocking waits are enabled on all four targets; x86_64/x86_32 already
  converted `SYSCALL_BLOCKED` to `WouldBlock` and called `block_current`.
- The arm32 SVC handler now builds the full 80-byte scheduler `TrapFrame`
  (r0-r12, LR_svc/PC, SPSR, SP_svc, USR SP/LR, pad) and returns through
  `arm32_restore_frame`. The blocking path passes that frame to
  `block_current` and switches to the next frame.
- The cross-core notification test worker is shared in `sched::smp_ipc_worker`;
  x86_64/x86_32/arm32 gain native notification-wait payloads.
- `make smp-ipc-smoke` now covers all four targets with 2/4 vCPUs and requires
  signal-on-CPU1 -> user-ok -> exit-42.
- Arm32 task/timer/multi/stress/guard smokes remain green after the SVC frame
  change.

## M3.5f2f: repeated cross-core IRQ/TLB stress (complete 2026-12-18)

- `make smp-irq-tlb-smoke` runs on all four targets with 2 and 4 vCPUs.
- CPU0 performs 64 cross-core TLB shootdowns with interrupts masked and
  verifies every online CPU acknowledged and matched the kernel root.
- CPU0 also posts a reschedule IPI to one AP per round. Every AP keeps a
  runnable worker so TLB IPIs, reschedule IPIs, and timer preemption execute
  under load; a CPU0 waiter prints the final result.
- The target requires `capax: smp irq tlb stress ok rounds=64 cpus=N ipi=M`
  with a positive IPI count.
- The stress uses one TLB initiator; multi-initiator TLB polling is recorded as
  post-gate hardening.

## M3.0: native ABI and capability-table model (complete 2026-12-17)

- ADR-0013 is accepted: `ThreadId` stays scheduler-private; user-visible thread
  handles are capabilities; thread objects and run queues will be split with
  generation invalidation.
- Native ABI types added in `capax-abi`: 32-bit `Handle` (corrected in M3.2b
  to 15-bit slot + 16-bit generation with bit 31 reserved zero), monotonic
  `Rights`, opaque `Badge`, and the stable `Error` taxonomy.
  `Error::as_wire()`/`from_wire()` define the signed-word syscall result
  (negative is error).
- `capax-kernel-core::cap::CapabilityTable<N>` is a host-tested per-process
  table model: slot 0 reserved, generation checks on lookup/revoke, rights
  checks, badge storage, and permanent slot retirement on generation wrap.
  The global object table and `RefCount` ownership wiring are the next step.
- M3 plan: [m3-plan.md](m3-plan.md). Current host tests: 45 (17 ABI + 28
  kernel-core).

## M3.1a: global object table (complete 2026-12-17)

- `capax-kernel-core::object::ObjectId` is a 16-bit-slot/16-bit-generation
  internal reference; it is not a user handle. `ObjectKind` names Thread,
  AddressSpace, Endpoint, Notification, and SharedMemory objects.
- `ObjectTable<N>` owns object slots and reference counts: `create` returns the
  initial reference, `retain` adds a reference for a capability/mapping/IPC
  message, and `release` reclaims the slot on the last reference. Object slot
  generations prevent stale internal ids after reuse; generation wrap retires
  the slot.
- The host tests include a capability-table retain/revoke pairing: a capability
  holds one object reference, revocation returns the reference, and the object
  slot is reclaimed only after the owner releases the last reference.
- M3.1b1 adds explicit blocking/reschedule and fixed-capacity wait queues;
  thread objects versus per-CPU run queues, dynamic thread capacity, and
  stack/address-space reclaim remain M3.1b2.

## M3.1b1: explicit blocking and wait queues (complete 2026-12-17)

- `Scheduler::block_current_and_switch` saves the current context, marks the
  thread Blocked, and immediately selects the next runnable thread; blocking no
  longer depends on the next timer tick.
- `capax-kernel-core::wait::WaitQueue<N>` is a fixed-capacity FIFO of blocked
  `ThreadId`s: duplicate and full pushes are rejected, `remove` preserves order,
  and `wake_one`/`wake_all` mark waiters runnable through the scheduler.
- Host tests cover immediate switch, saved context, FIFO/bounded queue
  behavior, removal, and wake-one/wake-all ordering.
- Thread object/run-queue split, configurable capacity, generation-protected
  thread identity, and kernel-stack reclaim are complete in M3.1b2a/M3.1b2b;
  user address-space teardown remains M3.3.

## M3.1b2a: thread table / run-queue split (complete 2026-12-17)

- `capax-kernel-core::thread::ThreadTable<N>` now owns thread metadata: state,
  priority, kind, saved context, stack top, entry, argument, and address space.
  `capax-kernel-core::runqueue::RunQueue` owns ready bitmaps, round-robin
  cursors, current/idle, tick count, and the reschedule flag.
- `SchedulerN<N>` is the compatibility facade over the two pieces; `Scheduler`
  remains the default 16-thread alias used by host tests, while the kernel uses
  `SchedulerN<64>`. Capacity is const-generic, with u64 ready bitmaps supporting
  up to 64 schedulable threads.
- Host tests cover priority selection, round-robin, the thread/queue separation,
  and configurable capacities (4, 16, and 64). ThreadId generation/reclaim
  landed in M3.1b2b.

## M3.1b2b: thread identity and kernel-stack reclaim (complete 2026-12-17)

- `ThreadId` is now a 32-bit internal id (16-bit slot + 16-bit generation).
  Generation 0 is invalid; slot 0 remains a valid scheduler slot because the
  handle-ABI slot-0 reservation is separate.
- Reclaiming a dead thread advances the slot generation, so stale ThreadIds do
  not resolve to reused threads; generation wrap retires the slot. Tests cover
  stale-id rejection, slot reuse, and wrap retirement.
- The timer reaper reclaims one dead, non-current thread per tick and frees its
  kernel stack after the scheduler lock is dropped. The frame allocator is now
  an IrqLock so reaping from the timer path cannot deadlock against a thread
  holding the allocator.
- The kernel first-run trampoline now carries the raw generation-bearing id.
- User address-space root/leaf teardown is intentionally not claimed here; it
  is part of M3.3 process loading/teardown.

## M3.2a: native IPC ABI and object models (complete 2026-12-17)

- `capax-abi::Message` is exactly 64 bytes: 32-bit tag, 32-bit valid-word count
  (0..=14), and fourteen 32-bit words. Larger payloads use shared-memory
  capabilities; addresses are never cross-process message payloads.
- `capax-kernel-core::cap::CapabilitySpace` pairs a per-process capability table
  with the global object table: create consumes the initial object reference,
  install/duplicate retain, revoke releases, duplicate requires `DUPLICATE` and
  can only remove rights, and duplicate preserves the badge.
- Host-tested IPC object state machines: bounded FIFO `Endpoint` with sender
  badges and receiver/sender wait queues, coalesced 32-bit `Notification` with
  signal/take and waiter wakeup, and page-granular `SharedMemory` with mapping
  counts.
- Wait queues are now generic over `SchedulerN<N>`, so the kernel's 64-thread
  scheduler can use the same blocking primitives. Kernel process/syscall wiring
  is M3.2b; kernel endpoint/notification operations and the self-test are
  M3.2c1; user-pointer syscalls, shared-memory mapping, and the user IPC smoke
  are M3.2c2.
- ADR-0015 records the message and object semantics.

## M3.2b: kernel process/capability wiring and native syscall dispatch (complete 2026-12-17)

- Handle layout corrected before syscalls return handles directly: 15-bit slot
  + 16-bit generation + bit 31 reserved zero. This keeps success handles
  non-negative on 32-bit targets under the signed-word syscall convention.
- Kernel process table (16 slots) with one `CapabilitySpace<32>` per process,
  a global `ObjectTable<64>`, a 16-entry endpoint pool, and thread-to-process
  binding. User thread creation creates and binds a process before publication;
  kernel/idle threads use `NO_PROCESS`.
- Native syscalls added through a shared dispatcher on all four architectures:
  - `SYSCALL_ENDPOINT_CREATE = 0x10`,
  - `SYSCALL_CAP_DUP = 0x11`,
  - `SYSCALL_CAP_REVOKE = 0x12`.
  Legacy `write`/`exit` handling is unchanged. Results use `Error::as_wire()`
  for errors and direct handles/zero for success.
- `SYS_ENDPOINT_CREATE` installs SEND|RECV|DUPLICATE|MANAGE; the final
  capability revocation releases the object and resets the endpoint-pool slot.
- A task-smoke self-test creates a process, creates an endpoint, duplicates it
  with reduced rights, revokes both, checks the stale-handle error, and destroys
  the process. It passes on all four targets. User-mode trap-level IPC testing
  is M3.2c.
- Known limits: endpoint-pool cleanup when a process is destroyed while still
  holding endpoint capabilities is deferred to M3.3 process teardown (current
  self-test revokes first); user address-space teardown is also M3.3. The
  endpoint-create syscall is an unprivileged bring-up bootstrap until init or a
  capability factory exists.

## M3.2c1: kernel endpoint/notification operations (complete 2026-12-17)

- Kernel process methods now implement nonblocking endpoint `send`/`recv` with
  SEND/RECV capability rights and sender badge, plus notification
  create/signal/take with WAIT/SIGNAL rights. Missing capacity or empty queues
  return `WouldBlock`; no blocking wait path is exposed yet.
- Final capability revocation releases the object and resets the endpoint or
  notification pool slot. Endpoint/notification pool cleanup when a process is
  destroyed while still holding such capabilities remains M3.3 process teardown.
- The kernel self-test now creates a process, endpoint capability, sends and
  receives a tagged message, checks badge/message equality, exercises
  notification signal/take/WouldBlock, revokes both object capabilities, and
  destroys the process. It prints both capability and IPC markers on all four
  task-smoke targets.
- The task-smoke harness now requires `capax: capability self-test ok` and
  `capax: ipc self-test ok` markers explicitly.
- M3.2c2 adds message byte serialization, user write validation/copy-to-user,
  the user endpoint/notification syscall numbers, and the arm64 EL0 IPC smoke.

## M3.2c2: user-pointer IPC syscalls and arm64 user smoke (complete 2026-12-17)

- `Message` now has a fixed little-endian 64-byte user-memory encoding
  (`from_bytes`/`to_bytes`); lengths above 14 are rejected.
- `copy_to_user_current` and `validate_user_write_current` are implemented on
  all four architectures with present/user/writable page checks. Endpoint recv
  and notification wait validate the user output range before consuming a
  message or bits.
- Native syscalls added: endpoint send (0x13), endpoint recv (0x14), notification
  create (0x20), signal (0x21), and nonblocking wait (0x22). Handles, SEND/RECV
  and SIGNAL/WAIT rights, badges, and the signed error convention are enforced.
- arm64 EL0 payload through real trap entry: creates an endpoint, sends and
  receives a tagged message, checks payload/badge, creates a notification,
  signals/takes a mask, revokes both capabilities, prints `capax-user: ipc ok`,
  and exits 42. `task-ipc-smoke` is an explicit arm64-first CI target; the
  syscall dispatch and copy helpers build on all four targets.
- Still nonblocking: WouldBlock is returned instead of waiting. Blocking paths,
  shared-memory mapping, and reply ordering are deferred to M3.2c3; process and
  address-space teardown belongs to M3.3b.

## M3.3a: static ELF init and arm64 initrd (complete 2026-12-17)

- A standalone no_std user crate under `user/init` builds a static arm64 ELF at
  USER_CODE_64 with R+X text, R rodata, and R+W data segments. It writes
  `capax-init: hello` through the native write syscall and exits 42.
- `capax-kernel-core::elf` parses little-endian ELF64 executables without
  allocation: bounded program-header table, non-overlapping PT_LOAD segments,
  file/memory range checks inside the user window, and an entry point in an
  executable segment.
- The arm64 loader maps segment pages with W/X permissions, zeroes BSS, maps a
  writable user stack, creates a process/user thread at the ELF entry, and
  starts it through the scheduler.
- Arm64 QEMU direct ELF boot did not pass `-initrd` via `/chosen`; the runner
  generates a minimal DTB with memory and initrd properties and loads the image
  with QEMU's loader device. The kernel receives it through the existing
  BootInfo module path.
- The arm64 linker boot stack is increased from 32 KiB to 128 KiB in BSS after
  the loader exposed an overrun; the loaded file size is unaffected.
- `init-smoke` requires the capability/IPC self-test markers, init start,
  `capax-init: hello`, exit 42, and idle scheduling. It is arm64-first; other
  targets still compile with their existing smokes.

## M3.3b1: user address-space teardown (complete 2026-12-17)

- All four architectures now walk only the private user page-table branch and
  free leaf frames, intermediate page-table frames, and the private root:
  x86_64 PML4/PDPT/PD/PT, x86_32 PDPT/PD/PT, arm64 L0/L1/L2/L3, and arm32
  L1/L2 (including the 16 KiB four-frame root).
- The timer reaper frees a dead, non-current user thread's kernel stack and
  then its private address space after dropping the scheduler lock. Shared
  address spaces remain unsupported; a shared root needs a reference/lifetime
  model.
- A kernel self-test creates a private user address space, maps one user page,
  destroys it, and checks that the free-frame count returns to its initial
  value. `task-smoke`, `task-ipc-smoke`, and `init-smoke` require the marker
  `capax: vm self-test ok` (the base task-smoke runs it on all four targets).
- Process-table/address-space ownership, spawn/exec/wait, init capabilities,
  and the console service were deferred at this point; they were later completed
  in M3.3b2a/M3.3b2b/M3.3b3/M3.4a, and shared memory in M3.2c3a.

## M3.3b2a: initrd archive, process objects, and spawn/wait (complete 2026-12-17)

- The initrd boot module is now a validated `CAPXIRD1` archive with named
  entries (`init`, `child`); `tools/make_initrd.py` builds it, and the arm64
  init path finds `init`.
- The process table tracks `Running`/`Exited` state and a 32-bit exit code.
  User exit records the code; user fault termination records 139. `wait`
  returns `WouldBlock` until the child exits.
- `ObjectKind::Process` is a capability target. Spawn creates a child process
  object plus capability (WAIT/DUPLICATE/MANAGE) in the parent,
  `SYS_SPAWN(name)` loads a named static ELF from the initrd, and `SYS_WAIT`
  returns the exit code. No raw process id crosses the ABI.
- The kernel process self-test covers running/wait/exit/revoke/reclaim and
  prints `capax: process self-test ok`. The arm64 initrd spawns `child`, waits
  for exit 7, revokes the handle, and exits 42.
- Still pending: exec, process-owned address spaces, init capabilities/manifest,
  service restart, blocking wait, console service/runtime/shell.

## M3.3b3/M3.4a: native runtime, console service, and serial shell (complete 2026-12-17)

- A shared no_std `capax-runtime` crate wraps the arm64 native syscall ABI,
  fixed 64-byte messages, endpoints, spawn/wait/revoke, console read, write,
  and exit.
- `SYS_CONSOLE_READ` polls COM1/PL011 and returns a byte or `WouldBlock`.
- Spawn accepts two optional initial parent capabilities; the kernel duplicates
  them into the child's empty capability table at slots 1 and 2, giving fixed
  bootstrap handles `0x8001` and `0x8002`. Rights lose MANAGE and TRANSFER;
  DUPLICATE remains so the shell can delegate the console endpoints to children.
- A separate user-space console-service process polls serial input and exposes
  two endpoints: output from shell to console service and one-byte input from
  console service to shell.
- The shell implements line editing and built-ins (`help`, `echo`, `run`,
  `exit`), runs initrd images, waits for their exit status, and revokes the
  child handle.
- Init is a supervisor: it verifies spawn/wait with the child image, starts the
  console service and shell with the endpoint pair, and serializes the shell's
  exit status through the console service.
- `make shell-smoke` uses an `expect`/`send` JSON script to drive QEMU serial
  input: help with a line-edit correction, echo, run child (exit 7), and exit
  (shell exit 42, init exit 0).
- Still pending: exec, process-owned address spaces, service restart/blocking
  waits, shared-memory IPC, and non-arm64 user loaders/console services.

## M3.3b2b: arm64 exec (complete 2026-12-17)

- `SYS_EXEC` (0x18) loads a named initrd image into a new private address space
  and replaces the current ELF while preserving the process, capability table,
  thread, and kernel stack.
- The arm64 path resets the kernel-stack trap frame for a fresh EL0 context
  (zeroed registers, new entry, user stack), updates the thread's
  address-space root, switches TTBR0 (with TLB flush), and only then destroys
  the old private page tables.
- Failure before the switch frees the new address space and leaves the old
  image/frame intact. Non-arm64 dispatch returns `NotSupported`.
- The shell adds `exec <image>`. `make exec-smoke` sends `exec child` at the
  prompt; the shell process becomes the child image, keeps the console
  endpoint capabilities, prints via the console service, and exits 7. The init
  supervisor observes shell exit 7 and exits 0.
- Address spaces are still thread-owned; process ownership, service restart,
  blocking reads, and shared memory remain open.

## M3.2c3a: shared-memory objects and mappings (complete 2026-12-17)

- The ABI reserves a four-page shared window at `USER_SHARED_BASE_64/32`
  (512 MiB above the process-window base), disjoint from code/stack.
- SharedMemory objects own zeroed physical frames; `SYS_SHARED_CREATE(pages)`
  allocates frames and installs a MAP/READ/WRITE/DUPLICATE/MANAGE capability.
  `SYS_SHARED_MAP(handle)` maps the frames into the current process at the
  fixed window and increments the mapping count.
- Releasing the last capability marks the object released; frames are freed
  only when mappings reach zero. Process-slot destruction detaches mappings;
  exec detaches the old process mapping; private address-space teardown skips
  shared-window leaf frames while freeing page-table pages.
- Process creation now resets the two fixed bootstrap capability slots
  (0x8001/0x8002) to generation 1, fixing a slot-reuse bug that affected
  console/shell bootstrap caps. Spawn accepts one or two initial capabilities
  (a second without a first is invalid).
- The kernel self-test creates/revokes a one-page shared object and checks the
  free-frame count. Init creates/maps a shared page, spawns the `shared` child
  with the object capability, waits for exit 7, and verifies the child's magic
  value in the shared page.
- Still pending: blocking IPC (M3.2c3b), one-mapping-per-process/unmap policy,
  non-arm64 shared mappings, capability transfer over IPC, service restart, and
  process-owned address spaces.

## M3.2c3b: blocking endpoint/notification/process waits (complete 2026-12-17)

- Existing syscalls keep their numbers; the previously unused argument carries
  a block flag (bit 0): endpoint send/recv arg2, notification wait arg3, wait
  arg1. `block=0` preserves nonblocking behavior.
- With `block=1`, a would-block operation registers the current thread on the
  object's fixed wait queue. Endpoint send wakes one receiver, recv wakes one
  sender, notification signal wakes all waiters, and process exit wakes all
  process waiters.
- The syscall layer returns an internal blocked sentinel. Each trap dispatcher
  writes `WouldBlock` into the saved user result register, blocks the current
  thread through the scheduler, and resumes another frame. A wake makes the
  thread ready; it returns to user with `WouldBlock`, and the runtime retries.
- The native runtime adds blocking endpoint send/recv, notification wait, and
  process wait wrappers. Shell endpoint I/O and child waits are blocking; init
  process/notification waits are blocking. The console service keeps
  nonblocking endpoint operations so it can still poll serial input.
- `init-smoke` adds a notifier child that signals bits `0b101` while init blocks
  in notification wait; init verifies the bits and notifier exit 7. Shell,
  exec, and all other smokes still pass with blocking waits. Blocking is
  arm64-first; other targets ignore the block flag and remain nonblocking.
- Still deferred: timeouts/reply ordering, priority inheritance, process-owned
  address spaces, service restart, non-arm64 user loaders/console services, and
  a non-polling serial input path.

## M2.5: fault delivery and user-task termination (complete 2026-12-16)

- arm64 creates a scheduled EL0 user task with a kernel stack and a full
  816-byte trap frame (x0-x30, FP/SIMD, ELR/SPSR/SP_EL0). x86_64 and x86_32 use
  their ring-3 frames (22/14 words) and program the per-thread TSS RSP0/ESP0
  through the scheduler activation hook. arm32 enters USR through an SVC
  trampoline and its IRQ entry saves/restores the USR SP/LR bank, so user tasks
  can be preempted and then terminate via the SVC/data-abort path. `exit` and user faults call `terminate_current`, which marks the task
  dead, immediately selects the next thread, and returns the next frame to the
  shared trap restore path. A low-priority idle kernel thread then continues.
- `make task-smoke` verifies `capax-user: hello`, `capax: task exit code=42`,
  and `capax: task idle`; `make task-fault-smoke` verifies the data-abort path
  and `capax: task fault terminated` followed by idle. Both run on all four
  targets.
- `make task-guard-smoke` reads the absent top stack guard page from user mode
  on all four targets; the kernel reports `capax: user guard-page fault`, kills
  only the task, and continues with idle. `make task-badptr-smoke` calls `write`
  with a pointer to the guard page, observes `SYSCALL_ERROR`, and exits with
  code 7; the kernel does not fault. Both tests run on all four targets.
- The scheduler activation hook now selects the address space for every thread:
  user tasks switch TTBR0/CR3 to their own root, kernel/idle threads switch to
  the kernel root, and a redundant switch to the already-active root skips the
  TLB flush. x86 additionally updates the per-thread TSS RSP0/ESP0. Stacks and
  pages are not reclaimed. arm32 user tasks now run with IRQ enabled; user-mode
  timer preemption is exercised on all four targets.
- `make task-multi-smoke` builds two user tasks with separate address spaces.
  Both map code at the same virtual address; one executes the guard-fault
  payload, the other the hello/exit payload. The guard task dies and the hello
  task still exits 42 before idle runs. This passes on all four targets.
- `make task-timer-smoke` runs a long-loop user task and a same-priority kernel
  worker. The ordered marker check requires the worker to run before the user
  task exits, proving user-mode timer preemption and the return to the user
  task. It passes on all four targets, including arm32 after the IRQ entry
  learned to save/restore the USR SP/LR bank. The arm32 IRQ frame also stores
  `LR_irq - 4`, the standard IRQ return PC, which the stack-touching test
  exposed.
- `make task-tlb-smoke` unmaps the user stack page on a timer tick, performs the
  local TLB shootdown, and requires `capax: tlb fault observed` in that exact
  page before the task terminates. Without invalidation the task would keep
  using a stale translation. The interface is currently single-CPU; cross-CPU
  IPI shootdown belongs to the M3.5 SMP gate.
- `make task-stress-smoke` creates eight user tasks with separate address
  spaces (four guard-fault, four hello/exit). All four exits and four faults are
  counted before idle runs, exercising scheduling, per-thread root switching,
  and fault containment.
- SMP foundations in `capax-kernel-core`: `smp::CpuId`, `smp::IpiKind`, and
  `smp::PendingIpis` provide validated CPU identities and a per-CPU pending-IPI
  interface; `object::RefCount` provides the atomic object/capability lifetime
  primitive. Both are host-tested. Hardware IPI delivery and active per-CPU
  scheduling remain M3.5 work.
- Existing standalone `user-smoke`/`user-fault-smoke` paths remain as the
  halt-on-exit/fault isolation tests. `sched-smoke` remains the timer preemption
  test; `task-smoke` does not claim a timer tick because the payload may exit
  before the first tick. `task-timer-smoke` is the explicit user-mode timer
  preemption test.

## M2 final evidence (2026-12-16)

M2's acceptance gates are met on the boot CPU:

- All four targets build, boot, pass every smoke variant, and `make ci` is green.
- Kernel text RX, rodata RO/NX, data/BSS RW/NX; each target reports `mmu=wx`.
- Per-process roots, guard pages, multi-task isolation, live-page TLB
  invalidation, and user/kernel separation are tested; user faults terminate
  only the offending task.
- Threads, priority/round-robin scheduling, timer preemption, idle, user-mode
  timer preemption, `write`/`exit`, and user-process execution work on all four.
- 35 host tests cover allocator/policy/SMP-foundation logic; QEMU covers
  user/fault isolation and the eight-task stress path.
- SMP-ready foundations exist: per-CPU-shaped scheduler/tick state, IRQ-safe
  locking, CPU/IPI taxonomy, local TLB shootdown, and atomic object refcounts.
- Docs, status, metrics, and ADRs record the measured evidence.

Explicitly deferred: active SMP and cross-CPU IPI/TLB delivery (M3.5),
capability/object tables and handle design (M3, ADR-0013), kernel VA/KPTI/MMIO
layout (M3 precondition), general process lifecycle and stack/page reclamation,
and all drivers/filesystems/network/display/POSIX work. Those are not M2 claims.

## M2.4: kernel threads, scheduler, and timer (complete 2026-12-16)

- `capax-kernel-core::sched` is a no-heap, fixed-capacity policy engine: 16
  threads, eight priority levels, one ready bitset per priority, a per-priority
  round-robin cursor, and explicit `Ready`/`Running`/`Blocked`/`Dead` states.
  It has 17 host tests, including priority order, round-robin, idle fallback,
  block/wake, dead-thread exclusion, ticks, and capacity limits.
- Context switches use full architecture trap frames. A timer IRQ saves the
  current frame, asks the scheduler to preempt, and resumes either the same or
  another thread's saved frame. New threads get a synthesized kernel-mode frame
  and a first-run trampoline. Thread exit marks the thread dead and parks its
  stack until the next tick chooses another frame.
- x86_32 and x86_64 run a 100 Hz PIT channel routed through the 8259 PIC
  (vector `0x20`). arm64 runs the EL1 non-secure physical generic timer through
  a GICv2 PPI (DT PPI 14 = INTID 30). arm32 uses the ARMv7 physical generic
  timer and the same GICv2 PPI. QEMU direct boot runs in the platform secure
  state, so the interrupt is configured as GIC Group 0; a real platform must
  supply its actual group/PPI configuration.
- arm64 records x0-x30, FP/SIMD, FPCR/FPSR, ELR/SPSR, and SP_EL0 in the trap
  frame; arm32 saves the SVC context on each thread's stack and uses a
  dedicated transient IRQ stack, switching between IRQ and SVC modes to
  preserve the per-thread SVC SP/LR and return state.
- The smoke path uses two equal-priority kernel workers and one idle thread;
  one worker spins until the other has run, so the markers require timer
  preemption rather than a cooperative yield. Idle runs last and prints the
  tick count.
- A new `IrqLock` saves local interrupt state before taking a spinlock and
  restores it after release; the scheduler and serial console use it. This
  prevents same-CPU timer re-entry while a thread holds a lock.
- x86_64 long-mode IRET always consumes an RSP/SS pair, so both user and kernel
  trap frames have the same 22-word shape. x86_32 uses a 12-word kernel frame;
  returning to user still consumes the extra ESP/SS words.
- `make sched-smoke` builds feature-gated images for all four targets. Normal
  boot images and the user-mode images are unchanged. User-task scheduling,
  task termination/fault delivery, blocking/wakeup paths, per-CPU scheduler
  replication, and TLB-shootdown interfaces remain.


## M2.3: user-mode slices on all four targets (complete 2026-12-16)

- ADR-0011 fixes the user/kernel virtual layout: a 1 GiB per-process user
  window at 1 TiB on 64-bit targets (3 GiB on 32-bit targets), unmapped lower
  and upper guard pages, and supervisor-only kernel mappings in every user
  root. The 32-bit policy is implemented: kernel direct maps stop below 3 GiB
  and physical frames in `[3 GiB, 4 GiB)` are reserved.
- x86_64 builds a new PML4 per user process, copies the supervisor kernel
  mappings, and creates a private user branch in PML4 entry 2. x86_32 builds a
  new PAE root, copies the supervisor PDPT entries 0-2, and owns a private user
  page directory in PDPT entry 3. arm64 builds a private L0 root and user branch
  in L0 entry 2 (TTBR0), uses VBAR_EL1 with a lower-EL AArch64 vector table, and
  saves/restores x0-x30 plus FP/SIMD state across synchronous exceptions. arm32
  builds a private 16 KiB L1 table with the 3-4 GiB window, uses a 32-byte
  VBAR vector table, a SVC handler with banked SP/LR, and an abort handler that
  switches from Abort mode to SVC before using the kernel stack. Code is mapped
  RX, stack RW/NX, and guard pages are never mapped. The loader self-check
  (`capax: user guards=ok`) verifies guard absence before entering user mode.
- The x86 slices install GDT/TSS/IDT, switch stacks on privilege entry, enter
  ring 3 with `iretq`/`iret`, and handle `int 0x80`. arm64 enters EL0 with
  `eret` and handles `svc #0`; arm32 enters USR mode via SPSR/LR and handles
  `svc #0`. The first syscalls are `write` (fd 1, validated user buffer) and
  `exit`; user ranges are walked in the active page tables before copying.
- A user fault is caught by the kernel. The feature-gated fault payload writes
  to its read-only code page; QEMU observes a #PF/data abort at the code page,
  the `user write-protection fault` marker, and `user fault handled`. This test
  path halts after exit/fault; task termination and continuation belong to the
  scheduler/fault-delivery increments.
- `make user-smoke` and `make user-fault-smoke` build and run feature images for
  all four targets. The normal four-target boot images are unchanged.
- Follow-up hardening from increment E now covers invalid-user-pointer rejection
  on `write` (`task-badptr-smoke`) and a real top-guard-page fault
  (`task-guard-smoke`), in addition to the guard-absence check and read-only code
  write fault.

## M2.2: kernel MMU and W^X (complete 2026-12-16)

- Every target builds its page tables from the frame allocator and replaces the
  M1 bootstrap view before `boot OK`. Kernel text is RX, rodata is RO/NX,
  data/BSS are RW/NX, and the supervisor direct map is NX. No kernel page is
  writable and executable simultaneously.
- The page-table self-check runs before translation is enabled and verifies the
  leaf permissions for every kernel section plus the direct-map policy. All
  four targets print `capax: mmu=wx`; every QEMU smoke test requires that marker.
- x86_64: 4-level paging, 4 GiB supervisor direct map of 2 MiB NX pages, and a
  4 KiB split for the first 2 MiB (kernel image). `EFER.NXE` is required.
- x86_32: PAE 3-level paging with NX, the same 2 MiB split, and CR0.WP. PAE+NX
  are target requirements, so the QEMU test CPU moved from `qemu32` to
  `qemu64`.
- arm64: 48-bit VA, 4 KiB granule, 4-level stage-1 tree in TTBR0 with TTBR1
  disabled. Usable RAM blocks are mapped Normal RW/NX, the kernel's 2 MiB block
  is split into 4 KiB pages, and the PL011 UART is a 4 KiB Device page.
- arm32: ARMv7 short descriptors (no LPAE), TTBCR.N=0 and a 16 KiB 16 KiB-aligned
  L1 table allocated as four contiguous aligned frames. Usable RAM is mapped
  with 1 MiB sections, the kernel's 1 MiB section is split into 4 KiB pages, the
  PL011 UART is a Device section, domain 0 is Client, and SCTLR.AFE/TRE are
  cleared so AP/TEX have their architectural meaning.
- Linker assertions and runtime checks cap the kernel image at 2 MiB on x86 and
  arm64 and 1 MiB on arm32. The design and caveats are recorded in ADR-0010.

Verification at M2.2 completion:

- `make ci` exited 0 with 16 host tests (5 ABI + 11 kernel-core), four builds,
  four smoke tests, four panic-smoke tests, runner self-test, and size check.
- `make smoke` requires `frames free>0` and `capax: mmu=wx` on all four targets;
  all four reach `capax: boot OK`.
- Kernel image sizes: x86_32=28,996; x86_64=33,328; arm32=98,628; arm64=94,704
  bytes. All remain under the 256 KiB hard budget and the 128 KiB stretch
  target.
- Boot-to-`boot OK` medians (five QEMU/TCG boots, including page-table work):
  x86_32=107 ms, x86_64=107 ms, arm32=42 ms, arm64=39 ms. See
  `docs/metrics.md`; these are correctness/baseline numbers, not user-mode or
  IPC measurements.
- Still absent at M2.2 completion: user mode, per-process address spaces,
  guard pages, thread/scheduler/timer, syscalls, fault containment, and the
  user/kernel virtual-layout ADR. The kernel mapping is supervisor-only but
  there was no user isolation claim yet at that point.

## M2.1: frame allocator and SMP-ready foundations (complete 2026-12-16)

- New `crates/kernel-core`: a 4 KiB physical frame allocator with a fixed 4 GiB
  bitmap cap, 64-bit frame addresses, and an SMP-ready spinlock. Host tests
  cover usable/reserved maps, cap clipping, reservation rounding, allocation and
  free, double-free rejection, out-of-range memory, cross-thread mutual
  exclusion, and (added in M2.2) contiguous aligned allocation.
- Kernel integration reserves the first 1 MiB, the linked kernel image, DTB, and
  all boot modules, then reports `capax: frames free=N`. All four QEMU smoke
  tests require a positive frame count. On the current 128 MiB configurations
  the pre-page-table counts are x86_32=32433, x86_64=32426, arm32=32463, and
  arm64=32464.
- Linker scripts export `__kernel_start`, section boundary symbols, and
  page-aligned text/rodata/data/BSS. M2.2 uses those symbols for permissions.

## Completed baseline: M0 and M1

M0 (repository/tooling) and M1 (serial boot on all four targets) are implemented
and pass the local CI gate. Planning decisions accepted on 2026-12-16: ADR-0008
(user-space module layering and the visual-first stack), ADR-0009 (SMP-ready
design and the M3.5 SMP gate), ADR-0010 (kernel W^X and direct-map policy),
and ADR-0011/ADR-0012 for the M2.3/M2.4 boundaries. ADR-0013 is accepted for
M3 thread-handle/capability identity; it records constraints only and does not
change the M2.4 scheduler. ADR-0014 makes arm64 QEMU virt the reference target
and sets the validation order arm64 → x86_64 → arm32 → x86_32.

### Implemented

- Custom target specs and linker scripts for `x86_32`, `x86_64`, `arm32`, and
  `arm64` in `targets/`.
- One Rust Cargo workspace with `crates/abi` (normalized `BootInfo`),
  `crates/kernel` (no_std kernel), and `crates/kernel-core` (host-testable
  allocator/synchronization logic).
- Boot entry paths:
  - x86_32: Multiboot2 header plus Multiboot1 companion header for QEMU direct
    boot; 32-bit entry into Rust.
  - x86_64: Multiboot2 header plus PVH ELF note; 32-bit entry builds the early
    identity map and enters long mode.
  - arm32/arm64: ELF direct boot at 0x40200000; arm64 enables FP/SIMD; BSS and
    stack setup; DTB in r2/x0 with QEMU-virt fallback at 0x40000000.
- Boot parser modules for Multiboot2, Multiboot1, PVH/Xen start info, and FDT;
  all feed the same fixed-capacity `BootInfo` (memory map, modules, command
  line, DTB extent, optional framebuffer).
- Polled serial console: COM1 on x86, PL011 on QEMU-virt ARM.
- Architecture-independent panic handler with `PANIC`/`HALT` markers; a
  test-only `panic-smoke` feature exercises it on every target.
- Offline build system: `tools/build-sysroot.sh` compiles core from the
  installed rust-src (core and alloc) and vendored `compiler_builtins` per target; normal Cargo
  builds use the resulting sysroot with the toolchain's `rust-lld`. No network
  or toolchain update is needed.
- Makefile targets, QEMU runner in `tools/qemu.py`, smoke/metrics scripts,
  `tools/check-size.sh`, and a GitHub Actions CI workflow skeleton.

### Verified commands and results (latest)

Run on the Apple M1 development host with QEMU 9.2.1 (TCG), rustc 1.80.0.

| Command | Observed result |
| --- | --- |
| `make ci` | exit 0 in 335.51 s with Rust 1.80, FAT32/ext4, POSIX network sockets (TCP client + TCP server bind/listen/accept with peer address, two sequential connections, socket poll/select, names, TCP shutdown half-close, non-blocking accept/recv/send, socket SIGPIPE/EPIPE with MSG_NOSIGNAL and UDP bind/sendto/recvfrom), pipe/file/device poll, pthread mutex/cond, async SIGCHLD, stat/fstat, dup/dup2, lseek, malloc/free/stdio/errno, POSIX rename/mv on FAT32/ext4 files and directories, environment APIs and startup/exec env propagation, shell `$NAME` expansion, quoting/backslash escaping, `$?`, source scripts, non-interactive sh modes, shell comments, base utilities and file-replacement rename, O_APPEND/O_EXCL and `>>`, putenv/clearenv, utility options and pthread detach/keys/timedwait, `/dev/block0` read-only bridge and directory-replacement rename, shell command lists/test and single-line/multiline/nested if/while with per-command expansion, for loops, break/continue/until and extended base utilities, positional params/shift, shell functions/return, eval/function-call redirection/restorable stdio, elif branches/control status, printf/set/positional lists, assignments/read, heap-backed environment ownership, shell case/pattern matching, `tr` utility, command substitution, pipeline redirections, terminal input echo, Unix demo, C portability portcheck harness, minimal full userland tools, sed/date/expr/stat/kill, filesystem ELF execution with `/bin`, Capax Apps bundles and Launchpad, and COW-aware fork syscall writes/barrier, HVF performance budget gate, static __thread TLS, monotonic timers, process server, generic upcall mechanism, POSIX signal foundation (including pipe SIGPIPE and exec reset), stage-1 per-process stdio/redirection, user-space pipes and N-stage shell pipelines with stdin redirection, `/dev/null`/`/dev/zero`/`/dev/console` POSIX devices (console via native capability), user threads/TLS, native-only image and perf harness correctness (162 smoke, 0 warnings); fmt check, host clippy, 107 host tests, four baseline kernel builds, `h618-check` + `h618-serial-check` (H618 early + serial-initrd kernels/DTBs/boot scripts; no physical boot; optional `h618-firmware`/`h618-sd`/`h618-serial-sd` are not in CI), arm32 H3 QEMU target, real-DTB smoke assertions, four panic-smoke tests, all-target SMP/scheduler/TLB/IPC/user smokes, x86_64 and arm64 M4a visual QMP tests, `h3-smoke`, `m4b-block-smoke`, `m4b-fs-smoke` (save/cat/ls, screenshot, reboot, host image check), `m4b-fs-ext4-smoke` (ext4 save/cat/ls + reboot), `posix-file-ext4-smoke`, `posix-dir-ext4-smoke`, `m4c-net-smoke` (smoltcp DHCP/stack), `posix-net-smoke` (POSIX TCP client + UDP bind/sendto/recvfrom), `posix-tcp-server-smoke` (TCP bind/listen/accept, poll/select readiness, names, peer address and two sequential real host clients through QEMU hostfwd), `posix-timer-smoke` (clock_gettime/nanosleep), `native-smoke` (native shell without POSIX/C), `posix-shell-smoke` (fork/exec/wait through process server, upcall + POSIX signal + SIGPIPE/exec reset + async SIGCHLD + stdio/redirection + N-stage pipeline/stdin + thread/TLS/mutex/cond + poll + /dev test), `perf-harness-smoke` (counter/harness correctness under TCG), `m4c-audio-smoke` (virtio-snd tone + host WAV check), `desktop-smoke` (desktop shell + terminal window + QMP 4-pixel check), `desktop-mouse-smoke` (QMP mouse/click + shell output), all-target AP/user/scheduler/task smokes, init/shell/exec smokes, runner self-test, size check |

| `make perf-hvf-check` | local HVF budget gate passes: full perftest 702 ms, open/read/close 7.9-9.7 us, socket 8.5 us, write 1.54 ms, fork 0.47 ms, waitpid 5.4 us; TCG CI is unaffected |
| `make smoke` | x86_32, x86_64, arm32, arm64 all reach `capax: boot OK`; memory regions > 0; positive physical-frame counts; `capax: mmu=wx`; protocols: `multiboot1`, `pvh`, `device-tree`, `device-tree` |
| `make smp-smoke` | all four targets boot with `-smp 2` and `-smp 4`, print `capax: cpus=2/4`, `start=apic`/`psci`, and CPU hardware ids `cpu[1] id=0x1` / `cpu[3] id=0x3` |
| `make ap-smoke` | all four targets boot 2/4 vCPUs; arm64/x86_64 run timer/scheduler checks where applicable, while arm32/x86_32 require `capax: cpu 1/3 online` + `smp online=2/4` |
| `make ap-init-smoke` | arm64 initrd/console/shell run with two vCPUs while CPU1 is online and taking timer interrupts; all init/shell markers still pass |
| `make smp-sched-smoke` | all four targets run pinned AP workers, per-CPU timers, reschedule IPIs, and the kernel-root TLB self-test (`acks=matched=online`) with `-smp 2` and `-smp 4` |
| `make smoke-panic` | all four targets print `capax: PANIC: ...`, then `capax: HALT` after the W^X switch |
| `make runner-self-test` | a missing marker is rejected with a non-zero exit after the timeout |
| `make size-check` | 28,996 / 33,328 / 98,628 / 94,704 bytes for x86_32 / x86_64 / arm32 / arm64; all under the 256 KiB budget |
| `make user-smoke` | all four feature images print `capax: user guards=ok`, `capax-user: hello`, and `capax: user exit code=42` after entering user mode |
| `make user-fault-smoke` | all four feature images write to a read-only user code page; the kernel reports a user fault, `capax: user write-protection fault`, and `capax: user fault handled` |
| `make sched-smoke` | all four feature images print `sched worker=2`, `sched preempt ok`, and `sched idle ticks=N` with N>0; the idle thread runs only after both workers exit |
| `make task-smoke` | all four feature images print `task starting`, user hello, `task exit code=42`, and `task idle ticks=N`; the kernel continues after the user task dies |
| `make task-fault-smoke` | all four feature images fault, print `user write-protection fault`, `task fault terminated`, and `task idle ticks=N`; the kernel continues after the user fault |
| `make task-guard-smoke` | all four feature images read the top stack guard page, print `user guard-page fault`, terminate only the task, and continue with idle |
| `make task-badptr-smoke` | all four feature images call `write` with a guard-page pointer, receive `SYSCALL_ERROR`, exit with code 7, and continue with idle |
| `make task-multi-smoke` | all four feature images run two user tasks with distinct address spaces; one guard-faults, the other exits 42, then idle |
| `make task-timer-smoke` | all four feature images preempt a long-loop user task with a same-priority kernel worker before the user task exits |
| `make task-tlb-smoke` | all four feature images unmap the user stack page, perform a local TLB shootdown, and require a fault in that page |
| `make task-stress-smoke` | all four feature images run eight user tasks with separate roots (four guard faults, four exits) before idle |
| `make task-ipc-smoke` | arm64 EL0 endpoint/notification smoke prints `capax-user: ipc ok` and exits 42 |
| `make init-smoke` | arm64 init supervisor verifies spawn/wait, shared memory, and blocking notification wait, starts console service and shell, and observes the shell prompt |
| `make shell-smoke` | scripted QEMU input exercises help (with DEL correction), echo, `run child` (exit 7), and exit (shell 42, init 0) |
| `make exec-smoke` | scripted `exec child` replaces the shell image, keeps capabilities, and reports shell exit 7 / init exit 0 |
| `make metrics` | five QEMU runs per target for the normal images; see `docs/metrics.md` |

Representative headless smoke output:

```text
capax: arch=x86_64 protocol=pvh
capax: memory_regions=7 usable_bytes=133692416 modules=0
...
capax: frames free=32426
capax: mmu=wx
capax: boot OK
capax-smoke: OK x86_64 in 107 ms (33328 bytes)
```

x86_64 user-mode smoke output (feature-gated image):

```text
capax: mmu=wx
capax: boot OK
capax: user guards=ok
capax: entering user mode
capax-user: hello
capax: user exit code=42
```

Observed boot-info evidence per target:

- x86_32: Multiboot1; 6 QEMU memory regions; `usable_bytes=133692416`;
  command line supplied by QEMU.
- x86_64: PVH; 7 QEMU memory regions; `usable_bytes=133692416`.
- arm32 and arm64: device tree at 0x40000000; one usable 128 MiB region
  starting at 0x40000000; DTB length 0x100000.

### Known gaps and caveats

- All four targets have user mappings, user/kernel transition, per-process
  roots, guard pages, and a handled user fault in the feature-gated test path.
  The paths halt after exit/fault; there is no general init/ELF loader,
  user-task scheduler, capability, IPC, general interrupt framework, driver,
  filesystem, network, framebuffer, or POSIX layer. The kernel is still not a
  usable OS.
- Kernel threads and timer preemption exist in the feature-gated `sched-smoke`
  path on all four targets. All four now have scheduled user-task termination
  for exit/fault. User-mode timer preemption is exercised by `task-timer-smoke`
  on all four targets. Per-thread address spaces switch
  on activation, and the feature-gated multi-task test runs two distinct roots;
  task stacks/pages are not reclaimed. There is no KPTI or general process
  lifecycle/teardown yet. The 32-bit direct-map restriction and frame reservation
  from ADR-0011 are implemented. Guard-page fault delivery and
  invalid-user-pointer syscall validation are covered by dedicated feature-gated
  tests. A local single-CPU TLB-shootdown test is covered; cross-CPU IPI
  shootdown belongs to the SMP gate.
- Direct-map caveats: x86_64 maps all 4 GiB identity (including non-RAM
  regions) as supervisor RW/NX, so MMIO cacheability must be revisited before
  kernel or driver use. x86_32 maps below 3 GiB and ARM maps usable RAM below
  3 GiB plus explicit UART/GIC Device mappings; ARM leaves caches off and
  future timer/device accesses need explicit mappings. The x86_64 direct map
  also aliases MMIO addresses with write-back cacheability; moving MMIO to
  explicit Device mappings and choosing the kernel VA/KPTI layout is an M3
  precondition (see ADR-0013 and the next-step notes).
- The x86_32 target requires PAE and NX; the local QEMU runner now uses
  `qemu64` for it. This excludes CPUs without those features by design.
- The M1 entry path still uses a temporary bootstrap mapping/MMU-off window
  before the M2.2 switch. It is not the normal address-space model, but it is
  still a small piece of boot code to reduce later.
- All four slices verify guard-page absence structurally, a read-only write fault,
  a real top-guard-page fault, invalid-user-pointer rejection on `write`, and a
  local TLB-shootdown test; cross-CPU IPI shootdown and task stack/page
  reclamation remain pending.
- The QEMU direct paths are not Multiboot2: x86_32 uses the Multiboot1 companion
  header and x86_64 uses PVH. Multiboot2 headers/parsers exist and share the
  boot path but are not boot-tested by the local QEMU harness.
- The ARM DTB-at-0x40000000 fallback is QEMU-virt-specific; real bootloaders
  must pass r2/x0.
- The framebuffer field in `BootInfo` is not populated by these handoffs and
  there is no framebuffer console. The first framebuffer demo requires user
  mode plus a display service/driver, so that the kernel stays free of video
  drivers.
- Board support is not implemented: no i.MX6, Orange Pi, ARMv6, ARMv9 feature
  work, TV box, or phone/tablet ports. Those are later board/ISA tracks
  (ADR-0006). The Apple M1 is only a build/QEMU host; no bare-metal macOS
  replacement or dual boot is attempted.
- No source compatibility layer, libc, C/C++ toolchain, dynamic linker, or
  Linux source shims exist yet (ADR-0007). Binary Linux compatibility is parked.
  `docs/posix-profile.md` is a planning skeleton and explicitly not a declared
  profile; `docs/porting-drivers.md` is an M4 design skeleton.
- CI GitHub Actions is blocked by GitHub's account billing lock; the job does
  not start. The local `make ci` gate passes. Cross-kernel clippy is not wired;
  clippy currently covers the host `capax-abi` and `capax-kernel-core` crates.
- Metric regression gating (>10%) is not automated yet; the current boot
  baseline is in `docs/metrics.md`.
- Active SMP, per-CPU scheduling, init/console/shell, and the M4a device
  discovery/service-capability foundation are in place. M4a drivers, display,
  input, terminal, and the visual stack are not implemented yet. The GIC
  group/PPI configuration is QEMU-direct-boot-specific and must become platform
  data.

## Next step

M3.0, M3.1a, M3.1b1, M3.1b2a, M3.1b2b, M3.2a, M3.2b, M3.2c1, M3.2c2, M3.3a,
M3.3b1, M3.3b2a, M3.3b2b, M3.3b3/M3.4a, M3.2c3a, and M3.2c3b are complete.
The M3 objective list is complete. Deferred hardening: process-owned address
spaces, service restart, non-arm64 user loaders/console services, timeouts/
reply ordering, and a non-polling serial input path. M3.5 is closed GREEN by
ADR-0046. M4a is complete and accepted (ADR-0057): M4a.1, M4a.2, M4a.3a, M4a.3b1
(DMA/surface buffers), M4a.3b2 (per-device GIC IRQ delivery), M4a.4 (modern
VirtIO MMIO transport, virtio-gpu 2D and display service), M4a.5 (virtio-input
and input service), M4a.6 (terminal service, bitmap font and visual shell), and
M4a.7 (x86_64 user boot, virtio-pci and visual stack) are complete. The
post-acceptance remediation (INTx/PIC, separate device manager, scrollback/QMP
Shift, x86_64 exec-smoke) is also complete (ADR-0058..0061). The current target is Orange Pi Zero 3 / H618, 64-bit (ADR-0063); QEMU arm64
virt is the pre-hardware path. M4b.2 now provides persistent CAPAXFS files and
`ls`/`cat`/`save`/`rm` in the graphical terminal shell; M4c.1 added a virtio-net ARP/ICMP service; ADR-0099 replaces it with a
smoltcp DHCP/TCP/UDP stack and POSIX client sockets. M4d.1 adds virtio-snd
playback and M4e.1 adds the desktop shell (ADR-0065..0069). Next: network
servers/DNS/HTTP, process/signal semantics, mouse/window management, H618
U-Boot/SPL/DTB and physical drivers including the H618 audio codec (early
kernel/DTB/boot-script scaffold now build-checked, ADR-0070). The H3 QEMU target remains a board-like arm32
test. See `docs/m4a-plan.md` and ADR-0063..0068.

Still required before M3 service code hardens: fix the kernel virtual
layout/KPTI posture. arm64 M4a device mappings are explicit Device-nGnRnE; the
x86_64 device MMIO user mappings are PCD|PWT, while the supervisor direct-map
aliases remain a future hardening item. The first
M3 vertical slice and M4a use
arm64 QEMU virt as the reference target (ADR-0014); x86_64 is second, arm32
third, x86_32 last. All four targets remain bootable and tested, and feature
skips stay explicit. Cross-CPU IPI/TLB delivery and per-CPU scheduling are
in place behind the closed M3.5 SMP gate; no service work outruns the security
boundary
(ADR-0005).

## Evidence log

- 2026-12-16: x86_32/x86_64/arm32/arm64 built offline; headless QEMU smoke tests
  and panic-smoke tests passed locally; `make ci` passed.
- 2026-12-16: ADR-0008/0009 accepted; plan reordered for the first text shell,
  M3.5 SMP gate, and M4a visual stack.
- 2026-12-16: M2.1 foundations: frame allocator and spinlock implemented,
  host-tested, integrated on all four targets; clean-tree `make ci` passed in
  57 s.
- 2026-12-16: M2.2 complete on all four targets: kernel W^X/MMU self-checks,
  `mmu=wx` smoke markers, contiguous aligned allocation host tests, and ADR-0010
  accepted; clean-tree `make ci` passed in 58 s.
- 2026-12-16: M2.3 x86_64 slice: ADR-0011 accepted; per-process user root,
  guard-page absence self-check, ring-3 entry, `write`/`exit` via `int 0x80`,
  validated user copy, read-only write-protection #PF handling, and
  `make user-smoke`/`make user-fault-smoke` added to CI; clean-tree `make ci`
  passed in 54 s.
- 2026-12-16: M2.3 x86_32 slice: private PAE user root, 3 GiB kernel direct
  map with 3-4 GiB frames reserved, GDT/TSS/IDT, ring-3 entry, syscalls, and
  read-only fault handling. Both x86 targets pass user and fault smoke; clean-tree
  `make ci` passed in 57 s.
- 2026-12-16: M2.3 arm64 slice: private L0/TTBR0 user root, VBAR_EL1 vector
  table, lower-EL sync handling, EL0 entry, `svc #0`, FP/SIMD preservation, and
  read-only data-abort handling.
- 2026-12-16: M2.3 arm32 slice: private 16 KiB L1 user root, 32-byte VBAR vector
  table, USR-mode entry via SPSR/LR, SVC handling, Abort-to-SVC data-abort
  handling, and read-only fault detection. All four targets now pass user and
  fault smoke; clean-tree `make ci` passed in 63 s.
- 2026-12-16: M2.4 scheduler slice on x86_32/x86_64: portable 16-thread
  priority+round-robin scheduler with 17 host tests, trap-frame preemption,
  IRQ-safe locks and console, 100 Hz PIT/PIC timer, idle/exit paths, and
  `make sched-smoke` markers. Clean-tree `make ci` passed in 73 s with 28 host
  tests.
- 2026-12-16: BootInfo fail-closed hardening: memory-map/module truncation is
  flagged and boot aborts with a marker; ABI host tests cover the flags.
  ADR-0013 records M3 thread-handle/capability constraints. ADR-0014
  sets arm64 QEMU virt as the M3/M4a reference target and fixes the validation
  order arm64 -> x86_64 -> arm32 -> x86_32; all four targets keep boot smoke.
- 2026-12-16: M2.4 arm64/arm32 scheduler slices: ARM64 trap frame with
  ELR/SPSR/SP_EL0 and FP/SIMD preservation, GICv2 Group-0 PPI 30, generic
  physical timer; ARM32 SVC context on thread stacks, transient IRQ stack,
  IRQ/SVC mode switching, GICv2 Group-0 PPI 30, ARMv7 generic timer. Clean-tree
  `make ci` passed in 75 s; all four targets pass `sched-smoke`, `user-smoke`,
  and `user-fault-smoke`.
- 2026-12-16: M2.5 arm64 slice: scheduled EL0 user task, full sync trap frame, `exit`/data-abort termination, immediate handoff to idle, and task-smoke/task-fault-smoke markers. Clean-tree `make ci` passed in 79 s with 30 host tests.
- 2026-12-16: M2.5 x86_64 slice: scheduled ring-3 user task, per-thread TSS RSP0 activation, `int 0x80` exit/fault termination, and idle continuation. Task smokes now cover x86_64 and arm64; clean-tree `make ci` passed in 81 s with 30 host tests.
- 2026-12-16: M2.5 arm32 slice: SVC trampoline to USR with masked user interrupts, task exit/data-abort termination, immediate handoff to idle, and task-smoke/task-fault-smoke markers. x86_32 slice: 14-word ring-3 frame, per-thread TSS ESP0, exit/fault termination. Clean-tree `make ci` passed in 84 s with 30 host tests; `task-smoke` and `task-fault-smoke` now cover all four targets.
- 2026-12-16: M2.5 guard-page and invalid-pointer tests on all four targets: real top-stack guard-page read faults with an explicit guard marker and task termination; `write` with a guard-page pointer returns `SYSCALL_ERROR` and the user task exits with code 7. Clean-tree `make ci` passed in 90 s with 30 host tests.
- 2026-12-16: M2.5 multi-task address-space isolation: per-thread TTBR0/CR3 switching in the scheduler activation hook, kernel root for idle/kernel threads, same-root switch elision, and a two-process test where one guard-faults and the other exits 42. Covers all four targets; clean-tree `make ci` passed in 95 s with 30 host tests.
- 2026-12-16: M2.5 user-mode timer preemption: arm32 IRQ entry saves/restores the USR SP/LR bank, user CPSR enables IRQ, and a long-loop user task is preempted by a same-priority kernel worker before exit on all four targets. Clean-tree `make ci` passed in 89 s with 30 host tests.
- 2026-12-16: M2.5 local TLB-shootdown interface and test: unmap the user stack page during a timer tick, invalidate the local TLB, and require a fault in that page (`tlb fault observed`). Also fixed the arm32 IRQ frame to store `LR_irq - 4`. Clean-tree `make ci` passed in 94 s with 30 host tests.
- 2026-12-16: M2 completion evidence: clean-tree `make ci` passed in 99 s with 35 host tests. Eight-task stress smoke (four guard faults, four exits) passes on all four targets; atomic RefCount and per-CPU pending-IPI foundations are host-tested. M2 is complete on the boot CPU; active SMP/cross-CPU IPI/TLB delivery is deferred to M3.5.
- 2026-12-17: M3.0 native ABI and capability-table model: ADR-0013 accepted; 32-bit handles, rights/badges, and error taxonomy added to `capax-abi`; host-tested per-process capability table added. Clean-tree `make ci` passed in 131 s with 45 host tests (17 ABI + 28 kernel-core).
- 2026-12-17: M3.1a global object table: ObjectId/ObjectKind/ObjectTable with generation-protected slots, RefCount ownership, last-reference reclaim, and capability reference pairing. Clean-tree `make ci` passed in 122 s with 50 host tests.
- 2026-12-17: M3.1b1 explicit blocking and wait queues: immediate block/switch with saved context, fixed FIFO WaitQueue with remove/wake-one/wake-all, and host tests. Clean-tree `make ci` passed in 137 s with 54 host tests.
- 2026-12-17: M3.1b2a thread table / run-queue split: ThreadTable metadata, RunQueue per-CPU state, SchedulerN facade, 64-thread kernel configuration. Clean-tree `make ci` passed in 120 s with 62 host tests.
- 2026-12-17: M3.1b2b thread identity and kernel-stack reclaim: generation-protected ThreadId, dead-slot reclaim, generation-wrap retirement, IRQ-safe frame allocator, timer reaper for non-current thread stacks. Clean-tree `make ci` passed in 120 s with 65 host tests. User address-space teardown remains M3.3.
- 2026-12-17: M3.2a native IPC ABI and object models: 64-byte Message, CapabilitySpace, endpoint/notification/shared-memory models, scheduler-generic wait queues. Clean-tree `make ci` passed in 122 s with 74 host tests.
- 2026-12-17: M3.2b kernel process/capability wiring: process table, per-process capability spaces, global object/endpoint pools, thread binding, corrected 31-bit handles, native endpoint-create/cap-dup/revoke syscalls, and all-target task-smoke self-test. Clean-tree `make ci` passed with 79 host tests.
- 2026-12-17: M3.2c1 kernel endpoint/notification operations: nonblocking endpoint send/recv with rights/badge, notification signal/take, pool cleanup on final revoke, and an extended all-target self-test requiring both capability and IPC markers. `make ci` passed in 67 s with 80 host tests.
- 2026-12-17: M3.2c2 user-pointer IPC ABI and arm64 user smoke: message byte ABI, user read/write validation and copy-to-user, endpoint/notification syscalls, and arm64 EL0 IPC payload through real traps. `make ci` passed in 62 s with 81 host tests.
- 2026-12-17: M3.3a static ELF init and arm64 initrd: user no_std ELF build, ELF64 parser/loader, QEMU custom-DTB initrd handoff, and init ELF execution. `make ci` passed in 80 s with 83 host tests.
- 2026-12-17: M3.3b1 user address-space teardown: private page-table/leaf-frame destructors on all four targets, reaper integration, and VM self-test with frame-count restoration. `make ci` passed in 57 s with 83 host tests.
- 2026-12-17: M3.3b2a initrd archive/process objects/spawn/wait: named initrd images, process exit state/code, Process capability, spawn by name, nonblocking wait, and process self-test; arm64 init spawns child (exit 7) and exits 42. `make ci` passed in 91 s with 87 host tests.
- 2026-12-17: M3.3b3/M3.4a native runtime/console service/shell: shared no_std runtime, serial console read, spawn bootstrap capabilities, separate console service, and scripted shell over QEMU serial. `make ci` passed in 95 s with 87 host tests.
- 2026-12-17: M3.3b2b arm64 exec: load a named initrd ELF, reset the user frame, switch address-space root while preserving process/capabilities/thread, and free the old tree; `exec-smoke` runs `exec child` from the shell. `make ci` passed in 96 s with 87 host tests.
- 2026-12-17: M3.2c3a shared-memory objects/mappings: create/map, frame ownership/lifetime, teardown/exec handling, bootstrap-slot generation reset, and cross-process magic verification. `make ci` passed in 50 s with 89 host tests.
- 2026-12-17: M3.2c3b blocking endpoint/notification/process waits: wait-queue registration, blocked-syscall trap handoff, runtime retry wrappers, notifier test, and blocking shell/init waits. `make ci` passed in 84 s with 89 host tests.
- 2026-12-17: M3.5a CPU topology and SMP smoke: BootInfo CPU list/start method, FDT `/cpus` and ACPI MADT parsing, custom-DTB CPU nodes, `--smp` runner support, and 2/4-vCPU boot checks on all four targets. `make ci` passed in 102 s with 90 host tests.
- 2026-12-17: M3.5b per-CPU online state and arm64 PSCI AP bring-up: online bitmask/boot index, secondary stacks and trampoline, HVC CPU_ON, shared-root MMU enable, online markers, and AP-init integration. `make ci` passed in 77 s with 90 host tests.
- 2026-12-17: M3.5c1 per-CPU timer/GIC and AP IRQ foundation: shared timer module, banked PPI setup, AP vectors/IRQ frame, per-CPU tick state, and AP timer markers. `make ci` passed in 63 s with 90 host tests.
- 2026-12-17: M3.5c2 per-CPU scheduler/current-thread state: global thread table + per-CPU run queues, owner-CPU pinning, AP idle threads, pinned AP workers, and `smp-sched-smoke`. Host tests increased to 94; `make ci` passed in 81 s.
- 2026-12-17: M3.5c3 reschedule IPI: GIC SGI transport, pending-IPI routing, remote create/wake kicks, boot/AP IRQ classification, and exact IPI-count markers. `make ci` passed in 63 s with 94 host tests.
- 2026-12-17: M3.5d1 x86_64 AP bring-up: low-memory long-mode trampoline, per-AP stacks, LAPIC INIT/SIPI, online markers, and PIC/PIT compatibility. `make ci` passed in 64 s with 94 host tests.
- 2026-12-17: M3.5d2 x86_64 LAPIC timer/IPI/per-CPU scheduler: shared GDT/IDT, AP timers, ICR reschedule IPIs, and cross-architecture `smp-sched-smoke`. `make ci` passed in 63 s with 94 host tests.
- 2026-12-17: M3.5e1 arm32/x86_32 AP bring-up: PSCI CPU_ON, x86_32 INIT/SIPI trampoline, per-AP stacks, LAPIC fixmap, and all-target AP online smoke. `make ci` passed in 65 s with 94 host tests.
- 2026-12-17: M3.5e2 32-bit per-CPU timer/scheduler/IPI: x86_32 LAPIC timer and ICR IPIs, arm32 GIC timer and SGI IPIs, scheduler entry, and all-target `smp-sched-smoke`. `make ci` passed in 60 s with 94 host tests.
- 2026-12-18: M3.5f1 cross-core TLB shootdown: rendezvous request, per-CPU IPI acks and match mask, all-target self-test, and real SMP user-page TLB tests on arm64/x86_64/x86_32. `make ci` passed in 73 s with 94 host tests.
- 2026-12-18: M3.5f2a arm32 per-CPU IRQ stacks: shared global IRQ stack replaced, four-vCPU user-task/TLB smokes stable, arm32 back in `smp-tlb-smoke`. `make ci` passed in 61 s with 94 host tests.
- 2026-12-18: M3.5f2b arm64 cross-core notification wakeup: blocked CPU0 user thread woken by CPU1 worker via notification and reschedule IPI; lock inventory and concurrent refcount test. `make ci` passed in 95 s with 95 host tests.
- 2026-12-18: M3.5f2c per-AP x86 TSS and multi-CPU user mode: four TSS descriptors per x86 target, AP `ltr`, per-CPU RSP0/ESP0, arm64 AP user vectors, and all-target `smp-user-smoke` 2/4 vCPUs. `make ci` passed in 73 s with 95 host tests.
- 2026-12-18: M3.5f2d parallel loader/exec/exit stress: arm64 initrd `execstress` ELF, two processes per online CPU, `exec("child")`, 4/8 processes at 2/4 vCPUs. `make ci` passed in 81 s with 95 host tests.
- 2026-12-18: M3.5f2e cross-target blocking IPC: block flag honored on all targets, arm32 full 80-byte SVC trap frame, shared notification-wake worker, and all-target `smp-ipc-smoke` 2/4. `make ci` passed in 39 s with 95 host tests.
- 2026-12-18: M3.5f2f repeated cross-core IRQ/TLB stress: 64 CPU0 TLB shootdowns, AP workers under timer/reschedule-IPI load, all-target 2/4 smoke. `make ci` passed in 89 s with 95 host tests.
- 2026-12-18: M3.5 gate review complete: all objective items evidenced on all four targets; final `make ci` passed in 27 s with 0 warnings and 95 host tests. **Gate GREEN; M4a may begin; M4a not started.** This closure was later reopened by ADR-0042.
- 2026-12-18: M3.5 reopened by ADR-0042 for full lock split and multi-initiator TLB hardening.
- 2026-12-18: M3.5h scheduler lock split: `THREADS` plus per-CPU `RUNQUEUES`, lock order `KERNEL -> THREADS -> RUNQUEUES[cpu]`. `make ci` passed in 116 s with 96 host tests.
- 2026-12-18: M3.5i preparation: release-report primitives for object/capability teardown and documented process/capability/object lock design. `make ci` passed in 125 s with 99 host tests.
- 2026-12-18: M3.5i process/capability/object lock split: `KERNEL` removed; `PROCESSES`, per-process `CAPS`, and `OBJECTS` locks added with documented ordering, per-process wait queues, and final-reference object cleanup. `make ci` passed in 80 s with 99 host tests and 0 warnings.
- 2026-12-18: M3.5j concurrent TLB initiators: fixed GICv2 IAR source CPUID handling on arm64/arm32, added `smp-tlb-multi-smoke` for every online CPU at 2/4 vCPUs on all four targets, and kept the TLB request IRQ-safe. `make ci` passed in 120 s with 99 host tests and 0 warnings.
- 2026-12-18: Reopened M3.5 gate review complete (ADR-0046): scheduler, process/capability/object, and TLB criteria evidenced on all four targets; M3.5 is GREEN. M4a is unblocked; no M4a code started.
- 2026-12-18: M4a.1 boot handoff and virtio-mmio discovery: real QEMU arm64 DTB, initrd bootarg handoff, `BootInfo` device table (32 transports), and arm32/arm64 device smoke assertions. `make ci` passed in 133 s with 100 host tests and 0 warnings.
- 2026-12-18: M4a.2 endpoint capability transport: one capability per queued message, send/recv-capability syscalls, normal-receive refusal, transfer whitelist, queued-cap teardown, kernel/user self-tests, and 128 KiB boot stacks after the x86_64 stack overflow finding. `make ci` passed in 143 s with 103 host tests and 0 warnings.
- 2026-12-18: M4a.3a device directory/device capabilities/MMIO: DeviceDirectory bootstrap cap, exclusive Device claims, arm64 device window with Device-nGnRnE mappings, user-copy guard, init device-manager probe finding VirtIO GPU/input, and `m4a-probe-smoke`. `make ci` passed in 149 s with 104 host tests and 0 warnings.
- 2026-12-18: M4a.3b1 DMA/surface buffers: DmaBuffer objects, 128 MiB DMA and 256 MiB surface windows, 64/512-page limits, physical address with MANAGE, mapping counts, init 300-page surface test, and kernel/user self-tests. `make ci` passed in 58 s with 105 host tests and 0 warnings.
- 2026-12-18: M4a.3b2 per-device IRQ delivery: Device-tied GIC SPI routes, blocking wait/ack syscalls, SPI mask/unmask/target, IRQ-context routing without object locks, kernel pending/GIC self-test, and init user wait/ack path. `make ci` passed in 149 s with 105 host tests and 0 warnings; live device IRQ delivery followed with the first VirtIO request in M4a.4.
- 2026-12-18: M4a.4 VirtIO MMIO/display: reusable modern virtio-mmio transport, init GPU cap handoff to a separate display service, 640x480 B8G8R8A8 virtio-gpu 2D resource/scanout/transfer/flush, live Device IRQ validation, QMP screendump with 4-pixel verification, and `m4a-display-smoke`. `make ci` passed in 31 s (incremental) with 105 host tests, 0 warnings, and 125 smoke OK results.
- 2026-12-18: M4a.5 virtio-input/input service: 8-buffer `MultiQueue`, keyboard Device cap handoff to a separate input service, live keyboard IRQ, raw EV_KEY markers and `MSG_INPUT_EVENT` endpoint, QMP runner script actions and `send-key`, and `m4a-input-smoke`. `make ci` passed in 31 s (incremental) with 105 host tests, 0 warnings, and 126 smoke OK results.
- 2026-12-18: M4a.6 terminal service/visual shell: surface cap + private damage endpoint handoff, 8x16 public-domain-derived font, terminal service, send-only shell output cap, QMP key sequences and deterministic transcript, and `m4a-terminal-smoke` with QMP screendump. Fixed the partial-transfer guest offset bug. `make ci` passed in 33 s (incremental) with 105 host tests, 0 warnings, and 127 smoke OK results.
- 2026-12-18: M4a.7 x86_64 user boot/virtio-pci: dedicated x86_64 user target/linker/initrd, `int 0x80` runtime ABI, ELF loader/init-smoke, PCI scan and DeviceDescription, 8-page device window/uncached BAR mapping, polling virtio-pci transport, x86_64 init/shell/M4a QMP targets. `make ci` passed in 56 s (incremental) with 105 host tests, 0 warnings, and 133 smoke OK results. M4a accepted by ADR-0057.
- 2026-12-18: M4a post-acceptance remediation: PCI INTx/PIC shared-line interrupts on x86_64, separate one-shot device-manager service, eight-screen terminal scrollback and PageUp/PageDown markers, QMP Shift chords and shifted terminal input, x86_64 native exec and exec-smoke. `make ci` passed in 178 s (full rebuild) with 105 host tests, 0 warnings, and 136 smoke OK results. See ADR-0058..0061.
- 2026-12-18: Allwinner H3 / Orange Pi PC QEMU serial boot: arm32 `board-h3`, H3 UART0/GIC/RAM platform constants, 16550 UART, synthetic BootInfo, shared UART/GIC MMU section, QEMU `orangepi-pc` runner and `h3-smoke`. `make ci` passed in 169.5 s with 105 host tests, 0 warnings, and 137 smoke OK results. See ADR-0062. No storage/display/input/network/audio/physical-board support yet.
- 2026-12-18: Target corrected to Orange Pi Zero 3 / Allwinner H618, 64-bit (ADR-0063); QEMU arm64 virt is the pre-hardware path because QEMU has no H618 model. H3 QEMU remains an arm32 board-like test.
- 2026-12-18: M4b.1 virtio-blk block-service probe: init discovers block id 2 and spawns the block service; the service initializes virtio, sets up its queue and reads 2048-sector capacity from a 1 MiB QEMU disk. `make ci` passed in 51.2 s (incremental) with 105 host tests, 0 warnings, and 138 smoke OK results. See ADR-0064.
- 2026-12-18: M4b.2 persistent CAPAXFS and graphical shell: block sector I/O via request/reply endpoints and a shared page; separate filesystem service; four bootstrap caps; shell `ls`/`cat`/`save`/`rm`; visual QMP save/screenshot/reboot persistence and host image check. `make ci` passed in 231.1 s (full rebuild) with 105 host tests, 0 warnings, and 140 smoke OK results. See ADR-0065/0066.
- 2026-12-18: M4c.1 virtio-net ARP/ICMP: net service, `--net` runner, MAC/RX/TX, ARP and ICMP over QEMU user-mode networking. `make ci` passed in 58.8 s (incremental) with 105 host tests, 0 warnings, and 141 smoke OK results. See ADR-0067.
- 2026-12-18: M4d.1 virtio-snd playback: audio service, `--audio` runner, stream 0 S16/48 kHz stereo, sixteen 440 Hz periods, control/TX queue completion. `make ci` passed in 57.1 s (incremental) with 105 host tests, 0 warnings, and 142 smoke OK results. See ADR-0068.
- 2026-12-18: M4e.1 desktop shell on QEMU arm64: terminal `desktop` feature, 64x20 terminal window with panel/icons/taskbar, separate desktop init/initrd, QMP screenshot checks and interactive demo. `make ci` passed in 57.2 s with 105 host tests, 0 warnings, and 143 smoke OK results. See ADR-0069.
- 2026-12-18: H618 early-boot scaffold: board-h618 platform, UART/GIC/SMC PSCI/EL2 drop, DTB fallback, raw image, 1/2/4 GiB DTBs, U-Boot boot script and `h618-check`. `make ci` passed in 175.1 s (full) with 105 host tests, 0 warnings, 143 smokes and H618 artifact check. No physical H618 boot. See ADR-0070.
- 2026-12-18: H618 firmware build: optional script builds mainline U-Boot 2027.01-rc4/SPL and ATF v2.16.0 with host clang/lld, producing a 931,409-byte U-Boot+SPL+BL31 image and boot.scr. Verified build, not flashed. `make ci` passed in 54.5 s incremental with 0 warnings, 143 smokes and h618-check. See ADR-0071.
- 2026-12-18: H618 SD image: 64 MiB raw image with MBR, U-Boot at 8 KiB and FAT16 partition containing CAPAX.BIN, three DTBs and BOOT.SCR. Build/mount-checked on macOS; not written to a real SD or booted. See ADR-0072. `make ci` passed in 54.5 s with 0 warnings, 143 smokes and h618-check.
- 2026-12-19: standard FAT32 filesystem backend: vendored no_std fatfs/core_io patched for Rust 1.62, standard 64 MiB FAT32 images and host verifier, 16-sector write-through disk cache, parent-directory lookup, 8-page 64-bit user stacks, CAPAXFS removed; H618 serial initrd raised to 512 KiB with CRC-refreshed boot script; full CI 115.65 s, 150 smokes, 0 warnings, 105 host tests. ext4/LFN/UI still next. See ADR-0094/0095.
- 2026-12-18: Capax rename + standard FS/POSIX-UI direction: global funos→capax rename, target/ABI/tool/image/H618/test/docs updates, CAPXIRD1/CAPAXFS magics, U-Boot CRC refresh. Full CI 111.43 s, 150 smokes, 0 warnings. FAT32 then ext4, POSIX process server/signals and POSIX UI are next (ADR-0093).
- 2026-12-18: graphical POSIX access: native `posix` command, desktop POSIX icon, GUI keyboard/mouse smokes; full rebuild CI 113.43 s, incremental 112.52 s, 150 smokes, 0 warnings. See ADR-0092.
- 2026-12-18: CoW fork and special mappings: 512-entry CoW table, read-only shared writable pages, write-fault copy/make-writable, TLB shootdown, ref-counted teardown, shared/device/DMA/surface inheritance; memory-ok and shared-ok tests. Full rebuild CI 144.63 s, incremental 101.81 s, 149 smokes, 0 warnings. See ADR-0091.
- 2026-12-18: per-client POSIX reply endpoints: private reply capability per C process (registered by cap transfer), service stores/replaces/revokes it per PID; forktest runs 64 concurrent parent/child POSIX calls; H618 serial initrd split to a 226,368-byte base (padded 262,144); full rebuild CI 113.34 s, incremental 107.33 s, 149 smokes, 0 warnings. See ADRs 0089/0090.
- 2026-12-18: per-PID POSIX state: kernel ppid/getppid, POSIX protocol pid/ppid, 16 client fd/cwd tables with lazy parent cloning and FS fd refs, EXIT cleanup, cwd-isolation forktest; QMP key pacing 80 ms. Full rebuild CI 112.32 s, incremental 102.45 s, 149 smokes, 0 warnings. See ADR-0088.
- 2026-12-18: C execv with argv: SYSCALL_EXEC third arg argv endpoint handle delivered in x0; C runtime fallback, libc execv, shell exectest; full rebuild CI 93.51 s, incremental 68.02 s, 149 smokes, 0 warnings. See ADR-0087.
- 2026-12-18: native PIDs/full capability inheritance: native pid syscalls, full cap-table clone on fork, C fork/getpid/waitpid with 1:1 PID mapping; full rebuild CI 205.14 s, incremental 67.23 s, 149 smokes, 0 warnings. See ADR-0086.
- 2026-12-18: multicall utilities: `u` image (echo/pwd/ls/cat/mkdir/rmdir/rm/echoargs/true/false), C shell external command dispatch with argv; initrd 248,592 bytes. `make ci` passed in 69.43 s, 149 smokes, 0 warnings. See ADR-0085.
- 2026-12-18: arm64 native fork: address-space clone, trap-frame clone, bootstrap-cap inheritance, C capax_fork and shell forktest; full CI 210.27 s, incremental 73.01 s, 149 smokes, 0 warnings. See ADR-0084.
- 2026-12-18: spawn_caps/argv: fifth bootstrap cap and argv endpoint, C runtime main(argc,argv), shell run <image> [args...], echoargs, compact/stripped C ELFs. Full rebuild CI 209.48 s, 149 smokes, 0 warnings. See ADR-0083.
- 2026-12-18: minimal C shell: builtins, POSIX list for opendir/readdir, C spawn/wait/release wrappers; `posix-shell-smoke` passes. `make ci` passed in 72.80 s, 149 smokes, 0 warnings. Working conformance matrix added. See ADR-0082.
- 2026-12-18: cwd/chdir and directory operations: FS stat-by-path, POSIX service per-active-process cwd and chdir/getcwd/mkdir/unlink/rmdir, C wrappers and `dirtest` serial QEMU test. `make ci` passed in 72.80 s, 149 smokes, 0 warnings. See ADR-0081.
- 2026-12-18: POSIX personality service: shell-started `posix` service owns app fd table, mediates C open/read/write/close and restored console read(0) via POSIX endpoints; C apps no longer receive raw FS capabilities. `posix-file-smoke` and `posix-stdin-smoke` pass. `make ci` passed in 72.80 s, 149 smokes, 0 warnings. See ADR-0080.
- 2026-12-18: C file I/O: shell loader passes FS request/reply/shared to C children; libc implements local fd mapping and open/read/write/close over CAPAXFS; cfiletest run and persistence verified. `make ci` passed in 72.80 s, 149 smokes, 0 warnings. See ADR-0079.
- 2026-12-18: first C toolchain: `capax-cc`, crt0, minimal libc (`write` via console endpoint and `_exit`), C hello included in initrds and run with `run hello`; `posix-hello-smoke` passes. `make ci` passed in 72.80 s, 149 smokes, 0 warnings. See ADR-0078.
- 2026-12-18: POSIX-style fd layer: 32-entry service-local table, open/read/write/close with create/truncate, shell cat/save via fds. `make ci` passed in 72.80 s, 149 smokes, 0 warnings. See ADR-0077.
- 2026-12-18: CAPAXFS v2 hierarchical filesystem: 64-inode persistent FS with directories, cwd, paths; shell `mkdir/cd/pwd`; extended FS smoke with reboot persistence. `make ci` passed in 72.80 s with 0 warnings, 105 host tests and 149 smokes. See ADR-0076.
- 2026-12-18: M4e.2 desktop pointer/launchers: opt-in virtio mouse, second input service, save-under pointer, clickable icons/window hide, `desktop-mouse-smoke`, 149 smokes. See ADR-0074.
- 2026-12-18: H618 serial-initrd variant: init-smoke kernel, 256 KiB initrd, serial DTBs with capax.initrd bootargs and a second 64 MiB SD image. Built/mount-checked on macOS; not booted. See ADR-0073. `make ci` passed in 72.80 s with 0 warnings, 143 smokes, h618-check and h618-serial-check.
- 2026-12-20: Rust 1.80.0 toolchain migration (ADR-0097): target/LLVM data-layout, large-section linker scripts, core_io compatibility, clippy/cfg warning cleanup; CI 330.00 s, 150 smokes, 0 warnings, 105 host tests; H618 base 299,840 bytes. Next: integrate ext4_rs.
- 2026-12-20: standard ext4 backend (ADR-0098): ext4_rs 1.3.3 + bitflags 2.13.2, FS protocol branch, 4 KiB block adapter with 64-sector cache, 128 KiB user stacks, 256 KiB FS heap, mke2fs images, native/POSIX ext4 smokes and reboot persistence; H618 base 341,864 bytes at that milestone; clean CI 385.78 s, 154 smokes, 0 warnings, 105 host tests.
- 2026-12-20: smoltcp network stack and POSIX TCP sockets (ADR-0099): DHCP, net request/reply + shared-page attach, SYSCALL_CLOCK, C socket/connect/send/recv; posix-net-smoke reaches a host server through QEMU user-mode networking; CI 195.47 s, 155 smokes, 0 warnings, 105 host tests; H618 base 386,944 bytes.
- 2026-12-20: POSIX monotonic timers and kernel sleep-until (ADR-0100): `SYSCALL_SLEEP_UNTIL`, 32-entry sleep queue, 100 Hz wake, C `clock_gettime`/`nanosleep`/`sleep`/`usleep`, `posix-timer-smoke`; CI 319.02 s, 156 smokes, 0 warnings, 105 host tests; full QEMU initrd 471,144 bytes; H618 base 386,944 bytes.
- 2026-12-21: I1 ownership foundation and native-only image (ADR-0101/0102): ownership/security model, generic-mechanism envelope, native initrd 296,376 bytes/15 entries vs POSIX 471,144/24, `native-smoke`, build split from POSIX initrd; CI 189.54 s, 157 smokes, 0 warnings, 105 host tests; performance baseline remains next.
- 2026-12-21: I1b high-resolution counter + performance harness (ADR-0103): SYSCALL_COUNTER/FREQ, qemu --accel, perftest/perfquick, perf-harness-smoke in CI; HVF boot blocked; CI 337.64 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 513,016 bytes, H618 base 386,944 bytes. Performance baseline pending HVF/KVM/H618.
- 2026-12-21: I2 process server foundation (ADR-0104): transferable process handles, POSIX PID/process table, fork/getpid/getppid/waitpid via server; C shell/file/perf tests; CI 328.99 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 517,120 bytes, H618 base 391,048 bytes.
- 2026-12-21: I3 generic upcall mechanism (ADR-0105): pending bits, armed user vector, saved frame, UPCALL_RETURN, arm64 scheduler delivery, C shell upcalltest; CI 327.28 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 517,120 bytes, H618 base 391,048 bytes.
- 2026-12-21: I4 POSIX signal foundation (ADR-0106): self process handle, server dispositions/masks/default, C signal/sigaction/sigprocmask/kill/raise, upcall dispatcher; signaltest + killtest; CI 307.07 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 553,984 bytes, H618 base 403,336 bytes, native 296,376 bytes.
- 2026-12-21: I5 per-process stdio stage 1 (ADR-0107): server 0/1/2 mapping, dup2, fork/exec inheritance, shell stdout file redirection; redirtest + echo/cat redirection; CI 203.36 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 558,224 bytes, H618 base 403,480 bytes, native 296,376 bytes.
- 2026-12-21: I6 pipes/pipelines (ADR-0108): process-server pipes, blocking read/write, EOF, fork-preclone fd inheritance, C pipe, shell two-stage pipeline, cat stdin; CI 207.98 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 566,416 bytes, H618 base 411,672 bytes, native 296,376 bytes.
- 2026-12-21: I7 UDP sockets (ADR-0109): smoltcp bind/sendto, POSIX bind/sendto/recvfrom, C API and TCP+UDP nettest; CI 206.21 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 574,608 bytes, H618 base 419,864 bytes, native 300,472 bytes.
- 2026-12-21: I8 user threads/TLS (ADR-0110): kernel thread create/exit/TLS pointer + address-space ownership, C pthread create/join/self/exit, threadtest; CI 318.70 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 586,896 bytes, H618 base 419,864 bytes, native 300,472 bytes.
- 2026-12-21: I9 SIGPIPE + exec signal reset (ADR-0111): pipe write SIGPIPE, exec reset caught dispositions, sigpipetest/execsigtest; CI 205.36 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 586,920 bytes, H618 base 419,888 bytes, native 300,472 bytes.
- 2026-12-21: I10 N-stage pipelines + stdin redirection (ADR-0112): up to four stages, < redirection, endpoint 32/object 128 capacity; CI 281.62 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 591,016 bytes, H618 base 423,984 bytes, native 300,472 bytes.
- 2026-12-21: I11 POSIX /dev pseudo-devices (ADR-0113): /dev/null, /dev/zero, special fds and devtest; CI 216.56 s, 158 smokes, 0 warnings, 105 host tests; full QEMU initrd 591,016 bytes, H618 base 423,984 bytes, native 300,472 bytes.
- 2026-12-29: I12 TCP server (ADR-0114): bind/listen/accept, nonblocking accept with C retry, replacement listener, hostfwd host-client test; CI 218.35 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 611,496 bytes, H618 base 432,176 bytes, native 300,472 bytes.
- 2026-12-29: I13 TCP accept peer address + sequential listener replacement (ADR-0115); CI 159 smokes, 0 warnings, 105 host tests (3921.54 s under host load); full QEMU initrd 611,496 bytes, H618 base 432,176 bytes, native 300,472 bytes.
- 2026-12-30: I14 socket poll readiness (ADR-0116): MSG_NET_POLL/MSG_POSIX_POLL, C poll with timeouts, server poll test; CI 217.53 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 615,592 bytes, H618 base 432,176 bytes, native 300,472 bytes.
- 2026-12-30: I15 socket select + names (ADR-0117): select over poll, getpeername/getsockname, multi-wait server test; CI 254.87 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 619,688 bytes, H618 base 436,272 bytes, native 300,472 bytes.
- 2026-12-30: I16 pthread mutex/cond (ADR-0118): user-space atomic mutex + sequence condition, threadtest extended; CI 214.25 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 623,784 bytes, H618 base 440,368 bytes, native 300,472 bytes.
- 2026-12-30: I17 poll/select for pipes/files/devices (ADR-0119); polltest; CI 216.91 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 623,784 bytes, H618 base 440,368 bytes, native 300,472 bytes.
- 2026-12-30: I18 generic child-exit event + async SIGCHLD (ADR-0120); sigchldtest; CI 283.13 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 623,784 bytes, H618 base 440,368 bytes, native 300,472 bytes.
- 2026-12-30: I19 TCP shutdown/half-close (ADR-0121); nettest host waits EOF; CI 217.92 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 631,976 bytes, H618 base 440,368 bytes, native 300,472 bytes.
- 2026-12-30: I20 C stat/lstat/fstat + FS stat-by-fd (ADR-0122); polltest checks file size/type; CI 261.07 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 644,264 bytes, H618 base 440,368 bytes, native 300,472 bytes.
- 2026-12-30: I21 general dup/dup2 (ADR-0123); duptest; CI 219.76 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 656,552 bytes, H618 base 448,560 bytes, native 300,472 bytes.
- 2026-12-30: I22 lseek on files (ADR-0124); seektest; CI 231.22 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 664,744 bytes, H618 base 456,752 bytes, native 304,568 bytes.
- 2026-12-30: I23 static heap malloc/free/calloc/realloc (ADR-0125); malloctest; CI 219.98 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 668,840 bytes, H618 base 456,752 bytes, native 304,568 bytes.
- 2026-12-30: I24 minimal C stdio/printf (ADR-0126); stdiotest; CI 218.11 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 710,360 bytes, H618 base 469,208 bytes, native 304,568 bytes.
- 2026-12-30: I25 per-thread errno (ADR-0127); errortest/threadtest; CI 223.17 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 747,224 bytes, H618 base 481,496 bytes, native 304,568 bytes.
- 2026-12-30: I26 static __thread TLS (ADR-0128); PT_TLS/tdata/tbss, TP+0x10, main/worker init, threadtest isolation; CI 223.94 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 752,760 bytes, H618 base 486,024 bytes, native 304,568 bytes.
- 2026-12-30: I27 non-blocking sockets/fcntl (ADR-0129); nonblocktest in tcp-server target; CI 238.72 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 756,856 bytes, H618 base 486,024 bytes, native 304,568 bytes.
- 2026-12-30: I28 socket SIGPIPE/EPIPE + MSG_NOSIGNAL (ADR-0130); nettest checks handler/nosignal and host reply; CI 239.07 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 756,856 bytes, H618 base 486,024 bytes, native 304,568 bytes.
- 2026-12-30: I29 wc/head/grep/touch in u (ADR-0131); shell smoke utility sequence; CI 242.67 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 760,952 bytes, H618 base 490,120 bytes, native 304,568 bytes.
- 2026-12-30: I30 /dev/console via console caps at spawn + has_net setup flag (ADR-0132); consoletest output; CI 247.32 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 760,952 bytes, H618 base 490,120 bytes, native 304,568 bytes.
- 2026-12-30: I31 /dev/console input verified via consoleinputtest (ADR-0132 amendment); CI 242.89 s, 159 smokes, 0 warnings, 105 host tests; full QEMU initrd 765,048 bytes, H618 base 494,216 bytes, native 304,568 bytes.
- 2026-12-30: I32 C section GC (ADR-0133); hello 8,768, sh 49,832, u 21,056; initrd 535,136, H618 436,728, native 304,568; CI 242.80 s, 159 smokes, 0 warnings, 105 host tests.
- 2026-12-30: I33 synthetic /dev listing + dir/char stat (ADR-0134); ls /dev + devtest; CI 242.72 s, 159 smokes, 0 warnings, 105 host tests; full initrd 535,136, H618 436,728, native 304,568.
- 2026-12-30: I34 extended stdio fgetc/fgets/fseek/ftell/getline + strerror/perror (ADR-0135); stdio2test; CI 245.18 s, 159 smokes, 0 warnings, 105 host tests; full initrd 539,256, H618 440,848, native 304,568.
- 2026-12-30: I35 string/memory helpers (ADR-0136); stringtest; CI 245.97 s, 159 smokes, 0 warnings, 105 host tests; full initrd 539,256, H618 440,848, native 304,568.
- 2026-12-31: I36 real anonymous mmap (ADR-0137); kernel 0x3a, fixed 384 MiB window, fork/exec tracking, C mmap + mmaptest; CI 370.41 s, 159 smokes, 0 warnings, 107 host tests; full initrd 539,256, H618 440,848, native 304,568.
- 2026-12-31: I37 real munmap + anon bitmap first-fit reuse (ADR-0138); mmaptest reuse; CI 375.45 s, 159 smokes, 0 warnings, 107 host tests; full initrd 539,256, H618 440,848, native 304,568.
- 2026-12-31: I38 libc brk/sbrk over 64-page anon arena (ADR-0139); brktest; CI 239.04 s, 159 smokes, 0 warnings, 107 host tests; full initrd 543,352, H618 444,944, native 304,568.
- 2026-12-31: I39 malloc mmap fallback (ADR-0140); large/realloc test; CI 234.96 s, 159 smokes, 0 warnings, 107 host tests; full initrd 543,352, H618 444,944, native 304,568.
- 2026-12-31: I40 real read/write mprotect on anon pages (ADR-0141); mmaptest R->RW after fork; CI 385.78 s, 159 smokes, 0 warnings, 107 host tests; full initrd 543,352, H618 444,944, native 304,568.
- 2026-12-31: I41 POSIX C shell as arm64 terminal default via poshell + posix-shell feature with native fallback (ADR-0142); tests/scripts updated; CI 235.08 s, 159 smokes, 0 warnings, 107 host tests; full initrd 556,336, desktop 513,352, H618 444,944, native 304,568.
- 2026-12-31: I42 HVF arm64 boot fix (early Normal identity map, CNTV/PPI27, per-root ASIDs) + first full perf baseline (105 s; syscalls <100 ns, service ops tick-dominated); ADR-0143; CI 265.27 s, 159 smokes, 0 warnings, 107 host tests; full initrd 556,336, H618 444,944, native 304,568.
- 2026-12-31: I43 removed idle busy-polling in net/console services; HVF baseline 104.93 s -> 20.79 s (open/read/close/waitpid 5.6-25.5 us, fork 0.56 ms, socket 13.9 ms, write 168.8 ms); CI 209.21 s, 159 smokes, 0 warnings, 107 host tests.
- 2026-12-31: I49 shell `$?` and `source`/`.` scripts; CI 186.19 s, 159 smokes, 0 warnings, 107 host tests; image sizes unchanged.
- 2026-12-31: I48 shell quoting/escaping; CI 179.62 s, 159 smokes, 0 warnings, 107 host tests; full initrd 589,632, H618 470,048, native 312,760; HVF spot-check 0.75-0.82 s (variance).
- 2026-12-31: I47 shell `$NAME`/`${NAME}` environment expansion; CI 177.41 s, 159 smokes, 0 warnings, 107 host tests; image sizes unchanged.
- 2026-12-31: I46 environment APIs, extended startup payload, shell export/unset and printenv; CI 176.82 s, 159 smokes, 0 warnings, 107 host tests; full initrd 585,536, H618 465,952, native 312,760.
- 2026-12-31: I45 POSIX rename/mv on FAT32 and ext4 (files/dirs, cross-parent, cwd tracking), stdio.h/MAX_INLINE_PATH fixes; CI 165.42 s, 159 smokes, 0 warnings, 107 host tests; full initrd 577,328, H618 461,840, native 312,760.
- 2026-12-31: I44 IRQ wake reschedule + event-driven net helper; HVF baseline 20.79 s -> 0.61 s (socket 13.9 ms -> 8.8 us, write 168.8 ms -> 1.35 ms); CI 251.92 s, 159 smokes, 0 warnings, 107 host tests; full initrd 560,432, H618 449,040, native 308,664.
