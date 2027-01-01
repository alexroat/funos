# ADR-0183: basic `sed` and remaining core utilities

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0182, ADR-0177, ADR-0173

## Context

The full QEMU userland had a BusyBox-like common toolkit but still lacked
`sed`, `date`, `expr`, `stat` and `kill`. A full GNU port was not appropriate:
Capax has its own libc without POSIX regex, and a complete sed/awk would add a
large language/runtime dependency. The user asked to continue filling the
missing common utilities.

## Decision

- Add a self-contained `sed` to `u-full`:
  - BRE-like regex subset: literals, `.`, `*`, `^`, `$`, byte character
    classes/ranges/negation and escaped literals;
  - commands `s///` (with `g` and `p` flags), `p`, `d`, `q`;
  - line-number, `$` and `/regex/` addresses, comma ranges, `!` negation,
    `-n` and repeated `-e`;
  - replacement supports `&` and backslash escapes; line-level processing.
- Add `date` (UTC default and `+%Y/%m/%d/%H/%M/%S/%s/%%` formats),
  `expr` (integer `+ - * / %`, parentheses, unary minus and `= != < > <= >=`),
  `stat` (`-c %n/%s/%F/%%` and a default two-line form), and `kill`
  (`-SIGNAL`, `-s SIGNAL`, numeric or common signal names).
- Add shell smoke coverage for all of these via the full `u-full` image.
- Update `docs/minimal-userland.md` and the conformance matrix with the new
  list and the remaining gaps.

## Evidence

The full shell smoke passes with the new sed/coreutils markers. CI passed with
**334.87 s, 159 smoke OK, 0 warnings and 107 host tests**; image metrics are
recorded in `docs/status.md` and `docs/metrics.md`.

## Limits

- `sed` has no `a/i/c/y`, `n/N/D/P`, hold space, labels/branching, captures or
  backreferences, `-f` scripts, arbitrary occurrence counts, or full POSIX BRE
  character-class semantics.
- `awk` is still absent. No `vi`, `less`, `diff`, `tar`, `gzip`, `make`, `ps`,
  network clients, `/bin` filesystem ELF loading, dynamic loader or other CPU C
  toolchains.
- `date` is UTC-only with a tiny format subset; no timezone database, locale or
  setting.
- `expr` is integer arithmetic/comparison only; no string/`length` expressions.
- `stat` exposes a small format subset; `kill` has no job-control integration.
- H618 keeps the lean image because of its 880-byte 512 KiB headroom.
