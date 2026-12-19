# ADR-0078: source-level C toolchain (`capax-cc`) and minimal libc

- Status: Implemented first C toolchain milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0075, ADR-0077

## Context

The POSIX profile requires that C applications be recompiled from source for
capax; Linux binaries and the Linux syscall ABI are deliberately not supported.
Before file I/O and process APIs can be used from C there must be a reproducible
cross-compilation path, startup code and a freestanding C library.

## Decision

Add a small, self-contained C toolchain for arm64-capax:

- `tools/capax-cc` uses the installed clang/LLVM as the C front end with an
  arm64 bare-metal target (`aarch64-none-elf`, freestanding, no host headers)
  and links with the Rust 1.80 `rust-lld` and `targets/arm64-user.ld`.
- Startup `_start` calls `main()` and then `_exit()`; it lives in the first
  `.text._start` section as required by the user linker script.
- The freestanding libc (`user/posix/libc.c`, header `user/posix/include/
  unistd.h`) provides:
  - `write(1|2, buffer, count)` by building native `MSG_OUTPUT` messages and
    sending them to bootstrap endpoint cap 0;
  - `_exit(status)` through native syscall 2.
- `user/posix/examples/hello.c` is compiled by `make posix-hello-build` and
  packed into both normal and desktop initrds as entry `hello`.
- The shell command `run hello` spawns the C image with the same console/terminal
  output and input endpoints used by native test images. A QEMU smoke target
  (`posix-hello-smoke`) verifies the C output and exit code 0.

The program is ordinary source-level C but its ABI is the native capax ABI:
bootstrap capability slots and the native endpoint/message syscalls. There is
no POSIX personality process or Linux syscall translation yet.

## Evidence

- `capax-cc` produces an ELF64 AArch64 static executable; entry is `_start` at
  `0x1000001000`, with text/rodata segments accepted by the existing user ELF
  loader.
- QEMU output: `capax-init: services started`, `capax-shell: ready`,
  `capax> run hello`, `capax-hello: hello from C`, `exit 0`; smoke OK.
- Full `make ci`: exit 0 in 62.6 s incremental, 0 warnings, 105 host tests,
  145 smoke OK results.

## Limits and next

- The libc has only console output and process exit. There is no `read`, file
  API, malloc, printf/stdio, errno, signals, or dynamic linking. The only
  headers are `unistd.h` for those two calls and the C compiler's freestanding
  builtins.
- `write(1)` works because the shell spawns the child with the terminal/console
  output endpoint in cap 0; this is a bootstrap convention, not a POSIX
  process/fd model. The next step is to give C programs the FS fd protocol
  (open/read/write/close) through a POSIX personality/VFS server, then add
  libc wrappers and per-process fd/cwd/stdio state.
- No Linux binary compatibility and no binary ABI stability claim; the
  source-level toolchain is intentionally minimal.
