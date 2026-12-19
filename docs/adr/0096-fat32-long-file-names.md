# ADR-0096: FAT32 long file names and long POSIX paths

- Status: Implemented (LFN names and POSIX paths up to 255 bytes; chunked IPC)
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
- Add a small free-list heap (64 KiB) in the no_std FS service with a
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
    rmdir request.
- Widen buffers consistently:
  - FS/POSIX/C path maximum: 255 bytes (inline <=48, longer staged);
  - FS/POSIX/C name maximum: 255 bytes (inline <=52, longer chunked);
  - C `MAX_DIR_NAME`, `d_name`, native-shell list buffer: 255 bytes;
  - POSIX CWD remains 48 bytes and C `getcwd` data remains 52 bytes per
    response at this stage; a long directory cannot become CWD yet.
- `tools/fat32.py` assembles UTF-16LE LFN entries and host-verifies long names.
- Tests:
  - C `posix-file-smoke` writes/reads/host-verifies a 63-byte file name;
  - C `posix-dir-smoke` creates and unlinks a 67-byte file name and checks it
    through `opendir/readdir` (name chunking across FS -> POSIX -> C);
  - native terminal smoke saves/lists/cats a 57-byte name and host-verifies it
    after reboot;
  - LFN host parser is exercised by all three.

## Limits

- LFN names are capped at 255 bytes in this protocol (ASCII names fit the
  standard 255-character limit; multi-byte UTF-8 LFN names can exceed it and
  fall back to short aliases).
- POSIX CWD remains 48 bytes and `getcwd` returns 52 bytes per response; a long
  directory can be opened by absolute path but cannot yet be `chdir`'d into.
- ext4 is still not implemented. `ext4_rs` requires much newer Rust APIs
  (`error_in_core`, `alloc_c_string`, `array_from_fn`), so integrating it needs
  a toolchain migration; that is separate from this change.
- The root filesystem service still requires a preformatted FAT32 image
  (`tools/fat32.py`); no mkfs-on-mount.

## Evidence

- C `posix-file-smoke` and `posix-dir-smoke` pass with names longer than 52
  bytes; host `tools/fat32.py verify` resolves the LFN.
- Native terminal smoke saves, lists, cats and reboots a 57-byte name.
- H618 reduced initrd base is 292,416 bytes, below the 512 KiB region
  (ADR-0095).
- Full CI after full LFN/path chunking: 138.76 s, 150 smoke OK, 0 warnings,
  105 host tests. The native shell test now covers a 57-byte name across a
  reboot and host FAT32 verification.
