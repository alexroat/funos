# ADR-0136: common string/memory helpers

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0078, ADR-0135

## Context

The C library had only `strlen`, `strcmp`, `strncmp`, `memcpy`, `memset` and
`strerror`. Common C programs and utilities also need bounded copy, search,
compare, overlap-safe move and duplicate.

## Decision

- Add:
  - `memcmp`, `memmove` (overlap-safe), `memchr`;
  - `strcpy`, `strncpy`, `strcat`, `strncat`;
  - `strchr`, `strrchr`, `strstr`;
  - `strdup` (malloc).
- `stringtest` covers copy/concat/ncat, chr/rchr/strstr, strncpy zero padding,
  overlapping memmove, memcmp and memchr, and strdup/free.
- No new syscall or kernel mechanism.

## Current limits

- No `strspn`/`strcspn`/`strpbrk`/`strtok`, case-insensitive compare, locale
  collation, `strxfrm`, `strnlen`, `stpcpy`, `mempcpy` or wide strings.
- No optimized word-at-a-time memcpy/memmove; simple byte loops.
- `strdup` uses the static heap (64 KiB fixed) and can fail with ENOMEM; callers
  must check for null.
- No `strerror_r`/locale-specific error strings.
- No buffer overflow checks (classic C string contracts).

## Verification

- `posix-shell-smoke`: `capax-string: ok`; all existing tests and targets remain
  green.

## Evidence

- `posix-shell-smoke`: `capax-string: ok`; all previous tests and targets stay
  green.
- CI: 245.97 s, 159 smoke OK, 0 warnings, 105 host tests; full initrd 539,256
  bytes; H618 base 440,848 bytes; native image 304,568 bytes.
