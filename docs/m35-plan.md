# M3.5 SMP gate plan

Status: in progress (started 2026-12-17). M3 objective list is complete; M4a is
blocked until this gate is green (ADR-0009).

## Acceptance

All four QEMU targets boot and run with 2–4 vCPUs; APs start via PSCI/APIC;
per-CPU scheduler/timer/stacks; cross-core IPC and wakeups; TLB shootdown;
capability/object refcounts and documented locking; stress tests including
parallel spawn/exec/exit, shared-memory/TLB and IRQ cases; no permanent big
kernel lock; `-smp 1` still passes.

## Increments

- **M3.5a CPU topology and SMP smoke matrix (complete 2026-12-17):** BootInfo
  CPU list/start method, FDT `/cpus` and ACPI MADT parsing, custom arm64 DTB
  CPU nodes, `--smp` runner option, and 2/4-vCPU boot checks on all four
  targets. See ADR-0025.
- **M3.5b Per-CPU boot state and arm64 AP bring-up (next):** per-CPU id/stack/
  vector/timer foundations, PSCI `CPU_ON`, secondary idle loop/online marker.
- **M3.5c Per-CPU scheduler and current-thread state:** per-CPU run queues,
  reschedule IPI, idle/migration policy, `-smp 1/2/4` user-task stress.
- **M3.5d x86_64 AP bring-up:** INIT/SIPI, LAPIC timer/IPI, per-CPU state.
- **M3.5e arm32/x86_32 AP bring-up and per-CPU timer/scheduler.**
- **M3.5f Cross-core TLB shootdown, IPC/wakeup migration, and concurrency
  hardening.**
- **M3.5g Stress/acceptance matrix, metrics, docs, and gate review.**

## Evidence

- M3.5a: `make smp-smoke` passes `-smp 2` and `-smp 4` on x86_32, x86_64,
  arm32, and arm64; `make ci` includes it and passed in 102 s with 90 host
  tests.
