# ADR-0105: generic controlled thread upcall

- Status: Foundation implemented (arm64 delivery; C test)
- Date: 2026-12-21
- Related: ADR-0075, ADR-0101, ADR-0102, ADR-0104, ADR-0106

## Context

POSIX signals need a kernel-level way to interrupt a user thread and run a
user-space handler without putting signal numbers, dispositions, masks or
`sigaction` policy in the kernel. ADR-0102 established the mechanism envelope:
a controlled thread upcall with a user-supplied vector.

## Decision

The kernel exposes a generic, capability-checked upcall mechanism:

- Per-process state: armed vector (`entry`, `return`/link address, bit mask),
  pending bits, an active flag and one saved user context.
- `SYSCALL_UPCALL_ARM(entry, link, mask)`: the current process arms/updates its
  vector. The kernel does not interpret the bits or the handler address.
- `SYSCALL_UPCALL_SIGNAL(process_handle, bits)`: a holder of the process handle
  with `Rights::SIGNAL` sets pending bits. If the target would be deliverable,
  the kernel wakes its blocked thread. No POSIX signal numbering or policy is
  known to the kernel.
- `SYSCALL_UPCALL_RETURN`: the user return stub asks the kernel to restore the
  saved interrupted context. It is an architecture-level fast path because it
  must restore the current trap frame.
- Delivery happens when the scheduler selects the target thread: if the process
  is armed, not already in an upcall and has pending bits outside its mask, the
  kernel saves the full user trap frame, installs a synthetic frame
  (`x0 = bits`, `x30 = link`, `elr = entry`, user stack preserved) and marks
  the upcall active. The handler returns to the link stub, which invokes
  `SYSCALL_UPCALL_RETURN`; the kernel restores the saved frame.
- A nested upcall is not delivered while one is active. Bits that arrive during
  a handler remain pending and are eligible on a later scheduling point.
- Current implementation is arm64-first. Other targets compile the mechanism
  as a no-op while the C/POSIX toolchain remains arm64-only.

## Deliberate limits

- Delivery is at scheduler selection (timer/preemption/wakeup), not at every
  immediate syscall return; a running thread can observe up to one scheduler
  quantum of delay.
- One saved context per process; no nested delivery yet.
- Pending-bit mask changes do not wake an already blocked target.
- No self-process handle, thread handle, signal number, disposition, signal
  stack, restart/interruption policy or credentials in the kernel.
- POSIX signal semantics will be mapped by the process server/libc in a later
  increment; this ADR only establishes the mechanism.

## Verification

- Kernel mechanism test embedded in the C shell: parent/child use raw native
  fork, child arms an upcall vector, parent signals the child handle, child's
  handler runs and returns through `SYSCALL_UPCALL_RETURN`.
- All kernel targets build; `make ci` stays green.

## Evidence

- `posix-shell-smoke` runs `sh upcalltest`: raw native fork, child arms an
  upcall vector, parent signals the child handle, handler executes and the
  saved frame is restored through `SYSCALL_UPCALL_RETURN`.
- CI: 327.28 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  517,120 bytes, H618 base 391,048 bytes, native image 296,376 bytes. See
  `docs/status.md` and `docs/metrics.md`.
