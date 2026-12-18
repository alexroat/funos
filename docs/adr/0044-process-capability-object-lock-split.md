# ADR-0044: M3.5i process/capability/object lock split

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: remove the global `KERNEL` lock; introduce process, per-process
  capability, and object locks with documented ordering
- Related: ADR-0042 (M3.5 reopened), ADR-0043 (scheduler lock split),
  ADR-0028 (per-CPU scheduler), ADR-0009 (SMP gate)

## Context

ADR-0042 reopened M3.5 to remove the temporary global `SCHEDULER` and `KERNEL`
locks. M3.5h removed the combined scheduler lock. The process/capability/object
domain still serialized on one `KERNEL` lock for process lifecycle, capability
tables, object lifetimes, endpoints, notifications, shared memory, and process
waiters.

## Decision

1. **Remove `KERNEL`.** There is no longer a single kernel-wide process/object
   lock.
2. **`PROCESSES`** (`IrqLock<Option<ProcessMetaTable>>`) protects process
   lifecycle metadata: active state, Running/Exited state, exit code, the
   process's Process-object id, the shared-memory mapping slot, and the
   per-process child wait queue.
3. **`CAPS[p]`** (`IrqLock<CapabilitySpace<32>>`) protects one process's
   capability space. Capability lookup, duplication, revocation, creation, and
   teardown use the owning process's lock. The bootstrap slots retain the M3
   generation-1 contract on process reuse.
4. **`OBJECTS`** (`IrqLock<Option<ObjectState>>`) protects the object table and
   its reference counts plus the endpoint, notification, and shared-memory
   payloads. Capability operations that need object lifetime hold `CAPS[p]` and
   then `OBJECTS`.
5. **Lock order:** `PROCESSES -> CAPS[p] -> OBJECTS`, `CAPS[p] -> OBJECTS`, and
   `PROCESSES -> OBJECTS`. A wake from an endpoint/notification operation holds
   `CAPS[p] -> OBJECTS` while taking `THREADS -> RUNQUEUES[cpu]`. No path takes
   `PROCESSES` or `CAPS` while holding `OBJECTS`; no path holds two `CAPS`
   locks at once.
6. **Initial capability installation** holds the parent `CAPS`, retains
   temporary object references, releases the parent lock and `OBJECTS`, then
   locks the child `CAPS` and installs. This avoids nested capability-space
   locks while keeping object lifetime safe.
7. **Object cleanup** uses the final-reference reports added in M3.5i
   preparation. `ObjectTable::release_report`, `CapabilitySpace::revoke_report`,
   and `CapabilitySpace::release_all_report` tell the kernel exactly when an
   endpoint, notification, shared record, or Process object becomes
   unreachable. Endpoint/notification payload used bits and shared records are
   reset under `OBJECTS`; freed Process ids are handled after `OBJECTS`,
   `CAPS`, and `PROCESSES` are released.
8. **Process-object lifecycle:** `mark_exited` records the exit status and wakes
   the process's child waiters. A Process object held by a parent keeps the
   exited process metadata alive; its final release calls
   `maybe_release_process`, which tears the process down when the object is no
   longer live. A stale Process-object id is cleared without blocking a running
   process.
9. **Shared memory:** the per-process mapping slot lives in `PROCESSES`; shared
   records live under `OBJECTS`; mapping/detach uses
   `PROCESSES -> CAPS[p] -> OBJECTS` and `PROCESSES -> OBJECTS` respectively.
10. The combined `SmpScheduler` and `ProcessTable` kernel-core types remain
    host-test models. The kernel scheduler and process paths use the split
    state directly.

## Current limits

- `PROCESSES` and `OBJECTS` remain global **domain** locks, and `THREADS`
  remains the narrower global thread-table lock accepted in ADR-0043.
  Endpoint/notification/shared operations hold `OBJECTS` while they access the
  object payload, so IPC operations on different objects still serialize on
  that object-domain lock. Per-object endpoint/notification locks are a future
  scalability item; they are not required by the reopened objective's
  process/capability/object split.
- Concurrent TLB shootdown initiators remain the next increment (M3.5j).
- M4a remains blocked until the reopened M3.5 gate is green.

## Verification

- `make ci`: exit 0 in 80 s, 0 warnings, 99 host tests (23 ABI + 76
  kernel-core), all four kernel builds, and the full smoke/SMP matrix.
- `task-smoke` runs the capability, IPC, process, shared-memory, and VM
  self-tests on all four targets; the process test covers child wait,
  exit/reap, handle revocation, shared-frame release, and final teardown.
- SMP smokes run at 2/4 vCPUs on x86_32, x86_64, arm32, and arm64, including
  blocking IPC, cross-core wakeup, exec stress, and TLB/IRQ stress.
