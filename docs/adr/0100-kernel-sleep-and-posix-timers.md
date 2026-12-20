# ADR-0100: kernel sleep-until mechanism and POSIX monotonic timers

- Status: Implemented (`clock_gettime`, `nanosleep`, `sleep`, `usleep`)
- Date: 2026-12-20
- Related: ADR-0099, ADR-0075

## Context

ADR-0099 added a 100 Hz global monotonic tick and `SYSCALL_CLOCK` for smoltcp.
There was still no way for a user thread to block until a deadline: a C program
could only busy-wait on ticks, and there was no POSIX clock/timer surface. The
goal lists basic timers as part of the POSIX layer; the kernel should provide
only the wait mechanism, while timer API policy stays in user space.

## Decision

- Add `SYSCALL_SLEEP_UNTIL` (0x2f). The argument is an **absolute** monotonic
  tick deadline. If the deadline is already due, the syscall returns 0.
  Otherwise it registers the current thread in a fixed 32-entry sleep queue
  and returns the normal kernel `SYSCALL_BLOCKED` sentinel; the architecture
  trap handler blocks the thread and writes `WouldBlock` into the user return
  register.
- The sleep queue is a kernel mechanism:
  - entries hold `ThreadId` and `deadline`;
  - the timer tick path calls `sleep::wake_due(now)` after advancing the
    100 Hz clock;
  - only a thread whose scheduler state is `Blocked` is woken; an entry whose
    thread has not reached `Blocked` (cross-CPU race with the blocking trap
    return) is retried on the next tick;
  - dead/unused thread entries are reclaimed, and a successful `wake_thread`
    removes the entry.
- User-space retry rule: the C/runtime wrapper calls `SYSCALL_SLEEP_UNTIL` in
  a loop, retrying on `WouldBlock` and comparing the clock with the absolute
  deadline. Because the kernel returns `WouldBlock` to the resumed thread
  rather than a POSIX result, no timer policy is added to the kernel.
- C library/header surface:
  - `time.h` with `clockid_t`, `struct timespec`, `CLOCK_MONOTONIC` and
    `CLOCK_REALTIME`;
  - `clock_gettime`, `nanosleep`, `sleep`, `usleep`;
  - resolution is the 100 Hz tick (10 ms). `nanosleep` rounds the request up to
    whole ticks and zeroes the remainder; it cannot be interrupted by signals
    because signals are not implemented yet.
  - `CLOCK_REALTIME` is accepted as a provisional alias of the monotonic clock;
    there is no RTC or wall-clock source yet.
- Test `posix-timer-smoke`: a C program reads `CLOCK_MONOTONIC`, requests a
  150 ms `nanosleep`, reads the clock again, checks elapsed time is in
  `[140, 2000]` ms and prints `capax-timer: ok`. It runs from the serial shell
  without a filesystem or network device.

## Limits

- No POSIX timers (`timer_create`, `alarm`, `setitimer`), no `clock_nanosleep`,
  no `time`, `gettimeofday`, `clock_settime`, `times`, or interval timers.
- A sleep is not interruptible by signals (signals remain unimplemented).
- One sleep deadline per thread; only 32 simultaneous sleeping threads.
- Granularity is the 100 Hz global tick; there is no high-resolution timer or
  per-CPU deadline wheel. Entries whose thread is running but not yet blocked
  are retried; this is designed for correctness, not strict wake latency.
- The C timer smoke is arm64; the mechanism compiles on the other user targets
  but has no separate timer smoke there.
- H618 physical timers and wall-clock/RTC validation remain deferred.
- Threads, process server, signals and per-process timers are still open.

## Evidence

- `posix-timer-smoke`: `capax-timer: ok`, exit 0.
- Kernel builds with `task-smoke` (and `init-smoke`) include the sleep queue;
  sched-only SMP builds do not, so the baseline/SMP targets remain unchanged
  and warning free.
- CI evidence: exit 0 in 319.02 s, 156 smoke OK, 0 warnings, 105 host tests.
- Full QEMU initrd: 471,144 bytes; H618 reduced serial initrd base:
  386,944 bytes (the timer test is in the full QEMU initrd, not the H618 base).
