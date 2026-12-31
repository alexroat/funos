# ADR-0166: shell `break`, `continue` and `until`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0161, ADR-0162, ADR-0163, ADR-0165

## Context

`while`/`for` loops (and their per-iteration expansion) had no way to stop or
skip body execution, and the shell lacked the while-inverse `until`.

## Decision

- Add `break` and `continue` builtins:
  - a global loop depth is incremented while executing a loop body;
  - break/continue outside a loop is an error (non-zero);
  - inside a loop they set request flags;
  - the range executor stops executing further body segments as soon as a flag
    is set, and `if`/`while`/`for`/`until` skip body ranges when a flag was set
    by a keyword-rest command;
  - the owning loop consumes a break (stops) or continue (next iteration);
    nested loops let the innermost loop consume the flags.
- Add `until CONDITION; do BODY; done` as control kind 6:
  - block-depth counting, type-stack scanning, short-circuit skip and nested
    matching treat it like a while loop;
  - its body runs while the condition is non-zero and stops when it is zero,
    with the same break/continue handling.
- `do CMD` remains normalized into a bare `do` plus a body segment.
- Tests use files/`wc`/`grep` for stable output:
  - break over `a b c` writes only `break-a`, `break-b` (`2 2 16`);
  - continue over `a b c` writes only `cont-a`, `cont-c` (`2 2 14`);
  - `until test -f /until.txt` runs one iteration (echo + touch), then stops.

## Evidence

The shell smoke passes all three cases plus the previous 159 smoke tests; full
CI is green.

## Limits

- No numeric `break N`/`continue N`; no `return`, functions or source-level
  trap.
- Flags are process-global shell state; no job/subshell isolation.
- Loop depth only counts for/while/until bodies, not condition evaluation.
- No `select`; no formula/arithmetic loop termination beyond commands/files.
