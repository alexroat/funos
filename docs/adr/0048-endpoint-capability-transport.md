# ADR-0048: M4a.2 endpoint capability transport

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: capability transfer over endpoints for M4a services
- Related: ADR-0013 (handles/capabilities), ADR-0015 (native IPC), ADR-0008
  (capability-based service interfaces), ADR-0047 (M4a device discovery),
  ADR-0049 (boot stack headroom)

## Context

M4a services must hand dynamic capabilities to each other: display surfaces,
terminal handles, device capabilities, endpoints, and notifications. The M3
`spawn` bootstrap path passes only two initial capabilities and strips
`MANAGE`/`TRANSFER`; pre-creating every resource in init would couple init to
device and display details and make the display service lose surface ownership.
`Rights::TRANSFER` already existed in the ABI but was unused.

## Decision

1. An endpoint queue can carry **one capability per message**. The portable
   endpoint model stores an optional `CapTransfer` (raw object id, rights,
   badge) alongside the message and sender badge. The object reference moves
   from the sender's capability table to the endpoint queue, then to the
   receiver's capability table.
2. Add two syscalls:
   - `SYSCALL_ENDPOINT_SEND_CAP` (`0x1b`): endpoint handle, message pointer,
     capability handle, flags. The sender needs `SEND` on the endpoint and
     `TRANSFER` on the capability. On success the capability is removed from
     the sender and attached to the queued message; the object reference moves
     with it. If the queue is full, the sender may block and retry while still
     owning the capability.
   - `SYSCALL_ENDPOINT_RECV_CAP` (`0x1c`): endpoint handle, message out
     pointer, capability-handle out pointer, flags. The caller needs `RECV`.
     The message is returned as before, the sender badge is the syscall
     result, and the new capability handle is written to user memory (zero if
     the message had no attachment). If the capability table is full, the
     message stays queued.
3. Normal `SYSCALL_ENDPOINT_RECV` refuses a message that carries a capability
   with `Error::NotSupported` and leaves it queued. Existing M3 services send
   only plain messages and are unaffected; capability-aware receivers use the
   new syscall for both plain and capability-bearing messages.
4. `Endpoint`, `Notification`, and `SharedMemory` creator capabilities include
   `TRANSFER`. A sender that wants to keep a handle duplicates it first with
   `CAP_DUP` and transfers the duplicate. `Process`, `Thread`, and
   `AddressSpace` handles are not transferable. Transferring the same endpoint
   object that is carrying the message is rejected with `InvalidArgument` to
   avoid a direct reference cycle. Spawn bootstrap capabilities continue to
   strip `MANAGE` and `TRANSFER`.
5. `CapabilitySpace::take` removes a capability without releasing its object
   reference; the queue owns that reference. Endpoint object teardown drains
   queued capabilities and releases their references, recursively if a freed
   object is another endpoint. Process handles are not transferable, so this
   cleanup never re-enters `PROCESSES`; the lock order is unchanged. Chains of
   queued endpoints can still form reference cycles; the leak is bounded by
   the fixed object and endpoint pools and trusted services must avoid it.

## Verification

- Host tests: 103 total (24 ABI + 79 kernel-core), including transfer metadata,
  normal-receive refusal, `CapabilitySpace::take`, the transfer whitelist, and
  object-table reference accounting.
- Kernel self-test on all four targets covers send/receive, self-transfer
  rejection, normal-receive refusal, no-capability receive, using a transferred
  notification, and releasing a queued shared-memory frame only when the
  endpoint is destroyed.
- The user `init` image exercises the same path through the native syscall ABI;
  init, shell, exec, and AP-init smokes require
  `capax-init: capability transfer ok`.
- `make ci`: exit 0 in 143 s, 0 warnings, 103 host tests, all four kernel builds,
  and the full smoke/SMP matrix.

## Limits

- One capability per message; no capability bundles in one message.
- Only endpoint, notification, and shared-memory capabilities are transferable
  in this increment. Device and surface capabilities opt in when they land.
- Blocked sender/receiver cancellation on thread death is still a process
  lifecycle feature outside this increment; endpoint teardown releases queued
  capability references.
- Multi-endpoint reference cycles are possible; they are bounded by the fixed
  pools.

## Boot stack consequence

Growing `Endpoint` with transfer metadata increased the stack-constructed
`ObjectState` enough to overflow the x86_64 32 KiB boot stack. A forced rebuild
with 64 KiB passed; all targets now use 128 KiB boot stacks. See ADR-0049.
