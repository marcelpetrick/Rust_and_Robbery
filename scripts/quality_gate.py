#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Coverage and mutation quality gates for Rust & Robbery.

Usage:
  quality_gate.py coverage <llvm-cov.json> --line-min 99 --branch-min 99 [--badge-dir DIR]
  quality_gate.py mutants <outcomes.json> --min 80 [--badge-dir DIR]

Ratios are compared without rounding. Exit code 0 means the gate passed.
Badge files are shields.io "endpoint" JSON documents.
"""

from __future__ import annotations

import argparse
import json
import sys
from fractions import Fraction
from pathlib import Path


def badge(label: str, ratio: Fraction | None, minimum: Fraction) -> dict:
    """Return a shields.io endpoint document for one metric."""
    if ratio is None:
        return {
            "schemaVersion": 1,
            "label": label,
            "message": "n/a",
            "color": "lightgrey",
        }
    percent = float(ratio * 100)
    color = "brightgreen" if ratio * 100 >= minimum else "red"
    return {
        "schemaVersion": 1,
        "label": label,
        "message": f"{percent:.2f}%",
        "color": color,
    }


def write_badge(badge_dir: str | None, name: str, doc: dict) -> None:
    if badge_dir is None:
        return
    out = Path(badge_dir)
    out.mkdir(parents=True, exist_ok=True)
    (out / f"{name}.json").write_text(json.dumps(doc) + "\n", encoding="utf-8")


def coverage(args: argparse.Namespace) -> int:
    data = json.loads(Path(args.report).read_text(encoding="utf-8"))
    totals = data["data"][0]["totals"]
    lines = totals["lines"]
    branches = totals.get("branches", {"count": 0, "covered": 0})
    # No data is a broken measurement (for example lost branch
    # instrumentation), not full coverage.
    for name, counts in (("line", lines), ("branch", branches)):
        if not counts["count"]:
            print(f"coverage gate: FAILED (no {name} data)")
            return 1
    line_ratio = Fraction(lines["covered"], lines["count"])
    branch_ratio = Fraction(branches["covered"], branches["count"])
    line_min = Fraction(args.line_min)
    branch_min = Fraction(args.branch_min)
    print(
        f"line coverage:   {lines['covered']}/{lines['count']} = {float(line_ratio * 100):.4f}%"
    )
    print(
        f"branch coverage: {branches['covered']}/{branches['count']} = "
        f"{float(branch_ratio * 100):.4f}%"
    )
    write_badge(
        args.badge_dir, "line-coverage", badge("line coverage", line_ratio, line_min)
    )
    write_badge(
        args.badge_dir,
        "branch-coverage",
        badge("branch coverage", branch_ratio, branch_min),
    )
    ok = line_ratio * 100 >= line_min and branch_ratio * 100 >= branch_min
    print("coverage gate:", "PASSED" if ok else "FAILED")
    return 0 if ok else 1


def mutants(args: argparse.Namespace) -> int:
    data = json.loads(Path(args.report).read_text(encoding="utf-8"))
    counts = {"caught": 0, "missed": 0, "timeout": 0, "unviable": 0}
    for outcome in data.get("outcomes", []):
        if outcome.get("scenario") == "Baseline":
            continue
        summary = str(outcome.get("summary", "")).lower()
        if summary == "caughtmutant":
            counts["caught"] += 1
        elif summary == "missedmutant":
            counts["missed"] += 1
        elif summary == "timeout":
            counts["timeout"] += 1
        elif summary == "unviable":
            counts["unviable"] += 1
    # Timeouts count against the score; unviable mutants do not compile and are excluded.
    eligible = counts["caught"] + counts["missed"] + counts["timeout"]
    ratio = Fraction(counts["caught"], eligible) if eligible else None
    minimum = Fraction(args.min)
    print(
        "mutants: caught={caught} missed={missed} timeout={timeout} unviable={unviable}".format(
            **counts
        )
    )
    write_badge(
        args.badge_dir, "mutation-score", badge("mutation score", ratio, minimum)
    )
    if ratio is None:
        print("mutation gate: FAILED (no eligible mutants measured)")
        return 1
    print(f"mutation score: {counts['caught']}/{eligible} = {float(ratio * 100):.4f}%")
    ok = ratio * 100 >= minimum
    print("mutation gate:", "PASSED" if ok else "FAILED")
    return 0 if ok else 1


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)
    cov = sub.add_parser("coverage")
    cov.add_argument("report")
    cov.add_argument("--line-min", required=True)
    cov.add_argument("--branch-min", required=True)
    cov.add_argument("--badge-dir")
    mut = sub.add_parser("mutants")
    mut.add_argument("report")
    mut.add_argument("--min", required=True)
    mut.add_argument("--badge-dir")
    args = parser.parse_args(argv)
    return coverage(args) if args.cmd == "coverage" else mutants(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
