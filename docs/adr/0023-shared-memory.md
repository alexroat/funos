# ADR-0023: Shared-memory objects and mappings (M3.2c3a)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: frame-owned SharedMemory objects, create/map syscalls, fixed user
  window, mapping lifetime, and teardown cooperation
- Related: ADR-0011/0019 (user address spaces/teardown), ADR-0015 (IPC object
  model), ADR-0020/0021 (spawn bootstrap capabilities)

## Context

The host-tested `SharedMemory` model tracked page count and mapping count but
had no physical frames, user mappings, or capability syscalls. M3 needs real
cross-process shared memory without freeing a shared frame when only one
process's private address space goes away.

## Decision

1. **User window.** ABI defines a fixed shared window at offset 512 MiB inside
   the process window (`USER_SHARED_BASE_64/32`) with `USER_SHARED_PAGES_MAX =
   4`. It is disjoint from the ELF code page and top-of-window stack.
2. **Frame ownership.** A kernel SharedMemory pool owns the physical frames,
   not any process page table. A capability with `MAP|READ|WRITE|DUPLICATE|
   MANAGE` names the object. `SYS_SHARED_CREATE(pages)` allocates zeroed frames,
   creates an object/capability, and returns its handle.
3. **Mapping.** `SYS_SHARED_MAP(handle)` maps all object pages into the current
   process at the fixed window, allocates page-table levels as needed, flushes
   the local TLB, increments the object mapping count, and returns the virtual
   base. At most one shared mapping is allowed per process in this increment.
   Child processes can receive the capability through the existing spawn
   bootstrap slots (spawn now accepts one or two initial capabilities; a second
   without a first is invalid).
4. **Lifetime.** Releasing the last capability marks the object released; frames
   are freed only when the mapping count is also zero. Process-slot destruction
   detaches the process mapping. `exec` detaches the old process's shared
   mapping when it replaces the address space. Private address-space teardown
   frees shared-window page-table pages but skips leaf frames in the shared
   window, because the SharedMemory object owns them.
5. **Bootstrap-slot correction.** Process-slot reuse previously left advanced
   capability-table generations in slots 1 and 2, breaking the fixed
   `0x8001`/`0x8002` bootstrap handles. Process creation now resets only those
   two slots to generation 1; other slots keep monotonic generations.
6. **Verification.** The kernel self-test creates/revokes a one-page shared
   object and requires the free-frame count to return to baseline. The arm64
   init supervisor creates/maps a page, spawns the static `shared` image with
   one shared-memory capability, waits for exit 7, and verifies the magic the
   child wrote before exiting. Address-space teardown runs while the parent
   still maps the page.

## Deferred

- Shared mapping on non-arm64 targets (ABI and capability creation compile and
  the create/revoke self-test runs on all four).
- Unmap/remap, more than one shared mapping per process, page-range granularity,
  non-fixed virtual placement, and mapping-size policy.
- Capability transfer over endpoints; sharing is only through spawn bootstrap
  slots today.
- Blocking wait and reply ordering (M3.2c3b).

## Consequences

- Cross-process shared memory is exercised end-to-end on the arm64 reference
  target without leaking or double-freeing shared frames.
- Shared frames are object-owned; process teardown and exec are aware of the
  special window. This is a deliberate first shape, not a general VM object.
