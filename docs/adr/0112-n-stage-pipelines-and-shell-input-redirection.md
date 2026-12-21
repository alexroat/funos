# ADR-0112: N-stage shell pipelines, stdin redirection and endpoint capacity

- Status: Implemented
- Date: 2026-12-21
- Related: ADR-0107, ADR-0108, ADR-0111

## Context

The shell supported only a two-stage pipeline and stdout file redirection.
A usable Unix shell needs chained pipelines and stdin redirection. A 3-stage
pipeline also exposed a kernel resource ceiling: the global endpoint table
had 16 entries, so creating the argv endpoint for the third concurrent exec
failed with `OutOfMemory`.

## Decision

- Shell pipelines now support up to four external utility stages:
  - parse `|` segments, create `stages - 1` pipes, fork one POSIX child per
    stage, connect stdin/stdout with `dup2`, close unused pipe ends and wait
    for all children;
  - parent keeps all pipe descriptors open until all children are forked,
    relying on the server's fork-time Client preclone, then closes them;
  - intermediate stages close both ends of unrelated pipes and the unused
    end of their own input/output pipes.
- Shell input redirection `cmd < path` is implemented for external utilities
  and `run` images: parent opens the file, child `dup2(input,0)`, and the
  mapping survives exec through the existing server stdio map.
- Kernel resource capacities raised because they are generic limits, not
  policy:
  - `MAX_ENDPOINTS` 16 -> 32 (endpoint_used remains a 32-bit mask);
  - `MAX_OBJECTS` 64 -> 128.
- No kernel mechanism or POSIX policy is added by the shell work.

## Current limits

- Pipelines are limited to four external `u` utilities; shell builtins and
  `run` images are not pipeline stages.
- Pipeline stages cannot combine with `<`/`>` redirection yet; parser is
  simple whitespace/`|`/`<`/`>` based without quoting or escaping.
- Input redirection is implemented for external/run commands; shell builtins
  still do not implement redirection.
- Combined input+output redirection follows the parser's simple ordering and
  is not a full POSIX grammar.
- Every pipeline child is a POSIX fork/exec; no process groups/job control.
- Endpoint/object capacities are fixed compile-time limits; no quotas.
- The one-shared-mapping-per-process limit is unrelated and remains.

## Verification

- `echo three-stage | cat | cat` in `posix-shell-smoke` prints
  `three-stage`.
- `echo redir-input > /redir4.out` then `cat < /redir4.out` prints
  `redir-input`, then removes the file.
- All existing shell, process, signal, pipe, thread, network and all-target
  CI tests remain green.

## Evidence

- `echo three-stage | cat | cat` prints `three-stage` in
  `posix-shell-smoke`.
- `echo redir-input > /redir4.out` + `cat < /redir4.out` prints
  `redir-input` and removes the file.
- CI: 281.62 s, 158 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  591,016 bytes; H618 base 423,984 bytes (under 512 KiB); native image
  300,472 bytes.
