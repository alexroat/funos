# ADR-0045: M3.5j GICv2 SGI source CPUID mask and multi-initiator TLB stress

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: fix concurrent cross-core TLB shootdown initiators on arm64; add
  all-CPU initiator stress
- Related: ADR-0042 (M3.5 reopened), ADR-0034 (cross-core TLB shootdown),
  ADR-0040 (IRQ/TLB stress), ADR-0043 (scheduler split), ADR-0044
  (process/capability/object split)

## Context

ADR-0042 requires concurrent TLB shootdown initiators to be hardened and
stressed. Concurrent initiators serialize on the global request lock; waiting
initiators poll the pending TLB IPI while spinning. A new stress where every
online CPU initiates exposed a stall on the arm64 targets whenever a non-boot
CPU sent an SGI.

## Root cause

On GICv2, `GICC_IAR` returns the interrupt ID in bits [9:0]. For SGIs it also
contains the source CPUID in bits [12:10]. The arm64 and arm32 acknowledge
paths compared the raw IAR value directly with the SGI ID (0). An SGI sent by
CPU0 had source CPUID 0 and matched; an SGI sent by CPU1..3 had a non-zero
source CPUID. The interrupt was acknowledged and EOI'd, but dispatch fell
through without calling `handle_ipi` or `tlb::handle_target`. The software
pending bits stayed set and the TLB initiator waited forever for an ACK.

The original CPU0-only stress did not expose this because every SGI source was
CPU0. The x86 targets do not encode a source CPUID in the interrupt vector, so
they passed.

## Decision

1. The arm64 `acknowledge_irq` and arm32 `timer_interrupt` paths write the raw
   IAR value to `GICC_EOIR` and dispatch on `raw & 0x3ff`.
2. `tlb::shootdown` masks local interrupts for the entire request critical
   section and waits with the request lock held; waiting initiators poll the
   pending TLB IPI. This prevents a timer or reschedule IPI from preempting a
   lock holder and stranding every other initiator.
3. Add `smp-tlb-multi-smoke`. Every online CPU runs an initiator, all online
   CPUs synchronize at a barrier, each initiator performs 64 kernel-root TLB
   shootdowns and posts reschedule IPIs, and every online CPU must ACK every
   request. The test runs at 2 and 4 vCPUs on x86_32, x86_64, arm32, and arm64
   and is part of `make ci`.
4. Retain the existing CPU0-only `smp-irq-tlb-smoke` and all other SMP smokes.

## Verification

- `make smp-tlb-multi-smoke`: all four targets at 2 and 4 vCPUs; 64 rounds per
  initiator; 128/256 total shootdowns at 2/4 vCPUs; the waiter requires exact
  ACK and matched totals as well as a positive reschedule-IPI count. The final
  `make ci` contains eight success lines across the four targets.
- `make ci`: exit 0 in 120 s, 0 warnings, 99 host tests, and the complete
  smoke/SMP matrix.
- Existing `smp-irq-tlb-smoke` (CPU0 initiator with AP target load) continues to
  pass on all four targets.

## Limits

- The TLB request lock remains a global per-request lock; concurrent initiators
  are intentionally serialized while one request is in flight.
- Per-object endpoint/notification locks remain a future scalability item, as
  recorded in ADR-0044.
- The reopened gate review is ADR-0046, which declares the gate GREEN. M4a is
  unblocked; no M4a code has been started.
