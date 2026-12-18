#!/bin/sh
# Check the M1 kernel image footprint budget. The hard budget for the stripped
# kernel image is 256 KiB (docs/architecture.md); the stretch goal is 128 KiB.
set -eu

root="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
budget=262144
failed=0

printf '%-8s %-10s %s\n' "target" "bytes" "status"
for slug in x86_32 x86_64 arm32 arm64; do
    image="$root/out/$slug/capax-kernel"
    if [ ! -f "$image" ]; then
        echo "capax: missing image $image (run 'make build' first)" >&2
        exit 1
    fi
    size="$(wc -c < "$image" | tr -d ' ')"
    if [ "$size" -le "$budget" ]; then
        status="ok"
    else
        status="OVER BUDGET"
        failed=1
    fi
    printf '%-8s %-10s %s\n' "$slug" "$size" "$status"
done

if [ "$failed" -ne 0 ]; then
    echo "capax: kernel size budget exceeded (hard budget: $budget bytes)" >&2
    exit 1
fi
