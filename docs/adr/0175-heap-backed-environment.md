# ADR-0175: heap-backed environment storage with ownership

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0147, ADR-0172, ADR-0173, ADR-0174

## Context

The libc environment used a fixed 1 KiB arena plus a 33-pointer `environ`
array. `setenv` updates allocated a new string without freeing the old one, and
`unsetenv`/`clearenv` only removed pointers. Shell loop assignments, temporary
command-prefix restoration and ordinary `export` eventually exhausted the arena
and returned `ENOMEM`, despite there being only a few live variables.

## Decision

- Keep the startup environment pointers (which point into the startup
  `argument_storage`) and `putenv` strings as caller-owned, non-freeable entries.
- Add a parallel `environment_owned[33]` bit per `environ` slot.
- `setenv` allocates the full `NAME=value` string with `malloc`; replacing an
  owned entry frees the previous string only after the new allocation succeeds.
  `putenv` replaces the pointer without taking ownership.
- `unsetenv` frees each removed owned string and shifts both pointers and
  ownership bits; `clearenv` frees all owned entries before clearing the array.
- Preserve the existing 32-entry limit and `environ` capacity.
- Add an `envstress` shell test builtin that updates one 120-byte variable 200
  times and checks `getenv`, then unsets it; extend `putenvtest` to call
  `clearenv` with both caller-owned and owned entries.

## Evidence

`envstress` passes (the old fixed arena would fail after roughly eight updates
of a 120-byte value), `putenvtest` passes, and the full shell smoke remains
green. CI passed with **365.30 s, 159 smoke OK, 0 warnings and 107 host tests**;
image sizes are recorded in `docs/status.md` and `docs/metrics.md`.

## Limits

- Environment operations are not thread-safe and take no lock; existing
  per-process environment use is single-threaded.
- The array remains limited to 32 entries; entry contents are now limited only
  by malloc/available memory.
- Ownership is tracked only for entries created by `setenv`; direct writes to
  `environ`, duplicated pointers, or caller mutation of `putenv` strings can
  violate ownership assumptions.
- Startup environment strings remain in `argument_storage`; there is no custom
  `execve` environment-vector support beyond the startup/exec payload.
