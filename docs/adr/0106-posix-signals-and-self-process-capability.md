# ADR-0106: self process capability and POSIX signal mapping

- Status: Foundation implemented (self handle + arm64 POSIX signal subset)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0101, ADR-0102, ADR-0104, ADR-0105

## Context

ADR-0105 gives the kernel a generic upcall mechanism. POSIX signals need:
- a POSIX process server that can signal any POSIX process by PID, not only
  children whose process handle it received at fork;
- a place for POSIX signal dispositions, masks and default actions;
- a libc mapping from kernel bits to POSIX signal numbers and handlers.

A process spawned by the native shell is represented in POSIX by the process
server but the server has no process handle for it. The kernel therefore needs
a generic way for a process to obtain a capability to its own process object.
This is a capability mechanism, not POSIX policy.

## Decision

### Generic self process capability

- New syscall `SYSCALL_PROCESS_SELF` returns a handle to the calling process's
  own process object. The handle carries `SIGNAL | DUPLICATE | TRANSFER` and is
  not a POSIX PID.
- Process objects are created lazily if the process has no parent attach yet.
  `attach_process_object` now installs a second capability for an existing
  process object instead of rejecting the attach.
- A POSIX process transfers its self handle to the process server at
  registration. The process server can then signal/control every registered
  POSIX process by its POSIX PID without device privileges or global kernel
  authority.
- The handle remains revocable and process objects remain subject to the same
  capability lifetime rules.

### POSIX signal mapping (user space)

- The process server owns per-process POSIX signal dispositions
  (`MSG_POSIX_SIGACTION`), masks (`MSG_POSIX_SIGPROCMASK`), default-action
  policy and the PID-to-handle mapping. It sends signals only through the
  generic kernel upcall mechanism.
- The C libc owns the mapping from generic bits to POSIX signal numbers and
  invokes the handler address returned by the process server. Handler addresses
  are per-address-space values stored as opaque data by the server.
- `kill`/`raise` route through the process server; `kill` of a POSIX PID uses
  the registered self handle. Signal pending bits live in the kernel upcall
  state; POSIX masks are applied both to the server policy and to the kernel
  upcall mask.
- Default actions initially supported: terminate (`_exit(128 + sig)`) and
  ignore. `SIGCHLD` default is ignore. SIGKILL/SIGSTOP are forced out of the
  mask.
- This remains source-level POSIX: no POSIX signal numbers, dispositions,
  masks, handlers or credentials enter the kernel.

## Current limits

- arm64 upcall delivery only; other targets compile the mechanism as no-op.
- Only 32 signals, `sa_handler`-style handlers (no `SA_SIGINFO`/`siginfo_t`),
  no SA_RESTART, no alternate signal stack, no nested delivery, no delivery on
  every immediate syscall return.
- A handler is not automatically blocked during execution; a handler that makes
  a POSIX call while the interrupted thread has an RPC in flight can collide
  on the reply endpoint. Handlers should not perform nested POSIX I/O yet.
- No asynchronous SIGCHLD on arbitrary child exit (no process-exit notification
  mechanism yet); no SIGPIPE, stop/continue, process groups, sessions, UIDs or
  permission checks. Any POSIX process may signal any POSIX PID.
- No process-exit notification and no forced kernel termination; default
  terminate is executed by the target's libc dispatcher. A process that never
  arms the upcall vector cannot be forcibly terminated by this path.
- Signal mask inheritance across fork/exec is carried by server records and
  initial registration reply, but handler-mask/unblock wakeups and full
  restart semantics are not yet implemented.
- Exec does not yet notify the process server to reset caught dispositions to
  SIG_DFL (POSIX requires that reset); masks are preserved. A caught handler
  address from the pre-exec image could therefore remain installed until
  explicitly changed. An exec-notification mechanism is future work.
- `sigaction`/`sigprocmask`/`kill` calls from inside a handler are not
  reentrant with an in-flight POSIX RPC.

## Verification

- C shell `signaltest`: install SIGUSR1 handler, `raise(SIGUSR1)`, observe the
  handler through the kernel upcall path, then continue.
- Existing C shell fork/exec/wait, file, socket and perf smokes remain green;
  all targets still build.

## Evidence

- Kernel `SYSCALL_PROCESS_SELF`; process handles SIGNAL; process server stores
  self handles and per-process signal state.
- `posix-shell-smoke` runs:
  - `signaltest`: install SIGUSR1 handler, block the signal, raise it, assert it
    was not delivered, unblock, observe handler through upcall dispatch, then
    continue.
  - `killtest`: parent installs SIGUSR1 handler before fork, kills the forked
    child via POSIX PID/self handle, child handler runs and returns, parent
    wait observes exit 0.
- CI: 307.07 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  553,984 bytes; H618 base 403,336 bytes (under 512 KiB); native image
  296,376 bytes.
