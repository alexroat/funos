# Compiling and porting C programs

Capax has a real source-level C toolchain, but it is not a Linux ABI or a
complete POSIX.1 libc. Programs are compiled statically for **arm64** with
Capax's own startup, headers and libc, and are loaded from the Capax initrd.

## What already works

`tools/capax-cc` uses an installed clang as the C front end, builds `crt0`,
the Capax libc and the program, and links with `rust-lld` using the Capax user
linker script. There is no dynamic loader, no shared library and no Linux
syscall interface.

The in-tree POSIX shell (`user/posix/examples/sh.c`) and multicall utilities
(`user/posix/examples/u.c`) are themselves C programs built by the same
toolchain and run above the user-space POSIX service. The `unix-demo` session
shows them in use.

`user/posix/examples/portcheck.c` is a compact portability harness. It uses
standard C and the supported Capax/POSIX subset:

- `printf`/`snprintf`, `malloc`/`free`, `getenv`/`setenv`/`unsetenv`;
- `open`/`read`/`write`/`close`, `stat`, `unlink`, `opendir`/`readdir`;
- `getcwd`, `getpid`;
- `fork` + `pipe` + `waitpid` with exit status;
- `signal` + `raise`;
- `pthread_create`/`pthread_join`.

It is compiled by `capax-cc`, included in the QEMU initrd, and run from the
POSIX shell by the shell smoke test:

```sh
run portcheck
capax-portcheck: start argc=1
capax-portcheck: env ok
capax-portcheck: cwd=/
capax-portcheck: file/dir ok
capax-portcheck: signal ok
capax-portcheck: fork/pipe ok
capax-portcheck: pthread ok
capax-portcheck: ok
```

## Compile a program

```sh
tools/capax-cc -o out/arm64/foo.elf foo.c
```

Multiple source files are accepted. The wrapper uses the Capax headers and
libc automatically; its options are limited to `-o` and source files. The
result is a stripped, static arm64 ELF.

To run it, add an entry to the QEMU initrd (`out/arm64/initrd.img`) or add a
Make target and `make_initrd.py` argument like the existing programs, then use
the shell's `run` builtin:

```sh
run foo arg1 arg2
```

`run` spawns an initrd image by name. When the QEMU full/desktop `u-full`
image is in use, commands with a path or a bare name also resolve to ELF files
on the FAT32/ext4 filesystem (explicit path, or `$PATH` with `/bin` default).
For example, `/bin/fshello one two` and `fshello only` execute standalone
static ELFs up to 128 KiB. POSIX `execv` still uses initrd image names; there is
no dynamic loader, shebang or direct script execution. A rootfs image can be
built with `make rootfs-image-arm64`, including `/Applications/*.app` bundles
with `Contents/Info.capax` and `Contents/MacOS/<executable>`; the FAT32 writer
now supports long-name entries. See [capax-apps.md](capax-apps.md) for the
bundle format and `apps`/`open` commands.

## What can be ported

Programs that write to the supported C/POSIX subset and can be built as one
static arm64 image. This includes small command-line utilities, file/text
tools, simple servers/clients using the socket and poll/select APIs, and
programs using the basic fork/wait/signal and pthread facilities. The shell and
utility image are substantial existing examples.

## What still needs work

- **Toolchain targets:** the C toolchain is arm64 only; x86_32, x86_64 and
  arm32 do not yet have a C/POSIX toolchain.
- **Linking:** no dynamic linker/shared libraries; no `dlopen`, constructors,
  `atexit`; static filesystem ELF execution is limited to 128 KiB and is exposed
  through `u-full`, not a direct `execve` of arbitrary files from every program.
- **libc:** no `qsort`, `getopt`, `isatty`, `scanf`, locale, floating-point
  `printf`, full stdio, `termios`/`ioctl`, or a complete errno/POSIX surface.
- **Processes:** `fork` is arm64-only; no process groups/sessions, credentials,
  job control, `execve` environment vectors, direct shell `exec file` or
  signal-disposition reset for filesystem exec. Filesystem ELF execution works
  through `u-full` and `/bin` (ADR-0184).
- **Threads/signals:** basic pthreads without cancellation/attributes;
  signal support is a foundation rather than full POSIX realtime/process
  semantics.
- **Memory/files:** anonymous `mmap` is supported, but file/shared mappings and
  POSIX shared memory names are limited.
- **UI:** the desktop and terminal are native user-space services; there is no
  POSIX display/input stack or X/Wayland server yet.
- **H618:** the 512 KiB H618 initrd has only an 880-byte margin. New binaries
  must not be added there without first reducing the image (for example, a
  production shell without test-only builtins).

## Practical porting checklist

1. Build with `tools/capax-cc` and resolve missing headers/functions.
2. Remove Linux-specific APIs and dynamic linking; provide small local
   replacements for missing libc helpers.
3. Keep the program arm64 and static; use the Capax startup/libc rather than a
   host libc.
4. Add the ELF to the QEMU initrd and invoke it with `run NAME ...`.
5. Test with QEMU and add a shell or dedicated smoke test; keep H618's limited
   image size in mind.

Porting large autotools/CMake projects is not yet a drop-in operation: they
normally assume a fuller libc, dynamic libraries, a filesystem executable
loader and many platform headers. Small C programs and utilities are the
current practical target.
