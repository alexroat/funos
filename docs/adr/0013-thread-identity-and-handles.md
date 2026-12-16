# ADR-0013: Thread identity, handles, and capability/IPC representation (M3 preconditions)

- Status: Proposed (design constraints; implementation in M3)
- Date: 2026-12-16
- Scope: Scheduler-internal thread identity, user-visible handles, capability
  tables, IPC object lifetime, and error taxonomy
- Related: ADR-0005 (security/performance gates), ADR-0009 (SMP-ready),
  ADR-0012 (M2.4 scheduler), ADR-0011 (user address spaces), ADR-0014
  (arm64 reference target)

## Context

M2.4's scheduler owns a fixed-capacity per-CPU `ThreadId(u16)` table. That id
is a scheduler index used by `funos-kernel-core::sched` and by the target
trap-frame code. It is not a stable object identity: slots are reserved,
recycled, and marked dead, and the current smoke path parks a dead/blocked
thread until the next timer tick. M2.4 needs this shape to bring up timer
preemption, but it must not become the user ABI or the capability model.

M3 adds endpoints, notifications, service restart, and a user-visible thread
handle. Those require decisions about object identity, generation, rights,
reference counts, and revocation before endpoint code hardens around the
wrong representation. `SYSCALL_ERROR = u64::MAX` is also a bring-up
placeholder, not a final error taxonomy.

## Decision

1. **Scheduler ids are private.** `ThreadId` (and any future per-CPU run-queue
   index) stays internal to the kernel scheduler. It is never returned by a
   syscall or encoded in an IPC message. A user-visible thread handle will be a
   capability referring to a global thread object; the ABI carries the handle,
   not the scheduler id.
2. **Global thread objects and per-CPU queues are separate.** Before endpoints,
   the thread control block, kernel stack ownership, and run-queue membership
   become distinct state. A thread object has a lifecycle independent of the
   CPU that last ran it. The scheduler may recycle a run-queue slot only with a
   generation that invalidates stale internal references. A stack is tracked
   with its thread and reclaimed when the thread object and all references are
   gone.
3. **Explicit reschedule requests.** Blocking and termination request a
   reschedule as an explicit operation; the target must not rely on “park until
   the next timer tick” as an ABI guarantee. The M2.4 park behavior remains a
   bring-up mechanism only.
4. **Capability representation is slot + generation + rights/badge.** A handle
   is an index into a per-object capability table plus a generation and a
   rights/badge payload. Revocation invalidates the generation and removes
   rights; an ABA reuse must not resurrect a stale handle. The data model must
   describe capability derivation, copy/move semantics, and revocation before
   endpoint implementation.
5. **Object lifetime is reference-counted.** Capabilities, address-space
   mappings, and in-flight IPC messages hold references on the objects they
   reference. Message delivery/acknowledgement and reply-capability ordering
   must be specified together with the refcount rules; close and revocation
   implementation can follow, but the representation cannot be postponed.
6. **Errors have a real taxonomy.** The initial syscall ABI's `u64::MAX` error
   placeholder is replaced with a planned native error/result taxonomy (or a
   clearly defined POSIX translation layer) in the same design work that fixes
   handle and endpoint errors. Unknown handles, stale generations, revoked
   rights, invalid user ranges, and resource exhaustion must be distinguishable.
7. **No M2.4 refactor now.** The current scheduler, its 16-thread capacity, and
   the park-until-tick bring-up behavior are intentionally unchanged. This ADR
   is the constraint set for M3; it does not change the verified M2.4 tests.

## Consequences

- M3 endpoint and thread-handle work must start with the capability/object
  representation above, not by exposing `ThreadId` or by allocating endpoints
  from the scheduler table.
- The internal thread table and per-CPU run queues will need a deliberate
  split, generation scheme, and stack-ownership/reclaim path. The table size is
  not an ABI constant.
- Revocation and close semantics remain implementation work, but their data
  model is now recorded before endpoint code exists.
- The M2.4 scheduler tests remain the regression baseline while the M3 object
  layer is introduced.
