# Orange Pi Zero 3 / Allwinner H618 bring-up

This directory holds the first H618 kernel/U-Boot integration artifacts. QEMU
9.2.1 has no H618 machine, so these artifacts are **build-verified only** until
they are tested on the physical board.

## Artifacts

- `out/h618/funos-kernel.elf` - kernel ELF linked at `0x40200000` with
  `--features board-h618`.
- `out/h618/funos.bin` - flattened raw image of the loadable segments for
  U-Boot `go`.
- `out/h618/funos-h618-1g.dtb`, `-2g.dtb`, `-4g.dtb` - minimal funos DTBs
  (CPUs, PSCI SMC, GIC, UART0, 1/2/4 GiB memory). The real U-Boot `$fdtfile` is
  preferred because it describes the board's actual RAM and peripherals.
- `tools/h618/boot.cmd` - U-Boot script. It loads the kernel at `0x40200000`,
  the DTB at `0x4e000000`, and jumps with `go`.

## U-Boot boot flow

The Orange Pi Zero 3's boot ROM loads SPL from SPI/SD; SPL loads ATF/U-Boot. The
kernel `board-h618` target expects an existing H618 U-Boot/ATF chain that:

1. leaves the kernel DTB available (or the board script loads one at
   `0x4e000000`);
2. provides a U-Boot console with `fatload`, `if`, and `go`;
3. uses the SMC PSCI conduit (ATF at EL3).

The boot script does not require `bootelf` and does not rely on U-Boot passing
the DTB in x0: `funos` validates x0 and otherwise uses the fallback DTB address
`0x4e000000`. The U-Boot `$fdtfile` can be used for the real 1/2/4 GiB RAM map;
the minimal 1 GiB fallback is safe on any variant but leaves extra RAM unused.

Building mainline SPL/U-Boot/ATF is a separate board-firmware task: this host
has no aarch64 cross toolchain, and the current workspace uses the board's
existing firmware. That build/flash step still needs to be completed and
physically validated.

## Limitations

- No physical H618 validation yet; no UART/QEMU H618 model.
- Only early kernel/platform support: UART0, GIC-400, generic timer, PSCI SMC,
  EL2->EL1 drop, DTB memory/CPU parsing. No H618 storage/HDMI/USB/Ethernet/audio
  drivers yet.
- The absolute physical limit of the current arm64 frame allocator is 4 GiB, so
  a 4 GiB H618 board exposes at most the 3 GiB below that limit until the
  allocator/direct-map range is raised.
