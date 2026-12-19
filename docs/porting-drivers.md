# Porting drivers to capax

**Status: design skeleton for M4. No driver API or driver exists yet; M4a.1
adds kernel boot discovery of virtio-mmio resources, M4a.2 adds endpoint
capability transport, and M4a.3a adds DeviceDirectory/Device capabilities and
arm64 MMIO mapping in the init device-manager stage, and M4a.3b1 adds
physically contiguous DMA/surface buffers, M4a.3b2 adds per-device GIC SPI
wait/ack for claimed Device capabilities (arm64), M4a.4 adds a user-space
modern virtio-mmio transport and a virtio-gpu 2D display service, M4a.5
adds a virtio-input keyboard service, M4a.6 adds a terminal service with a
visual shell, and M4a.7 adds the x86_64 user boot path and virtio-pci visual
port. M4a is accepted (ADR-0057). Post-acceptance remediation moves x86_64 PCI
completion to legacy PIC INTx (ADR-0058), splits the DeviceDirectory/claim
manager into a separate service (ADR-0059), adds terminal scrollback/QMP Shift
(ADR-0060), and adds x86_64 exec-smoke (ADR-0061). A general PCI/MSI/IOAPIC
framework, a restartable device manager, and the broader driver/service work
remain future milestones. The current target is Orange Pi Zero 3 / H618 64-bit (ADR-0063); QEMU arm64
virt is the pre-hardware path. M4b.2 provides a virtio-blk block service, a
persistent CAPAXFS filesystem service and a graphical terminal shell with file
commands on arm64 QEMU virt (ADR-0064..0066); M4c.1 adds a virtio-net service
with smoltcp DHCP/TCP/UDP over QEMU user-mode networking and POSIX client sockets (ADR-0099; earlier ARP/ICMP path ADR-0067); M4d.1 adds virtio-snd
playback (ADR-0068) and M4e.1 adds a keyboard-only desktop shell with a terminal
window (ADR-0069). The network server API/DNS/HTTP, pointer/window
management, H618 audio codec and physical drivers are not implemented yet. The
H618 early-boot kernel/DTB/U-Boot-script scaffold is build-checked (ADR-0070)
and mainline U-Boot/SPL/ATF are built (ADR-0071), a 64 MiB SD image is
mount-checked (ADR-0072), and a serial-initrd variant is build-checked
(ADR-0073); nothing has been flashed or booted on the board. The arm32 H3/Orange Pi PC QEMU machine remains
a completed board-like test (ADR-0062).** The
target model is ADR-0006. The APIs named below are planned interfaces, not
current crate exports. Nothing here is copied from Linux; this is a mapping
guide for clean-room ports from public specifications, permissively licensed
sources, or hardware datasheets.

## Using Linux as a reference without copying it

Linux is the most mature open driver collection and is an important reference
for **what a driver must handle**, not for how capax should structure its
driver model. Use it primarily for:

- feature negotiation and queue/ring edge cases (VirtIO, MSI-X, multi-queue,
  interrupt moderation, checksum/segmentation offload, queue recovery);
- reset, error-recovery, link-state and removal ordering;
- silicon quirks, timing requirements, FIFO sizing, cache/DMA coherency and
  barrier rules;
- power-management/clock/reset dependencies and runtime resume behavior;
- device-tree bindings and hardware description requirements;
- a checklist of test cases and real-hardware regressions.

Primary sources are the normative specifications and vendor documentation:
for the first driver family, the OASIS VirtIO specification and PCI-SIG
material; for boards, the SoC TRM/reference manual and upstream device-tree
sources. Use the specification to implement the protocol. QEMU is the reference
*test environment*; its device models are GPLv2 implementations and must not be
copied into capax.

Clean-room and licensing rules:

1. Linux kernel code, comments, macros, data structures, register-helper
   layouts, and direct translations are GPLv2 and must not enter the capax
   kernel, native services, native APIs, or drivers.
2. Reading Linux to understand behavior is allowed, but the driver must be
   written from specifications/notes and must not be a line-by-line port. Keep
   a short reference note per driver in `docs/provenance.md`: sources
   consulted, license, what (if anything) was reused, and hardware/QEMU tests.
3. Do not copy Linux internal APIs, `struct device`, `kobject`/sysfs patterns,
   `file_operations`, or ioctl/UAPI headers. The capax resource graph,
   capability bundle and typed service API are the driver boundary.
4. Adapting a permissively licensed (BSD/MIT/Apache) driver is allowed with
   attribution, license notices, a provenance entry, and an ADR when it is a
   substantial import. Preserve copyright notices and record local changes.
5. If a strict clean-room process is required for a particular driver, separate
   the behavior/specification note from the implementation work and do not
   copy code or identifiers. A driver's tests, datasheet page references and
   known-erratum list are part of its acceptance evidence.

Linux's in-kernel driver model is monolithic by design: direct calls, shared
address space, kernel-managed resources, and a large device/driver core. capax
replaces that with capability-granted resources, explicit IRQ/DMA ownership,
typed class interfaces and restartable user-space tasks. The driver's
*responsibilities* stay similar; the *mechanism* and the code must not be a
Linux port.

## Model in one minute

- A device is a node in a **resource graph** built by the device manager from
  the device tree, PCI configuration, or a static manifest.
- The device manager grants a driver a **capability bundle**: MMIO window,
  IRQ notification, DMA buffer/domain, PCI config window, clocks/resets, and
  IOMMU attachment. A driver cannot create these for itself and gets no
  arbitrary physical memory.
- A driver is an ordinary isolated user-space task with an async lifecycle:
  probe/bind, start, serve, stop. It may be restarted; the device manager
  revokes its grants and rebinds when safe.
- The kernel contains no driver core, no kobject/sysfs, and no driver logic.
  The interrupt controller/IRQ delivery mechanism is a kernel arch essential;
  the device ack/rearm is in the driver.
- Drivers expose typed capax APIs to clients. They do not expose ioctl-shaped
  interfaces, and there is no sysfs or device-node boundary.

Keep one event loop per driver unless measurements justify otherwise. Do not
busy-poll; await IRQ notifications and completions, with timeouts where needed.
Control messages are small; bulk data travels through shared-memory rings/DMA
buffers with explicit ownership.

## Linux/C concept mapping

| Linux / C driver concept | capax model |
| --- | --- |
| `platform_device` / `device_driver` / bus matching | Resource-graph node with compatible IDs; device manager matches/binds a user-space driver. No in-kernel `struct device` inheritance. |
| `probe` / `remove` | Async driver lifecycle messages to the driver task; bind/start and stop/unbind. Failure/timeout returns resources to the device manager. |
| `module_init` / `module_exit`, loadable modules | Driver process start/stop, not kernel modules. Updating a driver means restarting a user-space task under device-manager policy. |
| `request_irq` / threaded IRQ | IRQ capability + awaitable notification. The kernel delivers an IRQ event, the driver acknowledges/rearms the device and runs its work asynchronously. There is no kernel top half containing driver logic. |
| `ioremap` / `readl` / `writel` | MMIO-region capability mapped read-only or read-write as granted; typed register layout and volatile access in the driver. No ambient `ioremap` of arbitrary physical memory. |
| DMA API (`dma_alloc_coherent`, `dma_map_*`) | DMA buffer/region capabilities and explicit ownership; map only the driver's buffers through its DMA/IOMMU domain when available. Without an IOMMU, bus-master drivers are explicitly trusted and recorded as such. |
| Workqueues, tasklets, softirqs | Driver event-loop tasks and bounded in-driver queues; no kernel workqueue. |
| Completion / waitqueue | Notification wait or future with timeout; shared-memory ring completion for bulk transfers. |
| Device tree / ACPI / PCI enumeration | Inputs to the device manager's resource graph; drivers consume the graph, not the raw firmware formats. |
| sysfs, `/dev` nodes, ioctl | Typed capability-based service API. Operations are messages/requests with explicit errors; no ioctl multiplexing or sysfs policy. |
| `devres` / managed resources | Capability bundle lifetime owned by the device manager; revoked on driver death. |
| `copy_from_user` / `copy_to_user` | The kernel has no driver copies; control messages are validated, bulk data is shared memory with explicit ownership and bounds. |

## Driver skeleton (target shape)

```text
Driver task
  |-- awaits device-manager bind(device, resources...)
  |-- probe: validates device, gets capability bundle, maps MMIO, allocates DMA
  |-- start: initializes device, registers typed service endpoint
  |-- event loop:
  |     select/await { service requests, irq notifications, timer timeouts }
  |     handle request -> submit hardware work -> await completion -> reply
  |-- stop: quiesces device, returns resources, exits
```

The concrete Rust trait/API names and a compile-checked example are M4
deliverables. The driver template must use `async`, static dispatch on hot
paths, bounded queues, and no `std`/allocator in the kernel. Drivers are Rust
components in `crates/drivers/*`; they may talk to a shared transport crate
(VirtIO) but never link POSIX policy.

## Porting workflow

1. Read the public specification/datasheet and write down register blocks,
   reset/clock dependencies, IRQ semantics, DMA expectations, and queue
   formats.
2. Identify the resources the device needs and add its compatible ID/resource
   node to the platform description (device tree or manifest for QEMU).
3. Write a minimal probe that validates IDs and maps MMIO, then a start path
   that initializes the device with no I/O.
4. Add an IRQ notification loop and one request path. Use completion timeouts
   from the beginning.
5. Add DMA/shared-memory rings for bulk data; check ownership/coherency rules
   and record whether an IOMMU is required.
6. Add typed client API, tests, and a restart test. Record provenance
   (specification, upstream source/license, local patches) in
   `docs/provenance.md`.
7. Measure context switches/copies per operation and whether the driver/device
   split or co-location is justified.

## Worked examples and priorities

The first family is VirtIO (MMIO and PCI transport): console, block, net,
framebuffer/gpu 2D, then audio (stretch). A worked clean-room example and
compile-checked template will be added with M4, with provenance notes. Real
hardware drivers (e.g. e1000, NVMe, AHCI, SDHCI) follow the same model.

Rules: no Linux kernel code, no C in drivers, no device access in the kernel
except the arch/platform essentials, no polling by default, and no special
POSIX privilege path. The POSIX layer never loads or controls drivers.
