# M2 implementation plan

Status: in progress (started 2026-12-16); increment A is complete. This is the
working plan for the kernel core and security-boundary milestone. M0/M1 are
complete; M2 is not.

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
- **B. Kernel MMU/W^X:** architecture page-table builders, supervisor direct
  map, section permissions, NX/XN, MMU enable for x86_64, x86_32 (PAE+NX),
  arm64, arm32. Self-check page-table permissions; no RWX.
- **C. Address spaces and user mode:** per-process roots, user mappings,
  guard pages, ELF or embedded test payload, user/kernel transition and a
  minimal syscall ABI. First isolation/fault test.
- **D. Threads, scheduler, timer:** kernel thread objects, context switching,
  per-CPU run queues/timer state, priority + round-robin, idle, timer IRQ on
  all four targets.
- **E. Fault delivery and hardening:** controlled fault/exception reporting,
  capability-minimal syscall validation, TLB-shootdown interface, stress tests,
  metrics, final M2 evidence.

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
  page-granular permissions.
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
  user write-to-readonly fault containment, and scheduler/timer preemption
  tests.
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
  boot times are updated in `docs/metrics.md`. Next increment: B (kernel MMU/W^X).
