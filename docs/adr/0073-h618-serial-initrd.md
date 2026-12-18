# ADR-0073: H618 serial-initrd boot variant

- Status: Built/artifact-checked (2026-12-18); not physically booted
- Date: 2026-12-18
- Scope: first H618 userland path without H618 display/storage drivers
- Related: ADR-0070, ADR-0072

## Context

The H618 early kernel reaches the platform entry but has no userland or
peripheral drivers. The SD image had only the early kernel, so a physical test
would stop before an interactive system. The arm64 userland/initrd already has a
serial console/shell fallback used by QEMU when no GPU/keyboard is discovered.
H618 UART0 is the same 16550-compatible block and the arm64 initrd is
self-contained.

## Decision

Build a separate H618 serial-initrd variant; keep the early-boot SD image too.

1. Kernel: `board-h618,init-smoke`, linked at `0x40200000`; the `init-smoke`
   feature includes `task-smoke` and therefore the H618 UART read path.
2. Initrd: pad the arm64 `out/arm64/initrd.img` (147,368 bytes) to exactly
   256 KiB with zeroes. The `FUNOIRD1` parser accepts trailing bytes; the
   kernel module range is `0x4f000000,0x40000`. The archive's init/console/
   shell/device-manager images are the tested QEMU ones.
3. DTBs: the base DTS loses its `chosen` node; early wrappers get
   `bootargs = "console=ttyS0,115200"`, serial wrappers add
   `funos.initrd=0x4f000000,0x40000`. The initrd address is below the 1 GiB
   DTB memory and above the DTB at `0x4e000000`.
4. Boot script: `FUNOS.BIN` (init-smoke), `FUNOS1G.DTB`, `INITRD.BIN` at
   `0x4f000000`; `go 0x40200000`. The DTB carries the initrd command line, so
   U-Boot `fdt set` is not needed.
5. `make h618-serial-check` verifies the ELF/raw entry, 256 KiB initrd, all
   three serial DTBs, the boot script and boot.scr. `make h618-serial-sd`
   builds `out/h618/funos-h618-serial-sd.img` (64 MiB, same MBR/FAT16 layout,
   plus `INITRD.BIN`). The base SD image remains `funos-h618-sd.img`.

## Evidence

- `make h618-serial-check` passes: ELF entry `0x40200000`, 143,360-byte raw
  image, 262,144-byte initrd, 1g/2g/4g serial DTBs and boot.scr.
- `make h618-serial-sd` produces the 64 MiB image; macOS mounts it as
  `Windows_FAT_16` showing `BOOT.SCR`, `FUNOS.BIN`, the three DTBs and
  `INITRD.BIN`.
- `make ci` passes in 48.6 s incremental with 143 smokes, 0 warnings and
  `h618-serial-check`.
- The QEMU init-smoke serial fallback (no GPU/input) is already covered by the
  existing baseline; the H618-specific kernel is build-checked only.

## Limits and next

- Not flashed or booted. Serial input, H618 UART clock/pin state left by
  U-Boot, and the no-device init path must be validated with a UART log.
- No H618 display/terminal, storage/filesystem, USB, Ethernet or audio drivers:
  the serial shell runs from the initrd and has no persistent filesystem on
  H618 yet.
- The initrd is padded; a future dynamic initrd size should use a U-Boot
  chosen-node patch or per-size DTB.
- The 1g DTB is the default; 2g/4g require editing the serial boot script/DTB
  choice. The 4g physical limit remains 3 GiB.
