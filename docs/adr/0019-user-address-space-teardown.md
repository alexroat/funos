# ADR-0019: User address-space teardown and VM self-test (M3.3b1)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: freeing private user page tables/leaf frames, wiring teardown into the
  dead-thread reaper, and a kernel VM self-test
- Related: ADR-0011 (user layout/guard pages), ADR-0018 (ELF loader/initrd),
  ADR-0013/0016 (process/capability lifetime)

## Context

M3.3a can load and run a user ELF, but the kernel still leaked the user page
tables and user data pages of every task that exited. The thread reaper already
returned kernel stacks; M3.3 process lifecycle and spawn/exec cannot be built on
leaked address spaces.

## Decision

1. **Owner and ordering.** In the current single-thread-per-process M3 model,
   the thread's `address_space` root is the sole owner of its user page tables.
   The timer reaper may reclaim a dead, non-current thread only after it has
   been switched out; at that point it frees the kernel stack and then the
   private user address space. The target root must not be active.
2. **Private-tree teardown.** Each architecture implements
   `destroy_user_address_space(root)` by walking only the process-private user
   branch, freeing leaf frames, intermediate page-table frames, and finally the
   root frame. Kernel entries copied into the root are never freed:
   - x86_64: PML4 user slot -> PDPT -> PD -> PT leaves;
   - x86_32: PDPT user slot -> PD -> PT leaves;
   - arm64: L0 user slot -> L1 -> L2 -> L3 leaves;
   - arm32: L1 user range -> L2 leaves; the root is the 16 KiB four-frame L1
     table.
   Huge/block leaves are not used by the current user mapper and are skipped.
3. **Reaper integration.** `release_thread_resources` frees the kernel stack
   and, when `address_space != 0`, calls the architecture teardown after the
   scheduler lock is dropped. The frame allocator is already IRQ-safe for this
   timer-context path.
4. **Self-test.** Every architecture exposes a task-smoke
   `vm_teardown_self_test`: record free frame count, create a private user
   address space, map one user page, destroy the address space, and require the
   free frame count to return to its starting value. The kernel prints
   `funos: vm self-test ok`; task-smoke, task-ipc-smoke, and init-smoke require
   it on arm64 (task-smoke runs it on all four targets).
5. **Scope limitation.** Shared address spaces/multi-threaded processes are not
   supported yet; a shared root needs a separate reference/lifetime mechanism.
   Process-table/address-space ownership and `spawn`/`exec`/`wait` are the next
   increments. The current teardown is local to the boot CPU.

## Consequences

- Exiting/faulting user tasks no longer leak page tables and leaf frames.
- The loader/teardown pair is symmetric and the VM self-test catches missing
  page-table/leaf frees on all four targets.
- Spawn and exec can create private address spaces once process lifecycle is
  wired; shared memory mapping must add explicit mapping/refcount ownership
  rather than reusing this private-tree destructor blindly.
