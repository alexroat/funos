# ADR-0017: User-pointer IPC syscall ABI and arm64 user smoke (M3.2c2)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: user-memory message encoding, endpoint/notification syscall numbers and
  arguments, pointer validation, and arm64-first user-mode IPC verification
- Related: ADR-0015 (IPC object semantics), ADR-0016 (native syscall/process
  wiring and handle layout), ADR-0014 (arm64 reference target)

## Context

M3.2b added the process/capability syscall path and the 31-bit handle layout.
M3.2c1 added nonblocking kernel endpoint and notification operations, but no
user-visible syscall accepted a user-memory message pointer and no test exited
through a user trap. This increment freezes the first user-pointer IPC ABI and
verifies it in EL0 on the reference target.

## Decision

1. **Message byte encoding.** The 64-byte `Message` is encoded little-endian:
   tag at bytes 0..4, length at 4..8, fourteen words at offsets
   8 + 4*i. `Message::from_bytes` rejects a length above 14. The same encoding
   is used for user-memory send/receive and kernel self-tests.
2. **Endpoint syscalls.** Existing `SYSCALL_ENDPOINT_CREATE` remains 0x10.
   - `SYSCALL_ENDPOINT_SEND = 0x13` takes `(handle, user_message_ptr)` and
     returns 0 on success. The kernel copies and validates the message before
     touching the endpoint.
   - `SYSCALL_ENDPOINT_RECV = 0x14` takes `(handle, user_message_ptr)`. It
     validates the writable user range before dequeuing, copies the received
     message, and returns the sender badge as a non-negative success value.
     SEND/RECV capability rights are enforced.
3. **Notification syscalls.**
   - `SYSCALL_NOTIFICATION_CREATE = 0x20` returns a new notification handle;
   - `SYSCALL_NOTIFICATION_SIGNAL = 0x21` takes `(handle, mask)` and returns 0;
   - `SYSCALL_NOTIFICATION_WAIT = 0x22` takes `(handle, mask, user_out_ptr)`,
     validates the 4-byte writable range before taking bits, writes the taken
     mask, and returns 0; no bits available returns `WouldBlock`.
   Both signal and wait enforce SIGNAL/WAIT capability rights.
4. **Pointer checks.** User copies use the architecture page-table checks.
   Both read and write validation require present, user-accessible pages inside
   the user window; write validation additionally requires writable mappings.
   Invalid output ranges are rejected before dequeuing a message or consuming
   notification bits, so a bad pointer cannot silently lose endpoint state.
5. **Result/limit rules.** Handles remain 15-bit-slot/16-bit-generation values
   with bit 31 zero. Badges returned directly through recv are required to fit
   the non-negative signed result (currently any badge above 0x7fff_ffff is
   rejected with Overflow); kernel-created endpoints currently use
   `Badge::NONE`.
6. **Verification order.** The new EL0 IPC payload runs on arm64 first
   (`task-ipc-smoke`): create endpoint, send/receive a tagged message, create a
   notification, signal/take a mask, revoke both capabilities, print
   `funos-user: ipc ok`, exit 42. The system-call dispatch and user-copy helpers
   compile on all four targets; the remaining targets keep their existing
   task-smokes, with the new user IPC smoke explicitly arm64-first.
7. **Nonblocking scope.** Send/receive/wait return `WouldBlock` when the
   queue/word is empty or full. Blocking syscall wait paths and rescheduling are
   not part of this increment.

## Deferred

- Blocking send/recv/wait with scheduler/re-schedule and timeouts.
- Shared-memory mapping and its user-pointer/mapping teardown (M3.3).
- Reply capabilities/ordering and inline capability transfer.
- User IPC smoke expansion to x86_64, arm32, and x86_32 after arm64 evidence.
- Process teardown that closes capabilities and releases endpoint/notification
  pool slots when a process exits with capabilities still held.

## Consequences

- The first user-visible IPC path actually crosses the architecture trap entry
  and validates/copies user memory on arm64.
- The kernel cannot dequeue a message or consume notification bits on an invalid
  output range.
- Nonblocking IPC keeps this increment bounded; blocking semantics need their
  own scheduler/return-frame design and measurement.
