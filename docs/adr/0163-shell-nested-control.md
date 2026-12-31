# ADR-0163: nested shell control blocks

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0160, ADR-0161, ADR-0162

## Context

The single-line/multi-line `if`/`while` implementation was flat: outer scans
stopped at the first `fi`/`done`, bodies used an executor that did not detect
nested control, and a command after `then`/`else`/`do` on the same segment
(`then if ...`, `else if ...`) was executed as a plain command.

## Decision

- Normalize each expanded segment before parsing:
  - `then CMD`, `else CMD` and `do CMD` are split into a bare keyword segment
    and a following command/control segment, preserving the original trailing
    operator and inserting `;` after the keyword;
  - this makes `then if ...` and `else if ...` ordinary nested blocks and fixes
    `then CMD` operator semantics.
- Raise `MAX_COMMAND_SEGMENTS` from 16 to 32 to absorb the split.
- Replace flat parsing with a recursive range executor:
  - scans for `if`/`while` openers and `fi`/`done` closers with a type stack,
    allowing nested blocks and ignoring `else` belonging to a nested `if`;
  - `shell_scan_if`/`shell_scan_while` validate matching and return body/end
    indices;
  - `shell_execute_range` recursively executes bodies and honors short-circuit
    operators; skipped nested blocks are scanned (not executed) with matching;
  - top-level command lists use the same range executor.
- Bodies can contain modules; condition remains one command/pipeline segment.
- Existing `then`/`else`/`do` trailing-command support remains, though the
  normalizer makes it an explicit body segment in practice.

## Evidence

Shell smoke now checks:

- `if true; then if false; then echo nested-bad; else echo nested-ok; fi; fi`
  -> `nested-ok`;
- `if false; then echo outer-bad; else if true; then echo outer-else-ok; fi; fi`
  -> `outer-else-ok`;
- `while test -f /nested-loop; do if true; then echo nested-while-ok; fi;
  rm /nested-loop; done` -> `nested-while-ok`.

The earlier flat single-line and multi-line tests remain green.

## Limits

- Expansion timing is still at block start: assignments and `$?` changes made
  earlier in a block do not affect later line expansions or loop conditions.
- Conditions remain one segment; no command-list condition.
- No `elif`, `for`, functions, subshells or command substitution.
- 32 command-list segments max; 4096-byte raw block/expanded caps.
- Only `if`/`while` are recognized as nested openers; `then`/`else`/`do`
  trailing commands are split but `fi`/`done` must be bare.
- No positional parameters, arithmetic, job control or multiline quoted
  strings/line continuations.

## Later change

ADR-0164 removes the block-start expansion limitation: each command and loop condition is expanded at execution time.

## Later change

ADR-0165 adds `for` loops to the nested control scanner.
