# ADR-0015: Native IPC message and object model (M3.2)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: native inline message format, capability-space ownership rules,
  endpoint/notification/shared-memory object semantics
- Related: ADR-0005 (security/performance gates), ADR-0008 (user-space
  services), ADR-0013 (handles/object lifetime/errors), ADR-0014 (reference
  target), ADR-0016 (native syscall/process wiring)

## Context

M3.0 fixed the 32-bit handle, rights/badge, and error ABI; M3.1a added the
generation-protected object table with reference counts; M3.1b added explicit
blocking/wait queues and the separate thread table/run queue. M3.2 needs a
portable message format and object semantics before the kernel exposes
capability/IPC syscalls to a native runtime.

The ABI must be uniform across 32-bit and 64-bit targets, avoid passing user
pointers between processes, keep the fast path small, and leave bulk data to
shared memory. Endpoint and notification objects must be bounded and waitable
without a permanent global kernel lock.

## Decision

1. **Inline message format.** An inline IPC message is exactly 64 bytes on all
   targets: a 32-bit tag, a 32-bit valid-word count (`0..=14`), and fourteen
   32-bit payload words. Payloads larger than the inline limit use
   shared-memory capabilities. Pointers are never accepted as cross-process
   message payloads.
2. **Capability-space ownership.** A per-process `CapabilitySpace` pairs a
   capability table with the global object table. `create` consumes the new
   object's initial reference into the installed capability; `install` retains
   an existing reference; `revoke` removes the capability and releases that
   reference. `duplicate` requires `DUPLICATE`, may only remove rights, and
   preserves the badge. Table capacities are implementation policy, not ABI
   constants.
3. **Endpoints.** An endpoint is a bounded FIFO of `(message, sender_badge)`.
   `send`/`recv` return `WouldBlock` when full/empty. A successful send wakes
   one receiver; a successful receive wakes one sender. A blocked sender
   retries after being woken; the current design does not reserve a queue slot
   while it sleeps. Badges are captured with the message, not taken from
   arbitrary payload words.
4. **Notifications.** A notification is a coalesced 32-bit event word.
   `signal` ORs the mask and wakes all waiters. `take` atomically returns and
   clears the requested bits, or returns `WouldBlock` if none are set. Timeouts
   bind to the timer object when that path exists.
5. **Shared memory.** Shared memory is page-granular. Capabilities carry MAP
   rights; the object tracks its page count and current mapping count. Actual
   physical-frame ownership and user page-table mappings are integrated with
   the address-space/process loader in M3.3. Teardown must happen before frames
   are reused.
6. **Object models are host-tested first.** Endpoint/notification/shared-memory
   state machines live in `funos-kernel-core` with fixed capacities and are
   verified with the scheduler/wait-queue model before the kernel wires the
   syscall layer. Rights checking remains a capability-layer responsibility.

## Deferred

- Syscall numbers, register argument convention, and user-pointer validation
  are fixed with the M3.2b/M3.2c kernel syscall layer.
- Capability transfer inside a message, reply capabilities, and reply ordering
  are not part of this v0 message. They require explicit delivery/ack rules
  and reference accounting.
- Notification timeouts wait for the timer object.
- Physical shared-memory mapping and address-space teardown wait for M3.3.

## Consequences

- Inline IPC is fixed at 64 bytes across all four targets; bulk transfers must
  use shared memory capabilities.
- Capability tables and object tables own distinct state: the table owns the
  handle generations/rights and the object table owns object refcounts.
- Endpoint blocking-send is retry-based in v0; if measurement shows that this
  is too costly, a reserved-slot or pending-sender design needs its own ADR.
- The model is ready to be wired under the kernel process/syscall layer without
  changing the object semantics.

## Implementation note (M3.2c1, 2026-12-17)

The kernel process layer now supports nonblocking endpoint `try_send`/`try_recv`
with SEND/RECV capability rights and sender badge, and notification
create/signal/take with WAIT/SIGNAL rights. Kernel self-tests exercise both on
all four task-smoke targets. User-pointer syscalls, blocking waits, shared
memory mapping, and reply ordering remain M3.2c2/M3.3.
