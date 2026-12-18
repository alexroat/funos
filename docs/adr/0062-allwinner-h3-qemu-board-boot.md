# ADR-0062: Allwinner H3 / Orange Pi PC QEMU board target (serial boot)

- Status: Accepted milestone (2026-12-18); arm32 board-like test, not the user target
- Date: 2026-12-18
- Scope: first board-like QEMU target, Allwinner H3 / Orange Pi PC
- Related: ADR-0006 (board roadmap), ADR-0014 (reference target),
  ADR-0058 (x86_64 interrupt completion)

## Context

The user selected an Orange Pi PC/One (Allwinner H3, Cortex-A7, arm32) as the
first physical board and requires the board path to work under QEMU first. The
existing arm32 target hardcodes QEMU `virt` (PL011, GIC at 0x0800_0000,
PSCI HVC, QEMU-virt DTB fallback) and has no board-like target. QEMU 9.2.1
models `orangepi-pc`: Cortex-A7, 1 GiB DRAM, H3 UART0, GIC-400, CCU, SD host,
EMAC, USB EHCI, HDMI/LCD display models and an audio model.

## Decision

1. **Board feature.** Add the `board-h3` kernel feature for arm32. The platform
   is selected at compile time per ADR-0006. `platform::allwinner_h3` supplies
   RAM base/size, UART0 (0x01c2_8000), GICD (0x01c8_1000) and GICC
   (0x01c8_2000); `platform::board` aliases the active platform. The qemu_virt
   platform is not compiled when `board-h3` is selected.
2. **BootInfo.** The first milestone uses a synthetic H3 BootInfo: RAM
   0x4000_0000..0x8000_0000, the first 2 MiB reserved as the bootloader/DTB
   area, the remainder usable from 0x4020_0000, CPU0, `cpu_start=unknown` and
   `protocol=unknown`. It does not parse the QEMU H3 DTB yet and does not load
   an initrd. The kernel remains linked at 0x4020_0000.
3. **UART.** Add the Allwinner H3 16550-compatible UART0 polled driver
   (IER/FCR/LCR/LSR/THR/RBR) for early console output. The PL011 driver remains
   for QEMU virt and arm64.
4. **MMU.** Map the H3 peripheral 1 MiB section containing both UART0 and the
   GIC distributor/CPU interface as Device memory. Unlike QEMU virt, UART and
   GIC share a section on H3, so the device-section mapper accepts an already
   mapped device section rather than requiring two distinct sections.
5. **QEMU runner and CI.** Add the `arm32-h3` QEMU target:
   `-M orangepi-pc -cpu cortex-a7 -m 1G`, kernel `out/arm32/funos-kernel-h3`,
   and a `h3-smoke` target. The runner's smoke requirement uses the target's
   `arch=arm32` name independently from the target key. CI includes `h3-smoke`.

## Verification

- `make h3-smoke`: boot markers on QEMU `orangepi-pc`, `funos: boot OK`,
  `funos: mmu=wx`, `funos: cpus=1 start=unknown`, 1 GiB synthetic RAM, serial
  output via H3 UART0.
- Final `make ci`: exit 0 in 169.5 s, 0 warnings, 105 host tests, all four
  baseline kernel builds, 137 `funos-smoke: OK` results including
  `arm32-h3` (around 146 ms in the CI run).
- QEMU H3 device models are visible (UART, GIC, CCU, SD host, EMAC, USB,
  HDMI/LCD, audio), but no H3 driver is started beyond the serial console.

## Limits / next steps

- CPU0 only. H3 SMP/CPUCFG or a PSCI-capable firmware path is not implemented;
  the H3 BootInfo reports one CPU and `start=unknown`.
- No H3 device-tree parsing, initrd, arm32 user-mode init or shell yet. The
  synthetic BootInfo and the 1 GiB assumption are QEMU-first scaffolding.
- No storage/SD, filesystem, display/framebuffer, USB/input, EMAC networking,
  or audio driver. Those are the next board milestones; QEMU H3 models the
  relevant blocks but the drivers and class services do not exist yet.
- No physical Orange Pi PC/One boot yet. The user has the board, SD,
  power supply and UART console; U-Boot/DDR/clock/pinmux and a physical test
  image remain future work. The user required QEMU validation first.
- The qemu_virt arm32/arm64 targets and all earlier CI smokes remain green.

## Target update

ADR-0063 later corrected the user target to Orange Pi Zero 3 / H618 (arm64,
64-bit). This H3/Orange Pi PC QEMU target remains an arm32 board-like test and
is not the current board target. QEMU arm64 virt is the pre-hardware path for
the H618 work because QEMU 9.2.1 has no H618 model.

## Follow-up sequence

1. H3 device-tree/initrd and arm32 user-mode bring-up; SD host + block class.
2. Filesystem/persistence (M4b) and a minimal arm32 init/shell.
3. H3 display/framebuffer + USB/input; wired EMAC network; audio.
4. U-Boot/SPL physical board boot and validation, then the same drivers on the
   physical Orange Pi PC/One.
