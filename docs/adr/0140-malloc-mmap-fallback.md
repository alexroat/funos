# ADR-0140: malloc large-allocation mmap fallback

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0125, ADR-0137, ADR-0138

## Context

`malloc` used a fixed 64 KiB static heap. Larger allocations or heap
exhaustion failed even though anonymous pages are now available. A simple
fallback can map page-sized regions from the kernel and return them to the
kernel on free.

## Decision

- Small allocations (up to 8 KiB) still use the 64 KiB first-fit static heap.
- Large allocations and the static-heap-exhausted fallback use
  `malloc_mmap_block`:
  - round payload to 16 bytes and request whole anonymous pages via `mmap`;
  - prepend a 32-byte block header with size, free flag and an `MMAP` magic;
  - return the page-aligned base + header.
- `free` recognizes the MMAP magic, rounds the header+payload to pages and
  calls `munmap`; otherwise it runs the existing static coalescing path.
- `realloc` keeps its copy/min/free behavior and works across static/mmap
  allocations.
- Static heap blocks carry a `STATIC` magic; split remainders inherit it.
- `malloctest` now allocates 40,000 bytes, writes both ends, reallocs to 50,000
  and verifies data, then frees.

## Current limits

- Each large allocation is a separate mapping; no pooling, coalescing across
  mmap chunks or reuse between allocations (munmap returns pages to the kernel).
- Fixed 8 KiB threshold; page-granular overhead for medium allocations.
- Static heap remains fixed at 64 KiB for small allocations; no growth.
- No `mremap`, no aligned_alloc/posix_memalign, no malloc_usable_size or
  allocator statistics.
- `munmap` on free requires the mapping to be entirely mapped; allocator-owned
  block is.
- Fork CoW shares pages; free in one process only unmaps its own address space.
- C threads share the allocator spinlock, but callbacks/allocator hooks are not
  supported.

## Verification

- `malloctest` prints `capax-malloc: ok` including large mmap allocation and
  realloc.
- All existing shell/network/TLS tests remain green.

## Evidence

- `malloctest` prints `capax-malloc: ok` with the 40,000/50,000-byte large and
  realloc checks.
- CI: 234.96 s, 159 smoke OK, 0 warnings, 107 host tests; full initrd 543,352
  bytes; H618 base 444,944 bytes; native image 304,568 bytes.
