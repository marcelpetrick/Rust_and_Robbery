# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of check_png.py: every PNG row filter decodes to the same picture."""

import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


check_png = load("check_png")


def levels(data):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "x.png"
        path.write_bytes(data)
        return check_png.decode(path)


class Filters(unittest.TestCase):
    def test_each_filter_type_decodes_like_filter_zero(self):
        w, h = 7, 5
        for channels in (1, 3, 4):
            pixels = bytes(
                (i * 37 + (i // 5) * 91) % 256 for i in range(w * h * channels)
            )
            plain = levels(check_png.encode(w, h, pixels, channels))
            for kind in (1, 2, 3, 4):
                with self.subTest(channels=channels, filter=kind):
                    self.assertEqual(
                        levels(check_png.encode(w, h, pixels, channels, kind)), plain
                    )

    def test_paeth_filter_bytes_match_the_png_specification(self):
        # Two grey rows [10, 20] and [30, 25]. Row 2, pixel 2: a=30, b=20, c=10,
        # p=40, |p-a|=10, |p-b|=20, |p-c|=30, so the predictor is a=30.
        data = check_png.encode(2, 2, bytes([10, 20, 30, 25]), 1, 4)
        self.assertEqual(levels(data), (2, 2, [10, 20, 30, 25]))
        self.assertEqual(
            check_png.filter_row(4, b"\x1e\x19", b"\x0a\x14", 1), b"\x14\xfb"
        )

    def test_self_test_passes(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(check_png.self_test(), 0)
        self.assertNotIn("FAIL", out.getvalue())


if __name__ == "__main__":
    unittest.main()
