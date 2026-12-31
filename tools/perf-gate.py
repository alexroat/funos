#!/usr/bin/env python3
"""Check a captured arm64 HVF perftest log against explicit budgets."""

import json
import re
import sys
from pathlib import Path


def fail(message):
    print(f"capax-perf-gate: FAIL: {message}")
    return 1


def main(argv):
    if len(argv) != 3:
        print("usage: tools/perf-gate.py LOG BUDGETS", file=sys.stderr)
        return 2
    log_path = Path(argv[1])
    budgets_path = Path(argv[2])
    try:
        text = log_path.read_text(errors="replace")
        # The kernel prints the task-exit line directly to serial while the
        # console service may still be draining the perftest report. Remove
        # those known lines so an interrupted metric line is rejoined.
        text = re.sub(r"capax: task exit code=\d+\n", "", text)
        budgets = json.loads(budgets_path.read_text())
    except OSError as error:
        return fail(f"cannot read input: {error}")
    except ValueError as error:
        return fail(f"invalid budgets JSON: {error}")

    metrics = {}
    for match in re.finditer(
        r"capax-perf: ([A-Za-z0-9_]+) n=(\d+) p50=(\d+)ns p99=(\d+)ns", text
    ):
        metrics[match.group(1)] = (
            int(match.group(2)),
            int(match.group(3)),
            int(match.group(4)),
        )

    failures = 0
    for name, limits in budgets.get("metrics", {}).items():
        found = metrics.get(name)
        if found is None:
            print(f"capax-perf-gate: {name}: missing from log")
            failures += 1
            continue
        count, p50, p99 = found
        p50_ok = p50 <= limits["p50_ns"]
        p99_ok = p99 <= limits["p99_ns"]
        verdict = "OK" if p50_ok and p99_ok else "FAIL"
        print(
            f"capax-perf-gate: {name} n={count} p50={p50}ns "
            f"(budget {limits['p50_ns']}ns) p99={p99}ns "
            f"(budget {limits['p99_ns']}ns) {verdict}"
        )
        if not (p50_ok and p99_ok):
            failures += 1

    overhead = re.search(r"capax-perf: timer_overhead=(\d+) ticks", text)
    if overhead is None:
        print("capax-perf-gate: timer_overhead: missing from log")
        failures += 1
    else:
        ticks = int(overhead.group(1))
        limit = budgets["timer_overhead_ticks"]
        verdict = "OK" if ticks <= limit else "FAIL"
        print(f"capax-perf-gate: timer_overhead={ticks} ticks (budget {limit}) {verdict}")
        if ticks > limit:
            failures += 1

    duration = re.search(r"capax-smoke: OK arm64 in (\d+) ms", text)
    if duration is None:
        print("capax-perf-gate: full duration: missing from log")
        failures += 1
    else:
        milliseconds = int(duration.group(1))
        limit = budgets["full_ms"]
        verdict = "OK" if milliseconds <= limit else "FAIL"
        print(f"capax-perf-gate: full={milliseconds} ms (budget {limit} ms) {verdict}")
        if milliseconds > limit:
            failures += 1

    if failures:
        return fail(f"{failures} budget violation(s)")
    print("capax-perf-gate: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
