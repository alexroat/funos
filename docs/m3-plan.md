# M3 implementation plan

Status: M3 objective complete (2026-12-17); process-owned address spaces, service
restart, and non-arm64 user loaders are deferred hardening. The M3.5 SMP gate is
CLOSED GREEN per ADR-0046 after the ADR-0042 reopening (M3.5h/i/j complete); see
`docs/m35-plan.md`. M4a is complete and accepted (ADR-0057): M4a.1 (boot handoff and virtio-mmio
discovery), M4a.2 (endpoint capability transport), M4a.3a (device
directory/capabilities/MMIO), M4a.3b1 (DMA/surface buffers), M4a.3b2
(per-device GIC IRQ delivery), M4a.4 (VirtIO MMIO and display), M4a.5
(virtio-input/input), M4a.6 (terminal/visual shell), and M4a.7 (x86_64 user
boot/virtio-pci/visual) are complete; post-acceptance remediation (x86_64
PCI INTx/PIC, separate device-manager service, terminal scrollback/QMP Shift,
x86_64 exec-smoke) is complete (ADR-0058..0061); see `docs/m4a-plan.md`. Started 2026-12-17; M3.0 (native ABI and capability-table
model), M3.1a (global object table), M3.1b1 (explicit blocking/wait queues),
M3.1b2a (thread table / run-queue split), M3.1b2b (thread identity and
kernel-stack reclaim), M3.2a (native IPC message/capability-space/object
models), M3.2b (kernel process/capability wiring and native syscall
dispatch), M3.2c1 (kernel endpoint/notification operations and self-test),
M3.2c2 (user-pointer IPC syscalls and arm64 user IPC smoke), M3.3a (static
ELF init loading and arm64 initrd), M3.3b1 (user address-space teardown), M3.3b2a (initrd archive, process
objects, spawn/wait), M3.3b2b (exec), M3.3b3/M3.4a (native runtime, console
service, serial shell), M3.2c3a (shared-memory objects/mappings), and
M3.2c3b (blocking endpoint/notification/process waits) are complete.
Reference target: arm64 QEMU virt; validation order arm64 -> x86_64 -> arm32 ->
x86_32. All four targets remain buildable and bootable.

## Objective

Turn the M2 kernel core into a capability/IPC system with a native init,
static image loading, a console service, and a text shell over serial. M3 is
the first user-visible service slice; M3.5 SMP and M4a framebuffer/terminal
work start only after M3.

## Scope

In scope:

- native capability/object model and handle/error ABI;
- endpoint, notification, shared-memory IPC, reply ordering, revocation;
- thread objects separated from per-CPU run queues, blocking/wakeup, reclaim;
- init service, initrd, static ELF loading, spawn/exec/wait, service restart;
- native user runtime, console service, and a text shell over the serial
  console;
- IPC/context-switch/syscall measurements and crash/restart tests.

Explicit non-goals for M3: POSIX/libc, filesystem/storage, network, framebuffer
or graphics, active SMP (M3.5 gate), window management, and general external
board support.

## Increments

- **M3.0 Native ABI and capability-table model (complete 2026-12-17):** accept
  ADR-0013; add 32-bit `Handle`, `Rights`, `Badge`, the native `Error` taxonomy
  and signed-word encoding, and the host-tested per-process `CapabilityTable`.
  The global object table/refcount ownership integration is next.
- **M3.1a Global object table (complete 2026-12-17):** `ObjectId` with
  generation-protected slots, `ObjectKind`, `ObjectTable<N>`, reference-counted
  object ownership, last-reference reclaim, and a capability-table retain/revoke
  pairing test.
- **M3.1b1 Explicit blocking and wait queues (complete 2026-12-17):**
  `block_current_and_switch` with saved context; fixed-capacity FIFO
  `WaitQueue<N>` with duplicate/full rejection, removal, and wake-one/all
  scheduler integration.
- **M3.1b2a Thread table / run-queue split (complete 2026-12-17):** separate
  `ThreadTable<N>` thread metadata from `RunQueue` ready/current/tick state,
  keep a compatible `Scheduler` facade, make capacity const-generic, and use 64
  kernel threads (16 default for host tests).
- **M3.1b2b Thread identity and kernel-stack reclaim (complete 2026-12-17):**
  generation-protected `ThreadId`, dead-slot reclaim with stale-id rejection,
  revert to the next generation (retire at wrap), IRQ-safe frame allocator, and
  a timer reaper that frees dead non-current kernel stacks. User address-space
  root/leaf teardown is deferred to M3.3 process loading.
- **M3.2a Native IPC ABI and object models (complete 2026-12-17):** 64-byte
  `Message`, refcounted `CapabilitySpace` over the object table, and
  host-tested endpoint/notification/shared-memory state machines with
  scheduler wait queues. See ADR-0015.
- **M3.2b Kernel capability spaces and syscall dispatch (complete 2026-12-17):**
  fixed-capacity kernel process table, global object/endpoint pools,
  thread-to-process binding, 31-bit handle correction, and native syscall
  dispatch for endpoint create, capability duplicate, and capability revoke.
  See ADR-0016.
- **M3.2c1 Kernel endpoint/notification operations (complete 2026-12-17):**
  nonblocking endpoint send/recv with SEND/RECV rights and sender badge,
  notification create/signal/take with WAIT/SIGNAL rights, final-capability
  object cleanup for both pools, and an extended kernel self-test (message
  roundtrip plus signal/take/WouldBlock).
- **M3.2c2 User-pointer IPC syscalls and arm64 user smoke (complete 2026-12-17):**
  little-endian message byte ABI, writable user-range validation/copy-to-user
  on all four targets, endpoint send/recv and notification create/signal/wait
  syscalls with rights checks, and an arm64 EL0 IPC payload through real trap
  entry. See ADR-0017.
- **M3.2c3 Blocking IPC and shared memory (deferred):** blocking
  send/recv/wait with scheduler/re-schedule and timeouts, shared-memory
  object/mapping path, reply/ordering rules, and user IPC smoke expansion
  beyond arm64. Deferred until the M3.3 process/address-space path can own
  mappings and teardown.
- **M3.3a Static ELF init and arm64 initrd (complete 2026-12-17):** standalone
  no_std user ELF build, host-tested ELF64 parser, arm64 W^X ELF loader,
  QEMU custom-DTB initrd handoff, and an init ELF loaded from the boot module
  and executed as a user process. See ADR-0018.
- **M3.3b1 User address-space teardown (complete 2026-12-17):** architecture
  page-table/leaf-frame destructors on all four targets, reaper integration, and
  a frame-count VM self-test in task-smoke. See ADR-0019.
- **M3.3b2a Initrd archive, process objects, and spawn/wait (complete
  2026-12-17):** named initrd images, process exit state/code, `Process`
  capability, spawn by name, nonblocking wait, and a process self-test. See
  ADR-0020.
- **M3.3b2b Process lifecycle completion (next):** exec, process/address-space
  ownership, init capabilities/manifest, and service restart.
- **M3.3b3/M3.4a Native runtime, console service, and shell (complete
  2026-12-17):** shared no_std runtime, polled serial input, bootstrap
  capability transfer on spawn, separate console-service process, serial line
  shell with help/echo/run/exit, and scripted QEMU transcript. See ADR-0021.
- **M3.3b2b Exec (complete 2026-12-17):** arm64 `SYS_EXEC` loads a named initrd
  image into a fresh private address space, preserves process/capability/thread
  identity, resets the EL0 trap frame, switches the root, and destroys the old
  tree. See ADR-0022.
- **M3.2c3a Shared-memory objects and mappings (complete 2026-12-17):**
  frame-owned SharedMemory objects, create/map syscalls, fixed shared window,
  mapping lifetime, teardown/exec detachment, and an init/shared-child
  cross-process magic check. See ADR-0023.
- **M3.2c3b Blocking IPC (complete 2026-12-17):** blocking endpoint send/recv,
  notification wait, and process wait via wait-queue registration, the
  blocked-syscall trap spin-off, and runtime retry wrappers. See ADR-0024.
- **Post-M3 hardening (deferred):** process-owned address spaces, service
  restart policy, non-arm64 user loaders/console services, timeouts/reply
  ordering, and a non-polling serial input path. The M3 objective list is
  complete; the M3.5 SMP gate is closed GREEN by ADR-0046 (M4a next, no M4a
  code started).
- **M3.3b2c Process-ownership and service hardening:** move address-space
  ownership onto the process, service restart policy, init manifest, and
  non-arm64 user loaders.
- **M3.4 Native shell:** minimal native user runtime, shell line editing,
  built-ins, child spawn/exit status, fault and restart handling; markers and
  deterministic transcripts over serial.
- **M3.5 handoff:** after M3, start the SMP gate (ADR-0009): 2-4 vCPUs, AP
  bring-up, per-CPU scheduler/timer, cross-core IPC/wakeup, TLB shootdown,
  capability refcounts and stress tests on all four targets.

## Test gates

- Host tests for handle encoding, generation wrap, rights, capability-table
  allocation/revocation, object refcounts, scheduler wait/wakeup, and
  thread/run-queue separation.
- arm64 QEMU: init starts, a child is spawned/executed, the shell prints a
  prompt, runs built-ins, spawns a child, and reports its exit status; a
  deliberately crashing service is restarted by init.
- All four targets continue to compile and pass normal/panic boot smoke while
  M3 features are reference-target-first; skips stay explicit.
- Measure and record IPC round-trip, context-switch, syscall, service restart,
  and shell command timings. QEMU TCG is correctness evidence, not a performance
  baseline.
- M3.5 gate was reopened by ADR-0042 for the full lock split and multi-initiator TLB hardening; ADR-0046 closes it GREEN. M4a is complete and accepted (M4a.1-M4a.7; ADR-0057); post-acceptance remediation is complete (ADR-0058..0061).

## Design constraints

- No `ThreadId` in syscalls or IPC; handles are capabilities.
- No permanent global kernel lock; no spinlock around blocking operations or
  IPC.
- Kernel stays free of POSIX and device policy; native services own policy.
- All user memory is validated before kernel access; capabilities are the only
  way to reach objects/devices.
- Keep the kernel small; prefer fixed-size pools/slabs over a general heap in
  hot paths; measure before optimizing.
- No Linux driver model, kernel video driver, or kernel filesystem. VirtIO and
  display/input/terminal drivers remain user-space M4 work.

## Risks and open decisions

- Object table/refcount ownership and revocation across capabilities must be
  fixed before endpoints; in-flight IPC reference rules are part of M3.2.
- Blocking/wakeup and per-CPU run-queue split touch the verified M2 scheduler;
  keep the 16-thread policy tests as the regression baseline.
- The QEMU direct-boot paths need a reliable initrd/module handoff before
  spawn/exec; x86 Multiboot2/PVH and ARM DTB paths differ.
- Static ELF loader first; PIE/dynamic linking and POSIX process semantics wait
  for the POSIX layer.
- The image has no kernel heap today; capability tables, endpoints, and thread
  objects need a deliberate slab/pool policy.
- Keep arm64 first and all four targets compiling/booting; explicit feature
  skips are acceptable only when documented and reported.
- 2026-12-17: M3.1a global object table: `ObjectId`, `ObjectKind`, `ObjectTable<N>`, generation checks, RefCount ownership, reclaim on last reference, and capability retain/revoke pairing tests. Clean-tree `make ci` passed in 122 s with 50 host tests.
- 2026-12-17: M3.1b1 explicit blocking and wait queues: immediate block/switch with saved context, fixed FIFO WaitQueue with remove/wake-one/wake-all, and host tests. Clean-tree `make ci` passed in 137 s with 54 host tests.
- 2026-12-17: M3.1b2a thread table / run-queue split: ThreadTable owns thread metadata, RunQueue owns per-CPU ready/current/tick state, SchedulerN<N> is the facade, kernel uses 64 threads. Clean-tree `make ci` passed in 120 s with 62 host tests.
- 2026-12-17: M3.1b2b thread identity and stack reclaim: ThreadId slot+generation, generation-wrap retirement, scheduler reclaim, IRQ-safe frame allocator, timer reaper frees dead non-current stacks. Clean-tree `make ci` passed in 120 s with 65 host tests. Address-space teardown remains M3.3.
- 2026-12-17: M3.2a native IPC ABI and object models: 64-byte Message, CapabilitySpace with object refcount ownership, endpoint/notification/shared-memory host models, scheduler-generic wait queues. Clean-tree `make ci` passed in 122 s with 74 host tests.
- 2026-12-17: M3.2b kernel process/capability wiring and syscall dispatch: process table, endpoint pool, thread binding, corrected 31-bit handles, native capability syscalls, and a self-test on all four task-smoke targets. Clean-tree `make ci` passed with 79 host tests.
- 2026-12-17: M3.2c1 kernel endpoint/notification operations: nonblocking send/recv, notification signal/take, rights checks, pool cleanup, extended all-target self-test. `make ci` passed in 67 s with 80 host tests.
- 2026-12-17: M3.2c2 user-pointer IPC ABI and arm64 user smoke: message byte encoding, copy/validate user ranges, endpoint/notification syscalls, and arm64 EL0 IPC payload through traps. `make ci` passed in 62 s with 81 host tests.
- 2026-12-17: M3.3a static ELF init and arm64 initrd: user no_std ELF build, ELF64 parser, W^X loader, custom-DTB/QEMU-loader initrd, and init ELF execution. `make ci` passed in 80 s with 83 host tests.
- 2026-12-17: M3.3b1 user address-space teardown: page-table/leaf-frame destructors, reaper integration, and VM self-test on all four task-smoke targets. `make ci` passed in 57 s with 83 host tests.
- 2026-12-17: M3.3b2a initrd archive/process objects/spawn/wait: named initrd images, process exit state/code, Process capability, spawn by name, nonblocking wait, and process self-test; arm64 init spawns child (exit 7) and exits 42. `make ci` passed in 91 s with 87 host tests.
- 2026-12-17: M3.3b3/M3.4a native runtime/console service/shell: shared no_std runtime, serial console read, spawn bootstrap capabilities, user-space console service, and scripted shell over serial. `make ci` passed in 95 s with 87 host tests.
- 2026-12-17: M3.3b2b exec: arm64 exec replaces the current ELF while preserving process/capabilities/thread, resets the user frame, switches root, frees the old address space; `exec-smoke` runs `exec child` from the shell. `make ci` passed in 96 s with 87 host tests.
- 2026-12-17: M3.2c3a shared-memory objects/mappings: create/map, frame-owned shared pages, cap/mapping lifetime, teardown/exec handling, bootstrap-slot generation reset, and cross-process magic verification. `make ci` passed in 50 s with 89 host tests.
- 2026-12-17: M3.2c3b blocking IPC: wait-queue registration/wakeup for endpoints, notifications and process wait; trap-frame blocking with WouldBlock retry; runtime blocking wrappers; init notifier test and blocking shell/init waits. `make ci` passed in 84 s with 89 host tests.
