# ADR-0141: real read/write `mprotect` for anonymous pages

- Status: Implemented (arm64, read/write only)
- Date: 2026-12-31
- Related: ADR-0137, ADR-0138

## Context

`mprotect` was a success-only stub. Anonymous pages now have a bitmap and
PTE management, so read/write protection can be enforced and CoW sharing can
be handled.

## Decision

- New `SYSCALL_ANON_PROTECT(address, pages, writable)` (0x3c):
  - validates the anonymous range and all bitmap bits;
  - walks the current user PTEs;
  - setting read-only clears AP_RW and sets AP_RO;
  - setting read/write clears AP_RO; if the page is in the CoW table it calls
    the existing CoW write-fault handler to private-copy or promote it, otherwise
    sets AP_RW directly;
  - flushes the TLB for the range.
- C `mprotect` validates page alignment/length and PROT_READ/PROT_WRITE, and
  calls the syscall. PROT_EXEC, PROT_NONE and non-anonymous ranges are rejected.
- `mmaptest` now changes the second mapping to read-only, forks/checks that the
  child still reads it, then changes it back to read/write and writes it.
- Process bitmap and fork/exec logic are unchanged.

## Current limits

- Only PROT_READ/PROT_WRITE; no PROT_EXEC, PROT_NONE, PROT_GROWSDOWN or pkeys.
- mprotect on non-anonymous mappings is unsupported (only anon window validated).
- No per-VMA permissions/protection tracking; page bits are the source.
- No mprotect of file/shared mappings, no guard paging or unmapped-hole handling.
- CoW is handled for anon pages, but no dedicated test forces a shared-ref CoW
  write through mprotect (the normal write fault path remains covered by fork).
- arm64 only; x86_64/32-bit stubs return false.

## Verification

- `mmaptest` prints `capax-mmap: ok` with read-only -> read/write round-trip
  after fork, plus existing map/munmap/reuse coverage.

## Evidence

- `mmaptest` prints `capax-mmap: ok` with read-only/read-write round-trip.
- CI: 385.78 s, 159 smoke OK, 0 warnings, 107 host tests; full initrd 543,352
  bytes; H618 base 444,944 bytes; native image 304,568 bytes.
