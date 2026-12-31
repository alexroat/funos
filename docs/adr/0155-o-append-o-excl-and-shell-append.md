# ADR-0155: `O_APPEND`, `O_EXCL` and shell `>>`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0029, ADR-0123

## Context

The C headers and FS service understood `O_CREAT`/`O_TRUNC` but not
`O_APPEND`/`O_EXCL`. `fopen("a")` therefore did not append, and shell
redirection only supported truncating `>`.

## Decision

- Add `O_EXCL` (0x80) and `O_APPEND` (0x400) to `fcntl.h` and the FS service.
- `O_EXCL`:
  - FAT32 and ext4 reject an existing file when `O_CREAT|O_EXCL` is set;
  - a missing file is still created normally.
- `O_APPEND`:
  - FAT32 seeks to end before each write;
  - ext4 uses the current inode/file size as the write offset;
  - both update the service fd offset to the end of the write.
- `fopen` mode `a`/`a+` now sets `O_APPEND`.
- The shell recognizes unquoted `>>` as append redirection and passes an
  explicit append flag to the redirected child open (`O_APPEND` instead of
  `O_TRUNC`). `>` remains truncating.
- Note: `>>` outside quotes is detected after the quote/escape pass, so quoted
  `>>` remains literal.

## Evidence

- C test on FAT32 and ext4:
  - create `/append-test` with `a`, reopen `O_APPEND`, write `b`, read `ab`;
  - `O_CREAT|O_EXCL` on the existing file fails;
  - `O_CREAT|O_EXCL` on a new file succeeds;
  - prints `capax-append: ok`.
- Shell smoke: `echo append-one > /append.txt`, then
  `echo append-two >> /append.txt`, then `cat` prints both lines.

## Limits

- No `O_SYNC`/`O_DSYNC`, `O_NOFOLLOW`, `O_DIRECTORY`, `O_CLOEXEC` or
  `O_TMPFILE`.
- `O_EXCL` semantics are only for regular files; no link/rename interactions.
- Shell `>>` is not supported inside pipelines (stages have no redirection) or
  for builtins that do not use the generic redirect path.
- `O_APPEND` writes use the file size supplied by the FS; concurrent writers
  rely on the serialized FS service, not an atomic append protocol.
