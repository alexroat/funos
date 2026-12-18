# ADR-0070: H618 early-boot platform, DTB and U-Boot handoff

- Status: Accepted scaffold (2026-12-18); physical validation pending
- Date: 2026-12-18
- Scope: Orange Pi Zero 3 / Allwinner H618 arm64 kernel platform entry
- Related: ADR-0063, ADR-0069

## Context

The user's actual board is an Orange Pi Zero 3 with Allwinner H618 (arm64,
64-bit, 1/2/4 GiB RAM, 16 MiB SPI flash). QEMU 9.2.1 has no H618 model, so the
QEMU arm64 common stack was validated first. The user then paused H618 work to
see the QEMU desktop; after that the platform work resumed.

The first H618 slice cannot claim a physical boot: it must still be built and
tested on the board. It does, however, establish the kernel platform constants,
early console, interrupt controller, PSCI conduit, boot-entry behavior, DTB
interface, boot script and host-side artifact checks.

## Decision

1. Add the `board-h618` kernel feature and `platform::allwinner_h618`:
   - UART0 `0x0500_0000` (Synopsys 16550-compatible);
   - GIC-400 distributor `0x0302_1000`, CPU interface `0x0302_2000`;
   - RAM base `0x4000_0000`; first 2 MiB reserved for TF-A/U-Boot/boot data;
   - DTB fallback `0x4e00_0000`;
   - PSCI via SMC (ATF at EL3).
2. The arm64 platform selection now uses `platform::board` for UART/GIC/timer
   constants. The early serial driver supports the Allwinner 16550 UART for
   both H3 (arm32) and H618 (arm64).
3. The arm64 entry drops from EL2 to EL1h when U-Boot enters at EL2, sets
   `HCR_EL2.RW`, `CNTHCTL_EL2` and `CNTVOFF_EL2`, and preserves x0. PSCI CPU_ON
   uses HVC on QEMU and SMC on H618. The SMC instruction is emitted as its
   encoding because the generic arm64 target does not enable the optional EL3
   assembler feature.
4. `funos_boot` accepts x0 only when it is a bounded RAM pointer with an FDT
   magic; otherwise it uses the board DTB fallback. This handles U-Boot `go`/
   `bootelf` register behavior without dereferencing a small integer.
5. H618 artifacts:
   - kernel ELF linked at `0x40200000`;
   - flattened raw image for U-Boot `go`;
   - minimal DTB variants for 1/2/4 GiB RAM;
   - `boot.cmd` that loads `funos.bin` at `0x40200000`, loads the DTB at
     `0x4e000000` (preferring U-Boot's `$fdtfile`), and runs `go`.
6. `make h618-check` builds the H618 kernel and verifies the ELF entry, raw
   image, DTB memory maps, four CPUs, SMC PSCI and boot script. It is part of
   the local CI. No H618 boot is claimed by the check.

## Evidence

- `make h618-check` passes: ELF entry `0x40200000`, 40,960-byte raw image,
  1g/2g/4g DTBs (four CPUs, `method = "smc"`, correct memory ranges), boot
  script load addresses.
- The shared arm64 QEMU kernel still boots (`make init-smoke` and the full
  baseline matrix) after the platform/PSCI/EL2/DTB changes.
- `make ci` (final run recorded in docs/status.md) includes `h618-check` and
  all QEMU/other-target gates.

## Limits and next

- **No physical H618 boot yet.** The kernel/DTB/boot script are build-verified
  only. The board's U-Boot/SPL/ATF chain is used; mainline SPL/U-Boot/ATF build
  and flashing are still a separate firmware task. Building U-Boot/ATF needs an
  aarch64 cross toolchain and the board flashing path; the board must be
  validated by the user.
- The H618 kernel currently proves early platform code only. No H618 SD/SPI
  storage, HDMI display, USB input, EMAC/Ethernet, audio codec/I2S or power/
  clock drivers exist. No framebuffer or userland on H618 yet.
- `MAX_PHYS_BYTES` is 4 GiB, so a 4 GiB H618 board can use only the 3 GiB below
  that limit until the allocator/direct-map range is raised.
- The minimal DTBs are a fallback; U-Boot's `$fdtfile` should be used for the
  actual board RAM and peripheral description.
- The U-Boot boot script uses `go` and does not require `bootelf`; the board
  must have a U-Boot console capable of `fatload`, `if` and `go`.
