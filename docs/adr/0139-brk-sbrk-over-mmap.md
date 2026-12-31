# ADR-0139: `brk`/`sbrk` over a reserved anonymous arena

- Status: Implemented (fixed arena, libc-level break)
- Date: 2026-12-31
- Related: ADR-0137, ADR-0138

## Context

Many C sources use `sbrk`/`brk` for a heap or query a program break. The
kernel has no dedicated brk region, but libc can reserve a contiguous arena
from the anonymous `mmap` mechanism and manage the break inside it.

## Decision

- On the first `brk`/`sbrk` call, libc reserves 64 anonymous pages (256 KiB)
  through `mmap` and records base/size/offset.
- `sbrk(increment)` moves the offset within the arena, returns the previous
  break on success or `(void *)-1`/ENOMEM when out of range.
- `brk(address)` validates that the address lies inside the arena and sets the
  break, returning 0 or ENOMEM.
- A small atomic spinlock serializes break updates across C threads.
- The arena is a normal anonymous mapping: it is zeroed, CoW-inherited over
  fork, freed at process teardown, and consumes anon-window pages when used.
- `brktest` calls sbrk(0), grows by 4096, writes both ends, checks sbrk(0) moved
  by 4096, shrinks with brk(first), checks sbrk(0) and that data remains;
  prints `capax-brk: ok`.

## Current limits

- The break is libc-owned, not an ELF program break; no initial mapping based on
  the loaded image size and no kernel brk syscall.
- The arena is fixed at 256 KiB; growth beyond it fails. The whole arena is
  mapped eagerly, so most of it may be unused.
- Shrinking does not unmap prefix pages; they stay mapped until process teardown.
- No integration with malloc (which still uses the static 64 KiB heap), no brk
  page-table/accounting integration beyond the underlying mmap, no ASLR.
- `brk(0)` is not a query (use `sbrk(0)`).
- `sbrk` uses `long` rather than `intptr_t` in this minimal sysroot.
- Not implemented on architectures without anonymous mmap.

## Verification

- `posix-shell-smoke`: `capax-brk: ok` after the mmap/munmap tests.

## Evidence

- `posix-shell-smoke`: `capax-brk: ok` after the mmap/munmap tests.
- CI: 239.04 s, 159 smoke OK, 0 warnings, 107 host tests; full initrd 543,352
  bytes; H618 base 444,944 bytes; native image 304,568 bytes.
