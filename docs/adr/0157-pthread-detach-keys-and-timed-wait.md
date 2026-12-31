# ADR-0157: pthread detach, TLS keys and timed wait

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0110, ADR-0118

## Context

The four-slot C pthread layer had create/join/self/exit and mutex/condition
operations, but no `pthread_detach`, `pthread_equal`, thread-specific keys or
condition timed wait.

## Decision

- Add `pthread_detach`/`pthread_equal`:
  - joined threads clear `used`; detached threads are reclaimed by a later
    `pthread_create` once they are done;
  - joining a detached (or unused) thread fails.
- Add thread-specific keys:
  - eight global key slots, each with an optional destructor;
  - each pthread slot (and the main thread) has eight value pointers;
  - create clears values across all slots/main; get/set operate on the current
    TCB;
  - on thread return/`pthread_exit`, destructors run for non-null values, up to
    four rounds (a destructor may reset other keys).
- Add `pthread_cond_timedwait`:
  - uses the `CLOCK_REALTIME` value from the current kernel clock (which is
    implemented as monotonic ticks);
  - leaves the mutex, polls the condition sequence every 1 ms, returns
    `ETIMEDOUT` when the deadline passes, and reacquires the mutex.
- `pthreadtest` builtin validates equal/self, key set/get, destructor invocation
  on a worker exit, main-thread value retention, timed wait ETIMEDOUT and
  detached join rejection.

## Evidence

The shell smoke now runs `pthreadtest` after `threadtest` and before
`polltest`; it prints `capax-pthread: ok`. Existing thread/TLS/mutex/cond tests
remain green.

## Limits

- No pthread attributes, cancellation, cancel state/type, cleanup handlers,
  barriers, rwlocks, spinlocks, `pthread_once`, or clock selection for timed
  waits.
- Key creation does not synchronize with concurrently running threads; the
  TCB key arrays are plain memory.
- Main-thread key destructors do not run at process exit.
- Join/mutex/cond remain user-space polling, not futex-based.
- Still four static pthread slots/stacks; no dynamic TLS beyond the local-exec
  static block.
