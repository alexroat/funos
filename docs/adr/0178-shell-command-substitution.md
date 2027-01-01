# ADR-0178: shell command substitution `$(...)`

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0164, ADR-0169, ADR-0174, ADR-0176

## Context

The POSIX shell could expand variables, `$?`, positional lists and assignments
but could not substitute command output. That blocked ordinary Unix idioms such
as `echo "host=$(uname -n)"`, `set -- $(printf ...)` and `case "$(cmd)"`.

## Decision

- Extend `shell_expand_variable` for `$(`:
  - scan to the matching `)` while respecting quotes, escapes, nested
    parentheses and nested `$(`; commands are limited to 511 bytes;
  - execute in a forked child with a pipe connected to stdout via `dup2`;
  - parent drains the pipe while the child runs (avoiding pipe-buffer
    deadlock), waits with `waitpid`, strips trailing CR/LF;
  - append output with the surrounding quote context: quoted substitution
    protects spaces, unquoted substitution permits field splitting; unquoted
    newlines are converted to spaces;
  - cap captured output at 1023 bytes, drop NUL-terminated text, allow nesting
    depth up to four.
- Tests cover nested substitutions, quoted/unquoted spaces, quoted `)`,
  trailing-newline removal, assignments, positional setting, case words and
  command substitution inside pipeline/file-redirection commands.
- The visual demo uses `$(uname -n)`, `$(wc -l ...)`, `$(printf ...)` and a
  `case "$(printf ...)"` word.

## Evidence

All command-substitution shell smoke markers pass. CI passed with **328.70 s,
159 smoke OK, 0 warnings and 107 host tests**; image metrics are recorded in
`docs/status.md` and `docs/metrics.md`.

## Limits

- No backticks, `$((...))` arithmetic, process substitution or `$(<file)`.
- The substitution's exit status is not propagated to `$?`; assignment-only
  substitution does not set the shell status from the child.
- Output is text-oriented and truncated at 1023 bytes; whitespace splitting
  still uses the shell's space/tab rule rather than IFS.
- The parenthesis scanner is lexical: shell constructs inside the substitution
  that contain an unquoted `)` (for example a `case` pattern or function
  definition) can close the substitution early. Simple commands, pipelines,
  assignments and quoted parentheses are supported.
