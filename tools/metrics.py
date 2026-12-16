#!/usr/bin/env python3
"""Aggregate funos smoke-test measurements into a small markdown table."""

import json
import statistics
import sys

from collections import defaultdict


def main():
    paths = sys.argv[1:]
    if not paths:
        print("usage: tools/metrics.py <metrics-json>...", file=sys.stderr)
        return 2

    by_target = defaultdict(list)
    for path in paths:
        with open(path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
        if not data.get("success"):
            print("funos-metrics: failed measurement in {}".format(path), file=sys.stderr)
            return 1
        by_target[data["target"]].append(data)

    print(
        "| Target | Runs | Kernel bytes | Median boot to `boot OK` (ms) | Min (ms) | Max (ms) |"
    )
    print("| --- | ---: | ---: | ---: | ---: | ---: |")
    for target in sorted(by_target):
        rows = by_target[target]
        times = sorted(row["boot_ok_ms"] for row in rows)
        sizes = sorted(set(row["image_bytes"] for row in rows))
        print(
            "| {} | {} | {} | {} | {} | {} |".format(
                target,
                len(rows),
                "/".join(str(size) for size in sizes),
                statistics.median(times),
                times[0],
                times[-1],
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
