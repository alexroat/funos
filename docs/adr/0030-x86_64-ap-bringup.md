# ADR-0030: x86_64 INIT/SIPI AP bring-up (M3.5d1)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: x86_64 low-memory AP trampoline, LAPIC INIT/SIPI, per-AP stacks, and
  AP online verification
- Related: ADR-0009 (SMP gate), ADR-0025 (CPU topology), ADR-0031 successor
  x86_64 per-CPU timer/scheduler work

## Context

x86_64 topology is already discovered through ACPI MADT, but only the BSP
executes kernel code. The SMP gate requires AP bring-up on all four targets.
x86_64 APs start in real mode after INIT/SIPI, so they need a low-memory
real-mode trampoline that enters long mode and then reaches the W^X kernel.

## Decision

1. **Low-memory trampoline.** An assembly trampoline linked in
   `.text.ap_trampoline` is copied to physical 0x8000; SIPI vector 0x08.
   It builds its own flat GDT, enables PE, PAE, LME/NXE and paging with the
   boot identity PML4, then far-jumps to 64-bit code.
2. **Kernel entry.** The long-mode stage reads the APIC id via CPUID leaf 1,
   indexes a 256-entry stack-top table, loads the W^X kernel root and jumps to
   a kernel-text entry that switches CR3 from the boot identity root to the
   kernel root. Per-AP stacks are 16 KiB in BSS; the stack table is BSS-backed.
3. **BSP APIC and INIT/SIPI.** The BSP enables its xAPIC, configures LINT0 as
   ExtINT so the legacy PIC/PIT path keeps working, and sends a broadcast INIT
   then two broadcast SIPIs using the all-excluding-self shorthand. A short
   port-0x80 delay separates INIT and SIPI and the two SIPI attempts.
4. **AP online.** Each AP prints `funos: cpu N online`, marks its per-CPU
   online bit, and parks in `cli; hlt`. The boot CPU waits for all BootInfo
   CPUs before continuing. APs do not yet load an IDT/TSS, enable a LAPIC
   timer, handle IPIs, or enter the scheduler.
5. **PIC/PIT compatibility.** `timer_ack` now sends the PIC EOI and, when the
   local APIC is enabled, a LAPIC EOI. x86_64 scheduler/PIT smokes are checked
   with APs online to catch LINT0 routing regressions.

## Verification

- `make ap-smoke` now covers x86_64 with `-smp 2` and `-smp 4`, requiring the
  last AP's online marker and `funos: smp online=2/4`.
- x86_64 `sched-smoke` continues to pass with 1 and 2 vCPUs while the LAPIC is
  enabled.
- `make ci` remains the gate. Host tests remain 94.

## Deferred

- Per-AP LAPIC timer, local IDT/TSS, and x86_64 per-CPU scheduler integration.
- x86_64 reschedule/service IPIs through the LAPIC ICR.
- x86_32 and arm32 AP bring-up, TLB shootdown, scheduler lock split, and final
  stress. M4a remains blocked.
