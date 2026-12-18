#!/bin/sh
# Build the minimal no_std sysroot for one funos target.
#
# We cannot use the prebuilt host std for cross targets and do not want to
# require network access or commit multi-megabyte core rlibs. This script
# compiles core from the installed rust-src and compiler_builtins from the
# vendored crate with the pinned rustc. The result lives under target/ and is
# ignored by git.
#
# Usage: tools/build-sysroot.sh <target-name> <target-json>
set -eu

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <target-name> <target-json>" >&2
    exit 2
fi

root="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
target="$1"
spec="$2"
out="$root/target/sysroot/$target"
libdir="$out/lib/rustlib/$target/lib"
sysroot="$(rustc --print sysroot)"
core_source="$sysroot/lib/rustlib/src/rust/library/core/src/lib.rs"
compiler_builtins="$root/vendor/compiler_builtins/src/lib.rs"

if [ ! -f "$core_source" ]; then
    echo "funos: rust-src not installed; missing $core_source" >&2
    exit 1
fi
if [ ! -f "$compiler_builtins" ]; then
    echo "funos: missing vendored compiler_builtins at $compiler_builtins" >&2
    exit 1
fi

# Match the kernel's release profile: speed-over-size optimisation, aborting
# panics, LTO-ready bitcode, one codegen unit, no symbols/debug info.
common="--crate-type lib -C opt-level=s -C panic=abort -C linker-plugin-lto"
common="$common -C codegen-units=1 -C strip=symbols -Z force-unstable-if-unmarked"

rm -rf "$out"
mkdir -p "$libdir"

printf 'funos: compiling core for %s\n' "$target"
RUSTC_BOOTSTRAP=1 rustc \
    --crate-name core --edition=2021 "$core_source" \
    $common --target "$spec" --out-dir "$libdir"

# Features normally supplied by compiler_builtins' build script for a
# *-none target: memory intrinsics, and for x86/aarch64 the unaligned-access
# variants. The "unstable" feature is unconditional in that build script.
builtins_cfgs="--cfg feature=\"compiler-builtins\" --cfg feature=\"default\""
builtins_cfgs="$builtins_cfgs --cfg feature=\"mem\" --cfg feature=\"unstable\""
case "$target" in
    x86_32-funos|x86_64-funos|x86_64-user-funos|arm64-funos)
        builtins_cfgs="$builtins_cfgs --cfg feature=\"mem-unaligned\""
        ;;
esac

printf 'funos: compiling compiler_builtins for %s\n' "$target"
# shellcheck disable=SC2086
RUSTC_BOOTSTRAP=1 rustc \
    --crate-name compiler_builtins \
    $common \
    $builtins_cfgs \
    --sysroot "$out" --target "$spec" --out-dir "$libdir" \
    "$compiler_builtins"

if [ ! -f "$libdir/libcore.rlib" ] || [ ! -f "$libdir/libcompiler_builtins.rlib" ]; then
    echo "funos: sysroot build did not produce expected rlibs in $libdir" >&2
    exit 1
fi

printf 'funos: sysroot ready for %s\n' "$target"
