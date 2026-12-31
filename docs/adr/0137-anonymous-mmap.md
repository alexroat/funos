# ADR-0137: real anonymous `mmap` pages through a kernel mechanism

- Status: Implemented (arm64, append-only in this ADR; `munmap`/reuse added by ADR-0138)
- Date: 2026-12-31
- Related: ADR-0011, ADR-0102, ADR-0125

## Context

C programs had only a fixed 64 KiB malloc heap. There was no way to ask the
kernel for zeroed pages, so `mmap`/`brk` and larger allocations were missing.
The kernel already has page allocators, user page tables and process address
spaces; an anonymous mapping is a legitimate minimal mechanism.

## Decision

- Add `SYSCALL_ANON_MAP(pages)` (ABI 0x3a):
  - allocates zeroed frames and maps them RW/NX into the current process at a
    fixed 384 MiB user-window offset (`USER_ANON_BASE_64`);
  - the process records `anon_pages` and appends mappings at the next page;
  - total limit is 256 pages (1 MiB) per process; a failed map frees allocated
    frames;
  - each successful map flushes the local TLB.
- The anonymous window is disjoint from DMA (128 MiB), surface (256 MiB),
  shared (512 MiB), device (768 MiB), code and stack.
- `ProcessMeta.anon_pages`:
  - resets on process creation;
  - is inherited by `fork` (the CoW clone already contains the pages);
  - resets on arm64 `exec`, whose old address space frees old pages;
  - address-space teardown frees anonymous pages like normal private memory.
- Libc `<sys/mman.h>`:
  - `mmap` accepts only MAP_PRIVATE|MAP_ANONYMOUS, fd=-1, offset=0 and
    PROT_READ/PROT_WRITE, calls the syscall and returns the base or MAP_FAILED;
  - `munmap`/`mprotect` are temporary no-op success stubs (pages stay until
    process teardown; mprotect does not change permissions).
- `mmaptest` verifies page alignment, zero initial content, two distinct
  mappings, writes, readback, fork visibility, child append-does-not-overlap,
  and that `munmap`/`mprotect` return success.
- x86_64 and 32-bit arch entry points are stubs returning false (no anonymous
  mapping yet); the C toolchain/tests are arm64.

## Current limits

- Append-only; no `munmap`, no address reuse, no `brk`/`sbrk`, no MAP_FIXED,
  no guard pages, no ASLR.
- 1 MiB total per process; no page-fault/demand paging, swap or overcommit.
- No file-backed/shared mappings, no `PROT_EXEC`, and mprotect is not enforced.
- Only anonymous private mappings; addr hints, fd, offset and flags other than
  the tested pair are rejected with ENOSYS.
- `malloc` still uses its static 64 KiB heap; it does not yet grow through mmap.
- Not implemented on x86_64/arm32/x86_32; only arm64 maps pages.
- No huge pages, no accounting beyond anon_pages, no per-VMA metadata.

## Verification

- `mmaptest` in `posix-shell-smoke`: maps 8 KiB + 4 KiB, checks zeros/alignment,
  writes/reads, forks a child that sees parent data and maps a third page, then
  prints `capax-mmap: ok`.
- ABI layout test checks the anon window is inside the user window and disjoint
  from shared/device windows on both 32/64-bit constants.

## Evidence

- `posix-shell-smoke`: `capax-mmap: ok` (including fork inheritance and child
  append mapping).
- CI: 370.41 s, 159 smoke OK, 0 warnings, 107 host tests; full initrd 539,256
  bytes; H618 base 440,848 bytes; native image 304,568 bytes.
