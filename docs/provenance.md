# Provenance and licenses

## Project code

New capax code is licensed under **MIT OR Apache-2.0**. The license texts are in
the repository root (`LICENSE-MIT`, `LICENSE-APACHE`). No Linux kernel code is
used. The kernel, native services, native APIs, drivers, and boot code are Rust;
only entry/context-switch/boot primitives use assembly where unavoidable.

## Vendored components

| Component | Version | Source | License | Use |
| --- | --- | --- | --- | --- |
| `compiler_builtins` | 0.1.71 | crates.io / https://github.com/rust-lang/compiler-builtins | MIT OR Apache-2.0 (declared in upstream `Cargo.toml`) | `vendor/compiler_builtins`: compiler intrinsics and memory primitives for the no_std kernels. Compiled directly with rustc; its Cargo build script is not executed. Full crate source (src, libm, build.rs, Cargo metadata, README) is kept; examples/tests are omitted. |
| `smoltcp` | 0.11.0 | crates.io / https://github.com/smoltcp-rs/smoltcp | MIT | no_std TCP/IP stack in `vendor/smoltcp`; local path deps and std-only optional dependencies removed; warnings suppressed; DHCP/TCP/UDP. |
| `heapless` | 0.8.0 | crates.io / https://github.com/rust-embedded/heapless | MIT/Apache-2.0 | smoltcp dependency; path deps, optional std-only deps removed, warnings suppressed. |
| `managed` | 0.8.0 | crates.io | MIT/Apache-2.0 | smoltcp dependency. |
| `hash32` | 0.3.1 | crates.io | MIT/Apache-2.0 | heapless dependency. |
| `stable_deref_trait` | 1.2.0 | crates.io | MIT/Apache-2.0 | heapless dependency. |
| `ext4_rs` | 1.3.3 | crates.io / https://github.com/yuoo655/ext4_rs | MIT | no_std ext4 driver in `vendor/ext4_rs`; local patches for path deps, public type re-exports, group-0 allocation and full-width mkdir modes. |
| `bitflags` | 2.13.2 | crates.io | MIT/Apache-2.0 | `vendor/bitflags2`, used by ext4_rs alongside the 1.3.2 copy used by fatfs. |
| Rust `core` | 1.80.0 | installed `rust-src` component | MIT OR Apache-2.0 | Compiled from the local toolchain into a per-target sysroot at build time. Not copied into this repository. |

The `compiler_builtins` crate source was copied from the package cached by
Cargo for version 0.1.71; package SHA-256 and details are in
`vendor/compiler_builtins/PROVENANCE.md`. Its upstream package declares the
license as `MIT/Apache-2.0` but the crates.io archive used here did not include
a standalone license file. The license terms are the standard MIT/Apache-2.0
terms in this repository; the upstream project should be consulted for the
canonical per-file notices.

## Embedded font

`user/terminal/src/font8x16.rs` is derived from `font8x8_basic.h` in
[font8x8](https://github.com/dhepper/font8x8) by Daniel Hepper, which is
released into the public domain and is based on public-domain IBM VGA fonts by
Marcel Sondaar. The 8x8 glyph rows for ASCII 0x20..=0x7e were duplicated to
form 8x16 cells. The attribution/license header is retained in the source; the
derived glyph data remains public domain. Source snapshot SHA-256 (consulted
2026-12-18): `49d8df366296b203ca3211bc0672cf2a762135bf12710735b6292756b19dffd5`.
Derived source SHA-256: `f9e775432dab18ac2647a70ae0cb34f9c615373ce735179cdffdb488d3c025bb`.
No external image asset is used.


## Architecture references

Page-table formats and permission bits were derived from the architecture
manuals (for example the ARM Architecture Reference Manual ARMv7-A/R edition
DDI 0406B for short descriptors, and the Intel/AMD manuals for PAE, NX, and
x86_64 paging). No Linux kernel or QEMU source was copied into the kernel;
QEMU remains the test environment and is not a code donor.

## M4a device discovery and driver references

QEMU 9.2.1 `hw/arm/virt.c` was consulted to confirm the QEMU `virt` platform's
32 virtio-mmio transports and SPI numbering used by the device-tree discovery
test. QEMU 9.2.1 `hw/intc/arm_gic.c` was consulted to confirm GICv2 SPI
enable/priority/target register semantics and the uniprocessor `ITARGETSR`
RAZ/WI behavior used by the device-IRQ self-test; the implementation is
written from the GICv2 architecture specification and GICv2 register map.
QEMU 9.2.1 `hw/virtio/virtio-mmio.c` and `hw/arm/virt.c` were consulted to
confirm that QEMU's built-in virtio-mmio transports default to legacy version 1
and that `-global virtio-mmio.force-legacy=false` selects the modern transport
used by the M4a.4 runner. No QEMU source code was copied; the FDT parser is
implemented from the Devicetree specification and the DTB layout. QEMU remains
the test environment, not a code donor.

The M4a.4 user-space `capax-virtio` transport and `capax-display-service` are
implemented from the OASIS VirtIO 1.1/1.2 specification (modern virtio-mmio
register layout, feature negotiation, split virtqueue rings) and the VirtIO
GPU 1.2 device specification (2D control commands, struct layouts, response
codes, B8G8R8A8_UNORM format). The M4a.5 `capax-input-service` and the
`MultiQueue` helper are implemented from the VirtIO input device specification
(event queue and `virtio_input_event` layout). QEMU 9.2.1
`hw/input/virtio-input.c` and `virtio-input-hid.c` were consulted to confirm
that one available descriptor is consumed per EV_KEY/EV_SYN event; the
multi-buffer queue is capax code. QEMU 9.2.1 `hw/display/virtio-gpu.c` was
consulted to confirm the partial `TRANSFER_TO_HOST_2D` guest-offset and
resource-stride semantics; the display service's correct
`(y*surface_width+x)*4` offset fixed a duplicate-row bug found by the terminal
screendump. The M4a.6 terminal service, surface/damage protocol and visual
shell are capax code; the embedded public-domain font is recorded above. No
Linux driver or QEMU device-model code is copied. The M4a.3a device probe reads the virtio-mmio `DeviceID` register at
offset `0x008` and identifies GPU (16) and input (18) from that specification;
no QEMU device-model code was copied. The QMP client (screendump and raw
`send-key` script actions) uses QEMU's documented QMP JSON protocol; the test
pattern is generated by the capax display service (no external image asset).
The QMP key-injection smoke sends qcode `a` and validates the evdev code 30
produced by QEMU's standard key map. The M4a.6 terminal smoke uses the QMP
`keys` script action, which sends sequential `send-key` commands qcode by qcode
(letters/digits, `spc`, `ret`, and common punctuation) and validates the
terminal/shell transcript plus screendump. The bitmap font is the public-domain
derived font recorded above.

## x86_64 port references

The x86_64 user target and runtime syscall entry are project code written from
the System V AMD64 ABI and the installed Rust 1.80 toolchain. The PCI scan and
virtio-pci transport are implemented from the PCI Local Bus specification
(mechanism #1 configuration space) and the OASIS VirtIO 1.1/1.2 PCI transport
(common/ISR/device/notify capabilities and queue programming). QEMU 9.2.1
`hw/virtio/virtio-pci.c` and `include/standard-headers/linux/virtio_pci.h`
were consulted to confirm that QEMU's modern BAR4 contains common at 0x0, ISR
at 0x1000, device config at 0x2000 and notify at 0x3000 with a notify
multiplier of 4, and that the separate BAR1 is MSI-X. QEMU/SeaBIOS assigns the
BARs; the kernel reads them rather than assigning them. No QEMU, SeaBIOS,
Linux, or other device-model code is copied. The x86_64 QMP visual test uses
`-vga none` so the virtio-gpu scanout is the QMP screendump console. The
x86_64 completion path is a capax PCI INTx transport through the legacy 8259
PIC, with shared-line spurious-wake handling; no MSI-X or IOAPIC code is
imported. The PIC remap/EOI/unmask helpers are written from the Intel 8259A
programming interface, and the PCI Interrupt Line/Command semantics are from
the PCI Local Bus specification. QMP Shift chords are test-runner code using
QEMU's `send-key` qcode/chord interface; no host code is imported.

The device-manager request/reply protocol (DeviceDirectory transfer, count
message, per-device Device capability transfer) is project code built on the
existing capax endpoint capability syscalls. The terminal scrollback ring and
PageUp/PageDown view logic are project code; the eight-screen ring is stored in
BSS because the user stack is one 4 KiB page. The x86_64 exec path is a port of
the existing capax arm64 SYSCALL_EXEC semantics onto the x86_64 interrupt-frame
and address-space APIs; no external loader or libc is used. Mouse/compositor,
Unicode, MSI/IOAPIC, and a restartable device manager remain future work.

## Allwinner H3 board references

The H3 board port is written from the Allwinner H3/A31 user manuals for the
UART0 and GIC-400 register windows (UART0 0x01c2_8000, GICD 0x01c8_1000, GICC
0x01c8_2000) and from the QEMU 9.2.1 `orangepi-pc` machine layout (RAM
0x4000_0000..0x8000_0000, Cortex-A7, H3 UART/GIC/CCU/SD/EMAC/USB/display/audio
models). No Allwinner SDK, U-Boot, Linux or QEMU source code is copied into the
kernel. The 16550 UART register sequence is standard; the 1 GiB synthetic
BootInfo and 2 MiB boot-area reservation are project scaffolding for the first
QEMU milestone and will be replaced by H3 device-tree/initrd discovery.

## M4b virtio-blk references

The M4b block and M4b.2 filesystem services use the OASIS VirtIO 1.1/1.2 block
device specification for the config-space capacity field, request header/status
layout, three-descriptor request chain and queue semantics. The device
transport is the existing capax modern virtio-mmio code. CAPAXFS is a project
format (superblock, 16 flat entries, one 512-byte sector per file); no external
filesystem implementation or on-disk format is copied. No Linux virtio-blk or
filesystem source/crate is used. The 1 MiB raw QEMU disk is generated by a
trivial truncate in the Makefile.

## M4c.1 virtio-net references

The net service uses the OASIS VirtIO 1.1/1.2 network device specification for
the MAC config field, `VIRTIO_NET_F_MAC`, the 12-byte virtio-net header,
RX/TX queue numbering and descriptor semantics. Ethernet, ARP, IPv4 and ICMP
headers/checksums are implemented by the project in user space against the
public RFC formats; no smoltcp, lwIP or Linux network source is copied. QEMU
user-mode networking provides the test gateway; no host network configuration
is required.

## M4d.1 virtio-snd references

The audio service uses the OASIS VirtIO 1.1/1.2 sound device specification and
the Linux UAPI `virtio_snd.h` definitions for queue indices, control request
codes, PCM stream parameters and the `virtio_snd_pcm_xfer`/`status` layouts.
The project implements the stream-0 S16/48 kHz stereo playback and tone
generator itself; no Linux sound driver, ALSA library, QEMU source or audio
codec code is copied. QEMU's virtio-sound-device is the test device; H618 audio
codec/I2S drivers are still future work.

## M4e.1 desktop shell

The desktop background, panel, icons, window frame and text layout are project
code in the terminal crate. They use the existing embedded 8x16 font and the
existing B8G8R8A8 surface; no icon pack, font, toolkit, window-manager or
compositor source is copied. The visual design is original to this project.

## H618 platform references

The H618 early-boot constants and minimal capax DTBs were written from the
public H616/H618 memory map and the upstream Allwinner H616/H618 device-tree
descriptions (UART0 at 0x05000000, GIC-400 at 0x03021000/0x03022000, PSCI SMC,
four Cortex-A53 CPUs, RAM base 0x40000000). No Linux or U-Boot source is
vendored or copied into capax; the minimal DTS files and the ELF-to-raw and
artifact-check scripts are project code. The boot flow uses the board's
existing U-Boot/SPL/ATF chain.

## H618 firmware sources

U-Boot (commit `2b2a68f`, U-Boot 2027.01-rc4) and ARM Trusted Firmware
(commit `87cc230`, v2.16.0) are **not vendored**. The optional
`tools/h618/build_firmware.sh` downloads them on demand from their upstream
repositories, builds them with host clang/LLVM and the installed Rust 1.80
`rust-lld`, applies the documented local compatibility patches, and writes only
the resulting binaries to `out/h618/firmware`. The `boot.scr` image is generated
by U-Boot's `mkimage` from the project's `boot.cmd`. Their upstream licenses
apply to those downloaded sources/binaries; the capax kernel, DTB and boot
script remain project code.

## H618 SD image builder

`tools/h618/make_sd_image.py` is project code using only the Python standard
library. It constructs the MBR, FAT16 filesystem, 8.3 directory entries and
file cluster chains itself; no mtools, dosfstools or third-party image builder
is required. The SD image contains the project's kernel/DTB/boot.scr plus the
downloaded U-Boot/SPL/ATF binaries described above. The serial-initrd variant
adds the project's 512 KiB padded initrd (the same arm64 userland archive built
for QEMU) and serial DTBs; no third-party code is added.

## Build-time tools (not vendored)

- **rustc/cargo 1.80.0**, **rust-src**, **rust-lld**, **rustfmt**, **clippy**:
  installed local Rust toolchain.
- **QEMU 9.2.1**: external emulator used by the test harness; not linked into
  capax.
- **Python 3**: runs `tools/qemu.py`, `tools/metrics.py`; not part of capax.

## Future compatibility components

Any future imported libc (musl candidate), C++ runtime, utility, or driver
port must add an entry here and a dedicated ADR with license, provenance, local
patches, and test ownership. The default rule is permissive licensing only
(MIT/BSD/Apache/LLVM exceptions); GPL components are not part of the native
kernel, native services, or drivers. Binary Linux compatibility is parked per
ADR-0007.
