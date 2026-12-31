# ADR-0148: shell `$NAME` / `${NAME}` environment expansion

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147

## Context

ADR-0147 gave the C shell `export`/`unset` and child processes an environment,
but the shell parser still treated `$NAME` literally. A shell that can set
variables but cannot expand them is not useful for normal command lines.

## Decision

- Add a single expansion pass over the input line before pipeline, redirection
  and command parsing:
  - `$NAME`, where a name starts with `_` or an ASCII letter and continues with
    `_`, ASCII letters or digits;
  - `${NAME}` for the braced form.
- Look up the name in the current environment with `getenv`; an unset variable
  expands to the empty string. `$` not followed by a valid form is copied
  literally.
- The input line remains 128 bytes; the expanded line has a 512-byte buffer.
  Malformed braces, invalid names in `${...}` or overflow makes the command
  fail with `capax-sh: expansion`.
- Expansion happens once, before the existing parser: command names, arguments,
  redirection paths and pipeline stages all see the expanded text. The
  environment value itself is not recursively re-expanded.

## Evidence

`make posix-shell-smoke-arm64` now also covers:

- `export CAPAX_ENV=second-env`, then `echo $CAPAX_ENV` and `echo ${CAPAX_ENV}`
  (both print `second-env`);
- after `unset CAPAX_ENV`, `echo empty-$CAPAX_ENV` prints `empty-`.

Existing environment propagation tests (direct `printenv`, redirected
`printenv`, pipeline and missing-variable behavior) remain green.

## Limits

- No quoting (`'...'`, `"..."`), backslash escaping or field splitting rules;
  a value containing spaces is split by the existing parser and quotes are
  treated as ordinary characters.
- No `$?`, `$$`, positional parameters, parameter expansion operators
  (`${VAR:-default}`), command substitution or arithmetic expansion.
- Expansion is one pass and is not recursively applied to expanded values.
- Because expansion happens before parsing, shell metacharacters inside an
  environment value are reparsed as shell syntax; without quoting/escaping they
  cannot be passed literally.
- No assignment-prefix syntax (`NAME=value command`), `export NAME` without
  `=`, scripts, functions or subshells.

## Later change

ADR-0149 adds quote-aware tokenization and backslash escaping, so quoting protects
metacharacters and unquoted expansion values are no longer reparsed as syntax.
