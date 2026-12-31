#!/usr/bin/env python3
"""Run a capax kernel under QEMU or assert its boot markers.

Examples:
  tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel --smoke
  tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel --interactive

The default accelerator is TCG so correctness results are host independent.
Use `--accel hvf` (arm64 Mac) or `--accel kvm` (Linux) for performance
measurements; TCG is correctness-only. Serial output is the M1 console; the
user-space desktop/terminal draws into the QEMU window for interactive visual
runs. Smoke runs stay headless (`-display none`).
"""

import argparse
import json
import os
import re
import selectors
import shutil
import socket
import subprocess
import sys
import tempfile
import time

TARGETS = {
    "x86_32": {
        "qemu": "qemu-system-x86_64",
        "machine": ["-M", "pc", "-cpu", "qemu64", "-m", "128M"],
        "protocol": "multiboot1",
        "smoke_extra": ["capax: mmu=wx"],
    },
    "x86_64": {
        "qemu": "qemu-system-x86_64",
        "machine": ["-M", "pc", "-cpu", "qemu64", "-m", "128M"],
        "protocol": "pvh",
        "smoke_extra": ["capax: mmu=wx"],
    },
    "arm32": {
        "qemu": "qemu-system-arm",
        "machine": ["-M", "virt", "-cpu", "cortex-a15", "-m", "128M"],
        "protocol": "device-tree",
        "smoke_extra": ["capax: dtb address=0x40000000", "capax: mmu=wx"],
    },
    "arm32-h3": {
        "qemu": "qemu-system-arm",
        "machine": ["-M", "orangepi-pc", "-cpu", "cortex-a7", "-m", "1G"],
        "arch": "arm32",
        "protocol": "unknown",
        "smoke_extra": ["capax: mmu=wx"],
    },
    "arm64": {
        "qemu": "qemu-system-aarch64",
        "machine": [
            "-M",
            "virt",
            "-cpu",
            "cortex-a57",
            "-m",
            "128M",
            "-global",
            "virtio-mmio.force-legacy=false",
        ],
        "protocol": "device-tree",
        "smoke_extra": ["capax: dtb address=0x40000000", "capax: mmu=wx"],
    },
}

COMMON_ARGS = [
    "-monitor",
    "none",
    "-serial",
    "stdio",
    "-no-reboot",
]


ARM64_INITRD_ADDR = 0x41000000


def qemu_command(
    target,
    kernel,
    initrd=None,
    smp=1,
    visual=False,
    qmp_socket=None,
    gpu_only=False,
    block=None,
    net=False,
    hostfwd=None,
    audio=False,
    audio_backend="none",
    show_window=False,
    mouse=False,
):
    info = TARGETS[target]
    extra = []
    if not show_window:
        extra += ["-display", "none"]
    elif sys.platform == "darwin":
        extra += ["-display", "cocoa"]
    if smp and smp > 1:
        extra += ["-smp", str(smp)]
    if visual or gpu_only:
        if target == "arm64":
            gpu_device = "virtio-gpu-device,xres=640,yres=480"
            keyboard_device = "virtio-keyboard-device"
            mouse_device = "virtio-mouse-device"
        elif target == "x86_64":
            gpu_device = "virtio-gpu-pci,xres=640,yres=480"
            keyboard_device = "virtio-keyboard-pci"
            mouse_device = "virtio-mouse-pci"
            # The default PC VGA would otherwise be the first QMP screendump
            # console (720x400 text mode); make the virtio-gpu scanout primary.
            extra += ["-vga", "none"]
        else:
            raise ValueError("--visual/--gpu-only are supported for arm64 and x86_64 only")
        extra += ["-device", gpu_device]
        if visual:
            extra += ["-device", keyboard_device]
        if visual and mouse:
            extra += ["-device", mouse_device]
    if block:
        if target == "arm64":
            extra += [
                "-drive",
                "file={},if=none,format=raw,id=capaxblk,cache=writethrough".format(block),
                "-device",
                "virtio-blk-device,drive=capaxblk",
            ]
        elif target == "x86_64":
            extra += [
                "-drive",
                "file={},if=none,format=raw,id=capaxblk,cache=writethrough".format(block),
                "-device",
                "virtio-blk-pci,drive=capaxblk",
            ]
        else:
            raise ValueError("--block is supported for arm64 and x86_64 only")
    if net:
        netdev = "user,id=capaxnet"
        if hostfwd:
            netdev += ",hostfwd={}".format(hostfwd)
        if target == "arm64":
            extra += [
                "-netdev",
                netdev,
                "-device",
                "virtio-net-device,netdev=capaxnet",
            ]
        elif target == "x86_64":
            extra += [
                "-netdev",
                netdev,
                "-device",
                "virtio-net-pci,netdev=capaxnet",
            ]
        else:
            raise ValueError("--net is supported for arm64 and x86_64 only")
    if audio:
        if target == "arm64":
            audio_device = "virtio-sound-device"
        elif target == "x86_64":
            audio_device = "virtio-sound-pci"
        else:
            raise ValueError("--audio is supported for arm64 and x86_64 only")
        extra += [
            "-audiodev",
            "{},id=capaxsnd".format(audio_backend),
            "-device",
            "{},audiodev=capaxsnd".format(audio_device),
        ]
    if qmp_socket:
        extra += ["-qmp", "unix:{},server=on,wait=off".format(qmp_socket)]
    if initrd:
        if target == "arm64":
            # Keep QEMU's real DTB (it contains the virtio-mmio resources), load
            # the initrd explicitly, and pass its address/size through bootargs.
            # QEMU's arm ELF direct boot does not patch -initrd into /chosen.
            extra += [
                "-device",
                "loader,file={},addr={:#x},force-raw=on".format(initrd, ARM64_INITRD_ADDR),
                "-append",
                "capax.initrd=0x{:x},0x{:x}".format(
                    ARM64_INITRD_ADDR, os.path.getsize(initrd)
                ),
            ]
        elif target == "x86_64":
            extra += ["-initrd", initrd]
        else:
            raise ValueError("initrd boot modules are unsupported for {}".format(target))
    accel = os.environ.get("CAPAX_QEMU_ACCEL", "tcg")
    return [info["qemu"]] + info["machine"] + ["-accel", accel] + COMMON_ARGS + extra + ["-kernel", kernel]


def smoke_requirements(target):
    info = TARGETS[target]
    markers = [
        "capax: arch={} protocol={}".format(
            info.get("arch", target), info["protocol"]
        ),
        "capax: boot OK",
    ] + info["smoke_extra"]
    regexes = [
        re.compile(r"capax: memory_regions=[1-9][0-9]*"),
        re.compile(r"usable_bytes=[1-9][0-9]*"),
        re.compile(r"capax: frames free=[1-9][0-9]*"),
    ]
    if target in ("arm32", "arm64"):
        regexes.append(re.compile(r"capax: devices=32 virtio_mmio=32"))
        regexes.append(
            re.compile(
                r"capax: device\[0\] kind=virtio_mmio base=0xa000000 len=0x200 irq=48"
            )
        )
    return markers, regexes


def panic_requirements():
    return ["capax: boot OK", "capax: PANIC:", "capax: HALT"], []


def _qmp_read(stream):
    while True:
        line = stream.readline()
        if not line:
            return None
        try:
            message = json.loads(line.decode("utf-8"))
        except (UnicodeDecodeError, ValueError):
            continue
        if not isinstance(message, dict):
            continue
        if "event" in message:
            continue
        return message


def _qmp_command(stream, command):
    stream.write((json.dumps(command) + "\n").encode("utf-8"))
    stream.flush()
    return _qmp_read(stream)


def _read_ppm(path):
    with open(path, "rb") as handle:
        data = handle.read()
    count = len(data)
    position = 0

    def skip_separators(index):
        while index < count:
            byte = data[index]
            if byte in b" \t\r\n":
                index += 1
            elif byte == ord("#"):
                while index < count and data[index] not in b"\r\n":
                    index += 1
            else:
                break
        return index

    def read_token(index):
        index = skip_separators(index)
        start = index
        while index < count and data[index] not in b" \t\r\n#":
            index += 1
        return data[start:index], index

    magic, position = read_token(position)
    width_token, position = read_token(position)
    height_token, position = read_token(position)
    maxval_token, position = read_token(position)
    if magic != b"P6":
        raise ValueError("screendump is not a P6 PPM")
    width = int(width_token)
    height = int(height_token)
    maxval = int(maxval_token)
    if width <= 0 or height <= 0 or maxval != 255:
        raise ValueError("unsupported PPM header")
    if position < count and data[position] in b" \t\r\n":
        if (
            data[position] == 13
            and position + 1 < count
            and data[position + 1] == 10
        ):
            position += 2
        else:
            position += 1
    expected = width * height * 3
    if len(data) - position < expected:
        raise ValueError("truncated PPM data")
    return width, height, data[position : position + expected]


def qmp_capture(socket_path, filename, pixels, expected_screen):
    absolute = os.path.abspath(filename)
    connection = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    connection.settimeout(2.0)
    deadline = time.monotonic() + 3.0
    while True:
        try:
            connection.connect(socket_path)
            break
        except OSError:
            if time.monotonic() >= deadline:
                connection.close()
                return False, "QMP socket connection failed"
            time.sleep(0.05)
    stream = None
    try:
        stream = connection.makefile("rwb")
        greeting = _qmp_read(stream)
        if greeting is None or "QMP" not in greeting:
            return False, "QMP greeting missing"
        response = _qmp_command(stream, {"execute": "qmp_capabilities"})
        if response is None or "return" not in response:
            return False, "QMP capabilities negotiation failed"
        response = _qmp_command(
            stream,
            {"execute": "screendump", "arguments": {"filename": absolute}},
        )
        if response is None or "return" not in response:
            return False, "QMP screendump failed"
    except (OSError, ValueError) as error:
        return False, "QMP screendump failed: {}".format(error)
    finally:
        if stream is not None:
            try:
                stream.close()
            except OSError:
                pass
        try:
            connection.close()
        except OSError:
            pass

    deadline = time.monotonic() + 2.0
    while not os.path.exists(absolute) or os.path.getsize(absolute) == 0:
        if time.monotonic() >= deadline:
            return False, "screendump file was not created"
        time.sleep(0.05)
    try:
        width, height, rgb = _read_ppm(absolute)
    except (OSError, ValueError) as error:
        return False, "screendump verification failed: {}".format(error)
    if expected_screen is not None and (width, height) != expected_screen:
        return False, "screendump is {}x{}, expected {}x{}".format(
            width, height, expected_screen[0], expected_screen[1]
        )
    for x, y, red, green, blue in pixels:
        if x < 0 or y < 0 or x >= width or y >= height:
            return False, "pixel {},{} is outside {}x{}".format(x, y, width, height)
        offset = (y * width + x) * 3
        actual = (rgb[offset], rgb[offset + 1], rgb[offset + 2])
        expected = (red, green, blue)
        if actual != expected:
            return False, "pixel {},{} is {:02x}{:02x}{:02x}, expected {:02x}{:02x}{:02x}".format(
                x, y, actual[0], actual[1], actual[2], red, green, blue
            )
    print("capax-qmp: screendump {}x{} verified ({} pixel checks)".format(
        width, height, len(pixels)
    ))
    return True, ""


def _qcode_for_char(char):
    if "a" <= char <= "z" or "0" <= char <= "9":
        return char
    return {
        " ": "spc",
        "\n": "ret",
        "\r": "ret",
        "\t": "tab",
        "\b": "backspace",
        "-": "minus",
        "=": "equal",
        ".": "dot",
        ",": "comma",
        "/": "slash",
        ";": "semicolon",
        "'": "apostrophe",
        "[": "bracket_left",
        "]": "bracket_right",
        "\\": "backslash",
        "`": "grave_accent",
    }.get(char)


_SHIFTED_CHARS = {
    "!": "1",
    "@": "2",
    "#": "3",
    "$": "4",
    "%": "5",
    "^": "6",
    "&": "7",
    "*": "8",
    "(": "9",
    ")": "0",
    "_": "-",
    "+": "=",
    "{": "[",
    "}": "]",
    "|": "\\",
    ":": ";",
    '"': "'",
    "<": ",",
    ">": ".",
    "?": "/",
    "~": "`",
}


def _key_for_char(char):
    """Return (qcode, shift) for one transcript character, or None."""
    if "A" <= char <= "Z":
        return char.lower(), True
    if char in _SHIFTED_CHARS:
        qcode = _qcode_for_char(_SHIFTED_CHARS[char])
        return (qcode, True) if qcode is not None else None
    qcode = _qcode_for_char(char)
    return (qcode, False) if qcode is not None else None


def qmp_send_keys(socket_path, text):
    for char in text:
        key = _key_for_char(char)
        if key is None:
            return False, "unsupported terminal test key {:r}".format(char)
        qcode, shift = key
        keys = [{"type": "qcode", "data": qcode}]
        if shift:
            keys.insert(0, {"type": "qcode", "data": "shift"})
        ok, reason = qmp_execute(
            socket_path,
            {
                "execute": "send-key",
                "arguments": {
                    "keys": keys,
                    "hold-time": 10,
                },
            },
        )
        if not ok:
            return False, reason
        # Visual-terminal tests use virtio-input; a short host-side gap keeps
        # QMP send-key events from outrunning the guest input queue.
        time.sleep(0.08)
    return True, ""


def host_tcp_exchange(port, payload, expected):
    """Connect from the host to a QEMU hostfwd listener and exchange bytes."""
    deadline = time.monotonic() + 5.0
    connection = None
    while connection is None:
        try:
            connection = socket.create_connection(("127.0.0.1", int(port)), timeout=3.0)
        except OSError:
            if time.monotonic() >= deadline:
                return False, "host TCP connect to 127.0.0.1:{} failed".format(port)
            time.sleep(0.05)
    received = bytearray()
    try:
        connection.setblocking(True)
        connection.settimeout(3.0)
        if payload:
            connection.sendall(payload.encode("utf-8"))
        want = expected.encode("utf-8")
        while want and want not in received:
            chunk = connection.recv(4096)
            if not chunk:
                break
            received.extend(chunk)
    except OSError as error:
        return False, "host TCP exchange failed: {}".format(error)
    finally:
        connection.close()
    if want and want not in received:
        return False, "host TCP expected {!r}, got {!r}".format(expected, bytes(received))
    print("capax-tcp-host: {} bytes".format(len(received)))
    return True, ""


def qmp_execute(socket_path, command):
    connection = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    connection.settimeout(2.0)
    deadline = time.monotonic() + 3.0
    while True:
        try:
            connection.connect(socket_path)
            break
        except OSError:
            if time.monotonic() >= deadline:
                connection.close()
                return False, "QMP socket connection failed"
            time.sleep(0.05)
    stream = None
    try:
        stream = connection.makefile("rwb")
        greeting = _qmp_read(stream)
        if greeting is None or "QMP" not in greeting:
            return False, "QMP greeting missing"
        response = _qmp_command(stream, {"execute": "qmp_capabilities"})
        if response is None or "return" not in response:
            return False, "QMP capabilities negotiation failed"
        response = _qmp_command(stream, command)
        if response is None or "return" not in response:
            detail = ""
            if isinstance(response, dict) and isinstance(response.get("error"), dict):
                detail = ": " + str(response["error"].get("desc", ""))
            return False, "QMP command failed{}".format(detail)
        print("capax-qmp: {}".format(command.get("execute", "command")))
        return True, ""
    except (OSError, ValueError) as error:
        return False, "QMP command failed: {}".format(error)
    finally:
        if stream is not None:
            try:
                stream.close()
            except OSError:
                pass
        try:
            connection.close()
        except OSError:
            pass


def run_checked(
    target,
    kernel,
    markers,
    regexes,
    timeout,
    initrd=None,
    script=None,
    smp=1,
    visual=False,
    qmp_screendump=None,
    expect_pixels=None,
    expect_screen=None,
    gpu_only=False,
    block=None,
    net=False,
    hostfwd=None,
    audio=False,
    audio_backend="none",
    mouse=False,
    strip_task_exit=False,
):
    if not os.path.exists(kernel):
        print("capax: kernel image not found: {}".format(kernel), file=sys.stderr)
        return None, False, "missing kernel image"
    if initrd and not os.path.exists(initrd):
        print("capax: initrd image not found: {}".format(initrd), file=sys.stderr)
        return None, False, "missing initrd image"
    qmp_dir = None
    qmp_socket = None
    qmp_actions = bool(
        script
        and any(
            isinstance(action, dict) and ("qmp" in action or "keys" in action)
            for action in script
        )
    )
    if qmp_screendump or qmp_actions:
        qmp_dir = tempfile.mkdtemp(prefix="capax-qmp-")
        qmp_socket = os.path.join(qmp_dir, "qmp.sock")
    try:
        command = qemu_command(
            target,
            kernel,
            initrd,
            smp,
            visual,
            qmp_socket,
            gpu_only,
            block,
            net,
            hostfwd,
            audio,
            audio_backend,
            mouse=mouse,
        )
    except ValueError as error:
        if qmp_dir:
            shutil.rmtree(qmp_dir, ignore_errors=True)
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
    qmp_done = False
    failure_reason = ""

    while True:
        text = output.decode("utf-8", errors="replace")
        if strip_task_exit:
            text = re.sub(
                r"capax: task exit code=\d+\r?\n?",
                lambda match: " " * len(match.group(0)),
                text,
            )
        if script:
            while script_index < len(script):
                expected = script[script_index]["expect"]
                index = text.find(expected, script_offset)
                if index < 0:
                    break
                script_offset = index + len(expected)
                action = script[script_index]
                payload = action.get("send", "")
                if payload and process.stdin is not None:
                    try:
                        process.stdin.write(payload.encode("utf-8"))
                        process.stdin.flush()
                    except BrokenPipeError:
                        pass
                qmp_action = action.get("qmp")
                if qmp_action is not None:
                    if qmp_socket is None:
                        failure_reason = "QMP action requested without a QMP socket"
                        break
                    qmp_ok, qmp_reason = qmp_execute(qmp_socket, qmp_action)
                    if not qmp_ok:
                        failure_reason = qmp_reason
                        break
                keys_action = action.get("keys")
                if keys_action is not None:
                    if qmp_socket is None:
                        failure_reason = "QMP keys requested without a QMP socket"
                        break
                    keys_ok, keys_reason = qmp_send_keys(qmp_socket, keys_action)
                    if not keys_ok:
                        failure_reason = keys_reason
                        break
                tcp_action = action.get("tcp")
                if tcp_action is not None:
                    tcp_ok, tcp_reason = host_tcp_exchange(
                        tcp_action["port"],
                        tcp_action.get("send", ""),
                        tcp_action.get("expect", ""),
                    )
                    if not tcp_ok:
                        failure_reason = tcp_reason
                        break
                script_index += 1
            if failure_reason:
                break
        script_done = not script or script_index >= len(script)
        text = output.decode("utf-8", errors="replace")
        if (
            script_done
            and all(marker in text for marker in markers)
            and all(regex.search(text) for regex in regexes)
        ):
            if qmp_screendump and not qmp_done:
                time.sleep(0.15)
                qmp_ok, qmp_reason = qmp_capture(
                    qmp_socket,
                    qmp_screendump,
                    expect_pixels or [],
                    expect_screen,
                )
                qmp_done = True
                if not qmp_ok:
                    failure_reason = qmp_reason
                    break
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
            markers_ok = (
                script_done
                and all(marker in text for marker in markers)
                and all(regex.search(text) for regex in regexes)
            )
            if markers_ok and qmp_screendump and not qmp_done:
                qmp_ok, qmp_reason = qmp_capture(
                    qmp_socket,
                    qmp_screendump,
                    expect_pixels or [],
                    expect_screen,
                )
                qmp_done = True
                if not qmp_ok:
                    failure_reason = qmp_reason
                    markers_ok = False
            success = markers_ok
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
    if qmp_dir:
        shutil.rmtree(qmp_dir, ignore_errors=True)
    text = output.decode("utf-8", errors="replace")
    if text:
        sys.stdout.write(text)
        if not text.endswith("\n"):
            sys.stdout.write("\n")

    if success:
        return elapsed_ms, True, ""
    if failure_reason:
        return elapsed_ms, False, failure_reason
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
    parser.add_argument(
        "--accel",
        choices=("tcg", "hvf", "kvm"),
        default=None,
        help="QEMU accelerator (default tcg; hvf/kvm are required for performance measurements)",
    )
    parser.add_argument("--timeout", type=float, default=10.0)
    parser.add_argument(
        "--initrd",
        help="boot module initrd image (arm64: loader + bootargs; x86_64: QEMU -initrd)",
    )
    parser.add_argument(
        "--visual",
        action="store_true",
        help="attach a 640x480 virtio-gpu-device and virtio-keyboard (M4a/desktop)",
    )
    parser.add_argument(
        "--mouse",
        action="store_true",
        help="with --visual, also attach a virtio-mouse-device (interactive desktop)",
    )
    parser.add_argument(
        "--gpu-only",
        action="store_true",
        help="attach only a 640x480 virtio-gpu-device (arm64 M4a display tests)",
    )
    parser.add_argument(
        "--block",
        help="attach a raw virtio-blk disk image (arm64/x86_64)",
    )
    parser.add_argument(
        "--net",
        action="store_true",
        help="attach a QEMU user-mode virtio-net NIC (arm64/x86_64)",
    )
    parser.add_argument(
        "--hostfwd",
        default=None,
        help="QEMU user-net hostfwd specification, e.g. tcp:0.0.0.0:18081-:19002",
    )
    parser.add_argument(
        "--audio",
        action="store_true",
        help="attach a virtio-sound device with a QEMU audio backend",
    )
    parser.add_argument(
        "--audio-backend",
        default="none",
        help="QEMU audio driver for --audio (default none; use coreaudio for an audible demo)",
    )
    parser.add_argument(
        "--qmp-screendump",
        help="capture a QMP screendump to this path after markers succeed",
    )
    parser.add_argument(
        "--expect-screen",
        help="expected QMP screendump size, WIDTHxHEIGHT",
    )
    parser.add_argument(
        "--expect-pixel",
        action="append",
        default=[],
        help="expected QMP screendump pixel X,Y,RRGGBB (repeatable)",
    )
    parser.add_argument(
        "--strip-task-exit",
        action="store_true",
        help="ignore asynchronous 'capax: task exit code=N' lines during script matching",
    )
    parser.add_argument(
        "--script",
        help="JSON list of {expect, send?, qmp?} interactions for serial/QMP input",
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
    if args.accel:
        os.environ["CAPAX_QEMU_ACCEL"] = args.accel

    modes = int(args.smoke) + int(args.smoke_panic) + int(args.interactive)
    if modes != 1:
        parser.error("choose exactly one of --smoke, --smoke-panic, --interactive")

    if args.visual and args.gpu_only:
        parser.error("--visual and --gpu-only are mutually exclusive")
    if args.mouse and not args.visual:
        parser.error("--mouse requires --visual")
    if args.gpu_only and args.target not in ("arm64", "x86_64"):
        parser.error("--gpu-only is currently supported for arm64 and x86_64 only")

    if args.interactive:
        if args.script:
            parser.error("--script is not supported with --interactive")
        if args.qmp_screendump or args.expect_pixel or args.expect_screen:
            parser.error("QMP screendump options are not supported with --interactive")
        if not os.path.exists(args.kernel):
            print("capax: kernel image not found: {}".format(args.kernel), file=sys.stderr)
            return 2
        print(
            "capax: booting {} (serial console; Ctrl-C to stop)".format(args.target),
            file=sys.stderr,
        )
        command = qemu_command(
            args.target,
            args.kernel,
            smp=args.smp,
            visual=args.visual,
            gpu_only=args.gpu_only,
            block=args.block,
            net=args.net,
            audio=args.audio,
            audio_backend=args.audio_backend,
            show_window=args.visual,
            mouse=args.mouse,
            initrd=args.initrd,
        )
        os.execvp(command[0], command)

    if args.smoke:
        markers, regexes = smoke_requirements(args.target)
    else:
        markers, regexes = panic_requirements()

    markers = markers + args.expect
    try:
        regexes = regexes + [re.compile(pattern) for pattern in args.require_regex]
    except re.error as error:
        print("capax: invalid --require-regex: {}".format(error), file=sys.stderr)
        return 2

    expect_screen = None
    if args.expect_screen:
        try:
            width_text, height_text = args.expect_screen.lower().split("x", 1)
            expect_screen = (int(width_text), int(height_text))
            if expect_screen[0] <= 0 or expect_screen[1] <= 0:
                raise ValueError
        except ValueError:
            parser.error("--expect-screen must be WIDTHxHEIGHT")
    expect_pixels = []
    for spec in args.expect_pixel:
        try:
            x_text, y_text, rgb_text = spec.split(",")
            x = int(x_text)
            y = int(y_text)
            if len(rgb_text) != 6:
                raise ValueError
            rgb = int(rgb_text, 16)
        except ValueError:
            parser.error("--expect-pixel must be X,Y,RRGGBB")
        expect_pixels.append((x, y, (rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF))
    if (expect_screen is not None or expect_pixels) and not args.qmp_screendump:
        parser.error("--expect-screen/--expect-pixel require --qmp-screendump")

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
                or (
                    "qmp" in action
                    and (
                        not isinstance(action["qmp"], dict)
                        or not isinstance(action["qmp"].get("execute"), str)
                        or not action["qmp"].get("execute")
                    )
                )
                or ("keys" in action and not isinstance(action["keys"], str))
                or (
                    "tcp" in action
                    and (
                        not isinstance(action["tcp"], dict)
                        or not isinstance(action["tcp"].get("port"), int)
                        or not isinstance(action["tcp"].get("send", ""), str)
                        or not isinstance(action["tcp"].get("expect", ""), str)
                    )
                )
                for action in script
            ):
                raise ValueError(
                    "script must be a list of {expect, send?, qmp?} objects"
                )
        except (OSError, ValueError) as error:
            print("capax: invalid --script: {}".format(error), file=sys.stderr)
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
        args.visual,
        args.qmp_screendump,
        expect_pixels,
        expect_screen,
        args.gpu_only,
        args.block,
        args.net,
        args.hostfwd,
        args.audio,
        args.audio_backend,
        args.mouse,
        args.strip_task_exit,
    )

    if args.metrics_file:
        write_metrics(args.metrics_file, args.target, elapsed_ms, args.kernel, success)

    if not success:
        print(
            "capax-smoke: FAIL {}: {}\n  command: {}".format(
                args.target,
                reason,
                " ".join(
                    qemu_command(
                        args.target,
                        args.kernel,
                        smp=args.smp,
                        visual=args.visual,
                        gpu_only=args.gpu_only,
                        block=args.block,
                        net=args.net,
                        hostfwd=args.hostfwd,
                        audio=args.audio,
                        audio_backend=args.audio_backend,
                        mouse=args.mouse,
                    )
                ),
            ),
            file=sys.stderr,
        )
        return 1

    print(
        "capax-smoke: OK {} in {} ms ({} bytes)".format(
            args.target, elapsed_ms, os.path.getsize(args.kernel)
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
