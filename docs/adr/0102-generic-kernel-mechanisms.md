# ADR-0102: generic kernel mechanisms for POSIX-backed userland

- Status: Design direction accepted; each mechanism requires its own detailed
  ADR and performance test before implementation
- Date: 2026-12-20
- Related: ADR-0075, ADR-0100, ADR-0101

## Context

The POSIX personality needs operations that the current kernel does not yet
provide as generic mechanisms: controlled interruption/notification of a user
thread, per-thread TLS, general VM mappings, and resource quotas/revocation.
The user clarified that having the same *abstract* concept in the kernel is
legitimate as long as POSIX semantics, names and policy stay in user space.

## Decision

The kernel may provide the following **POSIX-agnostic** mechanisms. They are
capability-controlled, independently testable and carry no POSIX namespaces,
signal dispositions, credentials, file descriptors, paths or errno.

1. **Native process identity and process-handle delegation.** Native process
   and thread identities remain opaque kernel identities. A capability can
   delegate a process/thread handle to an authorised broker (the future process
   server). Wait/exit and non-blocking wait remain generic lifecycle
   mechanisms. POSIX PID assignment and process graph are user-space policy.
2. **Controlled thread notification/upcall.** A target thread authorises a
   user-space upcall vector/stack; another capability-holder may request a
   pending notification. The kernel saves the interrupted user context and
   returns through the authorised vector; a return syscall restores the
   context. Kernel masks/pending bits are generic; mapping bits to POSIX
   signals, dispositions, `sigaction`, `sigprocmask` and default actions is
   entirely in the POSIX process module. The mechanism must not allow an
   unauthorised process to redirect a thread.
3. **Per-thread TLS.** A user-settable per-thread pointer is preserved across
   context switches and saved in the initial thread state. User space defines
   the TLS layout; the kernel does not know `errno`, pthread keys or POSIX
   thread semantics.
4. **General VM.** Map/unmap/protect regions, CoW page sharing, shared and
   file-backed mappings, demand paging and page-fault upcalls. File/namespace
   policy stays in the VFS; the kernel only maps/accounts pages and delivers
   faults. Existing address-space clone/CoW and shared memory are the base.
5. **Quotas and revocation.** Per-process/thread/capability quotas, accounting
   and revocable capabilities. The policy for which POSIX user/process gets
   which quota is user space; the kernel only enforces accounted limits.
6. **Interruptible waits / event multiplexing.** Where a single blocking object
   wait is insufficient for the process server, a generic capability-based
   wait-any/dispatch mechanism may be added after an ADR and measurement. It
   must avoid heap allocation and generic serialization in the hot path.

## Rules

- No POSIX policy or POSIX ABI in the kernel. No `sigaction`, `pid_t`
  namespace, uid/gid, fd, path, socket or errno objects in the kernel.
- Each mechanism gets its own ADR with capability/rights model, failure and
  revocation semantics, SMP tests, all-target compile/tests and a hot-path
  performance budget.
- Existing syscalls must be classified as mechanisms, not POSIX APIs:
  `GETPID`/`GETPPID`/`FORK`/`WAIT` are native process lifecycle mechanisms used
  by the bring-up; native ids are not POSIX PIDs. Names/aliases should move to
  neutral terminology where practical.
- `SYSCALL_SLEEP_UNTIL` is accepted as a generic absolute-deadline sleep
  mechanism; POSIX `clock_gettime`/`nanosleep` policy is in the libc/personality.
- `SYSCALL_CONSOLE_READ` is a legacy mechanism outside this model and must be
  retired from the POSIX path in favour of native console/terminal services.
- Generic mechanisms must not be enabled only by an accidental smoke-test
  feature. The production/native build configuration must select mechanisms
  deliberately.
- No new allocations, generic dispatch or serialization in a declared hot
  path. Measure hops, copies and latency under HVF/KVM; TCG is correctness
  only.

## Planned increments

1. Detailed ADR + tests for process-identity delegation and the process server.
2. Detailed ADR + tests for upcall/interruption and POSIX signals.
3. Detailed ADR + tests for TLS, user threads and VM/quota mechanisms.
4. Musl adapter and real software after the mechanism/perf gates.

This ADR is a design envelope, not permission to implement all mechanisms in
one change.

## Status note (ADR-0105)

The controlled thread upcall mechanism is now implemented as a generic kernel
mechanism on arm64 (`SYSCALL_UPCALL_ARM`, `SYSCALL_UPCALL_SIGNAL`,
`SYSCALL_UPCALL_RETURN`; ADR-0105). It intentionally carries no POSIX signal
numbers, dispositions, masks or `sigaction` policy. The first user-space POSIX
mapping (self process handle, process-server dispositions/masks/default
actions, kill/raise and handler dispatch) is implemented in ADR-0106; advanced
POSIX signal semantics remain open.
