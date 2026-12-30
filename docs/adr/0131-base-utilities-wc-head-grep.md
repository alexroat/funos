# ADR-0131: base utilities `wc`, `head`, `grep`, `touch`

- Status: Implemented (multicall `u`, plain single-file/stdin semantics)
- Date: 2026-12-30
- Related: ADR-0082, ADR-0085, ADR-0126

## Context

The multicall utility image had only echo/pwd/ls/cat/mkdir/rmdir/rm/echoargs/
true/false. A Unix-like base needs simple text and file utilities. No kernel
or POSIX-service change is required.

## Decision

- Add to `u`:
  - `wc [file]`: lines, words, bytes from a file or stdin, printed as
    `lines words bytes\n`;
  - `head [-n N] [file]`: first N lines (default 10) from file/stdin;
  - `grep pattern [file]`: plain substring match, print matching lines;
  - `touch file`: open with O_WRONLY|O_CREAT and close.
- All use existing C open/read/write/close; no new syscall, malloc or stdio
  requirement. Output uses small stack buffers and a partial-write loop.
- Shell non-builtin dispatch already runs `u <line>`; the new names require no
  shell core change.
- `posix-shell-smoke`:
  - `echo one two > /text.txt`;
  - `wc /text.txt` -> `1 2 8`;
  - `head -n 1 /text.txt` and `grep two /text.txt` -> `one two`;
  - `echo one two | wc` -> `1 2 8` (stdin pipeline path);
  - remove the test file; all earlier tests remain.

## Current limits

- No multiple-file forms, total lines (`wc -l/-w/-c`), or options beyond
  `head -n`.
- `grep` is a plain substring match, not a regular expression or options
  (`-i`, `-v`, `-n`, recursive).
- No line-length overflow reporting; lines longer than 255 bytes are truncated
  for grep, head/wc stream them.
- No binary/NUL handling beyond byte counting; no newline-at-EOF addition for
  grep.
- `touch` does not update timestamps (filesystem has no timestamp API) and
  only creates/opens; no `-c`, `-t`, or `-d`.
- No PATH lookup, environment, stdin filename `-`, or option parser.
- Shell behavior for failed utilities is still minimal (nonzero exit status is
  returned but not a rich diagnostic).

## Verification

- `posix-shell-smoke` runs the utility sequence above and prints the expected
  `1 2 8` and `one two` outputs; `posix-shell-smoke` remains green.

## Evidence

- `posix-shell-smoke` prints `1 2 8` for wc and the stdin pipeline and
  `one two` for head/grep.
- CI: 242.67 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  760,952 bytes; H618 base 490,120 bytes; native image 304,568 bytes.
