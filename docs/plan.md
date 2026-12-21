# capax plan

Status: M0, M1, M2, and the M3 objective list are implemented and verified;
M3.5 SMP gate is CLOSED GREEN per ADR-0046 (all M3.5 increments plus the reopened M3.5h scheduler split, M3.5i process/capability/object split, and M3.5j multi-initiator TLB hardening complete; M4a is complete: M4a.1 boot/resource discovery, M4a.2 endpoint capability transport, M4a.3a device directory/capabilities/MMIO, M4a.3b1 DMA/surface buffers, M4a.3b2 per-device GIC IRQ delivery, M4a.4 modern VirtIO/display service, M4a.5 virtio-input/input service, M4a.6 terminal/visual shell, and M4a.7 x86_64 user boot/virtio-pci/visual port complete; M4a accepted by ADR-0057; post-acceptance remediation: x86_64 PCI INTx/PIC, separate device-manager service, terminal scrollback/QMP Shift, x86_64 exec-smoke complete (ADR-0058..0061)); current board target Orange Pi Zero 3 / H618 64-bit (ADR-0063); QEMU arm64 virt pre-hardware path; M4b.2 complete on arm64 virt with block service, persistent CAPAXFS and graphical shell (ADR-0064..0066); M4c.1 virtio-net ARP/ICMP service complete (ADR-0067); M4d.1 virtio-snd playback service complete (ADR-0068); M4e.1 QEMU desktop shell complete (ADR-0069); H618 early-boot kernel/DTB/boot script build-checked (ADR-0070) and optional U-Boot/SPL/ATF firmware built (ADR-0071), and serial-initrd/SD variants built (ADR-0072/0073; no physical boot/flash yet). M3 increments:
(M3.0 native ABI/capability model, M3.1a global object table, M3.1b1 blocking/wait queues, M3.1b2a thread table/run-queue split, M3.1b2b generation/stack reclaim, M3.2a native IPC/capability-space models, M3.2b kernel process/capability syscalls, M3.2c1 kernel endpoint/notification operations, M3.2c2 user-pointer IPC/arm64 smoke, M3.3a static ELF init/arm64 initrd, M3.3b1 address-space teardown, M3.3b2a initrd/process/spawn/wait, M3.3b2b exec, M3.3b3/M3.4a runtime/console service/serial shell, M3.2c3a shared-memory mappings, and M3.2c3b blocking waits complete; M3 objective list complete). M2 increments A-E are complete on
all four targets, including user-task termination, guard-page/pointer tests,
multi-task address-space isolation, user-mode timer preemption, local TLB
shootdown, stress coverage, and the SMP/IPI/refcount foundations. See
`docs/m3-plan.md` and `docs/m35-plan.md` for the current increment plan. Later milestones are
directional and are refined only after the previous one is verified.
Security and measured performance are gating priorities from M2 onward
(ADR-0005). The hardware abstraction/board direction is ADR-0006 and the
source-compatible open-source porting track is ADR-0007. User-space module
layering/visual-first ordering is ADR-0008; the multicore design and the M3.5
SMP gate are ADR-0009; kernel W^X and direct-map policy are ADR-0010; the user
virtual layout, guard pages, and first syscall ABI are ADR-0011. ADR-0012 is
the M2.4 scheduler/timer model; ADR-0014 makes arm64 QEMU virt the reference
target for M3/M4a, with validation order arm64 → x86_64 → arm32 → x86_32.

## Working rules

1. Make the smallest change that proves the next thing.
2. Build, boot, and record evidence before calling anything done.
3. Keep all four architectures bootable after M1.
4. Prefer deleting code to adding a layer.
5. Update `docs/status.md`, `docs/metrics.md`, and relevant ADRs at each
   milestone.
6. If scope grows, cut features rather than weakening isolation, portability, or
   the native-first boundary.

## M0 - repository skeleton and tooling

Deliverables:

- Repository layout, license, README, ignored build artifacts.
- Pinned/validated Rust environment recorded in `rust-toolchain.toml` and docs.
- Custom target specifications and linker scripts in `targets/`.
- One Cargo workspace with `crates/abi` and `crates/kernel`.
- Makefile targets for building, running, smoke-testing, and cleaning.
- QEMU runner and Python smoke harness with timeouts and non-zero failures.
- CI skeleton that builds all four targets and runs smoke tests.
- Initial architecture, plan, status, metrics, and ADR documents.

Acceptance:

- `make build` produces four ELF kernel images.
- `make smoke` runs four headless QEMU tests.
- `make ci` includes formatting/host checks, clippy, builds, smoke tests, the
  panic-handler smoke tests, and the kernel size check.
- Toolchain and vendored-crate provenance are documented.

The project now uses Rust 1.80.0 with `rust-src` and no prebuilt bare-metal
targets (ADR-0097), which unblocks `ext4_rs`; ADR-0098 adds the ext4 backend.
`tools/build-sysroot.sh` compiles `core` from rust-src and the small vendored
`compiler_builtins` crate per target; normal Cargo builds use that sysroot
offline with `--sysroot`. `RUSTC_BOOTSTRAP=1` enables the custom-target and
unstable-feature bootstrap. No large rlib sysroot is committed. See ADR-0003.

Installation/boot evidence as of the M1 result:

- `make build` -> four images under `out/`.
- `make smoke` -> x86_32, x86_64, arm32, arm64 reach `capax: boot OK` with
  positive memory regions in tens of milliseconds (see docs/metrics.md).
- `make smoke-panic` -> all four print the shared panic marker and halt.

## M1 - serial boot on all four targets

Target:

- A clear, deterministic banner and normalized boot summary on serial from
  x86_32, x86_64, arm32, and arm64 in headless QEMU.
- Panic handler that prints a marker and halts.
- Smoke tests that fail on timeout or missing markers.

Implementation plan:

1. x86_32: Multiboot2-capable image with a Multiboot1 header for QEMU direct
   boot; 32-bit entry, stack, call into Rust, parse the boot information.
2. x86_64: Multiboot2 header plus PVH ELF note; 32-bit entry sets up identity
   page tables, enters long mode, and calls into Rust; parse Multiboot2/PVH boot
   data.
3. arm32: ELF entry at the QEMU virt load address (0x40200000, leaving the DTB
   at the 0x40000000 RAM base), stack and BSS setup, save/fallback the DTB
   pointer, call into Rust, parse the FDT.
4. arm64: ELF entry at the QEMU virt load address (0x40200000), enable FP/SIMD,
   stack and BSS setup, save/fallback the DTB pointer, call into Rust, parse
   the FDT.
5. Common Rust core: UART output, panic handler, BootInfo construction, and a
   short boot summary (architecture, protocol, memory map, command line, DTB,
   modules).
6. Tests: host tests for the architecture-independent data model and parsers
   where practical; QEMU smoke tests assert the four banners and boot metadata.
7. Documentation: update status, metrics, and ADRs with exact commands and
   observed output; record gaps explicitly.

Acceptance checks:

- `make build` succeeds for all four target JSONs.
- For each target, an ELF image exists and is stripped.
- `make smoke-x86_32`, `make smoke-x86_64`, `make smoke-arm32`, and
  `make smoke-arm64` exit 0 and print the expected architecture banner.
- A deliberately failing expectation causes a non-zero exit (timeout path
  tested).
- The QEMU serial output contains the normalized boot summary with at least one
  usable memory region and the boot protocol.
- Panic handler output is present in the image and a panic-smoke feature build
  exercises it without affecting the normal images.

Explicit non-goals for M1:

- No user mode, syscalls, capabilities, IPC, scheduler, interrupts, or drivers.
- No filesystem, network, display console, or POSIX layer.
- No W^X, guard pages, or page-table hardening claims. M2 owns those.
- No SMP, audio, real hardware, UEFI, or dynamic linking.
- Multiboot2 is implemented in both x86 kernels and appears in the shared boot
  path, but local QEMU direct boot cannot exercise it. QEMU smoke tests use
  Multiboot1 (x86_32) and PVH (x86_64). Obtaining a reproducible Multiboot2
  loader for CI is a follow-up; it does not change the kernel interface.
- The Apple Silicon host is not a bare-metal target; no dual boot or macOS
  replacement is attempted. QEMU is the execution environment.

## Milestones after M1

### M2 - kernel core and security boundary (in progress)

See `docs/m2-plan.md` for the increment plan and current progress. Physical and
virtual memory, W^X, guard pages, per-process address spaces and
bootstrap kernel mappings replaced, threads, scheduler, timer, minimal syscalls,
a user-mode process, and isolation/fault tests. The implementation must already
be SMP-ready per ADR-0009: per-CPU-shaped state, locking/atomic rules, IPI and
TLB-shootdown interfaces, and capability refcounts, even though only the boot
CPU runs user tasks. Acceptance: faulting user task dies without affecting the
kernel or another task, the M1 identity/MMU-off bootstrap is no longer the
normal address-space model, and no UP-only global design blocks the M3.5 gate.

### M3 - capabilities, IPC, init, first text shell

Develop the first vertical slice on the **arm64 QEMU virt reference target**
(ADR-0014). Capabilities, endpoints, notifications, shared memory, async executor, init
server, spawn/exec from initrd, IPC tests and benchmarks, and server
crash/restart. As the first user-visible slice, add a minimal manifest-driven
(single-device) console service and a native text shell over it; no POSIX and no
graphics. Acceptance: latency/context-switch numbers recorded and checked
against the ADR-0005 baseline; init restarts a deliberately crashing task; the
native shell prints a prompt, runs built-ins, and spawns a child process. The
console service is a deliberate early slice of the M4 driver work.

### M3.5 - SMP gate (after M3, before M4)

Turn the SMP-ready structures into real multicore operation (ADR-0009). All
four targets boot and run with at least 2, preferably 4, QEMU vCPUs; secondary
cores start via PSCI/APIC; per-CPU scheduler/timer, cross-core IPC and wakeups,
TLB shootdown, capability refcounts, and the locking discipline pass stress
tests (parallel fork/exec/exit, mmap/munmap, IRQ storms, service restarts).
Acceptance: all of that is green; `-smp 1` continues to pass. No permanent big
kernel lock. This gate is mandatory before M4 device-service work.

### M4 - user-space devices and visual stack

#### M4a - visual stack (first priority)

First validate on arm64 QEMU virt with virtio-mmio device-tree discovery
(ADR-0014), then port to x86_64. Device manager/resource graph, VirtIO transport, `virtio-gpu` 2D,
`virtio-input`, display service, input service, terminal service, and a native
shell in a full-screen terminal (ADR-0008). Software 8x16/bitmap glyphs only;
one full-screen surface; keyboard only. No compositor, window manager, FreeType,
GPU acceleration, audio, storage, network, or POSIX. Acceptance: QEMU with the
display/input devices shows a terminal prompt on a framebuffer, typed input
reaches the shell, commands run, and the test harness verifies rendering/input
headlessly (QMP screendump/key injection) as well as in a visible QEMU window.
Only display/input/terminal services may touch the raw framebuffer or keyboard;
the shell gets a terminal handle.

Status (2026-12-18): M4a.1, M4a.2, M4a.3a, M4a.3b1, M4a.3b2, M4a.4, and M4a.5
are complete - QEMU's real arm64 DTB is retained, `BootInfo` records the 32
virtio-mmio transports, endpoints carry one capability per message, a user-space
device manager claims devices and maps their MMIO while finding VirtIO
GPU/input, a 300-page surface plus DMA queues can be created, mapped, and
physically addressed, a claimed Device can wait on its GIC SPI without the
kernel acking the device, a separate display service owns the GPU and scans
out a QMP-verified 640x480 test pattern, and a separate input service owns the
keyboard and delivers raw QMP-injected key events. The terminal/visual shell
follows. See [docs/m4a-plan.md](m4a-plan.md).

#### M4b - storage

`virtio-blk`, async block service with shared/DMA buffers, a native filesystem
service (ramfs first, then a persistent native filesystem), and a handle-based
native file API. Paths, permissions, hard links/symlinks, POSIX VFS semantics
and `stat` belong above this in the compatibility layer. Acceptance: files can
be written, listed, read, and survive reboot using QEMU's block image.
**M4b.2 status:** virtio-blk sector I/O, a separate CAPAXFS v1 filesystem service,
a shared-page capability data path, four bootstrap caps with request/reply
endpoints, and graphical-shell `ls`/`cat`/`save`/`rm` are complete on QEMU
arm64 virt; save+screenshot+reboot persistence is verified. A handle-based
general file API, directories, permissions, allocator, fsck/journaling and
x86_64 block/fs remain future work (ADR-0065/0066).

#### M4c - network

`virtio-net`, packet-queue service, network stack service using smoltcp, and
native endpoint/queue APIs. Acceptance: DHCP, ICMP (ping), UDP, TCP, DNS, and a
minimal HTTP GET demo over QEMU user-mode networking on all targets.
**M4c status:** a separate arm64 virtio-net service now runs smoltcp with DHCP;
the POSIX service exposes TCP/UDP client sockets `socket/connect/send/recv`
(ADR-0099; ADR-0067 was the device-path self-test). DNS, HTTP client, UDP
POSIX smoke and server/listen/accept remain next; process/signal semantics and
POSIX-first UI are the other open POSIX work. Monotonic POSIX clocks and
`nanosleep` are now available through the kernel sleep-until mechanism
(ADR-0100). Ownership/security and generic-kernel-mechanism targets are recorded
in ADR-0101/0102; the next POSIX step is the authoritative process server after
the ownership/performance baseline, followed by generic upcall and signals.

#### M4d - audio

A user-space audio service over virtio-snd; capture/mixer/volume and real
samples come later. **M4d.1 status:** stream 0 S16/48 kHz stereo playback with
sixteen 440 Hz periods is verified on QEMU arm64 virt (ADR-0068). The audio API,
capture, x86_64 audio smoke and H618 audio codec/I2S/DMA remain.

#### M4e - desktop shell on QEMU

A user-visible desktop front-end over the display/input/terminal stack.
**M4e.1/M4e.2 status:** a 640x480 desktop with panel, launcher icons, taskbar,
64x20 terminal window, opt-in mouse pointer and clickable Terminal/Files/System
launchers runs on QEMU arm64 virt; the normal 80x30 terminal remains for
existing tests (ADR-0069, ADR-0074). Window drag/maximize, multiple windows and
a compositor remain future work.

### POSIX base (current objective, ADR-0075)

CAPAXFS v2, service-local POSIX fds, a first C toolchain (`capax-cc`, crt0,
minimal libc), C file I/O over the native FS protocol and a separate POSIX
personality/VFS service mediating fds and console input are implemented
(ADR-0076 through ADR-0080), with per-active-process cwd/chdir and directory
operations added in ADR-0081. A multi-process POSIX personality,
fork/exec/signals, C stat/fstat, readdir, broader libc/stdio and standalone
utilities are next. A minimal C shell with builtins exists (ADR-0082), argv is now passed through
a fifth bootstrap capability (ADR-0083), an arm64 native fork mechanism exists
(ADR-0084), a multicall utility image provides external commands (ADR-0085), child
capabilities are fully inherited and native PIDs are exposed to C
(ADR-0086), C `execv` replaces an image with initrd argv (ADR-0087), POSIX fd/cwd state is
per-PID with lazy parent cloning (ADR-0088), clients register per-client reply
endpoints (ADR-0089), H618 uses a reduced initrd (ADR-0090), fork has CoW and
special-mapping inheritance (ADR-0091), the graphical terminal exposes a POSIX
shell entry point (ADR-0092), the project is renamed Capax, FAT32 and ext4 are implemented with LFN names and POSIX paths up to 255 bytes; next is the POSIX-first UI/userland (ADR-0093/0094/0098); the H618 serial initrd region is 512 KiB (ADR-0095); FAT32 LFN names and POSIX paths up to 255 bytes are supported via chunked IPC (ADR-0096); POSIX CWD/getcwd are 255 bytes, and the working status
matrix is docs/posix-conformance.md.

### M5 - native services and demos

Complete and integrate the native service set (console, display/input/terminal,
filesystem, network, native shell) and end-to-end native demos on all four
targets. Harden restart/backpressure/error paths and extend metrics. Acceptance:
all native-only tests pass without the POSIX layer, including the persistent
file demo, ping, HTTP GET, and the graphical terminal shell. Audio has a
virtio-snd playback self-test; an audio API and real sample playback remain.

### M6 - POSIX core

C library/headers, `capax-cc`, personality/process server, file descriptor and
VFS front end, fork/exec/wait, signals, mmap, pipes, pthreads, and POSIX sockets.
Acceptance: C test programs and a POSIX shell script run under QEMU.

### M7 - POSIX conformance

Burn down failures against the declared profile and test suites; real utilities,
shell scripts, and process/signal/fd/socket edge cases. Acceptance: declared
suite and profile matrix pass on all supported targets, with skips reported.

### M8 - stretch and release

Audio codec/API depth, extra drivers, IOMMU, per-CPU/hardware-specific SMP
scaling, affinity and heterogeneous-core policies, real hardware, hardening,
and final footprint/performance work. Acceptance: release checklist, CI, docs, and metrics
are up to date.

## Post-MVP / deferred tracks

- **Board support (ADR-0006):** after the QEMU base, bring up board-like QEMU
  machines (`mcimx6ul-evk`, `orangepi-pc`) and then real U-Boot/DT boards.
  H3/Orange Pi PC QEMU serial boot is a completed arm32 board-like test
  (ADR-0062), not the current target. The current target is Orange Pi Zero 3 /
  H618 64-bit (ADR-0063); QEMU arm64 virt is the pre-hardware path, and H618
  physical drivers/storage/network/audio remain. M4b.2 filesystem and graphical
  shell, M4c.1 virtio-net ARP/ICMP, M4d.1 virtio-snd playback and M4e.1 desktop
  shell are complete on arm64 virt; the H618 early-boot kernel/DTB/boot-script
  scaffold is build-checked and the optional mainline U-Boot/SPL/ATF firmware is
  built, a 64 MiB H618 SD image is assembled/mount-checked, and a serial-initrd
  variant is build-checked. Network API/protocols, mouse/window UX, H618
  flashing/UART validation and H618 peripheral drivers/audio codec are next.
  ARMv6
  is a new target; ARMv9 remains the arm64 target with feature detection.
  Android phones/tablets and TV boxes require SoC/boot-chain support and are
  exploratory.
- **Source compatibility (ADR-0007):** an optional POSIX layer and
  C/C++/LLVM toolchain to recompile large open-source projects with small
  patches. Native Rust remains primary; no Linux binary ABI. GUI/browser reuse
  needs a display/windowing strategy and is far beyond the MVP.
- **Framebuffer visibility:** M1 has serial only. The first visual target is
  the M4a full-screen terminal shell after user mode, init/IPC, and the M3.5
  SMP gate; the kernel does not gain a video driver to make the screen light up
  early.
- **No device coverage race:** display/input, storage, and network are taken in
  that order for the first visible shell; the broader device set and boards are
  done only behind the class interfaces and platform seam.

## Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| Old, locally installed Rust lacks cross cores | Compile core and alloc from installed rust-src and vendored compiler_builtins into `target/sysroot`; no network at build time; validate version in CI. |
| QEMU lacks Multiboot2 direct load | Dual-protocol x86 kernels; QEMU uses Multiboot1/PVH; MB2 remains the primary bootloader path. |
| QEMU ARM ELF boot has no DTB register | Link above the DTB hole and use the QEMU-virt platform fallback; real bootloaders pass r2/x0. |
| Board/device-model scope creep | Keep M4 resource-graph/device-manager work simple, start with QEMU virt, add boards only behind the platform seam, and do not copy Linux's driver core. |
| SMP retrofit becomes invasive | Make M2/M3 structures SMP-ready (ADR-0009) and enforce the M3.5 SMP gate before M4. |
| Visual stack expands into a desktop | M4a is one full-screen terminal; no compositor/window manager/GPU acceleration/FreeType. |
| Too many service hops hurt IPC | Keep class interfaces mandatory but allow driver/service co-location; add process boundaries only for isolation or measured scalability. |
| 32-bit and ARM toolchain quirks | Custom target JSONs and linker scripts checked into `targets/`; each target is built and booted by CI from day one. |
| Scope explosion in POSIX | Maintain a documented profile and conformance matrix; refuse features outside the profile. |
| Vendor drift or license surprises | Pin versions, record provenance per crate, keep the vendor set minimal. |
