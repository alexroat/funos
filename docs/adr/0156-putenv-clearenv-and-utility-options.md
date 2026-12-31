# ADR-0156: `putenv`/`clearenv` and utility option polish

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147, ADR-0153

## Context

The environment API had getenv/setenv/unsetenv/environ but not the common
`putenv` and `clearenv` calls. `printenv` only accepted one name, there was no
`env` utility, `cat` accepted only one file and `echo` had no `-n`.

## Decision

- libc:
  - `putenv(char *string)` validates `NAME=value`, replaces an existing
    pointer or adds the caller-owned string (no copy);
  - `clearenv()` clears the environment pointer array.
- Shell test builtin `putenvtest` checks `putenv`, `getenv`, `clearenv` and a
  missing lookup, then prints `capax-putenv: ok`. It runs at the end of the
  shell smoke, after all tests that need the environment.
- `u`:
  - `env` prints all `NAME=value` entries;
  - `printenv` with no arguments prints all entries, and with arguments prints
    each requested value (absent entries return failure);
  - `cat` accepts multiple files and concatenates them (stdin when no file);
  - `echo -n` suppresses the trailing newline.
- Shell help lists the new builtin/utility.

## Evidence

`make posix-shell-smoke-arm64` now covers:

- `env | grep CAPAX_ENV` -> `CAPAX_ENV=second-env`;
- `printenv | grep QUOTED` -> `QUOTED=two words`;
- `cat /lines.txt /lines2.txt` (six lines; later counted via `wc` for
  interleaving resilience).
- `echo -n nonl > /nonl.txt` + `wc` -> `0 1 4`;
- `putenvtest` -> `capax-putenv: ok`.

## Limits

- `putenv` stores the caller's pointer; the caller must keep it valid.
- No `clearenv` restoration of defaults, no `setenv` reloading of arena state.
- `env` only prints; it does not run a command with modified variables.
- `cat` has no options; `printenv` supports names only; `echo` supports only
  `-n` (no escape processing).
