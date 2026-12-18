# ADR-0066: M4b.2 CAPAXFS persistent filesystem and graphical shell demo

- Status: Accepted milestone (2026-12-18); M4b/M4c/H618 work continues
- Date: 2026-12-18
- Scope: block I/O, persistent filesystem service, graphical terminal shell
- Related: ADR-0063, ADR-0064, ADR-0065

## Context

M4b.1 proved virtio-blk discovery, transport initialization, queue setup and
capacity. The user then asked for a minimal, modular microkernel system that
boots and manages a filesystem on a device, with a usable graphical shell and a
clean service architecture. The M4b.1 service had no data path, no filesystem
and no file commands.

## Decision

1. **Block data path.** The block service uses its four-page queue DMA buffer
   for descriptors/rings plus request header/status and two 512-byte test
   buffers, performs a write/read self-test at sector 2047 of a 1 MiB raw disk,
   and serves sector read/write requests from the filesystem over separate
   block request/reply endpoints. Sector contents travel through the shared
   page capability described in ADR-0065.
2. **CAPAXFS v1.** A separate filesystem service owns a small flat filesystem on
   top of the block service:
   - sector 0 is a 512-byte superblock (`CAPAXFS1`, version 1, 16 fixed
     28-byte entries after a 16-byte header);
   - each entry stores a 16-byte name, size, used flag and name length;
   - entry `i` uses sector `1+i`; files are limited to 512 bytes and there are
     at most 16 files;
   - mount reads sector 0; an invalid magic initializes an empty filesystem;
   - operations are list, read, save and remove, with a shared page carrying
     the file bytes.
3. **Shell file API.** The shell receives filesystem request/reply capabilities
   and the shared page capability, then implements:
   - `ls`, `cat <name>`, `save <name> <text>`, `rm <name>`;
   - `help`, `echo`, `run`, `exec`, `exit` remain;
   - errors are reported as `bad file name`, `no filesystem` or
     `filesystem error`.
   The shell uses a 127-byte line buffer; the saved text plus newline is
   limited to one 512-byte file.
4. **Graphical shell.** The existing display/input/terminal services remain
   unchanged in role. The terminal spawns the shell with its fs capabilities,
   so the shell is the same code on the serial console and in the 640x480
   graphical terminal. A QMP test types `save hello world`, `cat hello`, `ls`,
   takes a 640x480 screendump, then reboots QEMU with the same disk image and
   checks that `cat hello` still returns `world`.
5. **Host-side verification.** The test target checks the raw image from the
   host: sector 0 starts with `CAPAXFS1` and sector 1 starts with `world\n`.

## Evidence

- `make m4b-fs-smoke` passes two QEMU arm64 visual boots with the same disk:
  filesystem mount, save/list/cat, graphical shell transcript, 640x480
  screendump and reboot persistence.
- The screenshot is at
  [docs/images/m4b2-graphical-shell-fs.png](../images/m4b2-graphical-shell-fs.png).
- Final `make ci` for M4b.2: exit 0 in 231.1 s (full rebuild), 0 warnings,
  105 host tests (26 ABI + 79 kernel-core), 140 smoke OK results. This includes
  all four baseline kernel builds, x86_64 and arm64 visual/shell tests, H3
  arm32 smoke, the M4b block self-test and M4b.2 filesystem persistence.
- The direct block smoke still verifies the sector-2047 self-test from the host.

## Limits and next

- CAPAXFS is deliberately minimal: no directories, permissions, timestamps,
  truncate/append semantics, free-sector allocator, concurrency, fsck, journal
  or atomic crash recovery. File count and size are fixed. It is a demo
  filesystem, not a production one.
- Block and filesystem services are arm64 QEMU virt only; x86_64 has the visual
  stack but no block/fs service yet. The H3 arm32 target has neither.
- The graphical shell is a full-screen 80x30 terminal with an 8x16 font and
  scrollback, not a desktop environment, window manager or GUI toolkit.
- The current board target remains Orange Pi Zero 3 / H618 64-bit. Network
  (M4c) began later with M4c.1 virtio-net ARP/ICMP (ADR-0067); audio began with
  M4d.1 virtio-snd playback (ADR-0068). DHCP/TCP/HTTP, H618 audio codec,
  H618 U-Boot/SPL/DTB and physical drivers are not implemented.
- The interactive demo target is `make m4b-fs-demo`; it uses
  `out/arm64/fs-demo.img` and opens a QEMU window with the graphical shell.
