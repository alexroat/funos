# ADR-0071: H618 U-Boot/SPL/ATF firmware build with host clang

- Status: Built and artifact-checked (2026-12-18); not flashed or physically validated
- Date: 2026-12-18
- Scope: Orange Pi Zero 3 / Allwinner H618 boot firmware
- Related: ADR-0063, ADR-0070

## Context

ADR-0070 introduced the H618 kernel platform, DTB and boot script but used the
board's existing U-Boot/SPL/ATF chain; mainline firmware build was still open.
The host has no `aarch64-linux-gnu-gcc`, no modern standalone `ld.lld`, GNU make
3.81 as `/usr/bin/make`, and macOS bash 3.2, but it does have clang 22, gmake
4.4, Python 3.9, OpenSSL headers, dtc and Rust 1.62's `rust-lld`. The goal is to
make a reproducible, optional firmware build usable from this exact host
without installing a new toolchain.

## Decision

Add `tools/h618/build_firmware.sh` and `make h618-firmware` (optional; not part
of the offline baseline or CI). It downloads and pins:

- mainline U-Boot commit `2b2a68fd2c84d9a75fa39025cb9168cf7f3def86`
  (U-Boot 2027.01-rc4; `orangepi_zero3_defconfig`);
- ARM Trusted Firmware commit `87cc230066271910096e025cf07376dba6c361d8`
  (v2.16.0; `PLAT=sun50i_h616`);
- Python `pylibfdt==1.7.2.post2` into a work directory for U-Boot binman.

The build uses host clang wrappers for the aarch64 target and Rust 1.62's
`rust-lld` through a small linker wrapper. Necessary host adaptations:

1. U-Boot passes `-no-integrated-as` and GCC toolchain flags; the wrapper uses
   clang's integrated ELF assembler.
2. U-Boot's `check-local-export` needs bash 4 (`lastpipe`, associative arrays);
   on bash 3.2 the build-time check is skipped. This is why the U-Boot version
   reports `-dirty`.
3. ATF builds with `ENABLE_LTO=0` because the installed lld is LLVM 14 and cannot
   read LLVM 22 LTO bitcode. The linker wrapper drops the newer
   `-enable-tlsdesc` option.
4. Clang rejects ATF's H616 `CSSELR_EL1`/`CCSIDR_EL1` asm because that source
   uses 32-bit C variables; the script applies the 64-bit register-width fix.
5. Host tools use the Homebrew LLVM 22 path explicitly, absolute `dtc`, and
   OpenSSL include/lib paths.

The script copies `u-boot-sunxi-with-spl.bin`, `u-boot.bin`, `sunxi-spl.bin`,
`bl31.bin` and generates `boot.scr` into `out/h618/firmware/`. The boot script
loads `funos.bin` at `0x40200000`, `funos-h618-1g.dtb` at `0x4e000000` and
jumps with `go`; it does not depend on U-Boot's `$fdtfile` path.

## Evidence

- `make h618-firmware` with the pinned sources completed successfully:
  - `u-boot-sunxi-with-spl.bin` 931,409 bytes;
  - `u-boot.bin` 843,296 bytes; `sunxi-spl.bin` 40,960 bytes;
  - `bl31.bin` 45,164 bytes;
  - `boot.scr` 573 bytes; combined image contains `TFA BL31 Image` and
    `U-Boot 2027.01-rc4-g2b2a68fd2c84-dirty`.
- `make h618-check` verifies the kernel entry, raw image, 1/2/4 GiB DTBs and
  boot script/scr. The U-Boot/SPL/ATF output is not committed; it is rebuilt by
  the optional script or present under `out/h618/firmware`.
- QEMU/baseline CI and the desktop shell remain green; firmware build is not in
  CI.

## Limits and next

- **Nothing was flashed.** No SD/SPI write, no UART log, no H618 boot. The
  combined image is build-verified only.
- Use a spare SD first; do not overwrite the 16 MiB SPI or an unknown disk.
  A physical test needs UART0 at 115200 and the board's boot selection.
- The H618 kernel still lacks storage/filesystem, HDMI display/terminal, USB
  input, Ethernet and audio drivers; it currently reaches early platform output
  only.
- The firmware build needs network access, clang/lld, GNU make 4 and OpenSSL
  headers, and uses local source patches; it is optional. The U-Boot version is
  `-dirty` because of the bash-3.2 check workaround.
- `MAX_PHYS_BYTES=4 GiB` still limits a 4 GiB H618 board to 3 GiB usable.
