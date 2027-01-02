# capax

capax is a small, native-first, capability-based microkernel operating system
written in Rust for four targets: **x86_32, x86_64, arm32, and arm64**. The
kernel supplies mechanisms only; drivers, filesystems, networking, display,
audio, and the optional POSIX personality are user-space services.

**Project renamed to Capax** (formerly funos).

Recent POSIX increments add shell functions with `return` (ADR-0169) and
COW-aware syscall user writes plus a fork registration barrier (ADR-0170), and
shell function-call redirection, `eval` and restorable stdio (ADR-0171), and
`elif` branches with control-flow `$?` (ADR-0172), plus `printf`, `set --` and
`$*`/`$@` positional lists (ADR-0173), and `NAME=value` assignments plus the
`read` builtin (ADR-0174), plus heap-backed environment storage with ownership
(ADR-0175), and shell `case`/pattern matching (ADR-0176), and the `tr` filter utility
(ADR-0177), plus shell command substitution `$(...)`, per-stage pipeline
redirections, native-terminal input echo and the reproducible Unix demo
(ADRs 0178/0179/0180), plus the C portability harness and guide (ADR-0181), the
minimal full userland with common tools (ADR-0182), and basic `sed` plus
`date`/`expr`/`stat`/`kill` (ADR-0183), filesystem ELF execution with a `/bin`
rootfs (ADR-0184), and Capax Apps bundles plus a Launchpad (ADR-0185).

To see the Unix-like userland now, run `make unix-demo`: it boots the native
desktop/terminal and drives the POSIX shell and utilities through a scripted
session, then writes `out/arm64/unix-demo.png`. The session is documented in
[docs/unix-demo.md](docs/unix-demo.md) and shown in
[docs/unix-demo.png](docs/unix-demo.png).

The QEMU full/desktop images ship the richer `u-full` userland with additional
common tools, filesystem ELF execution from `/bin`, and **Capax Apps**: `.app`
bundles under `/Applications`, `apps`/`open`, file-type handlers and a
desktop Launchpad (see [docs/capax-apps.md](docs/capax-apps.md)). Run
`make userland-demo` for the persistent interactive version,
`make apps-demo` for Launchpad screenshots, or `make fs-exec-demo` for
filesystem execution. The
H618 512 KiB image keeps the lean utility image for now.

The compiler is `tools/capax-cc` (clang front end, rust-lld, Capax crt0 and
libc, static arm64). The shell smoke runs a separately compiled C program,
`run portcheck demo`, covering file/directory APIs, environment, fork+pipe+wait,
signals and pthreads. See [docs/c-porting.md](docs/c-porting.md) for the
supported subset, compile/run flow and porting limits.

The userland/UI direction is
POSIX-first: the kernel remains minimal, system services stay in user space,
and user-facing tools/UI are to run above the POSIX personality. The existing
CAPAXFS is retired; the filesystem service now uses standard **FAT32** and **ext4** images with LFN
support, POSIX paths up to 255 bytes (chunked IPC), and standard host-created images. See
[ADR-0093](docs/adr/0093-capax-rename-standard-fs-and-posix-ui.md) and
[ADR-0094](docs/adr/0094-fat32-filesystem-backend.md).

**Current focus: POSIX base (ADR-0075, ownership ADR-0101, mechanism envelope ADR-0102) — standard FAT32 and ext4 filesystem/path shell with LFN, long POSIX paths up to 255 bytes and C `stat`/`lstat`/`fstat` (ADRs 0094/0096/0098/0122; CAPAXFS retired), service-local open/read/write/close file descriptors (ADR-0077), a first source-level C toolchain (`capax-cc`, crt0, minimal libc with static heap + mmap-fallback malloc, basic stdio/printf, extended fgets/fseek/getline and common string helpers, per-thread errno and static `__thread` TLS, non-blocking sockets via `fcntl`, socket SIGPIPE/EPIPE with MSG_NOSIGNAL, per-function section GC) (ADRs 0078/0125/0133), C file I/O over the native FS protocol (ADR-0079), general `dup`/`dup2` (ADR-0123) and `lseek` (ADR-0124), a separate POSIX personality/VFS service mediating file I/O and console input (ADR-0080), per-process cwd/chdir plus mkdir/unlink/rmdir (ADR-0081), and a minimal C POSIX shell with builtins and directory listing (ADR-0082), native `spawn_caps` with a fifth argv capability plus C `main(argc, argv)` (ADR-0083), and an arm64 native fork mechanism with bootstrap-capability inheritance (ADR-0084), and a multicall utility image `u` with external shell dispatch and wc/head/grep/touch (ADRs 0085/0131), native PIDs with full capability inheritance plus POSIX-shaped `fork`/`waitpid`/`getpid` wrappers (ADR-0086), `execv` with argv over the native exec mechanism (ADR-0087), per-PID POSIX client state with lazy parent fd/cwd cloning and exit cleanup (ADR-0088), per-client POSIX reply endpoints registered by capability transfer (ADR-0089), and arm64 copy-on-write fork with shared/device mapping inheritance (ADR-0091) are implemented; monotonic `clock_gettime`/`nanosleep`/`sleep` are implemented through the kernel sleep-until mechanism (ADR-0100); the H618 serial image uses a reduced initrd (ADR-0090); utility commands such as `ls`, `cat`, `mkdir`, `echo`, `pwd`, `rmdir`, `rm`, `echoargs`, `true`/`false` now run as external `u` processes; a POSIX process server module now owns POSIX PIDs, the process graph and delegated child handles, and routes fork/getpid/getppid/waitpid (ADR-0104); a generic kernel upcall mechanism (pending bits + armed user vector + saved context) is implemented on arm64 (ADR-0105), and a POSIX signal foundation (self process handle, process-server dispositions/masks/default actions, kill/raise, handler dispatch) is implemented on arm64 (ADR-0106), with SIGPIPE on pipe writes, exec-time caught-disposition reset (ADR-0111) and asynchronous SIGCHLD via a generic child-exit process event (ADR-0120); a TCP server foundation (`bind`/`listen`/`accept`, peer `sockaddr`, sequential listener replacements, socket `poll`/`select` and `getpeername`/`getsockname`, plus pipe/file/device poll readiness and TCP shutdown/half-close, ADRs 0114/0115/0116/0117/0119/0121) is implemented and stage-1 per-process stdio (server 0/1/2 mapping, `dup2`, fork/exec inheritance and shell stdout file redirection) is implemented (ADR-0107), and real anonymous `mmap`/`munmap`/`mprotect` pages with bitmap reuse and a libc brk arena (arm64) are available; a POSIX `/dev` front-end provides `/dev/null`, `/dev/zero` and `/dev/console` output/input through native console capabilities (ADRs 0113/0132) and user-space pipes and shell pipelines (now up to four stages plus stdin file redirection) are implemented (ADRs 0108/0112); a basic user-thread mechanism (same-process thread create/exit, per-thread TLS pointer on arm64) with a minimal pthread library, mutex and condition variables is implemented (ADRs 0110/0118); still no full libc or POSIX.1 shell (an arm64 CoW fork plus PIDs, full capability inheritance and per-client reply endpoints exist). The working conformance matrix is [docs/posix-conformance.md](docs/posix-conformance.md). H618 physical validation is deferred until the user tests the built images. The existing native services, desktop and H618 artifacts remain in the tree.** **Current status: M0/M1/M2 and the M3 objective list are complete. M3.5 SMP gate is CLOSED GREEN (ADR-0046) after the ADR-0042 reopening: M3.5a CPU topology, M3.5b arm64 PSCI AP bring-up, M3.5c1 per-CPU timer/AP IRQ, M3.5c2 per-CPU scheduler, M3.5c3 reschedule IPI, M3.5d1 x86_64 AP bring-up, M3.5d2 x86_64 per-CPU timer/scheduler/IPI, M3.5e1 arm32/x86_32 AP bring-up, M3.5e2 all-target per-CPU timers/schedulers/IPIs, M3.5f1 cross-core TLB shootdown, M3.5f2a arm32 per-CPU IRQ stacks, M3.5f2b arm64 cross-core notification wakeup/locking inventory, M3.5f2c per-AP x86 TSS/multi-CPU user mode, M3.5f2d parallel loader/exec/exit stress, M3.5f2e cross-target blocking IPC, and M3.5f2f repeated cross-core IRQ/TLB stress are complete. **The reopened work is complete: M3.5h scheduler lock split, M3.5i process/capability/object lock split, and M3.5j multi-initiator TLB hardening. ADR-0046 closes the gate. M4a is complete: M4a.1 (real DTB + virtio-mmio discovery), M4a.2 (endpoint capability transport), M4a.3a (device directory/device capabilities/MMIO diagnostics), M4a.3b1 (DMA/surface buffers), M4a.3b2 (per-device GIC IRQ delivery), M4a.4 (modern VirtIO MMIO transport, virtio-gpu 2D and display service), M4a.5 (virtio-input keyboard service), M4a.6 (terminal service, embedded 8x16 font and visual shell), and M4a.7 (x86_64 user boot, virtio-pci and visual stack) are complete; M4a is accepted (ADR-0057). Post-acceptance M4a remediation is complete: x86_64 virtio-pci now uses PCI INTx/PIC completion instead of polling (ADR-0058), the device manager is a separate user-space service (ADR-0059), the terminal has an eight-screen scrollback and QMP Shift input (ADR-0060), and x86_64 has native exec and exec-smoke coverage (ADR-0061). The current board target is the **Orange Pi Zero 3 (Allwinner H618, arm64, 64-bit)** per the user's hardware (ADR-0063). QEMU has no H618 model, so the common OS is validated first on **QEMU arm64 `virt`**; the arm32 Allwinner H3 QEMU target remains a board-like test, not the target. M4b.2 is complete on QEMU arm64 virt: a separate block service handles virtio-blk sector I/O, a separate filesystem service mounts the persistent CAPAXFS v1 format (now superseded by standard FAT32, ADR-0094), and the graphical terminal shell exposes `ls`, `cat`, `save` and `rm`. A QMP test saves a file, screenshots the 640x480 graphical shell, reboots QEMU with the same disk and verifies the file survived (ADR-0065, ADR-0066). M4c.1 now adds a separate user-space virtio-net service on QEMU arm64 virt: it reads the MAC, configures RX/TX queues, resolves ARP for 10.0.2.2 and completes an ICMP echo over QEMU user-mode networking (ADR-0067). M4d.1 adds a separate user-space virtio-snd audio service on QEMU arm64 virt: it configures stream 0 as S16/48 kHz stereo and completes sixteen 440 Hz playback periods, verified by the control and TX queues (ADR-0068). M4e.1 adds a **desktop shell** on QEMU arm64 virt: a 640x480 desktop with panel, launcher icons, taskbar and a framed 64x20 terminal window running the real shell/filesystem (ADR-0069). M4e.2 adds an opt-in virtual mouse, a visible pointer, clickable Terminal/Files/System launchers and window hide/show (ADR-0074). The H618 work has restarted with a build-verified early-boot scaffold: `board-h618` platform constants, UART0 16550, GIC-400, PSCI SMC, EL2->EL1 drop, DTB fallback, raw U-Boot image, 1/2/4 GiB minimal DTBs and a `go` boot script (ADR-0070). The mainline U-Boot/SPL/ATF firmware is now built by an optional host-clang script and produces a combined image plus boot.scr (ADR-0071). A second 64 MiB serial-initrd image boots an H618 `init-smoke` kernel with a 512 KiB initrd (ADR-0095) and is expected to fall back to a serial shell (ADR-0073), but the H618 kernel has **not** been booted on physical hardware; flashing/UART validation, storage/display/USB/Ethernet/audio drivers and 4 GiB allocator support remain.**
All four targets boot headless QEMU to a serial boot summary, the smoke tests
pass, and the panic path is tested. M2.2 installs W^X kernel page tables on all
four targets. M2.3 has feature-gated user-mode test paths on all four targets
with per-process page tables, guard pages, `write`/`exit` syscalls, and a
handled write-protection fault. M2.4 has a host-tested priority + round-robin
scheduler and feature-gated timer preemption on all four targets. M2.5 has
user-task termination, real top-guard-page fault tests, invalid-user-pointer
syscall validation, multiple user task address spaces, user-mode timer
preemption, a local single-CPU TLB-shootdown test, and an eight-task stress test
on all four targets: an exiting or faulting user task dies and the kernel
continues with idle. M2 also provides host-tested IPI/pending-IPI and atomic
object-refcount foundations. M3 adds the native capability/IPC, initrd/ELF,
spawn/exec/wait, runtime, console-service, and serial-shell stack; M3.5a adds
CPU topology discovery and real 2/4-vCPU QEMU boots. There is a source-level POSIX base/libc and a graphical POSIX shell entry point, but still **no full POSIX threads/TLS variables, full POSIX libc, full socket API/DNS/HTTP, H618 audio codec, or booted H618 physical support yet**. A POSIX process server owns PIDs/process graph and routes fork/getpid/waitpid; a generic upcall mechanism and a basic POSIX signal layer (kill/raise, handlers, masks, default terminate/ignore) exist on arm64 with the limits in the conformance matrix; stdio descriptors 0/1/2 are server-owned for redirection, with `dup2` and shell stdout file redirection; user-space pipes and two-stage shell pipelines are implemented, with blocking read/write and EOF. TCP/UDP POSIX sockets including TCP server `bind`/`listen`/`accept` and UDP `bind`/`sendto`/`recvfrom`, a DHCP-enabled smoltcp network stack, blocking monotonic `clock_gettime`/`nanosleep` timers, and a generic high-resolution counter plus a performance harness (HVF arm64 baseline now runnable; KVM unavailable, TCG is the CI gate) are implemented. POSIX is now the active objective (ADR-0075); H618 physical validation waits for the user's test. The QEMU arm64 visual stack has a desktop shell with a real terminal window; M4b.2 adds a persistent user-space filesystem on virtio-blk, M4c.1 added a virtio-net ARP/ICMP service; ADR-0099 replaces it with a smoltcp DHCP/TCP/UDP stack and POSIX client sockets and M4d.1 adds virtio-snd playback. A native-only initrd (no `posix`, `sh`, `u` or C images) boots the native shell in CI, proving POSIX remains optional; the H618 early-boot U-Boot/SPL/ATF, kernel, DTB and boot script are build-verified only; see ADR-0057, ADR-0066..0071.
See [docs/status.md](docs/status.md), [docs/m3-plan.md](docs/m3-plan.md),
[docs/m35-plan.md](docs/m35-plan.md), and [docs/m4a-plan.md](docs/m4a-plan.md)
for the exact verified state and next increments. **Reference target: arm64 QEMU
virt**; validation order is arm64 → x86_64 → arm32 → x86_32 (ADR-0014).

## Try it

Requirements already present on the development host:

- rustc/cargo 1.80.0 with the `rust-src`, `rustfmt` and `clippy` components
  (installed via rustup; capax does not download a toolchain during the build);
- make, a POSIX shell, and Python 3;
- `mke2fs` (e2fsprogs or Android platform-tools) for the ext4 smoke images;
- device-tree compiler `dtc` (used for the H618 minimal DTBs);
- for the optional H618 firmware build only: network access, GNU make 4,
  clang/LLVM tools, OpenSSL headers and Python 3.9/pip (see tools/h618/README.md);
- QEMU 9.x: `qemu-system-x86_64`, `qemu-system-arm`, `qemu-system-aarch64`.

No network access is needed for a build.

```sh
# Build the four stripped kernels (offline, from the local rust-src).
make build

# Headless QEMU smoke tests with timeout and marker assertions.
make smoke

# Boot one target interactively with its serial console attached.
make run-x86_64
make run-x86_32
make run-arm32
make run-arm64
```

`make run-*` prints a short “booting …” hint and then the guest's serial
console; stop QEMU with `Ctrl-C`. The expected output ends with:

```text
capax: arch=x86_64 protocol=pvh
capax: memory_regions=7 usable_bytes=133692416 modules=0
...
capax: boot OK
```

The QEMU direct-boot companion protocols are Multiboot1 (x86_32), PVH
(x86_64), and QEMU-virt device tree (arm32/arm64). Multiboot2 headers/parsers
exist for x86 but QEMU 9.2 cannot direct-load Multiboot2; see
[ADR-0002](docs/adr/0002-boot-handoff.md).

### About the framebuffer and graphical shell

M1 deliberately had **no framebuffer console** and capax keeps video drivers out
of the kernel. M4a added a user-space display service over virtio-gpu, an input
service over virtio-input, and a full-screen 80x30 terminal service with an
embedded 8x16 font. M4b.2 gives that terminal shell persistent file commands on
QEMU arm64; it is a graphical terminal shell, not a desktop environment or
window manager. The serial console remains available for boot diagnostics.

To try the M4b.2 visual shell with a persistent disk:

```sh
# Automated: save/list/cat, screenshot, reboot with the same disk, host check.
make m4b-fs-smoke

# Interactive QEMU window with the graphical shell and a demo disk.
make m4b-fs-demo

# Automated network data-path smoke (virtio-net + QEMU user-mode networking).
make m4c-net-smoke

# Automated audio playback self-test and interactive audible demo.
make m4c-audio-smoke
make m4c-audio-demo

# Desktop shell on QEMU: automated screenshot check or interactive window.
make desktop-smoke
make desktop-demo
```

Inside the graphical shell type `help`, then e.g. `mkdir docs`, `cd docs`,
`save note hello`, `cat note`, `pwd`, `cd ..`, `ls docs`, or `run hello` for
the C hello, `run cfiletest` when a filesystem is present for C file I/O,
`run stdintest` for C stdin, `run dirtest` for C directory/cwd operations.

For the POSIX shell, click the **POSIX** desktop icon (below System) or type
`posix` at the native prompt (equivalent to `run sh`). The prompt changes to
`capax-sh>`; then `pwd`, `echoargs one two`, `mkdir`, `ls`, `cat`, `rmdir`,
`rm`, `mv`, `printenv`, `export NAME=VALUE` / `unset NAME`, `$NAME` expansion per command, single/double quotes and backslash escaping, `$?`, `source FILE` / `. FILE`, `run sh FILE` / `run sh -c "..."`, `#` comments, `;`/`&&`/`||` command lists, multi-line/nested `if`/`while`/`for`/`until`, `break`/`continue`, `test`/`[`, `cp`/`tail`/`seq`/`sleep`, `cat` multiple files, `wc -l/-w/-c`, `sort`, `mkdir -p`, `rm -r`, `echo -n`, `env`/`printenv`, `>>` append redirection, `forktest`, `shmemtest` and `exectest` are available. `exit` returns to
the native shell. `ls`, `cat`, `mkdir`, `pwd`, `rmdir`, `rm`, `mv` in that shell are
external `u` utilities. The demo disk is `out/arm64/fs-demo.img`; the filesystem is standard
FAT32 or ext4 (CAPAXFS retired).

For the desktop demo, `make desktop-demo` opens a separate QEMU window (Cocoa on
macOS); the serial boot logs remain in the host terminal. Smoke tests stay
headless with `-display none`.

## Other useful targets

| Command | What it does |
| --- | --- |
| `make ci` | format, clippy, host tests, builds, four smoke tests, panic smoke tests, all-target user/fault/scheduler/task/task-fault/guard-page/bad-pointer/multi-task/timer/TLB/stress smoke tests, runner self-test, size check |
| `make smoke-panic` | builds test-only images that panic after the boot summary and checks the shared panic handler on all four targets |
| `make m4b-block-smoke` | QEMU arm64 virtio-blk block-service self-test (sector write/read, host image check) |
| `make m4b-fs-smoke` | QEMU arm64 graphical shell + persistent FAT32 filesystem with long names (save/list/cat, screenshot, reboot, host FAT32 check) |
| `make m4b-fs-demo` | interactive QEMU window with the graphical shell and persistent demo disk |
| `make m4c-net-smoke` | QEMU arm64 virtio-net service: MAC, RX/TX queues, ARP and ICMP over QEMU user-mode networking |
| `make m4c-audio-smoke` | QEMU arm64 virtio-snd playback self-test (control/PCM queues, 440 Hz tone, WAV host check) |
| `make m4c-audio-demo` | interactive QEMU audio demo (use `AUDIO_BACKEND=coreaudio` by default) |
| `make desktop-smoke` | QEMU arm64 desktop shell with terminal window, filesystem commands, QMP 640x480 screenshot and pixel checks |
| `make desktop-demo` | interactive QEMU window showing the desktop shell, mouse pointer and a persistent demo disk |
| `make desktop-mouse-smoke` | QMP mouse movement/click on the Files launcher, then the POSIX icon; shell output and 640x480 4-pixel check |
| `make desktop-posix-smoke` | graphical terminal starts the C POSIX shell (`posix`, `pwd`, `echoargs one two`) |
| `make h618-check` | build H618 kernel and verify ELF entry, raw image, 1/2/4 GiB DTBs and U-Boot boot script (no physical boot) |
| `make h618-firmware` | optional/network: build mainline H618 U-Boot/SPL/ATF with host clang and generate `out/h618/firmware` |
| `make h618-sd` | assemble `out/h618/capax-h618-sd.img` (64 MiB, MBR + FAT16, U-Boot at 8 KiB, early kernel/DTBs/boot.scr) |
| `make h618-serial-check` | build H618 init-smoke kernel + 512 KiB initrd and verify serial DTBs/boot script |
| `make h618-serial-sd` | assemble `out/h618/capax-h618-serial-sd.img` (adds INITRD.BIN; serial-shell variant) |
| `make perf-hvf-check` | local HVF (arm64/macOS) full perftest against explicit p50/p99/full-run budgets |
| `make metrics` | five QEMU boots per target, median boot-to-`boot OK` and kernel sizes |
| `make user-smoke` | all four feature images enter user mode, print `capax-user: hello`, and exit with code 42 |
| `make user-fault-smoke` | all four feature images write to their read-only code page; the kernel handles the resulting fault |
| `make sched-smoke` | all four feature images preempt two equal-priority kernel threads with a periodic timer, run idle, and report a non-zero tick count |
| `make task-smoke` | all four feature images exit a scheduled user task and continue with idle |
| `make task-fault-smoke` | all four feature images fault in user mode, terminate only the task, and continue with idle |
| `make task-guard-smoke` | all four feature images read the top stack guard page, fault, terminate only the task, and continue with idle |
| `make task-badptr-smoke` | all four feature images call `write` with a guard-page pointer and verify `SYSCALL_ERROR` by exiting with code 7 |
| `make task-multi-smoke` | all four feature images run two user tasks with separate address spaces; one faults, the other exits 42, then idle |
| `make task-timer-smoke` | all four feature images preempt a long-loop user task with a same-priority kernel worker before exit |
| `make task-tlb-smoke` | all four feature images unmap the user stack page, invalidate the local TLB, and require a fault in that page |
| `make task-stress-smoke` | all four feature images run eight user tasks with distinct roots (four guard faults, four exits) before idle |
| `make test-host` | pure `capax-abi` and `capax-kernel-core` host tests |
| `make fmt` / `make fmt-check` | format / verify formatting |
| `make size-check` | enforce the 256 KiB stripped-kernel budget |
| `make clean` | remove generated `target/` and `out/` |

## What is implemented

- Four target specs and linker scripts in `targets/`.
- A `no_std` Rust kernel with architecture entry stubs: x86 32-bit and 64-bit
  Multiboot/PVH paths, ARM ELF entry with DTB fallback.
- Boot-protocol parsers that normalize data into `BootInfo` in `crates/abi`:
  bounded memory map, modules, command line, DTB extent, optional framebuffer.
- Architecture-independent panic handler that writes a marker and halts.
- Offline build using the installed `rust-src` plus a small vendored copy of
  `compiler_builtins` (and `alloc` for LFN; see ADR-0097 and ADR-0096).
- M2.1: host-tested physical frame allocator (4 KiB frames, 4 GiB bitmap cap)
  initialized from BootInfo on all four targets, with kernel/DTB/module/low-memory
  reservations; SMP-ready spinlock in `crates/kernel-core`.
- M2.2: kernel W^X/MMU on x86_64, x86_32 (PAE+NX), arm64, and arm32
  (short descriptors, no LPAE). Page tables come from the frame allocator and
  are self-checked before the switch; every target prints `capax: mmu=wx`.
  ARM32's 16 KiB L1 table uses the new contiguous aligned allocation primitive.
  See [ADR-0010](docs/adr/0010-kernel-wx-and-direct-map.md).
- M3.0 native ABI/capability model: accepted ADR-0013; 32-bit handles with
  slot/generation, rights/badges, stable error taxonomy, and a host-tested
  per-process capability table.
- M3.1a global object table: generation-protected `ObjectId`, `ObjectKind` and
  `ObjectTable<N>` with RefCount ownership, last-reference reclaim, and a
  capability retain/revoke pairing test.
- M3.1b1 explicit blocking and wait queues: immediate block-and-switch with saved
  context, plus a fixed-capacity FIFO wait queue with remove/wake-one/wake-all.
- M3.1b2a thread table / run-queue split: thread metadata is separate from
  per-CPU ready/current/tick state; capacity is const-generic and the kernel
  uses 64 threads.
- M3.1b2b generation and stack reclaim: 32-bit slot+generation ThreadIds,
  dead-slot reclaim with wrap retirement, and timer-driven kernel-stack release.
- M3.2a native IPC and capabilities: 64-byte `Message`, refcounted
  `CapabilitySpace`, and host-tested endpoint/notification/shared-memory models
  with wait queues.
- M3.2b kernel process/capability wiring: process table, thread-to-process
  binding, global object/endpoint pools, corrected 31-bit handles, and native
  endpoint-create/capability-dup/revoke syscalls with an all-target self-test.
- M3.2c1 kernel endpoint/notification operations: nonblocking endpoint
  send/recv with rights/badges, notification signal/take, final-revoke pool
  cleanup, and an extended self-test requiring both capability and IPC markers.
- M3.2c2 user-pointer IPC: little-endian message byte encoding, user
  read/write validation and copy-to-user on all targets, endpoint/notification
  syscalls, and an arm64 EL0 IPC smoke through real traps.
- M3.3a static ELF init: a separate no_std user crate builds an arm64 ELF;
  ELF64 parser/loader maps W^X segments, an arm64 custom DTB + QEMU loader
  provides the initrd boot module, and `init-smoke` executes `capax-init` in
  EL0.
- M3.3b1 address-space teardown: all four architectures free private user page
  tables/leaf frames, the dead-thread reaper releases them, and a VM self-test
  verifies frame-count restoration.
- M3.3b2a initrd/process/spawn: named initrd archive, process exit status and
  `Process` capability, spawn-by-name, nonblocking wait, process self-test, and
  an arm64 init that spawns a child and collects exit code 7.
- M3.3b3/M3.4a runtime/console/shell: shared no_std native runtime, serial
  console read, spawn bootstrap capabilities, a separate user-space console
  service, and a native shell with line editing and help/echo/run/exec/exit.
- M3.3b2b exec: arm64 `SYS_EXEC` replaces the current ELF while preserving the
  process, capabilities, and thread; the old private address space is freed
  after the root switch.
- M3.2c3a shared memory: frame-owned SharedMemory objects, fixed user mapping
  window, create/map syscalls, mapping lifetime/teardown/exec handling, and a
  cross-process magic test.
- M3.2c3b blocking IPC: block flags on existing endpoint/notification/wait
  syscalls, wait-queue registration, blocked-syscall trap handoff, runtime
  retry wrappers, blocking shell/init waits, and a notifier test. Service
  restart, process-owned address spaces, and non-arm64 loaders remain deferred
  hardening.
- M3.5a CPU topology: BootInfo CPU list/start method, FDT `/cpus` and ACPI
  MADT parsing, custom-DTB CPU nodes, `--smp` runner support, and 2/4-vCPU
  smoke on all four targets.
- M3.5b arm64 AP bring-up: per-CPU online bitmask/boot index, four secondary
  stacks, PSCI HVC `CPU_ON`, AP trampoline/MMU enable, online markers, WFE
  parking, and `ap-smoke`/`ap-init-smoke` coverage.
- M3.5c1 per-CPU timer/AP IRQ: shared GICv2/generic-timer module, banked
  per-CPU PPI setup, minimal AP vectors with full trap frame, timer tick/
  evidence markers, and `ap_timers=1/3`.
- M3.5c2 per-CPU scheduler: global thread table + per-CPU run queues/current
  threads, owner-CPU pinning, AP idle threads, pinned AP workers, and
  `smp-sched-smoke`.
- M3.5c3 reschedule IPI: GIC SGI 0, pending-IPI coalescing, remote create/wake
  kicks, boot/AP IRQ classification, and exact `smp ipi=1/3` evidence.
- M3.5d1 x86_64 AP bring-up: low-memory real/protected/long-mode trampoline,
  per-AP stacks, LAPIC INIT/SIPI, online markers, and PIC/PIT compatibility.
- M3.5d2 x86_64 per-CPU timer/scheduler: shared GDT/IDT on APs, 100 Hz QEMU
  LAPIC timer, per-CPU scheduler entry, ICR reschedule IPIs, and x86_64
  `smp-sched-smoke`.
- M3.5e1 arm32/x86_32 AP bring-up: arm32 PSCI `CPU_ON`, x86_32 real-mode
  INIT/SIPI trampoline, per-AP stacks, LAPIC fixmap, and all-target AP online
  smoke.
- M3.5e2 all-target per-CPU scheduler/timer/IPI: x86_32 LAPIC timers/ICR IPIs,
  arm32 GIC timers/SGI IPIs, shared AP vectors/IDT, and exact IPI-count smoke
  markers on all four targets.
- M3.5f1 cross-core TLB shootdown: rendezvous request, per-CPU IPI acks,
  architecture local flushes, all-target SMP self-test, and real SMP user-page
  TLB tests on arm64/x86_64/x86_32.
- M3.5f2a arm32 per-CPU IRQ stacks: shared global IRQ stack replaced, four-vCPU
  user-task/TLB instability fixed, and arm32 restored to `make smp-tlb-smoke`.
- M3.5f2b cross-core notification wakeup: arm64 blocked user thread woken from
  CPU1 through a real notification object and reschedule IPI; lock inventory
  and concurrent refcount tests added.
- M3.5f2c per-AP x86 TSS and multi-CPU user mode: four TSS descriptors per x86
  target, AP `ltr` and per-CPU RSP0/ESP0, arm64 AP user vectors, and all-target
  `smp-user-smoke` with one user thread on every online CPU.
- M3.5f2d parallel loader/exec/exit stress: arm64 initrd `execstress` ELF
  calling `exec("child")`, two processes per online CPU, 4/8 processes at
  2/4 vCPUs.
- M3.5f2e cross-target blocking IPC: block flag honored on all targets, arm32
  full SVC trap frame, shared notification-wake worker, and all-target
  `smp-ipc-smoke`.
- M3.5f2f repeated cross-core IRQ/TLB stress: 64 CPU0 TLB shootdowns with AP
  workers under timer and reschedule-IPI load, all-target 2/4 smoke.
- M3.5 gate review: initial closure recorded in ADR-0041, then **reopened by
  ADR-0042** for the full lock split and multi-initiator TLB hardening.
- M3.5h scheduler lock split: global `SCHEDULER` replaced by `THREADS` plus
  per-CPU `RUNQUEUES`; M3.5i later replaced the outer `KERNEL` lock.
- M3.5i process/capability/object lock split: global `KERNEL` removed;
  `PROCESSES`, per-process `CAPS`, and `OBJECTS` locks added with documented
  ordering, per-process child wait queues, and final-reference object cleanup.
- M3.5j concurrent TLB initiators: GICv2 IAR source-CPUID fix on arm64/arm32
  and all-CPU `smp-tlb-multi-smoke` at 2/4 vCPUs on all four targets.
- M3.5 reopened gate review: ADR-0046 closes the gate GREEN. M4a is unblocked.
- M4a.1 boot handoff and virtio-mmio discovery: real QEMU arm64 DTB, initrd via
  bootargs, 32 discovered virtio-mmio transports with MMIO/GIC INTID in
  `BootInfo`, and arm32/arm64 device smoke assertions.
- M4a.2 endpoint capability transport: one capability per message,
  send/receive-capability syscalls, transfer whitelist and queued-cap teardown,
  kernel/user self-tests, and 128 KiB boot stacks after the x86_64 overflow
  finding.
- M4a.3a device directory/device capabilities/MMIO: init gets DeviceDirectory
  in bootstrap cap0, claims/maps all 32 virtio-mmio transports, reads VirtIO
  DeviceID to find GPU and input, and QEMU `--visual` plus `m4a-probe-smoke`
  verify it. Device MMIO is Device-nGnRnE and cannot be used as an ordinary
  syscall buffer.
- M4a.3b1 DMA/surface buffers: physically contiguous DmaBuffer objects,
  128 MiB DMA and 256 MiB surface windows, physical addresses behind MANAGE,
  mapping counts and teardown, and an init test that maps a 300-page
  (640x480x4) surface and writes its first/last pages.
- M4a.3b2 per-device IRQ delivery: Device-tied GIC SPI routes, wait/ack syscalls,
  SPI mask/target/unmask, IRQ-context routing without object locks, and
  kernel/init self-tests. The first live VirtIO request validated blocking
  wait/wake in M4a.4.
- M4a.4 VirtIO MMIO/display: reusable modern virtio-mmio transport; init hands
  the GPU Device capability to a separate display service; 640x480 B8G8R8A8
  virtio-gpu 2D resource/scanout/transfer/flush with a deterministic test
  pattern; live device IRQ; QMP screendump with 640x480 and four-pixel checks.
- M4a.5 virtio-input/input service: init hands the keyboard Device capability
  and event endpoint to a separate input service; 8-buffer `MultiQueue` for
  one-descriptor-per-event input reports; live keyboard IRQ; raw EV_KEY
  transcript and `MSG_INPUT_EVENT` endpoint; QMP `send-key` in the runner.
- M4a.6 terminal/visual shell: the display sends the surface capability and a
  private damage endpoint to a terminal service; the terminal maps the surface,
  renders 8x16 ASCII glyphs and a cursor, consumes raw input plus shell output,
  and commits dirty rectangles. The shell gets only a send-only terminal output
  handle and a shell input endpoint, never GPU/keyboard/surface caps. QMP key
  sequences type `help` and `echo hi`; the transcript and 640x480 screendump are
  checked headlessly.
- M4a.7 x86_64 visual port: a dedicated x86_64 user target/linker and initrd
  boot the same init/console/shell/display/input/terminal services via
  `int 0x80`; the kernel scans PCI, exposes modern virtio-pci BAR4 capabilities
  through DeviceDescription, and the services use the virtio-pci transport.
  QMP keys, transcript, and 640x480 screendump are verified on x86_64 as well as
  arm64.
- M4a post-acceptance remediation: x86_64 PCI INTx completion through the legacy
  PIC with shared-line handling (no polling in the normal path; no general
  MSI/IOAPIC framework yet), a separate `device-manager` service that owns the
  DeviceDirectory and exclusive claims, terminal eight-screen scrollback with
  PageUp/PageDown markers, QMP Shift chords and shifted terminal input, and
  x86_64 native exec with exec-smoke.
- POSIX conformance working matrix: [docs/posix-conformance.md](docs/posix-conformance.md) (not a conformance claim).
- POSIX direction: [ADR-0075](docs/adr/0075-posix-base-architecture.md), [ADR-0076](docs/adr/0076-capaxfs-v2-hierarchical.md), [ADR-0077](docs/adr/0077-posix-file-descriptors.md), [ADR-0078](docs/adr/0078-c-toolchain-and-minimal-libc.md), [ADR-0079](docs/adr/0079-c-file-io-over-native-fs.md), [ADR-0080](docs/adr/0080-posix-personality-service.md); profile: [docs/posix-profile.md](docs/posix-profile.md). The native shell exposes path filesystem commands and cat/save now use open/read/write/close; `make posix-hello-build` compiles `run hello`, and `make posix-file-smoke` exercises C `open/read/write/close` against FAT32 through `run cfiletest`. A separate POSIX personality service mediates C file descriptors and console input (ADR-0080); a POSIX process server and basic signals (kill/raise, handlers, masks) exist (ADRs 0104/0106); threads, full libc, async SIGCHLD/SIGPIPE and full utilities remain. The old loader-to-child FS cap bridge is historical (ADR-0079).
- Orange Pi Zero 3 / H618 target (firmware/kernel built, no physical boot): the
  user's board is H618 64-bit, 1/2/4 GiB RAM with 16 MiB SPI flash. QEMU 9.2.1
  has no H618 model, so QEMU arm64 `virt` is the pre-hardware validation
  platform; H618 U-Boot/SPL/ATF/DTB/kernel/script are built, while flashing,
  UART validation and physical drivers remain (ADR-0063, ADR-0070, ADR-0071).
- Allwinner H3 / Orange Pi PC QEMU board-like test (not the user target): the
  arm32 `board-h3` target boots QEMU `orangepi-pc` with the H3 UART0, GIC-400
  and 1 GiB RAM layout, W^X MMU and CPU0 (ADR-0062). It is retained as an arm32
  board-like test; storage, display, input, network, audio and physical board
  support are not implemented there.
- M4b.1 block probe on QEMU arm64 virt: init discovers VirtIO device id 2 and
  spawns a separate block service; the service initializes modern virtio,
  sets up its queue and reads a 1 MiB raw disk capacity (2048 sectors)
  (ADR-0064).
- M4b.2 persistent filesystem and graphical shell on QEMU arm64 virt: the
  block service serves sector read/write through request/reply endpoints and
  a shared page; the filesystem service now owns standard FAT32 (ADR-0094; historically CAPAXFS v1: superblock + 16 flat
  512-byte files), and the graphical terminal shell exposes `ls`, `cat`,
  `save`, `rm`. The shell receives four bootstrap capabilities: terminal
  output/input and filesystem request/reply. A QMP test saves `hello`, takes a
  640x480 screenshot, reboots with the same disk image, verifies `cat hello`
  returns `world`, and checks the raw image from the host (ADR-0065, ADR-0066).
  The shell screenshot is at
  [docs/images/m4b2-graphical-shell-fs.png](docs/images/m4b2-graphical-shell-fs.png).
- M4c network on QEMU arm64 virt: init discovers VirtIO device id 1 and spawns
  a separate net service; it owns the virtio-net queues and runs smoltcp with
  DHCP, TCP and UDP. The POSIX service receives net request/reply capabilities
  and exposes client `socket`/`connect`/`send`/`recv`; `posix-net-smoke` is a C
  TCP client against a host test server (ADR-0099). Earlier manual ARP/ICMP
  markers were replaced by DHCP (`m4c-net-smoke`).
- M4d.1 audio slice on QEMU arm64 virt: init discovers VirtIO device id 25 and
  spawns a separate audio service; the service sets up control/event/TX/RX
  queues, configures playback stream 0 (S16/48 kHz/stereo) and plays sixteen
  4096-byte 440 Hz periods, verifying control and TX completions. `make
  m4c-audio-smoke` captures the tone with QEMU's `wav` backend and verifies the
  PCM file from the host; `make m4c-audio-demo` uses `AUDIO_BACKEND=coreaudio`
  by default for an audible tone. The captured sample is at
  [docs/audio/audio-tone.wav](docs/audio/audio-tone.wav). No capture, mixer,
  volume or H618 codec yet (ADR-0068).
- M2.5 user-task termination, pointer hardening, multi-task address-space
  isolation, user-mode timer preemption, and local TLB shootdown on all four
  targets: scheduled user tasks, user interrupt frames, `exit`/fault
  termination, immediate handoff to idle, per-thread TTBR0/CR3 and TSS
  RSP0/ESP0, arm32 SVC→USR trampoline with banked USR context save/restore, real
  top-guard-page fault tests, invalid-user-pointer rejection on `write`, a
  two-root multi-task isolation test, an ordered user-timer preemption test, and
  a target-page TLB-shootdown fault test, an eight-task stress test, and
  host-tested CpuId/PendingIpis IPI and atomic RefCount foundations.
- M2.4 scheduler and timer on all four targets: fixed-capacity priority +
  round-robin policy in `capax-kernel-core` with 17 host tests, trap-frame
  context switching, IRQ-safe locks/console, PIT/PIC on x86, GICv2 plus generic
  physical timer on ARM, and feature-gated `sched-smoke` images. See
  [ADR-0012](docs/adr/0012-threads-scheduler-timer.md).
- M2.3 all four user-mode slices (feature-gated): private PML4/PAE/arm64-L0/
  arm32-L1 roots, 1 GiB user windows with guard pages, ring-3/EL0/USR entry,
  `write` and `exit` syscalls, user-pointer validation, and a handled read-only
  data fault. x86 uses GDT/TSS/IDT and `int 0x80`; arm64 uses VBAR_EL1, EL0
  `eret`, `svc #0`, and FP/SIMD preservation; arm32 uses VBAR, a banked
  SVC/ABT entry path, and `svc #0`. The 32-bit kernel direct map stops below
  3 GiB and 3-4 GiB physical frames are reserved. See
  [ADR-0011](docs/adr/0011-user-address-space.md).
- QEMU runner/smoke harness in `tools/qemu.py`; Makefile and CI skeleton.

At M2.5 the following were not yet implemented (they were delivered by M3/M4a/M4b.2): a general init/ELF loader, user-task scheduling/fault-to-task-exit, kernel objects/capabilities, a general interrupt framework, drivers, filesystems, framebuffer and SMP. Still not implemented in the current tree: full POSIX process/signal/thread support, network servers/DNS/HTTP, a multi-window/draggable window manager, the wider libc/C++ toolchain, the H618 audio codec and H618 physical board support.

## Direction

- **Security and performance are gates** from M2 onward (W^X, isolation, fault
  containment; measured IPC/copy/context-switch costs). M2.2 replaces the M1
  bootstrap maps with kernel W^X; M2.3 has user-mode slices on all four targets
  with per-process page tables and handled permission faults; M2.4 adds the
  scheduler and timer preemption on all four targets. Guard-page fault tests
  and scheduler-driven user-task termination are next. See
  [ADR-0005](docs/adr/0005-performance-and-security.md),
  [ADR-0010](docs/adr/0010-kernel-wx-and-direct-map.md),
  [ADR-0011](docs/adr/0011-user-address-space.md),
  [ADR-0012](docs/adr/0012-threads-scheduler-timer.md), the accepted
  [ADR-0013](docs/adr/0013-thread-identity-and-handles.md) for M3 handle and
  capability constraints,
  [ADR-0014](docs/adr/0014-reference-target-and-validation-order.md) for the
  arm64 reference target and validation order, and
  [ADR-0015](docs/adr/0015-native-ipc.md) for the native IPC message/object
  model,
  [ADR-0016](docs/adr/0016-native-syscall-and-process-wiring.md) for the
  process/capability syscall wiring and handle-layout correction,
  [ADR-0017](docs/adr/0017-user-pointer-ipc-syscalls.md) for the user-pointer
  IPC syscall ABI and arm64 EL0 smoke,
  [ADR-0018](docs/adr/0018-static-elf-initrd.md) for the static ELF init,
  arm64 initrd handoff, and user image layout,
  [ADR-0019](docs/adr/0019-user-address-space-teardown.md) for user
  address-space teardown and its VM self-test,
  [ADR-0020](docs/adr/0020-initrd-processes-spawn-wait.md) for the initrd
  archive, process objects, and spawn/wait,
  [ADR-0021](docs/adr/0021-console-runtime-shell.md) for the native runtime,
  console service, and serial shell,
  [ADR-0022](docs/adr/0022-exec.md) for in-place exec,
  [ADR-0023](docs/adr/0023-shared-memory.md) for shared-memory objects and
  mappings,
  [ADR-0024](docs/adr/0024-blocking-ipc.md) for blocking endpoint/notification/
  process waits,
  [ADR-0025](docs/adr/0025-cpu-topology-smp-smoke.md) for CPU topology
  discovery and the SMP smoke matrix,
  [ADR-0026](docs/adr/0026-percpu-ap-bringup.md) for per-CPU online state and
  arm64 AP bring-up,
  [ADR-0027](docs/adr/0027-percpu-ap-timers.md) for per-CPU AP timer
  interrupts and the shared GIC/timer path,
  [ADR-0028](docs/adr/0028-percpu-scheduler.md) for the per-CPU scheduler and
  current-thread state,
  [ADR-0029](docs/adr/0029-reschedule-ipi.md) for the reschedule IPI and
  idle-target wakeup,
  [ADR-0030](docs/adr/0030-x86_64-ap-bringup.md) for the x86_64 INIT/SIPI AP
  bring-up,
  [ADR-0031](docs/adr/0031-x86_64-percpu-timer-scheduler.md) for the x86_64
  LAPIC timer, IPI, and per-CPU scheduler,
  [ADR-0032](docs/adr/0032-32bit-ap-bringup.md) for arm32/x86_32 AP
  bring-up,
  [ADR-0033](docs/adr/0033-32bit-percpu-scheduler.md) for 32-bit per-CPU
  timers, scheduling, and IPIs,
  [ADR-0034](docs/adr/0034-cross-core-tlb-shootdown.md) for cross-core TLB
  shootdown,
  [ADR-0035](docs/adr/0035-arm32-percpu-irq-stacks.md) for arm32 per-CPU IRQ
  stacks,
  [ADR-0036](docs/adr/0036-cross-core-ipc-wakeup-locking.md) for cross-core
  notification wakeup and locking,
  [ADR-0037](docs/adr/0037-per-ap-x86-tss-and-user-mode.md) for per-AP x86 TSS
  and multi-CPU user mode,
  [ADR-0038](docs/adr/0038-parallel-loader-exec-exit-stress.md) for parallel
  loader/exec/exit stress,
  [ADR-0039](docs/adr/0039-cross-target-blocking-ipc.md) for cross-target
  blocking IPC,
  [ADR-0040](docs/adr/0040-cross-core-irq-tlb-stress.md) for the repeated
  IRQ/TLB stress,
  [ADR-0041](docs/adr/0041-m3.5-gate-review.md) for the initial gate closure,
  [ADR-0042](docs/adr/0042-reopen-m3.5-for-lock-split.md) for the M3.5
  reopening, [ADR-0043](docs/adr/0043-scheduler-lock-split.md) for the scheduler
  lock split, [ADR-0044](docs/adr/0044-process-capability-object-lock-split.md)
  for the process/capability/object lock split,
  [ADR-0045](docs/adr/0045-gicv2-sgi-source-cpuid-mask.md) for the
  multi-initiator TLB fix, and
  [ADR-0046](docs/adr/0046-reopened-gate-review.md) for the reopened gate
  closure.
- **Device abstraction** is capability-native, not a Linux clone: a resource
  graph plus per-driver capability bundles and async user-space driver
  lifecycle, with a small arch/platform seam for future boards. See
  [ADR-0006](docs/adr/0006-hardware-abstraction-and-board-roadmap.md).
- **Compatibility** is source-level, not a Linux binary ABI: optional POSIX,
  libc, LLVM C/C++ runtime and toolchain files to recompile open-source
  projects; native Rust stays primary. See
  [ADR-0007](docs/adr/0007-source-compatibility.md).
- **Reference target and portability:** arm64 QEMU virt is the M3/M4a reference
  target; x86_64 is the second target for PCI/APIC/ACPI, arm32 is the first
  board track, and x86_32 is last. All four targets continue to compile and
  boot-smoke in CI, and feature skips are explicit and visible. See
  [ADR-0014](docs/adr/0014-reference-target-and-validation-order.md).
- **User-space modules and the first visible shell:** device code and typed class
  interfaces are separate (`Block`, `Display`, `Input`, `Terminal`, `Net`, `Fs`);
  drivers and class services may be co-located. The first text shell lands with
  M3, followed by a full-screen framebuffer terminal shell in M4a; no compositor
  or window manager yet. See [ADR-0008](docs/adr/0008-userspace-modules-and-visual-stack.md).
- **SMP:** all target families are multicore, so M2/M3 are SMP-ready from the
  start and active 2-4 vCPU operation is a gate after M3 (M3.5) before M4. See
  [ADR-0009](docs/adr/0009-smp.md).
- **Hardware:** QEMU first. QEMU 9.2 already models i.MX6UL (`mcimx6ul-evk`) and
  Orange Pi PC (Allwinner H3) as board-like ARMv7 targets; real boards, TV
  boxes, phones/tablets, ARMv6 and ARMv9 are later board/ISA work. The Apple
  Silicon M1 Mac used for development is a host, not a bare-metal target; capax
  does not replace macOS or dual-boot.

## Repository layout

```text
crates/abi/          architecture-independent ABI and BootInfo
crates/kernel/       microkernel (arch modules + boot parsers + common boot)
crates/kernel-core/  host-testable kernel logic (frame allocator, sync primitives)
targets/             custom target JSON specs and linker scripts
tools/               sysroot builder, QEMU runner, smoke/metrics helpers
vendor/compiler_builtins/  pinned compiler support crate source
vendor/fatfs/            standard FAT32 driver used by the FS service
vendor/core_io/           no_std IO traits for fatfs
docs/                architecture, plan, status, metrics, ADRs, provenance
Makefile             build/run/test/CI entry points
```

## Documentation

- [Architecture](docs/architecture.md)
- [Plan](docs/plan.md)
- [M2 plan](docs/m2-plan.md)
- [M3 plan](docs/m3-plan.md)
- [Status](docs/status.md)
- [Locking inventory](docs/locking.md)
- [Metrics](docs/metrics.md)
- [POSIX profile (planning skeleton; not implemented)](docs/posix-profile.md)
- [Driver porting guide (design skeleton for M4)](docs/porting-drivers.md)
- [Provenance and licenses](docs/provenance.md)
- ADRs: [native-first](docs/adr/0001-native-first.md), [boot handoff](docs/adr/0002-boot-handoff.md), [toolchain](docs/adr/0003-rust-toolchain.md), [BootInfo](docs/adr/0004-bootinfo.md), [performance/security](docs/adr/0005-performance-and-security.md), [hardware abstraction](docs/adr/0006-hardware-abstraction-and-board-roadmap.md), [source compatibility](docs/adr/0007-source-compatibility.md), [user-space modules](docs/adr/0008-userspace-modules-and-visual-stack.md), [SMP gate](docs/adr/0009-smp.md), [kernel W^X/direct map](docs/adr/0010-kernel-wx-and-direct-map.md), [user address space](docs/adr/0011-user-address-space.md), [threads/scheduler/timer](docs/adr/0012-threads-scheduler-timer.md), [handles/capabilities](docs/adr/0013-thread-identity-and-handles.md), [reference target](docs/adr/0014-reference-target-and-validation-order.md), [native IPC](docs/adr/0015-native-ipc.md), [native syscalls/processes](docs/adr/0016-native-syscall-and-process-wiring.md), [user-pointer IPC](docs/adr/0017-user-pointer-ipc-syscalls.md), [static ELF/initrd](docs/adr/0018-static-elf-initrd.md), [address-space teardown](docs/adr/0019-user-address-space-teardown.md), [initrd/process/spawn](docs/adr/0020-initrd-processes-spawn-wait.md), [console/runtime/shell](docs/adr/0021-console-runtime-shell.md), [exec](docs/adr/0022-exec.md), [shared memory](docs/adr/0023-shared-memory.md), [blocking IPC](docs/adr/0024-blocking-ipc.md), [CPU topology](docs/adr/0025-cpu-topology-smp-smoke.md), [AP bring-up](docs/adr/0026-percpu-ap-bringup.md), [AP timers](docs/adr/0027-percpu-ap-timers.md), [per-CPU scheduler](docs/adr/0028-percpu-scheduler.md), [reschedule IPI](docs/adr/0029-reschedule-ipi.md), [x86_64 AP bring-up](docs/adr/0030-x86_64-ap-bringup.md), [x86_64 per-CPU timer/scheduler](docs/adr/0031-x86_64-percpu-timer-scheduler.md), [32-bit AP bring-up](docs/adr/0032-32bit-ap-bringup.md), [32-bit per-CPU scheduler](docs/adr/0033-32bit-percpu-scheduler.md), [cross-core TLB shootdown](docs/adr/0034-cross-core-tlb-shootdown.md), [arm32 IRQ stacks](docs/adr/0035-arm32-percpu-irq-stacks.md), [cross-core IPC/locking](docs/adr/0036-cross-core-ipc-wakeup-locking.md), [per-AP TSS/user mode](docs/adr/0037-per-ap-x86-tss-and-user-mode.md), [parallel loader/exec/exit](docs/adr/0038-parallel-loader-exec-exit-stress.md), [cross-target blocking IPC](docs/adr/0039-cross-target-blocking-ipc.md), [IRQ/TLB stress](docs/adr/0040-cross-core-irq-tlb-stress.md), [M3.5 gate review](docs/adr/0041-m3.5-gate-review.md), [M3.5 reopening](docs/adr/0042-reopen-m3.5-for-lock-split.md), [scheduler lock split](docs/adr/0043-scheduler-lock-split.md), [process/capability/object lock split](docs/adr/0044-process-capability-object-lock-split.md), [multi-initiator TLB fix](docs/adr/0045-gicv2-sgi-source-cpuid-mask.md), [reopened gate review](docs/adr/0046-reopened-gate-review.md), [M4a boot handoff and device discovery](docs/adr/0047-m4a-boot-handoff-and-virtio-mmio-discovery.md), [endpoint capability transport](docs/adr/0048-endpoint-capability-transport.md), [boot stack headroom](docs/adr/0049-boot-stack-headroom.md), [device directory and MMIO capability](docs/adr/0050-device-directory-and-mmio-capability.md), [DMA and surface buffers](docs/adr/0051-dma-and-surface-buffers.md), [per-device IRQ delivery](docs/adr/0052-per-device-irq-delivery.md), [VirtIO MMIO and display](docs/adr/0053-virtio-mmio-virtio-gpu-display.md), [virtio-input and input service](docs/adr/0054-virtio-input-and-input-service.md), [terminal service, surface sharing and visual shell](docs/adr/0055-terminal-service-surface-sharing-and-visual-shell.md), [x86_64 user boot and virtio-pci](docs/adr/0056-x86_64-virtio-pci-and-user-boot.md), [M4a acceptance review](docs/adr/0057-m4a-acceptance-review.md), [x86_64 PCI INTx/PIC completion](docs/adr/0058-x86_64-pci-intx-pic-completion.md), [separate device-manager service](docs/adr/0059-separate-device-manager-service.md), [terminal scrollback and QMP Shift](docs/adr/0060-terminal-scrollback-and-qmp-shift.md), [x86_64 native exec and exec-smoke](docs/adr/0061-x86_64-native-exec-and-smoke.md), [Allwinner H3 QEMU board boot](docs/adr/0062-allwinner-h3-qemu-board-boot.md), [Orange Pi Zero 3 H618 target and QEMU-first path](docs/adr/0063-target-orange-pi-zero-3-h618-and-qemu-first.md), [M4b.1 virtio-blk block-service probe](docs/adr/0064-m4b1-virtio-blk-block-service-probe.md), [four bootstrap caps and unidirectional service channels](docs/adr/0065-four-bootstrap-caps-and-unidirectional-service-channels.md), [M4b.2 CAPAXFS persistent filesystem and graphical shell](docs/adr/0066-m4b2-capaxfs-and-graphical-shell-demo.md), [M4c.1 virtio-net ARP/ICMP](docs/adr/0067-m4c1-virtio-net-arp-icmp.md), [M4d.1 virtio-snd playback](docs/adr/0068-m4d1-virtio-snd-playback.md), [M4e.1 desktop shell on QEMU](docs/adr/0069-m4e1-desktop-shell-on-qemu.md), [H618 early-boot platform, DTB and U-Boot handoff](docs/adr/0070-h618-early-boot-platform.md), [H618 U-Boot/SPL/ATF firmware build](docs/adr/0071-h618-firmware-build.md), [H618 SD image and FAT16 layout](docs/adr/0072-h618-sd-image.md), [H618 serial-initrd boot variant](docs/adr/0073-h618-serial-initrd.md), [M4e.2 desktop pointer and launchers](docs/adr/0074-m4e2-desktop-pointer-and-launchers.md), [POSIX base architecture](docs/adr/0075-posix-base-architecture.md), [CAPAXFS v2 hierarchical filesystem](docs/adr/0076-capaxfs-v2-hierarchical.md), [POSIX-style file descriptors](docs/adr/0077-posix-file-descriptors.md), [C toolchain and minimal libc](docs/adr/0078-c-toolchain-and-minimal-libc.md), [C file I/O over native FS](docs/adr/0079-c-file-io-over-native-fs.md), [POSIX personality/VFS service](docs/adr/0080-posix-personality-service.md), [POSIX cwd and directory operations](docs/adr/0081-posix-cwd-and-directory-operations.md), [minimal C POSIX shell](docs/adr/0082-minimal-posix-shell.md), [`spawn_caps` and C argv](docs/adr/0083-spawn-caps-and-argv.md), [arm64 fork mechanism](docs/adr/0084-arm64-fork-mechanism.md), [multicall base utilities](docs/adr/0085-multicall-base-utilities.md), [native PIDs and full capability inheritance](docs/adr/0086-native-pids-full-capability-inheritance.md), [`execv` with argv](docs/adr/0087-execv-with-argv.md), [per-PID POSIX client state](docs/adr/0088-per-pid-posix-client-state.md), [per-client POSIX reply endpoints](docs/adr/0089-per-client-posix-reply-endpoints.md), [H618 reduced initrd](docs/adr/0090-h618-trimmed-initrd.md), [CoW fork and special mapping inheritance](docs/adr/0091-cow-fork-and-special-mapping-inheritance.md), [graphical POSIX shell access](docs/adr/0092-graphical-posix-shell-access.md), [Capax rename/standard FS/POSIX UI](docs/adr/0093-capax-rename-standard-fs-and-posix-ui.md), [standard FAT32](docs/adr/0094-fat32-filesystem-backend.md), [H618 512 KiB initrd](docs/adr/0095-h618-serial-initrd-512k.md), [FAT32 LFN](docs/adr/0096-fat32-long-file-names.md), [Rust 1.80](docs/adr/0097-rust-180-for-ext4.md), [standard ext4](docs/adr/0098-ext4-filesystem-backend.md), [smoltcp/sockets](docs/adr/0099-smoltcp-network-and-posix-sockets.md), [sleep and POSIX timers](docs/adr/0100-kernel-sleep-and-posix-timers.md), [POSIX ownership/security/optionality](docs/adr/0101-posix-ownership-security-and-optionality.md), [generic kernel mechanisms](docs/adr/0102-generic-kernel-mechanisms.md), [counter and performance harness](docs/adr/0103-high-resolution-counter-and-performance-harness.md), [process-handle delegation and POSIX process server](docs/adr/0104-process-handle-delegation-and-posix-process-server.md), [generic thread upcall](docs/adr/0105-generic-thread-upcall.md), [self process capability and POSIX signal mapping](docs/adr/0106-posix-signals-and-self-process-capability.md), [per-process stdio descriptor mapping](docs/adr/0107-per-process-stdio-descriptor-mapping.md), [POSIX pipes and shell pipelines](docs/adr/0108-posix-pipes-and-shell-pipelines.md)

## License

New project code is licensed under **MIT OR Apache-2.0**; see
[LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). Vendored
components and their upstream licenses are listed in
[docs/provenance.md](docs/provenance.md).
