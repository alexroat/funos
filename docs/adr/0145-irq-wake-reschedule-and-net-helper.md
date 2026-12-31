# ADR-0145: immediate IRQ wake rescheduling and an event-driven net service

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0144

## Context

After ADR-0144 removed idle busypolling, the HVF baseline still had two
tick-scale latencies:

- write: ~168.8 ms. The block service waited for a device IRQ; the IRQ woke
  its thread but the idle/current thread was not rescheduled until the next
  timer tick, so every block completion cost a tick.
- socket: ~13.9 ms. The net service slept one timer tick between polls, so a
  socket request waited for the sleeping service.

## Decision

### IRQ-woken reschedule

- `RunQueue` has `need_resched`.
- `wake_thread` marks `need_resched` when the woken thread is on the current
  CPU; remote CPUs still receive the reschedule IPI.
- The arm64 SPI handler calls `reschedule_current` when `need_resched` is set
  after `device_irq::handle_spi`, so a device-IRQ wake does not wait for the
  timer.
- Added `sched::need_resched_current` and `sched::reschedule_current`; timer
  accounting is not advanced by an IRQ reschedule.

### Event-driven net requests

- Added a public runtime `thread_create` wrapper (native syscall 0x36 is
  unchanged).
- The net service creates an internal helper thread with an 8 KiB static stack.
  The helper sends `MSG_NET_TICK` (94) to the service's own request endpoint
  once per timer tick and sleeps.
- The net service main thread blocks on its request endpoint. A client request
  wakes it immediately; a periodic tick makes it poll smoltcp/timers. If the
  self-send probe or helper creation fails, it falls back to the previous
  nonblocking+sleep loop.
- No network stack objects are accessed by the helper; only the main thread
  touches the interface and sockets.

## Result (HVF, 24 MHz counter, Apple M1)

| operation | after ADR-0144 | after ADR-0145 |
|---|---:|---:|
| open p50 | 25.5 µs | 7.4 µs |
| read p50 | 13.4 µs | 7.1 µs |
| close p50 | 17.3 µs | 7.6 µs |
| waitpid p50 | 5.6 µs | 5.2 µs |
| fork p50 | 0.56 ms | 0.54 ms |
| socket p50 | 13.9 ms | 8.8 µs |
| write p50 | 168.8 ms | 1.35 ms |
| full `perftest` | 20.79 s | 0.61 s |

CI (TCG) remains the correctness gate: **251.92 s, 159 smoke OK, 0 warnings,
107 host tests**. CI time is not used as a performance metric. Full initrd
560,432 bytes, H618 base 449,040 bytes (~75 KiB margin), native image 308,664
bytes.

## Limits

- Network polling still runs at the 100 Hz timer tick; packet/timer latency is
  up to one tick even though client requests are immediate.
- Console input/output and POSIX wait polling still use tick-scale sleep.
- Caches remain disabled (SCTLR C/I); scheduler reschedule-on-wake only runs in
  the SPI IRQ path, not at every syscall exit.
- No automated HVF regression gate. KVM and physical H618 remain unavailable.
