# ADR-0096: FAT32 long file names (LFN)

- Status: Implemented (LFN names up to the 52-byte inline message limit)
- Date: 2026-12-19
- Related: ADR-0094, ADR-0095

## Context

ADR-0094 delivered standard FAT32 but only 8.3 short names. That was a
regression from CAPAXFS's 16-byte names and did not expose standard Windows/
Linux LFN directory entries. The Capax IPC message is fixed at 64 bytes: one
length word plus 13 words (52 bytes) for an inline name. The POSIX path starts
after a flags word, giving 48 bytes for a path.

## Decision

- Build the `alloc` crate from the installed rust-src in `tools/build-sysroot.sh`
  (next to `core`/`compiler_builtins`) and enable `fatfs`'s `alloc` feature.
- Add a small free-list heap (64 KiB) in the no_std FS service with a
  `#[global_allocator]` and an explicit out-of-memory handler. The service stays
  single-threaded.
- Use `DirEntry::file_name()` for listing/lookup. Names are no longer restricted
  to 8.3; creation, open, stat, unlink, mkdir, list and readdir work for long
  names.
- Widen the inline limits consistently:
  - FS/POSIX name: 52 bytes (one word length + 13 data words);
  - POSIX path/C path: 48 bytes (flags word before the path);
  - C `MAX_DIR_NAME`, native shell name buffer and directory result buffer: 52;
  - FS component validation: up to 52 bytes instead of 8.3.
- The host `tools/fat32.py` reader now assembles LFN entries (UTF-16LE) when
  verifying/listing files.
- Tests use a 19-character file in the C `posix-file-smoke` and an 18-character
  file in `posix-dir-smoke`; the latter also verifies `opendir/readdir` sees it.

## Limits

- Names longer than 52 bytes cannot be carried by one current FS/POSIX message.
  A 255-character standard LFN may exist on disk and is mapped to its short
  alias by the current listing/lookup; it is not addressable by its full name.
  Removing this last limit needs a chunked or shared-page name protocol.
- POSIX paths are limited to 48 bytes by the current request layout.
- ext4 is still not implemented.
- LFN storage is standard FAT32; host FAT32 tools see the names normally.

## Evidence

- `make posix-file-smoke-arm64` creates, reads and host-verifies
  `long-posix-file.txt` through the POSIX service, C libc and FS service.
- `make posix-dir-smoke-arm64` creates `long-file-name.txt`, lists it via
  `opendir/readdir`, unlinks it and completes the directory test.
- `tools/fat32.py verify` resolves LFN names and `fsck_msdos -n` accepts the
  generated image.
- H618 serial initrd base after LFN is 283,968 bytes, still below the 512 KiB
  region (ADR-0095).
- Full CI with alloc in all four target sysroots: 184.12 s, 150 smoke OK, 0
  warnings, 105 host tests.
