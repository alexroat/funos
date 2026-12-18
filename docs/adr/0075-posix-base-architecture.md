# ADR-0075: POSIX base architecture — thin kernel, user-space handlers, source-level toolchain

- Status: Accepted direction (2026-12-18); implementation not started
- Date: 2026-12-18
- Related: ADR-0001, ADR-0007, ADR-0008, ADR-0063

## Context

The user expects, once capax reaches M4, a usable POSIX base for recompiling
POSIX applications, with files, processes and device handlers that are simpler
and more linear than Linux. M4a-d delivered the native microkernel services and
the QEMU desktop, but no POSIX layer, C library, C toolchain or hierarchical
filesystem. `docs/posix-profile.md` therefore still declares no POSIX support.

Linux complexity comes from placing filesystems, process policy, device
drivers, namespaces and a large syscall ABI in one kernel. capax must not copy
that shape.

## Decision

1. **Kernel = mechanisms only.** Threads, address spaces, scheduling, IPC,
   capabilities, timers, interrupts, MMIO/DMA grants and ELF loading stay in
   the kernel. No VFS, file descriptors, PIDs, signals, sockets or driver policy
   are added to the kernel.
2. **Processes.** A user-space POSIX personality server owns PIDs, credentials,
   file-descriptor tables, cwd/environment, signal dispositions and the process
   graph. POSIX processes are backed by kernel address spaces and threads. The
   process server uses native spawn/exec/Wait and address-space mechanisms;
   no Linux syscall ABI or Linux binary personality is introduced (ADR-0007).
3. **Files.** A persistent hierarchical filesystem replaces the flat CAPAXFS
   shell-only format. A user-space VFS/fs server owns path resolution, file
   descriptors, directories, metadata and open/read/write/close/stat operations.
   The kernel only sees block/device endpoints.
4. **Devices.** The device tree is the hardware description. The user-space
   device manager parses it and binds driver handler services, granting each
   handler capabilities for its MMIO/IRQ/DMA resources. Actual drivers remain
   user-space services/modules loaded from the image; there is no Linux-style
   kernel driver/module model and no kernel device-file layer. `/dev` entries
   are an optional POSIX VFS front-end that maps names to device services;
   native clients use typed endpoints directly. The kernel never creates
   `/dev` nodes.
5. **Toolchain.** `capax-cc`/`capax-c++` wrappers around the installed clang,
   a capax sysroot with headers, crt0, linker script and a libc (musl is the
   preferred source-level base per ADR-0007) let applications be recompiled
   from source for QEMU arm64. Static linking comes first; dynamic linking,
   C++ exceptions and a wide libc surface are later milestones. Linux-specific
   syscalls are not emulated; portable POSIX source is the compatibility target.
6. **Simpler and linear means:** one mechanism per concern, explicit
   capabilities, policy in one user-space server where it belongs, and no
   duplicate kernel VFS/process/driver models. POSIX is a compatibility
   personality on top, not the definition of the kernel.
7. **Phases.** P1: declared POSIX bring-up profile + hierarchical FS + VFS/fd
   layer. P2: C toolchain/libc/hello + cat/ls. P3: exec/fork/wait, signals,
   pipes and POSIX shell. P4: threads/TLS/timers, sockets and wider utilities.
   Each phase gets tests, a conformance matrix and an ADR before claiming it.

## Consequences

- The kernel stays small and testable; POSIX features can evolve behind a
  stable mechanism boundary.
- POSIX calls need user-space IPC/server round trips; correctness and
  concurrency of the personality server become critical.
- No direct execution of prebuilt Linux binaries; applications must be
  recompiled or adapted. Source-level portability and a real libc are mandatory.
- `/dev` is optional and additive, not the native device API.
- H618 physical validation remains deferred until the user tests the existing
  QEMU/H618 artifacts; the POSIX base is developed and tested first on QEMU
  arm64.

## First deliverable (not yet implemented)

A declared POSIX bring-up subset with a hierarchical persistent filesystem,
POSIX file descriptors/path resolution and `capax-cc` able to build a static C
program. Tests must show the built program running under QEMU and performing
open/read/write/close/stat plus directory operations before POSIX support is
claimed.
