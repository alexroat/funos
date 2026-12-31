# ADR-0153: base utilities and `#` comments

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0131, ADR-0148, ADR-0152

## Context

The multicall utility had only a small core (echo, pwd, ls, cat, wc, head, grep,
touch, mkdir, rmdir, rm, mv, printenv, echoargs). Shell scripts had no comment
support, so even line-oriented scripts could not contain `#` comments.

## Decision

### Shell comments

- The quote-aware expansion pass tracks whether the scanner is at a word start.
- An unquoted `#` at a word start truncates the line (comment); a `#` inside a
  word, quoted, escaped or produced by expansion is literal.
- The expansion loop now treats unquoted separators and operators as word
  boundaries while quoted/escaped/expansion content is part of a word.

### Utilities

Additions to `u`:

- `cp SRC DST`: single-file byte copy, same path rejected, no options.
- `tail [-n N] [FILE]`: default 10 lines; reads file or stdin into a growable
  buffer, scans backwards for the requested line count.
- `seq LAST` and `seq FIRST LAST`: integer sequence, one number per line; no
  negative numbers or step argument.
- `sleep SECONDS`: integer seconds via libc `sleep`.
- `basename PATH` and `dirname PATH`: pure path-string operations with trailing
  slash trimming.
- Shell help lists the new utilities; the shell smoke target gets a 90-second
  timeout to keep TCG headroom.

## Evidence

`make posix-shell-smoke-arm64` now covers:

- `seq 3 > /lines.txt`; `tail -n 2 /lines.txt` -> `2\n3`;
- `cp /lines.txt /lines2.txt` + `cat` -> `1\n2\n3`;
- `basename /a/b` -> `b`; `dirname /a/b` -> `/a`;
- `sleep 0`;
- `echo comment-ok # trailing comment` -> `comment-ok`.

## Limits

- `cp` has no directory recursion, options, metadata or atomicity.
- `tail` buffers the whole input; huge files need memory; no `-f`.
- `seq` has no negative ranges, zero/negative steps or formatting options.
- `sleep` accepts whole seconds only; no fractional duration.
- `basename`/`dirname` implement basic string forms only.
- Comments are not supported inside quoted strings and do not imply script
  shebang or control-flow support.
