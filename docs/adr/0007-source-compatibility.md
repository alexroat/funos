# ADR-0007: Source-compatible porting track for open-source software

- Status: Accepted (strategy; implementation begins after the native base)
- Date: 2026-12-16
- Scope: Reuse of open-source libraries/projects

## Context

Recompiling open-source software is the realistic path to a useful ecosystem.
The project explicitly does not require Linux binary compatibility or a dynamic
linker in the MVP, and the native model must not be distorted for POSIX. The
largest reuse wins are portable C/C++ libraries, CLI tools, runtimes, and
later a small browser/UI stack; Linux-kernel-specific projects and modern
browsers are much larger efforts.

## Decision

1. **Binary compatibility is parked.** No Linux syscall ABI, no Linux binary
   personality, and no `__linux__` pretense in the default target. funos ports
   are rebuilt from source.
2. **POSIX plus C/C++ is the reuse layer.** The optional POSIX personality
   provides libc, headers, processes, signals, threads, sockets, files, and
   timers. A permissively licensed libc (musl is the preferred base) and
   LLVM's C/C++ runtime (libc++, libc++abi, libunwind, compiler-rt) are the
   intended baseline, adapted through an ADR with provenance notes. Native
   services, drivers, and the kernel do not depend on this layer.
3. **Toolchain-first compatibility.** Provide `funos-cc`/`funos-c++` wrappers,
   per-target sysroots, CMake toolchain files, Meson cross files, and
   `pkg-config` metadata. The target reports funos explicitly so upstreams can
   choose portable paths; an opt-in compatibility mode plus shims is preferable
   to lying about being Linux.
4. **Linux source shims are optional and user-space.** Common extensions
   (`epoll`, `eventfd`, `timerfd`, `signalfd`, `getrandom`, `memfd_create`,
   futex/condvar support, minimal `/proc` subsets) map onto native
   notifications, timers, shared memory, and threads. They are not new kernel
   syscall ABIs and do not duplicate drivers or the network stack.
5. **Runtime prerequisites are explicit:** dynamic linker/shared libraries,
   correct ELF TLS, C++ exceptions/unwinding, robust pthreads, `mmap`
   (including shared/file-backed and W^X transitions for JIT), and complete
   socket/terminal semantics. Static linking remains acceptable for the native
   MVP, but dynamic linking is an early compatibility objective.
6. **Porting funnel:** POSIX utilities/libc tests first, then portable C
   libraries (TLS/HTTP/compression/images/fonts), then C++ runtimes, then a
   lightweight browser/UI engine. Every port records build patches, test
   results, missing APIs, and license/provenance. GUI reuse additionally needs
   a windowing/display strategy (a native toolkit backend or X11/Wayland
   compatibility server); this is post-MVP.
7. **Native Rust stays primary.** New native services and drivers remain Rust.
   C/C++ code is restricted to optional compatibility components and does not
   get driver privileges.

## Consequences

- The native-only image stays smaller and free of C/C++ runtimes.
- The project can reuse large parts of the open-source C/C++ ecosystem without
  implementing a Linux kernel ABI.
- Each port may still need small upstream/platform patches; "little
  modification" is a goal for portable code, not a guarantee for
  Linux-specific or GUI software. Modern browsers remain a major porting
  project even after the compatibility layer exists.
- musl/LLVM runtime imports must each get an ADR, license note, and tests when
  they are introduced; none are implemented or claimed in M1.
