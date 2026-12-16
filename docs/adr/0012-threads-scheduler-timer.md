# ADR-0012: Threads, scheduler, and timer model (M2.4)

- Status: Accepted
- Date: 2026-12-16
- Scope: Kernel thread objects, scheduling policy, trap-frame context switch,
  preemption timer, and IRQ-safe locking
- Related: ADR-0005 (performance/security gate), ADR-0009 (SMP-ready),
  ADR-0011 (user address spaces)

## Context

M2.3 gives each target a user-mode path, but the test process still halts the
kernel on exit or fault. M2.4 needs real kernel threads, a preemptive scheduler,
an idle path, and timer interrupts. The design must be small, host-testable
where possible, safe to take from interrupt context, and shaped so secondary
CPUs can be added at the M3.5 SMP gate without replacing the policy layer.

The kernel has no heap. Threads, stacks, timer state, and run queues therefore
use static-capacity objects and frame-allocated kernel stacks. QEMU TCG is a
correctness environment, not a performance baseline.

## Decision

1. **Fixed-capacity priority + round-robin policy.** The portable scheduler in
   `funos-kernel-core` keeps up to 16 threads, eight priority levels (lower
   numeric value is higher priority), a ready bitset per priority, and a
   round-robin cursor per priority. Selection is O(1) in the number of priority
   levels and uses the lowest-numbered ready thread at or after the cursor.
   Thread states are `Unused`, `Reserved`, `Ready`, `Running`, `Blocked`, and
   `Dead`.
2. **One scheduler instance is one CPU.** The instance owns that CPU's ready
   queues, current thread, idle thread, and tick counter. M2 creates only the
   boot CPU's instance; the type is per-CPU-shaped for ADR-0009. A global lock
   protects the current instance until per-CPU addressing and run-queue
   ownership are introduced. No cross-CPU balancing or affinity exists yet.
3. **Trap-frame switching, not a private cooperative switch.** Each thread has
   a saved architecture trap frame. On timer IRQ or exception entry the
   architecture saves a full register frame, asks the scheduler to preempt the
   current thread, and restores either the same frame or the next thread's
   saved frame. New threads receive a synthesized first-run frame whose return
   PC is a small trampoline. A thread that exits is marked dead; the next timer
   tick never requeues it. This same entry path is intended for user threads.
4. **Kernel stacks are frame-allocated.** A new thread reserves four contiguous
   zeroed frames (16 KiB) from the physical-frame allocator and stores the stack
   top in its thread record. No guard page is promised for M2 kernel stacks;
   user stacks retain the ADR-0011 guard-page layout. Thread creation is still
   a privileged kernel operation; capability-controlled creation is later
   work.
5. **Timer ticks drive preemption.** x86 uses the legacy PIT channel 0 at
   approximately 100 Hz routed through the 8259 PIC (vector 0x20) on the QEMU
   `pc` machine. Timer ticks increment the scheduler tick count; the tick
   handler preempts and returns the next runnable thread's frame. The idle
   thread runs at the lowest priority and waits with interrupts enabled. ARM
   targets use the platform GICv2 and generic physical timer. On QEMU virt
   the DT PPI 14 maps to GIC INTID 30; direct boot runs in the platform secure
   state, so the PPI is configured in Group 0. The timer period is a correctness
   bring-up value, not a latency or throughput claim.
6. **IRQ-safe locking discipline.** `IrqLock` saves and masks local interrupt
   state before taking a spinlock, and restores that state only after release.
   The scheduler and serial console use this discipline. The normal
   spinlock remains available where the caller can prove interrupts are
   already masked. This is mandatory because timer preemption can occur while
   a thread holds a lock that the same CPU's tick path would otherwise
   re-enter.
7. **Feature-gated bring-up.** The scheduler smoke path is compiled behind
   `sched-smoke`; the timer/vector plumbing now exists on all four targets. It
   creates one idle thread and two equal-priority worker threads. Worker two
   cannot run until worker one has started, and worker one spins until worker
   two has run, so the observed markers require timer preemption rather than a
   cooperative yield. The idle thread prints the tick count after both workers
   exit. Normal boot images remain unchanged.
8. **Thread exit and blocking are scheduler states, not kernel panics.**
   `Blocked`, `Dead`, `wake`, and `exit_current` are in the policy model.
   M2.4's smoke path only exercises exit/idle; blocking, wakeups, user-task
   fault termination, and timeouts are completed with the fault-delivery work
   before M2 closes.
9. **Target trap-frame variants.**
   - x86_64 long mode always restores an RSP/SS pair with IRETQ, including
     same-privilege returns, so the kernel frame has the same 22-word shape as
     the user frame.
   - x86_32 uses a 12-word kernel frame; returning to ring 3 consumes the extra
     ESP/SS words.
   - arm64 saves x0-x30, FP/SIMD, FPCR/FPSR, ELR/SPSR, and SP_EL0. The same
     shared IRQ entry is used for current-EL and lower-EL interrupts.
   - arm32 kernel threads run in SVC mode. A timer IRQ saves the SVC context on
     the current thread's stack, uses a dedicated transient IRQ stack for the
     handler, and switches IRQ/SVC modes to restore per-thread SP/LR and return
     state.

## Implementation note (M2.5)

all four targets now place user tasks in the same scheduler. User trap frames
are shared with kernel/IRQ frames (816 bytes on arm64, 22/14 words on
x86_64/x86_32). arm32 starts a task through an SVC trampoline; its IRQ entry
saves/restores the USR SP/LR bank and the user CPSR enables IRQ. The arm32 IRQ
frame stores `LR_irq - 4` as the return PC, matching the standard IRQ return
sequence. `exit` and user faults call `terminate_current`,
mark the task dead, and reschedule immediately instead of halting. x86_64/x86_32
program the per-thread TSS RSP0/ESP0 from the scheduler activation hook. The
activation hook now selects TTBR0/CR3 per thread (user root for user tasks,
kernel root for kernel/idle threads) and skips a switch when that root is already
active. A two-task test runs distinct user roots, and a same-priority kernel
worker proves user-mode timer preemption before the user task exits. TLB
shootdown and stack/page reclamation remain. The standalone user smoke tests
still use the halt path; `task-smoke`, `task-fault-smoke`, `task-guard-smoke`,
`task-badptr-smoke`, `task-multi-smoke`, and `task-timer-smoke` cover all four
targets.

## Consequences

- The first scheduler is intentionally small: 16 threads and no heap. A later
  increment can raise capacity or add dynamically allocated thread objects
  once the capability/object model exists.
- The current policy has no load balancing, priority inheritance, sleeping
  queues, or per-thread timeslice accounting. The timer preempts at each tick
  and requeues a runnable current thread; priority levels and round-robin are
  the only policy.
- x86_64 long mode always presents an RSP/SS pair in the IRET frame, including
  same-privilege returns. The x86_64 kernel frame therefore has the same
  22-word shape as the user frame. x86_32 uses the 12-word kernel frame;
  returning to user still consumes the extra ESP/SS words.
- The idle loop and timer handler must run with interrupts enabled and use the
  IRQ-safe lock discipline. A timer masked by a spinlock delay is a
  correctness bug, not a performance optimization.
- QEMU PIT and generic-timer ticks are not evidence of real-time behavior.
  All four targets now pass timer preemption smoke and user exit/fault-to-idle
  task termination, two-root multi-task address spaces, user-mode timer
  preemption, and local TLB shootdown. Blocking/wakeup, cross-CPU TLB IPI
  shootdown, and task stack/page reclamation remain open work.
- The GIC group/PPI configuration in the current ARM bring-up is specific to
  QEMU direct boot. Real firmware/platform data must provide the interrupt
  group, routing, and timer PPI.
