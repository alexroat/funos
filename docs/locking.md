# Locking and concurrency inventory

This document records the locks used by the M3.5 SMP kernel, their ordering
rules, and the current transitional limits. It is part of the M3.5 gate's
"documented locking" requirement.

## Lock types

- `IrqLock<T>` (`crates/kernel/src/sync.rs`) disables local interrupts, then
  takes a spinlock. It is required for any lock that can also be taken from an
  interrupt handler on the same CPU.
- `SpinLock<T>` (`crates/kernel-core/src/sync.rs`) is the underlying
  cross-CPU mutual exclusion primitive. It provides no interrupt discipline of
  its own.
- The lock order below must be respected by every path. Locks must not be held
  across operations that can block or return to user mode.

## Lock inventory

| Lock | Kind | Protects | Notes |
| --- | --- | --- | --- |
| `PROCESSES` | `IrqLock<Option<ProcessMetaTable>>` | Process lifecycle metadata, exit state/code, per-process Process-object id, shared/DMA/surface mapping slots, per-process child wait queues | Global process-domain lock. May take `CAPS[p]` and `OBJECTS`; may query the local run queue for the current thread. No scheduler path takes it. |
| `CAPS[p]` | `IrqLock<CapabilitySpace<32>>` | One process's capability space | Per-process capability-domain lock. Taken before `OBJECTS`; no path holds two `CAPS` locks at once. |
| `OBJECTS` | `IrqLock<Option<ObjectState>>` | Object table/refcounts, endpoint and notification payloads, shared-memory records, endpoint/notification used bits, queued capability-transfer references, boot device table and exclusive device claims, DMA/surface buffer records and mapping counts, Device IRQ-route lifetime | Global object-domain lock. Capability lookups, IPC, and capability transfer hold it. May call `wake_thread` (`THREADS -> RUNQUEUES`) and current-thread queries. Never followed by `PROCESSES` or `CAPS`. |
| `DEVICE_IRQS` | `IrqLock<[IrqEntry; 32]>` (arm64/task-smoke) | Per-device GIC INTID, active route, software pending bit, registered waiter | Device IRQ route table. Taken after `CAPS[p] -> OBJECTS` by claim/wait/ack/release paths and from IRQ context. The GIC handler takes only this lock and scheduler locks; it never takes process/capability/object locks. |
| `THREADS` | `IrqLock<ThreadTable<64>>` | Thread metadata: state, priority, kind, context, stack, entry/arg, address-space/process binding, owner CPU | Narrower global thread-table lock. May be followed only by a per-CPU run-queue lock. |
| `RUNQUEUES[cpu]` | `IrqLock<RunQueue>` | Per-CPU ready queues, round-robin cursors, current thread, idle thread, ticks, need-resched | Per-CPU lock. Taken only after `THREADS` when both are required. Never followed by `THREADS`, `PROCESSES`, `CAPS`, or `OBJECTS`. |
| `CONSOLE_LOCK` | `IrqLock<()>` | Serial console output | Leaf lock. Used from thread and interrupt context. |
| `FRAME_ALLOCATOR` | `IrqLock<FrameAllocator>` | Physical frame free list | Leaf lock. Frame zeroing happens after the allocator lock is released; reclaim frees frames under it. |
| `tlb::LOCK` | `SpinLock<()>` | One in-flight TLB shootdown request | The initiator masks local interrupts for the whole request; waiting initiators poll pending TLB IPIs. Target CPUs never take it. Independent of the scheduler and process/capability/object locks. |
| `PENDING` | `PendingIpis` atomics | Pending IPI bits per CPU/kind | Lock-free. |
| Per-CPU state | Atomics / banked registers | Online/timer state, IRQ stacks, current hardware id | No shared lock. |
| x86 TSS/GDT | Per-CPU static data | TSS descriptors, ESP0/RSP0, IST1, TSS selector in TR | One TSS per CPU; BSP builds descriptors before SIPI; APs load their own TR. |

## Ordering

The valid nesting orders are:

```
PROCESSES -> CAPS[p]
PROCESSES -> CAPS[p] -> OBJECTS
PROCESSES -> OBJECTS
CAPS[p] -> OBJECTS
PROCESSES -> RUNQUEUES[cpu]                     (wait-child current-thread query)
CAPS[p] -> OBJECTS -> THREADS -> RUNQUEUES[cpu] (endpoint/notification wake)
OBJECTS -> THREADS -> RUNQUEUES[cpu]            (test notification signal)
CAPS[p] -> OBJECTS -> DEVICE_IRQS               (Device IRQ claim/wait/ack)
OBJECTS -> DEVICE_IRQS                          (Device final release)
DEVICE_IRQS -> THREADS -> RUNQUEUES[cpu]        (IRQ handler waiter wake)
THREADS -> RUNQUEUES[cpu]
RUNQUEUES[cpu] alone for current/ticks queries
FRAME_ALLOCATOR / CONSOLE_LOCK / tlb::LOCK: leaves, never ordered against PROCESSES/CAPS/OBJECTS
```

Rules in force:

1. No path takes `PROCESSES` or `CAPS` while holding `OBJECTS`. No path takes
   `PROCESSES`, `CAPS`, or `OBJECTS` while holding `THREADS` or a run-queue
   lock. The scheduler never calls into process/capability/object locks.
2. No path holds two `CAPS` locks. Initial capability installation holds the
   parent `CAPS`, retains temporary object references, releases the parent lock,
   then locks the child `CAPS` and installs.
3. Endpoint and notification wakeups take `THREADS`, then the owner CPU's
   `RUNQUEUES[cpu]`, while holding `CAPS[p] -> OBJECTS`. Device-IRQ release can
   also wake a waiter after dropping `DEVICE_IRQS` while still holding
   `OBJECTS`; the IRQ handler itself wakes from `DEVICE_IRQS -> THREADS ->
   RUNQUEUES[cpu]`. These are the process/object -> scheduler edges.
4. No process/capability/object path prints while its locks are held.
   Debug/evidence prints happen after the locks are released.
5. The TLB shootdown initiator masks local interrupts for the whole request and
   waits while holding the request lock; waiting initiators poll pending TLB
   IPIs. The TLB lock is never taken while `THREADS`, a run-queue lock,
   `PROCESSES`, `CAPS`, or `OBJECTS` is held. The local test hook runs after the
   timer tick but before `preempt`/`activate`, while the target address space is
   still active. Target handlers are lock-free with respect to the scheduler and
   process locks.
6. IRQ handlers run with the `IrqLock` discipline for `DEVICE_IRQS`,
   `THREADS`, `RUNQUEUES[cpu]`, and `CONSOLE_LOCK`; process/capability/object
   locks are not taken from IRQ context.
7. On arm32 the IRQ handler runs in IRQ mode on a per-CPU IRQ stack
   (ADR-0035), so concurrent handlers cannot corrupt one another's stacks.
8. `PROCESSES`, `CAPS[p]`, and `OBJECTS` are `IrqLock`-protected, so
   interrupt-state nesting is preserved across nested locks. Process teardown
   collects freed child Process ids and runs their teardown after releasing
   `PROCESSES`/`CAPS`/`OBJECTS`; callers destroy address spaces after process
   teardown.
9. `RefCount` (`crates/kernel-core/src/object.rs`) is atomic and supplies the
   last-release signal used by object slots. `OBJECTS` serializes object-table
   retain/release; `CAPS[p]` plus `OBJECTS` serialize capability
   lookup/duplicate/revoke; `PROCESSES` serializes process metadata. Host tests
   exercise concurrent adds/releases, a concurrent last-release race, and the
   final-reference/bulk teardown reports.

DMA/surface mapping (M4a.3b1): `SYS_DMA_CREATE/MAP/PHYS` take
`CAPS[p] -> OBJECTS`; creation/mapping also allocate frames/page tables under
`FRAME_ALLOCATOR`, the same leaf order as shared-memory creation. Buffer
mappings are tracked in `ObjectState` and in per-process `ProcessMeta` fields,
and are detached on `exec`/process teardown. No new lock is introduced.

Device capabilities (M4a.3a): `SYS_DEVICE_COUNT/CLAIM/MAP` take
`CAPS[p] -> OBJECTS`. The boot device table and exclusive claim bits live in
`ObjectState`. Device map allocates user page tables under `FRAME_ALLOCATOR`,
the same leaf order as shared-memory mapping; the device window is skipped by
teardown and excluded from normal user-copy validation.

Device IRQ delivery (M4a.3b2): `SYS_DEVICE_IRQ_WAIT/ACK` take
`CAPS[p] -> OBJECTS -> DEVICE_IRQS`; the current-thread query for a blocking
wait completes before `DEVICE_IRQS`. Device final-release takes
`OBJECTS -> DEVICE_IRQS` and may wake after dropping `DEVICE_IRQS`. The arm64
GIC handler takes `DEVICE_IRQS`, masks the SPI, records pending, and wakes the
waiter through `THREADS -> RUNQUEUES[cpu]`; it never takes `PROCESSES`,
`CAPS[p]`, or `OBJECTS`. The syscall path enables/disables only the claimed
device's SPI; the driver clears the device itself.

M4a.4 (VirtIO MMIO and display) is user-space: it adds no kernel lock or kernel
self-test path. The display service uses the existing Device mapping, DMA/
surface mapping, and `DEVICE_IRQS` wait/ack paths. Its virtio-gpu control
requests validated the first live device-generated GIC SPI and blocking wake.

M4a.5 (virtio-input/input service) is also user-space and adds no kernel lock.
The input service uses the same Device mapping and `DEVICE_IRQS` wait/ack path
and a multi-buffer event queue in the user-space virtio library. The input
event endpoint is an ordinary endpoint capability. M4a.6 later gives the shell
only a send-only terminal output handle (`SEND|DUPLICATE`) to the shared
terminal output/event endpoint, with no RECV right; the terminal is the only
receiver.

M4a.6 (terminal service/visual shell) adds no kernel lock or kernel self-test.
The surface is shared as a DMA-buffer capability; the display sends it and a
private damage endpoint to the terminal, and the terminal commits dirty
rectangles back on a separate endpoint. The shell receives no Device, GPU,
surface, display-control, or raw-event receive capability. The init/display/
input/terminal/shell endpoint graph uses the existing blocking send/recv and
capability-transfer paths; the only device path remains the display's GPU
Device and the input's keyboard Device.

M4a.7 (x86_64 user boot/virtio-pci) adds no kernel lock. The PCI scan runs in
the boot path before ObjectState/process initialization and only reads/writes
PCI configuration space; it populates the existing BootInfo device table. The
DeviceDescription syscall takes the existing CAPS -> OBJECTS order. x86_64
device mappings use the existing fixed device window with an 8-page stride and
PCD|PWT page attributes; ordinary user-copy validation rejects the device
window. At M4a.7 the services polled their virtqueues; that is superseded by
the post-acceptance INTx path below.

Post-acceptance remediation adds no new object-domain lock order. The x86_64
PIC interrupt handler takes only `DEVICE_IRQS` (like the arm64 GIC handler) and
wakes waiters; display/input wait/ack keep CAPS -> OBJECTS -> DEVICE_IRQS.
The shared-line handler masks the PIC line in interrupt context and wakes every
device on the line; the x86_64 ack re-enables the line so the other waiter is
not starved. The device-manager service is a normal user process using existing
endpoint/capability transfer and does not add a kernel lock. Terminal history
is a user-space BSS buffer. The x86_64 exec path runs outside object locks and
uses the existing scheduler/address-space/process APIs; it does not introduce a
new lock nesting (it mirrors the arm64 exec path). Display/input/terminal/shell
endpoints remain unchanged from M4a.6.

Allwinner H3 / Orange Pi PC QEMU bring-up adds no kernel lock. The board target
is an arm32 compile-time platform selection; the serial console is polled, the
MMU uses the existing arm32 short-descriptor path, and the synthetic BootInfo is
single-CPU. H3 device drivers, IRQ delivery, userland and SMP bring-up will
introduce their own locks when they are added; no such path exists yet.

The M4b.1/M4b.2 block and filesystem services add no kernel lock. Init uses the
existing device manager/capability-transfer path; block, filesystem and shell
are user-space processes with their own capabilities, endpoint pairs and shared
page. The four-bootstrap-cap spawn extension only changes the initial cap
installation and adds no new lock ordering. The kernel's existing
OBJECTS/CAPS/DEVICE_IRQS locks are unchanged. The current H618 target path is
QEMU arm64 virt; H3 remains an arm32 board-like test.

The M4c.1 net service adds no kernel lock. Init uses the existing device
manager/Device capability path; virtio-net RX/TX queue handling, ARP and ICMP
run entirely in the user-space service. The transport feature-negotiation
helpers do not touch kernel locking. The QEMU user-mode NIC is a test harness,
not a board driver.

The M4d.1 audio service adds no kernel lock. virtio-snd control/event/TX/RX
queue handling runs in the user-space audio service over the existing Device
capability and IRQ path; the QEMU audio backend is a test harness, not an H618
codec driver.

The M4e.1 desktop shell adds no kernel lock. It is a compile-time variant of the
terminal service using the same display surface, damage endpoint, input event
endpoint, shell and filesystem channels; the only init change is a
`desktop-ui` feature selecting the desktop image.

The H618 early-boot scaffold adds no new kernel lock. The entry drops from EL2
to EL1 before kernel initialization, the boot-area reservation is performed
once under the existing frame-allocator lock, and PSCI CPU_ON still runs under
the existing scheduler/SMP path (HVC on QEMU, SMC on H618). The optional
U-Boot/SPL/ATF firmware build and the serial-initrd userland image are outside
the H618 kernel and change no lock. No H618 device driver or interrupt path
exists yet.

Capability transport (M4a.2): `SYS_ENDPOINT_SEND_CAP` and
`SYS_ENDPOINT_RECV_CAP` take `CAPS[p] -> OBJECTS`. Sending moves one object
reference from the sender's capability table into the endpoint queue; receiving
installs it in the receiver's table and releases the queue reference. Endpoint
object final-release drains queued references under `OBJECTS` and may recursively
destroy released endpoints/notifications/shared memory. Process, thread, and
address-space capabilities are not transferable, so this cleanup does not
re-enter `PROCESSES` and the documented lock order is unchanged.

## Transitional limits

The global `KERNEL` lock is gone. `PROCESSES` and `OBJECTS` remain global
domain locks, and `THREADS` remains the narrower global thread-table lock
accepted in ADR-0043. Endpoint/notification/shared operations hold `OBJECTS`
while accessing the object payload, so IPC operations on different objects
still serialize on the object-domain lock. Per-object endpoint/notification
locks are a future scalability item, not part of the reopened objective's
process/capability/object split.

M3.5j fixed the GICv2 IAR source-CPUID bug on arm64 and arm32 and added
`smp-tlb-multi-smoke`, where every online CPU initiates concurrent shootdowns.
The TLB request lock remains a global per-request lock; concurrent initiators
serialize while one request is in flight. Target CPUs are lock-free with
respect to it.

## Evidence

- Host tests: 105 total, including `refcount_roundtrip`,
  `concurrent_adds_and_releases`, `concurrent_last_release_has_one_winner`,
  the release-report tests, capability-transfer metadata/refusal,
  `CapabilitySpace::take`, the transfer whitelist, and the
  block-only-running thread-state test.
- Kernel self-tests: capability, IPC, process, shared-memory,
  capability-transfer, device-directory/device-claim, DMA/surface,
  device-IRQ (pending/ack + GIC enable/target on arm64), and VM self-tests run
  under `task-smoke`; the GIC SPI register check is arm64-only.
- Kernel stress: `make smp-sched-smoke`, `make smp-tlb-smoke`,
  `make smp-ipc-smoke` (all-target cross-core notification wakeup),
  `smp-exec-smoke`, `smp-user-smoke`, `smp-irq-tlb-smoke`,
  `smp-tlb-multi-smoke` (all online CPUs initiate; all four targets at 2/4
  vCPUs), and the `ap-smoke` / `task-*` matrices.
- The arm64 and arm32 GICv2 acknowledge paths mask `GICC_IAR` to the 10-bit
  interrupt ID before dispatch; the source CPUID is not part of the ID
  (ADR-0045).
- `make ci`: exit 0 in 48.6 s (incremental; full rebuild after shared kernel/H618
  changes was 175.1 s), 0 warnings, 105 host tests, four baseline kernel builds plus the H618
  artifact check and the arm32 H3 target, and the full smoke/SMP matrix
  including QMP display/input/terminal/scrollback visual tests on arm64 and
  x86_64, the M4b block self-test, the M4b.2 visual filesystem save/cat/ls +
  reboot persistence test, M4c.1 virtio-net ARP/ICMP, M4d.1 virtio-snd
  playback, M4e.1 desktop shell and the build-only H618 check (the optional
  U-Boot/SPL/ATF firmware build is outside CI). The reopened M3.5 gate is closed by
  ADR-0046. M4a is accepted by ADR-0057; post-acceptance remediation is
  ADR-0058..0061; H3 QEMU serial boot is ADR-0062; current H618 target and
  QEMU-first path are ADR-0063; M4b.1 block probe is ADR-0064; four-cap
  unidirectional channels are ADR-0065; M4b.2 filesystem is ADR-0066; M4c.1
network is ADR-0067; M4d.1 audio is ADR-0068; M4e.1 desktop is ADR-0069;
H618 early boot is ADR-0070; H618 firmware build is ADR-0071; the serial-initrd image is ADR-0073.
