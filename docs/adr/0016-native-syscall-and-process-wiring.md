# ADR-0016: Native syscall dispatch and kernel capability spaces (M3.2b)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: kernel process table, thread-to-process binding, global object and
  endpoint pools, native capability syscalls, and the handle/syscall-result
  interaction
- Related: ADR-0013 (handles/lifetime/errors), ADR-0015 (native IPC objects),
  ADR-0014 (reference target)

## Context

M3.2a fixed the message format and host-tested capability/object/IPC state
machines. The kernel still had no process state: user threads only carried an
address-space root, and the trap handlers only understood the M2 write/exit
stubs. Returning a 32-bit handle from a syscall also exposed a signed-result
interaction: on a 32-bit target, a handle with bit 31 set would look negative
under the signed-word error convention.

This increment needs to introduce per-process capability spaces, bind the
current user thread to its process, and establish a syscall dispatch path that
works on all four architectures without changing the verified M2 behavior.

## Decision

1. **Kernel process table.** A fixed-capacity process table owns one
   `CapabilitySpace` per process. User threads carry an opaque process slot;
   kernel and idle threads use `NO_PROCESS`. Process slots are internal and are
   not user-visible; the user-visible identity remains the capability handle.
2. **One global object table and bounded endpoint pool.** All processes share
   the generation-protected object table. Endpoint objects store an index into a
   bounded kernel endpoint pool. Process destruction releases every capability
   object reference; endpoint-pool cleanup for an endpoint's last capability is
   performed when the object is actually reclaimed. Address-space teardown is
   separate M3.3 work.
3. **Native syscall numbers.** Legacy M2 numbers stay: write=1, exit=2. The
   first native capability syscalls are:
   - `SYSCALL_ENDPOINT_CREATE = 0x10` (no arguments),
   - `SYSCALL_CAP_DUP = 0x11` (args: handle, rights bits),
   - `SYSCALL_CAP_REVOKE = 0x12` (args: handle).
   Native results use the signed-word convention: non-negative handles/status or
   negative `Error::as_wire()`. Unknown numbers retain the legacy error path
   until the M2 stubs are retired.
4. **Register convention.** The syscall number and return value use the
   architecture's existing first return register. Arguments are passed as:
   - x86_64: number in RAX; args in RDI, RSI, RDX, R10, R8, R9;
   - x86_32: number in EAX; args in EBX, ECX, EDX, ESI, EDI, EBP;
   - arm64: number in X8; args in X0..X5;
   - arm32: number in R7; args in R0..R5.
   Architectures map these to the common `(number, [usize; 6])` dispatcher.
5. **Handle layout correction.** A 32-bit handle uses a **15-bit slot**
   (bits 0..14), a **16-bit generation** (bits 15..30), and bit 31 reserved
   zero. This supersedes ADR-0013's original 16+16 layout so that a handle
   returned directly from a syscall is non-negative on 32-bit targets. The
   maximum raw handle is `0x7fff_ffff`; slot 0 and generation 0 remain invalid.
   Addresses/pointers are not returned through this signed success channel;
   they use user output pointers or handles.
6. **Endpoint creation rights and bootstrap.** `SYS_ENDPOINT_CREATE` installs
   SEND|RECV|DUPLICATE|MANAGE on the new endpoint capability. In this bring-up
   increment the syscall is available to every process because there is no init
   or bootstrap-capability factory yet. A capability-based factory/service must
   replace this privilege before M3 services are considered complete.
7. **Process/thread binding.** Creating a user thread creates its process and
   binds the thread before publication. The kernel can recover the current
   process for a syscall from the current thread. Process slots are reusable;
   capability generations keep old handles stale.
8. **Verification in this step.** The task-smoke images run a kernel self-test
   that creates a process, creates an endpoint capability, duplicates it with
   reduced rights, revokes both, checks the stale-handle error, and destroys the
   process. The architecture trap handlers are wired to the shared dispatcher;
   a user-mode IPC/trap smoke is M3.2c.

## Deferred

- User-mode syscall/IPC smoke through actual trap entry on arm64 first.
- Endpoint send/recv, notification, and shared-memory kernel syscalls.
- Capability transfer in messages, reply capabilities, and reply ordering.
- General process teardown: user address-space/page-table destruction and
  endpoint-pool cleanup for capability sets still held when a process exits.
- Privilege/deprivilege policy for endpoint creation and service bootstrap.

## Consequences

- Handles and signed syscall results now compose on 32-bit and 64-bit targets.
- The kernel has a process/capability path that is compiled into all four
  task-smoke variants and exercised by the self-test; the M2 write/exit payloads
  and markers remain unchanged.
- Capacities are fixed policy for this increment (16 processes, 32 capabilities
  per process, 64 objects, 16 endpoints, 8 queued messages/8 waiters) and are
  not ABI constants. They can become dynamic with a slab allocator.
