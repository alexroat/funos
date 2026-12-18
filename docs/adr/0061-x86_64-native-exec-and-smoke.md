# ADR-0061: x86_64 native exec and exec-smoke

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: x86_64 `SYSCALL_EXEC` and exec-smoke coverage
- Related: ADR-0056, ADR-0057

## Context

The arm64 target handled `SYSCALL_EXEC` in its trap path and had an exec-smoke.
M4a.7's x86_64 port did not, so the x86_64 shell's `exec child` returned
`NotSupported` and x86_64 lacked exec-smoke. The M4a remediation goal added it.

## Decision

1. **Trap dispatch.** The x86_64 `int 0x80` dispatcher handles `SYSCALL_EXEC`
   before the generic syscall dispatcher. Non-task builds return the existing
   error.
2. **Image replacement.** The kernel copies the name from user memory, loads the
   named initrd image through the threaded ELF loader, and retains the process,
   capability table, thread, and kernel stack. It resets the saved user
   `InterruptFrame` (general registers, RIP, CS, RFLAGS, RSP, SS) to the new
   entry and `USER_STACK_TOP_64`, installs the new address-space root, switches
   CR3, detaches mapped DMA/shared buffers, and destroys the old private tree.
   Failures restore the appropriate negative syscall error.
3. **Images and tests.** Build `execstress` for x86_64 and add it to the x86_64
   initrd. Add `exec-smoke-x86_64` using `tools/exec-smoke.json`: the shell runs
   `exec child`, the child exits 7, and the init/shell/exit markers are checked.
   The existing arm64 exec-smoke remains.

## Verification

- `make exec-smoke-x86_64` passes: `funos-child: hello`, `funos-init: shell
  exit=7`, and task exit codes 7/0.
- `make ci`: exit 0, 136 smoke OK results; see ADR-0058.

## Limits

- Static initrd image replacement only; no argv/envp, dynamic loader, or exec
  from a filesystem. No x86_64 SMP exec-smoke; some SMP/AP smokes remain
  arm64-only. The M4a.7 process/spawn path itself is unchanged.
