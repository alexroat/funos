# M3.5i process/capability/object lock split — implementation record

Status: **implemented (2026-12-18)**. The global `KERNEL` lock is gone. See
[ADR-0044](adr/0044-process-capability-object-lock-split.md).

## Result

| Lock | Scope |
| --- | --- |
| `PROCESSES` | Process lifecycle metadata: active/state/exit code, Process object id, shared-mapping slot, per-process child wait queue. |
| `CAPS[p]` | One process's capability space. |
| `OBJECTS` | Object table/refcounts, endpoint and notification payloads, shared-memory records, endpoint/notification used bits. |

The global `KERNEL` lock has been removed. The ordering is:

```
PROCESSES -> CAPS[p] -> OBJECTS
CAPS[p] -> OBJECTS
PROCESSES -> OBJECTS
PROCESSES -> RUNQUEUES[cpu]              (wait-child current-thread query)
CAPS[p] -> OBJECTS -> THREADS -> RUNQUEUES[cpu]  (endpoint/notification wake)
OBJECTS -> THREADS -> RUNQUEUES[cpu]     (test notification signal)
THREADS -> RUNQUEUES[cpu]
```

No path takes `PROCESSES` or `CAPS` while holding `OBJECTS`. No path holds two
`CAPS` locks. No scheduler path takes a process/capability/object lock.

## Implementation notes

- `ProcessMeta` stores the active/exit state, Process-object id, shared mapping
  slot, and a per-process child wait queue. Process slots are allocated and
  destroyed under `PROCESSES`; capability bootstrap slots are reset on reuse.
- `revoke_cap` uses `CapabilitySpace::revoke_report` and, on a final reference,
  resets endpoint/notification payloads and shared records under `OBJECTS`.
  Freed Process ids are handled after releasing `OBJECTS`/`CAPS`.
- Process teardown uses `CapabilitySpace::release_all_report` to collect
  objects that reached zero, cleans endpoint/notification/shared payloads under
  `OBJECTS`, then releases locks before recursively handling freed child
  Process ids.
- `mark_exited` records the exit code and wakes the per-process wait queue. If
  no Process object references the exited process, it releases the process
  metadata; otherwise the final Process-object release triggers
  `maybe_release_process`.
- Initial capability installation holds the parent capability space, retains
  temporary object references, releases the parent lock, then locks the child
  capability space and installs. It never holds two capability-space locks.
- The combined `ProcessTable` type remains a host-test model; the kernel uses
  its split process state and per-process capability spaces.

## Scope decision

The initial design considered separate locks for each endpoint, notification,
and shared record. The implemented split keeps those payloads under the
object-domain `OBJECTS` lock. This removes the global `KERNEL` lock and delivers
distinct process, per-process capability, and object locking while keeping the
lifetime protocol simple enough to verify. Per-object payload locks remain a
future scalability item and are not required by the reopened objective.

## Verification

- Host tests: 99 (23 ABI + 76 kernel-core), including the release-report tests
  and the block-only-running thread-state test.
- `make task-smoke`, `make smp-ipc-smoke`, and `make smp-exec-smoke` passed on
  all four targets in 15 s before the final CI run; the capability, IPC,
  process, shared-memory, and VM self-tests all passed.
- `make ci`: exit 0 in 80 s, 0 warnings, full 2/4-vCPU SMP matrix on x86_32,
  x86_64, arm32, and arm64.
- M3.5j completed concurrent TLB initiator hardening (ADR-0045); ADR-0046
  closes the reopened M3.5 gate GREEN. M4a is unblocked and later started with
  M4a.1 (boot handoff and virtio-mmio discovery).
