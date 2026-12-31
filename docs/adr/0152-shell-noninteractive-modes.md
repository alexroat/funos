# ADR-0152: non-interactive shell modes (`sh FILE`, `sh -c`)

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0150

## Context

ADR-0150 added `source`/`.` for a shell that was already running, but the C shell
still ignored argv and had no way to act as `sh FILE` or `sh -c STRING`. Script
files could not be started as a separate shell process.

## Decision

- Factor script execution into `shell_run_file(path, label)`:
  - opens with stdio;
  - runs each non-empty line through `execute_text`;
  - returns the last status and stops when `exit` sets `shell_exit_requested`.
- `source`/`.` now call the helper; the file path is decoded/trimmed first.
- Change the C shell entry point to `main(int argc, char **argv)`:
  - `argc >= 2` and `argv[1] == "-c"` runs `execute_text(argv[2])` and returns
    its status (2 if the string is missing);
  - `argc >= 2` otherwise runs `shell_run_file(argv[1], "sh")`;
  - no argv starts the normal interactive prompt.
- Non-interactive modes print no `capax-sh: ready` or prompt.
- C startup already passes argv for images launched from the C shell; `run sh
  FILE` and `run sh -c STRING` therefore work, including environment propagation.

## Evidence

The shell smoke now creates `/script.sh` with `save`, then:

- `run sh /script.sh > /sh.out`, `cat /sh.out` -> `script-ok`;
- `run sh -c "echo sh-c-ok" > /sh.out`, `cat /sh.out` -> `sh-c-ok`;
- the sourcing tests and `$?` remain green.

## Limits

- No shebang handling and no direct kernel execution of script files; scripts
  are started by the shell (`run sh FILE` / `sh FILE` when a caller provides
  argv).
- `-c` ignores arguments after the command string; positional parameters and
  `$0` are not implemented.
- No `sh -s`, stdin script mode, control flow, comments, functions or line
  continuation.
