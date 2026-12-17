# ADR-0037: Per-AP x86 TSS and cross-CPU user-mode smoke (M3.5f2c)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: x86 per-AP TSS/GDT, arm64 AP user vectors, multi-CPU user smoke
- Related: ADR-0009 (SMP gate), ADR-0028 (per-CPU scheduler), ADR-0034
  (cross-core TLB shootdown), ADR-0035 (arm32 per-CPU IRQ stacks), ADR-0036
  (cross-core notification wakeup)

## Context

User threads previously ran only on CPU0 on x86 because all CPUs shared one TSS
and secondary CPUs did not load TR. Arm64 secondary CPUs installed a
kernel-only vector table, so EL0 syscalls/faults on an AP would take an
unhandled lower-EL entry. Parallel user stress and a general per-CPU scheduler
require user threads to run on application processors.

## Decision

1. **x86_32 per-AP TSS.** Grow the GDT from 6 to 9 entries and build four
   32-bit TSS descriptors (one per CPU) before SIPI. The BSP initializes all
   TSSs and loads TSS0; each AP loads the shared GDT/IDT and executes `ltr`
   with its own selector (`0x28 + cpu * 8`). Scheduler activation writes the
   current thread's kernel-stack top into that CPU's TSS `esp0`.
2. **x86_64 per-AP TSS.** Grow the GDT from 7 to 13 entries and build four
   16-byte TSS descriptors plus four per-CPU double-fault stacks. Each TSS
   points IST1 at its CPU's stack. APs `ltr` their selector
   (`0x28 + cpu * 0x10`); scheduler activation writes the per-CPU `rsp0`.
3. **No post-SIPI table rewrite.** `init_gdt_tss` and `init_idt` are
   idempotent on the BSP. In scheduler builds the tables are built before
   SIPI, so the later `sched_prepare` call does not rewrite a GDT descriptor
   whose TSS bus bit is already set by an AP's `ltr`.
4. **arm64 AP vectors.** At timer tick 3, before recording timer-ok, each AP
   switches `VBAR_EL1` from the AP-only table to the shared user vector table.
   The boot CPU waits for timer-ok before creating AP user threads, so no user
   thread can be scheduled on an AP with the wrong vectors.
5. **`smp-user-smoke`.** A new feature creates one user thread on every online
   CPU, each with its own process and address space, using the hello/exit
   payload. It runs with 2 and 4 vCPUs on all four targets and requires N
   `funos-user: hello` and N `funos: task exit code=42` markers.

## Limitations

- Each AP user thread has its own process/address space. A shared address
  space/process spanning CPUs is not yet covered by this smoke.
- The payload only enters user mode, writes, and exits; loader/exec stress and
  cross-target blocking IPC remain.
- `KERNEL` and `SCHEDULER` remain global locks.

## Verification

- `make smp-user-smoke`: all four targets, 2/4 vCPUs.
- Existing `smp-sched-smoke`, `smp-tlb-smoke`, and arm64 `smp-ipc-smoke`
  remain green after the AP vector switch and per-AP TSS changes.
- `make ci`: exit 0 in 73 s, 95 host tests, no warnings.

## Remaining gate work

- Parallel loader/exec/exit stress.
- Cross-target blocking IPC.
- Scheduler lock split.
- Final IRQ/TLB stress and gate review. M4a remains blocked.
