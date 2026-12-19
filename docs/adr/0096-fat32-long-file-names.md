# ADR-0096: FAT32 long file names and long POSIX paths

- Status: Implemented (LFN names, POSIX paths and CWD up to 255 bytes; chunked IPC)
- Date: 2026-12-19
- Related: ADR-0094, ADR-0095

## Context

ADR-0094 delivered standard FAT32 but only 8.3 short names. ADR-0096 initially
added LFN through `fatfs`'s alloc feature, but the 64-byte inline IPC message
still limited names to 52 bytes and POSIX paths to 48 bytes. Standard FAT32
LFN entries can be up to 255 UTF-16 code units; POSIX paths need to carry
long names through the shell, POSIX service and C libc.

## Decision

- Build `alloc` from the installed rust-src in `tools/build-sysroot.sh`
  (next to `core`/`compiler_builtins`) and enable `fatfs`'s `alloc` feature.
- Add a small free-list heap (64 KiB at this milestone; 256 KiB after ADR-0098) in the no_std FS service with a
  `#[global_allocator]` and an explicit out-of-memory handler.
- Use `DirEntry::file_name()` for listing/lookup and allow long components in
  FAT path validation.
- Keep the 64-byte message ABI and add chunked transfers:
  - `MSG_FS_NAME_PART` (FS -> shell/POSIX) and `MSG_POSIX_NAME_PART`
    (POSIX -> C) carry names >52 bytes in 44-byte chunks (word 3..13, so no
    client IDs are overwritten);
  - `MSG_POSIX_PATH_PART` (C -> POSIX) stages paths >48 bytes in 36-byte
    chunks; words 12/13 remain PID/PPID. The POSIX service keeps a per-client
    staged path and consumes it for the following open/list/chdir/mkdir/unlink/
    rmdir request;
  - `MSG_POSIX_DATA_PART` returns CWD >52 bytes as chunks, so `getcwd` and
    `chdir` support directories up to 255 bytes.
- Widen buffers consistently:
  - FS/POSIX/C path maximum: 255 bytes (inline <=48, longer staged);
  - FS/POSIX/C name maximum: 255 bytes (inline <=52, longer chunked);
  - C `MAX_DIR_NAME`, `d_name`, native-shell list buffer: 255 bytes;
  - POSIX CWD: 255 bytes; C `getcwd` handles 52-byte inline data and chunked
    longer CWD.
- `tools/fat32.py` assembles UTF-16LE LFN entries and host-verifies long names.
- Tests:
  - C `posix-file-smoke` writes/reads/host-verifies a 63-byte file name;
  - C `posix-dir-smoke` creates and unlinks a 67-byte file name, checks it
    through `opendir/readdir`, and `chdir`/`getcwd`/`rmdir` a 58-byte directory;
  - native terminal smoke saves/lists/cats a 57-byte name and host-verifies it
    after reboot;
  - LFN host parser is exercised by all three.

## Limits

- LFN names are capped at 255 bytes in this protocol (ASCII names fit the
  standard 255-character limit; multi-byte UTF-8 LFN names can exceed it and
  fall back to short aliases).
- POSIX CWD/getcwd are now 255 bytes (inline data still 52 bytes when short).
- ext4 was still not implemented at this milestone (later added by ADR-0098). `ext4_rs` requires much newer Rust APIs
  (`error_in_core`, `alloc_c_string`, `array_from_fn`), so integrating it needs
  a toolchain migration; that is separate from this change.
- The root filesystem service still requires a preformatted FAT32 image
  (`tools/fat32.py`); no mkfs-on-mount.

## Evidence

- C `posix-file-smoke` and `posix-dir-smoke` pass with names longer than 52
  bytes; host `tools/fat32.py verify` resolves the LFN.
- Native terminal smoke saves, lists, cats and reboots a 57-byte name.
- H618 reduced initrd base is 341,864 bytes, below the 512 KiB region
  (ADR-0095).
- Full CI after full LFN/path/CWD chunking: 140.16 s, 150 smoke OK, 0 warnings,
  105 host tests.
- Previous full LFN/path chunking CI: 138.76 s, 150 smoke OK, 0 warnings,
  105 host tests. The native shell test now covers a 57-byte name across a
  reboot and host FAT32 verification.
