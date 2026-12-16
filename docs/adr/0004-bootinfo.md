# ADR-0004: Normalized BootInfo ABI

- Status: Accepted
- Date: 2026-12-16
- Scope: Boot-to-kernel handoff

## Context

The four architectures and their QEMU companion paths provide different boot
data: Multiboot2 tags, Multiboot1 fields, PVH/Xen HVM start_info, and a
flattened device tree. Consuming those formats directly across kernel and
services would spread architecture/bootloader policy and make later board ports
duplicate parsers.

## Decision

- `crates/abi` defines `BootInfo`: architecture, boot protocol, bounded memory
  map, bounded modules, DTB extent, optional framebuffer, and bounded command
  line. Physical addresses are `u64`; array lengths are `usize`. BootInfo is a
  copyable `no_std` value with no allocation.
- Each arch boot module owns one parser per supported protocol and fills the
  same structure. Protocol-specific raw pointers are confined to those modules,
  where each unsafe read has a `SAFETY` justification and a bootloader contract.
- All parser inputs are treated as untrusted-shaped data: tag sizes, offsets,
  string table offsets, entry sizes, and counts are validated against the
  available bounds. Overflow is checked or saturated before slicing. Boot data
  is bootloader-owned and only read during early boot.
- M1 prints the normalized summary. Later milestones pass BootInfo/resources to
  the device manager and init; parsers remain in the boot path.

## Consequences

- Kernel core and user-space servers are independent of Multiboot/PVH/FDT
  formats.
- BootInfo is intentionally fixed-capacity. Exceeding a capacity sets the
  corresponding truncation flag; the boot path aborts with a marker rather
  than silently dropping a memory region or module. The parser sets the flag
  when it deliberately caps an over-capacity bootloader count. Current QEMU
  maps fit comfortably.
- A framebuffer description exists in BootInfo but is not provided by the M1
  QEMU direct handoffs. The framebuffer service will use a real driver (e.g.
  virtio-gpu) or a boot protocol that supplies a linear framebuffer.
