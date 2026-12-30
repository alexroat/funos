# ADR-0135: extended stdio (`fgetc`/`fgets`/`fseek`/`getline`) and `strerror`

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0126

## Context

The first stdio was write/read oriented (`printf`, `fopen`, `fread`/`fwrite`)
and could not read lines, seek, or report errors descriptively. Common C
programs and base utilities depend on `fgets`, `fgetc`, `fseek`, `ftell` and
`getline`.

## Decision

- `FILE` gains a single-character pushback slot (`ungetc`), initialized to -1;
  `fgetc` consumes it before reading a byte.
- Add:
  - `fgetc`, `fgets` (NUL-terminated, stops at newline/EOF/size);
  - `ungetc` (one character, clears eof);
  - `fseek`/`ftell`/`rewind` over the underlying POSIX `lseek`;
  - `feof`, `ferror`, `clearerr`;
  - `getline` using malloc/realloc, growing a caller buffer;
  - `strerror` and `perror` (prefix + errno text).
- `perror` writes to `stderr` through `fprintf`.
- `stdio2test`:
  - writes `alpha\nbeta\n`, seeks/re-reads with fgets, checks ftell at 6 and
    11, checks fgetc/ungetc, EOF/feof/ferror, then getline;
  - unlinks the file and prints `capax-stdio2: ok`.
- `errortest` checks `strerror(ENOENT)`.

## Current limits

- Still unbuffered per-byte I/O; no `setvbuf`/`setbuf`.
- No `scanf` family, `fgetpos`/`fsetpos`, `fseeko`/`ftello`, `ungetc` beyond
  one character, or wide-character stdio.
- `fread` does not consume the ungetc slot first; use `fgetc`/`fgets` after
  `ungetc`.
- A NUL byte inside getline data is stored but string APIs stop at it; binary
  line data is not supported.
- `fseek` fails on non-seekable streams (sockets/pipes/console) but still
  clears pushback/EOF before failing.
- `strerror` covers the common errno values only; messages are static strings.
- No stdio locking/thread-safety, no `flockfile`, no locale/`strerror_r`.
- `printf` remains unbuffered with a 1024-byte truncation limit.

## Verification

- `posix-shell-smoke`: `capax-stdio2: ok`, `capax-stdio: ok`, `capax-errno: ok`;
  all file/device/socket/thread/signal tests remain green.

## Evidence

- `posix-shell-smoke` prints `capax-stdio2: ok`, `capax-stdio: ok` and
  `capax-errno: ok`; all other tests remain green.
- CI: 245.18 s, 159 smoke OK, 0 warnings, 105 host tests; full initrd 539,256
  bytes; H618 base 440,848 bytes; native image 304,568 bytes.
