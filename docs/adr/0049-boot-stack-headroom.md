# ADR-0049: Boot stack headroom for M4a object state

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: boot stack sizing for all four targets before M4a device work
- Related: ADR-0047 (M4a boot foundation), ADR-0048 (capability transport)

## Context

The x86_64, x86_32, and arm32 boot stacks were 32 KiB; arm64 used 128 KiB.
`BootInfo` and the lazy `ObjectState` initialization in `process::init` are
stack-heavy. After M4a.2 added transfer metadata to every endpoint, the x86_64
`task-tlb-smoke` boot failed deterministically in the shared-memory self-test
with `OutOfMemory` before any transfer test ran. A forced rebuild with a 64 KiB
boot stack passed; the 32 KiB stack had overflowed and corrupted kernel state.
The failure was silent apart from the misleading `OutOfMemory` diagnostic.

## Decision

- All four targets use a 128 KiB boot stack. The arm64 stack already had this
  size; x86_64, x86_32, and arm32 are increased to match.
- The linker scripts document that BootInfo, lazy ObjectState initialization,
  and boot self-tests require this headroom.
- Per-thread kernel stacks, AP stacks, and IRQ stacks are unchanged; this
  decision only covers the boot CPU stack in BSS.

## Verification

- `make smp-tlb-smoke` passes on x86_64, x86_32, arm32, and arm64 at 2/4 vCPUs
  after a forced rebuild of every feature image.
- `make ci`: exit 0 in 143 s, 0 warnings, 103 host tests, and the full
  smoke/SMP matrix.
- The diagnostic in the shared-memory self-test now reports the failing error
  (`create failed: OutOfMemory`) rather than discarding it.

## Limits

- There is no automatic boot-stack watermark check yet. Future boot-time stack
  growth must be reviewed; moving `ObjectState` initialization off the stack or
  adding a guard/watermark is future hardening.
- This does not change per-thread kernel stack sizing for user services.
