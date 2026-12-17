# ADR-0035: arm32 per-CPU IRQ stacks (M3.5f2a)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: per-CPU arm32 IRQ-mode stacks and the resulting four-vCPU user-task
  scheduler fix
- Related: ADR-0028 (per-CPU scheduler), ADR-0033 (32-bit per-CPU scheduler),
  ADR-0034 (cross-core TLB shootdown)

## Context

With four vCPUs, arm32 user-task smokes intermittently failed while the AP
idle threads were still starting. The scheduler reported an idle thread as
current while the CPU's trap frame belonged to another AP's stack. The timer
and TLB tests turned this into a post-shootdown timeout.

The cause was the arm32 IRQ entry path. The handler runs in IRQ mode and keeps
its transient Rust stack on `SP_irq`. The kernel had one global 16 KiB
`arm32_irq_stack_top`; every CPU's `SP_irq` pointed at the same stack. With
multiple APs taking timer interrupts concurrently, their handler frames,
saved registers, and return paths overwrote each other. When a corrupted
handler restored a context, it could restore another thread's stack/context.
This affected the scheduler before any user address space existed, and also
explained earlier instability when printing from the arm32 timer IRQ.

## Decision

1. Replace the single global IRQ stack with a per-CPU array of four 16 KiB
   stacks in arm32 BSS.
2. Initialize `SP_irq` from `init_local_irq_stack()` for the boot CPU in
   `start_secondary_cpus` and for each AP at the start of
   `arm32_secondary_entry_rust`, before installing vectors, enabling the GIC
   timer, or exposing the CPU online.
3. Remove the global IRQ-stack reset from `arm32_scheduler_start` and
   `arm32_restore_frame`; the per-CPU IRQ stack persists across context
   switches and IRQ returns.
4. Gate the initialization to `user-smoke`, because `irq.S` (the IRQ handler
   and stack array) is only built when interrupt/vector support is present.
   Normal non-user arm32 builds park APs with interrupts masked.
5. Keep the shared-TSS guard from ADR-0034 and the arm32 TLB flush semantics
   unchanged. The earlier "per-CPU mapping/context" symptom was this shared IRQ
   stack, not a hardware-id lookup failure.

## Verification

- arm32 `task-timer-smoke` with `-smp 4` passes 6/6 after the fix.
- arm32 real user-page TLB stress with `-smp 4` passes 6/6.
- `make smp-tlb-smoke` again covers arm64, x86_64, x86_32, and arm32 with
  2/4 vCPUs.
- `make smp-sched-smoke` still reports `acks=matched=online` on all four
  targets.
- `make ci` passes in 61 s with 94 host tests and no warnings.

## Remaining gate work

- Scheduler lock split and cross-core IPC/wakeup stress.
- Per-AP x86 TSS/user-mode scheduling.
- Parallel loader/exec/exit and final IRQ/TLB stress. M4a remains blocked.
