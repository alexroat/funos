# ADR-0181: C portability harness and guide

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0078, ADR-0083, ADR-0133, ADR-0147

## Context

Capax had a working `capax-cc` wrapper, libc and C examples, but there was no
compact end-to-end proof that a separately compiled C program could use file,
directory, environment, process, signal and pthread interfaces together, and no
plain-language guide to what "compile/port Unix code" currently means. The
H618 512 KiB initrd is also at its size limit, so any new harness must not be
added there.

## Decision

- Add `user/posix/examples/portcheck.c`, covering stdio/malloc, environment,
  file/stat/directory APIs, cwd, signal/raise, fork+pipe+wait with status, and
  pthread create/join.
- Build it with `capax-cc` as a standalone static arm64 ELF and add it to the
  QEMU full initrd only (not the H618 initrd).
- Extend the POSIX shell smoke with `run portcheck demo`, checking the final
  `capax-portcheck: ok` marker and exit status.
- Document the supported subset, compile/run flow, porting checklist and
  limitations in `docs/c-porting.md`.

## Evidence

The standalone program compiles and passes all checks through the POSIX shell;
the full shell smoke remains green. CI passed with **335.46 s, 159 smoke OK, 0
warnings and 107 host tests**; image metrics are recorded in `docs/status.md`
and `docs/metrics.md`.

## Limits

- The harness proves the supported arm64 static subset, not arbitrary Linux
  binaries or autotools projects.
- It is not in the H618 image; the H618 initrd remains at its existing 512 KiB
  headroom.
- Dynamic linking, filesystem exec/PATH, full libc/POSIX, other CPU C toolchains
  and GUI-over-POSIX remain future work.
