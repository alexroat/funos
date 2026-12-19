# ADR-0095: H618 serial initrd grows to 512 KiB

- Status: Implemented (build/check; physical boot still deferred)
- Date: 2026-12-19
- Related: ADR-0073, ADR-0090, ADR-0094

## Context

ADR-0090 introduced a reduced H618 serial initrd padded to a fixed 256 KiB
(`capax.initrd=0x4f000000,0x40000`) because the complete userland archive was
268,696 bytes. The standard FAT32 backend (ADR-0094) makes the filesystem
service larger; the reduced archive is now 279,872 bytes, 17,728 bytes over the
old limit.

The serial boot layout has DTB at 0x4e000000 and initrd at 0x4f000000, with
plenty of RAM below the 0x4e000000 DTB load; a 512 KiB archive ends at
0x4f080000 and does not overlap the DTB.

## Decision

- Change the H618 serial initrd region to `0x4f000000,0x80000`.
- Pad `out/h618/initrd.img` to 512 KiB in `h618-serial-build`; keep the QEMU
  `out/arm64/initrd.img` and the main H618 boot path (which loads no initrd)
  unchanged.
- Update the three serial DTS bootargs, `tools/h618/check_serial.py`, and the
  serial boot-script comment. The U-Boot legacy script image retains the same
  commands; its data/header CRCs were recomputed and verified.
- Do not remove the filesystem service from the H618 serial archive: H618 has no
  block driver yet, but the image remains the same reduced userland and is ready
  for later storage bring-up.

## Limitations

No physical H618 validation is claimed. This only updates build artifacts and
the serial-image checker. A larger initrd consumes 256 KiB more RAM during
serial boot and the bootargs must match the padded file size.

## Evidence

- Reduced archive: 279,872 bytes at the time of this ADR (341,864 bytes after full LFN/path/CWD and ext4), 19 entries; padded serial initrd: 524,288 bytes.
- `make h618-serial-check` passes (ELF/raw entry, 512 KiB CAPXIRD1 archive,
  1g/2g/4g DTBs with the new bootargs, serial boot script/scr).
- Boot script data/header CRCs verified after the comment update.
- Full CI: 115.65 s, 150 smoke OK, 0 warnings, 105 host tests; H618 check and
  H618 serial check pass.
