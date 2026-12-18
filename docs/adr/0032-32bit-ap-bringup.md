# ADR-0032: arm32 and x86_32 AP bring-up (M3.5e1)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: arm32 PSCI CPU_ON, x86_32 low-memory AP trampoline, per-AP stacks,
  LAPIC fixmap, and AP online verification
- Related: ADR-0009 (SMP gate), ADR-0025 (CPU topology), ADR-0030 (x86_64 AP
  bring-up), ADR-0032 successor per-CPU 32-bit timer/scheduler work

## Context

After M3.5d2, arm64 and x86_64 run APs, but arm32 and x86_32 still execute only
the boot CPU. Both targets need AP bring-up before per-CPU timers/schedulers
and the remaining SMP gate work.

## Decision

1. **arm32 PSCI.** The BSP calls PSCI `CPU_ON` via HVC with function id
   `0x84000003`, the target MPIDR, the ARM-mode entry address, and the BootInfo
   CPU index. APs select a 16 KiB BSS stack, enable the shared short-descriptor
   MMU root (TTBCR/TTBR0/DACR/SCTLR), mark online, and park in WFI. The
   trampoline assembly uses `.arch_extension virt` so the assembler accepts HVC.
2. **x86_32 INIT/SIPI.** A real/protected-mode trampoline is copied to
   physical 0x8000 (SIPI vector 0x08). APs read their APIC id via CPUID, select
   a 16 KiB per-AP stack, and jump to a kernel-text entry. That entry calls Rust,
   which enables PAE/NXE/paging with the shared kernel root.
3. **x86_32 LAPIC fixmap.** The physical LAPIC page (0xFEE00000) lies in the
   x86_32 user window (3-4 GiB). The kernel maps it supervisor-only at virtual
   0x000F0000 by replacing one 4 KiB entry in the existing first-2 MiB kernel
   page table. User address spaces share that lower page table and preserve the
   mapping. The BSP uses the fixmap for LAPIC INIT/SIPI while keeping PIC/PIT
   delivery through LINT0 ExtINT; `timer_ack` sends the LAPIC EOI when enabled.
4. **Scope.** APs on both 32-bit targets print `capax: cpu N online`, mark
   themselves online, and park (WFI on arm32; CLI/HLT on x86_32). They do not
   yet have per-CPU timers, vectors/IDTs, or scheduler participation.
5. **Smoke coverage.** `make ap-smoke` now runs all four targets with
   `-smp 2` and `-smp 4`, requiring the last AP's online marker and
   `capax: smp online=2/4`. x86_32 PIT scheduler tests are also checked with
   the LAPIC enabled.

## Verification

- `make ap-smoke` passes on arm64, x86_64, arm32, and x86_32 with 2/4 vCPUs.
- x86_32 `sched-smoke` still passes with APs online and the LAPIC enabled.
- `make ci` remains the gate. Host tests remain 94.

## Deferred

- arm32 per-CPU GIC/timer/vector and scheduler entry; x86_32 per-AP LAPIC
  timer/IPI/IDT and scheduler entry.
- Per-AP TSS/user-mode scheduling on x86 targets.
- Cross-core TLB shootdown, scheduler lock split, and final parallel
  loader/exec/exit stress. M4a remains blocked.
