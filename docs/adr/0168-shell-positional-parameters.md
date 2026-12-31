# ADR-0168: shell positional parameters and `shift`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147, ADR-0148, ADR-0161, ADR-0163, ADR-0165

## Context

The shell could expand environment variables and `$?`, but scripts started by
`sh FILE` ignored extra arguments and there was no `$0`/`$1`/`$#` or `shift`.
This made traditional shell scripts unable to consume their arguments.

## Decision

- Add shell state:
  - a program/script name (`$0`, default `capax-sh`);
  - up to 16 positional values, each up to 95 bytes.
- `main` setup:
  - `sh FILE [ARG...]`: `$0` is the script path, positionals are the remaining
    argv;
  - `sh -c COMMAND [NAME [ARG...]]`: `$0` is `NAME` when present (otherwise
    `capax-sh`), positionals are the remaining args;
  - plain interactive startup leaves `$0` at the default and no positionals.
- Expansion now handles `$0`..`$9`, `${0}`..`${9}`, `$#`, and `${#}` in both
  quoted and unquoted contexts, preserving existing protected expansion.
- Add `shift`: fails when there are no positional parameters; otherwise moves
  values left and decrements the count. Only a single shift is supported.
- Tests create `/params.sh` with literal `$0`, `$1`, `$#` lines and `shift`, run
  `run sh /params.sh alpha beta`, and verify `$0=/params.sh`, `$1=alpha`,
  `$#=2`, then `$1=beta` and `$#=1` after shift. A `sh -c '...' name alpha beta`
  check verifies `$0=name` and `$1=alpha`.

## Evidence

The shell smoke passes with all positional checks and previous tests; full CI
is green.

## Limits

- No function definitions/calls, `return`, or `set --`; positionals are only
  set at shell startup (`sh FILE` / `sh -c`).
- No `$@`, `$*`, `${10}` or multi-digit positional references; `source FILE`
  ignores extra arguments and does not change positionals.
- Values longer than 95 bytes are truncated; only 16 positionals.
- No `shift N`, no `local`/`export` distinction, no field splitting/IFS.
