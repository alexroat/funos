# ADR-0097: Rust 1.80.0 toolchain for ext4_rs

- Status: Accepted
- Date: 2026-12-20
- Supersedes: ADR-0003 (toolchain pin and bootstrap details)
- Related: ADR-0094, ADR-0096

## Context

ADR-0003 pinned Rust 1.62.0 because that was the installed environment and
major upgrades were out of scope. The filesystem work now needs standard ext4.
The only usable no_std ext4 crate in the tree evaluation, `ext4_rs 1.3.3`,
needs newer language/library APIs (`error_in_core`, `alloc_c_string`,
`array_from_fn`) and a newer `bitflags` 2.x (`Flags`). Rust 1.62 cannot compile
it.

The user explicitly authorized updating Rust if needed for ext4. Rust 1.80.0
is now installed with `rust-src`, `rustfmt` and `clippy`.

## Decision

- Pin `rust-toolchain.toml` to 1.80.0 and enforce it in
  `tools/check-toolchain.sh`. `tools/build-sysroot.sh` uses the 1.80
  `rust-src`; it compiles `core`, `alloc` and the vendored
  `compiler_builtins 0.1.71` for the four targets. The stable sysroot/build
  mechanism is unchanged.
- Update the x86_64 target JSON data layouts to the LLVM 18 default
  (`i128` alignment) so `core` can be built.
- Add the large-section wildcards (`.ltext`, `.lrodata`, `.ldata`, `.lbss`) to
  every kernel and user linker script. Without them Rust 1.80/LLVM places
  `HISTORY`-sized BSS in a read-only segment and the x86_64 terminal faults.
- Remove obsolete `#[doc(spotlight)]` attributes from the vendored `core_io`
  snapshot; 1.80 rejects them instead of warning.
- Silence compiler-builtins warnings during sysroot builds, add `Default`
  impls required by new clippy lints, and annotate cfg-dependent reexports and
  stack/tss storage that 1.80 reports as unused in feature-specific builds.
- CI and `.github/workflows/ci.yml` select 1.80.0 with `rust-src`, `rustfmt`
  and `clippy`.
- Keep `ext4_rs` integration as the follow-up; this ADR only lands the
  toolchain prerequisite.

## Consequences

- The build host must have `rustup toolchain install 1.80.0 --component
  rust-src,rustfmt,clippy`.
- Clean CI under Rust 1.80: 330.00 s, 150 smoke OK, 0 warnings, 105 host tests.
- H618 reduced serial initrd base: 299,840 bytes; full QEMU initrd: 367,120
  bytes. Both fit the 512 KiB serial initrd region.
- Rust 1.62 remains documented in historical ADRs; ADR-0003 is superseded.
- `ext4_rs` 1.3.3 compiles on the host with Rust 1.80 + bitflags 2.13; the
  filesystem integration and mke2fs/host verification are the next increment.
