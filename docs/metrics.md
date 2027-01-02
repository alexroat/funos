# capax metrics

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
  value is the median from QEMU launch until the serial line `capax: boot OK`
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
physical-frame count (`frames free`), `capax: mmu=wx`, and the final
`capax: boot OK` marker. Missing markers or a QEMU timeout exits non-zero; the
failure path is checked by `make runner-self-test`.

## M2.3 user-mode smoke evidence (all four targets, 2026-12-16)

The normal four-target boot baseline above is unchanged by M2.3 because the
user-mode test paths are feature-gated. The feature images add one user code
page, one user stack page, exception-vector/entry storage, and feature builds;
their stripped images are 33,092 bytes (x86_32), 33,328 bytes (x86_64),
102,724 bytes (arm32), and 98,800 bytes (arm64). No user-mode performance claim
is made yet.

Observed markers (QEMU/TCG, one vCPU):

- `make user-smoke`: on all four targets, `capax: user guards=ok`,
  `capax-user: hello`, `capax: user exit code=42`. This exercises the `write`
  and `exit` syscalls and a validated copy from a user RX page.
- `make user-fault-smoke`: on all four targets, `capax-user: about to fault`,
  then a kernel-reported user fault at the read-only user code page (x86 #PF,
  ARM data abort), `capax: user write-protection fault`, and
  `capax: user fault handled`.
- On 32-bit targets (x86_32 and arm32) the kernel direct map stops below 3 GiB
  and physical frames in 3-4 GiB are reserved for user mappings. The QEMU
  128 MiB configurations have no RAM there, so the normal frame counts and boot
  times above are unchanged.
- These images halt after user exit/fault; there is no scheduler, task kill, or
  return-to-kernel path to measure yet. Invalid-pointer and guard-page fault
  cases remain pending.

## M2.4 scheduler/timer smoke evidence (all four targets, 2026-12-16)

The scheduler smoke images are feature-gated; normal images and their boot
baselines are unchanged. The scheduler policy has 17 host tests plus wait-queue and thread/run-queue
tests (94 host tests total including the ABI crate, the M2.5 IPI/refcount
foundations, the M3.0 handle/error/capability-table tests, the M3.1a
object-table tests, the M3.1b2b generation/reclaim tests, the M3.2a
message/capability-space/IPC model tests, the M3.2b process-table tests, the
M3.2c1 notification signal/take test, the M3.2c2 message byte-encoding test,
the M3.3a ELF64 parser tests, the M3.3b2a initrd/process-lifecycle tests, the
process exit-status tests, the shared-memory/bootstrap-slot tests, the
BootInfo CPU topology test, and four per-CPU SmpScheduler tests). The smoke images are 37,732 bytes (x86_32),
38,296 bytes (x86_64), 106,820 bytes (arm32), and 106,992 bytes (arm64). x86
uses the PIT/PIC at 100 Hz on QEMU `pc`; ARM uses the generic physical timer
through a GICv2 PPI at 100 Hz.

Observed markers (QEMU/TCG, one vCPU):

- `make sched-smoke`: `capax: sched starting`, `capax: sched worker=2`,
  `capax: sched preempt ok`, and `capax: sched idle ticks=N` with N>0 on all
  four targets. The idle marker proves the two worker threads were both
  scheduled; worker one spins until worker two has run, so the sequence cannot
  be produced by a cooperative yield alone.
- The smoke path is not a performance measurement. It uses one boot CPU, an
  idle thread with interrupts enabled, and a kernel thread exit path that waits
  for the next timer tick before another thread runs. Tick counts are QEMU/TCG
  correctness observations, not latency or real-time claims.
- User-task scheduling, blocking/wakeup, and fault-to-task-exit remain. No
  context-switch or timer-latency benchmark is claimed yet.

## M2.5 user-task termination evidence (all four targets, 2026-12-16)

- `make task-smoke`: on all four targets, `capax: task starting`,
  `capax-user: hello`, `capax: task exit code=42`, and `capax: task idle
  ticks=N`. The exit path immediately marks the user task dead and selects the
  idle kernel thread; a timer tick is not required. Images are 37,732 bytes
  (x86_32), 38,296 bytes (x86_64), 110,916 bytes (arm32), and 111,088 bytes
  (arm64).
- `make task-fault-smoke`: the user payload writes to its read-only code page;
  the kernel reports the data abort and write-protection fault, then
  `capax: task fault terminated` and `capax: task idle ticks=N`. The kernel
  continues after the fault; images are 37,732 bytes (x86_32), 38,296 bytes
  (x86_64), 110,916 bytes (arm32), and 111,088 bytes (arm64).
- `task-smoke` does not claim timer preemption: its payload can exit or fault
  before the first 100 Hz tick. Timer preemption of kernel threads remains
  covered by `sched-smoke`; user-mode timer preemption is covered separately by
  `task-timer-smoke`. Per-thread address-space switching is covered by
  `task-multi-smoke`.

## M2.5 guard-page and invalid-pointer evidence (all four targets, 2026-12-16)

- `make task-guard-smoke` reads the absent top stack guard page from user mode.
  Fault addresses observed: `cr2=0xfffff000` (x86_32), `cr2=0x1003ffff000`
  (x86_64), `dfar=0xfffff000` (arm32), `far=0x1003ffff000` (arm64). All four
  report `user guard-page fault`, terminate the task, and continue with idle.
- `make task-badptr-smoke` calls `write` with the top-guard pointer and length
  8. The syscall returns `SYSCALL_ERROR`; the payload exits with code 7 only if
  the result is the error encoding. All four print `task exit code=7` and
  continue with idle, with no user exception.
- These tests add no new image sizes beyond the existing task images. QEMU TCG
  runtimes are correctness evidence, not performance baselines.

## M2.5 multi-task address-space isolation evidence (all four targets, 2026-12-16)

- `make task-multi-smoke` creates two user tasks with separate address spaces.
  Both map code at the same virtual address. One task runs the guard-fault
  payload and one runs the hello/exit payload.
- On x86_32/x86_64 the hello task exits 42 and the guard task faults; on
  arm32/arm64 the guard task faults and the hello task exits 42. All four report
  both outcomes and then idle, demonstrating that a fault in one user address
  space does not stop the other task.
- The scheduler activation hook switches TTBR0/CR3 to the selected thread's root
  (or the kernel root for kernel/idle threads) and skips a switch when that root
  is already active. This test proves two distinct roots run; it does not claim
  a TLB-shootdown interface for modifying a live mapping.
- Task image sizes remain 37,732/38,296/110,916/111,088 bytes
  (x86_32/x86_64/arm32/arm64).

## M2.5 user-mode timer preemption evidence (all four targets, 2026-12-16)

- `make task-timer-smoke` creates a long-loop user task and a same-priority
  kernel worker. The ordered marker check requires `capax: timer worker` to
  appear before `capax: task exit code=42`, then `capax: task idle` with a
  non-zero tick count.
- Independent runs observed 21/24/1/10 idle ticks on x86_32/x86_64/arm32/arm64.
  On arm32 the IRQ entry saves the USR SP/LR bank and the restore path selects
  USR or SVC based on the target CPSR.
- The worker is a normal kernel thread; its execution before the user task exits
  demonstrates timer preemption from user mode and resumption of the user task.

## M2.5 local TLB-shootdown evidence (all four targets, 2026-12-16)

- `make task-tlb-smoke` unmaps the user stack page on a timer tick and performs
  the local TLB shootdown. The ordered check requires `tlb shootdown`, then
  `tlb fault observed`, then `task fault terminated`, then idle.
- Fault addresses in the unmapped page: `cr2=0xffffeffc` (x86_32),
  `cr2=0x1003fffeff0` (x86_64), `dfar=0xffffefec` (arm32),
  `far=0x1003fffeff0` (arm64). Clean CI reported five idle ticks on all four.
- The interface is single-CPU: invalidate local TLB entries for the modified
  root. Cross-CPU IPI shootdown is deferred to the M3.5 SMP gate.
- The stack-touching timer payload exposed and led to the fix of the arm32 IRQ
  return PC: the frame stores `LR_irq - 4`, the standard IRQ return address.

## M2 final stress and foundation evidence (all four targets, 2026-12-16)

- `make task-stress-smoke` creates eight user tasks with separate address
  spaces: four guard-fault payloads and four hello/exit payloads. All four
  `task fault terminated` and four `task exit code=42` markers are required
  before idle runs. This exercises scheduler capacity, per-thread TTBR0/CR3
  switching, and fault containment.
- Host tests now total 35: allocator/scheduler/lock policy plus `smp::CpuId`,
  `IpiKind`, `PendingIpis` per-CPU pending-IPI masks, and the atomic
  `object::RefCount` roundtrip/concurrency tests.
- M2 final clean-tree `make ci`: exit 0 in 99 s. Active SMP and cross-CPU
  IPI/TLB delivery remain behind the M3.5 gate; capability/object tables remain
  M3 work.

## M3.0 native ABI and capability-table evidence (2026-12-17)

- Host tests: 17 ABI tests and 28 kernel-core tests (45 total). The capability
  model covers allocation, lookup, rights rejection, generations, revocation,
  table exhaustion, and generation-wrap slot retirement.
- Clean-tree `make ci`: exit 0 in 131 s; all four normal/panic/user/fault/
  scheduler/task/guard/badptr/multi/timer/TLB/stress QEMU suites remain green.
- M3.0 does not add kernel endpoints or init yet: the global object table,
  thread/run-queue split, wait/wakeup, endpoints, ELF/initrd, and shell remain
  M3.1-M3.4.

## M3.1a global object-table evidence (2026-12-17)

- Host tests: 17 ABI tests and 33 kernel-core tests (50 total). The object table
  covers create/lookup/retain/release, per-object generations, invalid and
  out-of-range ids, table exhaustion, generation-wrap retirement, and a
  capability retain/revoke pairing.
- Clean-tree `make ci`: exit 0 in 122 s; all four targets and the existing M2
  QEMU suites remain green.
- Thread objects are still scheduler-owned slots; M3.1b separates thread object
  identity from per-CPU run queues and adds explicit blocking/wakeup plus
  reclaim.

## M3.1b1 blocking and wait-queue evidence (2026-12-17)

- Host tests: 17 ABI and 37 kernel-core tests (54 total). The scheduler now has
  an explicit block-and-switch path, and the FIFO `WaitQueue<N>` covers bounded
  insert, duplicate rejection, ordered removal, and wake-one/wake-all through
  scheduler state.
- Clean-tree `make ci`: exit 0 in 137 s; all four targets and M2 QEMU suites
  remain green.
- Thread objects are still scheduler-owned slots; the thread-object/per-CPU
  run-queue split, configurable capacity, and reclaim remain M3.1b2.

## M3.1b2a thread table / run-queue split evidence (2026-12-17)

- Host tests: 17 ABI tests and 45 kernel-core tests (62 total). Thread metadata
  is held in `ThreadTable<N>`, per-CPU ready/current/tick state in `RunQueue`,
  and the compatibility facade is `SchedulerN<N>`.
- Configurable capacity is exercised at 4, 16, and 64 slots; the kernel now
  configures 64 threads. The task-smoke x86 images grow by 1,344 bytes
  (x86_32 39,076; x86_64 40,600) due to the larger thread table; normal images
  are unchanged.
- Clean-tree `make ci`: exit 0 in 120 s; all four targets and all M2 QEMU suites
  remain green.
- ThreadId generation, dead-slot reclaim, and stack/address-space release are
  M3.1b2b.

## M3.1b2b generation and stack-reclaim evidence (2026-12-17)

- Host tests: 17 ABI and 48 kernel-core tests (65 total). ThreadId carries a
  generation; reclaim advances it and retires a slot at wrap. Stale id access
  is rejected and capacity is still configurable (4/16/64).
- The kernel timer reaper reclaims dead non-current thread slots and frees their
  kernel stacks after releasing the scheduler lock. The frame allocator uses
  IrqLock to avoid same-CPU allocator deadlock from the timer path.
- Clean-tree `make ci`: exit 0 in 120 s. All four normal/panic/user/fault/
  scheduler/task/guard/badptr/multi/timer/TLB/stress QEMU suites remain green.
- User address-space root/leaf teardown is not implemented yet; it is M3.3
  process-loader work. Dead user page tables are still leaked by the current
  feature-gated smoke paths.

## M3.2a native IPC and capability-space evidence (2026-12-17)

- Host tests: 19 ABI and 55 kernel-core tests (74 total). The ABI message is
  exactly 64 bytes; capability spaces retain/release object references and
  reject rights escalation/badge changes; endpoint queues are bounded FIFO with
  badge preservation and scheduler-integrated waiter wakeup; notifications
  coalesce bits and wake all waiters; shared memory tracks mappings.
- Clean-tree `make ci`: exit 0 in 122 s; all four targets and existing M2 QEMU
  suites remain green.
- No kernel process table or capability/IPC syscall is wired yet. Kernel
  process/syscall integration is M3.2b, kernel object syscalls and user IPC
  smoke are M3.2c.

## M3.2b kernel process/capability evidence (2026-12-17)

- Host tests: 20 ABI and 59 kernel-core tests (79 total). The process table
  creates/reuses slots, binds capability spaces, and releases all object
  references on destroy. Handle tests prove raw handles never set bit 31.
- Kernel task-smoke images add a capability self-test that creates a process,
  endpoint, duplicate, and revoke, verifies stale-handle rejection, and destroys
  the process. It passes on x86_32, x86_64, arm32, and arm64.
- Task-smoke image sizes: x86_32 62,836; x86_64 69,680; arm32 139,588; arm64
  143,856 bytes. Normal/panic/user/fault images are unchanged.
- Clean-tree `make ci`: exit 0 (host elapsed 1274 s; the host was heavily
  loaded, so this is not a performance baseline). After a cfg-import warning
  cleanup, an incremental `make ci` passed in 46 s with no warnings and the
  same 79 host tests plus all target smokes.
- User trap-level IPC smoke (current-process lookup through architecture syscall
  entry) is M3.2c. User address-space and endpoint-holding process teardown is
  M3.3.

## M3.2c1 kernel endpoint/notification evidence (2026-12-17)

- Host tests: 20 ABI and 60 kernel-core tests (80 total). The IPC models cover
  queue bounds, badges, receiver/sender wakeup, notification coalescing, and
  non-scheduler signal bits.
- Kernel task-smoke images now print and require both
  `capax: capability self-test ok` and `capax: ipc self-test ok`. The self-test
  creates a process, endpoint capability, sends/receives a tagged message,
  checks badge equality, exercises notification signal/take/WouldBlock, revokes
  both object capabilities, and destroys the process on all four targets.
- Task-smoke image sizes: x86_32 67,640; x86_64 78,768; arm32 139,588; arm64
  152,048 bytes. Normal/panic/user/fault images are unchanged.
- `make ci`: exit 0 in 67 s (incremental full run); all four normal/panic/user/
  fault/scheduler/task/guard/badptr/multi/timer/TLB/stress smokes passed, and the
  task-smoke marker check now requires both capability and IPC self-test lines.
- Still deferred to M3.2c2/M3.3: user-pointer syscalls and copy-to-user,
  message byte ABI, shared-memory mapping, blocking wait paths, reply ordering,
  user trap IPC smoke, process/address-space teardown.

## M3.2c2 user-pointer IPC evidence (2026-12-17)

- Host tests: 21 ABI and 60 kernel-core tests (81 total). Message byte encoding
  round-trips and rejects a length above the inline capacity.
- User validation/copy-to-user exists on x86_32, x86_64, arm32, and arm64;
  endpoint receive and notification wait validate writable ranges before
  consuming queue state.
- The arm64 `task-ipc-smoke` image exits EL0 through the real syscall path:
  endpoint create/send/receive, notification create/signal/wait, capability
  revokes, `capax-user: ipc ok`, exit code 42, then idle scheduling. The task
  also runs the kernel capability and IPC self-tests.
- Task-ipc image: arm64 152,048 bytes. The new target is arm64-only by design;
  the other targets still compile the syscall/copy code.
- `make ci`: exit 0 in 62 s (incremental full run), 81 host tests, all target
  smokes plus the arm64 `task-ipc-smoke` with `capax-user: ipc ok`. The warning
  cleanup gates copy-to-user helpers under `task-smoke` so user-smoke-only
  images stay warning-free.
- Still deferred: blocking waits, shared-memory mapping, reply ordering, and
  process teardown.

## M3.3a static ELF init evidence (2026-12-17)

- Host tests: 21 ABI and 62 kernel-core tests (83 total). ELF64 parsing covers
  valid PT_LOAD segments and entry validation, bad headers/ranges, overlapping
  file/memory bounds, and non-executable entries.
- User init image: static arm64 ELF, 8,496 bytes, entry at USER_CODE_64, with
  separate R+X text and R rodata PT_LOAD segments. The kernel `init-smoke`
  image is 156,144 bytes.
- QEMU arm64 `init-smoke`: initrd is delivered through a generated DTB and
  QEMU loader; the kernel reports module length, maps the ELF with W^X, starts
  the init process, and receives `capax-init: hello` with exit code 42.
- The arm64 boot stack was increased to 128 KiB in BSS after the loader exposed
  an overrun at the original 32 KiB size.
- `make ci`: exit 0 in 80 s (incremental full run), 83 host tests, all target
  builds/smokes plus arm64 `task-ipc-smoke` and `init-smoke`; init logs
  `capax: init starting` and `capax-init: hello`.
- Not yet claimed: spawn/exec/wait, init capabilities/console service, process
  and address-space teardown, x86_64/arm32/x86_32 initrd, and blocking/shared
  memory IPC.

## M3.3b1 user address-space teardown evidence (2026-12-17)

- Host tests remain 21 ABI + 62 kernel-core (83 total); the new verification is
  an architecture/VM kernel self-test.
- `capax: vm self-test ok` runs on x86_32, x86_64, arm32, and arm64 task-smoke
  images: each creates a private user address space, maps one user page,
  destroys the tree, and requires the free-frame count to return to baseline.
- The timer reaper now releases user address spaces after switching away from a
  dead user thread; the M2 multi-task/guard/stress suites continue to pass.
- `make ci`: exit 0 in 57 s (incremental full run), 83 host tests, all target
  smokes plus arm64 `task-ipc-smoke` and `init-smoke`; every task-smoke image
  printed `capax: vm self-test ok`.
- Address-space teardown is private-root only; shared address spaces and
  process-table ownership remain M3.3b2.

## M3.3b2a initrd/process/spawn evidence (2026-12-17)

- Host tests: 21 ABI + 66 kernel-core (87 total). New tests cover initrd
  parsing/find/bounds and process exit status.
- User images: init 8,608 bytes, child 8,496 bytes, initrd archive 17,168 bytes
  with `init` and `child`; kernel init-smoke image 160,240 bytes.
- QEMU arm64 init transcript: `capax-init: hello`, spawn, `capax-child: hello`,
  child exit code 7, init exit code 42. The kernel also prints
  `capax: process self-test ok` after its process-object wait/revoke checks.
- Address spaces remain thread-owned; per-process address-space ownership and
  exec are M3.3b2b. Wait is nonblocking (`WouldBlock`) and the init test polls.
- `make ci`: exit 0 in 91 s (incremental full run), 87 host tests, all target
  smokes plus arm64 `task-ipc-smoke` and `init-smoke`; process self-test ran on
  every task-smoke target.

## M3.3b3/M3.4a runtime/console/shell evidence (2026-12-17)

- Host tests remain 21 ABI + 66 kernel-core (87 total); the new coverage is
  runtime/process integration plus a scripted QEMU interaction.
- User images: init 8,672 bytes, child 8,496 bytes, console service 8,496 bytes,
  shell 8,640 bytes; initrd archive 34,416 bytes with four named entries;
  kernel init-smoke image 160,240 bytes.
- `make init-smoke` boots init -> console service -> shell and observes
  `capax-init: spawned child`, `capax-child: hello`, child exit 7,
  `capax-init: services started`, `capax-console: ready`,
  `capax-shell: ready`, and the `capax> ` prompt.
- `make shell-smoke` drives serial input via QEMU: help with a DEL correction,
  echo, `run child` (exit 7), and exit (shell exit 42, init exit 0). Service
  ordering is deterministic through the console endpoint FIFO; direct kernel
  diagnostics can interleave with service output.
- Console/endpoint reads are polled (busy spinning), not blocking. Exec,
  service restart, shared memory/blocking IPC, and non-arm64 user images remain
  open.
- `make ci`: exit 0 in 95 s (incremental full run), 87 host tests, all target
  smokes plus arm64 `task-ipc-smoke`, `init-smoke`, and `shell-smoke`.

## M3.3b2b exec evidence (2026-12-17)

- Host tests remain 21 ABI + 66 kernel-core (87 total); the new coverage is
  arm64 process/exec integration.
- Shell image 8,664 bytes, initrd 34,440 bytes, init-smoke kernel 160,240 bytes.
- `make exec-smoke` sends `exec child` at the shell prompt. The process keeps
  its console capabilities, the child image prints `capax-child: hello` through
  the console service, exits 7, the init supervisor observes `shell exit=7`,
  and init exits 0.
- Old address-space teardown is performed after TTBR0 switch; failure paths
  preserve the old image. Process-owned address spaces, service restart,
  blocking reads, and shared memory remain open.
- `make ci`: exit 0 in 96 s (incremental full run), 87 host tests, all target
  smokes plus arm64 `task-ipc-smoke`, `init-smoke`, `shell-smoke`, and
  `exec-smoke`.

## M3.2c3a shared-memory evidence (2026-12-17)

- Host tests: 22 ABI + 67 kernel-core (89 total). Added shared-window ABI
  coverage and a capability bootstrap-generation reset test.
- Images: shared child 4,392 bytes; initrd 38,920 bytes with five entries;
  init-smoke kernel 164,336 bytes.
- Kernel self-test: `capax: shared-memory self-test ok` (create/revoke one-page
  object returns the free-frame count to baseline).
- Init transcript: `capax-init: shared memory ok` after spawning the `shared`
  child with one SharedMemory capability; the child maps and writes the magic,
  exits 7, and init verifies it. Teardown runs while the parent still maps the
  page.
- Mapping is arm64-only, one shared mapping per process, fixed virtual window,
  no unmap/remap or capability transfer over IPC yet. Blocking IPC remains
  M3.2c3b.
- `make ci`: exit 0 in 50 s (incremental full run), 89 host tests, all target
  smokes plus arm64 `task-ipc-smoke`, `init-smoke`, `shell-smoke`, and
  `exec-smoke`.

## M3.2c3b blocking IPC evidence (2026-12-17)

- Host tests remain 22 ABI + 67 kernel-core (89 total); host wait-queue tests
  already cover scheduler wake transitions, and the new kernel integration is
  exercised by user waits.
- Images: notifier child 4,352 bytes; initrd 43,376 bytes with six entries;
  init-smoke kernel 164,336 bytes.
- `make init-smoke` logs `capax-init: notification wait ok` after init blocks
  in notification wait while the notifier child signals bits 0b101 and exits 7.
- `make shell-smoke`/`make exec-smoke` pass with blocking endpoint send/recv and
  blocking process wait. Console service remains nonblocking on endpoints to
  poll serial input.
- Blocking is arm64-first; other targets ignore the flag and remain
  nonblocking. No timeouts/reply ordering yet.
- `make ci`: exit 0 in 84 s (incremental full run), 89 host tests, all target
  smokes plus arm64 `task-ipc-smoke`, `init-smoke`, `shell-smoke`, and
  `exec-smoke`.

## M3.5a CPU topology evidence (2026-12-17)

- Host tests: 23 ABI + 67 kernel-core (90 total). Added bounded CPU-list and
  CPU-start-method BootInfo coverage.
- `make smp-smoke` boots x86_32, x86_64, arm32, and arm64 with QEMU `-smp 2`
  and `-smp 4`; each run prints `capax: cpus=2/4`, the matching `start=apic`
  or `start=psci`, and CPU hardware ids.
- FDT path: QEMU virt DTB has `/cpus` with `cpu@0`/`cpu@1`, `reg`, and
  `enable-method = "psci"`. The custom arm64 DTB now emits CPU nodes for initrd
  boot; before that fix it reported `cpus=0 start=unknown`.
- x86 path: PVH `rsdp_paddr`/MADT and Multiboot1 low-memory RSDP scan both
  report `start=apic` and the enabled CPU ids.
- Secondary vCPUs are not executing kernel code yet; M3.5b-M3.5g cover AP
  bring-up, per-CPU state, IPI/TLB, concurrency stress, and the gate review.
- `make ci`: exit 0 in 102 s (incremental full run), 90 host tests, all target
  smokes including the 2/4-vCPU `smp-smoke` matrix.

## M3.5b AP bring-up evidence (2026-12-17)

- Host tests remain 23 ABI + 67 kernel-core (90 total).
- Images: arm64 normal kernel 102,896 bytes and init-smoke kernel 168,432 bytes;
  four secondary stacks add 64 KiB of BSS.
- `make ap-smoke` boots arm64 with `-smp 2` and `-smp 4`; CPU1..3 print
  `capax: cpu N online`, and the boot CPU prints `capax: smp online=2/4 boot=0`.
- `make ap-init-smoke` runs initrd + shared memory + notification + console +
  shell with two vCPUs while CPU1 is online.
- Non-arm64 targets still report `smp online=1` with `-smp 2/4`; their AP
  bring-up is M3.5d/M3.5e. Per-CPU timer/GIC, scheduler, IPIs, and TLB
  shootdown are still open.
- `make ci`: exit 0 in 77 s (incremental full run), 90 host tests, and all
  target smokes including the AP online checks.

## M3.5c1 per-CPU timer evidence (2026-12-17)

- Host tests remain 23 ABI + 67 kernel-core (90 total).
- `make ap-smoke` with two vCPUs requires CPU1 `capax: cpu 1 timer ok` and
  `capax: smp ap_timers=1`; with four vCPUs it requires CPU3 `timer ok` and
  `ap_timers=3`.
- `make ap-init-smoke` runs initrd/shared-memory/notification/console/shell with
  two vCPUs while CPU1 is taking timer interrupts.
- The boot CPU scheduler and all previous timer/task smokes still pass through
  the shared GIC/timer module. Image sizes at this increment: normal arm64
  kernel 102,896 bytes, init-smoke kernel 176,624 bytes.
- `make ci`: exit 0 in 63 s (incremental full run), 90 host tests, and all
  target smokes including AP timer evidence.
- Still open: per-CPU run queues/current-thread scheduling, reschedule IPIs,
  x86/arm32 AP bring-up, TLB shootdown, and cross-core stress.

## M3.5c2 per-CPU scheduler evidence (2026-12-17)

- Host tests: 23 ABI + 71 kernel-core (94 total). New SmpScheduler tests cover
  independent per-CPU currents, owner-CPU wakeups, per-CPU round-robin queues,
  and reclamation excluding current/idle across all CPUs.
- `make smp-sched-smoke` boots arm64 with `-smp 2` and `-smp 4`; workers pinned
  to CPU1..N print `capax: cpu N sched worker` and the CPU0 waiter prints
  `capax: smp sched ok`.
- `make ap-init-smoke` still passes with APs scheduling idle threads while the
  boot CPU runs init/shared-memory/notification/shell.
- Locking remains transitional: one global `IrqLock<SmpScheduler>` protects the
  thread table and all per-CPU run queues. Reschedule IPI and the lock split
  are still open.
- `make ci`: exit 0 in 81 s (incremental full run), 94 host tests, and all
  target smokes including `smp-sched-smoke`.

## M3.5c3 reschedule IPI evidence (2026-12-17)

- `make smp-sched-smoke` with two vCPUs requires exactly `capax: smp ipi=1`;
  with four vCPUs it requires `capax: smp ipi=3`, one handled SGI per remotely
  created AP worker.
- Remote thread creation and wake call `kick_cpu`; the target CPU handles the
  SGI and reschedules without advancing its timer tick.
- GIC/timer, AP online, per-CPU scheduler, init/shell, and task smokes remain
  green. Host tests remain 94 (23 ABI + 71 kernel-core).
- `make ci`: exit 0 in 63 s (incremental full run), 94 host tests, and exact
  IPI-count markers.

## M3.5d1 x86_64 AP bring-up evidence (2026-12-17)

- `make ap-smoke` boots x86_64 with `-smp 2` and `-smp 4`; CPU1..3 print
  `capax: cpu N online` and the boot CPU prints `capax: smp online=2/4`.
- The x86_64 PIT/PIC scheduler smokes still pass with the local APIC enabled
  and APs online. Host tests remain 94 (23 ABI + 71 kernel-core).
- x86_64 APs currently park in `cli; hlt`: no local timer, IDT/TSS, IPI, or
  scheduler participation yet.
- `make ci`: exit 0 in 64 s (incremental full run), 94 host tests.

## M3.5d2 x86_64 per-CPU timer/scheduler evidence (2026-12-17)

- `make smp-sched-smoke` now covers x86_64 as well as arm64. With 2 vCPUs it
  requires pinned AP workers and `capax: smp ipi=1`; with 4 vCPUs it requires
  `capax: smp ipi=3` and workers on CPU1..3.
- x86_64 APs run a 100 Hz QEMU LAPIC timer and per-CPU scheduler idle threads;
  BSP PIT scheduling continues to pass.
- Host tests remain 94 (23 ABI + 71 kernel-core).
- `make ci`: exit 0 in 63 s (incremental full run).
- Still open: per-AP x86_64 TSS/user-mode scheduling, arm32/x86_32 AP bring-up,
  TLB shootdown, scheduler lock split, and stress.

## M3.5e1 arm32/x86_32 AP bring-up evidence (2026-12-17)

- `make ap-smoke` now requires AP online markers and `smp online=2/4` on all
  four targets: arm64 PSCI, x86_64 INIT/SIPI, arm32 PSCI, x86_32 INIT/SIPI.
- x86_32 maps LAPIC at the supervisor fixmap 0xF0000 and keeps PIT/PIC
  scheduling working while APs are online.
- Host tests remain 94 (23 ABI + 71 kernel-core).
- `make ci`: exit 0 in 65 s (incremental full run).
- 32-bit APs are only online/parked; per-CPU timer/vector/scheduler work
  remains.

## M3.5e2 32-bit per-CPU scheduler evidence (2026-12-17)

- `make smp-sched-smoke` now covers all four targets with 2 and 4 vCPUs and
  exact `capax: smp ipi=1/3` markers.
- x86_32 APs run LAPIC timers and ICR IPIs through the LAPIC fixmap.
- arm32 APs run GIC generic timers and SGI IPIs; timer-ok announcement is made
  by the AP idle thread, not from the timer IRQ.
- Host tests remain 94 (23 ABI + 71 kernel-core).
- `make ci`: exit 0 in 60 s (incremental full run).
- Remaining: per-AP x86 TSS/user mode, TLB shootdown, scheduler lock split,
  parallel loader/exec/exit and IRQ/TLB stress.

## M3.5f1 cross-core TLB shootdown evidence (2026-12-18)

- `make smp-sched-smoke`: all four targets report
  `acks=matched=online` at 2/4 vCPUs; the async self-test acks every CPU and
  the match mask confirms the local flush ran.
- `make smp-tlb-smoke`: at this increment, real user-stack unmapping/fault with
  2 and 4 vCPUs on arm64, x86_64, and x86_32; every run reports `acks=online`
  and `matched=1`.
- `make task-tlb-smoke` remains green on all four targets at one vCPU.
- Host tests remain 94 (23 ABI + 71 kernel-core).
- `make ci`: exit 0 in 73 s (incremental full run), no warnings.
- Follow-up: arm32 four-vCPU user-task TLB stress exposed a shared IRQ-mode
  stack; fixed by f2a (per-CPU IRQ stacks).

## M3.5f2a arm32 per-CPU IRQ stacks evidence (2026-12-18)

- Root cause found: arm32 IRQ handlers execute in IRQ mode on a single global
  16 KiB stack; four CPUs corrupted each other's handler/context frames.
- Fix: four per-CPU 16 KiB IRQ stacks, initialized on the BSP and each AP
  before vectors/timer enable.
- arm32 `task-timer-smoke` `-smp 4`: 6/6 passes; arm32 real user-page TLB
  stress `-smp 4`: 6/6 passes.
- `make smp-tlb-smoke`: now all four targets with 2/4 vCPUs.
- Host tests remain 94 (23 ABI + 71 kernel-core).
- `make ci`: exit 0 in 61 s (incremental full run), no warnings.

## M3.5f2b cross-core wakeup and locking evidence (2026-12-18)

- `make smp-ipc-smoke`: arm64, 2/4 vCPUs; CPU1 worker observes the CPU0 user
  thread `Blocked`, signals the notification, and the user retries to success.
  Required ordering: signal cpu=1 -> user ok -> exit code 42.
- Host tests: 95 (23 ABI + 72 kernel-core), including
  `concurrent_adds_and_releases` and the new
  `concurrent_last_release_has_one_winner`.
- Locking inventory: `docs/locking.md` records `KERNEL -> SCHEDULER` ordering,
  leaf locks, IRQ discipline, and the remaining global-lock limitations.
- `make ci`: exit 0 in 95 s, no warnings.
- Limits: blocking waits are arm64-first; the wakeup test uses a kernel test
  worker, not a second user process.

## M3.5f2c per-AP TSS and multi-CPU user-mode evidence (2026-12-18)

- `make smp-user-smoke`: all four targets, 2/4 vCPUs; one user thread per
  online CPU, each with its own process/address space. Required N
  `capax-user: hello` and N `capax: task exit code=42` markers.
- x86_32: 9-entry GDT with four TSS descriptors; x86_64: 13-entry GDT with
  four 16-byte TSS descriptors and per-CPU double-fault stacks. Both load the
  per-AP TSS selector with `ltr`.
- arm64: APs switch to shared user vectors at timer tick 3, before timer-ok.
- `make ci`: exit 0 in 73 s, 95 host tests, no warnings.
- Limits: each AP user thread has its own process/address space; loader/exec
  stress and cross-target blocking IPC are still pending.

## M3.5f2d parallel loader/exec/exit stress evidence (2026-12-18)

- `make smp-exec-smoke`: arm64 initrd stress, 2/4 vCPUs, 4/8 processes.
- Each process starts from the `execstress` ELF, calls `exec("child")`, prints
  the child marker, and exits code 7.
- Required counts: 4 execstress starts / child messages / exit-7 markers at
  2 vCPUs; 8 of each at 4 vCPUs.
- `make ci`: exit 0 in 81 s, 95 host tests, no warnings.
- Limits: arm64-first initrd/exec path; one exec hop per process; initial ELF
  loads are serial on the boot CPU, exec loads run concurrently on CPUs.

## M3.5f2e cross-target blocking IPC evidence (2026-12-18)

- `make smp-ipc-smoke`: arm64, x86_64, x86_32, arm32, 2/4 vCPUs.
- CPU0 user thread blocks on a real notification; CPU1 kernel worker waits for
  `Blocked`, signals, and the reschedule IPI wakes CPU0. Required sequence:
  signal cpu=1 -> `capax-user: smp ipc ok` -> exit 42.
- arm32 SVC now saves/restores the full scheduler TrapFrame, including USR
  SP/LR; blocking passes the full frame to `block_current`.
- `make ci`: exit 0 in 39 s, 95 host tests, no warnings.
- Limits: kernel worker is the signal source; endpoint blocking and a second
  user process are not yet cross-core tested.

## M3.5f2f cross-core IRQ/TLB stress evidence (2026-12-18)

- `make smp-irq-tlb-smoke`: arm64, x86_64, x86_32, arm32; 2/4 vCPUs.
- 64 CPU0-initiated cross-core TLB shootdowns; each required all online CPUs
  to acknowledge and match the kernel root.
- Every round also posted a reschedule IPI to an AP; AP workers remained
  runnable under timer preemption so IPI handling executed under load.
- Required marker: `capax: smp irq tlb stress ok rounds=64 cpus=N ipi=M` with
  M > 0. Observed IPI counts vary with timing (e.g. 65/67 on arm64).
- `make ci`: exit 0 in 89 s, 95 host tests, no warnings.
- Limits: single TLB initiator; multi-initiator polling path not stressed.

## M3.5 gate closure evidence (2026-12-18)

- Final `make ci`: exit 0 in 27 s, 0 warnings, 95 host tests (23 ABI + 72
  kernel-core), all four kernel builds and the complete smoke/SMP matrix.
- All four targets: 2/4 vCPU topology/AP bring-up, per-CPU scheduler/timer/stacks,
  cross-core notification wakeup, TLB shootdown, user-on-AP and IRQ/TLB stress.
- arm64 initrd loader/exec/exit stress: 4/8 processes at 2/4 vCPUs.
- Gate review mapping and accepted limits: ADR-0041.
- M3.5 is GREEN; M4a may begin; no M4a code started.

## M3.5h scheduler lock split evidence (2026-12-18)

- Replaced `IrqLock<SmpScheduler>` with `THREADS: IrqLock<ThreadTable<64>>` and
  per-CPU `RUNQUEUES: [IrqLock<RunQueue>; MAX_CPUS]`.
- Lock order: `KERNEL -> THREADS -> RUNQUEUES[cpu]`; no path takes a run-queue
  then the thread table.
- Host tests: 96 (23 ABI + 73 kernel-core), including the new block-only-running
  thread-state test.
- Full SMP smoke suite on all four targets at 2/4 vCPUs; `make ci`: exit 0 in
  116 s, 0 warnings.
- Limits: `THREADS` remains a global narrower lock; `KERNEL` split (M3.5i) and
  concurrent TLB hardening (M3.5j) remain.

## M3.5i preparation evidence (2026-12-18)

- `ObjectTable::release_report`: final-reference payload report; host test
  verifies first release reports nothing and final release reports kind/index.
- `CapabilitySpace::revoke_report` and `release_all_report`: host tests verify
  per-capability and bulk teardown reports.
- Host tests: 99 (23 ABI + 76 kernel-core).
- `make ci`: exit 0 in 125 s, 0 warnings.
- Target process/capability/object lock design documented; global `KERNEL` lock
  still present in this preparatory step.

## M3.5i process/capability/object lock split evidence (2026-12-18)

- Removed the global `KERNEL` lock; introduced `PROCESSES`, per-process
  `CAPS[p]`, and `OBJECTS` locks with order `PROCESSES -> CAPS[p] -> OBJECTS`.
- Per-process child wait queues, Process-object final-release/exit teardown, and
  final-reference cleanup for endpoint/notification/shared payloads.
- Host tests: 99 (23 ABI + 76 kernel-core), including release-report tests.
- `task-smoke` capability/IPC/process/shared-memory/VM self-tests pass on all
  four targets; full SMP matrix at 2/4 vCPUs passes.
- `make ci`: exit 0 in 80 s, 0 warnings.
- Limits: `PROCESSES`/`OBJECTS` remain global domain locks and endpoint IPC
  serializes on `OBJECTS`; concurrent TLB initiators (M3.5j) remain.

## M3.5j multi-initiator TLB evidence (2026-12-18)

- GICv2 `GICC_IAR` source-CPUID bug fixed on arm64 and arm32: raw IAR is
  written to `GICC_EOIR`; dispatch uses `raw & 0x3ff`.
- `smp-tlb-multi-smoke`: every online CPU initiates concurrently; 64 rounds per
  initiator; reschedule-IPI load; exact ACK/matched totals required.
- All four targets at 2/4 vCPUs: 8 success lines in the final CI (2-vCPU
  `shoots=128`, 4-vCPU `shoots=256`).
- `make ci`: exit 0 in 120 s, 0 warnings, 99 host tests.
- Limits: TLB request lock remains global per-request; no per-object endpoint
  locks. See ADR-0045.

## M3.5 reopened gate closure (2026-12-18)

- ADR-0046 closes the ADR-0042 reopened gate GREEN after M3.5h (scheduler lock
  split), M3.5i (process/capability/object lock split), and M3.5j
  (multi-initiator TLB hardening).
- Final `make ci`: exit 0 in 120 s, 0 warnings, 99 host tests (23 ABI + 76
  kernel-core), four kernel builds, and the complete smoke/SMP matrix.
- `make smp-tlb-multi-smoke`: all four targets at 2/4 vCPUs; eight success
  lines.
- `make task-smoke`: capability, IPC, process, shared-memory, and VM self-tests
  pass on all four targets.
- M3.5 is GREEN; M4a is unblocked and no M4a code has been started.

## M4a.1 boot/device discovery evidence (2026-12-18)

- `make ci`: exit 0 in 133 s, 0 warnings, 100 host tests (24 ABI + 76
  kernel-core), all four kernel builds, and the full smoke/SMP matrix.
- arm32 and arm64 boot summaries report 32 `virtio,mmio` transports; the first
  descriptor is `base=0xa000000 len=0x200 irq=48` (GIC INTID).
- arm64 init, shell, exec, SMP-exec, and AP-init tests pass with QEMU's real DTB
  and the `capax.initrd` bootarg handoff.
- Scope limit: discovery only; no device capability, MMIO mapping, IRQ
  delivery, DMA, or VirtIO driver yet. See ADR-0047 and `docs/m4a-plan.md`.

## M4a.2 capability transport evidence (2026-12-18)

- `make ci`: exit 0 in 143 s, 0 warnings, 103 host tests (24 ABI + 79
  kernel-core), all four kernel builds, and the full smoke/SMP matrix.
- Kernel self-test (`capax: capability-transfer self-test ok`) and user init
  self-test (`capax-init: capability transfer ok`) run on all four targets;
  init, shell, exec, and AP-init smokes require the user marker.
- Host tests cover one-capability queue metadata, normal-receive refusal,
  `CapabilitySpace::take`, and the transfer whitelist; the kernel self-test
  verifies queued shared-memory frames are released only when the endpoint is
  destroyed.
- x86_64 boot stack finding: the 32 KiB stack overflowed when ObjectState grew;
  all boot stacks are 128 KiB and the full matrix passes (ADR-0049).
- Limits: one capability per message; endpoint/notification/shared-memory only;
  process/thread/address-space capabilities are not transferable; endpoint
  reference cycles are bounded but possible. See ADR-0048.

## M4a.3a device discovery/MMIO evidence (2026-12-18)

- `make ci`: exit 0 in 149 s, 0 warnings, 104 host tests (25 ABI + 79
  kernel-core), all four kernel builds, and the full smoke/SMP matrix.
- Kernel self-test on all four targets: DeviceDirectory create/count,
  exclusive claim/reclaim, and claim cleanup (`capax: device self-test ok`).
- arm64 init device manager: enumerates 32 transports, maps each device page,
  reads VirtIO DeviceID, finds GPU (16) and input (18) under
  `tools/qemu.py --visual`; `make m4a-probe-smoke` requires the GPU/input and
  probe-done markers. Normal init/shell/exec/AP-init runs require the no-device
  probe-done marker.
- A mapped device MMIO address passed to `endpoint_send` returns
  `InvalidAddress`; device pages are rejected by normal user-memory copy
  validation and skipped by address-space teardown.
- Limits: arm64 mapping only; no IRQ/DMA/surface mapping, unmap, or hotplug;
  page-granular MMIO grants can share a QEMU virt page. See ADR-0050.

## M4a.3b1 DMA/surface evidence (2026-12-18)

- `make ci`: exit 0 in 58 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, and the full smoke/SMP
  matrix.
- Kernel self-test on all four targets: one-page DMA and four-page surface
  create/release with frame-count checks (`capax: dma self-test ok`).
- arm64 init/shell/exec/AP-init and `m4a-probe-smoke` require
  `dma buffer mapping ok` and `surface mapping ok`. The init test maps a
  300-page 640x480x4 surface and writes/reads a page at the end of the
  contiguous range.
- Limits: no unmap; one mapping per window per process; 2 MiB surface maximum;
  arm64 mapping only; contiguous allocation can fail; no IRQ/IOMMU yet. See
  ADR-0051.

## M4a.3b2 device IRQ evidence (2026-12-18)

- `make ci`: exit 0 in 149 s, 0 warnings, 105 host tests (26 ABI + 79
  kernel-core), all four kernel builds, 124 smoke OK results, 22 aarch64
  kernel `capax: device irq self-test ok` markers, and 5 user
  `capax-init: device irq path ok` markers.
- Kernel self-test: software injection through the real `handle_spi` path,
  pending wait/ack, and GIC SPI enable/target register readback. The target
  check is skipped on QEMU's uniprocessor GICv2 because its `ITARGETSR`
  registers are RAZ/WI; SMP task smokes verify the programmed target.
- Init on arm64 exercises a non-blocking user wait returning `WouldBlock` and
  a successful ACK on the first claimed transport.
- The first live device-generated GIC SPI and blocking wake are validated by
  the first VirtIO control request in M4a.4. This increment does not claim live
  device IRQ delivery yet.

## M4a.4 virtio-mmio/display evidence (2026-12-18)

- `make ci`: exit 0 in 31 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, 125 `capax-smoke: OK`
  results.
- `m4a-display-smoke`: QMP screendump 640x480 verified with four pixels
  (top-left red, top-right green, bottom-left blue, bottom-right white); the
  display service printed the first live `capax-display: irq ok` from a real
  GIC SPI.
- Init hands the GPU Device capability to the display service and revokes its
  own GPU capability; init/shell/exec/AP-init tests without a GPU still pass.
- The QMP runner parses PPM directly and uses no host image library. The
  screenshot is a generated artifact in `out/arm64/display.ppm`.
- Limits: arm64 modern virtio-mmio, QEMU launched with
  `virtio-mmio.force-legacy=false`, fixed test pattern, no terminal surface/
  damage protocol yet, no input service/QMP key injection yet, no error
  recovery beyond reset. See ADR-0053.

## M4a.5 virtio-input/input evidence (2026-12-18)

- `make ci`: exit 0 in 31 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, 126 `capax-smoke: OK`
  results.
- `m4a-input-smoke`: QMP `send-key` qcode `a` after `capax-input: ready`;
  live `capax-input: irq ok`; raw key events `type=1 code=30 value=1` and
  `value=0` (Linux KEY_A). The input service forwards `MSG_INPUT_EVENT`
  messages on the init-owned endpoint for M4a.6.
- Init hands the keyboard Device capability and event endpoint to the input
  service and revokes its own keyboard Device capability. The shell/console
  never receive either.
- QMP runner `--script` actions now support raw QMP commands; `send-key` is
  exercised alongside the existing screendump path.
- Limits: raw event transcript only; no terminal consumer or key-to-text
  mapping yet; one keyboard/seat; EV_KEY only; arm64 modern virtio-mmio. See
  ADR-0054.

## M4a.6 terminal/visual shell evidence (2026-12-18)

- `make ci`: exit 0 in 33 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, 127 `capax-smoke: OK`
  results.
- `m4a-terminal-smoke`: QMP `keys` types `help` (5 keys), waits for the help
  transcript, then types `echo hi` (8 keys). The terminal transcript contains
  `capax-terminal: out capax-shell: ready`,
  `capax-terminal: out capax> help`,
  `capax-terminal: out commands: help, echo <text>, run <image>, exec <image>, exit`,
  `capax-terminal: out capax> echo hi`, `capax-terminal: out hi`, and three
  `capax-terminal: prompt` markers. The QMP screendump is 640x480 with two
  pixel checks (a known `f` glyph pixel and a black background pixel).
- The framebuffer shows the prompt, `help` output, `echo hi` output, and the
  final prompt with cursor. The transcript and framebuffer are consistent.
- The terminal remaps 95 ASCII glyphs (0x20..=0x7e), 8x16 rows, from the
  public-domain `font8x8` source with rows doubled; glyph data is 1520 bytes.
- The display service now shares the surface capability and a private damage
  endpoint with the terminal; the terminal commits dirty rectangles. The
  display remains the only GPU/scanout owner. Partial damage transfers use the
  guest offset `(y*640+x)*4`; this fixed a real duplicate-row bug exposed by the
  terminal screendump.
- Init enters the terminal/visual path only with both GPU and keyboard. The
  M4a.4 `m4a-display-smoke` now runs `--gpu-only` and still verifies four
  quadrant pixels; `m4a-probe-smoke` and `m4a-input-smoke` verify terminal
  startup and input coexistence.
- The shell receives only a send-only terminal output capability
  (`SEND|DUPLICATE`) and its own input endpoint; it never receives GPU,
  keyboard, surface, display control, or raw-event receive capabilities. The
  terminal is the only receiver of the shared input/output endpoint.
- Limits: one full-screen 640x480 surface/terminal; arm64 modern virtio-mmio;
  no multi-screen scrollback navigation, mouse, resize, compositor, or Unicode;
  QMP `keys` does not synthesize Shift/uppercase. See ADR-0055.

## M4a.7 x86_64 visual-stack evidence (historical, 2026-12-18; polling superseded below)

- `make ci`: exit 0 in 56 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, 133 `capax-smoke: OK`
  results.
- x86_64 `m4a-terminal-smoke-x86_64`: QMP keys type `help` then `echo hi`;
  terminal transcript lines, three `capax-terminal: prompt` markers, and a
  640x480 screendump with two pixel checks. The x86_64 framebuffer image is
  pixel-identical to the arm64 terminal image.
- x86_64 `m4a-display-smoke-x86_64`: GPU-only `virtio-gpu-pci` display service,
  QMP 640x480 screendump with four quadrant pixel checks, 2-pixel terminal
  checks on the other path; no VGA fallback (runner passes `-vga none`).
- x86_64 `m4a-input-smoke-x86_64`: input service polling, QMP `send-key` qcode
  `a`, raw KEY_A code 30 down/up, and `capax-input: poll ok`.
- x86_64 `init-smoke-x86_64` and `shell-smoke-x86_64`: initrd init, shared/
  notification/capability-transfer/DMA/surface/device probe, serial console
  and native shell.
- x86_64 device discovery: 2 virtio-pci functions, BAR4 at 0xfe000000/0xfe004000
  (QEMU firmware assignment), 8-page device-window stride, 16 KiB BAR map,
  PCD|PWT device pages, DeviceDescription syscall. Completion is polled; the
  device IRQ syscall has no x86_64 interrupt source.
- Limits: x86_64 polling/no PCI/MSI/IOAPIC, one 640x480 surface/terminal,
  ASCII, no mouse/resize/compositor, no multi-screen scrollback, init remains
  the device manager, x86_64 exec-smoke absent; some SMP/AP smokes arm64-only.
  M4a is accepted by ADR-0057. See ADR-0056.

## M4a post-acceptance remediation evidence (2026-12-18)

- `make ci`: exit 0 in 178 s (full rebuild after the kernel import change),
  0 warnings, 105 host tests (26 ABI + 79 kernel-core), four kernel builds,
  136 `capax-smoke: OK` results.
- x86_64 virtio-pci normal completion uses PCI INTx via the 8259 PIC, not
  polling. x86_64 display/input report `irq ok`; init reports
  `capax-init: device irq path ok`. QMP display (4-pixel), input, terminal
  (Shifted transcript + 640x480 screendump), and scrollback targets pass. The
  GPU/input INTx line is shared; display/input tolerate spurious wakes.
- Separate device managing: arm64 and x86_64 init-smoke assert
  `capax-init: device manager started` and `capax-dmanager: ready` before
  `capax-init: device probe done`. The manager owns the DeviceDirectory and
  exclusive claims; init retains mapping/probe policy.
- Terminal scrollback: arm64 and x86_64 `m4a-terminal-scrollback-smoke` each
  fill more than one screen with repeated `help` output, then QMP PageUp/PageDown
  exercise the history view and emit `scrollback up`/`scrollback down` markers.
- Shift: QMP chords send Shift for uppercase/symbols. `m4a-terminal-smoke`
  types `echo Hello, World!` and verifies the transcript line; both
  architectures pass.
- x86_64 exec: `exec-smoke-x86_64` replaces the shell image with the child,
  prints `capax-child: hello`, shell exit=7, and task exit codes 7/0.
- Limits: no MSI-X/IOAPIC, one-shot (not restartable) manager, eight-screen
  history, no mouse/compositor/Unicode/multi-terminal, and some SMP/AP smokes
  remain arm64-only. M4a remains accepted (ADR-0057).

## Allwinner H3 / Orange Pi PC QEMU board evidence (board-like test, not the user target; 2026-12-18)

- `make ci`: exit 0 in 169.5 s (full rebuild after H3 platform changes),
  0 warnings, 105 host tests, four baseline kernel builds plus arm32 H3, 137
  `capax-smoke: OK` results.
- `h3-smoke`: QEMU 9.2.1 `-M orangepi-pc -cpu cortex-a7 -m 1G`, H3 UART0
  serial output, `capax: boot OK`, `capax: mmu=wx`, synthetic BootInfo
  `memory_regions=2 usable_bytes=1071644672`, `cpus=1 start=unknown`,
  `smp online=1 boot=0`. The CI run booted in about 146 ms.
- The H3 target uses the Allwinner UART0 at 0x01c28000, GICD 0x01c81000,
  GICC 0x01c82000 and RAM 0x40000000..0x80000000. The first 2 MiB is reserved;
  the kernel links at 0x40200000.
- Limits: no H3 DTB/initrd, arm32 user-mode init/shell, SD/storage/filesystem,
  display/framebuffer, USB/input, EMAC/network, audio, H3 SMP, or physical
  Orange Pi PC/One validation. QEMU H3 device models are present but unused by
  capax drivers.

## M4b.1 virtio-blk block-service probe evidence (2026-12-18)

- QEMU arm64 `virt` with a 1 MiB raw disk via `-drive ... -device
  virtio-blk-device`; init discovers device id 2 and spawns the arm64 `block`
  service. The service prints `virtio mmio ok`, `queue ok`,
  `capacity 2048` sectors and `ready`.
- `make ci`: exit 0 in 51.2 s (incremental), 0 warnings, 105 host tests, 138
  `capax-smoke: OK` results including `m4b-block-smoke-arm64`.
- Limits: capacity read only; no block request/response I/O, no filesystem, no
  persistent files or shell file commands; block service arm64-only.
- Target note: current board target is Orange Pi Zero 3 / H618 64-bit
  (ADR-0063); QEMU arm64 virt is the pre-hardware path because QEMU has no H618
  model. H3 QEMU is an arm32 board-like test.

## M4b.2 persistent CAPAXFS and graphical shell evidence (2026-12-18)

- QEMU arm64 `virt` with virtio-gpu/input and a 1 MiB virtio-blk raw disk: the
  graphical terminal shell is driven by QMP with `save hello world`, `cat
  hello`, `ls` and `echo done`. The run produces `capax-fs: mounted`,
  `capax-fs: ready`, shell output `saved`, `world`, `hello`, and a 640x480
  screendump at `out/arm64/fs-terminal.ppm`.
- A second QEMU boot with the same disk image runs `cat hello` and `ls` and
  verifies the file survived. Host-side checks assert sector 0 starts with
  `CAPAXFS1` and sector 1 starts with `world\n`.
- `make m4b-block-smoke` also verifies the direct block-service write/read
  self-test (sector 2047) from the host.
- Final `make ci`: exit 0 in 231.1 s (full rebuild), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), 140 smoke OK results.
- Limits: CAPAXFS is a flat 16x512-byte demo filesystem without directories,
  permissions, free-sector allocation, concurrency, fsck or journaling; the
  shell is an 80x30 graphical terminal, not a desktop environment; block and
  filesystem services are arm64 QEMU virt only; network, audio and H618 physical
  bring-up remain.
- Target note: current board target is Orange Pi Zero 3 / H618 64-bit
  (ADR-0063); QEMU arm64 virt is the pre-hardware path because QEMU has no H618
  model. H3 QEMU remains an arm32 board-like test.

## M4c.1 virtio-net ARP/ICMP evidence (2026-12-18)

- QEMU arm64 `virt` with user-mode networking (`-netdev user,id=capaxnet
  -device virtio-net-device,netdev=capaxnet`): the init-spawned `net` service
  reads MAC `52:54:00:12:34:56`, configures RX/TX queues, receives an ARP reply
  from gateway MAC `52:55:0a:00:02:02`, and completes an ICMP echo request/reply
  (`capax-net: arp ok`, `capax-net: icmp ok`, `capax-net: io ok`).
- `make m4c-net-smoke` passes. Final `make ci`: exit 0 in 58.8 s (incremental),
  0 warnings, 105 host tests, 141 smoke OK results including the new net smoke.
- Limits: self-test only, no network API consumer, DHCP, DNS, UDP, TCP, HTTP,
  IPv6 or socket layer; x86_64 net has transport support but no smoke; H618
  GMAC/Ethernet and board clocks/PHY are not implemented.
- Target note: current board target remains Orange Pi Zero 3 / H618 64-bit;
  QEMU arm64 virt is the pre-hardware path; H3 remains an arm32 board-like test.

## M4d.1 virtio-snd playback evidence (2026-12-18)

- QEMU arm64 `virt` with a `wav` audio backend: init-spawned audio service
  reads `streams 2`, configures stream 0 S16/48000 stereo (16384-byte buffer,
  4096-byte periods), queues sixteen 440 Hz periods on TX and checks all
  control responses; `capax-audio: tone ok`, `stop ok`, `release ok`, `ready`.
  Host check reads the WAV: stereo/16-bit, 15,052 frames, sample range +/-8000.
  Captured sample: `docs/audio/audio-tone.wav`.
- `make m4c-audio-smoke` passes. `make m4c-audio-demo` uses coreaudio by default
  for an audible tone.
- Final `make ci`: exit 0 in 57.1 s (incremental), 0 warnings, 105 host tests,
  142 smoke OK results including the new audio smoke.
- Limits: playback self-test only; no audio API consumer, capture, mixer,
  volume/jack, other formats, x86_64 audio smoke or H618 codec.
- Target note: current board target remains Orange Pi Zero 3 / H618 64-bit;
  QEMU arm64 virt is the pre-hardware path; H3 remains an arm32 board-like test.

## M4e.1 desktop shell evidence (2026-12-18)

- QEMU arm64 `virt` visual + block: a `desktop` initrd starts the desktop service
  with panel, launcher icons, taskbar and a 64x20 terminal window. QMP types
  `help`, `save hello world`, `cat hello`, `ls` and verifies shell output,
  filesystem results and a 640x480 screendump with four pixel checks (top panel,
  title bar, terminal interior, bottom panel). Screenshot:
  `docs/images/m4e-desktop-shell.png`.
- The normal 80x30 terminal tests, filesystem persistence, network, audio and
  all baseline targets remain green.
- Final `make ci`: exit 0 in 57.2 s (incremental), 0 warnings, 105 host tests,
  143 smoke OK results including `desktop-smoke`.
- Limits: keyboard-only; no mouse, clickable icons, window manager or
  compositor; QEMU arm64 only; H618 display drivers remain.
- Target note: current board target remains Orange Pi Zero 3 / H618 64-bit;
  QEMU arm64 virt is the pre-hardware path. The H618 BSP was paused at the
  user's request to deliver this QEMU desktop.

## H618 early-boot artifact evidence (2026-12-18; no physical boot)

- `board-h618` arm64 kernel builds with UART0 16550, GIC-400, PSCI SMC,
  EL2->EL1 entry and DTB fallback; the QEMU arm64 shared kernel still boots.
- `make h618-check` verifies ELF entry 0x40200000, a 40,960-byte raw image,
  minimal 1g/2g/4g DTBs (four CPUs, SMC, correct memory) and the U-Boot `go`
  script. The board's existing U-Boot/SPL/ATF is used; mainline firmware build
  and flashing are still pending.
- Final `make ci`: exit 0 in 48.6 s (incremental; full rebuild after shared
  kernel/H618 changes was 175.1 s), 0 warnings, 105 host tests, 143 smoke OK
  results, H618 artifact check ok.
- Limits: no H618 physical boot, no storage/HDMI/USB/Ethernet/audio drivers,
  no U-Boot/SPL/ATF flash, no UART validation, and MAX_PHYS_BYTES=4 GiB leaves
  3 GiB usable on a 4 GiB board. The firmware build uses local source patches
  and the optional network build.

## Standard FAT32 backend evidence (2026-12-19)

- Standard 64 MiB FAT32 images via `tools/fat32.py`; `fsck_msdos -n` reports
  0 files, 128,991 free clusters (64,495 KiB free).
- FAT32 service path: mount, save/cat/ls/mkdir/cd/pwd, unlink/rmdir, reboot
  persistence, host file readback. Same protocol used by native shell and POSIX.
- Performance: 16-sector write-through disk cache reduced POSIX FS smokes from
  >20 s to roughly 4.7 s (`posix-dir`) and 8.1 s (`posix-shell`) on QEMU TCG;
  `m4b-fs-smoke` first boot ~12.4 s, reboot phase ~5.8 s.
- 64-bit user ELF stacks are 32 pages (128 KiB) below the unchanged guard page.
- H618 serial initrd: 279,872-byte reduced archive, padded to 524,288 bytes
  (`0x80000`); serial checker and boot-script CRCs updated.
- Full CI: exit 0 in **115.65 s**, **150 smoke OK**, **0 warnings**, **105 host
  tests**. Limits at this milestone: FAT 8.3 names only (superseded by ADR-0096), no mkfs in the OS, ext4 delivered separately by ADR-0098.
- CAPAXFS/FUNOFS were retired; old CAPAXFS disk images are not readable.

## FAT32 LFN evidence (2026-12-19)

- `alloc` built from rust-src into the custom sysroot; 256 KiB FS heap.
- `posix-file-smoke` writes/reads `long-posix-file.txt` (19 chars) through
  POSIX/C; host FAT32 verification resolves the LFN entry and reads the content.
- `posix-dir-smoke` creates `long-file-name.txt` (18 chars), checks it via
  `opendir/readdir`, unlinks it and passes.
- Chunked names/paths/CWD: 255-byte FS/POSIX names, POSIX paths and CWD;
  inline limits 52/48 bytes; C readdir/open tests use 67/63-byte names and a
  58-byte directory for chdir/getcwd/rmdir. Native terminal test uses a 57-byte
  name and host-verifies it after reboot.
- H618 serial initrd base 341,864 bytes (<512 KiB).
- Targeted regression: `m4b-fs-smoke`, `posix-file-smoke`, `posix-dir-smoke`,
  `posix-shell-smoke` pass.
- Full CI with LFN/alloc before chunking: exit 0 in **184.12 s**, **150 smoke
  OK**, **0 warnings**, **105 host tests** (the larger time was the additional
  alloc sysroot compilation; all four target sysroots rebuilt).
- Previous full LFN/path chunking CI: 138.76 s, 150 smoke OK, 0 warnings, 105 host tests.
- Full LFN/path/CWD chunking CI: exit 0 in **140.16 s**, **150 smoke OK**, **0
  warnings**, **105 host tests**.

## Next metrics to add

- IPC round trip latency and context switches for a minimal request/reply.
- Context switches and copies per block read/write and per network packet.
- Block read/write throughput.
- Pthread create/join latency and fork/exec/wait latency.
- Idle RAM after boot for native-only and POSIX-enabled images.
- Boot-to-native-shell and boot-to-POSIX-ready times per target.
- Regression threshold handling (>10% requiring explanation/ADR) once the
  measurement harness is stable.

## Rust 1.80.0 toolchain migration (2026-12-20)

- Clean `make ci` with Rust 1.80.0, `rust-src`, `rustfmt` and `clippy`:
  **330.00 s**, **150 smoke OK**, **0 warnings**, **105 host tests**.
- H618 reduced serial initrd base: 341,864 bytes; full QEMU initrd: 392,384
  bytes (both fit the 512 KiB region).
- `ext4_rs` 1.3.3 + bitflags 2.13 compiles on the host with Rust 1.80; the
  integration is recorded in ADR-0098.

## Standard ext4 backend (2026-12-20)

- Backend: `ext4_rs 1.3.3` with `bitflags 2.13.2`, 4 KiB block adapter and a
  64-sector write-through cache; 128 KiB 64-bit user stacks and 256 KiB FS heap.
- Test images: `mke2fs -q -t ext4 -b 4096 -O ^has_journal,^metadata_csum -F -L CAPAX`
  on 64 MiB images.
- New smokes: `m4b-fs-ext4-smoke` (native save/list/cat + reboot),
  `posix-file-ext4-smoke` (63-byte name) and `posix-dir-ext4-smoke` (58-byte
  directory, readdir/CWD/rmdir). Ext4 native smoke: ~28.7 s first boot and
  ~6.0 s reboot; POSIX dir ext4: ~11.6 s.
- H618 reduced serial initrd base: 341,864 bytes; full QEMU initrd: 392,384
  bytes. Journal replay and metadata checksum maintenance are not implemented.
- Full CI with ext4 smokes: exit 0 in **385.78 s**, **154 smoke OK**, **0
  warnings**, **105 host tests**. FAT32 smokes continue to pass.

## M4c.2 smoltcp/DHCP and POSIX sockets (2026-12-20)

- Net service: smoltcp 0.11.0, DHCP against QEMU user-mode networking; markers
  `capax-net: stack ready`, `capax-net: dhcp 10.0.2.15`, `capax-net: io ok`.
  `m4c-net-smoke` boots to these markers in ~0.1 s QEMU wall time.
- POSIX TCP client: `posix-net-smoke` (C `socket/connect/send/recv`) against a
  host Python server at 10.0.2.2:18080; QEMU boot + request + reply completes
  in ~0.5 s. Max 40-byte send / 52-byte recv per call; 8 sockets.
- H618 reduced serial initrd base: 386,944 bytes; full QEMU initrd: 454,224
  bytes. Host initrd and H618 padding remain under 512 KiB.
- Limits: no socket server/listen/accept, UDP POSIX smoke, DNS/HTTP, nonblocking,
  IPv6, AF_UNIX, or socket inheritance across fork.
- CI with network/socket tests: exit 0 in **195.47 s**, **155 smoke OK**,
  **0 warnings**, **105 host tests**. (At this milestone the full QEMU initrd
  was 454,224 bytes.)

## POSIX monotonic timers and sleep (2026-12-20)

- `posix-timer-smoke`: C `clock_gettime(CLOCK_MONOTONIC)` + 150 ms
  `nanosleep` + elapsed check; `capax-timer: ok`, exit 0. QEMU wall time ~0.4 s.
- Kernel mechanism: `SYSCALL_SLEEP_UNTIL`, 32-entry sleep queue, 100 Hz wake.
  No busy-wait; blocked thread yields to the scheduler.
- Limits: monotonic 10 ms resolution, no signals/POSIX timers/RTC, one deadline
  per thread, CLOCK_REALTIME aliases monotonic.
- CI with timer smoke: exit 0 in **319.02 s**, **156 smoke OK**, **0 warnings**,
  **105 host tests**. Full QEMU initrd 471,144 bytes; H618 base 386,944 bytes.

## I1: native-only image and ownership foundation (2026-12-21)

- Native-only arm64 initrd: **296,376 bytes, 15 entries**; POSIX initrd:
  **471,144 bytes, 24 entries**; H618 reduced initrd: **386,944 bytes**.
- `native-smoke`: native shell boots, `help` works, exits 42; no `posix`, `sh`,
  `u` or C images in the native image. Host `tools/check_initrd.py` verifies
  the entry set.
- `init-smoke-kernel-arm64` separates kernel build from the POSIX initrd, so
  the native test has no POSIX/C build dependency.
- CI with `native-smoke`: exit 0 in **189.54 s**, **157 smoke OK**,
  **0 warnings**, **105 host tests**.
- Performance baseline: **pending** (I1b). No TCG performance claim; the next
  step is HVF/KVM measurement of syscalls, IPC hops and copies.

## I1b: high-resolution counter and harness (2026-12-21)

- Counter: arm64 `CNTVCT_EL0`/`CNTFRQ_EL0`; QEMU reports 62.5 MHz; x86 TSC
  with unknown frequency; arm32 fallback 100 Hz.
- `perfquick` TCG correctness: all measured paths complete; output includes
  getpid/getppid/clock_gettime/open/read/write/close/socket/fork/waitpid.
- No TCG latency values are recorded as performance claims.
- HVF on QEMU 9.2.1 (Apple M1): current ELF kernel produces no serial output;
  raw probe prints `HVF`; raw kernel/trampoline did not boot. Numeric baseline
  pending HVF load-layout fix, KVM, or H618.
- Hop inventory: file/socket paths 2 user IPC hops; getpid/clock 0; payload
  inline 40/52 bytes; fork/wait native kernel paths plus libc child table.
- CI with perf harness: exit 0 in **337.64 s**, **158 smoke OK**, **0 warnings**,
  **105 host tests**. Full QEMU initrd 513,016 bytes; native 296,376; H618
  base 386,944. No TCG latency is a performance claim.

## I2: POSIX process server foundation (2026-12-21)

- Process-handle delegation and POSIX PID namespace implemented; C shell
  `shmemtest`, `exectest`, `forktest` with child `getppid()` check, C file I/O
  and `perfquick` pass.
- No kernel POSIX policy added; process objects are transferable with
  TRANSFER rights.
- Limit: single-threaded polling while a wait is pending; no process groups,
  credentials, signals, orphan policy or PID-reuse policy.
- CI with process server: exit 0 in **328.99 s**, **158 smoke OK**, **0 warnings**,
  **105 host tests**. Full QEMU initrd 517,120 bytes; H618 base 391,048 bytes;
  native image 296,376 bytes.

## I3: generic controlled thread upcall (2026-12-21)

- Generic kernel mechanism implemented (ADR-0105): armed user upcall vector,
  pending bits, saved full trap frame, `UPCALL_RETURN`; process handles expose
  `Rights::SIGNAL`.
- Delivery is scheduler-selection based; arm64 implemented, other targets
  build a no-op mechanism.
- Test: C shell `upcalltest` (raw native fork, child handler, parent signal,
  return-to-frame, wait) passes.
- CI: exit 0 in **327.28 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**; full QEMU initrd 517,120 bytes; H618 base 391,048 bytes; native
  image 296,376 bytes.
- Limits: one quantum delivery latency for a running thread, no nesting, mask
  changes do not wake blocked targets, arm64-only delivery; POSIX signal
  numbers/dispositions/masks are not mapped yet.

## I4: self process capability and POSIX signals foundation (2026-12-21)

- New `SYSCALL_PROCESS_SELF` generic capability; process server stores one
  self handle per registered POSIX process and owns dispositions, masks and
  default actions for 32 signals.
- C `signal`/`sigaction`/`sigprocmask`/`kill`/`raise` plus upcall dispatcher;
  handler addresses remain opaque per-address-space data in the server.
- Tests: `signaltest` (block/raise/no-delivery/unblock/handler) and `killtest`
  (parent installs handler, forks, kills child, wait status) in
  `posix-shell-smoke`.
- CI: exit 0 in **307.07 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 553,984 bytes; H618 base 403,336 bytes (under
  512 KiB); native image 296,376 bytes.
- Limits: no async SIGCHLD/SIGPIPE, stop/continue, siginfo/SA_SIGINFO,
  alternate stack, automatic handler mask, SA_RESTART/EINTR, handler
  reentrancy, credentials/process groups/signal permission checks, arm64-only
  upcall delivery; default terminate is user-space `_exit` and requires the
  target to have armed the upcall vector.

## I5: per-process stdio descriptor mapping and redirection (2026-12-21)

- Server-owned 0/1/2 target map; registration reply carries it; fork/exec
  inheritance; `MSG_POSIX_DUP2`; C `dup2`; direct console fast path preserved.
- Shell stdout file redirection for `run` and external utilities; tests:
  `redirtest` (fork/dup2/exec hello and file verification), `echo > file` +
  `cat file`.
- CI: exit 0 in **203.36 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 558,224 bytes; H618 base 403,480 bytes (under
  512 KiB); native image 296,376 bytes.
- Limits: no pipes, general dup2/dup, stdin/stderr redirection, shell
  pipelines/job control, quote/escape parsing, or refcounted stdio target
  against close; console default remains direct.

## I6: POSIX pipes and two-stage shell pipelines (2026-12-21)

- Process-server pipe table (8 pipes, 512-byte rings, pending read/write),
  per-fd pipe kind, fork/exec inheritance, server-side fork client preclone.
- C `pipe()`, blocking read/write completed by other clients, EOF, shell
  `cmd1 | cmd2` for two external utilities, `cat` stdin.
- Tests: `pipetest`, `echo pipe-test | cat`.
- CI: exit 0 in **207.98 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 566,416 bytes; H618 base 411,672 bytes (under
  512 KiB); native image 296,376 bytes.
- Limits: one pending read/write per pipe, no SIGPIPE/select/poll/non-blocking,
  no FIFOs/fd passing, pipelines limited to two external utilities and no
  combined redirection; fork preclone bounded by 16 clients.

## I7: UDP sockets with bind/sendto/recvfrom (2026-12-21)

- smoltcp UDP bind/sendto, source-preserving recv, POSIX bind/sendto/
  recvfrom DATA_FROM replies, C sockaddr_in API.
- `nettest` exercises TCP request/response then UDP bind/sendto/recvfrom
  against a host UDP echo server.
- CI: exit 0 in **206.21 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 574,608 bytes; H618 base 419,864 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: IPv4 UDP client only; no TCP server, options, non-blocking/select,
  broadcast/multicast, IPv6, DNS, AF_UNIX, source truncation reporting or UDP
  timeout control; inline payload caps.

## I8: user threads and per-thread TLS pointer (2026-12-21)

- Kernel SYSCALL_THREAD_CREATE/EXIT/TLS_SET/TLS_GET; worker threads share the
  process address space, main thread owns the address-space teardown, arm64
  TPIDR_EL0 per-thread restore.
- C minimal pthread (`create/join/self/exit`) with static TCBs/stacks and
  user-space join polling; threadtest passes.
- CI: exit 0 in **318.70 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 586,896 bytes; H618 base 419,864 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: no kernel thread handles/join/detach, no mutex/cond/keys/cancel, no
  `__thread`/ELF TLS variables, no thread-directed signals, no per-thread
  POSIX serialization, incomplete main-pthread_exit/process-exit-with-workers
  ownership, static four-thread pool/stacks, arm64 hardware TLS only.

## I9: SIGPIPE and exec signal-disposition reset (2026-12-21)

- Pipe writes with no readers and pending writes whose readers close set
  SIGPIPE on the writer; `execv` resets caught dispositions before kernel exec.
- Tests `sigpipetest` and `execsigtest` in `posix-shell-smoke`.
- CI: exit 0 in **205.36 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 586,920 bytes; H618 base 419,888 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: pipe-only SIGPIPE, no errno/EPIPE, reset committed before exec
  result, async SIGCHLD, handler mask/EINTR, thread signals, credentials and
  groups still open.

## I10: N-stage pipelines, stdin redirection and endpoint capacity (2026-12-21)

- Shell pipelines up to four external utilities; parent/child pipe plumbing;
  `cmd < path` for external/run commands.
- Kernel MAX_ENDPOINTS 16 -> 32 and MAX_OBJECTS 64 -> 128 for concurrent
  pipeline exec/argv endpoints.
- Tests: 3-stage pipeline and `cat < file` in `posix-shell-smoke`.
- CI: exit 0 in **281.62 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 591,016 bytes; H618 base 423,984 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: four external stages, no builtins/run in pipelines, no pipeline
  combination with redirection, simple parser, fixed capacities/no quotas.

## I11: POSIX /dev pseudo-device front-end (2026-12-21)

- `/dev/null` (EOF read/discard write) and `/dev/zero` (zero read/discard
  write) as process-server special fds, inherited by fork and composable via
  dup2; `devtest` passes.
- CI: exit 0 in **216.56 s**, **158 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 591,016 bytes; H618 base 423,984 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: only null/zero, no device-manager bridge, stat/permissions, /dev
  listing or console/random/full.

## I12: TCP server sockets (2026-12-29)

- TCP `bind`/`listen`/`accept` through smoltcp; accept returns WouldBlock and
  C retries, keeping the single-threaded net/POSIX services responsive;
  accepted connection keeps its handle and a replacement listener is created.
- New `posix-tcp-server-smoke-arm64` uses QEMU hostfwd and a real host TCP
  client; 159 smoke tests now.
- CI: exit 0 in **218.35 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 611,496 bytes; H618 base 432,176 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: backlog ignored, peer sockaddr unfilled, one connection tested, no
  nonblocking/select/poll/shutdown/options/IPv6/DNS/AF_UNIX.

## I13: TCP accept peer address and sequential connections (2026-12-29)

- Peer IPv4/port returned through accept and filled into C `sockaddr_in`;
  two sequential host connections exercise listener replacement.
- CI: exit 0, **159 smoke OK**, **0 warnings**, **105 host tests**; duration
  **3921.54 s** (host under load). Full QEMU initrd 611,496 bytes; H618 base
  432,176 bytes (under 512 KiB); native image 300,472 bytes.
- Limits: backlog ignored, no getpeername/shutdown/non-blocking/select/poll,
  no options/IPv6/DNS/AF_UNIX; concurrent backlog untested.

## I14: socket readiness and C poll (2026-12-30)

- Non-blocking readiness for TCP listeners/connected TCP/UDP via net service;
  C `poll` with timeouts for socket fds.
- CI: exit 0 in **217.53 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 615,592 bytes; H618 base 432,176 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: sockets only, no select/epoll/edge/POLLPRI, no multi-fd atomic wait
  in service, POLLERR/POLLHUP not synthesized, tick-limited timeout.

## I15: socket select and names (2026-12-30)

- C select over socket poll (FD_SETSIZE 64); getsockname/getpeername via
  MSG_NET_NAME/MSG_POSIX_SOCKNAME.
- Server test uses select for connection 1 and poll for connection 2 and
  validates local/peer addresses.
- CI: exit 0 in **254.87 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 619,688 bytes; H618 base 436,272 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: sockets only, no pselect/epoll/edge/POLLPRI, timeval unchanged,
  no shutdown/options/peer credentials, non-socket select fails.

## I16: pthread mutex and condition variables (2026-12-30)

- User-space atomic mutex with usleep backoff and sequence-based condition
  variable; no futex/kernel primitive.
- `threadtest` covers TLS, join, two mutex workers and a condition handshake.
- CI: exit 0 in **214.25 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 623,784 bytes; H618 base 440,368 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: spin/backoff, wake-all condition, no recursive/robust mutexes,
  timed waits/cancellation/rwlock/barrier/keys, per-thread errno or
  thread-directed signals, POSIX RPC concurrency unaddressed.

## I17: poll/select for pipes, regular files and pseudo devices (2026-12-30)

- POSIX poll reports pipe data/EOF, pipe write space, regular file ready and
  `/dev/null`/`/dev/zero` ready; sockets use net readiness.
- `polltest`: pipe empty/data/EOF, select timeout 0, regular file and /dev/null.
- CI: exit 0 in **216.91 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 623,784 bytes; H618 base 440,368 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: console stdio not pollable, regular files always ready, no
  event queue, no async SIGCHLD, socket shutdown/options or peer credentials.

## I18: generic child-exit event and async SIGCHLD (2026-12-30)

- Kernel child-exit event on reserved upcall bit 31 to armed native parent;
  C maps to SIGCHLD with process mask and pending-on-block; `sigchldtest`
  passes without waitpid being called first.
- CI: exit 0 in **283.13 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 623,784 bytes; H618 base 440,368 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: coalescing event, no siginfo/status/pid, no thread/stop/continue
  SIGCHLD, handler/RPC reentrancy limited, process-wide masks, signal 32
  reserved.

## I19: TCP shutdown and half-close (2026-12-30)

- SHUT_RD/WR/RDWR: FIN via smoltcp close, local read-closed, fast send
  failure; nettest shuts down write and host server waits for EOF.
- CI: exit 0 in **217.92 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 631,976 bytes; H618 base 440,368 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: local SHUT_RD only, no socket SIGPIPE/SO_LINGER/non-blocking/options,
  no IPv6/DNS/AF_UNIX, no listener shutdown/backlog.

## I20: C stat/lstat/fstat (2026-12-30)

- FS stat-by-fd and POSIX path/fd stat; compact struct stat; file type/size
  verified in polltest.
- CI: exit 0 in **261.07 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 644,264 bytes; H618 base 440,368 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: no symlink semantics, timestamps/owner/block/rdev, errno, fstatat,
  dup/lseek.

## I21: general dup/dup2 (2026-12-30)

- Lowest-free `dup`, exact-destination `dup2` for app fds 3..18, shared
  FS/pipe refs, stdio mapping preserved; sockets/direct console rejected.
- `duptest` writes through three aliases and checks shared size.
- CI: exit 0 in **219.76 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 656,552 bytes; H618 base 448,560 bytes (under
  512 KiB); native image 300,472 bytes.
- Limits: no socket dup, direct-console dup, dup3/fcntl/cloexec, fixed fd table.

## I22: lseek on regular files (2026-12-30)

- FS seek SEEK_SET/CUR/END with FAT32/ext4 size and shared fd offset; C lseek.
- seektest verifies reads after offsets.
- CI: exit 0 in **231.22 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 664,744 bytes; H618 base 456,752 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: 32-bit offsets, no O_APPEND/ftruncate/pread/pwrite/mmap, no directory
  seek, no ESPIPE errno.

## I23: static heap malloc (2026-12-30)

- 64 KiB BSS heap, first-fit/split/coalesce, atomic spinlock; malloc/free/
  calloc/realloc; malloctest.
- CI: exit 0 in **219.98 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 668,840 bytes; H618 base 456,752 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: fixed heap, no mmap/brk, no thread caches, invalid frees unchecked,
  no stdio/errno/atexit integration.

## I24: minimal C stdio/printf (2026-12-30)

- FILE wrapper, fopen/fclose/fread/fwrite/fputs/fputc/puts/putchar, unbuffered;
  vsnprintf/snprintf/printf/fprintf subset using static heap.
- stdiotest covers printf/format and file roundtrip.
- CI: exit 0 in **218.11 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 710,360 bytes; H618 base 469,208 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: unbuffered, no scanf/fgets/fgetc/fseek/ftell/locale/float/positional,
  1023-byte printf truncation, no stdio locking/errno.

## I25: per-thread errno (2026-12-30)

- errno stored in C pthread TCB, main TCB fallback, conventional constants;
  common wrappers populate it; threadtest verifies isolation, errortest checks
  ENOENT/EBADF/ENOMEM/EINVAL/ESPIPE.
- CI: exit 0 in **223.17 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 747,224 bytes; H618 base 481,496 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: many EIO/unchanged paths, no strerror/perror, not a Linux syscall ABI,
  native/Rust services unaffected, __thread still separate.

## I26: static __thread TLS (2026-12-30)

- PT_TLS/.tdata/.tbss, TP+0x10, 512-byte TLS block in pthread TCB; main/worker
  initialization; threadtest checks .tdata initial, .tbss zero and isolation.
- CI: exit 0 in **223.94 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 752,760 bytes; H618 base 486,024 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: static local-exec C TLS only, no dynamic TLS/DTV/dtors, private TCB
  ABI, fixed threads, AArch64-specific.

## I27: non-blocking sockets (2026-12-30)

- libc fcntl F_GETFL/F_SETFL/O_NONBLOCK; accept/recv/send EAGAIN via poll;
  nonblocktest runs in tcp-server target (network-enabled).
- CI: exit 0 in **238.72 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 756,856 bytes; H618 base 486,024 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: local flag table, readiness race, server remains blocking, no
  read/write/connect nonblock, no other fcntl, no SIGPIPE/ECONNRESET.

## I28: socket SIGPIPE/EPIPE and MSG_NOSIGNAL (2026-12-30)

- send failure sets EPIPE and raises SIGPIPE unless MSG_NOSIGNAL; nettest
  verifies handler, nosignal path and continued host reply/UDP.
- CI: exit 0 in **239.07 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 756,856 bytes; H618 base 486,024 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: all send errors map to EPIPE, no ECONNRESET/ENOTCONN, only send,
  no SA_RESTART/thread signals/SO_NOSIGPIPE.

## I29: base utilities wc/head/grep/touch (2026-12-30)

- Multicall u adds wc/head/grep/touch; shell smoke checks wc file, head/grep
  and stdin pipeline; no new kernel/POSIX-service mechanism.
- CI: exit 0 in **242.67 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 760,952 bytes; H618 base 490,120 bytes (under
  512 KiB); native image 304,568 bytes.
- H618 margin ~34 KiB; limits: single file/stdin, simple options, no regex.

## I30: /dev/console (2026-12-30)

- Console out/in caps passed as POSIX cap6/cap7 at spawn; has_net setup flag;
  special fd kind 3; consoletest output on native console.
- CI: exit 0 in **247.32 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 760,952 bytes; H618 base 490,120 bytes (under
  512 KiB); native image 304,568 bytes.
- Limits: input untested, single-threaded blocking read, no tty/termios/
  device-manager bridge, only three /dev names.

## I31: /dev/console input verified (2026-12-30)

- consoleinputtest reads one byte from /dev/console; shell smoke sends Q after
  the command and verifies it through the POSIX service rather than the parser.
- CI: exit 0 in **242.89 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full QEMU initrd 765,048 bytes; H618 base 494,216 bytes (under
  512 KiB, margin ~30 KiB); native image 304,568 bytes.
- Limits: single-byte blocking read, single-threaded POSIX service, no
  tty/termios/job control, shared input queue, no device-manager bridge.

## I32: C image section GC (2026-12-30)

- `-ffunction-sections -fdata-sections` + `--gc-sections`; entry and reachable
  TLS/pthread/signal/socket code retained.
- hello 8,768; sh 49,832; u 21,056; full initrd 535,136; H618 base 436,728;
  native 304,568.
- CI: exit 0 in **242.80 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. H618 margin ~87 KiB.

## I33: synthetic /dev directory and stat (2026-12-30)

- `/dev` listing returns null/zero/console; `/dev` stat is a directory and the
  three names are char devices; `ls /dev` and `devtest` cover both.
- CI: exit 0 in **242.72 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full initrd 535,136 bytes; H618 436,728 bytes; native 304,568.
- Limits: three names only, synthetic non-filesystem namespace, no device
  manager bridge, no permissions/cwd-relative /dev.

## I34: extended stdio (2026-12-30)

- fgetc/fgets/ungetc/fseek/ftell/rewind/feof/ferror/clearerr/getline and
  strerror/perror; stdio2test + errortest.
- CI: exit 0 in **245.18 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full initrd 539,256 bytes; H618 440,848 bytes (~83 KiB margin);
  native 304,568.
- Limits: unbuffered, no scanf/fgetpos/fseeko/wide stdio, one-char ungetc,
  no binary getline NUL, no stdio locking.

## I35: common string/memory helpers (2026-12-30)

- memcmp/memmove/memchr, strcpy/strncpy/strcat/strncat, strchr/strrchr/
  strstr, strdup; stringtest covers them.
- CI: exit 0 in **245.97 s**, **159 smoke OK**, **0 warnings**, **105 host
  tests**. Full initrd 539,256 bytes; H618 440,848 bytes (~83 KiB margin);
  native 304,568.
- Limits: no tokenization/spans, case-insensitive or locale functions, strnlen/
  stpcpy/mempcpy, wide strings, optimized copies.

## I36: real anonymous mmap (2026-12-31)

- Kernel SYSCALL_ANON_MAP, 384 MiB anon window, 256 pages per process;
  anon_pages fork/exec/teardown handling; C mmap and mmaptest with fork.
- CI: exit 0 in **370.41 s**, **159 smoke OK**, **0 warnings**, **107 host
  tests**. Full initrd 539,256 bytes; H618 440,848 bytes (~83 KiB margin);
  native 304,568.
- Limits: munmap/mprotect stubs, no brk, file/shared mappings, PROT_EXEC, reuse,
  ASLR, malloc integration; arm64-only mapping.

## I37: real munmap and bitmap reuse (2026-12-31)

- 256-bit anon bitmap, first-fit mmap, SYSCALL_ANON_UNMAP with CoW-aware frame
  release, C munmap; mmaptest verifies exact address reuse.
- CI: exit 0 in **375.45 s**, **159 smoke OK**, **0 warnings**, **107 host
  tests**. Full initrd 539,256 bytes; H618 440,848 bytes (~83 KiB margin);
  native 304,568.
- Limits: partial ranges fail, mprotect stub, no brk/file/shared mappings,
  ASLR/guard pages/huge pages/page-table reclaim/malloc integration; arm64 only.

## I38: brk/sbrk over anon mmap arena (2026-12-31)

- 64-page libc arena on first use, break offset + spinlock, sbrk/brk tests.
- CI: exit 0 in **239.04 s**, **159 smoke OK**, **0 warnings**, **107 host
  tests**. Full initrd 543,352 bytes; H618 444,944 bytes (~79 KiB margin);
  native 304,568.
- Limits: libc-owned fixed arena, not ELF/kernel break, no dynamic growth/unmap
  on shrink/malloc integration/ASLR.

## I39: malloc mmap fallback (2026-12-31)

- >8 KiB and static-exhausted malloc uses anonymous mmap + magic header;
  free munmaps; realloc across kinds; large/realloc test.
- CI: exit 0 in **234.96 s**, **159 smoke OK**, **0 warnings**, **107 host
  tests**. Full initrd 543,352 bytes; H618 444,944 bytes (~79 KiB margin);
  native 304,568.
- Limits: per-allocation mapping, no pooling/threshold tuning, no mremap/
  aligned_alloc/stats; static heap fixed.

## I40: real read/write mprotect (2026-12-31)

- SYSCALL_ANON_PROTECT(0x3c), PTE AP_RW/RO toggle, CoW-aware RW, C mprotect;
  mmaptest read-only/read-write round-trip.
- CI: exit 0 in **385.78 s**, **159 smoke OK**, **0 warnings**, **107 host
  tests**. Full initrd 543,352 bytes; H618 444,944 bytes (~79 KiB margin);
  native 304,568.
- Limits: no PROT_EXEC/PROT_NONE/file/shared mprotect, no VMA tracking, arm64
  only.

## I41: POSIX shell as arm64 terminal default (2026-12-31)

- poshell launcher, terminal posix-shell feature, fallback, C shell save/mkdir/cd
  compatibility; desktop/fs-terminal/terminal/scrollback tests updated.
- CI: exit 0 in **235.08 s**, **159 smoke OK**, **0 warnings**, **107 host
  tests**. Full initrd 556,336 bytes; desktop 513,352; H618 444,944 (~79 KiB
  margin); native 304,568; poshell 12,960.
- Limits: UI services native; x86_64 terminal native; POSIX shell needs mounted
  filesystem (native fallback otherwise).

## I42: HVF arm64 boot and first measured baseline (2026-12-31)

- Early Normal identity map for atomics; virtual timer CNTV/PPI 27; per-root
  ASID table.
- HVF baseline (24 MHz counter, 1-tick overhead): getpid/getppid p99 83/41 ns,
  clock p99 83 ns; open/read/close/socket/fork p50 ~40.02 ms; write p50 560.35
  ms; waitpid p50 20.01 ms. Full run 104.93 s.
- CI (TCG): **265.27 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  556,336 bytes, H618 444,944, native 304,568, init-smoke kernel 233,968.
- Limits: caches off (SCTLR C/I=0), service wakeups tick-dominated, no automated
  HVF gate, no KVM/physical H618. Not an efficiency sign-off.

## I43: idle service sleep and latency drop (2026-12-31)

- Removed net/console busy-poll; both sleep one tick when idle.
- HVF baseline (24 MHz counter): open/read/close/waitpid p50 5.6–25.5 µs,
  fork p50 559.6 µs, socket p50 13.9 ms, write p50 168.8 ms; full run 20.79 s.
- CI (TCG): **209.21 s, 159 smoke OK, 0 warnings, 107 host tests**.
- Remaining: tick-based net/console wake, POSIX wait polling, disk write path,
  caches off, no automatic HVF gate.

## I44: IRQ wake reschedule and event-driven net (2026-12-31)

- Device IRQ wake sets `need_resched`; SPI return reschedules immediately. Net
  helper thread sends a private tick to its own request endpoint; main blocks
  for requests.
- HVF baseline: full 0.61 s; open/read/close ~7-8 us, fork 0.54 ms, waitpid
  5.2 us, socket 8.8 us, write 1.35 ms.
- CI (TCG): **251.92 s, 159 smoke OK, 0 warnings, 107 host tests**.
- Remaining: network/console/POSIX tick polling, caches off, no automatic HVF
  gate.

## I45: POSIX rename/mv (2026-12-31)

- Files and directories can be renamed on FAT32 and ext4; ext4 cross-parent
  directory moves update `..` and parent link counts; the POSIX cwd follows a
  directory rename.
- C `rename()` and `u mv`; no destination overwrite, links or symlinks.
- Fixed inline-path truncation for path lengths 41-48 and made `stdio.h`
  self-contained.
- CI (TCG): **165.42 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  577,328, H618 base 461,840, native image 312,760; fs.elf 128,704, u.elf
  21,056.
- Remaining: no destination overwrite, links/symlinks, cross-filesystem rename,
  environment, dynamic linking, caches, full /dev bridge.

## I46: environment and startup propagation (2026-12-31)

- `environ`/getenv/setenv/unsetenv; extended startup payload carries argv and
  environment within the existing 7-chunk startup queue; spawn/execv/pipelines
  inherit environment; C shell `export`/`unset`; `u printenv`.
- Tests cover overwrite, spawn, exec+redirection, pipeline, unset and missing
  variables.
- CI (TCG): **176.82 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  585,536, H618 base 465,952, native 312,760; sh.elf 58,056, u.elf 21,064.
- Remaining: no shell variable expansion/quoting/scripts, no putenv/clearenv,
  no default PATH/HOME/TERM.

## I47: shell environment expansion (2026-12-31)

- `$NAME`/`${NAME}` expansion before shell parsing; unset -> empty; one pass.
- Tests cover set, overwrite, braced/unbraced expansion and unset.
- CI (TCG): **177.41 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full initrd 585,536, H618 465,952, native 312,760, sh.elf 58,056).
- Remaining: quoting/escaping, parameter operators, scripts, job control.

## I48: shell quoting and escaping (2026-12-31)

- Quote-aware expansion with internal escape/empty markers; unquoted variable
  operators protected; quoted paths/arguments and empty quotes supported.
- CI (TCG): **179.62 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  589,632, H618 base 470,048 (~53 KiB margin), native 312,760; sh.elf 62,152,
  u.elf 21,064.
- HVF spot-check: two runs 0.75 s and 0.82 s (same kernel as I44's 0.61 s);
  recorded as host variance, not a regression verdict.
- Remaining: no globbing/IFS, `$?`, parameter operators, scripts, job control.

## I49: shell status and source scripts (2026-12-31)

- `$?`/`${?}`, `source`/`.` script execution, execution split from input loop.
- Tests: failed/successful `printenv` status, source script via `save`.
- CI (TCG): **186.19 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full 589,632, H618 470,048, native 312,760, sh.elf 62,152).
- Remaining: no shebang/argv script execution, control flow, functions,
  comments, line continuation or positional parameters.

## I50: HVF performance budget gate (2026-12-31)

- `make perf-hvf-check` runs the full HVF perftest and checks p50/p99,
  timer-overhead and full-duration budgets from `tools/perf-hvf-budgets.json`.
- Final run: PASS; full 702 ms; open 9.2 us, read 9.7 us, close 7.9 us, socket
  8.5 us, write 1.54 ms, fork 0.47 ms, waitpid 5.4 us; timer overhead 2 ticks.
- CI (TCG): **200.36 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full 589,632, H618 470,048, native 312,760).
- Limits: single run, wide budgets, HVF/macOS only, not part of TCG CI.

## I51: non-interactive sh modes (2026-12-31)

- `sh FILE` and `sh -c STRING` via C shell argv; shared file runner with
  `source`/`.`; no banner/prompt in non-interactive modes.
- Tests: run saved script and `-c` string with redirected output.
- CI (TCG): **186.21 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full 589,632, H618 470,048, native 312,760, sh.elf 62,152).
- Remaining: no shebang/direct exec, positional parameters, control flow,
  comments, functions.

## I52: base utilities and shell comments (2026-12-31)

- `#` comments at unquoted word starts; utilities cp/tail/seq/sleep/basename/
  dirname; shell smoke timeout 90 s.
- CI (TCG): **195.11 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  593,728, H618 base 474,144 (~49 KiB margin), native 312,760; sh.elf 62,152,
  u.elf 25,160.
- Remaining: no cp recursion/multiple files, no tail -f/streaming memory bound,
  no seq step/negative forms, no fractional sleep.

## I53: rename file replacement (2026-12-31)

- File-to-file destination replacement on FAT32 and ext4 via non-atomic
  remove-then-rename; directory/link semantics still unsupported.
- CI (TCG): **195.75 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full 593,728, H618 474,144, native 312,760, fs.elf 128,704).

## I54: O_APPEND/O_EXCL and shell >> (2026-12-31)

- O_APPEND and O_EXCL in FAT32/ext4; fopen "a"; shell `>>` append redirection.
- Tests: C append/O_EXCL on both filesystems; shell append then cat.
- CI (TCG): **198.36 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  597,824, H618 base 474,144 (~49 KiB margin), native 312,760.
- Remaining: no O_SYNC/directory/cloexec flags; append relies on serialized FS
  size, no atomic append protocol.

## I55: putenv/clearenv and utility options (2026-12-31)

- putenv/clearenv; env and all/multi-name printenv; multi-file cat; echo -n.
- Shell test covers env|grep, printenv no-args, cat multi, echo -n/wc and
  putenvtest/clearenv.
- CI (TCG): **187.99 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  601,936, H618 base 478,256 (~45 KiB margin), native 312,760; sh.elf 66,264,
  u.elf 25,160.

## I56: pthread detach, keys and timed wait (2026-12-31)

- pthread_detach/equal, eight TLS keys with destructors, cond_timedwait.
- pthreadtest added to shell smoke.
- CI (TCG): **199.97 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full 601,936, H618 478,256, native 312,760, sh.elf 66,264).

## I57: /dev/block0 read-only bridge (2026-12-31)

- FS-service special block fd backed by the block handler; POSIX /dev listing,
  block stat, read, SEEK_SET/SEEK_CUR; writes rejected.
- devtest + ls /dev coverage.
- CI (TCG): **201.13 s, 159 smoke OK, 0 warnings, 107 host tests**; sizes
  unchanged (full 601,936, H618 478,256, native 312,760, fs.elf 128,704).

## I58: directory replacement in rename/mv (2026-12-31)

- Empty-directory destination replacement on FAT32/ext4; type mismatch and
  non-empty target rejected; ext4 parent link decrement after fuse_rmdir.
- dir.c tests both success and rejection.
- CI (TCG): **238.63 s** under host load, 159 smoke OK, 0 warnings, 107 host
  tests; image sizes unchanged (full 601,936, H618 478,256, native 312,760).

## I59: shell command lists and test/[ (2026-12-31)

- `;`, `&&`, `||` command lists; `test`/`[`; prototyped semicolon/ampersand
  protection; qemu `--strip-task-exit` for shell smoke.
- CI initially failed on a task-exit line interleaving with multi-file cat; the
  test now counts via `| wc`, and the runner ignores exit-code lines for script
  matching.
- CI (TCG): **227.34 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  606,032, H618 482,352 (~41 KiB margin), native 312,760; u.elf 29,256,
  sh.elf 66,264.

## I60: single-line if/while (2026-12-31)

- if/else/fi and while/do/done over command-list segments; then/else/do may
  carry a command; no nesting or multi-line blocks.
- Shell smoke covers if true/false/else/test, while false and a file-driven loop.
- CI (TCG): **224.16 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  610,128, H618 486,448 (~37 KiB margin), native 312,760; sh.elf 70,360.

## I61: multi-line shell control blocks (2026-12-31)

- Raw block depth scanner, shell_run_file/interactive accumulation, line-aware
  execute_text; continuation prompt; 4096-byte limits; shell timeout 120 s.
- Multi-line if/while scripts with a comment line plus interactive multi-line if.
- CI (TCG): **248.74 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 610,128, H618 486,448, native 312,760, sh.elf 70,360).

## I62: nested shell control blocks (2026-12-31)

- Segment normalization for then/else/do trailing commands, 32-segment cap,
  recursive range executor with type-stack block scanning.
- Nested if/else and if-in-while tests added.
- CI (TCG): **249.17 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  614,224, H618 490,544 (~33 KiB margin), native 312,760; sh.elf 74,456.

## I63: per-command shell expansion (2026-12-31)

- Raw segment splitter; per-command and per-iteration expansion; pre-expansion
  keyword recognition; timing tests for $?/variables/loop conditions.
- Runner task-exit blanking preserves script offsets, removing intermittent
  shell-smoke timeouts.
- CI (TCG): **250.86 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 614,224, H618 490,544, native 312,760, sh.elf 74,456).

## I64: shell for loops (2026-12-31)

- for/in/do/done with quote-aware word tokenization, setenv loop variable,
  per-iteration body expansion, nested for/if/while, depth accumulation.
- Tests via files + wc/grep: simple, nested, quoted-space values.
- CI (TCG): **260.21 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 614,224, H618 490,544, native 312,760, sh.elf 74,456).

## I65: break, continue and until (2026-12-31)

- Loop-depth break/continue builtins with body-range/flag handling; until
  control kind using the while scanner with inverted condition.
- Tests via files/wc/grep for break/continue and a one-iteration until.
- CI (TCG): **264.03 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  618,320, H618 494,640 (~29 KiB margin), native 312,760; sh.elf 78,552.

## I66: base utility expansion (2026-12-31)

- wc -l/-w/-c, sort -r, uname, mkdir -p, rm -r; shell builtin mkdir -p.
- rm -r closes DIR handles before recursion (libc MAX_DIRS=2).
- Shell smoke timeout 300 s; CI (TCG) 279.41 s, 159 smokes, 0 warnings, 107
  host tests; image sizes unchanged.

## I67: shell positional parameters and shift (2026-12-31)

- $0..$9/$#/shift; sh FILE and sh -c argument propagation; `${0}`..`${9}`/`${#}`.
- Script and -c tests via files + head/grep/tail.
- CI (TCG): **278.84 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  618,416, H618 494,736 (~29 KiB margin), native 312,760; sh.elf 78,648.

## I68: shell functions and fork COW/barrier (2026-12-31)

- Functions `name() { ...; }`, argument positional sets, `return [N]`; inline
  and multi-line function tests.
- arm64 COW-aware syscall writes and notification fork-registration barrier.
- Shell smoke ~94 s under TCG (timeout 300 s).
- CI (TCG): **395.84 s, 159 smoke OK, 0 warnings, 107 host tests**; full initrd
  622,512, H618 498,832 (~25 KiB margin), native 312,760; sh.elf 82,744.

## I69: eval, function-call redirection and restorable stdio (2026-12-31)

- Function calls/eval save/restore stdin/stdout; implicit default stdio dup2
  ownership, returned stdio fd, and `MSG_POSIX_STDIO_RESET`.
- Function output/input redirect, eval plain/list/if/status/function/direct
  redirect tests.
- CI (TCG): **316.41 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~101 s; full initrd 626,608, H618 502,928 (~21 KiB margin), native 312,760;
  sh.elf 86,840.

## I70: shell elif and control-flow status (2026-12-31)

- Multi-branch if/elif/else/fi scanner (8 branches) with nested control depth.
- `shell_last_status` updated from if/while/for/until results; no-match if 0,
  false body 1; tests for chains, else, nested, multi-line script.
- CI (TCG): **314.89 s, 159 smoke OK, 0 warnings, 107 host tests**; image sizes
  unchanged (full 626,608, H618 502,928, native 312,760, sh.elf 86,840).

## I71: printf, set -- and positional lists (2026-12-31)

- u printf conversions/flags/width/precision/escapes/format reuse with output
  buffering.
- shell set --/set ARG, $*/$@, tests via echoargs and set/shift.
- CI (TCG): **324.09 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~114 s; full initrd 630,704, H618 507,024 (~17 KiB margin), native 312,760;
  sh.elf 86,840, u.elf 33,352.

## I72: assignments and read (2026-12-31)

- NAME=value standalone/permanent and temporary command prefixes with env
  save/restore; read builtin with stdin redirect, REPLY default, splitting, EOF.
- Tests for assignments, restoration, read forms.
- CI (TCG): **330.34 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~119 s; full initrd 634,800, H618 511,120 (~13 KiB margin), native 312,760;
  sh.elf 90,936, u.elf 33,352.

## I73: heap-backed environment storage (2026-12-31)

- malloc/free environment entries with per-slot ownership; free on setenv
  replace, unsetenv and clearenv; startup/putenv entries unowned.
- envstress (200x120 bytes) and extended putenvtest clearenv coverage.
- CI (TCG): **365.30 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~124 s; image sizes unchanged (full 634,800, H618 511,120, native 312,760,
  sh.elf 90,936, u.elf 33,352).

## I74: shell case and pattern matching (2027-01-01)

- case/in/;;/esac, wildcard/bracket/alternation/default patterns, quoted glob
  protection, nested cases, multi-line and same-line branches.
- Tests cover statuses, quoted patterns/spaces, variable patterns, case-in-if,
  branch-body-if and nested case.
- CI (TCG): **301.32 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~111 s; full initrd 638,896, H618 515,216 (~9 KiB margin), native 312,760;
  sh.elf 95,032, u.elf 33,352.

## I75: tr base utility (2027-01-01)

- tr translation/getopt -d/-s/--, set ranges/escapes, squeeze/delete, stdin
  stream buffers, shell pipeline tests.
- CI (TCG): **314.75 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~116 s; full initrd 642,992, H618 519,312 (4,976-byte margin), native 312,760;
  sh.elf 95,032, u.elf 37,448.

## I76: command substitution, pipeline redirections and Unix demo (2027-01-01)

- $(...) via fork/pipe/drain/wait with quoting/nesting/trim; per-stage pipeline
  <, >, >>; native terminal input echo; make unix-demo + docs screenshot.
- Tests: command substitution and pipeline-redirection markers; desktop/m4a
  terminal smokes.
- CI (TCG): **328.70 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~128 s; full initrd 647,088, desktop 600,008, H618 523,408 (880-byte margin),
  native 312,760; sh.elf 99,128, u.elf 37,448, terminal.elf 16,736.

## I77: C portability harness (2027-01-01)

- Standalone capax-cc-compiled portcheck (env, files/dirs, signals,
  fork+pipe+wait, pthreads) run through the shell smoke; C porting guide.
- CI (TCG): **335.46 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~123 s; full initrd 672,272, H618 523,408 (880-byte margin), portcheck.elf
  25,160; sh.elf 99,128, u.elf 37,448, terminal.elf 16,736.

## I78: minimal full userland tools (2027-01-01)

- u-full for QEMU full/desktop, lean u for H618; cut/uniq/tee/find/xargs/od/rev/
  tac/fold/nl/paste/yes; shell smoke coverage and userland docs.
- CI (TCG): **314.92 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~124 s; full initrd 688,712, desktop 616,448, H618 523,408 (880-byte margin),
  u-full.elf 53,888, u.elf 37,448, sh.elf 99,128, portcheck.elf 25,160.

## I79: basic sed and core utilities (2027-01-01)

- sed BRE-like subset with s/p/d/q, addresses/ranges, -n/-e; date UTC formats;
  integer expr; stat -c; signal kill; shell smoke coverage.
- CI (TCG): **334.87 s, 159 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~139 s; full initrd 705,096, desktop 632,832, H618 523,408 (880-byte margin),
  u-full.elf 70,272.

## I80: filesystem ELF execution and /bin (2027-01-01)

- arm64 SYSCALL_EXEC_IMAGE (0x3d, 128 KiB BSS staging, argv endpoint, upcall
  reset on exec), u-full path/PATH fallback, static rootfs /bin/fshello,
  /bin/hello, /bin/sh, FAT32 writer, posix-fs-exec-smoke, userland-demo rootfs
  and fs-exec-demo screenshot.
- CI (TCG): **337.17 s, 160 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~137 s; full initrd 709,192, desktop 636,928, H618 523,408 (880-byte margin);
  u-full.elf 74,368, fshello.elf 8,768, rootfs.img 64 MiB.

## I81: Capax Apps and Launchpad (2027-01-02)

- `.app` bundles with `Contents/Info.capax` and `Contents/MacOS`, `/Applications`,
  `apps`/`open`, file associations, runtime installation, dynamic desktop
  Launchpad with Refresh, About/Calculator/Notes apps and LFN FAT32 writer.
- CI (TCG): **335.51 s, 162 smoke OK, 0 warnings, 107 host tests**; shell smoke
  ~134 s; full initrd 717,384, desktop 653,312, H618 523,408 (880-byte margin);
  u-full.elf 82,560, about/calc/notes ELFs 8,776/12,864/12,864, desktop.elf
  24,928, rootfs.img 64 MiB.
