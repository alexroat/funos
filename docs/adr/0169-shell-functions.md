# ADR-0169: shell functions and `return`

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0163, ADR-0164, ADR-0165, ADR-0168

## Context

The shell had control flow, positional parameters and `shift`, but no reusable
commands. Scripts could not define `name() { ...; }` functions, call them with
arguments, or return early with a status.

## Decision

- Function definitions are recognised while a command range executes:
  - a segment of the form `NAME () {` / `NAME() {` (optional spaces);
  - the body is the remainder of the header segment plus all following segments
    up to a standalone `}` segment;
  - separators (`;`, `&&`, `||`) are preserved when reconstructing the raw body;
  - the function table stores up to 8 definitions, each with a 31-byte name and
    a 2048-byte body; redefinition replaces the body.
- Multi-line block accumulation also tracks standalone `{`/`}` tokens so
  `name() {` followed by body lines is collected before parsing.
- A function call is resolved after `help`/`exit` handling and before builtins
  and external utilities. Its expanded argument list is decoded into the
  positional slots (up to 16, 95 bytes each); the previous positional set is
  saved and restored around the call, and `$0` is unchanged.
- Function bodies execute in the current shell process, so exports and other
  shell state are shared; the call status is the last command `$?` or the value
  supplied to `return`.
- `return [N]` is a builtin valid only while a function is executing. With no
  operand it uses `shell_last_status`; with a numeric operand it returns that
  low 8-bit status. A return flag stops the current range and all enclosing
  loops and is consumed by the function-call wrapper.
- Tests cover a single-line `hello() { echo hello-$1; return 7; }` definition,
  a call with arguments and `$#`, `return` status propagation, and a multi-line
  `/func.sh` (`greet() { ...; }`, call `greet beta`, `echo result=$?`).

## Evidence

The shell smoke passed with `hello-alpha`, `args-one-two-2`, `greet-beta` and
`result=3`; the full CI passed with **395.84 s, 159 smoke OK, 0 warnings and
107 host tests**. The shell smoke runtime is about 94 s under TCG, below its
300 s timeout.

## Limits

- No `function NAME` keyword, nested function definitions, exported functions,
  `local` variables or `typeset`; definitions are executed as commands.
- No redirection on a function call (the wrapper rejects it; redirection inside
  the body still works), and no function calls in shell pipelines.
- The first standalone `}` closes the body; nested braces are not supported.
  Multi-line accumulation requires a standalone `{` token (e.g. `name() {`);
  one-line bodies need `; }` before the closing brace.
- No `$@`/`$*`, `set --` or multi-digit positional expansion; calls are limited
  to 16 arguments and truncate values at 95 bytes.
- No recursion limit check; recursion is bounded by the shell stack. Redefining
  a function while it is executing takes effect for later calls.
