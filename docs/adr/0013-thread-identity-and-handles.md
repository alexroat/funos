# ADR-0013: Thread identity, handles, and capability/IPC representation (M3 preconditions)

- Status: Accepted (2026-12-17)
- Date: 2026-12-16 (accepted 2026-12-17)
- Scope: Scheduler-internal thread identity, user-visible handles, capability
  tables, IPC object lifetime, and error taxonomy
- Related: ADR-0005 (security/performance gates), ADR-0009 (SMP-ready),
  ADR-0012 (M2.4 scheduler), ADR-0011 (user address spaces), ADR-0014
  (arm64 reference target), ADR-0015 (native IPC message/object model), ADR-0016 (native syscall/process wiring and handle-layout correction)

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
   syscall or encoded in an IPC message. A user-visible thread handle is a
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
   reschedule as an explicit operation; the target must not rely on "park until
   the next timer tick" as an ABI guarantee. The M2.4 park behavior remains a
   bring-up mechanism only.
4. **Handles are 32-bit opaque values.** A native handle contains a 15-bit
   per-process capability-table slot in bits 0..14, a 16-bit generation in
   bits 15..30, and bit 31 reserved zero, so a handle returned directly from a
   syscall is non-negative under the signed-word result convention. Slot 0 and
   generation 0 are invalid/reserved. This supersedes the original M3.0 16+16
   layout (see ADR-0016). Rights and the badge live in the capability-table
   entry, not in the handle bits, so copying or revocation does not change the
   handle format. A 32-bit handle is uniform across 32-bit and 64-bit targets,
   keeps syscall/IPC arguments compact, and maps naturally to future POSIX file
   descriptors.
5. **Revocation and ABA safety.** Allocating a capability uses the slot's
   current generation. Revocation increments the generation. A generation wrap
   retires the slot permanently instead of reusing it with a zero generation.
   Capability derivation may remove rights but never add them.
6. **Object lifetime is reference-counted.** Capabilities, address-space
   mappings, and in-flight IPC messages hold references on the objects they
   reference. A capability-table revocation returns the object reference so the
   caller can release it through the global object table. Message
   delivery/acknowledgement and reply-capability ordering must be specified
   together with the refcount rules; close and revocation implementation can
   follow, but the representation cannot be postponed.
7. **Errors have a real taxonomy.** The native `Error` enum uses stable codes
   (currently 1..17), including invalid argument/handle, stale handle, access
   denied, invalid address, out-of-memory, no slots, would-block, timeout,
   not-supported, not-found, busy, overflow, cancelled, I/O, and internal
   errors. A syscall returns a signed machine word: non-negative success values
   and negative `-(Error code)` failures. The M2 `u64::MAX` marker remains only
   in the legacy M2 syscall stubs until they migrate.
8. **No M2.4 refactor now.** The current scheduler, its 16-thread capacity, and
   the park-until-tick bring-up behavior are intentionally unchanged by this
   ADR. This ADR is the constraint set for M3; it does not change the verified
   M2.4 tests.

## Concrete M3 representation (accepted 2026-12-17)

- `funos-abi::Handle` is the 32-bit token; `Handle::INVALID` is zero.
  `slot()` and `generation()` decode the 15-bit slot and 16-bit generation;
  bit 31 must be zero for a valid handle.
- `funos-abi::Rights` is a monotonic bitset (`READ`, `WRITE`, `EXEC`, `MAP`,
  `SEND`, `RECV`, `WAIT`, `SIGNAL`, `DUPLICATE`, `TRANSFER`, `MANAGE`).
  `funos-abi::Badge` is opaque per-capability metadata.
- `funos-abi::Error` is the native taxonomy; `Error::as_wire()` produces the
  negative syscall result and `Error::from_wire()` rejects unknown or
  non-negative error values.
- `funos-kernel-core::cap::CapabilityTable<N>` is the host-tested per-process
  table model: slot 0 reserved, generation checked on lookup/revoke, rights
  checked on lookup, and wrap retirement. Table capacity is an implementation
  choice, not an ABI constant. The global object table and `RefCount` ownership
  integration are the next M3 increment.
- The M3.0 host tests are 17 ABI tests and 28 kernel-core tests (45 total).
- IPC messages of 64 bytes or less remain inline; larger transfers use
  shared-memory capabilities. Endpoint/reply ordering details are fixed with
  the M3.2 endpoint implementation.

## Consequences

- M3 endpoint and thread-handle work must start with this capability/object
  representation, not by exposing `ThreadId` or by allocating endpoints from
  the scheduler table.
- The internal thread table and per-CPU run queues will need a deliberate split,
  generation scheme, and stack-ownership/reclaim path. The table size is not an
  ABI constant.
- The current fixed-capacity scheduler remains the regression baseline while
  the object layer and per-CPU run-queue split are introduced.
- Revocation and close semantics remain implementation work, but their data
  model is now recorded before endpoint code exists.
- POSIX descriptors will map to these handles inside the user-space POSIX
  personality; the kernel does not gain POSIX file-descriptor semantics.
- The M2.4 scheduler tests remain the regression baseline while the M3 object
  layer is introduced.
