# ADR-0025: CPU topology discovery and QEMU SMP smoke matrix (M3.5a)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: BootInfo CPU topology, FDT `/cpus` and ACPI MADT discovery, custom
  arm64 DTB CPU nodes, `--smp` runner support, and 2/4-vCPU boot smoke
- Related: ADR-0009 (SMP gate), ADR-0004 (BootInfo), ADR-0014 (reference
  target), ADR-0018 (custom arm64 DTB/initrd)

## Context

M3 used SMP-ready foundations but started only the boot CPU. ADR-0009 requires
M3.5 to boot at least 2 and preferably 4 vCPUs on all four QEMU targets, with
per-CPU scheduling, AP bring-up, cross-core IPC/TLB shootdown, and stress tests.
The first step is trustworthy CPU topology and a QEMU matrix that actually
exposes multiple CPUs.

## Decision

1. **BootInfo CPU list.** `BootInfo` now carries up to four `CpuInfo` records
   (hardware MPIDR affinity or APIC/x2APIC id), a `CpuStartMethod`
   (`unknown`, `psci`, `apic`, `spin-table`), and a CPU-truncation flag.
   Truncation participates in the existing boot-info truncation failure path.
2. **ARM FDT discovery.** The FDT parser tracks a node-kind stack, recognises
   `/cpus`, reads its `#address-cells`, parses child CPU `reg` properties, and
   records `enable-method` from CPU/cpus nodes. QEMU virt reports MPIDR
   affinities 0..N-1 and `psci`.
3. **x86 ACPI/MADT discovery.** A bounded RSDP parser validates signatures and
   checksums, walks XSDT/RSDT, locates `APIC` (MADT), and records enabled Local
   APIC and x2APIC entries. PVH passes `rsdp_paddr` at start-info offset 32;
   Multiboot1 falls back to scanning the legacy 0xE0000..0x100000 window.
4. **Custom DTB path.** The arm64 custom DTB generated for initrd boot now
   includes `/cpus` with `cpu@N`, `reg`, `device_type`, `enable-method`, and a
   compatible string for N=1..4, because QEMU does not add CPU nodes to an
   externally supplied DTB. QEMU still supplies `/psci`.
5. **Runner matrix.** `tools/qemu.py` accepts `--smp N`; `make smp-smoke` boots
   each of x86_32, x86_64, arm32, and arm64 with 2 and 4 vCPUs and requires
   `funos: cpus=2/4` and the last CPU's hardware id (`cpu[1] id=0x1`,
   `cpu[3] id=0x3`).
6. **No AP bring-up yet.** In M3.5a the secondary vCPUs are still firmware-
   halted on ARM and waiting for SIPI/LAPIC setup on x86. The boot CPU sees the
   topology but only CPU0 executes kernel code. The topology and matrix are
   prerequisites for the next increment.

## Deferred

- PSCI `CPU_ON` and ARM secondary exception vectors/per-CPU stacks/timers.
- x86 INIT/SIPI/LAPIC and per-CPU state.
- Per-CPU scheduler/run queues, current-thread pointer, migration/IPI, TLB
  shootdown, atomic capability/object stress, and parallel service tests.
- Multiboot2 ACPI tag discovery (PVH and Multiboot1 cover the current QEMU x86
  paths); CPU hotplug, >4 CPUs, NUMA/heterogeneous topology.

## Consequences

- All four targets now expose their real QEMU CPU count and start method; a
  `-smp 4` boot is a verified baseline rather than an untested configuration.
- BootInfo grew by four CPU records; all parsers and the custom DTB path must
  keep it populated.
- The M3.5 gate remains open until secondary CPUs actually execute kernel code
  and the per-CPU/IPI/TLB/concurrency acceptance tests pass.
