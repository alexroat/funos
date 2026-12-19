# ADR-0090: reduced H618 serial initrd packaging

- Status: Superseded for initrd size by ADR-0095 (512 KiB); packaging/check history; physical boot still deferred
- Date: 2026-12-18
- Related: ADR-0071, ADR-0073, ADR-0085–0089

## Context

The H618 serial-initrd boot variant loads a fixed **256 KiB** initrd region
(`capax.initrd=0x4f000000,0x40000`). The full QEMU arm64 initrd now contains the
native services plus C fixtures (hello, cfiletest, stdintest, dirtest), C shell,
u utilities and POSIX service. During the per-client POSIX reply work it reached
268,696 bytes, so it no longer fit the H618 serial limit.

## Decision

- Keep `out/arm64/initrd.img` as the complete QEMU/test initrd.
- Add `out/h618/initrd-base.img`, a reduced H618 archive containing:
  native services (`init`, `child`, `console`, `shell`, `shared`, `notifier`,
  `device-manager`, `block`, `fs`, `net`, `audio`, `execstress`, `display`,
  `input`, `terminal`), the POSIX service, `hello`, `sh` and `u`.
- Omit only `cfiletest`, `stdintest` and `dirtest`; the H618 serial image still
  has the native shell, C shell, utilities and a C hello image.
- `h618-serial-build` copies the reduced archive and pads it to 0x40000.
  `H618_INITRD` is the unpadded base path, avoiding the earlier same-path
  overwrite hazard. H618 serial check validates the padded archive/header,
  DTBs, boot script and kernel images.
- Physical flashing/boot is still not performed; H618 DTB/board drivers and 4 GiB
  allocator work remain deferred.

## Evidence

- Reduced archive: 226,368 bytes, 19 entries; padded H618 serial initrd is
  262,144 bytes and passes `h618-serial-check`.
- Full QEMU initrd: 268,696 bytes (no 256 KiB limit on QEMU virt).
- No change to H618 kernel/DTB claims; no physical validation.
- Full rebuild CI 113.34 s and incremental 107.33 s both passed 149 smoke,
  0 warnings and 105 host tests (H618 serial check included).
