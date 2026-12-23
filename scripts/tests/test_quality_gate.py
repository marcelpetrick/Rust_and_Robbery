# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of quality_gate.py: the coverage gate counts production code only."""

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


def lcov(path, lines, branches):
    """One lcov record: lines maps line to count, branches is (line, taken)."""
    out = [f"SF:{path}"]
    out += [f"DA:{line},{count}" for line, count in sorted(lines.items())]
    out += [
        f"BRDA:{line},0,{i},{taken if taken else '-'}"
        for i, (line, taken) in enumerate(branches)
    ]
    return "\n".join(out + ["end_of_record"]) + "\n"


def run_gate(source, lines, branches, totals=None, uncovered=False, link=False):
    """Exit code, output and uncovered report of the gate on one source file.
    With link, the gate sees the checkout through a symbolic link."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "real"
        root.mkdir()
        if link:
            (Path(tmp) / "link").symlink_to(root, target_is_directory=True)
            root = Path(tmp) / "link"
        src = root / "crates" / "a" / "src"
        src.mkdir(parents=True)
        (src / "lib.rs").write_text(source, encoding="utf-8")
        report = root / "coverage.json"
        totals = totals or {"lines": {"count": 1, "covered": 1}}
        report.write_text(json.dumps({"data": [{"totals": totals}]}), encoding="utf-8")
        info = root / "coverage.lcov"
        info.write_text(lcov(src / "lib.rs", lines, branches), encoding="utf-8")
        listing = root / "uncovered.txt"
        args = argparse.Namespace(
            report=str(report),
            lcov=str(info),
            root=str(root),
            line_min="99",
            branch_min="94",
            badge_dir=None,
            uncovered=str(listing) if uncovered else None,
        )
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = quality_gate.coverage(args)
        text = listing.read_text(encoding="utf-8") if uncovered else None
        return code, out.getvalue(), text


def counts(count, covered):
    """Lines 1..count, the first covered of them hit once."""
    return {line: int(line <= covered) for line in range(1, count + 1)}


def branch_counts(count, covered):
    return [(1, int(i < covered)) for i in range(count)]


class CoverageGate(unittest.TestCase):
    def test_passes_at_and_fails_below_the_minimum(self):
        self.assertEqual(run_gate("", counts(100, 99), branch_counts(100, 94))[0], 0)
        self.assertEqual(run_gate("", counts(100, 98), branch_counts(100, 94))[0], 1)
        self.assertEqual(run_gate("", counts(100, 99), branch_counts(100, 93))[0], 1)

    def test_ratios_are_not_rounded(self):
        # 98.9 % and 93.9 % would pass if the gate rounded to whole percents.
        self.assertEqual(
            run_gate("", counts(1000, 989), branch_counts(1000, 940))[0], 1
        )
        self.assertEqual(
            run_gate("", counts(1000, 990), branch_counts(1000, 939))[0], 1
        )
        self.assertEqual(
            run_gate("", counts(1000, 990), branch_counts(1000, 940))[0], 0
        )

    def test_fails_without_branch_data(self):
        code, out, _ = run_gate("", counts(100, 100), [])
        self.assertEqual(code, 1)
        self.assertIn("coverage gate: FAILED (no branch data)", out)

    def test_fails_without_line_data(self):
        code, out, _ = run_gate("", {}, branch_counts(10, 10))
        self.assertEqual(code, 1)
        self.assertIn("coverage gate: FAILED (no line data)", out)

    def test_test_code_is_not_counted(self):
        # Lines 3 to 6 are a test module; its lines and branch are covered.
        source = "fn a() {}\nfn b() {}\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n"
        lines = {1: 1, 2: 0, 3: 1, 4: 1, 5: 1, 6: 1}
        code, out, listing = run_gate(
            source, lines, [(2, 0), (2, 1), (5, 3)], uncovered=True
        )
        self.assertEqual(code, 1)
        self.assertIn("all code (lcov):         line 5/6 = 83.3333%", out)
        self.assertIn("production code (lcov):  line 1/2 = 50.0000%", out)
        self.assertIn("production code (lcov):  branch 1/2 = 50.0000%", out)
        self.assertIn("crates/a/src/lib.rs: lines 2; branches 2 (1 of 2)", listing)

    def test_test_code_is_not_counted_in_a_checkout_behind_a_link(self):
        source = "fn a() {}\nfn b() {}\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n"
        lines = {1: 1, 2: 0, 3: 1, 4: 1, 5: 1, 6: 1}
        _, out, listing = run_gate(
            source, lines, [(2, 0), (2, 1), (5, 3)], uncovered=True, link=True
        )
        self.assertIn("production code (lcov):  line 1/2 = 50.0000%", out)
        self.assertIn("production code (lcov):  branch 1/2 = 50.0000%", out)
        self.assertIn("crates/a/src/lib.rs: lines 2; branches 2 (1 of 2)", listing)

    def test_prints_the_old_totals(self):
        totals = {
            "lines": {"count": 200, "covered": 199},
            "branches": {"count": 10, "covered": 9},
        }
        _, out, _ = run_gate("", counts(100, 99), branch_counts(100, 94), totals)
        self.assertIn("llvm-cov JSON totals:    line 199/200 = 99.5000%", out)
        self.assertIn("llvm-cov JSON totals:    branch 9/10 = 90.0000%", out)


class Lcov(unittest.TestCase):
    def test_line_ranges(self):
        self.assertEqual(quality_gate.ranges([6, 1, 5, 4, 9]), "1, 4-6, 9")
        self.assertEqual(quality_gate.ranges([]), "")

    def test_records_merge_and_dashes_count_as_not_taken(self):
        text = "SF:/x.rs\nDA:1,0\nBRDA:1,0,0,-\nend_of_record\nSF:/x.rs\nDA:1,2\nBRDA:1,0,0,3\nend_of_record\n"
        self.assertEqual(
            quality_gate.parse_lcov(text),
            {Path("/x.rs"): ({1: 2}, {(1, "0", "0"): 3})},
        )


if __name__ == "__main__":
    unittest.main()
