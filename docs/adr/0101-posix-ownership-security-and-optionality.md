# ADR-0101: POSIX ownership, credentials and optionality

- Status: Accepted
- Date: 2026-12-20
- Related: ADR-0075, ADR-0099, ADR-0100, ADR-0102

## Context

The POSIX bring-up landed before a POSIX process server existed. Today
`posix-service` owns app fd tables, cwd and socket fds; `fs-service` owns file
data and the filesystem namespace; `libc` keeps a child table; the kernel
exposes native process ids that POSIX code currently treats as PIDs. That is a
working bring-up state, but it is not a clean ownership model and must not be
extended into a second kernel.

The user's architectural direction (2026-12-20) requires a thin mechanism-only
kernel, a POSIX personality as an optional user-space broker, source-level
compatibility with no Linux binary ABI, and measured hot paths.

## Decision

### One owner for each state

| State | Sole owner | Kernel? |
| --- | --- | --- |
| Native process/thread identity, address spaces, capability tables, wait/exit, generic thread upcalls | kernel | yes, mechanisms only |
| POSIX PID/PGID/session namespace, credentials, process graph, signal dispositions/masks, fd table, cwd, environment, stdio | POSIX personality service, process module | no |
| Filesystem namespace, inodes, directories, file data/block mapping | `fs-service` (native) | no |
| Network interfaces, ARP/DHCP/TCP/UDP endpoints | `net-service` (native, smoltcp) | no |
| Socket fds and POSIX socket API adapter | POSIX personality service | no |
| MMIO/IRQ/DMA/device capabilities | device manager and native drivers | only the capability mechanism |
| Optional `/dev` names | POSIX VFS front-end mapping to native services | no |

Rules:

- Kernel native process/thread ids are **not** POSIX PIDs. The POSIX process
  module owns the mapping, the PID namespace and the process graph. A process
  may not expose a native id as a POSIX PID.
- `libc` may cache process metadata, but it is not the source of truth and must
  not keep its own process/fd tables.
- `fs-service` never keeps POSIX fd tables or credentials. The POSIX
  personality front-end owns the fd/cwd/path view and calls the FS backend.
- The personality service now hosts the co-located process server module,
  VFS front-end and socket adapter for bring-up performance (ADR-0104). These are
  **logical modules with separate tables and interfaces**, not one globals
  bag. If measurements or TCB isolation require it, the process/signal module
  becomes a separate protection domain without changing ownership.
- No duplication of PID, child-handle, fd or cwd tables between modules.

### Security and credentials

- Kernel has no UID, GID, root, setuid or POSIX permission semantics.
- Credentials and permission checks live in the POSIX personality/VFS layer.
  setuid/setgid, if added, is an explicit capability delegation from a trusted
  launcher, not a kernel root transition.
- POSIX root is not a kernel capability. A process gets only the capabilities
  explicitly delegated to it.
- POSIX processes never receive device capabilities (MMIO/IRQ/DMA); optional
  `/dev` entries are a VFS front-end to native services.
- The process/signal module is the TCB: capability-minimal for its role, no
  device capabilities, quotas and revocation, and restartable or at least
  unable to take down unrelated services. During the co-located bring-up the
  combined personality service also holds FS/net capabilities for its VFS and
  socket modules; this is a known TCB limitation and a reason to split when
  the privilege set or failure domain grows. No device capability is ever
  granted to it.
- POSIX is optional. A native-only image without C/POSIX and without the
  personality service must remain buildable, bootable and smaller. The native
  shell, native services and device path must not depend on the POSIX service.

### Compatibility and libc

- Compatibility is source-level, recompiled for Capax with clang/LLVM. There
  is no Linux syscall ABI, no Linux binary loader, no kernel `/proc`, and no
  kernel module model.
- The reference libc is musl. The current hand-written bring-up libc is frozen
  after the currently declared subset; new work prepares a thin musl adapter
  rather than growing it indefinitely. Static linking comes before dynamic
  linking, TLS and C++ exceptions.
- Optional compatibility shims (`epoll`, `eventfd`, `getrandom`, ...) are
  user-space library/source surfaces, not another syscall translation daemon.

### Performance policy

- Structural budgets for the declared POSIX subset: local state (`getpid`,
  `getppid`, signal mask, TLS, cached clock data) **0 IPC**; `clock_gettime` at
  most one kernel syscall and 0 IPC; file/socket resource operations at most
  **one user-space IPC round trip** to the service that owns the resource; bulk
  I/O uses shared pages/DMA and **no payload copy through a server**.
- The current bring-up has two-hop file I/O (`libc -> posix-service ->
  fs-service`) and two-hop socket I/O (`libc -> posix-service -> net-service`)
  plus inline copies. This is a debt to measure, not a claim. If a second hop
  is retained, it must be justified by a measurement or removed by
  co-location/capability delegation.
- Measurement belongs in a separate build/run path. QEMU TCG is correctness
  only; latency mean/p50/p99, IPC hops and bytes copied are measured under
  HVF/KVM and later H618. Numeric ceilings are set from the first measured
  baseline.
- No hot-path heap allocation, generic serialization or dynamic dispatch.

### Current deviations (must be removed)

- The POSIX process server module now owns POSIX PIDs, the process graph and
  delegated child handles; C fork/getpid/getppid/waitpid use it (ADR-0104).
  Fd/cwd cloning remains lazy and wait polling is single-threaded; no credits/
  credentials or process groups exist yet. A generic upcall mechanism and a
  first POSIX signal mapping exist on arm64 (ADRs 0105/0106): the process
  server owns signal dispositions, masks and default actions, while the kernel
  only carries pending upcall bits. Asynchronous SIGCHLD/SIGPIPE, handler-mask
  semantics, stop/continue and permission checks are still open.
- The kernel still has a legacy `SYSCALL_CONSOLE_READ` path used by C stdin;
  per-process stdio must move to native console/terminal services.
- Generic mechanisms used by user-mode tests are feature-gated behind
  `task-smoke`/`init-smoke`; production/native builds need a deliberate
  mechanism configuration.
- The custom libc continues to grow; it must stop at the declared bring-up
  subset before the musl adapter.
- Sockets are client-only plus an uncommitted UDP WIP; TCP server and DNS are
  still missing. The WIP is parked and is resumed under the "sockets complete"
  increment.

## Consequences

- POSIX policy has one home and can be evolved without kernel changes.
- The process server must be added as an owner, not as another set of ad-hoc
  tables in the VFS or libc.
- Co-location is a performance decision, not permission to merge policy
  modules; the TCB privilege set is measured and can be split.
- The native-only image becomes a CI acceptance test for optionality.
- The current two-hop/copy costs are explicit and enter the performance gate.

## Acceptance

- Native-only arm64 initrd boots the native shell without the POSIX service
  and without C/POSIX images; it is smaller than the POSIX image.
- `make ci` remains green.
- Every later ownership change updates this ADR or adds a superseding ADR.

## Evidence

- `native-smoke`: native-only arm64 initrd (296,376 bytes, 15 entries) boots
  without `posix`/`sh`/`u`/C images and runs the native shell; POSIX initrd is
  471,144 bytes, 24 entries.
- Build independence: `native-smoke` depends only on the kernel build and
  native service images; the POSIX initrd is not a build dependency.
- CI with `native-smoke`: 189.54 s, 157 smoke OK, 0 warnings, 105 host tests.
- Ownership/performance baseline for PID/fd/cwd/stdio and hot paths remains the
  next measured increment; the counter/harness is in ADR-0103.
