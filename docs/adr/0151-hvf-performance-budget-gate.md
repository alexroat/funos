# ADR-0151: HVF performance budget gate

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0143, ADR-0144, ADR-0145

## Context

HVF baselines were reported in prose and varied with host frequency, thermal
state and scheduler load (I44: 0.61 s; later spot checks: 0.75-0.82 s). There
was no executable check that a change kept the measured primitive costs within
an acceptable order of magnitude.

## Decision

- Add `tools/perf-hvf-budgets.json` with conservative budgets for every
  reported perftest metric plus timer overhead and full run duration.
- Add `tools/perf-gate.py`:
  - parses `capax-perf: ... p50=... p99=...` lines;
  - strips the kernel's interleaved `capax: task exit code=N` lines so a
    split metric line is rejoined before parsing;
  - checks p50/p99 budgets, `timer_overhead` and the reported full duration;
  - exits non-zero with a `FAIL` line on any missing/violating metric.
- Add `make perf-hvf-check` / `make perf-hvf-check-arm64`:
  - creates `out/arm64`, runs the existing `perf-baseline-arm64` target with
    `PERF_ACCEL=hvf`, captures the complete log and invokes the gate;
  - is intentionally not part of `make ci` (CI is TCG and must remain
    host-independent).
- Budgets are wide (e.g. open p50 50 us, socket p50 200 us, write p50 10 ms,
  fork p50 3 ms, full 2 s) because this is an order-of-magnitude gate, not a
  microbenchmark regression detector.

## Evidence

`make perf-hvf-check-arm64` passes on the current tree. One run:

- getpid/getppid p99 <= 41 ns, clock_gettime p99 83 ns;
- open p50 8.2 us, read 9.1 us, close 7.9 us;
- socket 7.9 us, fork 0.48 ms, waitpid 5.3 us;
- write p50 1.42 ms (p99 14.5 ms);
- timer overhead 2 ticks; full perftest 703 ms;
- `capax-perf-gate: PASS`.

The initial gate run failed because the kernel's task-exit line split the
`waitpid` p99 digits; the parser now removes that known line before matching.

## Limits

- One run per check; no median/trimmed statistics and budgets are intentionally
  loose. Local changes smaller than the budget can pass.
- HVF/macOS only; KVM and physical H618 are not covered.
- The gate checks the full perftest and its reported primitives, not the full
  application/POSIX conformance space.
