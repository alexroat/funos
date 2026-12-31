# ADR-0147: environment APIs, startup env propagation and shell export

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0083, ADR-0087

## Context

The C runtime had no `environ`, `getenv`, `setenv` or `unsetenv`; child images
received only argv through the startup capability. POSIX applications and the
C shell therefore had no environment. The startup endpoint is filled *before*
exec/spawn, so it can hold at most 8 messages (seven 52-byte chunks plus
`MSG_ARGV_END`); simply sending a separate env message stream would exceed the
queue and deadlock before the new image exists.

## Decision

### Startup stream

- `capax_setup_argv` now builds an extended payload:
  - bytes 0-3: magic `CXA1`
  - bytes 4-7: little-endian argv byte length
  - argv bytes (NUL-separated strings)
  - environment bytes (NUL-separated `NAME=value` strings)
- The total payload still fits in 7 * 52 = 364 bytes, preserving the existing
  7-chunk + `MSG_ARGV_END` queue invariant.
- `read_arguments` detects `CXA1`; otherwise it keeps parsing the previous
  argv-only format. It fills `argument_pointers` and `environment_pointers`.
- Environment is serialized automatically from the current `environ` by every
  `capax_setup_argv` call, so spawn, execv, redirection and pipelines all pass
  the environment without a kernel ABI change.

### libc

- Added `extern char **environ`, `getenv`, `setenv` and `unsetenv` in
  `<stdlib.h>`.
- Initial environment strings point into the startup buffer. `setenv` copies
  newly allocated strings into a 1 KiB static arena and supports overwrite and
  late addition; `unsetenv` compacts the pointer array.
- Validation: empty name, `=` in name, too many variables or arena exhaustion
  return the appropriate POSIX error.

### Shell and utilities

- The C shell gained `export NAME=VALUE` and `unset NAME` builtins. Both modify
  the shell's environment; child commands inherit it through `capax_setup_argv`.
- `u` gained `printenv NAME`.
- Shell help lists the new builtins and utility.

## Evidence

`make posix-shell-smoke-arm64` now covers:

- `export CAPAX_ENV=hello-env`, overwrite with `second-env`;
- direct external `printenv` (spawn path);
- `printenv CAPAX_ENV > /env.out` plus `cat` (fork + execv redirection path);
- `printenv CAPAX_ENV | cat` (fork + execv pipeline path);
- `unset CAPAX_ENV` and a missing-variable `printenv` (no output, exit 1).

The C shell smoke also exercises `run hello`, `exectest`, `forktest` and the
other existing argv users with the new startup format.

CI remains the full TCG correctness gate; see `docs/status.md`.

## Limits

- The combined argv+environment startup blob is limited to 364 bytes.
- Shell variable expansion (`$NAME`/`${NAME}`), quoting, assignment syntax,
  scripts and `export NAME` without `=` are not implemented; export requires
  `NAME=VALUE`.
- No `putenv`, `clearenv`, default environment (`PATH`, `HOME`, `TERM`) or
  saved/initial environment from the launcher; the shell starts empty unless
  variables are set.
- No locale or wide-character environment handling.
