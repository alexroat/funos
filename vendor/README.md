# Vendored third-party crates

These crates are vendored for the FAT32/ext4 filesystem backends and the smoltcp
network service so the Rust 1.80.0 toolchain and offline builds keep working. They retain their upstream licenses
(MIT, or MIT/Apache-2.0; see each crate's LICENSE files).

| Crate | Version | License | Local modifications |
| --- | --- | --- | --- |
| `fatfs` | 0.3.0 | MIT | Path/no-std dependencies, no `std` default feature, LFN/alloc enabled, obsolete `feature(alloc)` removed, canonical `.`/`..` entries on `create_dir`, alloc imports made path-correct, warnings suppressed. |
| `core_io` | 0.1.20210325 | MIT/Apache-2.0 | Removed Rust features that no longer exist (`question_mark`, `doc_spotlight`, etc.), retained `specialization` under `RUSTC_BOOTSTRAP`, fixed the pre-1.62 compiler-commit mapping to the bundled snapshot, removed obsolete `doc(spotlight)` attributes for Rust 1.80, local build dependencies. Only the used I/O snapshot is kept. |
| `byteorder` | 1.4.3 | MIT/Apache-2.0 | Local path dependency, no-std defaults for the FS build, warnings suppressed. |
| `bitflags` | 1.3.2 | MIT/Apache-2.0 | Local path dependency for FAT32/fatfs, warnings suppressed. |
| `ext4_rs` | 1.3.3 | MIT | no_std ext4 driver; path dependencies, re-export of FileAttr/Ext4DirEntry/Ext4InodeRef, group-0 allocator fix, `fuse_mkdir` accepts full mode bits. |
| `bitflags` | 2.13.2 | MIT/Apache-2.0 | Local path dependency for ext4_rs; separate from the 1.3.2 copy. |
| `smoltcp` | 0.11.0 | MIT | no_std TCP/IP stack in `vendor/smoltcp`; path deps, std-only optional deps removed, warnings suppressed; DHCP/TCP/UDP used by net service. |
| `heapless` | 0.8.0 | MIT/Apache-2.0 | Path deps, non-no_std optional deps removed, warnings suppressed; smoltcp dependency. |
| `managed` | 0.8.0 | MIT/Apache-2.0 | Path dependency for smoltcp; warnings suppressed. |
| `hash32` | 0.3.1 | MIT/Apache-2.0 | Path dependency for heapless; warnings suppressed. |
| `stable_deref_trait` | 1.2.0 | MIT/Apache-2.0 | Path dependency for heapless; warnings suppressed. |
| `log` | 0.4.14 | MIT/Apache-2.0 | Local path dependency to `cfg-if`, no-std defaults, warnings suppressed. |
| `cfg-if` | 1.0.0 | MIT/Apache-2.0 | Local path dependency, warnings suppressed. |
| `rustc_version` | 0.1.7 | MIT/Apache-2.0 | Local path dependency to `semver`, host build tool, warnings suppressed. |
| `semver` | 0.1.20 | MIT/Apache-2.0 | Local path dependency, warnings suppressed. |

The FAT filesystem is a standard on-disk FAT32 volume; the patches do not
change the format. `tools/fat32.py` formats standard images and verifies files
from the host, including LFN entries. The FS service provides a 256 KiB heap for
LFN allocations. LFN names and POSIX paths up to 255 bytes travel through chunked IPC;
longer-than-255-byte names fall back to short aliases. POSIX CWD/getcwd also
support 255 bytes.
