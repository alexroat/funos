# ADR-0172: shell `elif` branches and control-flow status

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0161, ADR-0162, ADR-0163, ADR-0169

## Context

The shell supported only one `if ... then ... [else ...] fi` branch. Scripts
also observed stale `$?` after an `if`/`while`/`for`/`until` block because the
global last-status value was only updated by simple commands and conditions,
not by the final control-block result.

## Decision

- Replace the single-`else` `if` scanner with a branch list:
  - initial `if COND` plus following `then`;
  - zero or more top-level `elif COND` plus following `then`;
  - optional top-level `else`;
  - matching `fi`, while tracking nested if/while/for/until depth;
  - up to 8 branches per `if`.
- Execute branches in order and stop after the first condition with status 0,
  running its `then` remainder/body; if none match, run the `else` remainder/
  body if present. Break/continue/return/exit flags propagate immediately.
- A no-match `if` without `else` yields status 0. Condition/body statuses are
  preserved.
- Update `shell_last_status` from the final result of `if`, `while`, `for`,
  `until`, and command lists, so `$?` after a control block is correct.
- Tests cover a first-true `elif`, multiple `elif`, `else`, no-match status 0,
  a false body status 1, nested `elif`, standalone `if` status, and a
  multi-line `/elif-multi.sh` block.

## Evidence

The full shell smoke passed with all new markers and the previous control tests;
runtime was about 101 s standalone under TCG. CI passed with **314.89 s, 159
smoke OK, 0 warnings and 107 host tests**; image sizes are recorded in
`docs/status.md` and `docs/metrics.md`.

## Limits

- At most 8 `elif`/`if` branches in one `if`.
- Each `then` must be its own raw segment (`if/elif COND; then ...`), as before.
- Nested `elif` branches are supported only inside a nested `if` block via its
  own scanner; `else if` remains a nested `if` form.
- No `case`, `until`/`while` `else`, `elif` outside an `if`, or `[[ ... ]]`.
- Control status updates apply to completed blocks; syntax-error paths and
  signals retain their historical best-effort status.
