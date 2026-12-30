# ADR-0133: C image function/data section GC

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0078, ADR-0128, ADR-0131

## Context

Every C image linked the complete libc object (stdio, malloc, pthread, sockets,
signals, TLS helpers) plus its own source, regardless of what was used. The
H618 reduced initrd was within ~30 KiB of the 512 KiB limit.

## Decision

- `tools/capax-cc` compiles C with `-ffunction-sections -fdata-sections` and
  links with `--gc-sections` (still `--strip-all`, custom user linker script).
- The linker entry `_start` and everything reachable from it (including TLS,
  pthread and handler function pointers) are retained.
- No runtime ABI or kernel change; the same source and headers are used.

## Result

Measured on the arm64 build:

- `hello.elf`: 37,496 -> 8,768 bytes;
- `sh.elf`: 58,056 -> 49,832 bytes;
- `u.elf`: 41,592 -> 21,056 bytes;
- full QEMU initrd: 765,048 -> 535,136 bytes.

All shell tests (including TLS, pthread, signal, stdio, net and `/dev/console`)
and the TCP-server target pass with GC enabled.

## Current limits

- No LTO, machine-code size optimization, deduplication of identical functions
  or linker-time profile data.
- Dead-code elimination relies on normal static ELF reachability; exported
  symbols are stripped anyway, so debugger/inspection symbols remain unavailable.
- Image size is not a runtime performance metric; TCG boot timings are
  correctness only and HVF/KVM perf remains blocked.
- The C images are still static and linked per executable (no shared libc).
- H618 size headroom is improved but not unlimited; future C features still
  need image-size checks.

## Verification

- Full CI with GC, 159 smoke OK and 105 host tests; shell smoke covers TLS,
  pthread, signal, stdio, file/stat/dup/lseek, utilities and `/dev/console`;
  network smoke covers sockets/SIGPIPE; desktop/terminal targets remain green.

## Evidence

- CI: 242.80 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  535,136 bytes; H618 base 436,728 bytes (~87 KiB under 512 KiB); native image
  304,568 bytes.
- TLS, pthread, signal, stdio, sockets/SIGPIPE, utilities and `/dev/console`
  shell tests all remained green with GC.
