# ADR-0075: POSIX base architecture — thin kernel, user-space handlers, source-level toolchain

- Status: Accepted direction (2026-12-18); partially implemented (2026-12-20). See ADR-0101/0102 for ownership and generic mechanisms.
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
   the kernel. No VFS, POSIX file descriptors/PIDs/UIDs/signal dispositions,
   sockets or driver policy are added to the kernel. POSIX-agnostic generic
   mechanisms (controlled thread notification/upcall, per-thread TLS, VM
   mappings, quotas/revocation and process-handle delegation) are allowed only
   after their own ADR, with no POSIX namespace or semantics in the kernel
   (ADR-0102).
2. **Processes.** A user-space POSIX personality/process server owns POSIX
   PIDs, credentials, file-descriptor tables, cwd/environment, signal
   dispositions, stdio and the process graph. POSIX processes are backed by
   kernel address spaces/threads; kernel native process ids are not POSIX PIDs.
   The server may be co-located with the VFS front-end as logically separate
   modules, with a single owner per table and no duplicate fd/PID state
   (ADR-0101). It uses native spawn/exec/wait and address-space mechanisms; no
   Linux syscall ABI is introduced (ADR-0007).
3. **Files.** A persistent hierarchical filesystem replaces the flat CAPAXFS
   shell-only format. The native FS backend owns the filesystem namespace,
   directories, metadata, file data and block mapping. A POSIX VFS front-end
   (a logical module of the personality service, ADR-0101) owns per-process
   fd/cwd/path state and the open/read/write/close/stat API; the kernel only
   sees block/device endpoints.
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
   from source for QEMU arm64. The current minimal libc is bring-up only and
   is frozen at its declared subset; new work prepares a thin musl adapter
   instead of growing it indefinitely. Static linking comes first; dynamic
   linking, C++ exceptions and a wide libc surface are later milestones.
   Linux-specific syscalls are not emulated; portable POSIX source is the
   compatibility target.
6. **Simpler and linear means:** one mechanism per concern, explicit
   capabilities, policy in one user-space server where it belongs, and no
   duplicate kernel VFS/process/driver models. POSIX is a compatibility
   personality on top, not the definition of the kernel.
7. **Phases.** P1: declared POSIX bring-up profile + hierarchical FS + VFS/fd
   layer. P2: C toolchain/libc/hello + cat/ls. P3: exec/fork/wait, signals,
   pipes and POSIX shell. P4: threads/TLS/timers, sockets and wider utilities.
   Each phase gets tests, a conformance matrix and an ADR before claiming it.
   Current state: FAT32/ext4, C bring-up libc/toolchain, minimal POSIX shell,
   timers and client sockets are implemented; a POSIX process server module
   now owns PIDs/process graph and delegates child handles for
   fork/getpid/getppid/waitpid (ADR-0104). Signals, per-process stdio, user
   threads/TLS and general VM remain. Shared memory/fork/wait still use native
   kernel mechanisms underneath the process server (ADR-0101).

## Consequences

- The kernel stays small and testable; POSIX features can evolve behind a
  stable mechanism boundary.
- POSIX calls need user-space IPC/server round trips; correctness and
  concurrency of the personality server become critical.
- No direct execution of prebuilt Linux binaries; applications must be
  recompiled or adapted. Source-level portability and a real libc are mandatory.
- `/dev` is optional and additive, not the native device API.
- POSIX is optional: a native-only image without the personality service and
  C/POSIX must remain smaller and bootable (ADR-0101).
- H618 physical validation remains deferred until the user tests the existing
  QEMU/H618 artifacts; the POSIX base is developed and tested first on QEMU
  arm64.

## 2026-12-20 amendment

The implementation now includes standard FAT32/ext4, a C toolchain and
bring-up libc, a POSIX personality/VFS front-end, a native POSIX shell,
smoltcp DHCP/client sockets, and monotonic timers. The following remain open
and are governed by ADR-0101/0102:

- ownership split between native process identity, POSIX PID/process graph,
  fd/cwd/stdio and the FS/network backends;
- generic kernel mechanisms for upcall/interruption, TLS, VM and quotas;
- musl adapter instead of further hand-written libc growth;
- measured hot-path budgets (IPC hops/copies) before claiming POSIX performance.

## First deliverable (implemented in the bring-up subset)

A declared POSIX bring-up subset with a hierarchical persistent filesystem,
POSIX file descriptors/path resolution and `capax-cc` able to build a static C
program. Tests must show the built program running under QEMU and performing
open/read/write/close/stat plus directory operations before POSIX support is
claimed.
