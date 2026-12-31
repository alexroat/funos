# ADR-0171: shell function-call redirection, `eval`, and restorable stdio

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0107, ADR-0123, ADR-0169, ADR-0170

## Context

Functions and `eval` need to apply stdin/stdout redirection without losing the
shell's previous streams. The process server's default stdin/stdout are
implicit (`STDIO_FD[fd] == 0`): `dup(0)`/`dup(1)` returned `EBADF`, and a
replacement stdio slot was an alias rather than an owned reference. That made
close/restore unsafe and, for stdin, changed the default line-buffered console
path to one-byte reads if an explicit console fd was restored.

## Decision

- Shell function calls now accept `<`/`>`/`>>` redirection. A shared helper
  saves stdin/stdout, applies the redirection with `dup2`, executes the
  function body, and restores the streams afterwards:
  - implicit default stdio is restored with a new `capax_stdio_reset` call;
  - explicit stdio is saved with `dup` and restored with `dup2`;
  - nested function/eval redirection restores in stack order.
- Add an `eval` builtin: decode its arguments, join them with spaces, execute
  the resulting command text in the current shell, and return the final status.
  Its own redirection uses the same save/restore helper.
- POSIX service stdio ownership:
  - `dup_source` synthesizes a console special fd when duplicating an implicit
    default 0/1/2;
  - `dup2` to 0/1/2 allocates a private owned app-fd entry, closes the previous
    stdio entry, and returns the new stdio app fd in the reply;
  - libc updates its cached `posix_stdio_fd` from that reply, so closing the
    source fd cannot leave the cache or stdio dangling;
  - `MSG_POSIX_STDIO_RESET` releases the stdio entry and restores implicit
    default stdio.
- Tests cover function output redirection and `$?`, function stdin+stdout
  redirection (`showin < /funcin.txt > /showin.out`), `eval` of plain commands,
  lists, `if`, failing status, function calls and a directly redirected eval.

## Evidence

The full shell smoke passed with `out-beta`, `input-data`, `eval-ok`,
`eval-one`, `eval-two`, `eval-if`, `hello-gamma` and `eval-redir`, at about
101 s under TCG. CI passed with **316.41 s, 159 smoke OK, 0 warnings and 107
host tests**; image sizes are recorded in `docs/status.md` and
`docs/metrics.md`.

## Limits

- Function calls and `eval` can redirect stdin/stdout; other builtins still do
  not apply a direct redirect, and stderr redirection is not implemented.
- Function calls are still not accepted as pipeline stages.
- `eval` command text is limited to 1023 bytes, reparses the joined arguments,
  and has no command substitution/arithmetic extension.
- Only default stdio is reset; an explicitly opened `/dev/console` keeps its
  special-fd semantics. `dup2` to 0/1/2 consumes one of the 16 app-fd slots and
  returns that owned stdio fd; each active redirect frame saves one descriptor
  per redirected stream.
- The service replies with the stdio app fd in `MSG_POSIX_DONE` word 1; older
  clients that only read word 0 remain compatible.
