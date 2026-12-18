# ADR-0091: copy-on-write fork and inheritance of special mappings

- Status: Implemented arm64 mechanism (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0084, ADR-0086, ADR-0088, ADR-0089

## Context

Fork still copied every private user page into new frames and skipped shared,
device, DMA and surface windows entirely. The user listed both full-copy/no-CoW
and the missing special mappings as remaining limits. POSIX fork semantics need
writable private pages to be isolated while read-only code can be copied, and
shared/device mappings must remain inherited rather than silently disappear.

## Decision

- Add a 512-entry arm64 CoW frame table keyed by physical page. A newly shared
  writable page starts with two references (parent + child); an existing entry
  gains one reference for another child. Frame release removes the entry only
  when the last mapping goes away.
- During fork, writable private pages are mapped read-only in both address
  spaces, the parent PTE is changed to read-only, and the CoW reference is
  registered. After the clone, a cross-CPU TLB shootdown publishes the parent
  permissions. Read-only code pages are still copied.
- Pages already in the CoW table are logically writable even though their PTE
  is read-only. Fork treats them as writable (sharing them again or copying the
  child writable), which avoids handing a child a read-only private data copy.
- The arm64 data-abort path first attempts a CoW fix: with one reference it
  restores the current PTE to writable; with more references it allocates a new
  frame, copies the page, updates the PTE and drops the old reference, then
  shoots down the TLB. If the frame is not a CoW page, the fault path reports
  and terminates as before.
- Address-space teardown uses the CoW reference count: shared frames are freed
  only for the final mapping, while private/copied frames are freed directly.
- Shared, device, DMA and surface windows are inherited by mapping the same
  physical frames/device pages with the parent's PTE attributes. Their objects
  are retained by full capability inheritance; teardown already skips those
  windows. This supersedes the old "special mappings not copied" fork limit.
- The CoW table is bounded (512 pages); if it is full, fork falls back to an
  eager writable copy for that page instead of failing.

## Evidence

- C-shell smoke: `forktest` now also checks a global memory probe; child writes
  its copy, parent retains its pre-fork value → `funos-fork: memory-ok`, alongside
  the existing marker/cwd checks.
- `shmemtest` creates and maps a shared page, forks, the child writes and exits,
  and the parent observes the child's value → `funos-shmem: child wrote` and
  `funos-shmem: shared-ok`.
- All POSIX file/dir/stdin/hello/shell smokes, H618 reduced-initrd check and the
  native/desktop/SMP CI targets pass. Full rebuild CI: 144.63 s, 149 smoke,
  0 warnings, 105 host tests; incremental follow-up: 101.81 s, 149 smoke.

## Limits

- CoW is arm64-only and covers writable private pages; read-only code is still
  copied rather than shared. The 512-entry table means large processes can fall
  back to eager copies. Fork OOM rollback can leak CoW references; no formal
  proof of TLB/SMP behaviour yet.
- Shared mapping inheritance is tested; device/DMA/surface inheritance uses the
  same raw mapping path but has no dedicated user smoke. Device access preconditions
  remain the inherited capabilities, not a new Linux-style device VFS.
- Still no authoritative POSIX process server, signals, process groups, per-process
  stdio/credentials, sockets/threads/timers or POSIX `/dev` front-end. Exec is
  still initrd-name-only; arm64 is the only fork/CoW target.
