# ADR-0063: Target correction — Orange Pi Zero 3 (H618) and QEMU arm64 first

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: final target selection and pre-hardware validation path
- Related: ADR-0006, ADR-0062

## Context

The first Orange Pi selection was an Orange Pi PC/One (Allwinner H3, Cortex-A7,
32-bit). The user then clarified that the physical board is an Orange Pi Zero 3
with Allwinner H618 (64-bit, 1/2/4 GiB RAM, 16 MiB SPI flash) and that 64-bit is
required. QEMU 9.2.1 has no H618 machine: its only Orange Pi machine is the
32-bit H3 `orangepi-pc`. The H3 QEMU target from ADR-0062 therefore cannot be
the validation target for the user's board.

## Decision

1. The target is **Orange Pi Zero 3, Allwinner H618, arm64**. H3/Orange Pi PC is
   retained only as an arm32 board-like QEMU test; it is not the user target.
2. Because there is no QEMU H618 model, the common OS stack is validated first on
   **QEMU arm64 `virt`** (the existing reference target): kernel/init/shell,
   display/input/terminal, then storage/filesystem, network and audio.
3. H618-specific work (U-Boot/SPL, DTB, SPI/SD, HDMI display, USB, Ethernet,
   audio) is validated on the physical Zero 3 after the QEMU-virt software
   milestones. No claim is made that QEMU emulates the H618 board.
4. M4b starts on arm64 QEMU virt with virtio-blk; M4c/network and audio follow
   the same QEMU-first path before the H618 port.

## Consequences

- The H3 QEMU target remains in CI as an arm32 board-like test, but docs and
  decisions use H618 as the board target.
- QEMU arm64 virt is the pre-hardware gate; H618 board drivers cannot be
  validated in QEMU 9.2.1.
- Physical Zero 3 bring-up is still a large BSP milestone and is not complete.
