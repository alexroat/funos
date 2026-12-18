# ADR-0050: M4a.3a device directory, device capabilities and MMIO mapping

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: user-space device discovery and MMIO access on arm64 QEMU virt
- Related: ADR-0006 (resource graph), ADR-0008 (user-space drivers), ADR-0047
  (boot device discovery), ADR-0048 (capability transport), ADR-0049 (boot
  stack headroom)

## Context

M4a.1 put the 32 discovered `virtio,mmio` transports into `BootInfo`; M4a.2
made capability handoff possible. M4a still needed a capability-native way for
a user-space device manager to enumerate devices, claim one exclusively, and map
only that device's MMIO window without putting a driver in the kernel.

## Decision

1. `process::init(&BootInfo)` copies the bounded boot device table into
   `ObjectState`. The table stays under the existing `OBJECTS` lock; no new
   global lock or lock-order edge is introduced.
2. Add `ObjectKind::DeviceDirectory` and `ObjectKind::Device`.
   - The arm64 init process receives a DeviceDirectory capability in
     `BOOTSTRAP_CAP0` (slot 1 generation 1) before its first user instruction.
     The kernel checks that the allocated handle is exactly that bootstrap
     handle.
   - The directory capability carries `READ|MANAGE|DUPLICATE|TRANSFER`.
     A device capability carries
     `MAP|READ|WRITE|WAIT|DUPLICATE|TRANSFER|MANAGE`; `WAIT` is reserved for
     the IRQ delivery increment.
   - Both object kinds are transferable. A Device object's final reference
     clears its exclusive claim bit, so the device can be claimed again.
3. Three syscalls expose the directory and device:
   - `SYSCALL_DEVICE_COUNT` (`0x1d`) returns the number of discovered devices.
   - `SYSCALL_DEVICE_CLAIM` (`0x1e`) claims a device index exclusively and
     returns a Device capability; a duplicate claim returns `AlreadyExists`.
   - `SYSCALL_DEVICE_MAP` (`0x1f`) maps the device's MMIO page into the calling
     process and returns the device-base virtual address.
4. The arm64 user layout gains a fixed device window:
   - `USER_DEVICE_OFFSET = 3 << 28` (768 MiB), 32 pages, one page per device
     index. The mapping is per-process and first-map-only; there is no unmap
     syscall yet. Device mappings are released with the process address space.
   - The mapped page uses Device-nGnRnE attributes, user RW or RO according to
     the Device capability's `WRITE` right, PXN and UXN. It is never mapped as
     normal cacheable memory.
   - Normal user mappings reject the device window. `user_page_present`
     additionally requires normal memory attributes, so syscall copy paths
     reject device memory as user buffers. Address-space teardown skips the
     device window instead of freeing MMIO as RAM.
   - The user init probe confirms this by passing a mapped device address to
     `endpoint_send` and requiring `InvalidAddress`.
   - Non-arm64 targets return `NotSupported` for `SYS_DEVICE_MAP`; the
     DeviceDirectory and Device object model is shared.
5. The first device-manager stage is the init service:
   - It enumerates all transports, claims and maps each one, reads the
     VirtIO `DeviceID` register at MMIO offset `0x008` per the VirtIO MMIO
     specification, identifies GPU (16) and input (18), revokes unneeded Device
     handles, and keeps the GPU/input capabilities for the later driver split.
   - `tools/qemu.py --visual` attaches `virtio-gpu-device` and
     `virtio-keyboard-device` for the arm64 M4a probe. A new
     `make m4a-probe-smoke` requires `gpu device found`, `input device found`,
     and `device probe done`. Normal init/shell/exec/AP-init runs without
     device attachments still require the no-device probe-done marker.

## Verification

- Host tests: 104 total (25 ABI + 79 kernel-core), including the device-window
  ABI layout, object-kind transfer whitelist, and capability reference tests.
- Kernel self-test on all four targets: DeviceDirectory create/count, exclusive
  claim/reclaim, and claim cleanup (`funos: device self-test ok`).
- User init self-test: 32 transports claimed/mapped, GPU and input found with
  `--visual`, MMIO rejected as a syscall buffer, and no-device path passes.
- `make ci`: exit 0 in 149 s, 0 warnings, 104 host tests, all four kernel
  builds, the full smoke/SMP matrix, `init-smoke`, `shell-smoke`, `exec-smoke`,
  `ap-init-smoke`, and `m4a-probe-smoke`.

## Limits

- MMIO mapping is implemented on arm64 only; x86_64 PCI/virtio-pci and the
  32-bit mapping paths are later work.
- QEMU virt places multiple virtio-mmio transports in one 4 KiB page. The
  grant is page-granular, so first-party display/input drivers may share a
  page; the shell never receives a device capability.
- There is no IRQ delivery/notification, no DMA or surface mapping, no unmap,
  and no hotplug/PCI/IOMMU work in this increment.
- The DeviceDirectory and Device capability rights are expressed in the
  existing generic rights bits; dedicated driver/class APIs arrive with the
  display and input services.
- The device manager is still the init service. Splitting it into a separate
  restartable device-manager service belongs with the driver/service work.
  Follow-up: ADR-0059 split DeviceDirectory/claim ownership into a separate
  one-shot `device-manager` service; a restartable manager remains future work.
