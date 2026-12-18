# ADR-0040: Cross-core IRQ/TLB stress (M3.5f2f)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: repeated cross-core TLB shootdowns with timer and reschedule-IPI load
  on all four targets
- Related: ADR-0009 (SMP gate), ADR-0034 (cross-core TLB shootdown), ADR-0036
  (cross-core wakeup), ADR-0039 (cross-target blocking IPC)

## Context

The gate requires stress tests including IRQ/TLB cases. The existing
`smp-tlb-smoke` performs one real user-page shootdown, and `smp-sched-smoke`
runs a one-shot kernel-root TLB self-test. A repeated stress is needed to
exercise target TLB IPI handling, per-CPU timer preemption, reschedule IPIs,
and the scheduler under sustained cross-core interrupts.

## Decision

1. **New feature.** `smp-irq-tlb-smoke` is enabled on arm64, x86_64, x86_32,
   and arm32. It uses the existing global TLB rendezvous implementation.
2. **CPU0 initiator.** A CPU0 kernel worker performs 64 cross-core TLB
   shootdowns with local interrupts masked, checks `acks == online` and
   `matched == online`, and posts a reschedule IPI to one AP per round.
3. **AP load.** Every online AP runs a runnable kernel worker that spins on an
   initiator-done flag. The AP therefore executes target TLB IPI handlers,
   reschedule IPI handlers, and timer preemption while the initiator runs.
   A CPU0 waiter (priority 2) runs after the initiator exits, waits for all AP
   workers, and prints:
   `capax: smp irq tlb stress ok rounds=64 cpus=N ipi=M`.
4. **Verification.** `make smp-irq-tlb-smoke` runs on all four targets with
   2 and 4 vCPUs and requires the success line with `cpus=2`/`cpus=4` and a
   positive reschedule-IPI count. It is part of `make ci`.

## Limitations

- The stress uses CPU0 as the sole TLB initiator; the global shootdown lock's
  multi-initiator polling path is not exercised by this test. Concurrent TLB
  initiators are serialized by the lock but remain post-gate hardening.
- IRQ pressure is from TLB IPIs, reschedule IPIs, and per-CPU timers; it is not
  a device-interrupt storm.
- `KERNEL` and `SCHEDULER` remain global locks.

## Verification

- `make smp-irq-tlb-smoke`: arm64, x86_64, x86_32, arm32; 2/4 vCPUs; 64
  shootdowns; positive reschedule-IPI count. Observed counts vary with timing
  (for example 65/67 on arm64 and a lower count on one incremental run), but
  all runs satisfy the required positive count.
- `make ci`: exit 0 in 89 s, 95 host tests, no warnings.

## Remaining gate work

- Final M3.5 gate review and closure. M4a remains blocked until that review.
