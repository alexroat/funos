# ADR-0010: Kernel W^X mappings and direct-map policy (M2.2)

- Status: Accepted
- Date: 2026-12-16
- Scope: Kernel page tables, direct maps, W^X enforcement, and the M2.2 boundary
- References: ARM Architecture Reference Manual ARMv7-A/R edition (DDI 0406B),
  short-descriptor translation table format; Intel 64 and IA-32 / AMD64
  architecture manuals for PAE, NX, and x86_64 paging

## Context

M1 boots with temporary mappings: x86_32 has paging off, x86_64 uses a 4 GiB
identity map of writable/executable 2 MiB pages, and both ARM targets run with
the MMU off. Those mappings are adequate for serial bring-up but are not a
security boundary. M2 must establish kernel W^X and use the M2.1 frame allocator
for page-table storage before work on user mode can be meaningful.

The architectures differ in page-table format and in which CPUs the targets
must eventually support. x86_32 requires PAE for NX support. ARMv7 boards such
as i.MX6 and Orange Pi (Allwinner H3) do not have LPAE, so the ARM32 target
must use short descriptors. The M2 plan allows the kernel to remain
supervisor-mapped in every address space and does not require a high-half
relocation or KPTI yet; the final user/kernel virtual layout is still a
separate decision.

## Decision

1. **Kernel mappings are supervisor-only and identity-mapped in M2.2.** The
   kernel may be present in every address space. KPTI, high-half relocation,
   and the final user virtual layout are out of scope for this increment and
   must be decided in a separate ADR before user mode is implemented.
2. **W^X is an invariant of the normal kernel address space.** After the boot
   switch, kernel `.boot`/`.text` are read-only and executable, `.rodata` is
   read-only and non-executable, and `.data` through `.bss` is writable and
   non-executable. No kernel page may be both writable and executable.
   `.boot` is included in the executable range because it contains the early
   entry code.
3. **Self-checks and smoke gates.** Each architecture builds its final tables,
   validates the leaf permissions for every kernel section and the direct-map
   policy before switching, and prints `funos: mmu=wx` after the switch. The
   QEMU smoke suite requires that marker on all four targets. Actual user-fault
   containment tests are an M2.3 responsibility.
4. **x86_64.** A 4-level page table identity/direct-maps 4 GiB with 2 MiB
   supervisor RW/NX pages. The first 2 MiB is split into 4 KiB pages so the
   kernel image can carry section permissions. `EFER.NXE` is enabled; the CPU
   must advertise NX. The whole 4 GiB window is mapped for simplicity, including
   non-RAM physical regions; MMIO cacheability must be revisited before the
   kernel or drivers rely on MMIO through this map.
5. **x86_32.** PAE (3-level) paging uses the same 4 GiB direct-map shape and
   the same first-2-MiB 4 KiB split. PAE and NX are hard requirements of this
   target; the QEMU test CPU changes from `qemu32` to `qemu64` so the 32-bit
   image runs on a CPU with PAE+NX. CR0.WP enforces read-only pages for
   supervisor writes.
6. **arm64.** A 4 KiB-granule, 48-bit-VA, 4-level stage-1 tree is installed in
   TTBR0 with TTBR1 walks disabled. Usable RAM is identity/direct-mapped as
   Normal memory, RW/NX; the kernel's 2 MiB block is split into 4 KiB pages for
   W^X; the PL011 UART is a 4 KiB Device-nGnRnE, supervisor-only page. Caches
   remain disabled at this increment.
7. **arm32.** Short descriptors are used deliberately (no LPAE dependency).
   TTBCR.N = 0 selects one 16 KiB first-level table for the whole 4 GiB
   address space; it is allocated as four contiguous 4 KiB frames aligned to
   16 KiB. Usable RAM is mapped with 1 MiB sections (Normal WB/WA, supervisor
   RW/NX); the kernel's 1 MiB section is split into 4 KiB small pages for W^X;
   the PL011 UART is a 1 MiB Device section. Domain 0 is a Client domain so AP
   permissions are enforced. SCTLR.AFE and SCTLR.TRE are cleared so AP[0] and
   the TEX/C/B memory encodings have their architectural meaning. Caches remain
   disabled.
8. **Page-table storage.** Page-table frames come from the M2.1 frame
   allocator and are zeroed before use. Hardware roots that require contiguous
   aligned storage use the host-tested contiguous aligned allocation primitive
   added to `funos-kernel-core`; this currently applies to the ARM32 16 KiB L1
   table and is a foundation for later DMA/IOMMU work.
9. **Bootstrap window.** The architectural entry still starts with the M1
   bootstrap map (x86) or MMU off (ARM). That window ends before `boot OK` and
   is not the normal address-space model. It should be reduced further when
   the user-mode increment makes that worthwhile.
10. **No borrowed kernel code.** Page-table layouts were derived from the named
    architecture manuals. No Linux kernel or QEMU source was copied into the
    kernel; QEMU remains the test environment.

## Consequences

- The kernel image must fit its permission-splitting window: 2 MiB on x86 and
  arm64, 1 MiB on arm32. Linker asserts enforce this at link time.
- x86 direct maps include MMIO as Normal WB NX. The kernel must not start using
  device registers through that map without adding explicit cacheability or a
  narrower map. ARM direct maps are deliberately narrow (RAM plus UART), so
  GIC/timer/other device mappings must be added explicitly when needed.
- ARM caches are still off. Enabling them later requires cache maintenance,
  memory-attribute review, and new tests; no performance claim is made for
  ARM yet.
- The x86_32 target is no longer bootable on CPUs without PAE/NX. This is a
  deliberate security requirement, not an accidental runner change.
- The kernel remains mapped in every address space and there is still no user
  mode, no per-process address space, and no guard page. Those, plus an ADR for
  the user/kernel virtual layout, are the next M2 increment.
- QEMU/TCG timings remain correctness evidence only; image-size and boot-time
  baselines are recorded in `docs/metrics.md`.
