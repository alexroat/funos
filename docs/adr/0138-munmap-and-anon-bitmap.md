# ADR-0138: real `munmap` and anonymous bitmap reuse

- Status: Implemented (arm64 anonymous mappings)
- Date: 2026-12-31
- Related: ADR-0137

## Context

ADR-0137 mapped anonymous pages append-only and left `munmap` as a no-op.
That leaks the 1 MiB anonymous window and cannot return pages to the allocator.
A process-level bitmap makes unmap and first-fit reuse possible.

## Decision

- Replace `ProcessMeta.anon_pages` with a 256-bit `anon_used` bitmap.
- `map_anonymous_pages` allocates the first contiguous free run, maps zeroed
  frames there, and sets the bits.
- New `SYSCALL_ANON_UNMAP(address, pages)` (0x3b):
  - validates page alignment/range and that every page in the range is marked;
  - walks the current user page tables, validates every leaf present;
  - clears the PTEs, drops CoW references and frees frames (`cow_release_page`
    then `release_frame` when last), flushes the TLB;
  - clears the bitmap bits.
- Fork inherits the bitmap along with the CoW-cloned address space; exec and
  process creation reset it; address-space teardown still frees any mapped pages.
- C `munmap` now validates page alignment/length and calls 0x3b; `mmap` uses the
  same bitmap first-fit path. `mprotect` remains a no-op stub.
- `mmaptest`:
  - still checks zero/alignment/two mappings/fork child append;
  - unmaps the first 8 KiB mapping and verifies a new 8 KiB mmap reuses the exact
    same address and is zeroed again; unmaps that result.

## Current limits

- `munmap` requires an entirely mapped range; partially unmapped ranges fail.
- no `mprotect`, `brk`/`sbrk`, file/shared mappings, MAP_FIXED, guard pages, ASLR
  or page-fault/demand paging; no huge pages.
- Free pages may remain in page-table leaf nodes; page tables are released only
  at process teardown.
- Per-process range is still 256 pages/1 MiB; malloc does not use mmap.
- arm64 only; x86_64/32-bit entry points are stubs.
- CoW pages are released safely but there is no per-range lock or concurrent
  mmap/munmap serialization beyond the process-table lock.

## Verification

- `mmaptest` prints `capax-mmap: ok` with fork data visibility, child append map,
  munmap and exact-slot reuse.
- Kernel map/unmap syscall build and all-target CI must remain green.

## Evidence

- `mmaptest` prints `capax-mmap: ok`, including exact-slot reuse after munmap.
- CI: 375.45 s, 159 smoke OK, 0 warnings, 107 host tests; full initrd 539,256
  bytes; H618 base 440,848 bytes; native image 304,568 bytes.
