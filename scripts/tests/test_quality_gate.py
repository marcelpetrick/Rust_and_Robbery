# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of quality_gate.py: the coverage gate fails without data."""

import argparse
import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


quality_gate = load("quality_gate")


def gate(totals):
    """Exit code and output of the coverage gate on a report with totals."""
    with tempfile.TemporaryDirectory() as tmp:
        report = Path(tmp) / "coverage.json"
        report.write_text(json.dumps({"data": [{"totals": totals}]}), encoding="utf-8")
        args = argparse.Namespace(
            report=str(report), line_min="99", branch_min="93", badge_dir=None
        )
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = quality_gate.coverage(args)
        return code, out.getvalue()


def counts(count, covered):
    return {"count": count, "covered": covered}


class CoverageGate(unittest.TestCase):
    def test_passes_at_and_fails_below_the_minimum(self):
        self.assertEqual(
            gate({"lines": counts(100, 99), "branches": counts(100, 93)})[0], 0
        )
        self.assertEqual(
            gate({"lines": counts(100, 98), "branches": counts(100, 93)})[0], 1
        )
        self.assertEqual(
            gate({"lines": counts(100, 99), "branches": counts(100, 92)})[0], 1
        )

    def test_fails_without_branch_data(self):
        for totals in (
            {"lines": counts(100, 100), "branches": counts(0, 0)},
            {"lines": counts(100, 100)},
        ):
            code, out = gate(totals)
            self.assertEqual(code, 1, totals)
            self.assertIn("coverage gate: FAILED (no branch data)", out)

    def test_fails_without_line_data(self):
        code, out = gate({"lines": counts(0, 0), "branches": counts(10, 10)})
        self.assertEqual(code, 1)
        self.assertIn("coverage gate: FAILED (no line data)", out)


if __name__ == "__main__":
    unittest.main()
