# ADR-0173: `printf`, `set --`, and `$*`/`$@`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0167, ADR-0168, ADR-0171

## Context

The base utilities had no `printf`, which scripts commonly use for formatted
and escape-aware output. Positional parameters could only be set by `sh FILE` /
`sh -c`, and there was no way to expand all positionals as a list, which made
`set --`-style scripts and function argument forwarding impossible.

## Decision

- Add `u printf`:
  - format escapes (`\\`, `\a`, `\b`, `\f`, `\n`, `\r`, `\t`, `\v`, octal and
    `\xHH` bytes) and `%b` argument escape processing;
  - conversions `%s`, `%b`, `%c`, `%d`/`%i`, `%u`, `%o`, `%x`/`%X`, `%%`;
  - flags `-`, `+`, space, `#`, `0`, width and precision, and ignored C length
    modifiers;
  - decimal, `0x`/octal and character-constant numeric arguments; missing
    numeric/string arguments use `0`/empty;
  - format reuse while arguments remain after a pass containing an
    argument-consuming conversion;
  - a 1024-byte output buffer flushed at completion so one invocation does not
    emit a syscall per literal character.
- Add shell `set`:
  - `set -- ARG...` sets positional parameters; `set ARG...` also works;
  - `set --` clears them; `set` with no arguments is a no-op;
  - unsupported leading `-option` (before `--`) errors;
  - at most 16 positionals, values truncated at 95 bytes, quoted values kept.
- Add `$*`/`$@` and `${*}`/`${@}` expansion:
  - unquoted: values are syntax-protected but split on spaces between and
    inside positionals;
  - quoted `"$*"`: one argument with spaces;
  - quoted `"$@"`: one argument per positional with internal spaces preserved
    (separators are emitted unescaped).
- Tests cover `set --`, shift with positionals, clearing, quoted values,
  `echoargs` with quoted/unquoted `$*`/`$@`, printf conversions, flags,
  precision, `0x` input, `%b`, format reuse, and multi-line output to files.

## Evidence

The full shell smoke passed with all new set/positional/printf markers at
about 114 s under TCG. CI passed with **324.09 s, 159 smoke OK, 0 warnings and
107 host tests**; image sizes are recorded in `docs/status.md` and
`docs/metrics.md`.

## Limits

- `printf` has no floating-point conversions (`%f`/`%e`/`%g`), `*` width/precision,
  locale handling, `%q`, or overflow-checked integers; numeric parsing accepts
  the documented bases only and `%b` escape output uses a 512-byte internal
  buffer.
- `set` has no variable listing or option setting; `set -x`/`-e` are rejected.
- No `IFS`; empty positional values and `"$@"` with zero parameters can lose
  argument-boundary edge cases. `$@`/`$*` are expanded with spaces, not a
  configurable delimiter.
- `printf` format reuse stops after a pass with no argument-consuming
  conversion; extra arguments are then ignored.
