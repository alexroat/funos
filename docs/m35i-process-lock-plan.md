# M3.5i process/capability/object lock split — design and migration plan

Status: in progress (2026-12-18). The release-report primitives are implemented;
the process.rs lock split itself is next. The global `KERNEL` lock is still in
use during this preparatory step.

## Why

ADR-0042 reopened M3.5 to remove the temporary global `KERNEL` lock. M3.5h
already removed the monolithic scheduler lock. M3.5i must split process state,
capability tables, and object lifetime so IPC and process operations no longer
serialize on one kernel-wide lock.

## Target locks

| Lock | Scope |
| --- | --- |
| `PROCESSES` | Process lifecycle metadata: active/state/exit code, process object id, shared-mapping slot, per-process child wait queue. |
| `CAPS[p]` | Per-process capability space (`CapabilitySpace<CAPS_PER_PROCESS>`). |
| `OBJECTS` | Object table: slot kinds, payload indices, generations, and atomic reference counts. |
| `ENDPOINTS[i]` | One endpoint instance and its queue/waiters. |
| `NOTIFICATIONS[i]` | One notification instance and its waiters. |
| `SHARED[i]` | One shared-memory record, frame array, mapping count, and release state. |

Endpoint/notification/shared slot allocation uses atomic used-bit masks so no
allocation lock is added to the data path.

## Lock order

```
PROCESSES -> CAPS[p] -> OBJECTS
CAPS[p] -> OBJECTS
PROCESSES -> SHARED[i]
OBJECT LOCK (endpoint/notification) -> THREADS -> RUNQUEUES[cpu]
```

Rules:

1. No path takes `THREADS`, a run-queue lock, `CAPS`, or `OBJECTS` while holding
   a per-endpoint or per-notification lock. Waking a waiter from an object lock
   goes object lock -> `THREADS` -> owner `RUNQUEUES[cpu]`.
2. No scheduler path calls into process/object locks.
3. Per-object locks are acquired only after releasing `PROCESSES`, `CAPS`, and
   `OBJECTS`; object cleanup after the final reference is released runs after
   those locks are dropped.
4. `FRAME_ALLOCATOR` is a leaf under `SHARED`; `CONSOLE_LOCK` remains a leaf.
5. Process capability operations take only `CAPS[p]` and `OBJECTS`; process
   lifecycle and child-wait operations take `PROCESSES`.

## Object lifetime protocol

The data path will use a temporary object reference:

1. Lock `CAPS[p]`, resolve the handle to an `ObjectId`, release `CAPS[p]`.
2. Lock `OBJECTS`, verify kind/payload, retain a temporary reference, release
   `OBJECTS`.
3. Lock the per-object lock, perform the endpoint/notification operation, unlock.
4. Lock `OBJECTS`, release the temporary reference with a report. If it was the
   final reference, release `OBJECTS` and reset the payload / clear the used bit.

The new `ObjectTable::release_report` reports the freed `ObjectInfo` only for
the final reference. `CapabilitySpace::revoke_report` and
`CapabilitySpace::release_all_report` propagate those reports through capability
revocation and process teardown.

## Process lifecycle plan

- Per-process capability spaces move from the central `ProcessTable` into
  `CAPS[p]`; process metadata moves into `PROCESSES`.
- Per-process child wait queues live in process metadata so a wait registration
  and an exit wakeup are serialized by the same lock.
- The Process object payload is the child process index. A Process object's
  final reference and an exited process together trigger process teardown.
- Process creation resets the capability space and metadata slot; teardown
  releases capabilities and reports freed objects for deferred payload cleanup.

## Migration status

- **Done:** `ObjectTable::release_report`, `CapabilitySpace::revoke_report`, and
  `CapabilitySpace::release_all_report`, with host tests for the final-reference
  and bulk-release cases.
- **Next:** split process.rs metadata/capabilities/objects and replace the
  global `KERNEL` lock.
- **Then:** per-object endpoint/notification/shared locks and temporary
  references in the IPC data paths.
- **Then:** M3.5j concurrent TLB shootdown hardening and stress.
- **Then:** reopened M3.5 gate review.

## Verification so far

- `make test-host`: 23 ABI + 76 kernel-core = 99 host tests.
- `make ci`: exit 0 in 125 s, 0 warnings.
- The kernel still uses the global `KERNEL` lock; no functional behavior is
  changed by the preparatory release-report API.
