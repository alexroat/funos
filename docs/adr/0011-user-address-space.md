# ADR-0011: User address-space layout, guard pages, and minimal syscall ABI (M2.3)

- Status: Accepted
- Date: 2026-12-16
- Scope: M2.3 user/kernel virtual layout, per-process roots, guard pages, and the
  first syscall interface
- Related: ADR-0005 (security gate), ADR-0009 (SMP-ready), ADR-0010 (kernel W^X)

## Context

M2.2 enforces W^X for the kernel, but the kernel still runs alone in its
identity/direct mapping. M2.3 needs per-process address spaces, guard pages,
user mode, and the first isolation tests. The kernel must remain
supervisor-mapped in every address space for M2; high-half relocation and KPTI
are not required yet.

The layout must work on 64-bit targets with a large canonical low-half address
space and on 32-bit targets whose entire 4 GiB VA range is the paging space.
On 32-bit targets the kernel's direct map and the user window cannot occupy the
same virtual address. The decision therefore has an explicit M2 limitation:
until a high-half kernel mapping exists, the 3-4 GiB user window cannot also be
used for the 32-bit physical direct map.

## Decision

1. **Kernel mappings remain supervisor-only in every user root.** There is no
   KPTI in M2. Kernel code/data and the kernel direct map are present in each
   process root at the same virtual addresses as in the kernel root, but never
   carry the user-accessible bit at any level.
2. **User window.** Every process gets a 1 GiB private user window:
   - 64-bit targets (`x86_64`, `arm64`): base `0x0000_0100_0000_0000` (1 TiB),
     window `[1 TiB, 1 TiB + 1 GiB)`.
   - 32-bit targets (`x86_32`, `arm32`): base `0xC000_0000` (3 GiB), window
     `[3 GiB, 4 GiB)`.
   The first and last 4 KiB pages of the window are guard pages and must never
   be mapped. Per-process code/data/stack mappings live inside the window.
   The initial test layout puts code at `base + 4 KiB` and maps a stack page
   immediately below the top guard page.
3. **Kernel direct map cannot overlap the user window.** On 32-bit targets the
   kernel direct map is restricted to physical addresses below 3 GiB. Physical
   frames in `[3 GiB, 4 GiB)` are reserved and unavailable to the frame
   allocator on those targets. This is accepted M2 debt: it loses that physical
   RAM range on a 32-bit machine and must be revisited with a high-half kernel
   mapping or a per-board layout before such hardware is supported. The QEMU
   targets and the named ARMv7 board directions (i.MX6, Orange Pi) use RAM
   below 3 GiB. 64-bit targets have no such restriction because their user
   window is far above the 4 GiB physical window.
4. **Per-process roots.** Each process owns its user page-table subtree; user
   mappings are private by default. The root also contains the kernel mappings
   (shared page-table structure where possible, supervisor-only).
   - x86_64: user branch in PML4 entry 2.
   - x86_32 PAE: user branch in PDPT entry 3.
   - arm64: user branch in L0 entry 2 (TTBR0).
   - arm32: user branch in L1 entries `0xC00..0xFFF` (one 16 KiB L1 table).
   The page-table code validates that a mapping is inside the user window,
   refuses guard pages, and refuses to create user mappings outside the user
   branch.
5. **User permissions are W^X.** User code is read-only and executable; user
   data and stack are writable and non-executable. Guard pages are absent, not
   merely read-only. User mappings can never map kernel memory, MMIO, or a
   physical frame without an explicit frame allocation by the kernel.
6. **No user pointer is trusted.** The kernel validates every range against the
   active address space before copying from or to user memory; a cross-page
   range must have every page present and user-accessible. Until the first
   full `copy_from_user`/`copy_to_user` API is grown, the test `write` syscall
   uses a checked read-only copy.
7. **First syscall ABI.** The initial native syscall numbers are:
   - `write(fd, ptr, len) = 1`: only fd 1 (debug serial) in M2.3; returns the
     number of bytes written, or an error.
   - `exit(code) = 2`: ends the calling process and does not return.
   Register conventions:
   - x86_64 `int 0x80`: RAX number, RDI/RSI/RDX arguments, RAX result.
   - x86_32 `int 0x80`: EAX number, EBX/ECX/EDX arguments, EAX result.
   - arm64 `svc #0`: X8 number, X0/X1/X2 arguments, X0 result.
   - arm32 `svc #0`: R7 number, R0/R1/R2 arguments, R0 result.
   Negative results are errors; the first implementation uses `-1` for a bad
   file descriptor or invalid user range. These two calls are scaffolding for
   M2 functions, not a declaration of the final POSIX/native service API. The
   x86 software-interrupt path is also a bring-up choice and can be replaced by
   `syscall`/`sysret` or another entry stub later without changing numbers.
8. **M2.3 test path.** The embedded user payload is test-only behind the
   `user-smoke` Cargo feature while there is no initrd/ELF loader. Normal
   kernels continue to boot without running it. The payload is copied into a
   user frame, not executed from kernel memory. The first vertical slice is
   x86_64; the other targets follow with the same layout and syscall numbers.
9. **Interrupt/syscall entry state.** The first x86_64 slice gets a TSS for the
   ring-3-to-ring-0 stack switch, an IDT with synchronous-exception and
   `int 0x80` gates, and a dedicated kernel entry stack. Normal kernel pages
   remain supervisor-only in the user root. Interrupts stay disabled; only
   synchronous exceptions and the two syscalls are in scope.
10. **Fault semantics in the first slice.** A user #PF is caught by the kernel
    and must not corrupt kernel memory. Before the thread/scheduler increment,
    the feature-gated boot test may halt after recording the exit or fault;
    making the fault terminate only the offending task and continuing other
    tasks is the M2.4/M2.5 (increments D/E) gate, not an M2.3 claim.

## Verification note (M2.5)

All four targets now have feature-gated tests for the two pointer/guard
invariants:

- `task-guard-smoke` reads the top stack guard page (the start of the absent
  page at `USER_STACK_TOP`) from user mode. The kernel reports the guard-page
  fault, terminates only that task, and continues with idle.
- `task-badptr-smoke` passes the guard-page address to `write`. The active
  address-space walk rejects the copy, returns `SYSCALL_ERROR`, and the user
  task exits with code 7; the kernel does not fault.

The guard page remains an architectural invariant. `task-multi-smoke` also runs
two user tasks with distinct address spaces at the same virtual addresses: one
guard-faults and the other exits 42, so per-thread TTBR0/CR3 switching is
exercised. A TLB-shootdown interface for modifying a live mapping remains
pending.

### Local TLB-shootdown interface (M2.5)

`task-tlb-smoke` unmaps a live user stack page and requires a fault in that page
after the local TLB invalidation. The M2 interface is single-CPU: it invalidates
the local TLB only when the modified root is active. Cross-CPU IPI shootdown is
deferred to the SMP gate (ADR-0009). The test also fixed the arm32 IRQ return PC
to `LR_irq - 4`, matching the standard IRQ return sequence.

## Consequences

- The user virtual layout is fixed and non-relocatable and has no ASLR in M2.
- On 32-bit targets, RAM in `[3 GiB, 4 GiB)` is unavailable for M2. A high-half
  kernel or per-board user layout must replace this before general 32-bit
  hardware with RAM in that range is claimed.
- Guard pages are an architectural invariant of the layout; a future ELF/loader
  must reject mappings that violate them.
- The initial syscall path uses explicit register conventions and software
  interrupts/`svc`. It is deliberately small and can be replaced without
  changing the numbers, but its user-pointer validation must remain.
- Per-process roots do not yet have a process/task object; the first slice
  demonstrates root creation, user mapping, privilege transition, and the
  syscall/fault path. Scheduling, task kill, and multiple simultaneous user
  tasks remain M2.4/M2.5.
- The x86_64 first slice adds GDT/TSS/IDT machinery and an embedded test
  payload. This is feature-gated and does not change the normal headless boot
  path.
- As of 2026-12-16 all four targets implement the feature-gated slice. arm64
  uses VBAR_EL1/lower-EL AArch64 vectors and arm32 uses VBAR plus a banked
  SVC/Abort entry path; layouts and syscall numbers match this ADR.
