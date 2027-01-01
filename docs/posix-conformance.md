# POSIX base conformance matrix (working status)

**Status date:** 2026-12-21. This is a **worked status matrix for the current
bring-up subset**, not a conformance claim. Ownership target: kernel native
process ids are not POSIX PIDs; the POSIX personality/process module is the
sole owner of POSIX PID/process/fd/cwd/stdio state (ADR-0101). The process
server module now owns POSIX PIDs, the process graph and delegated child
handles; C getpid/getppid/fork/waitpid use it (ADR-0104). Native ids remain
internal message routing only. A generic kernel upcall mechanism exists on
arm64 (ADR-0105); the process server owns POSIX signal dispositions, masks and
default actions, and basic kill/raise/handler/mask support is mapped on arm64
(ADR-0106). No POSIX.1-2017/2024 conformance is
declared. The target profile remains [docs/posix-profile.md](posix-profile.md).

Legend: **I** implemented for the active C process subset; **P** partial or
bring-up bridge with listed limits; **N** not implemented.

## Files, VFS and descriptors

| Area / interface | Status | Evidence and limits |
|---|---|---|
| Persistent hierarchical FS | I | Standard FAT32 and ext4 through the existing VFS protocol (ADR-0094/0096/0098): mount, directories, read/write, unlink/rmdir, persistence; LFN names, POSIX paths and CWD up to 255 bytes via chunked IPC; ext4 has no journal support. CAPAXFS retired. |
| Path operations | I | Absolute/relative paths, `.`/`..`; POSIX service cwd per client PID; cwd follows directory rename. |
| open/read/write/close | P | C wrappers over `MSG_POSIX_*`; per-PID fd tables (16 clients, 16 fds, 3..18), chunks 40/52 bytes, ref-counted shared FS descriptors; general `dup`/`dup2` for files/pipes/devices, `O_APPEND`/`O_EXCL`; no socket dup, dup3/fcntl/cloexec, mode ignored (ADRs 0080/0088/0123/0155). |
| chdir/getcwd | P | C wrappers; cwd 255 bytes per PID with chunked getcwd, lazily cloned from parent at first POSIX request; not inherited from native shell (ADRs 0081/0088/0096). |
| mkdir/unlink/rmdir | P | C wrappers; empty-directory check; mode ignored; no permissions. |
| readdir | P | C `opendir/readdir/closedir` via POSIX list; names only, d_type unknown, ≤32 names, ≤2 DIRs; no directory fd (ADR-0082). |
| stat/fstat | P | FS stat-by-fd plus path stat; C `struct stat` (compact), `stat`/`lstat`/`fstat`, file type/size; fstat synthesizes pipe/socket/char modes. Limits: no symlink semantics (`lstat` alias), timestamps/owner/block/rdev not populated, compact private stat ABI, no errno/`fstatat` (ADR-0122). |
| lseek/dup/dup2/fcntl | P | C lseek (32-bit, files), dup/dup2 (files/pipes/specials), fcntl F_GETFL/F_SETFL O_NONBLOCK socket subset. Limits: no 64-bit offsets, no socket dup, direct-console dup, dup3/cloexec or other fcntl; open-level O_APPEND/O_EXCL are described above (ADRs 0123/0124/0129/0155). |
| mmap/munmap/mprotect/brk | P | Real anonymous-private `mmap`/`munmap` via SYSCALL_ANON_MAP/ANON_UNMAP: fixed 384 MiB window, 256-page bitmap, first-fit reuse, CoW-aware unmap/free, fork/exec handling. `brk`/`sbrk` are libc-owned over a fixed 256 KiB mmap arena. `mprotect` enforces read/write (CoW-aware); limits: no PROT_EXEC/PROT_NONE, file/shared mappings, ASLR, malloc integration or dynamic brk growth (ADRs 0137/0138/0139). |
| permissions/ownership/umask | N | Mode bits stored by FS but not enforced; POSIX process credentials absent. |
| rename/link/symlink | P | `rename()`/`mv` for files and directories on FAT32 and ext4 (same-parent and cross-parent; ext4 directory moves update `..` and parent link counts); renamed cwd is prefix-rewritten for `getcwd`. File-to-file and empty-directory-to-directory destination replacement work (non-atomic remove+rename); file/directory type mismatches and non-empty directory targets are rejected. Limits: hard links, symlinks, cross-filesystem rename, or ext4 dir-into-itself remain; open FDs are path-based; FAT32 case-only renames may be a no-op; generic EEXIST on failure (ADRs 0146/0154/0159). |
| /dev front-end | P | POSIX VFS special devices: `/dev/null` (EOF read, discarded write), `/dev/zero` (zero read, discarded write) and `/dev/console` (char device backed by native console out/in capabilities passed at spawn; output and one-byte input smoke-tested). Added a first read-only device bridge: `/dev/block0` backed by the block handler through the FS service, with block stat and `SEEK_SET`/`SEEK_CUR`. Limits: only these names plus `block0`; `/dev` listing via synthetic names and dir/char/block stat; block0 is read-only and hardcoded; no generic device-manager registry, random/full/permissions, or termios/line discipline/controlling tty; blocking console read is single-threaded (ADRs 0113/0132/0158). |

## Processes, threads, signals, time, sockets

| Area / interface | Status | Evidence and limits |
|---|---|---|
| Native process create/wait | I | Kernel `spawn`/`wait`; native shell `run` (ADR-0020). |
| C `spawn`/`wait` wrappers | P | `capax_spawn`/`capax_spawn_caps`/`capax_wait`/`capax_release` (non-POSIX names); argv via fifth cap; C `fork` delegates the child handle and returns the process-server POSIX PID (ADR-0104); full caps inherited; child POSIX state clones parent lazily. |
| fork | P | C `fork()` delegates the child process handle to the process server and returns its POSIX PID; arm64 CoW for writable private pages, read-only code copied, TLB shootdown, 512-entry COW table; shared/device/DMA/surface mappings inherited; fd/cwd cloned lazily; arm64-only; syscall user-write validation/copy breaks COW pages before storing, and a notification barrier orders child POSIX fd registration after the parent fork-child handshake (ADRs 0084/0086/0088/0089/0091/0104/0170). |
| exec from POSIX/C | P | C `execv()` replaces the current initrd image and passes argv plus environment through the exec path (arm64); no PATH/filesystem exec, interpreter or dynamic loader (ADRs 0087/0147). |
| exit/_exit | P | C `_exit` sends POSIX_EXIT cleanup then native syscall; no atexit; status encoded by waitpid. |
| stdio/dup2/redirection | P | Process server owns a per-client 0/1/2 mapping. Implicit default stdio is the direct console path; `dup(0/1/2)` synthesizes a console fd, and `dup2(..., 0/1/2)` allocates an owned stdio app fd and returns it (libc updates its cache). `MSG_POSIX_STDIO_RESET` restores implicit default stdio. Shell function calls and `eval` save/restore stdin/stdout via `dup`/`dup2`/reset; `run`, external utilities and shell functions support stdout redirection and function/eval calls support stdin redirection. Mapping is inherited through fork/exec. Limits: stderr redirection, direct redirection on builtins other than eval/functions, and pipeline function calls are not implemented; 16 app-fd slots (ADR-0107/0171). |
| waitpid/process IDs | P | Process server owns POSIX PIDs/process graph and delegated child handles; C `getpid()`/`getppid()` cache server values, `waitpid()` uses server (WNOHANG/status); wait polling is single-threaded; basic signals exist, but no process groups/sessions or credentials (ADRs 0086/0088/0089/0101/0104/0106). |
| signals/sigaction/sigprocmask | P | arm64 foundation: generic kernel upcall (ADR-0105) + self process handle; process server owns dispositions/masks/default actions; C `signal`, `sigaction` (handler-only), `sigprocmask`, `kill`, `raise`, SIG_DFL/SIG_IGN, terminate/ignore defaults; signals 1..31; pipe-write SIGPIPE, exec-time caught-disposition reset (ADR-0111) and asynchronous SIGCHLD via generic process child-exit event (ADR-0120). Limits: no socket SIGPIPE, no SIGSTOP/SIGCONT, no SA_SIGINFO/siginfo/alternate stack, handler not blocked while active, no restart/EINTR policy, handler reentrancy while a POSIX RPC is pending remains limited, no permission/process-group checks, reset committed before exec result, signal 32 reserved, arm64 event delivery (ADRs 0105/0106/0111/0120). |
| pthreads/TLS | P | Kernel same-process user thread create/exit, per-thread TLS pointer (TPIDR_EL0 on arm64), static C `__thread` TLS (`.tdata`/`.tbss`, 512-byte block) and minimal C pthreads (`pthread_create`/`join`/`detach`/`equal`/`self`/`exit`, per-thread keys with destructors, mutex and condition variables including `cond_timedwait`) are implemented. Limits: user-space polling join, mutex spin/backoff and condition wake-all (no futex), no pthread cancellation/attributes/rwlocks/once, no dynamic/ELF TLS beyond static local-exec `__thread`, no thread-directed signals, process-exit-with-live-workers and main `pthread_exit` address-space ownership are incomplete, POSIX calls from one process are not serialized across threads, static four-thread pool/stacks, arm64 hardware TLS only (ADRs 0110/0118/0157). |
| timers/clock APIs | P | Kernel sleep-until mechanism and C `clock_gettime`/`nanosleep`/`sleep`/`usleep` are implemented at 10 ms tick resolution; monotonic only; basic signals exist separately, but no POSIX timer signals/objects, interval timers, wall clock/RTC or `clock_nanosleep` (ADR-0100). |
| sockets (TCP/UDP/Unix) | P | TCP client (`socket`, `connect`, `send`, `recv`, `close`), TCP server (`bind`, `listen`, `accept`, peer `sockaddr_in`, two sequential host connections, poll/select, local/peer names, TCP `shutdown` half-close) and IPv4 UDP (`bind`, `sendto`, `recvfrom`, plus connected `send`/`recv`) through the POSIX service and smoltcp/DHCP. Limits: accept backlog ignored, socket SIGPIPE/EPIPE with MSG_NOSIGNAL and non-blocking accept/recv/send via libc fcntl; no socket options/IPv6/AF_UNIX/DNS, inline UDP limits 32-byte sendto/44-byte recvfrom, no UDP truncation reporting, no broadcast/multicast; sockets are not inherited by fork; console stdio is not pollable (ADRs 0099/0109/0114/0115/0116/0117/0119/0121). |
| pipes/FIFOs | P | User-space process-server pipes: `pipe()`, blocking read/write, EOF when writers close, reader-close failure for pending writes, fork/exec inheritance, `dup2` composition, shell pipelines up to four external utilities and `<` stdin file redirection for external/run. Limits: one pending read/write per pipe, 512-byte ring, SIGPIPE for pipe writes only, no select/poll/non-blocking, no FIFOs/named pipes, no pipeline of builtins or combined pipeline+redirection (ADRs 0108/0111/0112/0149). |

## C toolchain and library

| Area / interface | Status | Evidence and limits |
|---|---|---|
| C compiler wrapper | P | `tools/capax-cc` (clang + rust-lld + compact C linker script, `--strip-all`, `-ffunction-sections -fdata-sections` + `--gc-sections`), static arm64; separately compiled `portcheck` exercises libc/files/dirs/fork/pipe/wait/signals/pthread/env in the shell smoke (ADRs 0078/0083/0133/0181). |
| crt0/startup | P | `_start` → `main` → `_exit`; argv and environment via the startup capability (extended format), static `__thread` TLS; no constructors, atexit or dynamic loader (ADRs 0083/0147). |
| libc I/O | P | console read/write, file open/read/write/close, stat/lstat/fstat, dup/dup2, lseek (32-bit, files), chdir/getcwd, mkdir/unlink/rmdir, string/memory helpers, static-heap malloc/free/calloc/realloc, unbuffered stdio/printf + fgets/fseek/getline, fcntl O_NONBLOCK, per-thread errno (common wrappers); no locale or scanf. |
| Directories | P | `opendir/readdir/closedir` and stat by path/fd; no seek/tell on directories. |
| sysroot/headers | P | Minimal own headers (`unistd.h`, `fcntl.h`, `dirent.h`, `string.h`, `sys/stat.h`, `capax.h`); not musl/POSIX-complete. |
| Standard C library | P | Minimal own libc: static-heap + mmap-fallback malloc/free, stdio/printf plus fgets/fseek/getline, rename, `environ`/getenv/setenv/unsetenv/putenv/clearenv with heap-owned entries (32-entry table; startup/putenv strings unowned), per-thread errno, string helpers, TLS, sockets; no scanf, locale, dynamic libc or full POSIX. |
| dynamic linking | N | Static ELF only. |

## Shell, utilities, tests and devices

| Area / interface | Status | Evidence and limits |
|---|---|---|
| POSIX shell | P | C shell `run sh`: builtins help/cd/export/unset/run/save/mkdir set/read and test commands; non-builtins are external `u` commands with argv; redirection, stdin, command lists with `;`, `&&`, `||` short-circuit, multi-line/single-line and nested `if`/`elif`/`else`/`fi` with correct `$?` status, `while`/`do`/`done`, `until`/`do`/`done` and `for`/`in`/`do`/`done` with `break`/`continue`, `case`/`in`/`;;`/`esac` with `*`/`?`/bracket patterns, alternation and default, pipelines up to four stages with per-stage `<`/`>`/`>>` redirection, command substitution `$(...)`, `>>` append redirection, environment export/unset, per-command `$NAME`/`${NAME}`, `$0`..`$9`, `$#`, `$?`, `$*`/`$@` expansion, `set --`/`set ARG...`, `NAME=value` assignments (standalone and temporary command prefixes), `read` with stdin redirection, `shift`, positional arguments to `sh FILE`/`sh -c`, function definitions `name() { ...; }` with argument positional parameters, `return` and stdin/stdout redirection on calls, `eval` (lists, `if`, status and nested function calls), single/double quotes, backslash escaping, `#` comments and `source`/`.` line scripts and `sh FILE` / `sh -c` non-interactive modes; no shebang/direct script exec, function keyword/export/local, globbing, general options or job control; no IFS/empty-`"$@"` edge handling and no `set` variable listing/options; prefix assignments are unsupported before pipelines and unquoted assignment RHS field splitting is the shell's normal expansion; `read` has no backslash continuation/IFS or prompt options; function calls are not accepted in pipelines and stderr redirection is not implemented; direct redirection applies to functions, `eval` and `read`, not other builtins; case supports `;;` only (no `;&`/`;;&`), byte-range/negated classes but no POSIX character classes, and compound commands cannot start immediately after a same-line `)`; command substitution has no backticks/arithmetic/status propagation, is text-limited to 1023 bytes and its parenthesis scanner can be confused by compound commands inside (ADRs 0082/0083/0085/0147/0148/0149/0150/0152/0153/0155/0160/0161/0162/0163/0164/0165/0166/0168/0169/0171/0172/0173/0174/0176/0178/0179). |
| Base utilities | P | Multicall `u`: echo/printf/tr/pwd/ls/cat/wc/head/tail/grep/cp/touch/mkdir/rmdir/rm/mv/seq/sleep/basename/dirname/env/printenv/test/[ sort uname echoargs/true/false plus QEMU full/desktop-image `u-full` tools cut/uniq/tee/find/xargs/od/rev/tac/fold/nl/paste/yes/sed/date/expr/stat/kill; stdin and shell pipelines; `head -n`/`tail -n`, multi-file `cat`, `echo -n`, `printenv` all/multiple, `env`, `wc -l/-w/-c`, `sort -r`, `mkdir -p`, `rm -r`, `uname`, plain substring grep, `printf` conversions/flags/width/precision/escapes/format reuse, `tr` translation/-d/-s/ranges/escapes/`--`; `cut` character/field lists, `uniq -c/-d/-u`, `tee -a`, recursive `find -name/-type`, `xargs -n`, `od -An/-tx1/-tc`, `sed` BRE subset (`s///`, `p`/`d`/`q`, line/`$`/regex addresses, ranges, `-n`/`-e`), integer `expr`, UTC `date`, `stat -c`, signal `kill`, and line/field text filters. Limits: H618 keeps the lean image without the full tools; no awk/vi/less/diff/tar/gzip/make/ps/network clients, no `/bin` filesystem ELF exec/PATH; `sed` has no holds/labels/captures/`a/i/c/y`/`-f`/backrefs; `expr` is integer-only, `date` UTC-only small formats, no `ps`; `tr` has no complement/file operands/character classes/locale, no floating-point `printf`, `*` width/precision, `%q`, locale, general options, directory copy, regex, sort keys or multi-input utilities (ADRs 0085/0131/0153/0156/0160/0167/0173/0177/0182/0183). |
| Conformance/smoke tests | P | QEMU smokes for hello, cfile, stdin, dir, separately compiled C `portcheck` through the shell, FS persistence, shell/terminal/desktop, block/net/audio and H618 checks. |
| Device handlers | P | Native user-space device-manager + display/input/block/net/audio services (ADRs 0050-0059, 0067, 0068); not exposed as POSIX devices. POSIX `/dev/null`, `/dev/zero` and `/dev/console` are VFS special devices (console backed by native console caps), not device-manager handlers (ADRs 0113/0132/0158). |
| Source-level compatibility | P | Applications must be compiled with `capax-cc` and adapted; static arm64 only, no Linux binary/syscall ABI. Small C programs and utilities using the supported subset are practical; dynamic linking, filesystem exec/PATH, full libc and other CPU C toolchains remain missing. Porting guide: `docs/c-porting.md`; tested by `portcheck` (ADR-0181). |

## Test evidence in the current tree

- `posix-hello-smoke`: C hello via `run hello`.
- `posix-file-smoke`: C `open/read/write/close` of `cfile`, persisted in host image.
- `posix-stdin-smoke`: C `read(0)` from console.
- `posix-dir-smoke`: C `mkdir`, `chdir`, `getcwd`, relative file, `unlink`, `rmdir`.
- `posix-file-smoke` and `posix-dir-smoke`: file rename, directory rename, cross-parent directory move, renamed-cwd `getcwd`, and `mv` of files/directories on FAT32; the same C tests run on ext4 via `posix-file-ext4-smoke`/`posix-dir-ext4-smoke` (ADR-0146).
- `posix-shell-smoke`: external `ls`/`mkdir`/`pwd`/`rmdir`, `run hello`, external `echoargs one two` argv, `shmemtest` shared-mapping inheritance, `exectest` (fork+execv `u` with argv), `forktest` using `fork`/`getpid`/`waitpid` with 64 concurrent POSIX calls, child marker=456, parent marker=123, status 7, cwd isolation (`cwd-ok`) and memory isolation (`memory-ok`).
- `desktop-posix-smoke`: graphical terminal native `posix` command, `capax-sh: ready`, `pwd`, `echoargs` argv; `desktop-mouse-smoke` also clicks the POSIX launcher.
- Full rebuild with FAT32 LFN/alloc and the H618 512 KiB serial initrd:
  **334.87 s**, **159 smoke OK**, **0 warnings**, **107 host tests**. POSIX
  file/dir/shell smokes use standard FAT32 images with long LFN names; C
  `open`/`read` and `opendir`/`readdir` are tested with 63/67-byte names; the
  native terminal test uses/reboots a 57-byte name; chdir/getcwd/rmdir use a
  58-byte directory; host FAT32 readback parses LFN. ext4 has its own
  native/POSIX smokes (ADR-0098), without journal support. The matrix is not a
  POSIX conformance claim.

The matrix will be revised before any declared conformance subset; entries are
kept honest and may be downgraded when a limit is discovered.
