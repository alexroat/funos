# M3.5 SMP gate plan

Status: **CLOSED GREEN (2026-12-18)** per ADR-0046. The ADR-0042 reopening is
complete: M3.5h removed `SCHEDULER`, M3.5i removed `KERNEL`, and M3.5j fixed and
stressed concurrent TLB initiators. M4a is complete and accepted (ADR-0057): M4a.1 (boot handoff and
virtio-mmio discovery), M4a.2 (endpoint capability transport), M4a.3a
(device directory/capabilities/MMIO), M4a.3b1 (DMA/surface buffers),
M4a.3b2 (per-device GIC IRQ delivery), M4a.4 (VirtIO MMIO and display), M4a.5
(virtio-input/input), M4a.6 (terminal/visual shell), and M4a.7 (x86_64 user
boot/virtio-pci/visual) are complete; post-acceptance remediation (x86_64
PCI INTx/PIC, separate device-manager service, terminal scrollback/QMP Shift,
x86_64 exec-smoke) is complete (ADR-0058..0061); see `docs/m4a-plan.md`.

## Acceptance

All four QEMU targets boot and run with 2–4 vCPUs; APs start via PSCI/APIC;
per-CPU scheduler/timer/stacks; cross-core IPC and wakeups; TLB shootdown;
capability/object refcounts and documented locking; stress tests including
parallel spawn/exec/exit, shared-memory/TLB and IRQ cases; `-smp 1` still
passes. The original "no permanent big kernel lock" criterion (ADR-0009/0028)
was deferred by ADR-0041; ADR-0042 reopened it. M3.5h removed `SCHEDULER` and
M3.5i removed `KERNEL`, leaving documented narrower process/capability/object
and thread-table domain locks. M3.5j completed concurrent TLB initiator
hardening; ADR-0046 closes the gate GREEN.

## Increments

- **M3.5a CPU topology and SMP smoke matrix (complete 2026-12-17):** BootInfo
  CPU list/start method, FDT `/cpus` and ACPI MADT parsing, custom arm64 DTB
  CPU nodes, `--smp` runner option, and 2/4-vCPU boot checks on all four
  targets. See ADR-0025.
- **M3.5b Per-CPU online state and arm64 AP bring-up (complete 2026-12-17):**
  boot-index matching, per-CPU online bitmask, four secondary stacks, HVC PSCI
  `CPU_ON`, AP MMU enable, online markers, and AP idle parking. See ADR-0026.
- **M3.5c1 Per-CPU timer/GIC and AP IRQ foundation (complete 2026-12-17):**
  shared GICv2/generic-timer module, AP-local PPI setup, minimal AP vectors,
  per-CPU tick/ready state, and boot-time timer evidence. See ADR-0027.
- **M3.5c2 Per-CPU scheduler and current-thread state (complete 2026-12-17):**
  global thread table + per-CPU run queues/current threads, owner-CPU pinning,
  AP idle threads, pinned AP workers, and scheduler locking documented. See
  ADR-0028.
- **M3.5c3 Reschedule IPI and idle-target wakeup (complete 2026-12-17):**
  GIC SGI reschedule IPI, pending-IPI coalescing, remote create/wake kicks,
  boot/AP IRQ classification, and exact IPI-count evidence. See ADR-0029.
- **M3.5d1 x86_64 INIT/SIPI AP bring-up (complete 2026-12-17):**
  low-memory real/protected/long-mode trampoline, per-AP stacks, LAPIC
  INIT/SIPI, online markers, and PIC/PIT compatibility. See ADR-0030.
- **M3.5d2 x86_64 LAPIC timer, IPI, and per-CPU scheduler (complete
  2026-12-17):** shared GDT/IDT on APs, local LAPIC timer, ICR reschedule IPIs,
  and x86_64 `smp-sched-smoke`. See ADR-0031.
- **M3.5e1 arm32/x86_32 AP bring-up (complete 2026-12-17):** arm32 PSCI
  CPU_ON, x86_32 INIT/SIPI low-memory trampoline, per-AP stacks, LAPIC fixmap,
  and all-target AP online smoke. See ADR-0032.
- **M3.5e2 arm32/x86_32 per-CPU timer, scheduler, and IPI (complete
  2026-12-17):** shared AP GDT/IDT or vectors, LAPIC/GIC timers, scheduler
  entry, and SGI/ICR reschedule IPIs on both 32-bit targets. See ADR-0033.
- **M3.5f Cross-core TLB shootdown, IPC/wakeup migration, and concurrency
  hardening.**
- **M3.5g Stress/acceptance matrix, metrics, docs, and gate review.**
- **M3.5h Scheduler lock split (complete 2026-12-18):** `THREADS` plus
  per-CPU `RUNQUEUES`. See ADR-0043.
- **M3.5i Process/capability/object lock split (complete 2026-12-18):**
  `KERNEL` removed; `PROCESSES`, per-process `CAPS`, and `OBJECTS` locks with
  documented ordering. See ADR-0044.
- **M3.5j Concurrent TLB initiator hardening and stress (complete 2026-12-18):**
  GICv2 IAR source CPUID mask and all-CPU `smp-tlb-multi-smoke`. See ADR-0045.
- **M3.5k Reopened gate review (complete 2026-12-18):** M3.5 is GREEN per
  ADR-0046; M4a is unblocked.

## Evidence

- M3.5a: `make smp-smoke` passes `-smp 2` and `-smp 4` on x86_32, x86_64,
  arm32, and arm64; `make ci` includes it and passed in 102 s with 90 host
  tests.
- M3.5b: `make ap-smoke` brings CPU1..3 online on arm64 with `-smp 2/4`;
  `make ap-init-smoke` runs init/shared-memory/notification/shell with two
  vCPUs and requires `funos: smp online=2`. APs park in WFE; no per-CPU
  scheduler/timer/IPI yet. `make ci` passed in 77 s with 90 host tests on the
  M3.5b code.
- M3.5c1: arm64 APs install their own vectors, enable their banked GICv2 timer
  PPI, and take local timer interrupts. `make ap-smoke` requires
  `funos: cpu N timer ok` and `funos: smp ap_timers=1/3`; the init/shell path
  still passes with two vCPUs. APs still do not run scheduler threads.
  `make ci` passed in 63 s with 90 host tests.
- M3.5c2: `SmpScheduler` adds per-CPU run queues/current threads with a global
  thread table and owner-CPU pinning. APs enter their own scheduler and pinned
  workers run on CPU1..N; `make smp-sched-smoke` requires `sched worker` and
  `funos: smp sched ok` with 2/4 vCPUs. Host tests cover per-CPU scheduling.
  `make ci` passed in 81 s with 94 host tests.
- M3.5c3: GIC SGI 0 carries reschedule IPIs; remote thread creation/wakeup posts
  a pending bit and kicks an idle target. `make smp-sched-smoke` additionally
  requires exact `funos: smp ipi=1` / `=3` markers. `make ci` passed in 63 s
  with 94 host tests.
- M3.5d1: `make ap-smoke` now also boots x86_64 with 2/4 vCPUs via LAPIC
  INIT/SIPI and requires `funos: cpu 1/3 online` plus `smp online=2/4`. The
  x86_64 PIT scheduler still passes with the LAPIC enabled. `make ci` passed in
  64 s with 94 host tests.
- M3.5d2: x86_64 APs load the shared GDT/IDT, run a 100 Hz QEMU LAPIC timer,
  enter the per-CPU scheduler, and receive ICR reschedule IPIs.
  `make smp-sched-smoke` now covers arm64 and x86_64 with exact IPI counts.
  `make ci` passed in 63 s with 94 host tests.
- M3.5e1: arm32 APs start via PSCI HVC CPU_ON and x86_32 APs via LAPIC
  INIT/SIPI; `make ap-smoke` now requires `funos: cpu 1/3 online` plus
  `smp online=2/4` on all four targets. `make ci` passed in 65 s with 94 host
  tests.
- M3.5e2: all four targets now run per-CPU schedulers, local timers, and
  reschedule IPIs; `make smp-sched-smoke` exercises 2/4 vCPUs on each with
  workers, timer evidence, and exact IPI counts. `make ci` passed in 60 s with
  94 host tests.
- M3.5f1: cross-core TLB shootdown rendezvous with per-CPU IPI acks and a
  match mask; all-target SMP self-test plus real SMP user-page TLB tests on
  arm64/x86_64/x86_32. arm32 four-vCPU user-task TLB stress then exposed a
  shared IRQ-mode stack, fixed by f2a. `make ci` passed in
  73 s with 94 host tests.
- M3.5f2a: arm32 per-CPU IRQ stacks fix the four-vCPU user-task/TLB
  instability; arm32 returns to `make smp-tlb-smoke` with 2/4 vCPUs. `make ci`
  passed in 61 s with 94 host tests.
- M3.5f2b: arm64 cross-core notification wakeup with a CPU1 test worker waking
  a CPU0 blocked user thread; locking inventory and concurrent refcount test;
  `make smp-ipc-smoke` 2/4. `make ci` passed in 95 s with 95 host tests.
- M3.5f2c: per-AP x86 TSS/GDT, AP `ltr`, per-CPU RSP0/ESP0, arm64 AP user
  vectors, and all-target `smp-user-smoke` 2/4. `make ci` passed in 73 s with
  95 host tests.
- M3.5f2d: arm64 initrd exec stress with two processes per online CPU and 4/8
  processes at 2/4 vCPUs. `make ci` passed in 81 s with 95 host tests.
- M3.5f2e: cross-target blocking IPC, arm32 full SVC frame, and all-target
  notification wakeup smoke 2/4. `make ci` passed in 39 s with 95 host tests.
- M3.5f2f: arm64/32-bit IRQ/TLB stress with 64 TLB shootdowns and AP workers
  under timer/IPI load. `make ci` passed in 89 s with 95 host tests.
- M3.5h: scheduler lock split; all SMP smokes passed. `make ci` passed in 116 s
  with 96 host tests.
- M3.5i: process/capability/object lock split; task self-tests and full SMP
  matrix passed. `make ci` passed in 80 s with 99 host tests and 0 warnings.
- M3.5j: GICv2 IAR source-CPUID fix and all-CPU TLB stress on all four targets;
  `make smp-tlb-multi-smoke` passes 2/4 vCPUs; `make ci` passed in 120 s with
  99 host tests and 0 warnings.
- M3.5k: reopened gate review (ADR-0046); M3.5 is GREEN; M4a unblocked.
