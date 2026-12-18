# ADR-0042: Reopen M3.5 for full lock split and TLB concurrency

- Status: Accepted (2026-12-18); gate status closed by ADR-0046
- Date: 2026-12-18
- Scope: reopen the M3.5 SMP gate after the initial closure
- Supersedes: the gate-green status recorded by ADR-0041 (ADR-0041 remains the
  historical review and evidence record)

## Context

ADR-0041 closed M3.5 while accepting the global `KERNEL` and `SCHEDULER` locks
as documented post-gate limits. ADR-0009 point 8 and ADR-0028 require the
temporary global scheduler lock to be removed before M3.5 is considered
complete, and the approved scope for this reopened gate is the full lock split
plus hardening of concurrent TLB shootdown initiators.

## Decision

M3.5 is reopened. M4a is blocked again until the reopened gate is green. The
required workstreams are:

1. **Scheduler lock split.** Replace the single global `SCHEDULER` lock with a
   narrower thread-table lock and per-CPU run-queue/current/tick state, with a
   documented lock order and all existing SMP smokes preserved.
2. **Process/capability/object lock split.** Replace the single global `KERNEL`
   lock with process/capability/object locking that preserves atomic refcount
   safety, wait/wake correctness, and the documented lock order.
3. **Multi-initiator TLB hardening.** Reproduce and fix the arm64 stall seen
   when multiple CPUs initiate cross-core TLB shootdowns, then include
   concurrent initiators in the stress matrix.
4. **Reopened gate verification.** All four targets compile and boot with 2/4
   vCPUs; the full CI, SMP, IPC, loader/exec/exit, and IRQ/TLB matrices pass;
   docs, ADRs, and metrics are updated at each increment.

## Consequences

- The gate is not green at this commit. The previous ADR-0041 evidence remains
  valid for the functionality it recorded, but its gate-closure decision is
  superseded for the lock and TLB criteria.
- M4a remained blocked until ADR-0046 recorded the reopened gate closure.
