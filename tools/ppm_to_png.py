#!/usr/bin/env python3
"""Convert a binary P6 PPM screendump to a PNG using only the standard library."""

import struct
import sys
import zlib


def read_token(data, index):
    size = len(data)
    while index < size:
        if data[index:index + 1] == b"#":
            newline = data.find(b"\n", index)
            index = size if newline < 0 else newline + 1
        elif data[index] in b" \t\r\n":
            index += 1
        else:
            break
    start = index
    while index < size and data[index] not in b" \t\r\n":
        index += 1
    if start == index:
        raise ValueError("missing PPM header field")
    return data[start:index], index


def convert(source, destination):
    data = open(source, "rb").read()
    magic, index = read_token(data, 0)
    width_token, index = read_token(data, index)
    height_token, index = read_token(data, index)
    maximum_token, index = read_token(data, index)
    if magic != b"P6":
        raise ValueError("not a binary P6 PPM")
    width = int(width_token)
    height = int(height_token)
    maximum = int(maximum_token)
    if width <= 0 or height <= 0 or maximum != 255:
        raise ValueError("unsupported PPM geometry or depth")
    while index < len(data) and data[index] in b" \t\r\n":
        index += 1
    pixels = data[index:]
    if len(pixels) < width * height * 3:
        raise ValueError("truncated PPM data")
    row_size = width * 3
    raw = bytearray()
    for row in range(height):
        raw.append(0)
        start = row * row_size
        raw.extend(pixels[start:start + row_size])

    def chunk(kind, payload):
        body = kind + payload
        return struct.pack(">I", len(payload)) + body + struct.pack(
            ">I", zlib.crc32(body) & 0xffffffff
        )

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", header)
    png += chunk(b"IDAT", zlib.compress(bytes(raw), 9))
    png += chunk(b"IEND", b"")
    open(destination, "wb").write(png)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: ppm_to_png.py INPUT.ppm OUTPUT.png")
    convert(sys.argv[1], sys.argv[2])
