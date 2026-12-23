#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Check that rendered screenshots are real pictures, not blank frames.

Usage:
  check_png.py [--width W --height H] <file.png>...
  check_png.py --self-test

Each file must be a valid PNG (8 bits per channel, grey, grey with alpha,
RGB or RGBA, not interlaced), have the requested size when one is given,
and not be blank: it must have pixels, its brightness must vary (not one colour) and at least
one pixel in a hundred must be brighter than near-black. Only the Python
standard library is used (zlib for the image data).

Exit code 0 means every file passed. Each failure is printed with the file
name, and the exit code is 1.
"""

from __future__ import annotations

import argparse
import struct
import sys
import tempfile
import zlib
from pathlib import Path

SIGNATURE = b"\x89PNG\r\n\x1a\n"
CHANNELS = {0: 1, 2: 3, 4: 2, 6: 4}
# Brightness (0..255) a pixel needs to count as lit, and the share of lit
# pixels a picture needs. A night scene is dark, but never this dark.
LIT_LEVEL = 24
LIT_SHARE = 0.01
# Smallest standard deviation of brightness for a picture that is not one
# flat colour.
MIN_SPREAD = 3.0


class PngError(Exception):
    """The file is not a PNG this checker can read."""


def chunks(data: bytes):
    """Yield (type, body) for every chunk, checking lengths and CRCs."""
    if not data.startswith(SIGNATURE):
        raise PngError("not a PNG file (bad signature)")
    pos = len(SIGNATURE)
    while pos < len(data):
        if pos + 8 > len(data):
            raise PngError("cut off inside a chunk header")
        length, kind = struct.unpack(">I4s", data[pos : pos + 8])
        body = data[pos + 8 : pos + 8 + length]
        crc = data[pos + 8 + length : pos + 12 + length]
        if len(body) != length or len(crc) != 4:
            raise PngError(f"cut off inside chunk {kind!r}")
        if zlib.crc32(kind + body) != struct.unpack(">I", crc)[0]:
            raise PngError(f"bad CRC in chunk {kind!r}")
        yield kind, body
        pos += 12 + length


def paeth(a: int, b: int, c: int) -> int:
    """The PNG Paeth predictor."""
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def unfilter(raw: bytes, width: int, height: int, bpp: int) -> list[bytearray]:
    """Undo the per-row filters; return the rows of pixel bytes."""
    stride = width * bpp
    if len(raw) != height * (stride + 1):
        raise PngError("image data has the wrong length")
    rows: list[bytearray] = []
    prior = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        kind = raw[start]
        row = bytearray(raw[start + 1 : start + 1 + stride])
        if kind == 1:
            for i in range(bpp, stride):
                row[i] = (row[i] + row[i - bpp]) & 0xFF
        elif kind == 2:
            row = bytearray((r + p) & 0xFF for r, p in zip(row, prior))
        elif kind == 3:
            for i in range(stride):
                left = row[i - bpp] if i >= bpp else 0
                row[i] = (row[i] + ((left + prior[i]) >> 1)) & 0xFF
        elif kind == 4:
            for i in range(stride):
                left = row[i - bpp] if i >= bpp else 0
                up_left = prior[i - bpp] if i >= bpp else 0
                row[i] = (row[i] + paeth(left, prior[i], up_left)) & 0xFF
        elif kind != 0:
            raise PngError(f"unknown filter type {kind} in row {y}")
        rows.append(row)
        prior = row
    return rows


def decode(path: Path) -> tuple[int, int, list[int]]:
    """Return width, height and the brightness (0..255) of every pixel."""
    data = path.read_bytes()
    header = None
    idat = bytearray()
    ended = False
    for kind, body in chunks(data):
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        elif kind == b"IEND":
            ended = True
            break
    if header is None or not ended:
        raise PngError("missing IHDR or IEND chunk")
    width, height, depth, colour, _, _, interlace = header
    if depth != 8 or colour not in CHANNELS or interlace != 0:
        raise PngError(
            f"unsupported format: depth {depth}, colour type {colour}, interlace {interlace}"
        )
    try:
        raw = zlib.decompress(bytes(idat))
    except zlib.error as e:
        raise PngError(f"image data does not unpack: {e}") from e
    bpp = CHANNELS[colour]
    rows = unfilter(raw, width, height, bpp)
    levels: list[int] = []
    for row in rows:
        if bpp <= 2:
            levels.extend(row[0::bpp])
        else:
            r, g, b = row[0::bpp], row[1::bpp], row[2::bpp]
            levels.extend((54 * x + 183 * y + 19 * z) >> 8 for x, y, z in zip(r, g, b))
    return width, height, levels


def verdict(path: Path, size: tuple[int, int] | None) -> str | None:
    """None when the picture passes, else the reason it fails."""
    if not path.is_file():
        return "missing"
    if path.stat().st_size == 0:
        return "empty file"
    try:
        width, height, levels = decode(path)
    except PngError as e:
        return str(e)
    if size is not None and (width, height) != size:
        return f"size {width}x{height}, expected {size[0]}x{size[1]}"
    n = len(levels)
    if n == 0:
        return f"no pixels (size {width}x{height})"
    mean = sum(levels) / n
    spread = (sum((v - mean) ** 2 for v in levels) / n) ** 0.5
    if spread < MIN_SPREAD:
        return f"blank: one colour (brightness spread {spread:.2f})"
    lit = sum(1 for v in levels if v > LIT_LEVEL) / n
    if lit < LIT_SHARE:
        return f"blank: near black ({lit:.2%} of pixels lit)"
    return None


def filter_row(kind: int, row: bytes, prior: bytes, bpp: int) -> bytes:
    """Apply PNG filter kind (0 to 4) to one row, for the self-test.

    Written from the PNG specification apart from unfilter() and paeth(),
    so a mistake in the decoder cannot cancel out in a round trip.
    """
    out = bytearray()
    for i, x in enumerate(row):
        a = row[i - bpp] if i >= bpp else 0
        b = prior[i]
        c = prior[i - bpp] if i >= bpp else 0
        if kind == 4:
            p = a + b - c
            distances = (abs(p - a), abs(p - b), abs(p - c))
            # Ties go to a, then b (PNG specification, section 9.4).
            predictor = (a, b, c)[distances.index(min(distances))]
        else:
            predictor = (0, a, b, (a + b) // 2)[kind]
        out.append((x - predictor) & 0xFF)
    return bytes(out)


def encode(
    width: int, height: int, pixels: bytes, channels: int = 3, kind: int = 0
) -> bytes:
    """A minimal PNG with every row stored with filter kind, for the self-test."""
    colour = {1: 0, 3: 2, 4: 6}[channels]
    stride = width * channels
    rows = [pixels[y * stride : (y + 1) * stride] for y in range(height)]
    raw = b"".join(
        bytes([kind])
        + filter_row(kind, row, rows[y - 1] if y else bytes(stride), channels)
        for y, row in enumerate(rows)
    )

    def chunk(kind: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + kind
            + body
            + struct.pack(">I", zlib.crc32(kind + body))
        )

    ihdr = struct.pack(">IIBBBBB", width, height, 8, colour, 0, 0, 0)
    return (
        SIGNATURE
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )


def self_test() -> int:
    """Check the checker on made-up pictures; 0 when every verdict is right."""
    w, h = 64, 36
    noise = bytes(
        (x * 7 + y * 13 + (x * y) % 11) % 256 for y in range(h) for x in range(w * 3)
    )
    night = bytes(
        10 if (x // 3 + y) % 9 else 90 for y in range(h) for x in range(w * 3)
    )
    cases = {
        "noise.png": (encode(w, h, noise), None),
        "night.png": (encode(w, h, night), None),
        "grey.png": (encode(w, h, bytes(range(256)) * 9, 1), None),
        "rgba.png": (
            encode(w, h, bytes((i * 5) % 256 for i in range(w * h * 4)), 4),
            None,
        ),
        "flat.png": (encode(w, h, bytes([120, 80, 40]) * (w * h)), "blank: one colour"),
        "black.png": (
            encode(w, h, bytes((x * y) % 21 for y in range(h) for x in range(w * 3))),
            "blank: near black",
        ),
        "cut.png": (encode(w, h, noise)[:-30], "cut off"),
        "junk.png": (b"GIF89a not a png", "not a PNG"),
        "empty.png": (b"", "empty file"),
        "zero.png": (encode(0, 0, b""), "no pixels"),
    }
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name, (data, expected) in cases.items():
            path = Path(tmp) / name
            path.write_bytes(data)
            got = verdict(path, None)
            ok = (
                got is None
                if expected is None
                else (got is not None and got.startswith(expected))
            )
            print(f"{'ok  ' if ok else 'FAIL'} {name}: {got or 'passes'}")
            failures += not ok
        sized = Path(tmp) / "noise.png"
        got = verdict(sized, (w + 1, h))
        ok = got == f"size {w}x{h}, expected {w + 1}x{h}"
        print(f"{'ok  ' if ok else 'FAIL'} size check: {got}")
        failures += not ok
        got = verdict(Path(tmp) / "absent.png", None)
        print(f"{'ok  ' if got == 'missing' else 'FAIL'} absent.png: {got}")
        failures += got != "missing"
        # Real screenshots use every row filter (adaptive filtering).
        for kind in (1, 2, 3, 4):
            path = Path(tmp) / f"filter{kind}.png"
            path.write_bytes(encode(w, h, noise, 3, kind))
            ok = decode(path) == decode(sized)
            print(f"{'ok  ' if ok else 'FAIL'} filter {kind}: same pixels as filter 0")
            failures += not ok
    return 1 if failures else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("files", nargs="*", type=Path)
    parser.add_argument("--width", type=int)
    parser.add_argument("--height", type=int)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.files:
        parser.error("name at least one PNG file")
    size = (args.width, args.height) if args.width and args.height else None
    failed = 0
    for path in args.files:
        reason = verdict(path, size)
        print(f"{'ok  ' if reason is None else 'FAIL'} {path}: {reason or 'not blank'}")
        failed += reason is not None
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
