# ADR-0001: Native-first microkernel with an optional POSIX personality

- Status: Accepted
- Date: 2026-12-15
- Scope: Architecture baseline

## Context

capax must be a small capability-based microkernel with a native asynchronous
service model. At the same time, source-compatible reuse of large open-source
projects eventually requires POSIX and a C/C++ runtime. Putting POSIX concepts
in the kernel would corrupt the native model and make the minimal image larger.

## Decision

1. The kernel exposes mechanisms only: address spaces, threads, address-space
   cloning/CoW, context control, capabilities, endpoints, notifications, shared
   memory, IRQ/MMIO/DMA capabilities, and timers. It contains no POSIX paths,
   file descriptors, PIDs, UIDs, signals, sockets, errno semantics, drivers, or
   filesystems.
2. Native APIs are typed, asynchronous, and non-blocking. The kernel's syscall
   ABI is not POSIX; policies are implemented by user-space servers.
3. Drivers, filesystem, network, display/audio logic, and the POSIX personality
   run in user space. The only kernel-resident devices are arch/platform
   essentials: interrupt controller, timer, MMU, entry/exit, and early debug
   UART.
4. Native APIs stay independent of POSIX. The POSIX layer consumes native
   services; it never gets its own drivers, storage stack, or network stack.
5. POSIX is built as a separate, optional user-space library/personality. A
   native-only boot must remain possible and smaller.
6. Native code (kernel, native servers, native APIs, drivers) is Rust. C/C++ is
   allowed only in the optional compatibility layer, with provenance notes and
   an ADR for non-trivial imports.

## Consequences

- The native image can boot without the compatibility layer and remains the
  primary execution model.
- POSIX process/fd/signal/socket policy lives in a user-space server backed by
  kernel address spaces and threads. Kernel mechanisms must be sufficient for
  `fork`, signals, TLS, and blocking POSIX calls that park threads on native
  notifications.
- Drivers are isolated and restartable; kernel size stays small.
- Porting existing software becomes a separate platform effort rather than a
  kernel ABI requirement. The compatibility strategy is ADR-0007.
- Every new syscall or object must be justified as a mechanism, not policy.
