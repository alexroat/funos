# ADR-0026: Per-CPU online state and arm64 PSCI AP bring-up (M3.5b)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: per-CPU online tracking, arm64 secondary stacks/trampoline, PSCI
  `CPU_ON`, and boot-time AP online verification
- Related: ADR-0009 (SMP gate), ADR-0025 (CPU topology), ADR-0010
  (kernel W^X/direct map), ADR-0012 (scheduler/timer)

## Context

M3.5a reports the QEMU CPU topology but all vCPUs except the boot CPU remain
firmware-halted. The next step is to execute a kernel trampoline on secondary
CPUs with a private stack, enable the shared kernel mapping, report online to
the boot CPU, and park safely. Per-CPU scheduling and interrupts follow later.

## Decision

1. **Minimal per-CPU state.** A `percpu` module keeps a fixed `AtomicU32`
   online bitmask, the boot CPU index, and an `AtomicUsize` boot index. BootInfo
   CPU entries are matched to the executing CPU's hardware id (MPIDR affinity-0
   on ARM, initial APIC id on x86) during early boot. This is the seed for
   per-CPU current-thread/runqueue/timer state, not the final per-CPU block.
2. **arm64 AP stacks and trampoline.** Four 16 KiB secondary stacks live in BSS
   (`funos_secondary_stacks`). PSCI's context id is the BootInfo CPU index; the
   entry trampoline selects `stacks + (index + 1) * 16 KiB`, enables FP/SIMD,
   and calls the Rust secondary entry with the index.
3. **PSCI and MMU.** The boot CPU calls PSCI `CPU_ON` via HVC using the
   QEMU-virt `hvc` conduit and the 64-bit function id `0xc4000003`. The entry
   address is the identity-mapped physical address of the assembly trampoline.
   The AP enables FP/SIMD, then calls `mmu::enable_secondary_cpu`, which loads
   the boot CPU's shared `KERNEL_ROOT` and enables stage-1 translation; it does
   not rebuild page tables. User-smoke kernel builds additionally install the
   arm64 vector table on the AP.
4. **Online reporting.** Each AP prints `funos: cpu N online`, marks its online
   bit, and parks in `wfe` with interrupts masked. The boot CPU waits for every
   successfully `CPU_ON`-ed AP to report online before printing
   `funos: smp online=N`. Failed CPU_ON calls report the PSCI return code.
5. **Scope.** AP bring-up is arm64-first. Other targets keep their boot CPU
   online and compile/boot; their AP bring-up is M3.5d/M3.5e. Secondary CPUs do
   not run the scheduler, take timer interrupts, service IPIs, or run user
   tasks yet.

## Verification

- `make ap-smoke` boots the normal arm64 kernel with `-smp 2` and `-smp 4` and
  requires `funos: smp online=2/4` plus the last AP's online marker.
- `make ap-init-smoke` boots the initrd/console/shell image with two vCPUs and
  requires CPU1 online + `funos: smp online=2` while init/shared-memory/
  notification/shell smoke markers still pass.
- `make smp-smoke` continues to report topology on all four targets; the
  non-arm64 targets show `smp online=1` because their APs are not started yet.

## Deferred

- Per-CPU GIC/timer and vector installation for all builds; AP exception stacks.
- Per-CPU scheduler/run queues/current-thread, idle/migration, reschedule IPI.
- x86_64/arm32/x86_32 AP bring-up (INIT/SIPI/LAPIC or spin-table/PSCI as
  appropriate).
- TLB shootdown, cross-core IPC/wakeups, concurrency stress, and the M3.5 gate
  review. M4a remains blocked.
