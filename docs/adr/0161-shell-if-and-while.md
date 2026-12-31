# ADR-0161: single-line `if` and `while` control flow

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0148, ADR-0160

## Context

ADR-0160 supplied command lists and `test`/`[`, but scripts still had no
conditional or looping construct. The shell parser was line-oriented and
command-list splitting was already in place.

## Decision

Parse `if` and `while` over the same expanded command-list segments:

- `if CONDITION; then BODY; [else BODY;] fi`;
- `while CONDITION; do BODY; done`;
- `then`, `else`, `do` may be bare or carry a following command
  (`then echo ok`, `else echo no`, `do echo loop`);
- `fi` and `done` must be bare keyword segments;
- bodies are sequences of segments executed with `;`/`&&`/`||` semantics by
  the existing range executor;
- a condition is one segment (a simple command or pipeline);
- `if` with a true condition and no executed body/else yields status 0; while
  returns the last body status (or 0 when no body ran);
- the top-level list executor detects control segments and skips an entire
  block without executing it when a preceding `&&`/`||` short-circuits.

The behavior is available on interactive lines, `source`, `sh FILE` and
`sh -c` when written on one line.

## Evidence

Shell smoke now checks:

- `if true; then echo if-ok; fi` -> `if-ok`;
- `if false; then echo if-bad; else echo else-ok; fi` -> `else-ok`;
- `if test -d /dev; then echo if-test-ok; fi` -> `if-test-ok`;
- `while false; do echo while-bad; done` (no output);
- `while test -f /while.txt; do echo while-ok; rm /while.txt; done` -> one
  `while-ok` after creating `/while.txt` with `seq`.

## Limits

- No multi-line block accumulation: `if`/`while` must be entirely on one line.
- No nesting (an `if`/`while` inside a body is not parsed recursively), no
  `elif`, no `for`, no functions, subshells, command substitution or
  background jobs.
- Conditions are one segment; `;`/`&&`/`||` inside a condition are not part of
  the parser's condition. Commands after `then`/`else`/`do` share that segment
  and do not carry its trailing operator into the body.
- `fi`/`done` cannot carry trailing commands; use a following `;` segment.
- No arithmetic, positional parameters, or `$0`; loops must terminate through
  external state such as files or exit statuses.

## Later change

ADR-0165/0166 add for loops and until; ADR-0164 moved expansion to execution time.
