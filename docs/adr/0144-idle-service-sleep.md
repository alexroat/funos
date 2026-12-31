# ADR-0144: stop idle service busy-polling

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0143

## Context

The first HVF baseline (ADR-0143) showed tick-quantized service latency:
open/read/close/socket/fork around 40 ms, write around 560 ms, waitpid around
20 ms. Profiling the service loops found that `net-service` and
`console-service` were continuously calling nonblocking endpoint receives and
`iface.poll`, consuming the CPU. On a uniprocessor, other runnable tasks were
only reached at the 10 ms scheduler tick, so every IPC/service hop appeared to
cost a whole tick.

## Decision

- When the net service has no request and the interface poll is done, it calls
  `sleep_millis(1)` (one timer tick at the 100 Hz timer) instead of spinning.
- When the console service has no pending input and no output message, it also
  sleeps one tick instead of spinning.
- Both services still poll their device/endpoint after each wake; the loop
  remains correct but no longer burns the CPU when idle.
- No kernel scheduling policy, priority or ABI change is required.

## Result (HVF, Apple M1, 24 MHz counter, 1-tick timer overhead)

| operation | before p50 | after p50 |
|---|---:|---:|
| open | 40.02 ms | 25.5 µs |
| read | 40.02 ms | 13.4 µs |
| close | 40.02 ms | 17.3 µs |
| waitpid | 20.01 ms | 5.6 µs |
| fork | 40.02 ms | 0.56 ms |
| socket | 40.02 ms | 13.9 ms |
| write | 560.35 ms | 168.8 ms |
| full `perftest` | 104.93 s | 20.79 s |

CI time also dropped from 265.27 s to 209.21 s while all TCG network, terminal,
filesystem and socket tests remained green.

## Current limits and next steps

- Sleeping pollers still wake every timer tick; socket creation (~13.9 ms) and
  console input/output still pay up to one tick. Event/IRQ-driven wakeups would
  remove that.
- Write (~168.8 ms) now exposes the filesystem/block path rather than scheduler
  contention; it is not yet profiled further.
- POSIX service still busy-polls when it has a waiter for `waitpid`; this should
  use an event or yield instead.
- Caches remain disabled (SCTLR C/I), and scheduler wakeup is still tick-driven;
  no dynamic preemption on wake.
- Numeric HVF regression gating remains manual.

## Verification

- `perfquick` and the full `perftest` baseline pass under HVF and TCG.
- TCG CI: 209.21 s, 159 smoke OK, 0 warnings, 107 host tests; full initrd
  556,336 bytes, H618 base 444,944 bytes, native image 304,568 bytes.

## Later measurement

ADR-0145 adds immediate reschedule for IRQ wakes and an internal tick helper in
the net service. The same HVF baseline then completed in 0.61 s with socket
8.8 us and write 1.35 ms; see ADR-0145 for the full table.
