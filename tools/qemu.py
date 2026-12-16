#!/usr/bin/env python3
"""Run a funos kernel under QEMU or assert its boot markers.

Examples:
  tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel --smoke
  tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel --interactive

The runner uses TCG so results are host-independent (including on the Apple
Silicon development host where only arm64 guests could use HVF). Serial output
is the M1 console; a framebuffer console arrives with the user-space display
service.
"""

import argparse
import json
import os
import re
import selectors
import subprocess
import sys
import time

TARGETS = {
    "x86_32": {
        "qemu": "qemu-system-x86_64",
        "machine": ["-M", "pc", "-cpu", "qemu64", "-m", "128M"],
        "protocol": "multiboot1",
        "smoke_extra": ["funos: mmu=wx"],
    },
    "x86_64": {
        "qemu": "qemu-system-x86_64",
        "machine": ["-M", "pc", "-cpu", "qemu64", "-m", "128M"],
        "protocol": "pvh",
        "smoke_extra": ["funos: mmu=wx"],
    },
    "arm32": {
        "qemu": "qemu-system-arm",
        "machine": ["-M", "virt", "-cpu", "cortex-a15", "-m", "128M"],
        "protocol": "device-tree",
        "smoke_extra": ["funos: dtb address=0x40000000", "funos: mmu=wx"],
    },
    "arm64": {
        "qemu": "qemu-system-aarch64",
        "machine": ["-M", "virt", "-cpu", "cortex-a57", "-m", "128M"],
        "protocol": "device-tree",
        "smoke_extra": ["funos: dtb address=0x40000000", "funos: mmu=wx"],
    },
}

COMMON_ARGS = [
    "-accel",
    "tcg",
    "-display",
    "none",
    "-monitor",
    "none",
    "-serial",
    "stdio",
    "-no-reboot",
]


def qemu_command(target, kernel):
    info = TARGETS[target]
    return [info["qemu"]] + info["machine"] + COMMON_ARGS + ["-kernel", kernel]


def smoke_requirements(target):
    info = TARGETS[target]
    markers = [
        "funos: arch={} protocol={}".format(target, info["protocol"]),
        "funos: boot OK",
    ] + info["smoke_extra"]
    regexes = [
        re.compile(r"funos: memory_regions=[1-9][0-9]*"),
        re.compile(r"usable_bytes=[1-9][0-9]*"),
        re.compile(r"funos: frames free=[1-9][0-9]*"),
    ]
    return markers, regexes


def panic_requirements():
    return ["funos: boot OK", "funos: PANIC:", "funos: HALT"], []


def run_checked(target, kernel, markers, regexes, timeout):
    command = qemu_command(target, kernel)
    if not os.path.exists(kernel):
        print("funos: kernel image not found: {}".format(kernel), file=sys.stderr)
        return None, False, "missing kernel image"

    started = time.monotonic()
    process = subprocess.Popen(
        command,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)
    output = bytearray()
    deadline = started + timeout
    timed_out = False
    success = False

    while True:
        text = output.decode("utf-8", errors="replace")
        if all(marker in text for marker in markers) and all(
            regex.search(text) for regex in regexes
        ):
            success = True
            break

        now = time.monotonic()
        if now >= deadline:
            timed_out = True
            break

        if process.poll() is not None:
            rest = process.stdout.read()
            if rest:
                output.extend(rest)
            text = output.decode("utf-8", errors="replace")
            success = all(marker in text for marker in markers) and all(
                regex.search(text) for regex in regexes
            )
            break

        events = selector.select(min(0.05, max(0.0, deadline - now)))
        if events:
            chunk = os.read(process.stdout.fileno(), 4096)
            if not chunk:
                break
            output.extend(chunk)

    elapsed_ms = int((time.monotonic() - started) * 1000)

    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    selector.close()

    text = output.decode("utf-8", errors="replace")
    if text:
        sys.stdout.write(text)
        if not text.endswith("\n"):
            sys.stdout.write("\n")

    if success:
        return elapsed_ms, True, ""
    if timed_out:
        return elapsed_ms, False, "timed out after {:.1f}s".format(timeout)
    return elapsed_ms, False, "QEMU exited before all markers were observed"


def write_metrics(path, target, elapsed_ms, kernel, success):
    payload = {
        "target": target,
        "image": os.path.basename(kernel),
        "image_bytes": os.path.getsize(kernel) if os.path.exists(kernel) else None,
        "boot_ok_ms": elapsed_ms,
        "success": success,
    }
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2, sort_keys=True)
        handle.write("\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=sorted(TARGETS))
    parser.add_argument("--kernel", required=True)
    parser.add_argument(
        "--smoke", action="store_true", help="boot and assert M1 markers, then exit"
    )
    parser.add_argument(
        "--smoke-panic",
        action="store_true",
        help="boot a panic-smoke image and assert the panic marker",
    )
    parser.add_argument(
        "--interactive",
        action="store_true",
        help="attach QEMU's serial console to the current terminal",
    )
    parser.add_argument("--timeout", type=float, default=10.0)
    parser.add_argument(
        "--expect",
        action="append",
        default=[],
        help="additional literal marker required in the output (may be repeated)",
    )
    parser.add_argument(
        "--require-regex",
        action="append",
        default=[],
        help="additional regex required in the output (may be repeated)",
    )
    parser.add_argument(
        "--metrics-file",
        help="write boot-time/image-size JSON (smoke modes only)",
    )
    args = parser.parse_args()

    modes = int(args.smoke) + int(args.smoke_panic) + int(args.interactive)
    if modes != 1:
        parser.error("choose exactly one of --smoke, --smoke-panic, --interactive")

    if args.interactive:
        if not os.path.exists(args.kernel):
            print("funos: kernel image not found: {}".format(args.kernel), file=sys.stderr)
            return 2
        print(
            "funos: booting {} (serial console; Ctrl-C to stop)".format(args.target),
            file=sys.stderr,
        )
        command = qemu_command(args.target, args.kernel)
        os.execvp(command[0], command)

    if args.smoke:
        markers, regexes = smoke_requirements(args.target)
    else:
        markers, regexes = panic_requirements()

    markers = markers + args.expect
    try:
        regexes = regexes + [re.compile(pattern) for pattern in args.require_regex]
    except re.error as error:
        print("funos: invalid --require-regex: {}".format(error), file=sys.stderr)
        return 2

    elapsed_ms, success, reason = run_checked(
        args.target, args.kernel, markers, regexes, args.timeout
    )

    if args.metrics_file:
        write_metrics(args.metrics_file, args.target, elapsed_ms, args.kernel, success)

    if not success:
        print(
            "funos-smoke: FAIL {}: {}\n  command: {}".format(
                args.target, reason, " ".join(qemu_command(args.target, args.kernel))
            ),
            file=sys.stderr,
        )
        return 1

    print(
        "funos-smoke: OK {} in {} ms ({} bytes)".format(
            args.target, elapsed_ms, os.path.getsize(args.kernel)
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
