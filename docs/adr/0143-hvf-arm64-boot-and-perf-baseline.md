# ADR-0143: HVF arm64 boot and the first measured performance baseline

- Status: Implemented (HVF/QEMU arm64 local; CI remains TCG)
- Date: 2026-12-31
- Related: ADR-0103, ADR-0014

## Context

QEMU with `-accel hvf` on the Apple M1 produced no kernel serial output while
TCG booted. A minimal raw/ELF probe printed under HVF, so Hypervisor.framework
worked. The blocker was previously attributed to ELF load layout; ad-hoc
instrumentation showed the boot stub and FDT parser completed and the kernel
entered `kernel_main`.

## Root causes and fixes

1. **Atomics before the MMU was enabled.** With `SCTLR_EL1.M=0`, ARM treats
   memory as Device and exclusive accesses used by `SpinLock` are not reliable
   on real hardware. TCG emulated them; HVF did not. The first console lock
   spun forever.
   - Add `mmu::enable_early_identity_map()` called at the top of `capax_boot`
     before any lock: a temporary 2 MiB-block identity map with 0..1 GiB Device
     (UART/GIC/virtio-mmio) and 1..2 GiB Normal RAM, built in BSS tables, then
     `enable_mmu` (TCR/MAIR/TTBR0/MMU) with no allocator or lock.
   - The final W^X kernel tables replace this map after BootInfo parsing and
     allocator setup.
2. **Physical timer traps under HVF.** EL1 `CNTP_*` accesses produced an
   unhandled exception. Switch the arm64 timer to the guest-visible virtual
   timer `CNTV_*` and PPI 27. TCG and HVF both deliver it; this is the portable
   EL1 guest choice.
3. **Stale TLB permissions across address spaces.** FS and console services
   took permission faults on executable user pages whose active PTE was valid
   (`UXN=0`). With every root using ASID 0, a stale translation from another
   process could remain usable even after a TLB invalidation pattern that TCG
   tolerated.
   - Add a root→ASID table: ASID 0 for the kernel root, unique 8-bit ASIDs
     1..255 for registered user address spaces; registration in
     `UserAddressSpace::new`, release on teardown; TTBR0 writes the ASID in
     both halves of the ASID field. `switch_root` skips only when the root is
     already active and otherwise switches + invalidates.
4. **Exception diagnostics.** The unhandled-vector path now prints ESR, ELR,
   FAR, SPSR and current EL, which made the timer/FS faults diagnosable.

## Performance baseline (first measured HVF run)

`make perf-baseline-arm64 PERF_ACCEL=hvf` completes (QEMU 9.2.1, arm64 HVF,
Apple M1, 24 MHz counter, timer overhead 1 tick, wall run 104.9 s):

| operation | n | p50 (ns) | p99 (ns) |
|---|---:|---:|---:|
| getpid | 200 | 0 | 83 |
| getppid | 200 | 0 | 41 |
| clock_gettime | 200 | 83 | 83 |
| open | 100 | 40,020,958 | 40,058,500 |
| read | 100 | 40,021,791 | 40,063,125 |
| write | 100 | 560,351,166 | 560,489,791 |
| close | 100 | 40,020,875 | 40,058,666 |
| socket | 100 | 40,021,375 | 40,080,541 |
| fork | 32 | 40,023,916 | 40,046,333 |
| waitpid | 32 | 20,009,791 | 20,027,625 |

These are **latency observations, not an efficiency sign-off**. Raw syscalls
are fast; service-mediated file/socket/fork operations are dominated by
scheduler tick-scale wakeups (~40 ms = four 10 ms ticks; write ~560 ms), and
SCTLR_EL1 cache bits (C/I) are still off (probe: TCG `0xc50838`, HVF
`0x30d50998`). The next performance work is wakeup latency and cache
enablement, not IPC removal in getpid/clock.

## Evidence and limits

- HVF: full initrd boots through init, `perfquick` passes, and the full
  `perftest` baseline above completes.
- TCG `make ci` remains the correctness gate; HVF is a local optional
  accelerator and is not a CI dependency.
- No KVM host and no physical H618 run in this environment.
- No automated HVF regression gate yet; numbers must be compared manually.
- The performance target (max one resource round trip, no unnecessary copies,
  no heap/serialization hot paths) is not declared satisfied by this baseline.

## Final CI evidence

- TCG CI: 265.27 s, 159 smoke OK, 0 warnings, 107 host tests.
- Full QEMU initrd 556,336 bytes; H618 base 444,944 bytes; native image
  304,568 bytes; init-smoke kernel 233,968 bytes.
- HVF manual checks: full initrd boot, `perfquick`, and the full `perftest`
  baseline (104.93 s) complete.

## Superseding measurement

ADR-0144 removed idle polling in net/console services. The same HVF baseline
then completed in 20.79 s with open/read/close/waitpid at 5.6–25.5 µs, fork
0.56 ms, socket 13.9 ms and write 168.8 ms. The numbers in this ADR remain as
the historical first baseline.

## Later gate

ADR-0151 formalises a conservative local HVF budget check around this
baseline (`make perf-hvf-check`).
