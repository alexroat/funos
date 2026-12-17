# ADR-0034: Cross-core TLB shootdown and SMP TLB self-test (M3.5f1)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: global TLB-shootdown rendezvous, per-CPU IPI acknowledgement, arch
  local invalidations, SMP TLB self-test, and real user-page TLB stress
- Related: ADR-0009 (SMP gate), ADR-0028 (per-CPU scheduler), ADR-0029
  (reschedule IPI), ADR-0033 (32-bit per-CPU scheduler)

## Context

M2's `task-tlb-smoke` unmaps a user stack page and only invalidates the local
TLB. The SMP gate needs the same operation to invalidate every CPU that may
have the target address-space root active, and to wait until every online CPU
has acknowledged before the page tables or physical pages can be reclaimed.

## Decision

1. **Rendezvous.** `tlb::shootdown(root, vaddr, length)` serializes requests
   with a spinlock, publishes root/range and a sequence number, performs the
   local invalidation, sends a TLB IPI to every other online CPU, and waits
   until the acknowledgement count equals the online CPU count. Each CPU
   records the last sequence it acknowledged, so duplicate IPIs do not double
   count. A per-CPU match mask records which CPUs actually had the target root
   active and executed the local flush.
2. **Target side.** The pending-IPI router carries a `TlbShootdown` kind. An
   IPI handler calls the target path directly; a CPU waiting for the global
   shootdown lock also polls and handles a pending TLB IPI because it may have
   interrupts masked. The target path never takes the scheduler lock.
3. **Architecture flushes.** arm64 uses `tlbi vmalle1`; arm32 uses a full
   `TLBIALL` when the root matches because the M2 user mappings are
   global/ASID-0 and per-page `TLBIMVA` did not reliably remove those entries on
   ARMv7. x86 uses `invlpg` per page after checking CR3.
4. **Hook ordering.** The TLB test hook runs after the timer tick but before
   `preempt`/`activate`, while the current thread's address space is still
   active. Shooting down after activating another thread could make the local
   root check fail and skip the local invalidation.
5. **TSS safety.** On x86, TSS.RSP0 is only updated for a thread with a nonzero
   address space. Updating the single shared TSS from an AP's kernel idle
   activation corrupted CPU0's user trap stack. Per-AP TSS descriptors are still
   required before APs may run user threads.
6. **Unknown CPU safety.** `current_cpu()` halts rather than aliasing CPU0 when
   the executing CPU's hardware id is absent from the BootInfo topology.
7. **Coverage.**
   - `make smp-sched-smoke` invokes a cross-core TLB self-test against the
     current kernel root on all four targets and requires
     `acks=matched=online` with 2/4 vCPUs.
   - `make smp-tlb-smoke` runs the real user-stack TLB test with 2/4 vCPUs on
     arm64, x86_64, and x86_32 and requires the fault after shootdown.
   - `make task-tlb-smoke` remains the single-CPU user-page test on all four
     targets.

## Open issue

On arm32 with four vCPUs, the real user-task TLB stress intermittently exposes
a scheduler/per-CPU mapping failure: `current_index()` can return `None` and the
CPU's context frame can be an AP idle loop while the scheduler reports the user
thread as current. The kernel-wide self-test passes on arm32, but the real
arm32 user-page SMP stress is not in CI until that mapping/context bug is fixed.

## Verification

- `make smp-sched-smoke` passes all four targets with 2/4 vCPUs and
  `funos: smp tlb acks=matched=online`.
- `make smp-tlb-smoke` passes arm64, x86_64, and x86_32 with 2 and 4 vCPUs.
- `make task-tlb-smoke` passes all four targets with one vCPU.
- `make ci` remains the gate. Host tests remain 94.

## Deferred

- arm32 per-CPU mapping/context fix, real arm32 user-page SMP TLB stress.
- Scheduler lock split and cross-core IPC/wakeup stress.
- Per-AP x86 TSS/user-mode scheduling.
- Parallel loader/exec/exit and final IRQ/TLB stress. M4a remains blocked.
