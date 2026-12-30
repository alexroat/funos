# ADR-0128: static `__thread` TLS on AArch64

- Status: Implemented (C static TLS, local-exec, 512-byte block)
- Date: 2026-12-30
- Related: ADR-0078, ADR-0110, ADR-0127

## Context

Threads had only a per-thread TLS pointer (TPIDR_EL0) used for the pthread
TCB and per-thread errno. C `__thread` variables were unavailable because the
user ELF linker script dropped TLS sections and there was no TP/TLS layout.

## Decision

- AArch64 variant I layout:
  - TP points at the pthread TCB;
  - the first 16 bytes are a TCB header (`self`, `dtv`);
  - TLS data starts at TP+0x10 and lives in a 512-byte `tls_area` inside each
    `pthread_slot`;
  - TCB fields (`start`, `arg`, etc.) follow the TLS area.
- User linker script:
  - adds a `PT_TLS` program header;
  - places `.tdata` and `.tbss` in the data `PT_LOAD` and TLS segment;
  - exports `__tdata_start/__tdata_end/__tbss_start/__tbss_end`;
  - page-separates the data segment from text using the location counter while
    keeping `.tdata` section alignment at 16 (so LLD computes TP+0x10, not
    TP+0x1000);
  - asserts the TLS block is <=512 bytes.
- Runtime:
  - `_start` initializes the main TCB and copies `.tdata` before setting TP;
  - `pthread_create` initializes each worker TCB/TLS area before kernel thread
    creation;
  - `.tbss` is zeroed;
  - no kernel ABI change; TP is still set through the existing thread TLS
    mechanism.
- `threadtest` now uses `__thread int tls_probe = 7` and `__thread int
  tls_bss_probe`:
  - main sets 11/44; worker must see initial 7/0, sets 22/33;
  - main must still see 11/44 after join.
- This uses the compiler's default local-exec TLS model; all C images link
  through the same script.

## Current limits

- C static TLS only; no C++ `thread_local`, dynamic TLS, DTV, TLS destructors
  or `__tls_get_addr`.
- 512-byte static TLS block per C image (link-time assertion); no dynamic
  allocation or module TLS.
- No `dlopen`; once a dynamic linker exists, static TLS assumptions will need
  revisiting.
- TCB/TLS layout is a private Capax ABI, not Musl/glibc/ELF TLS ABI compatible.
- Fixed four pthread slots; each TCB now includes the TLS area (BSS only).
- TLS is AArch64-specific: x86_64/arm32 C images remain on the existing
  toolchain path and do not have this TLS layout.
- No TLS instrumentation by tools; no per-thread locale or stack protector.

## Verification

- Linker emits PT_TLS with p_align 16 and tprel offset 0x10; `.tdata` contains
  7 and `.tbss` is zero.
- `threadtest` verifies initial values, main/worker isolation and subsequent
  joins; all existing shell tests remain green.

## Evidence

- `threadtest` passes with `.tdata` initial 7, `.tbss` initial 0, worker values
  22/33 and main values 11/44 after join; `errno` worker/main isolation still
  passes.
- ELF: PT_TLS p_align 16, tdata filesz 4, memsz 0x14; disassembly uses TP+0x10.
- CI: 223.94 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  752,760 bytes; H618 base 486,024 bytes; native image 304,568 bytes.
