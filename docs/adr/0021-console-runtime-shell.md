# ADR-0021: User-space console service, native runtime, and serial shell (M3.3b3/M3.4a)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: initial-capability-capable spawn, polled serial input, a shared native
  runtime crate, a console-service process, and a native serial shell
- Related: ADR-0015/0017 (endpoints/user IPC), ADR-0018 (static ELF/initrd),
  ADR-0020 (process objects/spawn/wait)

## Context

M3.3b2a let init spawn named children and collect exit status, but the only
observer was the kernel's debug UART. M3.3b3 needs a real user-space console
service, a reusable minimal runtime, and a text shell that can spawn children.
No cross-process capability transfer existed yet.

## Decision

1. **Console read syscall.** `SYS_CONSOLE_READ` (0x17) polls the platform UART
   and returns a byte or `WouldBlock`. Both x86 COM1 and PL011 implement the
   poll. The console service owns this polling loop; read is ambient for M3 and
   will move behind a console capability when the device/service permission
   model lands.
2. **Bootstrap capabilities on spawn.** `SYS_SPAWN` accepts two optional parent
   handles. If both are present, the kernel duplicates them into the child's
   empty capability table before the child thread starts. The child receives
   them at slots 1 and 2 with generation 1, so the first two child handles are
   the fixed ABI values `0x8001` and `0x8002`. A spawn with only one initial
   capability is rejected. Source rights are reduced by removing MANAGE and
   TRANSFER; DUPLICATE is preserved so the shell can delegate the same console
   endpoints to its own children.
3. **Native runtime.** A standalone no_std `funos-runtime` crate wraps the arm64
   native syscall ABI, the 64-byte message layout, endpoint send/recv, spawn,
   wait, revoke, console read, write, and exit. User images link it statically;
   it is not POSIX/libc.
4. **Console service.** A separate user process uses `SYS_CONSOLE_READ` and
   direct write for the UART. Init creates two endpoints and gives both to the
   console service and shell:
   - endpoint A: shell -> console service output messages;
   - endpoint B: console service -> shell one-byte input messages.
   Output messages carry a byte length plus up to 52 payload bytes. Invalid
   endpoint traffic is ignored. The service is the only user process polling
   serial input.
5. **Shell.** The shell uses the two bootstrap endpoints, implements line
   editing (printable input, backspace/delete, CR/LF), and provides
   `help`, `echo <text>`, `run <image>`, and `exit`. `run` spawns a named initrd
   image with the shell's two console endpoints delegated, polls `wait` until
   exit, and prints the status. `exit` prints a bye line and exits 42.
6. **Init supervisor.** Init verifies spawn/wait with the child image, creates
   the endpoint pair, starts the console service and shell with those
   bootstrap capabilities, keeps its output endpoint long enough to serialize
   the shell-exit status through the console service, and exits 0 after the
   shell exits.
7. **Interaction test.** `tools/qemu.py` accepts a JSON list of
   `{expect, send}` steps and writes serial input after observed markers.
   `shell-smoke` sends help (with a DEL used to correct the command), echo, run
   child, and exit, then checks shell/child/init markers. Raw kernel diagnostics
   can still interleave with service output because they are direct console
   writes; service-to-service output ordering is deterministic through the
   endpoint FIFO.

## Deferred

- Blocking serial read/endpoint wait; current loops poll and spin.
- Kernel log routing through the console service and service restart.
- `exec` and process-owned address spaces.
- Shared-memory/blocking IPC (M3.2c3).
- Non-arm64 user ELF loaders and console-service instances.

## Consequences

- M3 now has a real separate user-space console service and a native shell
  over serial, exercised with actual QEMU serial input.
- Cross-process delegation of a small fixed bootstrap capability set exists,
  without exposing process/thread ids or an unrestricted cap-transfer API.
- The fixed slot-1/slot-2 bootstrap ABI is a bring-up contract; a later service
  manifest/name server should replace it with explicit per-service capabilities.
