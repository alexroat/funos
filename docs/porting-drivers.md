# Porting drivers to funos

**Status: design skeleton for M4. No driver API or driver exists yet.** The
target model is ADR-0006. The APIs named below are planned interfaces, not
current crate exports. Nothing here is copied from Linux; this is a mapping
guide for clean-room ports from public specifications, permissively licensed
sources, or hardware datasheets.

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
- Drivers expose typed funos APIs to clients. They do not expose ioctl-shaped
  interfaces, and there is no sysfs or device-node boundary.

Keep one event loop per driver unless measurements justify otherwise. Do not
busy-poll; await IRQ notifications and completions, with timeouts where needed.
Control messages are small; bulk data travels through shared-memory rings/DMA
buffers with explicit ownership.

## Linux/C concept mapping

| Linux / C driver concept | funos model |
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
