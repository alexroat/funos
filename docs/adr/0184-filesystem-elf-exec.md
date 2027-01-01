# ADR-0184: filesystem ELF execution and `/bin`

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0087, ADR-0095, ADR-0105, ADR-0147, ADR-0182, ADR-0183

## Context

ADR-0087/0147 provided `SYSCALL_EXEC` for named initrd images. The C userland
and POSIX shell could not execute an ELF file stored on the mounted FAT32/ext4
filesystem, and there was no `/bin` tree or PATH lookup. The user asked to
close the structural gap after the common-tool work.

## Decision

1. **Kernel image replacement from memory.** Add `SYSCALL_EXEC_IMAGE` (0x3d;
   arm64 POSIX builds). Its arguments are a user image pointer, a byte length
   and an optional argv endpoint handle. The kernel copies at most 128 KiB into
   a static BSS staging buffer, validates/loads the ELF with the same
   `load_user_image` path as initrd images, switches the address space and
   delivers the optional argv capabilities in x0. A single atomic busy flag
   prevents concurrent staging-buffer races.
2. **Reset process upcalls on image replacement.** A process that execs must
   not retain the previous image's user upcall entry/link addresses. Reset the
   per-process upcall state in both the named and memory exec paths after the
   address-space swap.
3. **`u-full` filesystem fallback.** The full multicall utility image (`u-full`)
   resolves an explicit path (`/bin/fshello`) or a bare name through `PATH`
   (default `/bin`), reads the ELF, builds the child argv/environment stream and
   invokes `SYSCALL_EXEC_IMAGE`. On success the same process image becomes the
   target program, so shell argv, redirections, pipelines and wait status are
   preserved. The shell, shared libc and lean `u.elf` are unchanged.
4. **`/bin` rootfs and test.** Add a small static `fshello` C program and a
   stdlib-only FAT32 writer (`tools/fat32.py write`, currently 8.3 names). Build
   `out/arm64/rootfs.img` with `/bin/fshello`, `/bin/hello` and `/bin/sh`.
   Add `posix-fs-exec-smoke`, the interactive `userland-demo` and the scripted
   `fs-exec-demo` targets.

## Evidence

`posix-fs-exec-smoke` executes `/bin/fshello` with arguments and checks the
exit status, resolves bare `fshello` through `/bin`, runs `/bin/sh -c ...`
(which itself spawns `u` and receives the child-exit upcall), and runs
`/bin/hello`. `fs-exec-demo` produces `out/arm64/fs-exec-demo.png`; `make
userland-demo` boots the rootfs image with the desktop/terminal. CI loads the
full initrd plus the rootfs disk.

The clean version of the smoke also covers the stale-upcall failure: before
resetting the upcall vector, the filesystem `/bin/sh` received a SIGCHLD
upcall at its old `u` entry address and faulted; after the reset it exits 0.
CI passed with **337.17 s, 160 smoke OK, 0 warnings and 107 host tests**.

## Limits

- arm64 only; the other kernel targets and C toolchains do not implement this
  syscall.
- Static ELF only, at most 128 KiB, no dynamic linker/loader, no shebangs, no
  ET_DYN or interpreter handling. The argv/environment payload keeps the
  existing 364-byte startup limit.
- Filesystem execution is exposed through `u-full`'s fallback; POSIX `execv`
  in libc still replaces initrd images by name. A direct shell `exec file` and
  `execve` from arbitrary programs remain future work.
- Filesystem exec does not currently send the POSIX exec-reset for caught
  signal dispositions; `u` has no caught dispositions, and the kernel now
  resets the stale generic upcall vector. Extending this to arbitrary callers
  needs the POSIX reset before the image swap.
- The rootfs writer accepts 8.3 names only and does not maintain FSInfo; the
  fabricated FAT chain/BPB is sufficient for the Capax reader and standard host
  readers. Long names, symlinks, executable permissions and a `/bin` toolchain
  install are not implemented.
- H618 keeps the lean 512 KiB image: the new rootfs/demo and filesystem-gated
  fallback are QEMU full/desktop features until H618 headroom is addressed.
