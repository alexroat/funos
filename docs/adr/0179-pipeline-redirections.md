# ADR-0179: per-stage pipeline redirections

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0108, ADR-0112, ADR-0149, ADR-0178

## Context

Shell pipelines ran up to four external utility stages by wiring each stage's
stdout/stdin to pipes. Redirection on a pipeline (`sort < in | tr ... > out`)
was not parsed by the pipeline path, so the shell errored or passed `>` as an
argument. This is a common Unix shell construct and was exposed by the visual
demo.

## Decision

- Parse each pipeline stage for `>`, `>>` and `<` before building its utility
  argument stream; decode redirection paths and reject an empty command.
- Pass each stage's output path/append flag and input path to
  `spawn_pipeline_child`.
- In the child, keep normal pipe wiring for intermediate stages, then apply
  explicit `<`/`>`/`>>` with `open`/`dup2` (explicit redirection overrides the
  pipe wiring for that stage). The parent still waits for all children and
  reports failure if any stage fails.
- Tests cover final-stage `>`, first-stage `<`, three-stage pipelines and
  append semantics; the visual demo uses
  `sort /names | tr a-z A-Z > /upper`.

## Evidence

The new shell smoke tests pass and the `unix-demo` target renders the expected
output file. CI passed with **328.70 s, 159 smoke OK, 0 warnings and 107 host
tests**; image metrics are in `docs/status.md` and `docs/metrics.md`.

## Limits

- One input and one output redirection per stage; stderr/`2>` and here-docs are
  not supported.
- Pipelines still run external `u` utilities only (no builtins, functions or
  control structures in a pipeline).
- Non-final stage output/first stage input explicit redirections are accepted
  but can reduce the data sent through the pipe; POSIX-style per-command
  redirection ordering beyond `<`/`>`/`>>` is not modelled.
