# funos status

As of 2026-12-16. This is the authoritative list of what has been built and
verified; it is not a roadmap promise. Milestones are in `docs/plan.md`.

## Completed baseline: M0 and M1

M0 (repository/tooling) and M1 (serial boot on all four targets) are implemented
and pass the local CI gate. M2 is in progress: M2.1 foundations are complete
(physical frame allocator and SMP-ready spinlock). Planning decisions accepted
on 2026-12-16: ADR-0008 (user-space module layering and the visual-first stack)
and ADR-0009 (SMP-ready design and the M3.5 SMP gate), with the corresponding
updates in `docs/plan.md` and `docs/architecture.md`.

## M2 in progress: M2.1 foundations (2026-12-16)

- New `crates/kernel-core`: 4 KiB physical frame allocator with a fixed 4 GiB
  bitmap cap and 64-bit frame addresses, plus an SMP-ready spinlock. Host tests
  cover usable/reserved maps, cap clipping, reservation rounding, allocation and
  free, double-free rejection, out-of-range memory, and cross-thread mutual
  exclusion.
- Kernel integration reserves the first 1 MiB, the linked kernel image, the DTB
  and all boot modules, then reports `funos: frames free=N`. All four QEMU smoke
  tests require a positive frame count.
- Linker scripts now export `__kernel_start` and page-align text/rodata/data/BSS
  to prepare for page-granular W^X mappings.
- Verification: `make ci` exit 0 (14 host tests, four boots, panic smoke, runner
  self-test, size check); frame counts x86_32=32434, x86_64=32428,
  arm32=32465, arm64=32466 on the QEMU 128 MiB configurations.
- Still absent: kernel/user MMU with W^X, per-process address spaces, guard
  pages, thread/scheduler/timer, syscalls, user mode, and fault containment.
  The M1 identity/MMU-off model is still active; M2 is far from complete.

### Implemented

- Custom target specs and linker scripts for `x86_32`, `x86_64`, `arm32`,
  `arm64` in `targets/`.
- One Rust Cargo workspace with `crates/abi` (normalized `BootInfo`) and
  `crates/kernel` (no_std kernel bootstrap).
- Boot entry paths:
  - x86_32: Multiboot2 header plus Multiboot1 companion header for QEMU direct
    boot; 32-bit entry into Rust.
  - x86_64: Multiboot2 header plus PVH ELF note; 32-bit entry builds a 4 GiB
    identity map with 2 MiB pages and enters long mode.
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

### Verified commands and results

Run on the Apple M1 development host with QEMU 9.2.1 (TCG), rustc 1.62.0.

| Command | Observed result |
| --- | --- |
| `make ci` | exit 0; 57 s from a clean tree; fmt check, host clippy for `funos-abi` and `funos-kernel-core`, 14 host tests, four kernel builds, four smoke tests, four panic-smoke tests, runner self-test, size check |
| `make smoke` | x86_32, x86_64, arm32, arm64 all reach `funos: boot OK`; memory regions > 0; positive physical-frame counts; protocols: `multiboot1`, `pvh`, `device-tree`, `device-tree` |
| `make smoke-panic` | all four targets print `funos: PANIC: ...`, then `funos: HALT` |
| `make runner-self-test` | a missing marker is rejected with a non-zero exit after the timeout |
| `make size-check` | 23,580 / 25,064 / 90,388 / 86,440 bytes for x86_32 / x86_64 / arm32 / arm64; all under the 256 KiB budget |
| `make metrics` | five QEMU runs per target; see `docs/metrics.md` |

Representative headless smoke output:

```text
funos: arch=x86_64 protocol=pvh
funos: memory_regions=7 usable_bytes=133692416 modules=0
...
funos: frames free=32428
funos: boot OK
funos-smoke: OK x86_64 in 113 ms (25064 bytes)
```

Observed boot-info evidence per target:

- x86_32: Multiboot1; 6 QEMU memory regions; `usable_bytes=133692416`;
  command line supplied by QEMU.
- x86_64: PVH; 7 QEMU memory regions; `usable_bytes=133692416`.
- arm32 and arm64: device tree at 0x40000000; one usable 128 MiB region
  starting at 0x40000000; DTB length 0x100000.

### Known gaps and caveats

- No user mode, address spaces, MMU page-table policy, scheduler, threads,
  syscalls, capabilities, IPC, interrupts, drivers, filesystem, network,
  framebuffer, or POSIX layer. The current kernel is boot bring-up plus the
  M2.1 frame allocator/synchronization foundation, not a usable OS.
- Security debt is explicit: x86 uses identity mappings (x86_32 has paging off),
  ARM boots with the MMU off, and there is no W^X or isolation claim yet. M2
  owns removing this bootstrap mapping from the normal design; M2.1 does not
  reduce that debt yet.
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
  work, TV box, or phone/tablet ports. Those are post-M1 tracks (ADR-0006).
  The Apple M1 is only a build/QEMU host; no bare-metal macOS replacement or
  dual boot is attempted.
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

### Next step

M2 increment B (see `docs/m2-plan.md`): replace the M1 bootstrap mappings with
kernel page tables using W^X and minimal supervisor permissions on all four
targets, using the frame allocator for page-table storage, then move to
per-process address spaces/user mode, threads/scheduler/timer, and syscalls.
The M2 acceptance gate is security first (ADR-0005); no new service work should
outrun it. After M3 (including the first text shell), the M3.5 SMP gate must
pass before M4 device services.

## Evidence log

- 2026-12-16: x86_32/x86_64/arm32/arm64 built offline; headless QEMU smoke tests
  and panic-smoke tests passed locally; `make ci` passed.
- 2026-12-16: ADR-0008/0009 accepted; plan reordered for the first text shell,
  M3.5 SMP gate, and M4a visual stack.
- 2026-12-16: M2.1 foundations: frame allocator and spinlock implemented,
  host-tested, integrated on all four targets; clean-tree `make ci` passed in
  57 s.
