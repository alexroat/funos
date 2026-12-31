# ADR-0160: shell command lists (`;`, `&&`, `||`) and `test`/`[`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0148, ADR-0149, ADR-0152, ADR-0153

## Context

The shell executed one line as one command (or pipeline). Scripts and
interactive use could not chain commands, short-circuit, or test conditions,
which blocks any useful `if`/`while` implementation.

## Decision

- Run command-list splitting **after** variable expansion, on the protected
  internal representation:
  - unquoted `;`, `&&`, `||` become separators/operators;
  - `;` always continues;
  - `&&` runs the next segment only when the previous status is zero;
  - `||` runs the next segment only when the previous status is non-zero;
  - a single `|` remains a pipeline stage and is handled by the existing
    pipeline path;
  - up to 16 segments per line.
- Add `;` and `&` to the syntax-character set so quoted, backslash-escaped and
  variable-produced values remain literal and are not split.
- Treat `#` after `;`/`&` as a comment boundary in the expansion pass.
- Add a multicall `test`/`[` utility:
  - unary `-e`, `-f`, `-d`, `-r`, `-w`, `-z`, `-n`;
  - string `=`, `!=`; integer `-eq`, `-ne`, `-lt`, `-le`, `-gt`, `-ge`;
  - `!` negation, one-string truth test, and `[ ... ]` closing-bracket
    requirement;
  - no output; returns 0/1 (2 for malformed forms).
- `execute_text` now expands and calls the list executor; `source`, interactive
  lines, `sh FILE` and `sh -c` all gain the behavior.
- `tools/qemu.py` gains `--strip-task-exit`; the shell smoke uses it so
  asynchronous `capax: task exit code=N` lines are ignored during script
  matching without hiding user output. Other targets keep raw matching because
  several tests assert those exit messages.

## Evidence

Shell smoke covers:

- `test -d /dev && echo test-ok` and `[ -d /dev ] && echo bracket-ok`;
- `false || echo or-ok` and `true && echo and-ok`;
- `false && echo skip-and` and `true || echo skip-or` (no output, prompt
  returned);
- `false; echo semicolon-ok`;
- `echo "semi;colon"` and `echo a\;b` (literal semicolons);
- `cat /lines.txt /lines2.txt | wc` -> `6 6 12` (multi-file input counted
  after an asynchronous exit message exposed the need for the runner option).

## Limits

- No `if`/`then`/`else`/`fi`, `while`, `for`, functions, subshells, command
  substitution, background `&`, or multi-line block parsing yet.
- Splitting is line-local; a script file still executes each line separately.
- The `test` utility lacks `-a`/`-o`, `[[ ]]`, regex, numeric signs/overflow
  handling, and permission details (there is no permission model).
- Only 16 command-list segments; pipelines remain capped at four stages.

## Later change

ADR-0164 changes `--strip-task-exit` to same-length blanking so script
offsets stay stable while ignoring asynchronous task-exit lines.
