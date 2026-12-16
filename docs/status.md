# funos status

As of 2026-12-16. This is the authoritative list of what has been built and
verified; it is not a roadmap promise. Milestones are in `docs/plan.md`.

## Current state

M0/M1 are complete, and M2 is in progress: M2.1 (physical frames and SMP-ready
synchronization) and M2.2 (kernel MMU/W^X) are complete on all four targets.
M2.3 has working **x86_64 and x86_32 user-mode slices** under the feature-gated
`user-smoke`/`user-fault-smoke` paths: per-process page tables, guard pages,
ring 3, `write`/`exit` syscalls, and a handled write-protection fault. The two
ARM targets still have no user mode, and there is still no scheduler, thread
model, capability, IPC, interrupt, driver, filesystem, network, framebuffer, or
POSIX layer. The local `make ci` gate is green; GitHub Actions is still blocked
by the account billing lock and does not start.

## M2.3: first user-mode slices, x86_32 and x86_64 (in progress, 2026-12-16)

- ADR-0011 fixes the user/kernel virtual layout: a 1 GiB per-process user
  window at 1 TiB on 64-bit targets (3 GiB on 32-bit targets), unmapped lower
  and upper guard pages, and supervisor-only kernel mappings in every user
  root. The 32-bit policy is implemented: kernel direct maps stop below 3 GiB
  and physical frames in `[3 GiB, 4 GiB)` are reserved.
- x86_64 builds a new PML4 per user process, copies the supervisor kernel
  mappings, and creates a private user branch in PML4 entry 2. x86_32 builds a
  new PAE root, copies the supervisor PDPT entries 0-2, and owns a private user
  page directory in PDPT entry 3. Code is mapped RX, stack RW/NX, and guard
  pages are never mapped. The loader self-check (`funos: user guards=ok`)
  verifies guard absence before entering user mode.
- Both x86 slices install GDT/TSS/IDT, switch stacks on privilege entry, enter
  ring 3 with `iretq`/`iret`, and handle `int 0x80`. The first syscalls are
  `write` (fd 1, validated user buffer) and `exit`; user ranges are walked in
  the active page tables before copying. The x86_32 interrupt entry restores
  the user data segments before returning to ring 3.
- A user #PF is caught by the kernel. The feature-gated fault payload writes to
  its read-only code page; QEMU observes error `0x7`, the code-page CR2, the
  `user write-protection fault` marker, and `user fault handled`. This test path
  halts after exit/fault; task termination and continuation belong to the
  scheduler/fault-delivery increments.
- `make user-smoke` and `make user-fault-smoke` build and run both x86 feature
  images. The normal four-target boot images are unchanged.
- Remaining for M2.3: the same user-mode path on arm64 and arm32; invalid-user-pointer
  tests; and a guard-page fault (not only the structural guard check and the
  read-only fault).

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

Verification at M2.2 completion:

- `make ci` exited 0 with 16 host tests (5 ABI + 11 kernel-core), four builds,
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
| `make ci` | exit 0; 57 s from a clean tree; fmt check, host clippy for `funos-abi` and `funos-kernel-core`, 22 host tests, four kernel builds, four smoke tests, four panic-smoke tests, x86_32/x86_64 `user-smoke` and `user-fault-smoke`, runner self-test, size check |
| `make smoke` | x86_32, x86_64, arm32, arm64 all reach `funos: boot OK`; memory regions > 0; positive physical-frame counts; `funos: mmu=wx`; protocols: `multiboot1`, `pvh`, `device-tree`, `device-tree` |
| `make smoke-panic` | all four targets print `funos: PANIC: ...`, then `funos: HALT` after the W^X switch |
| `make runner-self-test` | a missing marker is rejected with a non-zero exit after the timeout |
| `make size-check` | 28,996 / 33,328 / 98,628 / 94,704 bytes for x86_32 / x86_64 / arm32 / arm64; all under the 256 KiB budget |
| `make user-smoke` | x86_32/x86_64 feature images print `funos: user guards=ok`, `funos-user: hello`, and `funos: user exit code=42` after entering ring 3 |
| `make user-fault-smoke` | x86_32/x86_64 feature images write to a read-only user code page; kernel reports #PF error `0x7`, `funos: user write-protection fault`, and `funos: user fault handled` |
| `make metrics` | five QEMU runs per target for the normal images; see `docs/metrics.md` |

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

x86_64 user-mode smoke output (feature-gated image):

```text
funos: mmu=wx
funos: boot OK
funos: user guards=ok
funos: entering user mode
funos-user: hello
funos: user exit code=42
```

Observed boot-info evidence per target:

- x86_32: Multiboot1; 6 QEMU memory regions; `usable_bytes=133692416`;
  command line supplied by QEMU.
- x86_64: PVH; 7 QEMU memory regions; `usable_bytes=133692416`.
- arm32 and arm64: device tree at 0x40000000; one usable 128 MiB region
  starting at 0x40000000; DTB length 0x100000.

### Known gaps and caveats

- No user mode on arm64 or arm32 yet; their M2.3 address-space and transition
  work is pending. The x86 user-mode paths are feature-gated and halt after
  exit/fault; there is no general init/ELF loader, scheduler, thread model,
  capability, IPC, interrupt, driver, filesystem, network, framebuffer, or
  POSIX layer. The kernel is still not a usable OS.
- On x86_64 and x86_32 there are user mappings, user/kernel transition, a
  per-process root, guard pages, and a handled user page fault. There is no
  task kill and continue path, no KPTI, and no multi-process isolation test yet.
  The 32-bit direct-map restriction and frame reservation from ADR-0011 are
  implemented.
- Direct-map caveats: x86_64 maps all 4 GiB identity (including non-RAM
  regions) as supervisor RW/NX, so MMIO cacheability must be revisited before
  kernel or driver use. x86_32 maps below 3 GiB and ARM maps only usable RAM
  below 3 GiB plus the UART; ARM leaves caches off and future GIC/timer/device
  accesses need explicit mappings.
- The x86_32 target requires PAE and NX; the local QEMU runner now uses
  `qemu64` for it. This excludes CPUs without those features by design.
- The M1 entry path still uses a temporary bootstrap mapping/MMU-off window
  before the M2.2 switch. It is not the normal address-space model, but it is
  still a small piece of boot code to reduce later.
- The x86 slices verify guard-page absence structurally and a read-only write
  fault via #PF. Invalid user pointers, actual guard-page fault delivery, and
  arm64/arm32 user mode remain pending.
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
- Active SMP, audio, and general user-space/service work have not started; the
  x86_32/x86_64 feature-gated tests are the only user-mode paths.

## Next step

M2 increment C (see `docs/m2-plan.md`) is in progress. Complete the user-mode,
per-process address-space, guard-page, and syscall work on arm64 and arm32,
including the remaining fault/invalid-pointer tests. Then increment D adds
threads, the scheduler, timer, and syscall completion. The M2 acceptance gate is
security first (ADR-0005); no new service work should outrun it. After M3
(including the first text shell), the M3.5 SMP gate must pass before M4 device
services.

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
  `make ci` passed in 57 s. arm64 and arm32 user mode remain.
