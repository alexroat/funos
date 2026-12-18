# Provenance and licenses

## Project code

New funos code is licensed under **MIT OR Apache-2.0**. The license texts are in
the repository root (`LICENSE-MIT`, `LICENSE-APACHE`). No Linux kernel code is
used. The kernel, native services, native APIs, drivers, and boot code are Rust;
only entry/context-switch/boot primitives use assembly where unavoidable.

## Vendored components

| Component | Version | Source | License | Use |
| --- | --- | --- | --- | --- |
| `compiler_builtins` | 0.1.71 | crates.io / https://github.com/rust-lang/compiler-builtins | MIT OR Apache-2.0 (declared in upstream `Cargo.toml`) | `vendor/compiler_builtins`: compiler intrinsics and memory primitives for the no_std kernels. Compiled directly with rustc; its Cargo build script is not executed. Full crate source (src, libm, build.rs, Cargo metadata, README) is kept; examples/tests are omitted. |
| Rust `core` | 1.62.0 | installed `rust-src` component | MIT OR Apache-2.0 | Compiled from the local toolchain into a per-target sysroot at build time. Not copied into this repository. |

The `compiler_builtins` crate source was copied from the package cached by
Cargo for version 0.1.71; package SHA-256 and details are in
`vendor/compiler_builtins/PROVENANCE.md`. Its upstream package declares the
license as `MIT/Apache-2.0` but the crates.io archive used here did not include
a standalone license file. The license terms are the standard MIT/Apache-2.0
terms in this repository; the upstream project should be consulted for the
canonical per-file notices.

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
written from the GICv2 architecture specification and GICv2 register map. No
QEMU source code was copied; the FDT parser is implemented from the Devicetree
specification and the DTB layout. QEMU remains the test environment, not a code
donor. Future VirtIO drivers are implemented from the OASIS VirtIO
specification. The M4a.3a device probe reads the virtio-mmio `DeviceID`
register at offset `0x008` and identifies GPU (16) and input (18) from that
specification; no QEMU device-model code was copied. The bitmap-font source and
license will be recorded here when the terminal service lands.

## Build-time tools (not vendored)

- **rustc/cargo 1.62.0**, **rust-src**, **rust-lld**, **rustfmt**, **clippy**:
  installed local Rust toolchain.
- **QEMU 9.2.1**: external emulator used by the test harness; not linked into
  funos.
- **Python 3**: runs `tools/qemu.py`, `tools/metrics.py`; not part of funos.

## Future compatibility components

Any future imported libc (musl candidate), C++ runtime, utility, or driver
port must add an entry here and a dedicated ADR with license, provenance, local
patches, and test ownership. The default rule is permissive licensing only
(MIT/BSD/Apache/LLVM exceptions); GPL components are not part of the native
kernel, native services, or drivers. Binary Linux compatibility is parked per
ADR-0007.
