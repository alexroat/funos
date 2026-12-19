# ADR-0003: Rust toolchain and offline no_std sysroot

- Status: Superseded by ADR-0097 (Rust 1.80.0)
- Date: 2026-12-16
- Scope: Build/bootstrap tooling

## Context

The available environment has rustc/cargo 1.62.0 (`stable-aarch64-apple-darwin`)
with the `rust-src` component, but no prebuilt bare-metal target runtimes. The
project constraint is to use what is installed and avoid large toolchain
updates. Rust needs a `core` crate for each custom target. Cargo's
`-Z build-std` works with `RUSTC_BOOTSTRAP=1`, but resolves the rust-src
dependency graph through crates.io; using it at build time needs a 500 MB git
index or a large vendored graph and network access. The prebuilt core rlibs are
about 54 MB each (mostly `lib.rmeta`), so checking them in is also undesirable.

## Decision

- Target-specific constraints remain in `targets/*-capax.json` and linker
  scripts in `targets/*.ld`.
- `rust-toolchain.toml` selects the installed `stable` channel with `rust-src`,
  `rustfmt`, and `clippy`; `tools/check-toolchain.sh` enforces the exact
  compiler version `1.62.0` and the presence of `rust-src`. This is the pin
  under the constraint that rustup cannot install a separately named toolchain
  in the current environment.
- Every build compiles `core` from the installed `rust-src` and
  `compiler_builtins 0.1.71` from `vendor/compiler_builtins` with the pinned
  rustc. Output goes to `target/sysroot/<target>`, is used via `--sysroot`, and
  is not committed.
- The build uses these unstable mechanisms intentionally: custom target JSON,
  `-Z force-unstable-if-unmarked` for the standard-library crates, and
  `RUSTC_BOOTSTRAP=1` to enable them on the stable compiler. The
  `compiler_builtins` crate's feature cfgs (`compiler-builtins`, `default`,
  `unstable`, `mem`, and x86/aarch64 `mem-unaligned`) are passed explicitly to
  match what its build script would emit for a bare-metal target.
- The final linker is the toolchain's `rust-lld`, located by the Makefile via
  `rustc --print sysroot` and the host triple. This is needed because a custom
  `--sysroot` no longer contains the host linker.
- The kernel uses `compiler_builtins`' optimized memory primitives instead of
  hand-written `memcpy`/`memset` loops.

## Consequences

- Clean builds are offline, reproducible from the pinned rustc + installed
  rust-src (core and alloc) + vendored compiler_builtins, and do not commit large rlibs.
- rust-toolchain upgrades are a deliberate change: the feature names and
  vendored compiler_builtins version must be revalidated. A newer compiler may
  reject obsolete feature names or require a newer compiler_builtins.
- CI must install rustc 1.62.0 with `rust-src`, `rustfmt`, and `clippy`. A
  future move to a pinned nightly can remove the bootstrap hack, but is not
  required for M1.
- `RUSTC_BOOTSTRAP` is a bootstrap convenience, not a promise that arbitrary
  future nightly features are available. New unstable features require an ADR.
