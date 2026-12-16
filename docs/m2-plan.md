# M2 implementation plan

Status: **complete (2026-12-16)**; increments A, B, C, D, and E are complete on
all four targets. This is the working plan for the kernel core and
security-boundary milestone. M0/M1/M2 are complete; M3 is next.

## Objective

Replace the M1 bootstrap-only execution model with a real kernel/user memory
model and a minimal thread/process core on all four targets, while making the
foundations SMP-ready. The milestone is security-gated (ADR-0005): M1 identity
mappings and ARM MMU-off execution must no longer be the normal model.

## Acceptance

- All four targets still boot; `make ci` passes.
- Kernel text is RX, rodata is RO/NX, data/BSS are RW/NX; no RWX kernel mapping
  remains in the normal address-space model. User code/data/stack are W^X.
- Per-process address spaces with guard pages and strict user/kernel
  separation; user fault kills the task, not the kernel.
- Threads, a simple priority + round-robin scheduler, timer tick, idle path, and
  minimal syscalls for a user-mode test program work on all four targets.
- Host tests cover pure memory-management logic; QEMU tests cover isolation and
  fault containment.
- SMP-ready foundations exist (per-CPU-shaped state, locking discipline,
  IPI/TLB-shootdown interfaces, atomic capability/object refcounts) even though
  secondary cores are only enabled at the M3.5 gate.
- Docs, status, metrics, and ADRs are updated with measured evidence.

## Increments

- **A. Foundations (complete 2026-12-16):** host-tested physical frame
  allocator, SMP-ready spinlock, linker symbols, BootInfo memory-map
  integration. All four kernels initialize the allocator and report free
  frames; M1 boot remains green.
- **B. Kernel MMU/W^X (complete 2026-12-16):** architecture page-table
  builders, supervisor direct map, section permissions, NX/XN, MMU enable for
  x86_64, x86_32 (PAE+NX), arm64, arm32. Boot-time self-check verifies all
  kernel leaf permissions and the direct-map policy; all four targets print
  `funos: mmu=wx`. Mapping policy is recorded in ADR-0010.
- **C. Address spaces and user mode (complete 2026-12-16):** per-process roots,
  user mappings, guard pages, ELF or embedded test payload, user/kernel
  transition and a minimal syscall ABI. First isolation/fault test. ADR-0011
  layout, private PML4/PAE/arm64-L0/arm32-L1 roots, guard-page absence checks,
  ring-3/EL0/USR entry, `write`/`exit`, validated user copies, and handled
  read-only data faults now exist on all four targets. The 32-bit direct map
  stops below 3 GiB and 3-4 GiB physical frames are reserved. The feature paths
  halt after exit/fault; scheduler-driven task termination remains E work.
- **D. Threads, scheduler, timer (complete 2026-12-16):** kernel thread objects,
  trap-frame context switching, per-CPU-shaped run queues/timer state, priority
  + round-robin, idle, and timer IRQ on all four targets. `funos-kernel-core::sched`
  is complete and host-tested; x86 uses PIT/PIC and ARM uses GICv2 plus the
  generic physical timer. Kernel threads are smoke-tested; user-task scheduling
  and fault-to-task-exit move to E.
- **E. Fault delivery and hardening (in progress):** controlled fault/exception
  reporting, user-task termination, capability-minimal syscall validation,
  TLB-shootdown interface, stress tests, metrics, final M2 evidence. All four
  targets terminate exiting or faulting user tasks and continue with idle; real
  guard-page faults and invalid-user-pointer rejection on `write` are covered,
  and two user tasks with distinct address spaces run together. User-mode timer
  preemption is exercised on all four targets, and a local single-CPU
  TLB-shootdown interface/test is covered. Stress tests remain; cross-CPU TLB
  IPIs are deferred to the M3.5 SMP gate.
  BootInfo truncation is fail-closed; proposed ADR-0013 records M3
  thread-handle/capability constraints, and ADR-0014 sets arm64 as reference
  target. Kernel VA/KPTI/MMIO layout remains an M3 precondition.

Exact ordering between C and D can change if measurements or bring-up order
require it; the acceptance above does not.

## Design constraints

- Keep the first implementation simple. The kernel may be supervisor-mapped
  into every address space; a high-half relocation/KPTI is not required for
  M2. The final user/kernel virtual layout is fixed in an ADR before user mode
  and must leave kernel pages supervisor-only.
- No permanent global kernel lock. Spinlocks are not allowed around blocking
  operations or IPC. Until interrupt-safe locking wrappers exist, kernel locks
  are used only while interrupts are disabled or before interrupts are enabled.
- Capability handle tables and object refcounts must be atomically accounted;
  TLB shootdown interfaces exist before remote mappings do.
- The first frame allocator covers up to 4 GiB of physical address space with a
  fixed bitmap and 64-bit frame addresses; extending beyond that requires a
  later scalable allocator change, not a 32-bit assumption.
- 4 KiB pages are the minimum mapping granularity. Huge-page/direct-map
  fast paths may be used for non-executable memory; kernel text/rodata/data use
  page-granular permissions. Kernel W^X and direct-map decisions are in
  ADR-0010; MMIO cacheability caveats must be resolved before drivers rely on
  the x86 direct map.
- No POSIX, drivers, display, filesystem, network, or active SMP bring-up in
  M2. Those remain M3/M4/M3.5 work.
- Keep boot independent of initrd for M2 isolation tests unless a test needs
  it; test payloads may be embedded behind a test-only path, but production
  init/exec from initrd is M3.
- M1's early UART/console remains the only debug device. Do not add normal
  device drivers to close M2.

## Test gates

- Host: allocator/range tests, lock mutual exclusion, page-table builder logic
  where portable.
- QEMU: existing four smoke tests, plus W^X self-check, user-mode hello/exit,
  user write-to-readonly fault containment, scheduler/timer preemption, and
  user-task termination and guard-page/invalid-pointer validation tests.
  All-target hello/exit, read-only write-fault, timer preemption, idle, task
  exit/fault, guard-page fault, bad-pointer, two-root multi-task, ordered
  user-timer preemption, target-page TLB-shootdown, and eight-task stress markers
  pass.
- Advisory metrics: physical memory reserved/free at boot, page-table memory,
  syscall/context-switch counts once syscalls exist. QEMU/TCG timings are not
  performance baselines.

## Progress log

- 2026-12-16: M2.1 foundation complete. `crates/kernel-core` adds a 4 KiB
  physical-frame bitmap allocator (4 GiB cap, 64-bit frame addresses) and a
  spinlock; host tests cover usable/reserved maps, cap clipping, reservation
  rounding, allocation/free round trips, double-free, and cross-thread mutual
  exclusion. `crates/kernel` initializes the allocator from BootInfo after
  reserving the first 1 MiB, the kernel image, DTB, and boot modules. All four
  QEMU smoke tests now require a positive `frames free` report. Image sizes and
  boot times are updated in `docs/metrics.md`. The next increment was B (kernel
  MMU/W^X).
- 2026-12-16: M2.2 kernel W^X complete on all four targets. x86_64 uses a
  4-level 4 GiB supervisor direct map with 2 MiB NX pages and a 4 KiB split for
  the kernel image. x86_32 uses PAE with NX and the same first-2-MiB split; its
  QEMU CPU model is now `qemu64` (PAE+NX requirement). arm64 uses a 48-bit,
  4 KiB-granule stage-1 tree in TTBR0, mapping usable RAM plus a Device UART
  page and splitting the kernel's 2 MiB block. arm32 uses ARMv7 short
  descriptors (no LPAE), a 16 KiB aligned L1 table from the new contiguous
  aligned frame allocator, a kernel 1 MiB section split into 4 KiB pages, and
  a Device UART section. Text is RX, rodata RO/NX, data/BSS RW/NX, and the
  direct maps are supervisor-only NX. Smoke tests require `mmu=wx`; host tests
  for the allocator/synchronization crates are now 11. Image sizes and boot
  times are updated in `docs/metrics.md`. Next increment: C (address spaces and
  user mode), preceded by the user/kernel virtual-layout ADR.
- 2026-12-16: M2.3 x86_64 slice complete: ADR-0011 accepted; per-process PML4
  root with supervisor kernel mappings and guard pages, GDT/TSS/IDT, ring-3
  entry, `int 0x80` write/exit, checked user copy, and read-only write #PF
  handling. Feature-gated `user-smoke` and `user-fault-smoke` images are part
  of `make ci`; normal four-target boot images are unchanged.
- 2026-12-16: M2.3 x86_32 slice complete: private PAE user root, kernel direct
  map restricted below 3 GiB with 3-4 GiB frames reserved, GDT/TSS/IDT, ring-3
  entry, `int 0x80` write/exit, checked user copy, and read-only write #PF
  handling. Feature-gated user/fault images run on both x86 targets.
- 2026-12-16: M2.3 arm64 and arm32 slices complete: arm64 private L0/TTBR0 root,
  VBAR_EL1 vector table, lower-EL sync handling, EL0 entry, `svc #0`, FP/SIMD
  preservation, and data-abort handling; arm32 private 16 KiB L1 user root,
  VBAR vector table, USR entry via SPSR/LR, SVC handling, and Abort-to-SVC
  data-abort handling. All four targets pass user and read-only fault smoke;
  clean-tree `make ci` passed in 63 s. Increment C is complete.
- 2026-12-16: M2.4 scheduler slice complete on the x86 targets: 16-thread
  eight-priority scheduler core with 17 host tests, trap-frame preemption,
  IRQ-safe `IrqLock`/console, 100 Hz PIT/PIC timer, idle/exit, and
  `make sched-smoke` markers on x86_32/x86_64. Clean-tree `make ci` passed in
  73 s with 28 host tests.
- 2026-12-16: M2.4 arm64/arm32 slices complete: ARM64 GICv2/Group-0 PPI 30 and
  EL1 physical timer with a full ELR/SPSR/SP_EL0/FP trap frame; ARM32 GICv2 and
  ARMv7 physical timer with per-thread SVC frames and a transient IRQ stack.
  All four targets pass scheduler preemption and idle markers; clean-tree
  `make ci` passed in 75 s with 30 host tests. Increment D is complete; E is
  next.
- 2026-12-16: M2 hardening follow-up: BootInfo memory-map/module truncation is now signalled and boot aborts with a marker instead of silently dropping entries; host tests cover the flags. Proposed ADR-0013 records M3 constraints for thread identity, capability handles, object refcounts, and errors. No scheduler refactor was started.
- 2026-12-16: M2.5 arm64 slice: user EL0 task scheduling with full sync trap frame, `exit`/fault termination, and immediate handoff to idle. Clean-tree `make ci` passed in 79 s with 30 host tests. Other targets still halt on user exit/fault.
- 2026-12-16: M2.5 x86_64 slice: scheduled ring-3 task, per-thread TSS RSP0, exit/fault termination, and idle continuation; task smokes now cover x86_64 and arm64. Clean-tree `make ci` in 81 s with 30 host tests.
- 2026-12-16: M2.5 arm32/x86_32 slices: arm32 SVC→USR trampoline and x86_32 ring-3 frame/TSS ESP0, with exit/fault termination and idle continuation. `task-smoke`/`task-fault-smoke` now cover all four targets; clean-tree `make ci` passed in 84 s with 30 host tests.
- 2026-12-16: M2.5 guard-page and invalid-pointer hardening: top-stack guard read faults with explicit guard marker and task termination; `write` with a guard-page pointer returns `SYSCALL_ERROR` and the user task exits with code 7. Both tests cover all four targets; clean-tree `make ci` passed in 90 s with 30 host tests.
- 2026-12-16: M2.5 multi-task isolation: per-thread TTBR0/CR3 switching in the scheduler activation hook, kernel root for idle/kernel threads, same-root switch elision, and a two-process test where one guard-faults while the other exits 42. Clean-tree `make ci` passed in 95 s with 30 host tests.
- 2026-12-16: M2.5 user-mode timer preemption: arm32 IRQ entry now saves/restores the USR SP/LR bank, user CPSR enables IRQ, and a long-loop user task is preempted by a same-priority kernel worker before exit on all four targets. Clean-tree `make ci` passed in 89 s with 30 host tests.
- 2026-12-16: M2.5 local TLB-shootdown interface/test: unmap a live user stack page and require a fault in that page after local invalidation; fixed arm32 IRQ return PC (`LR_irq - 4`). Clean-tree `make ci` passed in 94 s with 30 host tests.
- 2026-12-16: M2 complete. Final clean `make ci` passed in 99 s with 35 host tests. Added the eight-task stress smoke (four guard faults, four exits), the host-tested `smp` CpuId/IpiKind/PendingIpis interface, and the atomic `object::RefCount` primitive. Active SMP and cross-CPU IPI/TLB delivery remain behind the M3.5 gate.
