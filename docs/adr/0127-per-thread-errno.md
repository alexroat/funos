# ADR-0127: per-thread `errno`

- Status: Implemented (common wrappers; subset of error codes)
- Date: 2026-12-30
- Related: ADR-0110, ADR-0118, ADR-0125, ADR-0126

## Context

libc returned -1/0 without an inspectable error. `errno` must be per-thread;
the pthread TCB and TPIDR_EL0 already exist, so errno can live in that TCB
without a new kernel mechanism or a global variable.

## Decision

- `errno.h` defines `errno` as `(*__errno_location())` and conventional error
  constants.
- `__errno_location()` reads TPIDR_EL0 and returns the current
  `pthread_slot.errno_value`; if no TLS pointer is present it falls back to the
  static main-thread slot. Main `_start` installs the main TCB; pthread workers
  already have their own TCB and a fresh errno=0.
- Common wrappers set errno:
  - open (ENOENT/EINVAL/EIO/ENOMEM), close/read/write (EBADF/EIO),
    stat/fstat (ENOENT/EINVAL/EBADF/EIO), lseek (EBADF/EIO/ESPIPE),
    socket/pipe (EINVAL/EMFILE/EIO), malloc/calloc (ENOMEM),
    fork (EAGAIN/EIO), execv (EINVAL/E2BIG/ENOMEM/ENOENT), waitpid
    (ECHILD/EIO), connect/bind/listen/accept/send/recv (EINVAL/EIO).
- `errortest` checks open ENOENT, close EBADF, malloc ENOMEM, socket EINVAL,
  lseek on pipe ESPIPE. `threadtest` sets errno in a worker and verifies the
  main thread's errno is unchanged.
- No kernel ABI addition; POSIX errno policy remains in libc.

## Current limits

- Many failure paths still use generic EIO or leave errno unchanged; no
  exhaustive mapping from process-server/FS/net errors.
- No `strerror`/`perror`, no `errno` reset semantics beyond what callers do.
- Values are conventional libc constants, not a Linux syscall/ABI contract
  (Capax does not implement Linux syscall numbers).
- `errno` is per C thread TCB; native/Rust services do not use it, and a
  thread created outside the C pthread library falls back to the main slot.
- No `errno` for signal/termios/stdio corner cases and no thread-local locale
  state.
- TLS variables (`__thread`) are still separate and unimplemented.

## Verification

- `errortest` and `threadtest` pass in `posix-shell-smoke`; all-target CI
  remains green.

## Evidence

- `errortest` checks open/close/malloc/socket/lseek errno; `threadtest` checks
  worker/main isolation.
- CI: 223.17 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  747,224 bytes; H618 base 481,496 bytes; native image 304,568 bytes.
