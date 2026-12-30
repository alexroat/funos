# ADR-0125: static heap and `malloc`/`free`/`calloc`/`realloc`

- Status: Implemented (fixed per-image heap)
- Date: 2026-12-30
- Related: ADR-0078, ADR-0101, ADR-0110

## Context

C images had no dynamic allocation, blocking source-level compatibility for
utilities and applications. The kernel has no anonymous mmap/brk yet, so the
first allocator must stay in user space and avoid new kernel policy.

## Decision

- Reserve a 64 KiB aligned BSS heap per C image.
- Implement a first-fit allocator with 32-byte block headers:
  - 16-byte alignment;
  - split remains > header+16, free coalesces adjacent free blocks;
  - a small atomic spinlock protects allocator metadata.
- C API: `malloc`, `free`, `calloc` (overflow check + zeroing), `realloc`
  (allocate/copy/min/free).
- No kernel syscall, mapping, page fault or capability change.
- `malloctest` allocates/frees multiple blocks, checks calloc zeroing and
  realloc preserving data.
- Header `<stdlib.h>` added; the heap is visible only to C images that use
  libc (native-only image remains unchanged).

## Current limits

- Fixed 64 KiB per process; no grow/shrink, mmap/brk, arena selection or
  per-thread caches.
- `free` is not safe for invalid/double frees; no poisoning/debug checks.
- No allocation statistics/accounting, `malloc_usable_size`, `aligned_alloc`,
  `memalign` or `posix_memalign`.
- Allocator lock is a spinlock; no blocking wait or contention telemetry.
- No `atexit`, no stdio internals using malloc yet.
- Heap is in BSS and is zeroed by the ELF loader with the rest of BSS.

## Verification

- `malloctest` passes in `posix-shell-smoke`; existing file, socket, thread,
  signal, shell and all-target tests remain green.

## Evidence

- `malloctest` in `posix-shell-smoke` covers malloc/free, calloc zeroing and
  realloc preservation.
- CI: 219.98 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  668,840 bytes; H618 base 456,752 bytes; native image 304,568 bytes.
