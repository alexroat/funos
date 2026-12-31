# ADR-0174: shell variable assignments and `read`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147, ADR-0169, ADR-0173

## Context

The shell could import/export environment variables but had no `NAME=value`
statement and no way to read a line into variables. Scripts therefore could not
compute and reuse values except through `export` and positional parameters.

## Decision

- Extend command-line parsing after expansion/redirection removal:
  - one or more leading `NAME=value` words are collected (valid shell names,
    up to 8 assignments, name 63 bytes, value 511 bytes);
  - an assignment-only line applies them permanently with `setenv`;
  - assignments before a command are applied temporarily: the prior value (or
    absence) is saved, the command runs with the assigned environment, and the
    environment is restored in reverse order afterwards;
  - the command's status is preserved through restoration.
- Add `read` builtin:
  - parses variable names and accepts `-r` (a no-op because backslashes are
    always literal); no variables defaults to `REPLY`;
  - applies its own stdin/stdout redirection through the same save/restore helper
    used by functions and `eval`;
  - reads one line byte-by-byte (511-byte truncation), removes CR/LF, trims
    trailing spaces/tabs, and splits on spaces/tabs;
  - fills variables in order, with the last variable taking the remaining line;
  - EOF before any data returns 1 and leaves variables unchanged; an empty line
    returns 0 and assigns empty strings.
- Tests cover standalone/multiple/quoted assignments, exported values,
  temporary prefix assignments and restoration, `read` with one/multiple
  variables, default `REPLY`, EOF status and `-r`.

## Evidence

The full shell smoke passed with all assignment/read markers; CI passed with
**330.34 s, 159 smoke OK, 0 warnings and 107 host tests**. Image sizes and the
current shell runtime are recorded in `docs/status.md` and `docs/metrics.md`.

## Limits

- All shell variables are process environment variables (setenv); there is no
  local-vs-exported distinction or `local`.
- Prefix assignments are not handled before pipelines; assignment values that
  are unquoted expansions with spaces undergo the shell's normal field
  splitting before assignment recognition, so quoted RHS values are recommended.
- Assignments before special builtins/functions are restored after the command
  even if the command modifies the same variable.
- `read` has no IFS, backslash line-continuation, `-p`/`-n`/`-d`/timeout, or
  multiline input; it supports only space/tab splitting and a 16-variable/511-byte
  line limit. Input redirection applies to `read` (and functions/`eval`), not to
  other builtins.
- Environment updates originally used the fixed 1 KiB/32-entry arena inherited
  from the libc environment implementation (ADR-0147); repeated assignments/unset
  and temporary restore could exhaust it. ADR-0175 replaces that storage with
  heap-allocated owned entries.
