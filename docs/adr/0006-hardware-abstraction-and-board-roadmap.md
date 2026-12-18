# ADR-0006: Capability-native hardware abstraction and board roadmap

- Status: Accepted (design direction; implementation begins in M2/M4)
- Date: 2026-12-16
- Scope: Device model, platform abstraction, emulated/real boards

## Context

capax must boot beyond QEMU virt on real boards such as i.MX6, Orange Pi, and
eventually TV-box/Android hardware. The current M1 kernel hardcodes an early
COM1 UART and PL011 address and a QEMU-virt DTB fallback; those are acceptable
early-boot exceptions but must not become the device model. Linux's driver
model (kobjects, sysfs, bus_type/driver inheritance, ioctl-oriented device
nodes, in-kernel probe) is explicitly not the target. The desired model should
be simpler, capability-safe, asynchronous, and native to capax.

## Decision

### Kernel/arch/platform split

- **Arch** owns CPU mechanisms: entry/exit, context switch, MMU primitives,
  exception/fault delivery, per-CPU state, IPIs, timer counter.
- **Platform** owns board/SoC constants and early devices: debug UART, interrupt
  controller, timer, boot handoff, and MMIO/IRQ resource descriptions.
- The platform is selected at compile time per board target and described by
  data (device tree, later ACPI). Kernel core and services do not branch on
  QEMU. M1's only platform is `qemu_virt` for ARM and the early COM1 path for
  x86; later board ports add platform modules rather than modifying drivers.

### Device model (user space)

- Devices are described as a **resource graph**, not kernel C structs. Nodes
  carry stable names/IDs, compatible strings, parent/child and provider links
  (bus, clocks, resets, power domains, PHYs), MMIO regions, interrupt lines,
  DMA constraints, and IOMMU IDs.
- The **device manager** is a user-space broker. It matches drivers to device
  nodes and grants each driver a **capability bundle** containing only its
  resources: MMIO window, IRQ notification capability, DMA memory or DMA-domain
  capability, PCI config window, clock/reset controls, and IOMMU attachment.
- A driver is an ordinary isolated task with an async lifecycle
  (`probe` -> `start` -> serve -> `stop`). There is no in-kernel driver core,
  no `kobject`/`sysfs`, no `struct device` inheritance, and no ioctl-shaped
  driver boundary. Drivers expose typed capax APIs; clients talk to them via
  endpoints and shared memory.
- IRQs are awaited notifications; the driver acknowledges and rearms the device.
  Bulk data uses shared-memory rings or DMA buffers with explicit ownership.
  Driver death lets the device manager revoke grants, reclaim resources, and
  restart or reassign the device when safe.
- Drivers are matched by declared compatibility, not probe order. The model is
  deliberately smaller than Linux's: resources are capabilities, relationships
  are data, and discovery/probing are user-space policy.
- Bus support is layered: device-tree and PCI configuration are discovery
  inputs; VirtIO transport is one reusable driver/transport layer. Storage,
  network, display, and audio classes are orthogonal to the bus that carries
  them.

### Board roadmap

1. **Now:** QEMU virt via QEMU's `-kernel` handoffs, all four ISA targets in CI.
2. **Next emulated boards (post-M1):** QEMU 9.2.1 already models
   `mcimx6ul-evk` (i.MX6UL, Cortex-A7, ARMv7 32-bit) and `orangepi-pc`
   (Allwinner H3, Cortex-A7, ARMv7 32-bit). These are the first board-like
   QEMU targets after boot-info work; ARM64 board emulation can use Raspberry
   Pi or SBSA machines. Follow-up: ADR-0062 boots the H3/Orange Pi PC QEMU
   machine with serial/W^X/CPU0; H3 is now an arm32 board-like test. ADR-0063
   sets the current target to Orange Pi Zero 3 / H618 (arm64, 64-bit, no QEMU
   model); QEMU arm64 virt is the pre-hardware path and M4b block work has
   started there (ADR-0064). H618 U-Boot/SPL/DTB and physical drivers remain.
3. **Real boards:** U-Boot/DT-based boot for i.MX6 and supported Orange Pi
   boards; UART/timer/GIC/storage/network drivers are added as user-space
   components.
4. **TV boxes:** attractive because many allow SD-card boot, but the boot chain
   (SoC ROM -> SPL -> U-Boot/firmware) and DDR/PMIC/clock setup are
   board-specific and often undocumented. They are supported only after the
   relevant SoC and boot flow are brought up; "copy the image to SD" is not
   sufficient by itself.
5. **Android phones/tablets:** lowest priority. They generally require
   bootloader unlock (often unavailable), custom boot images, SoC/board ports,
   and proprietary firmware for display, storage, modem, Wi-Fi, and GPU.
   capax will not run Android apps; repurposing such hardware means replacing
   its OS. This remains an exploratory port-class target, not an MVP promise.
6. **ISA profile notes:** ARMv6 (e.g. ARM1176) is a new architecture target
   beyond the required four (no LPAE, different MMU/interrupt/timer options).
   ARMv9 implementations remain runnable by the arm64 target when the used
   EL1 feature set is compatible; CPU feature detection decides optional
   hardening such as pointer authentication or MTE. Neither changes the native
   ABI now.
7. **Apple Silicon host:** the M1 Mac is a build and QEMU host only. capax is
   not installed bare-metal on it. Apple Silicon boot requires the
   iBoot/Asahi/m1n1 boot chain and changes to boot security; that is outside
   the no-dual-boot constraint and is not a target. ARM64 tests run under
   QEMU/TCG (HVF is an optional local acceleration, not a CI dependency).

## Consequences

- Board support becomes a platform-driver effort in user space, and a single
  driver/class implementation can serve QEMU and real hardware.
- New kernel mechanisms may be needed to create and revoke device resource
  capabilities safely; they are mechanisms only, with policy in the device
  manager.
- Resource-graph creation from DT/ACPI/PCI and the device-manager ABI are
  scheduled with M4; no fake abstraction is added in M1.
- The no-Linux-clone rule applies to the model as well as the code: typed
  resources and capabilities instead of kernel device objects and sysfs.
