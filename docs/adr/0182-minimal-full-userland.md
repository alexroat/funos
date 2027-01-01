# ADR-0182: minimal full userland image and common tools

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0085, ADR-0131, ADR-0167, ADR-0177, ADR-0181

## Context

The user asked for ports and a minimal Linux-like system using common tools.
The shared `u.elf` cannot grow safely: the 512 KiB H618 base initrd has only an
880-byte margin, and the C/POSIX toolchain is still a static subset without a
filesystem ELF loader or full libc. The QEMU full/desktop images have no such
size limit and are the practical target for a richer userland now.

## Decision

- Add a compile-time full-utility variant:
  - `user/posix/examples/u_full.c` defines `CAPAX_UTIL_FULL` and includes
    `u.c`;
  - `u.c` includes `u_extra.inc` and calls `utility_full` only in the full
    variant;
  - QEMU full and desktop initrds ship `u-full.elf` under the initrd name `u`;
  - H618 keeps the lean `u.elf` and is unchanged.
- Add common utilities in the full image: `cut`, `uniq`, `tee`, `find`,
  `xargs`, `od`, `rev`, `tac`, `fold`, `nl`, `paste`, `yes`.
  - `find` supports `-name`/`-type` recursion;
  - `xargs` runs `u` utilities in child processes with `-n` batching;
  - the text tools cover common filters and line/field operations.
- Add shell smoke tests for these tools and document the interactive
  `make userland-demo` target and the full/lean split in
  `docs/minimal-userland.md`.

## Evidence

The full shell smoke passes with the new utility markers. CI passed with
**314.92 s, 159 smoke OK, 0 warnings and 107 host tests**; image metrics are
recorded in `docs/status.md` and `docs/metrics.md`.

## Limits

- These are Capax C implementations in the existing multicall image, not
  imported GNU/BusyBox sources.
- At the time of this ADR, still missing common tools such as `sed`, `awk`,
  `vi`, `less`, `diff`, `tar`, `gzip`, `make`, `date`, `expr`, `stat`, `kill`,
  `ps` and network clients. ADR-0183 later adds a basic `sed`, plus `date`,
  `expr`, `stat` and `kill`.
- No `/bin` executable tree/filesystem exec, PATH, dynamic linker or other CPU
  C toolchains.
- The H618 image intentionally remains lean until its image-size headroom is
  addressed.
