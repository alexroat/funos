# ADR-0103: generic high-resolution counter and performance harness

- Status: Mechanism and harness implemented; numeric baseline pending
- Date: 2026-12-21
- Related: ADR-0005, ADR-0100, ADR-0101, ADR-0102

## Context

The 100 Hz monotonic tick is sufficient for smoltcp and sleep, but cannot
measure POSIX hot paths at microsecond/nanosecond resolution or provide p50/p99
distributions. The user requires measured IPC hops, copied bytes and latency
before the process-server/signal work, with QEMU TCG used only for correctness.

## Decision

- Add two generic, POSIX-agnostic mechanisms:
  - `SYSCALL_COUNTER` (0x30): a monotonic high-resolution counter;
  - `SYSCALL_COUNTER_FREQ` (0x31): its frequency in Hz, or 0 if unknown.
- Architecture implementations:
  - arm64: `CNTVCT_EL0` / `CNTFRQ_EL0` (QEMU reports 62.5 MHz);
  - x86_64/x86_32: `RDTSC`; frequency is not calibrated yet (returns 0);
  - arm32: falls back to the 100 Hz monotonic tick with frequency 100.
- C bring-up API: `capax_counter()` and `capax_counter_freq()` in `capax.h`.
  This is a measurement mechanism, not a POSIX clock API; POSIX time policy
  remains in libc/personality.
- Measurement harness:
  - `tools/qemu.py --accel tcg|hvf|kvm` (and `CAPAX_QEMU_ACCEL`); default tcg
    for correctness CI;
  - `perftest` (full samples: 100 file/socket, 32 fork/wait, 200 local calls)
    for HVF/KVM baselines;
  - `perfquick` (small sample counts) for TCG correctness only;
  - `perf-harness-smoke` runs the quick harness in CI and asserts completion;
    it does not gate or publish TCG latency;
  - the harness measures `getpid`, `getppid`, `clock_gettime`, open/read/
    write/close, socket creation, fork and waitpid, reports p50/p99 and
    subtracts a median timer-overhead sample. Timer syscall overhead remains
    part of the reported instrumented numbers.
- Baseline policy: a regression gate must use HVF/KVM (later H618), not TCG.
  `perf-baseline` targets `hvf` by default on this Mac and accepts
  `PERF_ACCEL=kvm` on Linux.

## Known structural hot-path inventory (source-level, not timing)

| Path | User IPC hops today | Copies/notes |
| --- | --- | --- |
| getpid/getppid | 0 | 1 kernel syscall; native IDs currently exposed as POSIX IDs (debt) |
| clock_gettime | 0 | 1 kernel syscall; 10 ms resolution |
| open/read/write/close | 2 | libc -> posix-service -> fs-service; C payload inline 40/52 bytes |
| socket creation/connect/send/recv | 2 | libc -> posix-service -> net-service; C payload inline |
| fork/waitpid | 0 user IPC today | kernel fork/CoW and wait; libc child table (debt) |

These hop counts are the baseline to reduce or justify by measurement; they
are not performance claims.

## Current blocker

QEMU 9.2.1 with `-accel hvf` on the Apple M1 host produces no kernel serial
output for the current arm64 ELF kernel (TCG boots it). A minimal raw payload
at 0x40000000 does print under HVF, so Hypervisor.framework itself works; a raw
kernel-plus-trampoline layout did not boot either and needs DTB/load-layout
investigation. KVM and physical H618 are not available in this environment.
Therefore no numeric HVF/KVM baseline is claimed yet. The next attempts are:
a QEMU/load-layout that boots the ELF under HVF, KVM, or physical H618.

## Limits

- Counter reads are syscalls; no vDSO/shared readable counter yet, so the
  per-sample timer overhead is significant for the fastest calls.
- x86 TSC frequency is uncalibrated; arm32 is only tick-resolution.
- The quick harness is a correctness test only; no TCG p50/p99 is a
  performance claim.
- The meaningful benchmark target (`perftest`) and `perf-baseline` remain
  available for HVF/KVM/H618 once boot is available; CI only runs `perfquick`.

## Evidence

- `perfquick` under TCG completes all paths and prints p50/p99 lines; no values
  are used as performance claims.
- `perf-harness-smoke` is part of `make ci` as a correctness check; final
  CI: 337.64 s, 158 smoke OK, 0 warnings, 105 host tests. Full QEMU initrd
  513,016 bytes; H618 base 386,944 bytes; native image 296,376 bytes.
- `--accel hvf` failure reproduced with the current runner; raw probe prints
  `HVF`.

## Update 2026-12-31

HVF arm64 boot is fixed by ADR-0143 (early identity MMU, virtual timer, per-root
ASIDs). `perf-baseline-arm64 PERF_ACCEL=hvf` now completes and produced the
first numeric baseline in that ADR. The earlier blocker note above is kept as
history. Service-mediated latency is still tick-dominated and caches remain
off; the performance acceptance is not complete.
