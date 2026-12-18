# ADR-0046: M3.5 reopened gate review and closure

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: close the ADR-0042 reopened M3.5 SMP gate
- Supersedes for gate status: ADR-0041 (initial closure) and ADR-0042
  (reopening)
- Related: ADR-0043 (scheduler split), ADR-0044 (process/capability/object
  split), ADR-0045 (multi-initiator TLB fix)

## Context

ADR-0042 reopened M3.5 after the initial ADR-0041 closure accepted the global
`SCHEDULER` and `KERNEL` locks and a single TLB initiator. The reopened scope
required the scheduler lock split, the process/capability/object lock split,
concurrent-initiator TLB hardening, preservation of the four-target 2-4 vCPU
matrix, documentation/ADR/metrics updates, and keeping M4a blocked until this
review.

## Objective mapping

| Reopened objective item | Evidence |
| --- | --- |
| Remove the global `SCHEDULER` lock; per-CPU scheduler state and narrower thread-table lock | ADR-0043. The kernel now uses `THREADS` plus per-CPU `RUNQUEUES`; no combined `SmpScheduler` lock remains. `smp-sched`, `smp-tlb`, `smp-ipc`, `smp-user`, `smp-exec`, and `smp-irq-tlb` pass on all four targets at 2/4 vCPUs. |
| Remove the global `KERNEL` lock; process/capability/object locking with documented ordering | ADR-0044. The kernel now uses `PROCESSES`, per-process `CAPS[p]`, and `OBJECTS` with `PROCESSES -> CAPS[p] -> OBJECTS` ordering. The capability, IPC, process, shared-memory, and VM self-tests pass on all four targets; the full SMP IPC/exec matrix passes. |
| Fix and stress concurrent TLB shootdown initiators on arm64 | ADR-0045. The GICv2 IAR source-CPUID bug was fixed on arm64 and arm32; `smp-tlb-multi-smoke` runs every online CPU as a concurrent initiator at 2/4 vCPUs and is in CI. The final CI contains eight success lines (four targets x two vCPU counts). |
| Preserve 2-4 vCPU boot and the full SMP matrix on all four targets | `make ci` covers `smoke`, `smoke-panic`, `smp-smoke`, `smp-sched-smoke`, `smp-tlb-smoke`, `smp-ipc-smoke`, `smp-user-smoke`, `smp-exec-smoke`, `smp-irq-tlb-smoke`, `smp-tlb-multi-smoke`, `ap-smoke`, `ap-init-smoke`, and the task/user/sched/loader/exec smokes. |
| Update docs, ADRs, and metrics | ADR-0043, ADR-0044, ADR-0045, this ADR, `docs/locking.md`, `docs/status.md`, `docs/metrics.md`, and the M3.5 plans are updated. |
| Keep M4a blocked until the reopened gate is green | M4a remained blocked through every increment and no M4a code was started. This review declares the gate green, so M4a is now unblocked; it has not been started. |

## Verification

- `make ci`: exit 0 in 120 s, 0 warnings, 99 host tests (23 ABI + 76
  kernel-core), four kernel builds, the panic path, and the complete
  smoke/SMP/ap/task/user/init/shell/exec matrix.
- `make smp-tlb-multi-smoke`: x86_32, x86_64, arm32, arm64; 2/4 vCPUs;
  64 rounds per initiator; 128/256 total shootdowns at 2/4 vCPUs; exact ACK and
  matched totals checked by the waiter.
- `make task-smoke` self-tests cover capability, IPC, process, shared-memory,
  and VM teardown paths on all four targets.
- The existing CPU0-only `smp-irq-tlb-smoke` remains green on all four targets.

## Accepted residual limits

- `THREADS` remains the narrower global thread-table lock accepted in ADR-0043.
- `PROCESSES` and `OBJECTS` remain global domain locks; `CAPS[p]` is per-process.
  Endpoint, notification, and shared-memory payloads remain under `OBJECTS`, so
  IPC operations on different objects serialize on the object-domain lock.
  Per-object endpoint/notification locks are a future scalability item and are
  not required by the reopened objective's process/capability/object split.
- The TLB request lock remains a global per-request lock; concurrent initiators
  serialize while one request is in flight.
- There is still no general interrupt framework, device-driver framework,
  filesystem, networking, framebuffer, or POSIX layer. These are later
  milestones, not M3.5 gate criteria.

## Decision

**M3.5 is GREEN.** The ADR-0042 reopened work is complete. The ADR-0041 initial
closure remains historical, and ADR-0042's reopening status is closed by this
review.

M4a is unblocked. No M4a code has been started.
