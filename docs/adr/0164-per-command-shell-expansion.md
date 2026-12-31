# ADR-0164: per-command shell expansion

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0148, ADR-0160, ADR-0162, ADR-0163

## Context

ADR-0162 expanded an entire multi-line block before execution and joined the
expanded lines. That made `$?` and variable assignments inside blocks invisible
to later lines and loop conditions: commands were re-executed already expanded.

## Decision

- Introduce `shell_split_raw`, a raw command-list splitter:
  - splits unquoted newline, `;`, `&&`, `||`; leaves single `|` for the existing
    pipeline executor;
  - tracks quotes and backslash escapes;
  - removes `#` comments at word starts while respecting newlines;
  - emits raw segments and operators (no expansion markers).
- The control parser now operates on raw segments:
  - `shell_execute_simple` expands one raw segment when it is executed, then
    calls the existing `execute_line`;
  - conditions, `then`/`else`/`do` commands and nested bodies use this simple
    executor;
  - `while` re-expands its condition and body on every iteration.
- `execute_text` copies input into a 4096-byte raw buffer and calls
  `execute_raw_list`; the old whole-block expand/join path is removed.
- Keyword recognition now happens before expansion, as in POSIX shell lexical
  rules (a quoted or variable-produced `if` is not a keyword).
- Shell smoke adds timing checks: `if true; then false; echo $?; fi` prints
  `1`; a variable set inside an if body is visible to the following echo; a
  while condition changes after the body and the loop terminates.

## Runner note

`tools/qemu.py --strip-task-exit` used to delete task-exit lines from the
match text, which could shift the running `script_offset` when a partial line
completed. It now replaces matching text with same-length spaces so offsets
stay stable; this eliminated intermittent shell-smoke timeouts after `saved`
and `second-env`.

## Evidence

The complete shell smoke (single/multi-line and nested control, command lists,
pipelines, quoting, environment, utilities, threads, networking, and the new
timing checks) passes; `capax-shell: ok` paths are unchanged.

## Limits

- Conditions remain one segment; no `for`, `elif`, functions, subshells or
  command substitution.
- Keyword handling is raw-first, so a command name assembled by expansion is
  not treated as a control keyword; this matches POSIX but differs from the
  previous internal behavior.
- The raw splitter does not implement backslash-newline continuation; multiline
  quoted strings are only partially handled (quotes are tracked but each simple
  command still expands as one text).
- 32 segments, 4096-byte raw/expanded text and 2048-byte single-command
  expansion caps; 4096-byte file block cap.
- No positional parameters, arithmetic or job control.

## Later change

ADR-0165 adds `for`/`in` loops on top of per-command expansion.

## Later change

ADR-0168 adds positional parameters (`$0`..`$9`, `$#`), `shift`, and argument propagation into `sh FILE`/`sh -c`.
