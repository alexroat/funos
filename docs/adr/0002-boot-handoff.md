# ADR-0002: Boot handoff and QEMU companion paths

- Status: Accepted
- Date: 2026-12-16
- Scope: M1 boot on x86_32, x86_64, arm32, arm64

## Context

Multiboot2 is the required primary protocol for both x86 targets. The available
QEMU is 9.2.1. It direct-loads Multiboot1 ELF32 images on x86, supports PVH ELF
x86_64 images, but has no Multiboot2 direct loader (`-kernel` rejects an image
without a PVH note). There is no GRUB/xorriso installed, and toolchain
installation is intentionally out of scope.

QEMU's ARM ELF direct boot does not execute its Linux boot stub and does not
pass the DTB pointer in r2/x0. QEMU places an automatically loaded DTB at the
RAM base when the ELF image is linked above it; real ARM bootloaders pass the
pointer explicitly.

## Decision

- **x86_32:** the kernel image carries a Multiboot2 header and a Multiboot1
  header. Multiboot2 is the primary bootloader contract. QEMU direct boot uses
  the Multiboot1 companion path to exercise the same 32-bit kernel.
- **x86_64:** the image carries a Multiboot2 header and a PVH ELF note. QEMU
  direct boot uses PVH; a Multiboot2 loader is the non-QEMU primary path.
  Entry is 32-bit; early assembly builds an identity map for the first 4 GiB
  with 2 MiB pages, enables PAE/long mode, and calls Rust.
- **arm32/arm64:** QEMU ELF direct boot. The kernel is linked at 0x40200000 so
  the generated DTB can live at the 0x40000000 RAM base. Real bootloaders pass
  the DTB in r2/x0; if the register is zero, the QEMU-virt platform fallback
  uses 0x40000000. This fallback is platform-specific and lives behind the
  platform seam.
- Each parser converts its protocol into the arch-independent `BootInfo`
  (ADR-0004). Invalid or oversized boot data never causes an unbounded read.

## Consequences

- All four targets boot in CI with the existing QEMU and no downloaded boot
  loader, and normalized boot information is exercised through real QEMU
  handoffs.
- The local CI evidence is Multiboot1 (x86_32), PVH (x86_64), and QEMU-virt DTB
  on ARM. The Multiboot2 parser and headers exist but are not booted by the
  current QEMU harness. A checked-in Multiboot2 loader test is a follow-up.
- Multiboot2 remains the primary protocol for GRUB/UEFI-era boot; QEMU paths
  are explicitly labelled companion test handoffs and do not shape the kernel
  interface beyond the boot modules.
- The ARM fallback must be replaced by explicit DTB passing when board ports
  use U-Boot/UEFI; it must not become a general assumption in the kernel.
