# funos status

As of 2026-12-16. This is the authoritative list of what has been built and
verified; it is not a roadmap promise. Milestones are in `docs/plan.md`.

## Completed baseline: M0 and M1

M0 (repository/tooling) and M1 (serial boot on all four targets) are implemented
and pass the local CI gate. M2 has not started. Planning decisions accepted on
2026-12-16 (not yet implemented): ADR-0008 (user-space module layering and the
visual-first stack) and ADR-0009 (SMP-ready design and the M3.5 SMP gate), with
the corresponding updates in `docs/plan.md` and `docs/architecture.md`.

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
| `make ci` | exit 0; 55 s from a clean tree (about 6 s incremental); fmt check, host clippy for `funos-abi`, 5 host tests, four kernel builds, four smoke tests, four panic-smoke tests, runner self-test, size check |
| `make smoke` | x86_32, x86_64, arm32, arm64 all reach `funos: boot OK`; memory regions > 0; protocols: `multiboot1`, `pvh`, `device-tree`, `device-tree` |
| `make smoke-panic` | all four targets print `funos: PANIC: ...`, then `funos: HALT` |
| `make runner-self-test` | a missing marker is rejected with a non-zero exit after the timeout |
| `make size-check` | 17,628 / 19,056 / 82,580 / 81,208 bytes for x86_32 / x86_64 / arm32 / arm64; all under the 256 KiB budget |
| `make metrics` | five QEMU runs per target; see `docs/metrics.md` |

Representative headless smoke output:

```text
funos: arch=x86_64 protocol=pvh
funos: memory_regions=7 usable_bytes=133692416 modules=0
...
funos: boot OK
funos-smoke: OK x86_64 in 109 ms (19056 bytes)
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
  framebuffer, or POSIX layer. M1 is a boot baseline only.
- Security debt is explicit: x86 uses identity mappings (x86_32 has paging off),
  ARM boots with the MMU off, and there is no W^X or isolation claim yet. M2
  owns removing this bootstrap mapping from the normal design.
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
- CI is a skeleton: the local `make ci` gate passes, but the GitHub Actions
  workflow has not been run in hosted CI from this environment. Cross-kernel
  clippy is not wired; clippy currently covers the host `funos-abi` crate only.
- Metric regression gating (>10%) is not automated yet; only the M1 baseline
  is recorded.
- No SMP or audio work has started.

### Next step

M2: replace M1 bootstrap mappings with a real kernel/user address-space model,
add W^X, guard pages, a physical frame allocator, threads, a minimal scheduler
and timer, minimal syscalls, and a user-mode process, then run isolation and
fault-containment tests on all four targets. M2 must also put the SMP-ready
foundations in place (per-CPU-shaped state, locking/atomic rules, IPI and
TLB-shootdown interfaces, capability refcounts) without yet starting secondary
cores. The M2 acceptance gate is security first (ADR-0005); no new service work
should outrun it. After M3 (including the first text shell), the M3.5 SMP gate
must pass before M4 device services.

## Evidence log

- 2026-12-16: x86_32/x86_64/arm32/arm64 built offline; headless QEMU smoke tests
  and panic-smoke tests passed locally; `make ci` passed.
- 2026-12-16: ADR-0008/0009 accepted; plan reordered for the first text shell,
  M3.5 SMP gate, and M4a visual stack. No M2 code yet.
