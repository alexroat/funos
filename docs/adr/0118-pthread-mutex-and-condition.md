# ADR-0118: basic `pthread_mutex` and `pthread_cond`

- Status: Implemented (user-space synchronization primitives)
- Date: 2026-12-30
- Related: ADR-0110

## Context

Threads existed with create/join/self/exit and a per-thread TLS pointer, but
no synchronization. A small pthread surface is useful for source-level
applications. There is no futex or kernel blocking primitive for user-space
locks, so the first implementation must live entirely in the C library.

## Decision

- `pthread_mutex_t`:
  - static `PTHREAD_MUTEX_INITIALIZER`;
  - init/destroy, lock, trylock, unlock;
  - lock uses an atomic test-and-set with `usleep` backoff; unlock uses a
    release clear.
- `pthread_cond_t`:
  - static `PTHREAD_COND_INITIALIZER`;
  - a sequence counter; wait snapshots the sequence while holding the mutex,
    unlocks, waits for sequence change with `usleep`, then reacquires;
  - signal/broadcast increment the sequence (all waiters can wake; callers
    recheck their predicate under the mutex).
- `threadtest` now checks:
  - two workers increment a shared counter under the mutex (20 total);
  - a waiter blocks on the condition until the main thread signals;
  - existing TLS identity and join-result checks.
- No kernel syscall or kernel object was added; all policy/state is in the
  POSIX C library.

## Current limits

- Spin/backoff only, no futex/blocking wait; contention costs tick-scale
  `usleep` delays and a 10 ms wake granularity.
- No owner tracking, recursive/error-checking mutexes, priority protection or
  robust mutexes.
- One condition signal wakes all waiters (thundering herd) rather than exactly
  one; predicates must be rechecked by callers.
- No timed waits, cancellation, pthread_once, rwlocks, barriers or
  thread-specific keys.
- No per-thread `errno`; no thread-directed signals.
- `trylock` returns 1 on contention (no errno); static initializers assume
  zeroed state.
- POSIX service calls from multiple threads of one process remain unserialized;
  libc RPC reply state is process-global.

## Verification

- `threadtest` passes TLS identity, join result, mutex counter and condition
  handshake in `posix-shell-smoke`.
- All existing process, signal, socket, filesystem, thread and all-target tests
  remain green.

## Evidence

- `threadtest` in `posix-shell-smoke` passes TLS, join, mutex contention and
  condition handshake.
- CI: 214.25 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  623,784 bytes; H618 base 440,368 bytes; native image 300,472 bytes.
