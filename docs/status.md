# funos status

As of 2026-12-16. This is the authoritative list of what has been built and
verified; it is not a roadmap promise. Milestones are in `docs/plan.md`.

## Current state

M0/M1 are complete, and M2 is in progress: M2.1 (physical frames and SMP-ready
synchronization) and M2.2 (kernel MMU/W^X) are complete on all four targets.
There is still no user mode, per-process address space, scheduler, syscall,
capability, IPC, interrupt, driver, filesystem, network, framebuffer, or POSIX
layer. The local `make ci` gate is green; GitHub Actions is still blocked by
the account billing lock and does not start.

## M2.2: kernel MMU and W^X (complete 2026-12-16)

- Every target builds its page tables from the frame allocator and replaces the
  M1 bootstrap view before `boot OK`. Kernel text is RX, rodata is RO/NX,
  data/BSS are RW/NX, and the supervisor direct map is NX. No kernel page is
  writable and executable simultaneously.
- The page-table self-check runs before translation is enabled and verifies the
  leaf permissions for every kernel section plus the direct-map policy. All
  four targets print `funos: mmu=wx`; every QEMU smoke test requires that marker.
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

Verification:

- `make ci` exits 0 with 16 host tests (5 ABI + 11 kernel-core), four builds,
  four smoke tests, four panic-smoke tests, runner self-test, and size check.
- `make smoke` requires `frames free>0` and `funos: mmu=wx` on all four targets;
  all four reach `funos: boot OK`.
- Kernel image sizes: x86_32=28,996; x86_64=33,328; arm32=98,628; arm64=94,704
  bytes. All remain under the 256 KiB hard budget and the 128 KiB stretch
  target.
- Boot-to-`boot OK` medians (five QEMU/TCG boots, including page-table work):
  x86_32=107 ms, x86_64=107 ms, arm32=42 ms, arm64=39 ms. See
  `docs/metrics.md`; these are correctness/baseline numbers, not user-mode or
  IPC measurements.
- Still absent after M2.2: user mode, per-process address spaces, guard pages,
  thread/scheduler/timer, syscalls, fault containment, and the user/kernel
  virtual-layout ADR. The kernel mapping is supervisor-only but there is no
  user isolation claim yet.

## M2.1: frame allocator and SMP-ready foundations (complete 2026-12-16)

- New `crates/kernel-core`: a 4 KiB physical frame allocator with a fixed 4 GiB
  bitmap cap, 64-bit frame addresses, and an SMP-ready spinlock. Host tests
  cover usable/reserved maps, cap clipping, reservation rounding, allocation and
  free, double-free rejection, out-of-range memory, cross-thread mutual
  exclusion, and (added in M2.2) contiguous aligned allocation.
- Kernel integration reserves the first 1 MiB, the linked kernel image, DTB, and
  all boot modules, then reports `funos: frames free=N`. All four QEMU smoke
  tests require a positive frame count. On the current 128 MiB configurations
  the pre-page-table counts are x86_32=32433, x86_64=32426, arm32=32463, and
  arm64=32464.
- Linker scripts export `__kernel_start`, section boundary symbols, and
  page-aligned text/rodata/data/BSS. M2.2 uses those symbols for permissions.

## Completed baseline: M0 and M1

M0 (repository/tooling) and M1 (serial boot on all four targets) are implemented
and pass the local CI gate. Planning decisions accepted on 2026-12-16: ADR-0008
(user-space module layering and the visual-first stack), ADR-0009 (SMP-ready
design and the M3.5 SMP gate), and ADR-0010 (kernel W^X and direct-map policy).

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
  installed rust-src and vendored `compiler_builtins` per target; normal Cargo
  builds use the resulting sysroot with the toolchain's `rust-lld`. No network
  or toolchain update is needed.
- Makefile targets, QEMU runner in `tools/qemu.py`, smoke/metrics scripts,
  `tools/check-size.sh`, and a GitHub Actions CI workflow skeleton.

### Verified commands and results (latest)

Run on the Apple M1 development host with QEMU 9.2.1 (TCG), rustc 1.62.0.

| Command | Observed result |
| --- | --- |
| `make ci` | exit 0; 58 s from a clean tree; fmt check, host clippy for `funos-abi` and `funos-kernel-core`, 16 host tests, four kernel builds, four smoke tests, four panic-smoke tests, runner self-test, size check |
| `make smoke` | x86_32, x86_64, arm32, arm64 all reach `funos: boot OK`; memory regions > 0; positive physical-frame counts; `funos: mmu=wx`; protocols: `multiboot1`, `pvh`, `device-tree`, `device-tree` |
| `make smoke-panic` | all four targets print `funos: PANIC: ...`, then `funos: HALT` after the W^X switch |
| `make runner-self-test` | a missing marker is rejected with a non-zero exit after the timeout |
| `make size-check` | 28,996 / 33,328 / 98,628 / 94,704 bytes for x86_32 / x86_64 / arm32 / arm64; all under the 256 KiB budget |
| `make metrics` | five QEMU runs per target; see `docs/metrics.md` |

Representative headless smoke output:

```text
funos: arch=x86_64 protocol=pvh
funos: memory_regions=7 usable_bytes=133692416 modules=0
...
funos: frames free=32426
funos: mmu=wx
funos: boot OK
funos-smoke: OK x86_64 in 107 ms (33328 bytes)
```

Observed boot-info evidence per target:

- x86_32: Multiboot1; 6 QEMU memory regions; `usable_bytes=133692416`;
  command line supplied by QEMU.
- x86_64: PVH; 7 QEMU memory regions; `usable_bytes=133692416`.
- arm32 and arm64: device tree at 0x40000000; one usable 128 MiB region
  starting at 0x40000000; DTB length 0x100000.

### Known gaps and caveats

- No user mode, per-process address space, guard page, scheduler, thread,
  syscall, capability, IPC, interrupt, driver, filesystem, network,
  framebuffer, or POSIX layer. The current kernel is boot bring-up, the M2.1
  memory foundation, and M2.2 kernel W^X; it is not a usable OS.
- Kernel W^X does not imply user isolation. There are no user mappings, no
  user/kernel transition, no per-process roots, and no KPTI; the user/kernel
  virtual-layout ADR is still pending before the next increment.
- Direct-map caveats: x86 maps all 4 GiB identity (including non-RAM regions)
  as supervisor RW/NX, so MMIO cacheability must be revisited before kernel or
  driver use. ARM maps only usable RAM plus the UART and leaves caches off;
  future GIC/timer/device accesses need explicit mappings.
- The x86_32 target requires PAE and NX; the local QEMU runner now uses
  `qemu64` for it. This excludes CPUs without those features by design.
- The M1 entry path still uses a temporary bootstrap mapping/MMU-off window
  before the M2.2 switch. It is not the normal address-space model, but it is
  still a small piece of boot code to reduce later.
- M2.2 validates page-table permission bits; it does not yet execute a
  user-mode read/write/permission fault test. That is an M2.3 gate.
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
  clippy currently covers the host `funos-abi` and `funos-kernel-core` crates.
- Metric regression gating (>10%) is not automated yet; the current boot
  baseline is in `docs/metrics.md`.
- Active SMP, audio, and all user-space/service work have not started.

## Next step

M2 increment C (see `docs/m2-plan.md`): write the user/kernel virtual-layout
ADR, then add per-process address-space roots, user mappings with guard pages,
an embedded or ELF test payload, user/kernel transition, minimal syscalls, and
the first isolation/fault-containment tests. Kernel mappings may remain present
in every address space for M2, but they must stay supervisor-only. This must
work on all four targets; increment D then adds threads, the scheduler, timer,
and syscall completion. The M2 acceptance gate is security first (ADR-0005); no
new service work should outrun it. After M3 (including the first text shell),
the M3.5 SMP gate must pass before M4 device services.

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
