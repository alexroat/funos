# funos metrics

This file stores the current measured baseline. M1 numbers are bootstrap
measurements (kernel entry to serial `boot OK`); they are not IPC, I/O, or
POSIX performance claims. See ADR-0005 for the performance/security policy.

## M1 baseline (2026-12-16)

Environment:

- Host: Apple M1 (arm64), macOS 26.6.2; QEMU 9.2.1 with TCG; one vCPU;
  128 MiB guest RAM. x86 guests are TCG-emulated on the Apple Silicon host.
- Compiler: rustc/cargo 1.62.0 (`stable-aarch64-apple-darwin`) with `rust-src`.
- Serial console output; QEMU started by `tools/qemu.py` with the target
  machine/CPU listed in that file.
- Command: `make metrics`. Five fresh QEMU boots per target; the reported boot
  value is the median from QEMU launch until the serial line `funos: boot OK`
  is observed. It includes QEMU process startup and TCG warm-up, and is not a
  hardware measurement.

| Target | Kernel bytes (stripped) | Median boot to `boot OK` | Min | Max |
| --- | ---: | ---: | ---: | ---: |
| x86_32 | 17,628 | 113 ms | 111 ms | 113 ms |
| x86_64 | 19,056 | 115 ms | 112 ms | 117 ms |
| arm32 | 82,580 | 42 ms | 41 ms | 42 ms |
| arm64 | 81,208 | 41 ms | 40 ms | 42 ms |

Budget check (M1 scope):

- Stripped kernel image hard budget: <= 256 KiB. All four are 17-83 KiB and
  pass `make size-check`; all are also below the 128 KiB stretch target.
- M1 boot marker target (bootstrap-only): <= 1 s, aim <= 300 ms. The measured
  median is 41-115 ms including QEMU startup. This is not the final
  boot-to-native-shell metric, which will include user space and services.
- No idle-RAM, IPC, context-switch, copy, throughput, pthread, fork/exec, POSIX
  image, or POSIX boot metrics exist yet.

## Measurement method

`make metrics` builds the normal images, runs each target five times with
`tools/qemu.py --smoke`, writes `target/metrics/<target>-<run>.json`, and passes
the JSON files to `tools/metrics.py`, which prints the table above. `make ci`
runs the smoke tests but does not assert timing, to keep CI deterministic;
timing is reported and compared manually against this baseline.

The M1 smoke assertions cover, for each target: architecture/protocol marker,
`memory_regions` > 0, `usable_bytes` > 0, DTB address for ARM, and the final
`funos: boot OK` marker. Missing markers or a QEMU timeout exits non-zero; the
failure path is checked by `make runner-self-test`.

## Next metrics to add

- IPC round trip latency and context switches for a minimal request/reply.
- Context switches and copies per block read/write and per network packet.
- Block read/write throughput.
- Pthread create/join latency and fork/exec/wait latency.
- Idle RAM after boot for native-only and POSIX-enabled images.
- Boot-to-native-shell and boot-to-POSIX-ready times per target.
- Regression threshold handling (>10% requiring explanation/ADR) once the
  measurement harness is stable.
