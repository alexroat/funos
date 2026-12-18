# ADR-0072: H618 SD image with MBR, U-Boot and FAT16 payload

- Status: Built and mount-checked (2026-12-18); not written to a real SD or booted
- Date: 2026-12-18
- Scope: Orange Pi Zero 3 / Allwinner H618 physical-test image
- Related: ADR-0071, ADR-0070

## Context

The firmware and kernel artifacts were separate files, requiring manual SD
layout before a physical test. The host has no `mkfs.fat`/`mtools`; `hdiutil`
can mount an image but not create the required raw layout non-interactively.
The OS needs the Allwinner SPL/U-Boot at the raw 8 KiB offset plus a FAT
partition for the kernel, DTB and boot script.

## Decision

Add `tools/h618/make_sd_image.py` and `make h618-sd`. The script writes only a
regular file under `out/`; it never opens a device. The 64 MiB image contains:

- an MBR with one bootable FAT16-LBA partition at 1 MiB (sector 2048);
- `u-boot-sunxi-with-spl.bin` at byte offset 8 KiB;
- a FAT16 partition with 4 KiB clusters containing `CAPAX.BIN`,
  `CAPAX1G.DTB`, `CAPAX2G.DTB`, `CAPAX4G.DTB` and `BOOT.SCR`.

The FAT builder uses 8.3 names, so the U-Boot script loads `CAPAX.BIN` and
`CAPAX1G.DTB`; U-Boot's FAT driver is case-insensitive for those, and its
distro boot command looks for `BOOT.SCR` as `boot.scr`. All three DTB variants
are present; the default boot script loads 1g and can be edited/regenerated for
2g or 4g. The script verifies the MBR, FAT boot sector, U-Boot offset and the
file contents it wrote.

## Evidence

- `make h618-sd` creates `out/h618/capax-h618-sd.img`: 67,108,864 bytes, 16,108
  FAT16 clusters.
- macOS `hdiutil attach -readonly` recognized the image as `Windows_FAT_16`
  mounted at `/Volumes/CAPAX H618`, showing `BOOT.SCR`, `CAPAX.BIN` and the
  three DTBs; the volume was detached again.
- The image has not been written to a physical SD, and the board has not been
  booted from it.

## Limits and next

- Physical SD/UART boot remains the next step. Use a spare SD; do not overwrite
  the 16 MiB SPI flash or an unknown device.
- The image contains only early-boot artifacts: no H618 storage/filesystem,
  display/terminal, USB input, Ethernet or audio drivers yet.
- Selecting 2g/4g requires editing `boot.cmd` and regenerating `BOOT.SCR`; the
  4g DTB still has the 3 GiB usable limit of the arm64 allocator.
