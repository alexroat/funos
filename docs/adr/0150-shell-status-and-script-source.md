# ADR-0150: shell exit status, `$?` and `source` scripts

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147, ADR-0148, ADR-0149

## Context

The shell could run one interactive line but had no `$?` and no way to execute a
file of commands. `run_external` discarded child status, and command execution
was embedded in `main`, making reuse for script lines awkward.

## Decision

- Track `shell_last_status`. Builtins return 0/1; external commands return the
  native wait status masked to 8 bits; pipelines currently map success/failure
  to 0/1. Empty input preserves the previous status.
- Expand `$?` and `${?}` in the quote-aware expansion pass before `$NAME`.
- Split execution from the interactive reader:
  - `execute_line` handles redirection, pipelines, builtins and external
    commands for one expanded line and updates the status;
  - `execute_text` expands one input line and calls it;
  - `main` now only prompts, reads input and calls `execute_text`.
- Add the `source FILE` (and `. FILE`) builtin. It opens the file with stdio,
  runs each line through `execute_text`, shares cwd/environment/fds with the
  caller, stops if `exit` was requested, and returns the last command status.
- `exit` sets `shell_exit_requested`; the main loop unwinds after `source`
  completes.
- Help now lists `source` and `.`.

## Evidence

`make posix-shell-smoke-arm64` adds:

- `printenv CAPAX_MISSING` -> `$?` expands to `1`;
- `printenv CAPAX_ENV` -> `$?` expands to `0`;
- `save /script.sh "echo script-ok"`, then `source /script.sh` prints
  `script-ok`, and `$?` is `0`.

The existing argv, environment, quoting, rename and filesystem tests remain
green.

## Limits

- Scripts are executed as shell input via `source`/`.`; there is no shebang,
  kernel exec of script files or `sh FILE` argument handling.
- No `if`/`while`/`for`/`case`, functions, subshells, command substitution,
  comments, line continuation, positional parameters or `$0`.
- `$?` for a pipeline is success/failure, not the last stage's exit status.
- `run` returns 0/1 rather than the child's full exit status.

## Later change

ADR-0152 adds non-interactive `sh FILE` and `sh -c` entry modes and factors
the script loop into a shared helper.
