# ADR-0170: COW-aware syscall writes and fork registration barrier

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0084, ADR-0086, ADR-0088, ADR-0089, ADR-0104

## Context

Arm64 fork shares writable private pages copy-on-write: after fork both parent
and child map them read-only until a write fault breaks COW. Syscall user
memory checks required `AP_USER_RW`, and kernel direct-map copies would either
fail with `InvalidAddress` on a COW stack page or write the shared physical
frame. A larger shell image, deeper `if`/`for` stacks and new function code made
this visible: `fork`/`dup2` in a control block failed while the child's
registration reply could not be written.

Separately, a fork child could run and issue POSIX requests before the parent
had sent the fork-child registration that clones the parent's fd table. That
handshake must be ordered even when the child is scheduled first.

## Decision

- Add an arm64 `user_page_make_writable(root, page)` helper:
  - accept a page that is already `AP_USER_RW`;
  - for a present page that is not writable, call `handle_cow_write_fault` to
    allocate a private frame, copy the shared frame, update the PTE and release
    one COW reference;
  - reject absent/read-only non-COW pages.
- Use the helper in `validate_user_write_current` and `copy_to_user_current`
  before any kernel copy to a user address. Validation may therefore break COW
  even if the later operation fails; the page remains private, never shared and
  read-only.
- Make POSIX `fork()` create a one-shot native notification before
  `capax_fork`. Capability handles are preserved by the fork capability clone:
  - the child resets POSIX state and waits on the notification;
  - the parent sends `MSG_POSIX_FORK_CHILD` and waits for the POSIX service to
    clone the child's fd table;
  - success signals bit 1, failure signals bit 2 and returns `-1`; the child
    then returns `0` or exits with status 125.
- Keep the COW fix architecture-specific to arm64 (the active C POSIX/fork
  target); other architectures have no COW user-page path.

## Evidence

Mini QEMU tests for `if`/`for` redirects, builtin-condition `if` and a fork/exec
redirect pass. The full shell smoke passes after the change, including the new
function tests and previous fork/redirect, pipeline, signal and fd tests; CI
passed with 395.84 s, 159 smoke OK, 0 warnings and 107 host tests.

## Limits

- One notification per fork; the kernel has 16 notification slots, so concurrent
  unjoined forks are bounded by that pool (and 32 capabilities per process).
- The barrier covers POSIX fd-table registration, not arbitrary service state.
- A registration failure makes the child exit 125; the parent does not report a
  waitable failed child on that internal error path.
- The syscall COW break uses kernel frame allocation/TLB work and holds the COW
  table lock; allocation failure still returns `InvalidAddress`.
- Only arm64 has this COW path; x86_64/arm32 keep their existing validation.
