# funos plan

Status: M0 and M1 are implemented and verified; M2 is next. Later milestones
are directional and are refined only after the previous one is verified.
Security and measured performance are gating priorities from M2 onward
(ADR-0005). The hardware abstraction/board direction is ADR-0006 and the
source-compatible open-source porting track is ADR-0007.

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

Known constraint: the available Rust is 1.62.0 with `rust-src` and no prebuilt
bare-metal targets. The plan uses that environment without upgrading it.
`tools/build-sysroot.sh` compiles `core` from rust-src and the small vendored
`compiler_builtins` crate per target; normal Cargo builds use that sysroot
offline with `--sysroot`. `RUSTC_BOOTSTRAP=1` enables the custom-target and
unstable-feature bootstrap. No large rlib sysroot is committed. See ADR-0003.

Installation/boot evidence as of the M1 result:

- `make build` -> four images under `out/`.
- `make smoke` -> x86_32, x86_64, arm32, arm64 reach `funos: boot OK` with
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

### M2 - kernel core and security boundary

Physical and virtual memory, W^X, guard pages, per-process address spaces and
bootstrap kernel mappings replaced, threads, scheduler, timer, minimal syscalls,
a user-mode process, and isolation/fault tests. Acceptance: faulting user task
dies without affecting the kernel or another task, and the M1 identity/MMU-off
bootstrap is no longer the normal address-space model.

### M3 - capabilities, IPC, init

Capabilities, endpoints, notifications, shared memory, async executor, init
server, spawn/exec from initrd, IPC tests and benchmarks, and server
crash/restart. Acceptance: latency/context-switch numbers recorded and checked
against the ADR-0005 baseline; init restarts a deliberately crashing task.

### M4 - user-space device layer

PCI and device-tree enumeration into the resource graph, device manager,
VirtIO transport, IRQ and DMA capabilities, console/block/net drivers, driver
API, and porting guide. Acceptance: user-space VirtIO devices work on all four
targets using the capability-bundle model (ADR-0006), with no driver in the
kernel.

### M5 - native services

Native filesystem, network stack, framebuffer console, native shell, and
end-to-end native demos (ping, HTTP GET, file write/read) on all four targets.
Acceptance: all native-only tests pass without the POSIX layer.

### M6 - POSIX core

C library/headers, `funos-cc`, personality/process server, file descriptor and
VFS front end, fork/exec/wait, signals, mmap, pipes, pthreads, and POSIX sockets.
Acceptance: C test programs and a POSIX shell script run under QEMU.

### M7 - POSIX conformance

Burn down failures against the declared profile and test suites; real utilities,
shell scripts, and process/signal/fd/socket edge cases. Acceptance: declared
suite and profile matrix pass on all supported targets, with skips reported.

### M8 - stretch and release

Audio, SMP, extra drivers, IOMMU, hardening, and final footprint/performance
work. Acceptance: release checklist, CI, docs, and metrics are up to date.

## Post-MVP / deferred tracks

- **Board support (ADR-0006):** after the QEMU base, bring up board-like QEMU
  machines (`mcimx6ul-evk`, `orangepi-pc`) and then real U-Boot/DT boards. ARMv6
  is a new target; ARMv9 remains the arm64 target with feature detection.
  Android phones/tablets and TV boxes require SoC/boot-chain support and are
  exploratory.
- **Source compatibility (ADR-0007):** an optional POSIX layer and
  C/C++/LLVM toolchain to recompile large open-source projects with small
  patches. Native Rust remains primary; no Linux binary ABI. GUI/browser reuse
  needs a display/windowing strategy and is far beyond the MVP.
- **Framebuffer visibility:** M1 has serial only. The first framebuffer demo
  waits for user mode plus a display service/driver; the kernel will not gain a
  video driver to make the screen light up early.

## Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| Old, locally installed Rust lacks cross cores | Compile core from installed rust-src and vendored compiler_builtins into `target/sysroot`; no network at build time; validate version in CI. |
| QEMU lacks Multiboot2 direct load | Dual-protocol x86 kernels; QEMU uses Multiboot1/PVH; MB2 remains the primary bootloader path. |
| QEMU ARM ELF boot has no DTB register | Link above the DTB hole and use the QEMU-virt platform fallback; real bootloaders pass r2/x0. |
| Board/device-model scope creep | Keep M4 resource-graph/device-manager work simple, start with QEMU virt, add boards only behind the platform seam, and do not copy Linux's driver core. |
| 32-bit and ARM toolchain quirks | Custom target JSONs and linker scripts checked into `targets/`; each target is built and booted by CI from day one. |
| Scope explosion in POSIX | Maintain a documented profile and conformance matrix; refuse features outside the profile. |
| Vendor drift or license surprises | Pin versions, record provenance per crate, keep the vendor set minimal. |
