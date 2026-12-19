#!/bin/bash
# Optional H618 firmware build: mainline U-Boot + SPL + ATF, using host clang.
#
# This target is NOT part of `make ci`: it downloads U-Boot/ATF sources and
# pylibfdt from the network and needs an ELF-capable host clang/lld and dtc.
# It produces out/h618/firmware/{u-boot-sunxi-with-spl.bin,bl31.bin,...}.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$ROOT"

WORK=${H618_FIRMWARE_WORK:-"$ROOT/target/h618/firmware"}
OUT="$ROOT/out/h618/firmware"
UBOOT_COMMIT=${UBOOT_COMMIT:-2b2a68fd2c84d9a75fa39025cb9168cf7f3def86}
ATF_COMMIT=${ATF_COMMIT:-87cc230066271910096e025cf07376dba6c361d8}
JOBS=${JOBS:-4}
DTC=${DTC:-$(command -v dtc || true)}
if [ -z "$DTC" ]; then echo "dtc is required" >&2; exit 1; fi
PYTHON3=${PYTHON3:-/usr/bin/python3}
if [ ! -x "$PYTHON3" ]; then PYTHON3=$(command -v python3); fi
CLANG=${CLANG:-}
if [ -z "$CLANG" ]; then
    if [ -x /opt/homebrew/opt/llvm/bin/clang ]; then
        CLANG=/opt/homebrew/opt/llvm/bin/clang
    else
        CLANG=clang
    fi
fi
GMAKE=${GMAKE:-gmake}
if ! command -v "$GMAKE" >/dev/null 2>&1; then GMAKE=make; fi

if [ -f "$OUT/u-boot-sunxi-with-spl.bin" ] && [ "${H618_FIRMWARE_FORCE:-0}" != 1 ]; then
    echo "capax-h618-firmware: present in $OUT (set H618_FIRMWARE_FORCE=1 to rebuild)"
    exit 0
fi

for need in git "$DTC" "$CLANG" cc; do
    command -v "$need" >/dev/null 2>&1 || { echo "missing required tool: $need" >&2; exit 1; }
done
"$GMAKE" --version 2>/dev/null | head -1 | grep -q 'GNU Make 4' || {
    echo "GNU make 4+ is required (gmake on macOS)" >&2; exit 1; }

CLANG_PATH=$(command -v "$CLANG")
CLANG=$("$PYTHON3" -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$CLANG_PATH")
LLVM_BIN=$(dirname "$CLANG")
RUSTC=${RUSTC:-rustc}
HOST_TRIPLE=$("$RUSTC" -vV | sed -n 's/^host: //p')
RUST_LLD=$("$RUSTC" --print sysroot)/lib/rustlib/$HOST_TRIPLE/bin/rust-lld
if [ ! -x "$RUST_LLD" ]; then
    echo "rust-lld not found for the Rust 1.80 host; needed because the installed clang has no ld.lld" >&2
    exit 1
fi
OPENSSL_PREFIX=${OPENSSL_PREFIX:-}
if [ -z "$OPENSSL_PREFIX" ] && command -v brew >/dev/null 2>&1; then
    OPENSSL_PREFIX=$(brew --prefix openssl@3 2>/dev/null || true)
fi
if [ -n "$OPENSSL_PREFIX" ] && [ -f "$OPENSSL_PREFIX/include/openssl/evp.h" ]; then
    HOSTCFLAGS="-I$OPENSSL_PREFIX/include"
    HOSTLDFLAGS="-L$OPENSSL_PREFIX/lib"
else
    HOSTCFLAGS=""
    HOSTLDFLAGS=""
fi

mkdir -p "$WORK/src" "$WORK/toolchain" "$WORK/bin" "$OUT"
PYPATH="$WORK/pylibfdt"
if [ ! -f "$PYPATH/libfdt.py" ]; then
    "$PYTHON3" -m pip install --quiet --target "$PYPATH" 'pylibfdt==1.7.2.post2'
fi
ln -sf "$PYTHON3" "$WORK/bin/python3"

# A small clang wrapper: U-Boot's clang path passes -no-integrated-as (assumes
# GNU as) and --gcc-toolchain; on macOS the integrated assembler is required.
cat > "$WORK/toolchain/aarch64-linux-gnu-gcc" <<WRAP
#!/bin/bash
args=()
for arg in "\$@"; do
  case "\$arg" in
    -no-integrated-as|--gcc-toolchain=*|--prefix=*) ;;
    *) args+=("\$arg") ;;
  esac
done
exec "$CLANG" --target=aarch64-linux-gnu "\${args[@]}"
WRAP
chmod +x "$WORK/toolchain/aarch64-linux-gnu-gcc"
ln -sf aarch64-linux-gnu-gcc "$WORK/toolchain/aarch64-linux-gnu-cc"

# The installed Rust 1.80 rust-lld is LLVM 18. ATF builds with LTO disabled and
# objects without opaque-pointer IR; a tiny wrapper drops an lld option newer
# than LLVM 14. A modern ld.lld can be substituted if available.
cat > "$WORK/toolchain/ld.lld" <<WRAP
#!/bin/bash
args=()
for arg in "\$@"; do
  case "\$arg" in
    -enable-tlsdesc) ;;
    *) args+=("\$arg") ;;
  esac
done
exec "$RUST_LLD" -flavor gnu "\${args[@]}"
WRAP
chmod +x "$WORK/toolchain/ld.lld"
ln -sf ld.lld "$WORK/toolchain/aarch64-linux-gnu-ld"
for tool in ar nm objcopy strip readelf objdump ranlib; do
    if [ -x "$LLVM_BIN/llvm-$tool" ]; then
        ln -sf "$LLVM_BIN/llvm-$tool" "$WORK/toolchain/aarch64-linux-gnu-$tool"
        ln -sf "$LLVM_BIN/llvm-$tool" "$WORK/toolchain/llvm-$tool"
    fi
done

checkout_source() {
    repo=$1
    dir=$2
    commit=$3
    if [ ! -d "$dir/.git" ]; then
        git clone --quiet "$repo" "$dir"
    fi
    git -C "$dir" fetch --quiet --depth 1 origin "$commit" 2>/dev/null || true
    git -C "$dir" checkout --quiet -f "$commit"
    git -C "$dir" clean -fdxq
}

checkout_source https://source.denx.de/u-boot/u-boot.git "$WORK/src/u-boot" "$UBOOT_COMMIT"
checkout_source https://github.com/ARM-software/arm-trusted-firmware.git "$WORK/src/atf" "$ATF_COMMIT"
git -C "$WORK/src/atf" submodule update --init --depth 1 --quiet

# U-Boot requires bash 4 for scripts/check-local-export; macOS ships bash 3.2.
# On such hosts skip that build-time symbol check. The firmware link itself is
# unaffected. On systems with bash 4+ the check remains enabled.
if ! /bin/bash -c 'shopt -s lastpipe' 2>/dev/null; then
    printf '#!/bin/sh\n# local build workaround: host bash lacks lastpipe/associative arrays\nexit 0\n' \
        > "$WORK/src/u-boot/scripts/check-local-export"
    chmod +x "$WORK/src/u-boot/scripts/check-local-export"
fi

# Clang 22 rejects ATF's H616 CSSELR/CCSIDR asm because the C variables are
# 32-bit while the system registers are 64-bit. Keep the value width correct.
"$PYTHON3" - "$WORK/src/atf/plat/allwinner/sun50i_h616/sunxi_h616_dtb.c" <<'PY'
import sys
from pathlib import Path
p = Path(sys.argv[1])
s = p.read_text()
old = '''static uint32_t armv8_get_ccsidr(unsigned int sel)
{
\tuint32_t reg;

\t__asm__ volatile ("msr CSSELR_EL1, %0\\n" :: "r" (sel));
\t__asm__ volatile ("mrs %0, CCSIDR_EL1\\n" : "=r" (reg));

\treturn reg;
}
'''
new = '''static uint32_t armv8_get_ccsidr(unsigned int sel)
{
\tuint64_t reg;

\t__asm__ volatile ("msr CSSELR_EL1, %0\\n" :: "r" ((uint64_t)sel));
\t__asm__ volatile ("mrs %0, CCSIDR_EL1\\n" : "=r" (reg));

\treturn (uint32_t)reg;
}
'''
if old in s:
    p.write_text(s.replace(old, new))
elif 'uint64_t reg;' not in s:
    raise SystemExit("unexpected ATF source; cannot apply H616 clang asm fix")
PY

PREFIX="$WORK/toolchain/aarch64-linux-gnu-"
PATH="$WORK/bin:$WORK/toolchain:/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:$PATH" \
    "$GMAKE" -C "$WORK/src/atf" -j"$JOBS" CROSS_COMPILE="$PREFIX" \
    PLAT=sun50i_h616 DEBUG=0 ENABLE_LTO=0 bl31

BL31="$WORK/src/atf/build/sun50i_h616/release/bl31.bin"
export PYTHONPATH="$PYPATH"
export PATH="$WORK/bin:$WORK/toolchain:/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:$PATH"
"$GMAKE" -C "$WORK/src/u-boot" "$(basename orangepi_zero3_defconfig)" >/dev/null
"$GMAKE" -C "$WORK/src/u-boot" -j"$JOBS" \
    CROSS_COMPILE="$PREFIX" DTC="$DTC" PYTHON3="$PYTHON3" \
    HOSTCFLAGS="$HOSTCFLAGS" HOSTLDFLAGS="$HOSTLDFLAGS" \
    BL31="$BL31"

"$WORK/src/u-boot/tools/mkimage" -A arm64 -O linux -T script -C none \
    -n "capax H618 boot script" -d "$ROOT/tools/h618/boot.cmd" "$OUT/boot.scr" >/dev/null
cp "$WORK/src/u-boot/u-boot-sunxi-with-spl.bin" "$OUT/"
cp "$WORK/src/u-boot/u-boot.bin" "$OUT/"
cp "$WORK/src/u-boot/spl/sunxi-spl.bin" "$OUT/"
cp "$BL31" "$OUT/bl31.bin"
cp "$ROOT/tools/h618/boot.cmd" "$OUT/boot.cmd"
{
    echo "U-Boot commit: $UBOOT_COMMIT (U-Boot 2027.01-rc4)"
    echo "ATF commit: $ATF_COMMIT (v2.16.0)"
    echo "Board: Orange Pi Zero 3 / Allwinner H618"
    echo "Note: builds with host clang/lld; ATF LTO disabled for Rust 1.80 lld; not physically validated"
} > "$OUT/manifest.txt"
echo "capax-h618-firmware: built $OUT/u-boot-sunxi-with-spl.bin ($(wc -c < "$OUT/u-boot-sunxi-with-spl.bin") bytes)"
