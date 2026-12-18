# Orange Pi Zero 3 / Allwinner H618 bring-up

QEMU 9.2.1 has no H618 machine, so **none of this has been physically booted
yet**. The kernel, DTB, U-Boot/SPL and ATF artifacts are build-verified; the
board/SD/UART test is the next step.

## Artifacts

- `out/h618/capax-kernel.elf` - kernel ELF linked at `0x40200000` with
  `--features board-h618`.
- `out/h618/capax.bin` - flattened raw image of the loadable segments for
  U-Boot `go`.
- `out/h618/capax-h618-1g.dtb`, `-2g.dtb`, `-4g.dtb` - minimal capax DTBs
  (CPUs, PSCI SMC, GIC, UART0, 1/2/4 GiB memory).
- `out/h618/capax-h618-sd.img` - 64 MiB early-boot SD image: U-Boot at 8 KiB,
  MBR, FAT16 with `CAPAX.BIN`, `CAPAX1G/2G/4G.DTB` and `BOOT.SCR`.
- `out/h618/capax-h618-serial-sd.img` - 64 MiB serial-initrd SD image: adds
  `INITRD.BIN` and boots the init-smoke kernel; expected to fall back to the
  serial console/shell with no GPU/input (not yet physically tested).
- `out/h618/firmware/` - optional firmware build:
  - `u-boot-sunxi-with-spl.bin` (U-Boot + SPL + embedded ATF BL31),
  - `u-boot.bin`, `sunxi-spl.bin`, `bl31.bin`,
  - `boot.scr`, `boot.cmd`, `manifest.txt`.
- `tools/h618/boot.cmd` / `tools/h618/boot.scr` - U-Boot script. It loads the
  kernel at `0x40200000`, the selected DTB at `0x4e000000`, and jumps with `go`.
  FAT files use 8.3 names (`CAPAX.BIN`, `CAPAX1G.DTB`, `BOOT.SCR`).

## Build

```sh
make h618-check        # early kernel, raw image, 1/2/4 GiB DTBs, boot.cmd/scr
make h618-firmware     # optional: downloads/builds mainline U-Boot + ATF
make h618-sd           # assemble out/h618/capax-h618-sd.img (uses the above)
make h618-serial-check # init-smoke kernel, 256 KiB initrd, serial DTBs/script
make h618-serial-sd    # assemble out/h618/capax-h618-serial-sd.img
```

`make h618-firmware` is deliberately **not** part of `make ci`. It downloads
U-Boot (commit `2b2a68f`, U-Boot 2027.01-rc4), ATF (commit `87cc230`, v2.16.0)
and the Python `pylibfdt` wheel, and needs clang/lld, GNU make 4, dtc, OpenSSL
headers and Python 3.9. On a host with an installed aarch64 cross toolchain a
normal U-Boot/ATF build is preferable; this host had only clang, so the script
uses host clang wrappers. It disables ATF LTO for the old Rust 1.62 `rust-lld`,
applies a small H616 CSSELR/CCSIDR asm fix for clang, and skips U-Boot's
bash-4-only `check-local-export` build check on macOS bash 3.2. These are
build-time adaptations, not OS kernel code. U-Boot reports a `-dirty` version
because of that local check-script workaround.

The resulting combined image is 931,409 bytes; SPL is 40,960 bytes and BL31 is
45,164 bytes. The build has not been flashed.

## Boot chain and U-Boot

The Orange Pi Zero 3 boot ROM loads SPL from SPI/SD; SPL loads ATF/U-Boot. The
kernel `board-h618` target expects an H618 U-Boot/ATF chain that:

1. provides a U-Boot console with `fatload` and `go`;
2. uses the SMC PSCI conduit (ATF at EL3);
3. leaves the DTB either in x0 or at the script's `0x4e000000` fallback.

The kernel validates x0 only if it is a bounded RAM pointer containing an FDT
magic; otherwise it uses the fallback. The boot script is deterministic and
loads our minimal DTB (edit `boot.cmd`/`boot.scr` for 2g or 4g). U-Boot's
distro bootcmd looks for `boot.scr` on the FAT partition.

A physical test needs a spare SD card and the board's UART0 at 115200. Two
images are available without touching a device:

- `make h618-sd` -> `out/h618/capax-h618-sd.img`: early kernel, no initrd;
- `make h618-serial-sd` -> `out/h618/capax-h618-serial-sd.img`: init-smoke
  kernel + 256 KiB initrd; expected to reach the serial shell (no GPU/input).

Both are 64 MiB with MBR, U-Boot/SPL at 8 KiB and FAT16 payload; macOS mounts
them showing the expected files. Write the image to a **spare** SD with Etcher
or a verified `dd` target; do not overwrite the SPI flash or an unknown disk. If
the board already has a working U-Boot, it can load the same FAT files from its
console instead. Expected serial markers for the serial image are the normal
`capax: ...` boot summary, `capax-init: ...` lines and a shell prompt; no HDMI
display exists yet.

## Limitations

- The SD image is build/mount-checked but has not been booted on the board.
- No physical H618 boot, no display/terminal, storage, USB, Ethernet or audio
  drivers yet.
- The H618 kernel currently only proves early platform code (UART0, GIC, timer,
  PSCI SMC, EL2->EL1, DTB memory/CPU parsing).
- The minimal 1 GiB DTB is safe on all variants but leaves RAM unused; choose
  the matching 2g/4g DTB (or a real U-Boot DTB) when possible. The arm64
  `MAX_PHYS_BYTES` limit of 4 GiB means a 4 GiB board exposes at most 3 GiB until
  the allocator/direct-map range is raised.
- Mainline U-Boot/ATF build is optional and network-dependent; it is not part
  of the offline baseline build or CI.
