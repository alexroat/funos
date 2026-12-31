# ADR-0165: shell `for` loops

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0160, ADR-0162, ADR-0163, ADR-0164

## Context

After per-command expansion (ADR-0164), a `for NAME in WORDS; do BODY; done`
could be implemented with real per-iteration body expansion. The shell also
needed nested-loop scanning to match the existing if/while type stack.

## Decision

- Add `for` as control kind 5 with `done` as its closer:
  - `shell_control_depth` counts `for` openers and terminates multi-line block
    accumulation at the matching `done`;
  - `shell_scan_if`, `shell_scan_while` and `shell_scan_for` share a stack of
    `i`/`w`/`f` entries; `done` closes while/for, `fi` closes if;
  - `shell_execute_range` detects `for`, executes it, and scans it without
    execution when a preceding `&&`/`||` short-circuits.
- Header parsing (`for NAME in WORDS`):
  - the first raw word is the variable name;
  - the next word must be `in` (or be absent, which means an empty list since
    there are no positional parameters);
  - the remaining raw text is the word list, capped at 1024 bytes.
- Word tokenization respects single/double quotes and backslashes:
  - each raw token is expanded and decoded to one value (no IFS field
    splitting; a variable containing spaces yields one loop value);
  - the variable is set with `setenv` before each iteration;
  - body commands are re-expanded per iteration through
    `shell_execute_simple`.
- `do CMD` is still normalized into a bare `do` plus a body segment; nested
  `for`, `if` and `while` blocks are supported by the recursive range executor.
- Tests use files plus `wc`/`grep` to avoid fragile multi-line console output:
  - simple list produces 3 lines/18 bytes and contains `for-c`;
  - nested `for` produces 4 lines/12 bytes and contains `b2`;
  - quoted `"a b"` is one value and appears as `[a b]`.
- Shell smoke timeout raised from 120 to 180 seconds for the additional cases.

## Evidence

`make posix-shell-smoke-arm64` passes with the three `for` cases and all prior
shell tests; full CI is green.

## Limits

- No positional parameters; `for NAME; do` therefore iterates an empty list
  rather than `"$@"`.
- No IFS/field splitting, globbing, command substitution or arithmetic.
- No `break`/`continue`; loops must terminate through conditions/files.
- Header/word-list buffer 1024 bytes; body still subject to the 4096-byte
  block, 32-segment and 2048-byte single-command expansion caps.
- No `for ((...))` arithmetic form or `select`.

## Later change

ADR-0166 adds break/continue (and until) with innermost-loop consumption.

## Later change

ADR-0168 adds positional parameters (`$0`..`$9`, `$#`), `shift`, and argument propagation into `sh FILE`/`sh -c`.
