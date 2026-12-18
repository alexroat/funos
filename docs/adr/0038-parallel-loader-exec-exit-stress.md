# ADR-0038: Parallel initrd loader/exec/exit stress (M3.5f2d)

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: arm64 multi-CPU ELF loading, `exec`, and process exit stress
- Related: ADR-0009 (SMP gate), ADR-0018 (static ELF/initrd), ADR-0022
  (exec), ADR-0020 (initrd/process/spawn), ADR-0037 (per-AP x86 TSS and user
  mode)

## Context

The M3.5 gate requires stress tests including parallel loader/exec/exit. The
existing task-stress smoke creates embedded-payload processes on one CPU. The
init/shell/exec smokes use the initrd ELF loader and the exec syscall but are
single-CPU. The kernel now has user threads on every online CPU, so those two
paths can be combined into a multi-CPU stress test.

## Decision

1. **New user image.** `user/execstress` is a static no_std ELF that writes
   `capax-execstress: start`, calls the existing native `exec("child")`
   syscall, and only handles an exec failure (prints an error and exits 1).
2. **Initrd entry.** The arm64 initrd contains the existing `child` ELF and the
   new `execstress` ELF. Existing init/shell/exec smokes ignore the extra
   entry.
3. **Kernel harness.** Feature `smp-exec-smoke`:
   - runs only on arm64 and requires an initrd boot module;
   - loads the `execstress` ELF from the initrd for every online CPU;
   - creates two processes/user threads per CPU, each with its own freshly
     loaded address space, and pins them to that CPU;
   - starts the per-CPU schedulers and waits for every process to perform
     `exec("child")`, print the child marker, and exit with code 7.
4. **Verification.** `make smp-exec-smoke` runs with 2 and 4 vCPUs and requires:
   - 4 starts (`execstress`), 4 child messages, and 4 exit-7 markers with
     2 vCPUs;
   - 8 of each with 4 vCPUs.
   The loader path is exercised both for the initial ELF load and for the exec
   image load. Exit path exercises address-space teardown and thread
   reclamation across CPUs.

## Limitations

- The initrd/ELF exec path is arm64-first; the other targets still use embedded
  test payloads for the loader stress.
- Each process performs one exec hop (`execstress` -> `child`); chained or
  concurrent exec of the same process is not exercised.
- Initial ELF loads are performed by the boot CPU; the exec loads run in
  parallel on multiple CPUs. Global `KERNEL`/`SCHEDULER` locks remain.

## Verification

- `make smp-exec-smoke`: arm64, 2/4 vCPUs, 4/8 processes.
- Existing `init-smoke`, `shell-smoke`, and `exec-smoke` remain green with the
  extended initrd.
- `make ci`: exit 0 in 81 s, 95 host tests, no warnings.

## Remaining gate work

- Cross-target blocking IPC.
- Scheduler lock split.
- Final IRQ/TLB stress and gate review. M4a remains blocked.
