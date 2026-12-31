# ADR-0162: multi-line shell control blocks

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0160, ADR-0161

## Context

ADR-0161 added single-line `if`/`while`, but shell scripts are normally
written with one command per line. Line-by-line execution also meant comments
could not be handled as part of a block.

## Decision

- Add `shell_control_depth`, a raw-text scanner that counts `if`/`while` openers
  and `fi`/`done` closers only at command-start positions, respecting single
  and double quotes, backslash escapes and `#` comments. It returns the current
  block depth.
- `shell_run_file` accumulates raw lines in a 4096-byte block buffer until the
  depth returns to zero, then executes the block; an unclosed block is an
  error.
- Interactive input uses the same accumulator and prints `> ` while a block is
  open; normal lines keep `capax-sh> `.
- `execute_text` is now line-aware:
  - split the input at newlines;
  - expand each line independently (so comments do not swallow following
    lines);
  - join non-empty expanded lines with `;`;
  - run the existing expanded command-list/control parser.
- Shell smoke timeout raised from 90 to 120 seconds for the larger block tests.

## Evidence

- A multi-line `if test -d /dev` / `then` / `# comment in block` /
  `echo multi-if-ok` / `fi` script prints `multi-if-ok`.
- A multi-line `while test -f /loopfile` / `do` / echo / rm / `done` script
  prints `multi-while-ok` and terminates after removing the file.
- Interactive input of `if true` / `then` / `echo interactive-multi-ok` / `fi`
  uses `> ` prompts and prints the marker.
- Existing single-line control, command-list and utility tests remain green.

## Limits

- No nested control parsing (the scanner counts nesting, but the executor does
  not recursively parse a nested `if`/`while`); no `elif`, `for`, functions,
  subshells or command substitution.
- Conditions remain one command/pipeline segment.
- Blocks are limited to 4096 raw bytes; a line to 511 bytes; execute_text's
  expanded form is limited to 4096 bytes.
- Quoted strings spanning lines and backslash-newline continuations are not
  supported (each line must expand independently).
- Expansion happens when the block starts, so variable assignments and `$?`
  changes made earlier inside the block do not affect later line expansions;
  loops re-execute already-expanded commands.
- Still no positional parameters, arithmetic, job control or input redirection
  for builtins beyond the existing generic path.

## Later change

ADR-0164 removes the block-start expansion limitation: each command is expanded at execution time.

## Later change

ADR-0168 adds positional parameters (`$0`..`$9`, `$#`), `shift`, and argument propagation into `sh FILE`/`sh -c`.
