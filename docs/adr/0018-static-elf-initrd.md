# ADR-0018: Static ELF init loading and arm64 initrd handoff (M3.3a)

- Status: Accepted (2026-12-17)
- Date: 2026-12-17
- Scope: user ELF build/layout, static ELF64 parser, arm64 ELF loader,
  initrd boot-module handoff, and the first init ELF smoke
- Related: ADR-0011 (user address spaces), ADR-0014 (arm64 reference target),
  ADR-0015 (IPC), ADR-0017 (user-pointer IPC syscalls)

## Context

M3.2c2 established user-pointer IPC and an arm64 EL0 IPC payload, but the
kernel still executed only embedded test payloads. M3.3 needs a real static
ELF image, a boot-module initrd path, and a process created from loaded
segments before spawn/exec/wait and the first console shell.

The arm64 QEMU direct-ELF handoff is also a practical constraint: QEMU's
`-initrd` did not populate `/chosen/linux,initrd-*` for this ELF direct-boot
path in local testing, while x86_64 PVH did expose a boot module.

## Decision

1. **Separate user image.** A standalone no_std Rust crate under `user/init`
   builds a static ELF for arm64 with the existing target sysroot but a user
   linker script. It is linked at `USER_CODE_64` with separate PT_LOAD
   segments: text R+X, rodata R, data R+W. The initial image writes one line
   via the native write syscall and exits with code 42.
2. **Build pipeline.** `make init-image-arm64` builds `out/arm64/init.elf`;
   `init-smoke-build-arm64` links the kernel with the `init-smoke` feature;
   `init-smoke-arm64` boots QEMU with the initrd. The user crate is a separate
   workspace so kernel/host test builds are not affected.
3. **ELF parser.** `funos-kernel-core::elf` validates little-endian ELF64
   `ET_EXEC` files: expected machine, bounded program-header table, up to eight
   non-overlapping PT_LOAD segments, `filesz <= memsz`, file/memory ranges
   inside the user window, and an entry point inside an executable segment.
   The parser is allocation-free and host-tested.
4. **ELF loader.** The arm64 loader allocates a private user address space,
   allocates zeroed frames page-by-page for each segment, copies file bytes,
   leaves BSS zero, maps pages with segment W/X permissions, maps a writable
   user stack page, and creates a process/user thread at the ELF entry. Kernel
   stacks/process binding use the M3.1b2b/M3.2b paths.
5. **arm64 initrd handoff.** The QEMU runner generates a minimal DTB with a
   memory node and `/chosen/linux,initrd-start|end`, and loads the initrd with
   QEMU's loader device at `0x41000000`. The kernel receives it through the
   existing BootInfo module path and `memory::init` reserves it. x86_64 PVH
   continues to use QEMU's `-initrd`; arm32/x86_32 initrd is not claimed yet.
6. **arm64 boot stack.** The loader exposed that the initial 32 KiB boot stack
   was insufficient and could overwrite BSS state; the arm64 linker stack is
   increased to 128 KiB in BSS. This does not change the loaded file size.
7. **Verification.** `init-smoke` requires the kernel capability/IPC self-test
   markers plus `funos: init starting`, `funos-init: hello`, task exit code 42,
   and idle scheduling. Only arm64 is wired for this first init vertical slice;
   all four targets continue to compile with their existing smokes.

## Deferred

- spawn/exec/wait, init manifest, service restart, and process/address-space
  teardown (M3.3b).
- User capabilities for init/console service, kernel-to-user bootstrap, and
  real console input/output service (M3.3b/M3.4).
- Native shell line editing and built-ins (M3.4).
- Blocking IPC waits and shared-memory mapping (M3.2c3, deferred until the
  process/address-space path can own mapping and teardown).
- Initrd boot modules for x86_64/arm32/x86_32 and a multi-file initrd archive.

## Consequences

- The kernel now executes a static ELF loaded from an initrd boot module on the
  arm64 reference target; the init program is a real separate binary, not an
  embedded machine-code payload.
- W^X is enforced by both ELF PF flags and user page-table permissions.
- The ELF loader is intentionally small and fixed-capacity; dynamic linking,
  RELRO, demand paging, and general ELF are not part of M3.
- The next work is process lifecycle/spawn and the console service rather than
  more image formats.
