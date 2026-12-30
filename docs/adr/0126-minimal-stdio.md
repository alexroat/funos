# ADR-0126: minimal C stdio and formatting

- Status: Implemented (unbuffered, subset)
- Date: 2026-12-30
- Related: ADR-0078, ADR-0125

## Context

C programs and base utilities had no stdio or formatted output; the shell used
private print helpers. A minimal stdio can be built on POSIX read/write and
the new static heap without new kernel mechanisms.

## Decision

- `FILE` is a small descriptor wrapper (`fd`, error, eof); `stdin`, `stdout`,
  `stderr` are static instances.
- `fopen` maps r/w/a (+r/+w/+a) to open flags, handles append by seeking to
  end, allocates FILE with malloc; `fclose` closes and frees.
- `fread`/`fwrite` loop over read/write (handles partial transfers);
  `fputs`, `fputc`, `puts`, `putchar`, `fflush` (no-op).
- Formatting:
  - `vsnprintf`/`snprintf`/`printf`/`fprintf`;
  - conversions `%d/%i/%u/%x/%X/%p/%s/%c/%%` with `-`, `0`, `#`, `+`, space
    flags, width, `.precision`, and `l`/`ll`/`z` length modifiers;
  - output is unbuffered; `printf`/`fprintf` use a 1024-byte stack buffer.
- No kernel syscall or capability change; all I/O uses existing POSIX
  read/write/open/close/lseek and malloc.
- `stdiotest` checks formatted output, file write, file read and cleanup.

## Current limits

- No buffering, `setvbuf`, `fgets`/`fgetc`/`ungetc`, `scanf` family, `fseek`/
  `ftell`/`rewind`, wide chars or locale.
- `%f`/floating point, positional arguments and many printf extensions absent.
- `printf` output longer than 1023 bytes truncates.
- No per-FILE/stdio thread locking; no errno on failure.
- No close-on-exec, no binary/text distinction, no `fdopen`/`freopen`.
- FILE ABI is a small private struct, not Musl/Linux/BSD compatible.

## Verification

- `stdiotest` in `posix-shell-smoke`: `printf` prints `capax-stdio: 42 ok 2a`,
  fprintf writes `123`, fread reads it back and unlinks.
- All existing file/stat/dup/lseek/malloc, socket, signal, thread, shell and
  all-target tests remain green.

## Evidence

- `stdiotest` in `posix-shell-smoke`: formatted console output plus file
  fprintf/fread roundtrip.
- CI: 218.11 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  710,360 bytes; H618 base 469,208 bytes; native image 304,568 bytes.
