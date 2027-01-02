# capax architecture

Status: M0/M1 baseline implemented and verified on the four QEMU targets. This
document records the architecture that the MVP is being built against and
separates what exists today from what is planned. `docs/status.md` is the
authoritative list of implemented and verified pieces. The accepted user-space
module ordering is ADR-0008 and the multicore plan/gate is ADR-0009.

## Goals

capax is a small capability-based microkernel with a native, asynchronous,
non-blocking service model. The kernel supplies mechanisms only: address spaces,
threads, capabilities, IPC endpoints, notifications, shared memory, interrupts,
DMA/MMIO access, and timers. Device drivers, filesystems, networking, display,
audio, and every POSIX policy live in user-space servers.

The native model is primary. POSIX is an optional personality and C library on
top of native services. A native-only image must boot, be usable, and be smaller
than a POSIX-enabled image. The kernel and native APIs never expose POSIX paths,
file descriptors, PIDs, UIDs, signal dispositions, sockets, or errno. A generic
capability-controlled thread upcall/interruption, TLS or VM mechanism is not a
POSIX API; POSIX mapping stays in the personality (ADR-0102).

## Non-negotiable constraints

- No device or POSIX policy in the kernel. Only arch/platform essentials are
  allowed there: interrupt controller, timer, MMU setup, entry/exit and early
  debug UART.
- One Rust workspace, small crates, no `std` in the kernel or native servers.
- Every target boots in CI from M1 onward. An unsupported feature on one target
  must compile and report a clear skip; it must not silently disappear.
- No C in the kernel, native servers, native APIs, or drivers. C is confined to
  the optional POSIX layer and requires provenance notes.
- Unsafe code is narrow and carries a `SAFETY` comment. User-controlled input
  must not panic the kernel.
- KISS after correctness. New abstractions and dependencies must pay for
  themselves.

## Performance and security gates

Correctness comes first; security is the next gate and performance is measured,
not assumed (ADR-0005). M1 deliberately had no user mode and used temporary
identity mappings (x86) or an MMU-off boot (ARM); those remain only as early
boot windows. M2.2 installs W^X kernel mappings before `boot OK`, with a
boot-time page-table self-check. M2.3 adds user-mode slices on all four targets
with per-process page tables, guard pages, and handled user permission faults.
Task termination and full user/kernel isolation remain. Capability checks,
pointer and length validation, and "no kernel panic on user input" apply to
every later interface.

The data path is designed for few context switches and copies: small control
messages inline, bulk data through shared-memory rings, coalesced IRQ
notifications, bounded queues, and no kernel heap allocation in hot paths.
Every headline metric has a baseline in `docs/metrics.md`; a performance change
must be justified by measurement. When security and a shortcut conflict,
security wins unless an ADR records the trade-off.

## Trust boundary and kernel objects

The kernel owns physical memory, address spaces, CPU state, and the capability
table. A task can only affect objects for which it holds a capability handle.
Init starts with the root capabilities and delegates them explicitly.

The object model to be implemented in M2/M3 is:

| Object | Purpose |
| --- | --- |
| Address space | Page tables and mappings for a task |
| Thread | CPU context, stack, TLS convention, scheduling state |
| Endpoint | Async message queue for small typed requests and replies |
| Notification | Coalesced event word, waitable with a timeout |
| Shared memory | Frames mapped into one or more address spaces |
| IRQ | Driver-side interrupt delivery and rearm capability |
| MMIO region | Mapped device register window |
| DMA region | Frames usable by a device, with bounds and ownership |
| Timer | One-shot/periodic timer object |

Handles are portable 32-bit integers, not raw pointers: a 15-bit slot, a 16-bit
generation, and bit 31 reserved zero, with rights and badge in the per-process
capability-table entry (ADR-0013, corrected by ADR-0016). Syscalls validate the
handle, access rights, lengths, alignment, and user pointers. The syscall ABI is
defined once in `crates/abi` and implemented per architecture. M3.0 adds the
native handle/error/rights types and capability-table model; M3.1a adds the
global object table; M3.2b adds process/capability syscall wiring.

## Physical memory and kernel mappings (M2.1/M2.2)

A physical frame allocator in `crates/kernel-core` manages 4 KiB frames. The
first version uses a fixed bitmap covering up to 4 GiB of physical address
space (64-bit frame addresses, independent of `usize` width). BootInfo `Usable`
regions are opened, then the first 1 MiB, the linked kernel image, the DTB and
boot modules are reserved. The allocator is protected by an SMP-ready spinlock;
callers must keep interrupts disabled until an IRQ-safe wrapper is introduced.
Extending beyond the 4 GiB cap requires a scalable allocator change.

M2.2 (ADR-0010) replaces the M1 bootstrap mappings with W^X kernel page tables
before `boot OK`. Kernel text is RX, rodata is RO/NX, data/BSS are RW/NX, and no
normal kernel mapping is simultaneously writable and executable. x86_64 uses
4-level paging and maps 4 GiB supervisor identity/direct space with 2 MiB NX
pages. x86_32 uses PAE, maps the lower 3 GiB the same way, and leaves the top
1 GiB for per-process user mappings. Both split the first 2 MiB into 4 KiB
kernel pages.
arm64 uses a 48-bit, 4 KiB-granule stage-1 tree in TTBR0, maps usable RAM blocks
and the UART Device page, and splits the kernel's 2 MiB block. arm32 uses ARMv7
short descriptors (no LPAE), a 16 KiB aligned first-level table from the
contiguous aligned frame allocator, 1 MiB RAM sections, a split kernel section,
and a Device UART section. Every target self-checks leaf permissions and prints
`capax: mmu=wx`. The bootstrap mapping remains only as an early-boot window; the
kernel is supervisor-mapped. M2.3 adds feature-gated user-mode slices on all
four targets; the scheduler/task model is still pending.

## User address spaces (M2.3, all four target slices)

ADR-0011 fixes a 1 GiB per-process user window at 1 TiB on 64-bit targets and
at 3 GiB on 32-bit targets. The window's first and last pages are unmapped
guard pages; user code is RX and user stack/data are RW/NX. Kernel mappings stay
supervisor-only in every process root. On 32-bit targets the identity direct map
is restricted below 3 GiB and physical frames in 3-4 GiB are reserved.

The implemented x86_64 slice creates a private PML4 root, copies the supervisor
kernel mappings, and uses PML4 entry 2 for the user branch. The x86_32 slice
builds a private PAE root, copies kernel PDPT entries 0-2, and uses PDPT entry 3
for the user branch. The arm64 slice creates a private L0 root, keeps the
supervisor kernel mappings in L0 entry 0, and uses TTBR0/L0 entry 2 for the
user window; it installs a vector table at VBAR_EL1, enters EL0 with `eret`,
handles lower-EL synchronous exceptions (including `svc #0`), and saves/
restores x0-x30 plus FP/SIMD state. The arm32 slice creates a 16 KiB-aligned
L1 root, clears the 3-4 GiB window, installs a 32-byte vector table at VBAR,
enters USR mode via SPSR/LR, handles `svc #0` with banked SP/LR, and handles
data aborts by switching from Abort mode to SVC before touching a stack. x86
uses GDT/TSS/IDT and `int 0x80`; arm blocks use `svc #0`. User memory is
validated against the active page tables before a kernel copy. M4a.3a adds a
fixed 32-page device window at 768 MiB: device MMIO mappings use Device-nGnRnE,
are skipped by teardown, and are excluded from normal user-copy validation
(ADR-0050). M4a.3b1 adds a 64-page DMA window at 128 MiB and a 512-page surface
window at 256 MiB; these are normal memory, mapping-counted, and skipped by
teardown (ADR-0051). The M2 low-level boundary tests use feature-gated embedded
payloads;
M3 adds normal init/console/shell user images. A user write to a read-only code
page is caught as #PF/data abort and reported by the kernel; guard-page fault
delivery, invalid-pointer tests, and scheduler-driven task termination are
implemented in M2.5/M3.

## Execution model

Threads are scheduled by a simple O(1) priority scheduler with round-robin within
a priority. An idle thread always exists, one per CPU once SMP is active. M2.4
implements the policy in `capax-kernel-core`: `ThreadTable` owns thread metadata,
`RunQueue` owns per-CPU ready/current/tick state, and the `SchedulerN` facade
keeps the M2 API. The kernel configures 64 threads; host tests use the 16-thread
default. ThreadId is slot+generation, dead non-current slots are reclaimed by a
timer reaper, and their kernel stacks are returned to the frame allocator; user
address-space teardown is still M3.3 work. There are eight priority levels and
trap-frame context switches (ADR-0012, ADR-0013). All four
targets have feature-gated timer preemption: PIT/PIC on x86, GICv2 plus the
generic physical timer on ARM. arm64 saves ELR/SPSR/SP_EL0 and FP/SIMD in its
frame; arm32 saves each SVC-mode thread context on its stack and uses a
transient IRQ stack with mode switching. All four targets schedule user tasks
with per-thread address spaces and user-mode timer preemption; `exit`/fault
terminates only the task. arm32 uses an SVC trampoline with banked USR context
save/restore. The scheduler instance and tick state are per-CPU-shaped, and
IRQ-safe locks protect state shared with the tick path.
M2/M3 foundations are SMP-ready from the beginning (ADR-0009): per-CPU-shaped
state, explicit locking/atomic rules, per-CPU timer/scheduler structures, and
IPI and TLB-shootdown interfaces exist before secondary cores run user tasks.
Only the boot CPU runs user tasks until the M3.5 SMP gate; active multicore
operation is required before M4 device services. No permanent big kernel lock
is planned.

The native runtime is one event loop per server, driven by notifications. Work
is submitted as async request/reply operations. Servers use bounded queues and
explicit backpressure; there is no thread-per-request architecture, no polling by
default, and no blocking data-path syscall. Every wait has a timeout and is
event-driven. Parallelism comes primarily from separate service processes and
application threads; a server gains worker threads only when measurement
justifies them.

Messages of 64 bytes or less travel inline over endpoints: a 32-bit tag, a
32-bit valid-word count, and fourteen 32-bit words on every target (ADR-0015).
Larger transfers use shared-memory capabilities with ownership rules. M3.2a
adds the message ABI, refcounted `CapabilitySpace`, and host-tested
endpoint/notification/shared-memory models. M3.2b adds a fixed-capacity kernel
process table, per-process capability spaces, a global object table and endpoint
pool, thread-to-process binding, and native endpoint-create/capability
syscall dispatch. M3.2c1 adds nonblocking kernel endpoint send/recv and
notification create/signal/take with capability rights and pool cleanup, plus
an extended self-test. M3.2c2 adds the message byte ABI, user-pointer
validation/copy-to-user on all four targets, user endpoint/notification
syscalls, and an arm64 EL0 IPC smoke through real traps. M3.3a adds a standalone
static user ELF build, an ELF64 parser/loader with W^X segment mapping, an arm64
custom-DTB initrd boot path, and an EL0 init process. M3.3b1 adds private
user-page-table teardown on all four targets, reaper integration, and a
frame-count VM self-test. M3.3b2a adds a named initrd archive, process
exit-status/`Process` objects, spawn-by-name from the initrd, and nonblocking
wait. M3.3b3/M3.4a adds a shared no_std runtime, polled serial input, bootstrap
capability transfer on spawn, a separate user-space console service, and a
native serial shell with line editing and initrd child execution. M3.3b2b adds
arm64 in-place exec with capability preservation and old-tree teardown. M3.2c3a
adds frame-owned SharedMemory objects, fixed-window create/map syscalls, mapping
lifetime, shared-window teardown skipping, and a cross-process
init/shared-child magic test. M3.2c3b adds block flags on endpoint send/recv,
notification wait, and process wait, wait-queue registration/wakeup, a
blocked-syscall trap handoff, runtime retry wrappers, and a notifier test.
Further shared-mapping policy, service restart, and process-owned address spaces
remain deferred. M3.5a adds BootInfo CPU topology/start-method discovery from
FDT `/cpus` and ACPI MADT, custom-DTB CPU nodes, and a 2/4-vCPU QEMU smoke
matrix. M3.5b adds per-CPU online state, arm64 secondary stacks/trampoline,
HVC PSCI `CPU_ON`, shared-root MMU enable on APs, and boot-time online
verification. M3.5c1 adds a shared GICv2/generic-timer path, banked per-CPU
PPI setup, minimal AP vectors with a full IRQ trap frame, and per-CPU timer
tick evidence. M3.5c2 adds a global thread table with per-CPU run queues and
current threads, owner-CPU pinning, and AP idle/worker scheduling; a single
global scheduler lock is documented as transitional. M3.5c3 adds GIC SGI
reschedule IPIs, pending-IPI coalescing, remote create/wake kicks, and boot/AP
IRQ classification. M3.5d1 adds an x86_64 low-memory long-mode AP trampoline,
per-AP stacks, LAPIC INIT/SIPI, and online verification while preserving
PIC/PIT delivery. M3.5d2 adds shared GDT/IDT loading, per-AP LAPIC timers,
x86_64 per-CPU scheduler entry, and ICR reschedule IPIs. M3.5e1 adds arm32
PSCI AP bring-up and x86_32 INIT/SIPI with an LAPIC fixmap; all four targets
now boot APs. M3.5e2 adds per-CPU timers, scheduler entry, and SGI/ICR
reschedule IPIs on the 32-bit targets. M3.5f1 adds the cross-core TLB
shootdown rendezvous with per-CPU IPI acknowledgement and a kernel-root
self-test on all four targets. M3.5f2a gives arm32 per-CPU IRQ stacks so
concurrent timer handlers no longer share one global stack. M3.5f2b adds an
arm64 cross-core notification wakeup test (blocked CPU0 user thread woken from
CPU1) and documents the lock inventory in [locking](locking.md). M3.5f2c adds
per-AP x86 TSS/GDT, arm64 AP user vectors, and an all-target user smoke that
runs one user thread on every online CPU. M3.5f2d adds an arm64 initrd stress
that runs two processes per CPU through `exec("child")` and exit. M3.5f2e
enables blocking waits on all four targets and gives arm32 a full SVC trap
frame for cross-core wakeups. M3.5f2f adds a repeated cross-core IRQ/TLB
stress with target AP workers under timer and reschedule-IPI load. **M3.5 was reopened by ADR-0042** to complete the full lock split and
multi-initiator TLB hardening. M3.5h has split the global scheduler lock into
`THREADS` plus per-CPU run queues (ADR-0043); M3.5i has removed the global
`KERNEL` lock and introduced `PROCESSES`, per-process `CAPS`, and `OBJECTS`
locks (ADR-0044). M3.5j fixed the GICv2 IAR source-CPUID handling and added
multi-initiator TLB stress (ADR-0045). ADR-0046 closes the reopened gate GREEN.
M4a is complete and accepted (ADR-0057): M4a.1 retains QEMU's real arm64 DTB and records the 32
virtio-mmio transports in `BootInfo` (ADR-0047); M4a.2 adds endpoint capability
transport (ADR-0048); M4a.3a adds device capabilities and arm64 MMIO mapping
(ADR-0050); M4a.3b1 adds DMA/surface buffers (ADR-0051); M4a.3b2 adds
capability-gated per-device GIC SPI delivery (ADR-0052); M4a.4 adds a user-space
modern virtio-mmio transport and a virtio-gpu 2D display service (ADR-0053);
M4a.5 adds a virtio-input keyboard service with raw event delivery (ADR-0054).
M4a.6 adds a terminal service and visual shell: display shares a surface
capability and a private damage endpoint, terminal owns glyph rendering and
key-to-text mapping, and the shell only receives send-only terminal handles
(ADR-0055). M4a.7 adds the x86_64 user boot path, PCI discovery, a modern
virtio-pci transport and the same visual services on x86_64 (ADR-0056); M4a is
accepted by ADR-0057. Post-acceptance remediation replaces x86_64 polling with
PCI INTx through the legacy PIC (ADR-0058), moves DeviceDirectory/claim
ownership to a separate device-manager service (ADR-0059), adds a terminal
scrollback ring and QMP Shift input (ADR-0060), and ports native exec plus
exec-smoke to x86_64 (ADR-0061). A general MSI/IOAPIC framework, a restartable
manager, mouse/compositor/Unicode, and multiple terminals remain future work.
The current board target is the Orange Pi Zero 3 / Allwinner H618 (arm64,
64-bit), with QEMU arm64 `virt` as the pre-hardware validation path because
QEMU has no H618 model (ADR-0063). The H618 kernel platform now has UART0
16550/GIC-400 constants, PSCI SMC, EL2->EL1 entry handling, DTB fallback and a
raw U-Boot `go` image; the 1/2/4 GiB minimal DTBs and boot script are
build-checked but not physically booted (ADR-0070). Mainline U-Boot 2027.01-rc4,
SPL and ATF v2.16.0 are built by an optional host-clang firmware script into
`out/h618/firmware`; they are not flashed (ADR-0071). A Python-generated
64 MiB SD image places U-Boot at 8 KiB and a FAT16 payload at 1 MiB
(ADR-0072). A serial-initrd variant boots the init-smoke kernel with a 512 KiB
initrd and falls back to the serial console/shell when no GPU/input is present
(ADR-0073). M4b.2 is complete on arm64 virt: init hands
the block Device to a block service, the block service serves sector I/O over
separate request/reply endpoints, and a separate filesystem service mounts a
persistent CAPAXFS v1 format; the graphical terminal shell gets output, input,
fs-request and fs-reply as its four bootstrap capabilities and exposes
`ls`/`cat`/`save`/`rm` (ADR-0064..0066). A separate net service owns virtio-net
and now runs smoltcp DHCP/TCP/UDP over QEMU user-mode networking (ADR-0099); a
separate audio service owns virtio-snd and has verified S16/48 kHz stereo
playback (ADR-0068). The terminal crate has a `desktop` feature that renders a
640x480 desktop with panel, icons, taskbar and a 64x20 terminal window; a
desktop-feature init selects it (ADR-0069). Request/reply channels and the
shared page capability are described in ADR-0065. A handle-based file API, network protocol API, H618
U-Boot/SPL/DTB, H618 audio codec and physical drivers remain. The arm32 H3/Orange Pi
PC QEMU machine remains a completed board-like test (ADR-0062).

### Service capability graph (M4b.2)

```
init
 ├─ device-manager: directory request/reply
 ├─ block:  Device, block-request, block-reply
 ├─ fs:     block-request, block-reply, fs-request, fs-reply
 ├─ display: Device, display-control
 ├─ input:   Device, input-events
 ├─ terminal: input-events, display-control, fs-request, fs-reply
 │              (normal 80x30 or `desktop` 64x20 variant)
 ├─ net:      Device, smoltcp DHCP/TCP/UDP + socket request/reply
 ├─ audio:    Device, control (M4d.1 playback self-test so far)
 └─ shell:  console/terminal output, input, fs-request, fs-reply
```

The filesystem creates one shared page, maps it and sends a duplicate through
the block request endpoint and the fs reply endpoint. The shell maps the same
page to read/write file bytes; the block service copies between the shared page
and its queue DMA page. No kernel syscall knows about file names or CAPAXFS.

## Multicore model

The target families are multicore, so multicore correctness is a design input,
not a late feature. The kernel must define:

- per-CPU state (current thread, scheduler run queue, timer, interrupt state,
  kernel/interrupt stacks, statistics);
- CPU-local addressing (x86 FS/GS/GS-base, ARM per-CPU base register) and CPU ID;
- a spinlock/atomic discipline with documented lock ordering; no spinlock covers
  a blocking operation or IPC; no long-lived global kernel lock;
- an IPI interface for remote reschedule, TLB shootdown, and cross-CPU calls;
- TLB-shootdown completion before a frame is returned to the allocator, and
  explicit synchronization for capability refcounts/revocation across CPUs;
- AP bring-up via PSCI `CPU_ON` (ARM) or INIT/SIPI (x86), with CPU topology from
  FDT `/cpus` or ACPI MADT/MP tables;
- IRQ affinity and per-CPU timers, with DMA coherency made explicit on non-x86
  platforms.

The M3.5 gate verifies these with 2-4 QEMU vCPUs on every target before M4.
QEMU/TCG is used for correctness; scaling numbers must come from hardware or a
verified accelerated environment. Detail is in ADR-0009.

## Faults and restart

A user fault is converted into information delivered to the owning task's
exception endpoint, or to init if there is no exception endpoint. Native tasks
choose their own policy. The POSIX personality translates faults into POSIX
signals when loaded. A faulting task can be torn down and restarted by init
without taking down unrelated tasks. The kernel must survive a user fault and
must not use a kernel panic for it.

## Boot and normalized boot information

Every architecture converts its firmware/bootloader handoff into the same
`BootInfo` structure in `crates/abi`: architecture, boot protocol, physical
memory map, command line, modules/initrd, device tree range, and optional
framebuffer description. Bootloader memory is treated as read-only and only used
during early boot; the boot data is copied or referenced with explicit bounds.

Boot protocols:

- x86_32 and x86_64: Multiboot2 is the primary protocol. Both kernels carry a
  Multiboot2 header and parse Multiboot2 information.
- The local QEMU build does not have a Multiboot2 loader. For QEMU direct boot
  the x86_32 image also carries a Multiboot1 header and the kernel parses the
  Multiboot1 info structure; the x86_64 image carries a PVH ELF note and parses
  Xen HVM start information. QEMU tests therefore exercise those companion
  paths. This is recorded in ADR-0002.
- ARM32 and ARM64: QEMU `virt` direct ELF boot. QEMU's ELF loader does not run
  its Linux boot stub and does not populate r2/x0 with the DTB pointer, so the
  kernel is linked at 0x40200000 and the QEMU-virt platform fallback reads the
  DTB at the 0x40000000 RAM base. Real bootloaders pass the pointer in r2/x0;
  the FDT is parsed into the same `BootInfo`.
- UEFI, U-Boot, and real boards are later work.

The x86_64 image enters long mode in early assembly after setting up identity
page tables sufficient for the early kernel, then switches to the M2.2 W^X
tables. ARM images enter with the MMU off and install their stage-1 mappings
before `boot OK`. All targets reserve a 128 KiB boot stack for BootInfo, lazy
object-state initialization, and boot self-tests; the earlier 32 KiB x86/arm32
stacks overflowed silently once M4a.2 grew the object state (ADR-0049). Kernel
W^X is enforced on all four targets. Feature-gated
M2 tests enter ring 3/EL0/USR with per-process mappings and guard pages on every
target; the scheduler runs those user tasks, but there is no general init,
process/ELF loader, or service model yet. The QEMU
direct-boot paths are test handoffs; Multiboot2 remains the
primary x86 bootloader contract, and no QEMU-only device is part of the kernel
boundary.

## Hardware abstraction and board direction

The architecture is split so that CPU mechanisms and platform/board facts do
not leak into each other. Arch modules own entry/exit, context switching, MMU
primitives, exceptions, timers, and per-CPU state. Platform modules own early
debug UART, interrupt controller, timer, boot handoff, and resource
descriptions. QEMU-virt constants live behind the platform seam; a board port
adds a platform module (and later a driver set) rather than branching the
kernel core on "QEMU".

The planned device model is capability-native, not a Linux clone (ADR-0006):

- hardware is represented as a typed **resource graph** (compatible IDs,
  parent/child and provider links, MMIO windows, IRQ lines, DMA constraints,
  clocks/resets, IOMMU IDs);
- a user-space **device manager** matches drivers and grants each driver a
  **capability bundle** for only its resources;
- drivers are async user-space tasks with probe/start/stop and no in-kernel
  driver core, kobject, sysfs, or ioctl-shaped boundary;
- IRQs are awaitable notifications, bulk data uses shared-memory rings/DMA
  buffers, and driver death allows resource revocation and restart/rebind.

QEMU is the first execution environment. QEMU 9.2.1 already models board-like
`mcimx6ul-evk` (i.MX6UL, Cortex-A7) and `orangepi-pc` (Allwinner H3,
Cortex-A7); those are the first board targets after the base, followed by real
U-Boot/device-tree boards. TV boxes are attractive for SD-card boot but need a
supported SoC boot chain; Android phones/tablets are last because of locked
bootloaders and missing drivers. ARMv6 is a future ISA target beyond the four
required targets; ARMv9 remains covered by the arm64 target with CPU feature
detection. An Apple Silicon Mac is a build/QEMU host, not a bare-metal target;
the M1 cannot be repurposed without the iBoot/Asahi/m1n1 boot chain and
security-policy changes, and capax does not require dual boot.

## Native services and drivers

The intended service set is init, device manager, console, display, input,
terminal, block, filesystem, network, audio (stretch), and the native shell. The
init server reads a static manifest, spawns services, passes capabilities, and
owns restart policy.

The user-space build-out order is ADR-0008. Device-specific code and class
interfaces are separated: `Block`, `Display`, `Input`, `Terminal`, `Net`, `Fs`
and later `Audio` are typed, async, capability-based interfaces; driver code
adapts hardware to them and never leaks virtqueue/MMIO/IRQ details to clients.
A driver and its class service may share a process; the API boundary is
mandatory, an extra IPC hop is not. Only the display service/driver owns the
scanout buffer; only the input service sees raw physical key events. The first
visual target is a full-screen terminal with a native shell, not a compositor
or desktop (ADR-0008). Storage and network follow once the visual stack works.

Drivers are user-space components with an async lifecycle: probe, start, stop.
Resources arrive only as capabilities (MMIO, IRQ, DMA, PCI config, clock/reset).
The driver waits on an IRQ notification, acknowledges its device, and completes
I/O through hardware queues such as virtqueues. Bus enumeration will use PCI on
x86 and a device tree on ARM. The MVP may use a manifest for known QEMU devices,
but the discovery interface must remain a real enumeration interface. The
concrete driver/device-manager shape is the resource-graph/capability-bundle
model described above and in ADR-0006; it will be built with M4, not faked with
kernel-side Linux-style driver objects.

VirtIO transport and VirtIO devices (console, block, net, framebuffer/gpu, and
audio later) are the first driver family because QEMU exposes them on all four
targets. POSIX never receives device privileges and never loads its own drivers.

M4a progress (2026-12-18): M4a.1 keeps the real QEMU arm64 device tree and
records the discovered virtio-mmio transports (MMIO window, GIC INTID) in
`BootInfo`; the initrd is handed off through `/chosen/bootargs` because QEMU's
ELF direct boot does not add it to `/chosen`. M4a.2 adds endpoint capability
transport. M4a.3a adds a DeviceDirectory and Device capability, an arm64
Device-nGnRnE MMIO window, and an init device manager that probes VirtIO GPU
and input. M4a.3b1 adds physically contiguous DMA and surface buffers with
fixed 64-page DMA and 512-page surface windows. M4a.3b2 adds capability-gated
per-device IRQ waits: a claimed Device's `WAIT` right lets a user thread sleep
until its GIC SPI fires; the IRQ handler masks only that SPI and wakes the
thread without taking process/object locks, and the kernel never acknowledges
the device. M4a.4 adds a reusable modern virtio-mmio transport and a separate
display service that owns the GPU Device capability, uploads a 640x480
B8G8R8A8 surface, scans it out, and is verified by QMP screendump. M4a.5 adds
a separate input service that owns the keyboard Device capability, uses a
multi-buffer event queue, and delivers raw key events to an endpoint. The next
step is the terminal/visual shell; no kernel video or keyboard driver is
added.

## Storage, network, and display direction

- Storage: a handle-based native block API, a native filesystem service with
  permissions, links, symlinks, and atomic rename, plus initramfs/ramfs.
- Network: a native async network service over VirtIO-net, with TCP/IP provided
  by smoltcp. POSIX sockets are a front end over this service.
- Display: a native display API over a boot-provided linear framebuffer or a
  user-space display/gpu driver, with software glyph/rectangle blitting. POSIX
  applications use terminal/serial streams, not the display API directly. The
  current QEMU handoffs do not supply a linear framebuffer, so M1 has no
  framebuffer console; the first visual demo is the M4a full-screen terminal via
  `virtio-gpu` 2D, `virtio-input`, and display/input/terminal services.
- Storage and network: block/filesystem and packet/network services are built
  after the M4a visual stack so the first user-visible shell arrives early; they
  still precede POSIX conformance.
- Audio is a user-space service; M4d.1 has a virtio-snd playback self-test.
  Capture, mixer/API and the H618 codec remain later work.

## POSIX compatibility layer

**Device-model clarification (ADR-0075):** the device tree feeds the user-space
device manager; driver handlers are user-space services granted MMIO/IRQ/DMA
capabilities. The kernel has no driver or device-file policy. POSIX `/dev`
nodes, if present, are a VFS front-end over those services; they are optional
and are not the native device API. Kernel modules in the Linux sense are not
part of the design.

POSIX policy belongs to user space. A personality/process server owns POSIX
PIDs, credentials, file descriptor tables, signal dispositions, stdio and the
process hierarchy; kernel native process ids are not POSIX PIDs. The native FS
backend owns the filesystem namespace and data, while the personality owns the
per-process fd/cwd/path view. The process server and VFS front-end may be
co-located as logically separate modules with one owner per table (ADR-0101).
POSIX processes are backed by kernel address spaces and threads. The C library,
headers, compiler wrapper, shell, and utilities are optional components of the
POSIX image.

The kernel mechanism set used for POSIX correctness (address-space clone/CoW,
controlled context delivery/upcall, notifications/timers, shared memory, and
the planned TLS/VM/quota mechanisms) is capability-controlled and carries no
POSIX namespace or signal semantics (ADR-0102). The POSIX profile, conformance matrix, and limitations
will be in `docs/posix-profile.md`; this document does not claim POSIX support
yet.

Reuse is planned at the source level, not via a Linux binary ABI (ADR-0007).
The preferred base is a permissively licensed libc (musl) and LLVM's C/C++
runtime behind the optional POSIX personality, with `capax-cc`/toolchain files,
a dynamic linker after the MVP, and optional source-level Linux-extension shims
(epoll, eventfd, getrandom, ...) mapped onto native notifications/timers/shared
memory. Large open-source C/C++ projects are compiled in that compatibility
layer; kernel, native APIs, native servers, and drivers stay Rust. A modern
browser or GUI stack remains a major port and requires a windowing/display
strategy; it is not part of the MVP claim.

## Build, artifacts, and verification

The repository uses one Cargo workspace and a simple Makefile. Release builds use
LTO, `panic=abort`, stripped output, and no debug info. Kernel and server code is
`no_std`; allocation is restricted to where it is justified and never used in
kernel hot paths.

The current toolchain is Rust 1.80.0 with `rust-src` (ADR-0097) and no prebuilt
bare-metal target runtimes. `tools/build-sysroot.sh` compiles `core`
from the installed `rust-src` (core and alloc) and `compiler_builtins` from the small vendored
crate with the pinned compiler, producing per-target sysroots under `target/`
that are ignored by git. Normal builds invoke Cargo with those sysroots and
injected linker flags; `-Z build-std` is not used at build time and no network
is needed. The target-specific details and the exact unstable features used are
in ADR-0003. `rust-toolchain.toml` selects the pinned 1.80.0 channel and
`tools/check-toolchain.sh` enforces rustc 1.80.0 plus rust-src.

Every milestone must compile and boot all four targets. Headless QEMU smoke
tests assert expected serial output and fail with a non-zero exit on timeout or
missing markers. Metrics and baselines are tracked in `docs/metrics.md`.

## Assumptions and deferred decisions

- QEMU is the first execution environment, but architecture code must not depend
  on QEMU-only devices for the kernel boundary. QEMU-specific boot paths are
  explicitly labelled as test handoffs.
- **M3 preconditions and progress.** ADR-0013 is accepted: thread handles,
  capability slots, object/refcount ownership, and the error taxonomy are
  constrained so no M3 endpoint code exposes the scheduler's internal thread
  id. M3.0 adds the native handle/error/capability-table ABI; M3.1a adds the
  generation-protected global object table. Before M3 service/init/TLS work,
  the kernel virtual layout (low identity vs high half), the KPTI position, and
  MMIO direct-map policy must be decided; M2's identity kernel and x86
  write-back direct map are known limitations, not a final layout. The first M3
  vertical slice and M4a use arm64 QEMU virt as the reference target
  (ADR-0014); x86_64 is second, arm32 third, and x86_32 last. All targets must
  stay bootable; feature skips are explicit.
- The MVP scheduler is UP. Data structures use per-CPU shaped state where it is
  cheap, but no SMP guarantees are claimed.
- The kernel image address and early identity map are architecture-specific
  bootstrap details. M2.2 replaces eager bootstrap mappings with W^X kernel
  tables, and M2.3 introduces the first per-process user roots; the remaining
  targets follow in the same milestone.
- POSIX coverage will be defined by a documented profile and a passing test
  suite. No compatibility claim is made from header presence alone.
- Linux binary compatibility is a non-goal (parked). Source-level reuse of
  open-source C/C++ code through the optional compatibility layer is the
  strategy (ADR-0007). Dynamic linking is planned for that layer, not required
  for the native MVP.
- Board support is added behind the arch/platform seam. Apple Silicon Macs are
  development hosts, not capax hardware targets in this plan.

## Architecture decision records

- ADR-0001: native-first microkernel with optional POSIX personality.
- ADR-0002: x86/ARM boot protocols and QEMU direct-boot companion paths.
- ADR-0003: constrained local Rust toolchain and offline sysroot.
- ADR-0004: normalized BootInfo ABI and architecture boot modules.
- ADR-0005: performance and security as first-class gates.
- ADR-0006: capability-native hardware abstraction and board roadmap.
- ADR-0007: source-compatible porting track for open-source software.
- ADR-0008: user-space module layering and the first visual stack.
- ADR-0009: SMP-ready design and the M3.5 SMP gate.
- ADR-0010: kernel W^X mappings and direct-map policy.
- ADR-0011: user address-space layout, guard pages, and the first syscall ABI.
- ADR-0012: thread objects, priority/round-robin scheduler, timer preemption,
  and IRQ-safe locking.
- ADR-0013 (accepted): scheduler-private thread ids, capability handles with
  generation/rights, object refcounts, and the M3 error/Capability model.
- ADR-0014: arm64 QEMU virt reference target and arm64 → x86_64 → arm32 →
  x86_32 validation order.
- ADR-0015: native 64-byte IPC message, capability-space ownership, endpoint,
  notification, and shared-memory object semantics.
- ADR-0016: native syscall dispatch, kernel process/capability wiring, and the
  31-bit handle layout.
- ADR-0017: user-pointer IPC syscall ABI, message byte encoding, and the
  arm64-first EL0 IPC smoke.
- ADR-0018: static ELF init layout/parser/loader and the arm64 initrd handoff.
- ADR-0019: private user address-space teardown, reaper ordering, and VM
  self-test.
- ADR-0020: initrd archive, process exit state, `Process` capability, and
  spawn/wait.
- ADR-0021: native runtime, user-space console service, bootstrap capability
  transfer, and the serial shell.
- ADR-0022: in-place `exec` preserving process/capability/thread identity.
- ADR-0023: frame-owned SharedMemory objects, fixed mappings, and lifetime.
- ADR-0024: blocking endpoint, notification, and process waits.
- ADR-0025: CPU topology discovery and the QEMU SMP smoke matrix.
- ADR-0026: per-CPU online state and arm64 PSCI AP bring-up.
- ADR-0027: per-CPU AP timer interrupts and the shared GIC/timer path.
- ADR-0028: per-CPU scheduler and current-thread state.
- ADR-0029: reschedule IPI and idle-target wakeup.
- ADR-0030: x86_64 INIT/SIPI AP bring-up.
- ADR-0031: x86_64 LAPIC timer, per-CPU scheduler, and ICR IPIs.
- ADR-0032: arm32 and x86_32 AP bring-up.
- ADR-0033: arm32/x86_32 per-CPU timer, scheduler, and IPI.
- ADR-0034: cross-core TLB shootdown and SMP TLB self-test.
- ADR-0035: arm32 per-CPU IRQ stacks.
- ADR-0036: cross-core notification wakeup and locking inventory.
- ADR-0037: per-AP x86 TSS and cross-CPU user mode.
- ADR-0038: parallel loader/exec/exit stress.
- ADR-0039: cross-target blocking IPC.
- ADR-0040: cross-core IRQ/TLB stress.
- ADR-0041: M3.5 SMP gate review and closure (historical, superseded for gate status by ADR-0042).
- ADR-0042: M3.5 reopened for full lock split and TLB concurrency.
- ADR-0043: scheduler lock split.
- ADR-0044: process/capability/object lock split.
- ADR-0045: GICv2 SGI source-CPUID mask and multi-initiator TLB stress.
- ADR-0046: M3.5 reopened gate review and closure.
- ADR-0047: M4a boot handoff and virtio-mmio discovery.
- ADR-0048: M4a.2 endpoint capability transport.
- ADR-0049: boot stack headroom for M4a object state.
- ADR-0050: M4a.3a device directory, device capabilities and MMIO mapping.
- ADR-0051: M4a.3b1 DMA and surface buffers.
- ADR-0052: M4a.3b2 per-device IRQ delivery and GICv2 SPI routing.
- ADR-0053: M4a.4 modern virtio-mmio transport, virtio-gpu 2D and display service.
- ADR-0054: M4a.5 virtio-input keyboard service and QMP key injection.
- ADR-0055: M4a.6 terminal service, surface/damage handoff and visual shell.
- ADR-0056: M4a.7 x86_64 user boot and virtio-pci visual port.
- ADR-0057: M4a acceptance review (accepted; M4b not started).
- ADR-0058: x86_64 PCI INTx/PIC completion and shared-line device IRQs.
- ADR-0059: separate user-space device-manager service.
- ADR-0060: terminal scrollback and QMP Shift chords.
- ADR-0061: x86_64 native exec and exec-smoke.
- ADR-0062: Allwinner H3 / Orange Pi PC QEMU board target (serial boot; arm32 board-like test).
- ADR-0063: Orange Pi Zero 3 H618 target and QEMU-first validation path.
- ADR-0064: M4b.1 virtio-blk block-service probe.
- ADR-0065: four bootstrap capabilities and unidirectional service channels.
- ADR-0066: M4b.2 CAPAXFS persistent filesystem and graphical shell.
- ADR-0067: M4c.1 virtio-net service with ARP/ICMP.
- ADR-0068: M4d.1 virtio-snd playback.
- ADR-0069: M4e.1 desktop shell on QEMU.
- ADR-0070: H618 early-boot platform, DTB and U-Boot handoff.
- ADR-0071: H618 U-Boot/SPL/ATF firmware build with host clang.
- ADR-0072: H618 SD image and FAT16 layout.
- ADR-0073: H618 serial-initrd boot variant.
- ADR-0074: M4e.2 desktop pointer, clickable launchers and window hide/show.
- ADR-0075: POSIX base architecture, device-model clarification and source-level toolchain plan.
- ADR-0076: CAPAXFS v2 hierarchical filesystem and path shell.
- ADR-0077: POSIX-style file descriptors over CAPAXFS v2.
- ADR-0078: source-level C toolchain (`capax-cc`) and minimal libc.
- ADR-0079: C file I/O over the native FS protocol (bring-up bridge).
- ADR-0080: POSIX personality/VFS service and mediated C file I/O.
- ADR-0081: per-process cwd/chdir and directory operations in the POSIX VFS.
- ADR-0082: minimal C POSIX shell, builtins and directory listing.
- ADR-0083: `spawn_caps`, fifth bootstrap capability and C argv.
- ADR-0084: arm64 fork mechanism and bootstrap-capability inheritance.
- ADR-0085: multicall base utilities and external shell commands.
- ADR-0086: native PIDs, full capability inheritance, POSIX fork/waitpid/getpid.
- ADR-0087: C `execv` with argv over the native exec mechanism.
- ADR-0088: per-PID POSIX client state, lazy parent clone and exit cleanup.
- ADR-0089: per-client POSIX reply endpoints and capability-transfer registration.
- ADR-0090: reduced H618 serial initrd packaging.
- ADR-0091: copy-on-write fork and shared/device/DMA/surface mapping inheritance.
- ADR-0092: graphical POSIX shell access (`posix` command and desktop icon).
- ADR-0093: Capax rename; standard FAT32/ext4 filesystem and POSIX-first UI direction.
- ADR-0094: FAT32 filesystem backend (standard images, fatfs, disk cache, 8-page user stack); ADR-0096 adds LFN/alloc.
- ADR-0095: H618 serial initrd region grows to 512 KiB for the FAT32-sized userland.
- ADR-0096: FAT32 LFN and POSIX paths up to 255 bytes via chunked IPC.
- ADR-0097: Rust 1.80.0 toolchain for the ext4 prerequisite.
- ADR-0098: standard ext4 filesystem backend (ext4_rs, 4 KiB blocks, no journal).
- ADR-0099: smoltcp DHCP/TCP/UDP network stack and POSIX client sockets.
- ADR-0100: kernel sleep-until timer mechanism and POSIX monotonic timers.
- ADR-0101: POSIX ownership, credentials, security and optional native image.
- ADR-0102: generic kernel mechanisms for POSIX-backed userland (design envelope).
- ADR-0103: generic high-resolution counter and performance harness.
- ADR-0104: process-handle delegation and POSIX process server foundation.
- ADR-0105: generic controlled thread upcall (arm64 delivery foundation).
- ADR-0106: self process capability and POSIX signal mapping (arm64 foundation).
- ADR-0107: per-process stdio descriptor mapping and file redirection (stage 1).
- ADR-0108: POSIX pipes and two-stage shell pipelines (user-space).
- ADR-0109: UDP sockets with bind/sendto/recvfrom.
- ADR-0110: user threads and per-thread TLS pointer (arm64 foundation).
- ADR-0111: SIGPIPE generation and exec signal-disposition reset.
- ADR-0112: N-stage shell pipelines, stdin redirection and endpoint capacity.
- ADR-0113: POSIX /dev pseudo-device front-end (/dev/null, /dev/zero).
- ADR-0114: TCP server sockets (bind/listen/accept) over the single-threaded net service.
- ADR-0115: TCP accept peer address and sequential listener replacement test.
- ADR-0116: socket readiness and C poll (sockets only).
- ADR-0117: select over socket poll and getpeername/getsockname.
- ADR-0118: basic pthread mutex and condition variables (user-space spin/backoff).
- ADR-0119: poll/select readiness for pipes, regular files and pseudo devices.
- ADR-0120: generic child-exit process event and asynchronous POSIX SIGCHLD.
- ADR-0121: TCP shutdown and half-close (SHUT_RD/WR/RDWR).
- ADR-0122: stat/lstat/fstat and FS stat-by-fd.
- ADR-0123: general dup/dup2 for application fds (files/pipes/devices).
- ADR-0124: lseek on regular files (32-bit offsets).
- ADR-0125: static 64 KiB heap with malloc/free/calloc/realloc.
- ADR-0126: minimal unbuffered C stdio and printf formatting.
- ADR-0127: per-thread errno stored in the pthread TCB.
- ADR-0128: static `__thread` TLS (AArch64 variant I, 512-byte block).
- ADR-0129: non-blocking sockets via libc fcntl/O_NONBLOCK front-end.
- ADR-0130: socket send EPIPE/SIGPIPE and MSG_NOSIGNAL.
- ADR-0131: base utilities wc/head/grep/touch in multicall u.
- ADR-0132: /dev/console via console capabilities passed at spawn.
- ADR-0133: C image function/data section GC (`--gc-sections`).
- ADR-0134: synthetic /dev directory listing and stat.
- ADR-0135: extended stdio (line/seek/getline/strerror/perror).
- ADR-0136: common string/memory helpers and strdup.
- ADR-0137: anonymous mmap through a kernel page mechanism (arm64).
- ADR-0138: munmap and anonymous bitmap reuse.
- ADR-0139: libc brk/sbrk over a reserved anonymous arena.
- ADR-0140: malloc large-allocation mmap fallback.
- ADR-0141: real read/write mprotect for anonymous pages.
- ADR-0142: POSIX shell as the arm64 terminal default with native fallback.
- ADR-0143: HVF arm64 boot (early identity map, virtual timer, ASIDs) and first performance baseline.
- ADR-0144: stop idle net/console busy-polling; service latency after the poller fix.
- ADR-0145: immediate IRQ-wake rescheduling and event-driven net service.
- ADR-0146: POSIX rename/mv over FAT32 and ext4.
- ADR-0147: environment APIs and startup env propagation.
- ADR-0148: shell `$NAME`/`${NAME}` environment expansion.
- ADR-0149: shell quoting and backslash escaping.
- ADR-0150: shell `$?` and `source` scripts.
- ADR-0151: HVF performance budget gate.
- ADR-0152: non-interactive `sh FILE` / `sh -c` modes.
- ADR-0153: base utilities and shell `#` comments.
- ADR-0154: file replacement in `rename`/`mv`.
- ADR-0155: `O_APPEND`, `O_EXCL` and shell `>>`.
- ADR-0156: `putenv`/`clearenv` and utility option polish.
- ADR-0157: pthread detach, TLS keys and timed wait.
- ADR-0158: read-only `/dev/block0` POSIX device bridge.
- ADR-0159: directory replacement in `rename`/`mv`.
- ADR-0160: shell command lists and `test`/`[`.
- ADR-0161: single-line `if` and `while` control flow.
- ADR-0162: multi-line shell control blocks.
- ADR-0163: nested shell control blocks.
- ADR-0164: per-command shell expansion.
- ADR-0165: shell `for` loops.
- ADR-0166: shell `break`, `continue` and `until`.
- ADR-0167: base utility expansion (`sort`, `wc` flags, `mkdir -p`, `rm -r`, `uname`).
- ADR-0168: shell positional parameters and `shift`.
- ADR-0169: shell functions and `return`.
- ADR-0170: COW-aware syscall writes and fork registration barrier.
- ADR-0171: shell function-call redirection, `eval`, and restorable stdio.
- ADR-0172: shell `elif` branches and control-flow status.
- ADR-0173: `printf`, `set --`, and `$*`/`$@`.
- ADR-0174: shell variable assignments and `read`.
- ADR-0175: heap-backed environment storage with ownership.
- ADR-0176: shell `case` and pattern matching.
- ADR-0177: `tr` base utility.
- ADR-0178: shell command substitution `$(...)`.
- ADR-0179: per-stage pipeline redirections.
- ADR-0180: native terminal local input echo.
- ADR-0181: C portability harness and guide.
- ADR-0182: minimal full userland image and common tools.
- ADR-0183: basic `sed` and remaining core utilities.
- ADR-0184: filesystem ELF execution and `/bin`.
- ADR-0185: Capax Apps bundles and Launchpad.
