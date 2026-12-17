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
import struct
import subprocess
import sys
import tempfile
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


ARM64_INITRD_ADDR = 0x41000000


def arm64_dtb_bytes(memory_base, memory_size, initrd_start, initrd_end, smp=1):
    """Build a minimal arm64 DTB with memory, /cpus, and /chosen initrd."""
    strings = bytearray()
    string_offsets = {}

    def string_offset(name):
        if name not in string_offsets:
            string_offsets[name] = len(strings)
            strings.extend(name.encode("ascii") + b"\0")
        return string_offsets[name]

    def pad4(data):
        return data + b"\0" * ((4 - len(data) % 4) % 4)

    def prop(name, data):
        return struct.pack(">III", 3, len(data), string_offset(name)) + pad4(data)

    def begin(name):
        return struct.pack(">I", 1) + pad4(name.encode("ascii") + b"\0")

    def end_node():
        return struct.pack(">I", 2)

    block = bytearray()
    block += begin("")
    block += prop("#address-cells", struct.pack(">I", 2))
    block += prop("#size-cells", struct.pack(">I", 2))
    block += begin("chosen")
    block += prop("linux,initrd-start", struct.pack(">Q", initrd_start))
    block += prop("linux,initrd-end", struct.pack(">Q", initrd_end))
    block += end_node()
    block += begin("cpus")
    block += prop("#address-cells", struct.pack(">I", 1))
    block += prop("#size-cells", struct.pack(">I", 0))
    for index in range(max(1, smp)):
        block += begin("cpu@{:x}".format(index))
        block += prop("device_type", b"cpu\0")
        block += prop("reg", struct.pack(">I", index))
        block += prop("enable-method", b"psci\0")
        block += prop("compatible", b"arm,cortex-a57\0")
        block += end_node()
    block += end_node()
    block += begin("memory@{:x}".format(memory_base))
    block += prop("reg", struct.pack(">QQ", memory_base, memory_size))
    block += end_node()
    block += end_node()
    block += struct.pack(">I", 9)

    off_rsvmap = 40
    off_struct = off_rsvmap + 16
    off_strings = off_struct + len(block)
    total = off_strings + len(strings)
    header = struct.pack(
        ">10I",
        0xD00DFEED,
        total,
        off_struct,
        off_strings,
        off_rsvmap,
        17,
        16,
        0,
        len(strings),
        len(block),
    )
    return header + b"\0" * 16 + bytes(block) + bytes(strings)


def write_temp_arm64_dtb(initrd_path, smp=1):
    memory_base = 0x40000000
    memory_size = 128 * 1024 * 1024
    size = os.path.getsize(initrd_path)
    start = ARM64_INITRD_ADDR
    end = start + size
    if end > memory_base + memory_size:
        raise ValueError("initrd does not fit in arm64 guest memory")
    blob = arm64_dtb_bytes(memory_base, memory_size, start, end, smp)
    handle, path = tempfile.mkstemp(prefix="funos-arm64-", suffix=".dtb")
    with os.fdopen(handle, "wb") as output:
        output.write(blob)
    return path


def qemu_command(target, kernel, initrd=None, dtb_path=None, smp=1):
    info = TARGETS[target]
    extra = []
    if smp and smp > 1:
        extra += ["-smp", str(smp)]
    if initrd:
        if target == "arm64":
            extra += ["-dtb", dtb_path, "-device",
                      "loader,file={},addr={:#x},force-raw=on".format(initrd, ARM64_INITRD_ADDR)]
        elif target == "x86_64":
            extra += ["-initrd", initrd]
        else:
            raise ValueError("initrd boot modules are unsupported for {}".format(target))
    return [info["qemu"]] + info["machine"] + COMMON_ARGS + extra + ["-kernel", kernel]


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


def run_checked(target, kernel, markers, regexes, timeout, initrd=None, script=None, smp=1):
    if not os.path.exists(kernel):
        print("funos: kernel image not found: {}".format(kernel), file=sys.stderr)
        return None, False, "missing kernel image"
    dtb_path = None
    if initrd:
        if not os.path.exists(initrd):
            print("funos: initrd image not found: {}".format(initrd), file=sys.stderr)
            return None, False, "missing initrd image"
        if target == "arm64":
            dtb_path = write_temp_arm64_dtb(initrd, smp)
    try:
        command = qemu_command(target, kernel, initrd, dtb_path, smp)
    except ValueError as error:
        if dtb_path:
            os.unlink(dtb_path)
        return None, False, str(error)

    started = time.monotonic()
    process = subprocess.Popen(
        command,
        stdin=subprocess.PIPE if script else subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)
    output = bytearray()
    deadline = started + timeout
    timed_out = False
    success = False
    script_index = 0
    script_offset = 0

    while True:
        if script:
            while script_index < len(script):
                expected = script[script_index]["expect"].encode("utf-8")
                index = output.find(expected, script_offset)
                if index < 0:
                    break
                script_offset = index + len(expected)
                payload = script[script_index].get("send", "")
                if payload and process.stdin is not None:
                    try:
                        process.stdin.write(payload.encode("utf-8"))
                        process.stdin.flush()
                    except BrokenPipeError:
                        pass
                script_index += 1
        script_done = not script or script_index >= len(script)
        text = output.decode("utf-8", errors="replace")
        if (
            script_done
            and all(marker in text for marker in markers)
            and all(regex.search(text) for regex in regexes)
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
            script_done = not script or script_index >= len(script)
            success = (
                script_done
                and all(marker in text for marker in markers)
                and all(regex.search(text) for regex in regexes)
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
    if process.stdin is not None:
        try:
            process.stdin.close()
        except OSError:
            pass
    if dtb_path:
        try:
            os.unlink(dtb_path)
        except OSError:
            pass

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
        "--initrd",
        help="boot module initrd image (arm64: custom DTB + loader; x86_64: QEMU -initrd)",
    )
    parser.add_argument(
        "--script",
        help="JSON list of {expect, send} interactions for serial input",
    )
    parser.add_argument(
        "--smp",
        type=int,
        default=1,
        help="QEMU vCPU count (default 1); topology smoke uses 2/4",
    )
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
        if args.initrd:
            parser.error("--initrd is not supported with --interactive")
        if args.script:
            parser.error("--script is not supported with --interactive")
        if not os.path.exists(args.kernel):
            print("funos: kernel image not found: {}".format(args.kernel), file=sys.stderr)
            return 2
        print(
            "funos: booting {} (serial console; Ctrl-C to stop)".format(args.target),
            file=sys.stderr,
        )
        command = qemu_command(args.target, args.kernel, smp=args.smp)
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

    script = None
    if args.script:
        try:
            with open(args.script, "r", encoding="utf-8") as handle:
                script = json.load(handle)
            if not isinstance(script, list) or any(
                not isinstance(action, dict)
                or not isinstance(action.get("expect", ""), str)
                or not action.get("expect", "")
                or not isinstance(action.get("send", ""), str)
                for action in script
            ):
                raise ValueError("script must be a list of {expect, send} objects")
        except (OSError, ValueError) as error:
            print("funos: invalid --script: {}".format(error), file=sys.stderr)
            return 2

    elapsed_ms, success, reason = run_checked(
        args.target,
        args.kernel,
        markers,
        regexes,
        args.timeout,
        args.initrd,
        script,
        args.smp,
    )

    if args.metrics_file:
        write_metrics(args.metrics_file, args.target, elapsed_ms, args.kernel, success)

    if not success:
        print(
            "funos-smoke: FAIL {}: {}\n  command: {}".format(
                args.target,
                reason,
                " ".join(qemu_command(args.target, args.kernel, smp=args.smp)),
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
