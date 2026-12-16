# compiler_builtins 0.1.71

- Upstream: https://github.com/rust-lang/compiler-builtins
- Source: crates.io package `compiler_builtins 0.1.71`
- Package SHA-256: `163437f05ca8f29d7e9128ea728dedf5eb620e445fbca273641d3a3050305f23`
- License: MIT OR Apache-2.0 (as declared by upstream `Cargo.toml`)
- Why vendored: the constrained local Rust installation has `rust-src` (core)
  but not the compiler-builtins crate source. funos compiles both into a small
  per-target sysroot with the pinned rustc, avoiding network access and a
  checked-in multi-megabyte `libcore` per architecture.
- Usage: `tools/build-sysroot.sh` invokes rustc directly on `src/lib.rs`;
  `build.rs` is kept for reference/provenance and is not executed.
- Local changes: none (copy of the released crate source; tests/tools are
  omitted, while src/, libm/, Cargo metadata, README and build.rs are kept).
