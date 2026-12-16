# funos metrics

This file stores the current measured baseline. M2.2 numbers are still
bootstrap measurements (kernel entry to serial `boot OK`, including frame
allocation, kernel page-table construction and W^X self-checks); they are not
IPC, I/O, or POSIX performance claims. See ADR-0005 for the performance/security
policy and ADR-0010 for the mapping rules.

## M2.2 boot baseline (2026-12-16)

Environment:

- Host: Apple M1 (arm64), macOS 26.6.2; QEMU 9.2.1 with TCG; one vCPU;
  128 MiB guest RAM. x86 guests are TCG-emulated on the Apple Silicon host.
  The x86_32 target uses the `qemu64` CPU model because M2.2 requires PAE+NX.
- Compiler: rustc/cargo 1.62.0 (`stable-aarch64-apple-darwin`) with `rust-src`.
- Serial console output; QEMU started by `tools/qemu.py` with the target
  machine/CPU listed in that file.
- Command: `make metrics`. Five fresh QEMU boots per target; the reported boot
  value is the median from QEMU launch until the serial line `funos: boot OK`
  is observed. It includes QEMU process startup and TCG warm-up, and is not a
  hardware measurement.

| Target | Kernel bytes (stripped) | Median boot to `boot OK` | Min | Max |
| --- | ---: | ---: | ---: | ---: |
| x86_32 | 28,996 | 107 ms | 106 ms | 107 ms |
| x86_64 | 33,328 | 107 ms | 106 ms | 112 ms |
| arm32 | 98,628 | 42 ms | 42 ms | 55 ms |
| arm64 | 94,704 | 39 ms | 39 ms | 47 ms |

Budget check (M2.2 scope):

- Stripped kernel image hard budget: <= 256 KiB. All four are 28-97 KiB and
  pass `make size-check`; all are also below the 128 KiB stretch target.
- Bootstrap boot marker target: <= 1 s, aim <= 300 ms. The measured median is
  39-107 ms including QEMU startup. This is not the final boot-to-native-shell
  metric, which will include user space and services.
- The 4 GiB frame-allocator bitmap lives in BSS (not file-backed image size);
  kernel, DTB, modules and the first 1 MiB are reserved before allocations.
  Page-table frames are allocated after that point; the `frames free` marker is
  printed before those allocations.
- The kernel page-table self-checks (W^X leaf permissions and direct-map
  policy) run before the MMU switch; the boot marker requires `mmu=wx` on every
  target. Kernel image growth from the policy is included in these numbers.
- No idle-RAM, IPC, context-switch, copy, throughput, pthread, fork/exec, POSIX
  image, or POSIX boot metrics exist yet.

## Measurement method

`make metrics` builds the normal images, runs each target five times with
`tools/qemu.py --smoke`, writes `target/metrics/<target>-<run>.json`, and passes
the JSON files to `tools/metrics.py`, which prints the table above. `make ci`
runs the smoke tests but does not assert timing, to keep CI deterministic;
timing is reported and compared manually against this baseline.

The smoke assertions cover, for each target: architecture/protocol marker,
`memory_regions` > 0, `usable_bytes` > 0, DTB address for ARM, a positive
physical-frame count (`frames free`), `funos: mmu=wx`, and the final
`funos: boot OK` marker. Missing markers or a QEMU timeout exits non-zero; the
failure path is checked by `make runner-self-test`.

## M2.3 user-mode smoke evidence (all four targets, 2026-12-16)

The normal four-target boot baseline above is unchanged by M2.3 because the
user-mode test paths are feature-gated. The feature images add one user code
page, one user stack page, exception-vector/entry storage, and feature builds;
their stripped images are 33,092 bytes (x86_32), 33,328 bytes (x86_64),
102,724 bytes (arm32), and 98,800 bytes (arm64). No user-mode performance claim
is made yet.

Observed markers (QEMU/TCG, one vCPU):

- `make user-smoke`: on all four targets, `funos: user guards=ok`,
  `funos-user: hello`, `funos: user exit code=42`. This exercises the `write`
  and `exit` syscalls and a validated copy from a user RX page.
- `make user-fault-smoke`: on all four targets, `funos-user: about to fault`,
  then a kernel-reported user fault at the read-only user code page (x86 #PF,
  ARM data abort), `funos: user write-protection fault`, and
  `funos: user fault handled`.
- On 32-bit targets (x86_32 and arm32) the kernel direct map stops below 3 GiB
  and physical frames in 3-4 GiB are reserved for user mappings. The QEMU
  128 MiB configurations have no RAM there, so the normal frame counts and boot
  times above are unchanged.
- These images halt after user exit/fault; there is no scheduler, task kill, or
  return-to-kernel path to measure yet. Invalid-pointer and guard-page fault
  cases remain pending.

## Next metrics to add

- IPC round trip latency and context switches for a minimal request/reply.
- Context switches and copies per block read/write and per network packet.
- Block read/write throughput.
- Pthread create/join latency and fork/exec/wait latency.
- Idle RAM after boot for native-only and POSIX-enabled images.
- Boot-to-native-shell and boot-to-POSIX-ready times per target.
- Regression threshold handling (>10% requiring explanation/ADR) once the
  measurement harness is stable.
