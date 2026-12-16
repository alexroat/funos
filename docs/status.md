# funos status

As of 2026-12-16. This is the authoritative list of what has been built and
verified; it is not a roadmap promise. Milestones are in `docs/plan.md`.

## Current state

M0/M1 are complete, and M2 is in progress: M2.1 (physical frames and SMP-ready
synchronization) and M2.2 (kernel MMU/W^X) are complete on all four targets.
M2.3 has working **user-mode slices on all four targets** under the feature-gated
`user-smoke`/`user-fault-smoke` paths: per-process page tables, guard pages,
ring 3/EL0/USR, `write`/`exit` syscalls, and a handled write-protection fault.
M2.4 is in progress: the portable scheduler is host-tested, and x86_32/x86_64
have feature-gated timer preemption, idle threads, and kernel thread exit.
ARM timer/GIC bring-up, user-task scheduling, and fault-to-task-exit remain.
There is still no general init/ELF loader, capability, IPC, general interrupt
framework, driver, filesystem, network, framebuffer, or POSIX layer. The local
`make ci` gate is green; GitHub Actions is still blocked by the account billing
lock and does not start.

## M2.4: kernel threads, scheduler, and timer (in progress)

- `funos-kernel-core::sched` is a no-heap, fixed-capacity policy engine: 16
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
  (vector `0x20`). The smoke path uses two equal-priority kernel workers and
  one idle thread; one worker spins until the other has run, so the markers
  require timer preemption rather than a cooperative yield. Idle runs last and
  prints the tick count.
- A new `IrqLock` saves local interrupt state before taking a spinlock and
  restores it after release; the scheduler and serial console use it. This
  prevents same-CPU timer re-entry while a thread holds a lock.
- x86_64 long-mode IRET always consumes an RSP/SS pair, so both user and kernel
  trap frames have the same 22-word shape. x86_32 uses a 12-word kernel frame;
  returning to user still consumes the extra ESP/SS words.
- `make sched-smoke` builds feature-gated x86_32/x86_64 images. Normal boot
  images and the user-mode images are unchanged. ARM GIC/generic-timer porting,
  user-task scheduling, task termination/fault delivery, blocking/wakeup paths,
  and per-CPU scheduler replication remain.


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
  (`funos: user guards=ok`) verifies guard absence before entering user mode.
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
- Follow-up hardening (scheduled with increment E): invalid-user-pointer tests
  and an actual guard-page fault (the guard absence check and read-only fault are
  already exercised).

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
design and the M3.5 SMP gate), ADR-0010 (kernel W^X and direct-map policy),
and ADR-0011/ADR-0012 for the M2.3/M2.4 boundaries.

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
| `make ci` | exit 0; 73 s from a clean tree; fmt check, host clippy for `funos-abi` and `funos-kernel-core`, 28 host tests, four kernel builds, four smoke tests, four panic-smoke tests, all-target `user-smoke` and `user-fault-smoke`, x86_32/x86_64 `sched-smoke`, runner self-test, size check |
| `make smoke` | x86_32, x86_64, arm32, arm64 all reach `funos: boot OK`; memory regions > 0; positive physical-frame counts; `funos: mmu=wx`; protocols: `multiboot1`, `pvh`, `device-tree`, `device-tree` |
| `make smoke-panic` | all four targets print `funos: PANIC: ...`, then `funos: HALT` after the W^X switch |
| `make runner-self-test` | a missing marker is rejected with a non-zero exit after the timeout |
| `make size-check` | 28,996 / 33,328 / 98,628 / 94,704 bytes for x86_32 / x86_64 / arm32 / arm64; all under the 256 KiB budget |
| `make user-smoke` | all four feature images print `funos: user guards=ok`, `funos-user: hello`, and `funos: user exit code=42` after entering user mode |
| `make user-fault-smoke` | all four feature images write to a read-only user code page; the kernel reports a user fault, `funos: user write-protection fault`, and `funos: user fault handled` |
| `make sched-smoke` | x86_32/x86_64 feature images print `sched worker=2`, `sched preempt ok`, and `sched idle ticks=N` with N>0; the idle thread runs only after both workers exit |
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

- All four targets have user mappings, user/kernel transition, per-process
  roots, guard pages, and a handled user fault in the feature-gated test path.
  The paths halt after exit/fault; there is no general init/ELF loader,
  user-task scheduler, capability, IPC, general interrupt framework, driver,
  filesystem, network, framebuffer, or POSIX layer. The kernel is still not a
  usable OS.
- Kernel threads and timer preemption exist only in the x86_32/x86_64
  `sched-smoke` feature. arm32/arm64 timer and interrupt-controller bring-up,
  user-task scheduling, blocking/wakeup, and fault-to-task-exit are still
  pending. There is no KPTI or multi-process isolation test yet. The 32-bit
  direct-map restriction and frame reservation from ADR-0011 are implemented.
  Invalid user pointers and an actual guard-page fault test remain for
  increment E.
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
- All four slices verify guard-page absence structurally and a read-only write
  fault. Invalid user pointers and actual guard-page fault delivery remain
  pending.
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
  four feature-gated test slices are the only user-mode paths. The scheduler
  instance is per-CPU-shaped but only the boot CPU exists.

## Next step

M2 increment D is in progress. Port the timer/interrupt-controller and
trap-frame scheduler path to arm64 and arm32, then make the scheduler own the
halt-on-exit/fault user test and implement task termination/continuation.
Increment E covers exception/fault delivery, invalid-user-pointer and
guard-page fault tests, capability-minimal syscall validation, TLB-shootdown
interfaces, stress tests, and final M2 evidence. The M2 acceptance gate is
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
  tests. arm32/arm64 timer and GIC porting, user-task scheduling, and
  fault-to-task-exit remain.
