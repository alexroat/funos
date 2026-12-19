#!/bin/sh
# Validate the pinned constraints of the local capax build environment.
set -eu

expected_version="1.80.0"
version="$(rustc --version)"
case "$version" in
    "rustc $expected_version "*) ;;
    *)
        echo "capax: unsupported rustc: $version" >&2
        echo "capax: expected rustc $expected_version (see docs/adr/0003-rust-toolchain.md)" >&2
        exit 1
        ;;
esac

sysroot="$(rustc --print sysroot)"
core_source="$sysroot/lib/rustlib/src/rust/library/core/src/lib.rs"
if [ ! -f "$core_source" ]; then
    echo "capax: rust-src component is missing (looked for $core_source)" >&2
    echo "capax: the offline kernel build compiles core from rust-src" >&2
    exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "capax: cargo is required" >&2
    exit 1
fi

printf 'capax: toolchain ok (%s, rust-src present)\n' "$version"
