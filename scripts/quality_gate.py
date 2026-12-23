#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Coverage and mutation quality gates for Rust & Robbery.

Usage:
  quality_gate.py coverage <llvm-cov.json> --lcov <llvm-cov.lcov> --root <repo>
                  --line-min 99 --branch-min 99 [--badge-dir DIR] [--uncovered FILE]
  quality_gate.py mutants <outcomes.json> --min 80 [--badge-dir DIR]

The coverage gate counts production code only. cargo-llvm-cov leaves out
files named tests.rs or *_tests.rs, but it counts inline test code. This
script drops, from the lcov report, every line of an item marked
#[cfg(test)] in crates/*/src, every line of a module whose body holds
#![cfg(test)], and every file that is only compiled for tests (a
#[cfg(test)] mod declared out of line, its child modules, or a file with
#![cfg(test)] at file level, before its first item). It prints the old
totals next to the production figures.

Ratios are compared without rounding. Exit code 0 means the gate passed.
Badge files are shields.io "endpoint" JSON documents.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from bisect import bisect_right
from fractions import Fraction
from pathlib import Path

TEST_ATTR = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
INNER_TEST_ATTR = re.compile(r"#!\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
RAW_STRING = re.compile(r'[bc]?r(#*)"')
# Leading attributes, then an out-of-line module declaration "mod name;".
MOD_DECL = re.compile(
    r"\s*(?:#\s*\[[^\]]*\]\s*)*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(?:r#)?(\w+)\s*;"
)
ANY_MOD_DECL = re.compile(
    r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(?:r#)?(\w+)\s*;", re.MULTILINE
)


def is_ident(ch: str) -> bool:
    return ch.isalnum() or ch == "_"


def blank(text: str) -> str:
    """The Rust source with comments, strings and char literals turned into
    spaces. Line breaks stay, so every index and line number is unchanged."""
    out = list(text)
    n = len(text)

    def wipe(start: int, end: int) -> None:
        for k in range(start, min(end, n)):
            if out[k] != "\n":
                out[k] = " "

    i = 0
    while i < n:
        ch = text[i]
        word_start = i == 0 or not is_ident(text[i - 1])
        if text.startswith("//", i):
            end = text.find("\n", i)
            end = n if end < 0 else end
        elif text.startswith("/*", i):
            depth, end = 1, i + 2
            while end < n and depth:
                if text.startswith("/*", end):
                    depth, end = depth + 1, end + 2
                elif text.startswith("*/", end):
                    depth, end = depth - 1, end + 2
                else:
                    end += 1
        elif ch in "bcr" and word_start and (m := RAW_STRING.match(text, i)):
            close = text.find('"' + m[1], m.end())
            end = n if close < 0 else close + 1 + len(m[1])
        elif ch == '"':
            end = i + 1
            while end < n and text[end] != '"':
                end += 2 if text[end] == "\\" else 1
            end += 1
        elif ch == "'" and text.startswith("\\", i + 1):
            close = text.find("'", i + 3)
            end = n if close < 0 else close + 1
        elif ch == "'" and i + 2 < n and text[i + 2] == "'":
            end = i + 3
        else:
            i += 1
            continue
        wipe(i, end)
        i = end
    return "".join(out)


def item_end(code: str, start: int) -> int:
    """Index of the last character of the item that starts at start: the
    first ";" or "," outside brackets, the "}" that closes its body, or the
    character before the bracket that closes the enclosing block."""
    depth = 0
    for k in range(start, len(code)):
        ch = code[k]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth < 0:
                return k - 1
            if depth == 0 and ch == "}":
                return k
        elif depth == 0 and ch in ";,":
            return k
    raise ValueError(f"#[cfg(test)] item at index {start} has no end")


def enclosing_block(code: str, at: int) -> int | None:
    """Index of the bracket that opens the block holding index at, or None
    at file level."""
    depth = 0
    for k in range(at - 1, -1, -1):
        ch = code[k]
        if ch in ")]}":
            depth += 1
        elif ch in "([{":
            if depth == 0:
                return k
            depth -= 1
    return None


def item_start(code: str, brace: int) -> int:
    """Index of the first character of the item (with its outer attributes)
    whose body opens at brace."""
    depth = 0
    k = brace - 1
    while k >= 0:
        ch = code[k]
        if ch in ")]":
            depth += 1
        elif ch in "([":
            depth -= 1
        elif depth == 0 and ch in ";{}":
            break
        k -= 1
    k += 1
    while code[k].isspace():
        k += 1
    return k


def test_items(text: str) -> tuple[set[int], list[str], bool]:
    """Lines of #[cfg(test)] items and of modules that hold #![cfg(test)],
    names of out-of-line test modules, and whether the whole file is test
    code (#![cfg(test)] at file level)."""
    code = blank(text)
    breaks = [k for k, ch in enumerate(code) if ch == "\n"]
    lines: set[int] = set()
    mods: list[str] = []
    for m in INNER_TEST_ATTR.finditer(code):
        brace = enclosing_block(code, m.start())
        if brace is None:
            return set(), [], True
        # The module that holds the attribute, as if it were marked with an
        # outer #[cfg(test)]: from its first attribute to its closing "}".
        end = item_end(code, brace)
        first = bisect_right(breaks, item_start(code, brace)) + 1
        last = bisect_right(breaks, end) + 1
        lines.update(range(first, last + 1))
        mods += ANY_MOD_DECL.findall(code, brace, end)
    for m in TEST_ATTR.finditer(code):
        end = item_end(code, m.end())
        first = bisect_right(breaks, m.start()) + 1
        last = bisect_right(breaks, end) + 1
        lines.update(range(first, last + 1))
        decl = MOD_DECL.match(code, m.end(), end + 1)
        if decl:
            mods.append(decl[1])
    return lines, mods, False


def child_file(parent: Path, name: str) -> Path:
    """The file of module name declared out of line in parent."""
    if parent.name in ("lib.rs", "main.rs", "mod.rs"):
        base = parent.parent
    else:
        base = parent.with_suffix("")
    for candidate in (base / f"{name}.rs", base / name / "mod.rs"):
        if candidate.is_file():
            return candidate
    raise ValueError(f"{parent}: no file for module {name}")


def test_scope(root: Path) -> tuple[set[Path], dict[Path, set[int]]]:
    """Test-only files and the test lines of the other files in crates/*/src.
    The paths are resolved, so a checkout behind a symbolic link matches the
    resolved paths of the lcov report."""
    root = root.resolve()
    whole: set[Path] = set()
    partial: dict[Path, set[int]] = {}
    queue: list[Path] = []
    for path in sorted(root.glob("crates/*/src/**/*.rs")):
        lines, mods, is_test = test_items(path.read_text(encoding="utf-8"))
        if is_test:
            queue.append(path)
        elif lines:
            partial[path] = lines
        queue += [child_file(path, name) for name in mods]
    while queue:
        path = queue.pop()
        if path in whole:
            continue
        whole.add(path)
        partial.pop(path, None)
        code = blank(path.read_text(encoding="utf-8"))
        queue += [child_file(path, name) for name in ANY_MOD_DECL.findall(code)]
    return whole, partial


LcovFile = tuple[dict[int, int], dict[tuple[int, str, str], int]]


def parse_lcov(text: str) -> dict[Path, LcovFile]:
    """Line hits and branch hits per source file of an lcov report."""
    files: dict[Path, LcovFile] = {}
    lines: dict[int, int] = {}
    branches: dict[tuple[int, str, str], int] = {}
    for row in text.splitlines():
        kind, _, value = row.partition(":")
        if kind == "SF":
            lines, branches = files.setdefault(Path(value), ({}, {}))
        elif kind == "DA":
            line, count = value.split(",")[:2]
            lines[int(line)] = lines.get(int(line), 0) + int(count)
        elif kind == "BRDA":
            line, block, branch, taken = value.split(",")
            key = (int(line), block, branch)
            branches[key] = branches.get(key, 0) + (0 if taken == "-" else int(taken))
    return files


def ranges(numbers: list[int]) -> str:
    """ "1, 4-6" for [1, 4, 5, 6]."""
    spans: list[list[int]] = []
    for n in sorted(numbers):
        if spans and n == spans[-1][1] + 1:
            spans[-1][1] = n
        else:
            spans.append([n, n])
    return ", ".join(str(a) if a == b else f"{a}-{b}" for a, b in spans)


def production(
    files: dict[Path, LcovFile], root: Path
) -> tuple[dict[str, int], dict[str, int], list[str]]:
    """Line and branch counts of production code, and the uncovered listing."""
    whole, partial = test_scope(root)
    lines = {"count": 0, "covered": 0}
    branches = {"count": 0, "covered": 0}
    listing: list[str] = []
    for path, (hits, branch_hits) in sorted(files.items()):
        real = path.resolve()
        if real in whole:
            continue
        dropped = partial.get(real, set())
        kept = {n: c for n, c in hits.items() if n not in dropped}
        kept_branches = [
            (k[0], c) for k, c in branch_hits.items() if k[0] not in dropped
        ]
        lines["count"] += len(kept)
        lines["covered"] += sum(1 for c in kept.values() if c)
        branches["count"] += len(kept_branches)
        branches["covered"] += sum(1 for _, c in kept_branches if c)
        missed = [n for n, c in kept.items() if not c]
        per_line: dict[int, list[int]] = {}
        for line, c in kept_branches:
            per_line.setdefault(line, []).append(c)
        missed_branches = [
            f"{line} ({sum(1 for c in cs if not c)} of {len(cs)})"
            for line, cs in sorted(per_line.items())
            if not all(cs)
        ]
        if missed or missed_branches:
            try:
                name = real.relative_to(root.resolve()).as_posix()
            except ValueError:
                name = str(path)
            listing.append(
                f"{name}: lines {ranges(missed) or 'none'}; "
                f"branches {', '.join(missed_branches) or 'none'}"
            )
    return lines, branches, listing


def figure(label: str, kind: str, counts: dict[str, int]) -> str:
    if not counts["count"]:
        return f"{label:<24} {kind} no data"
    ratio = Fraction(counts["covered"], counts["count"])
    return (
        f"{label:<24} {kind} {counts['covered']}/{counts['count']} = "
        f"{float(ratio * 100):.4f}%"
    )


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
    files = parse_lcov(Path(args.lcov).read_text(encoding="utf-8"))
    all_lines = {"count": 0, "covered": 0}
    all_branches = {"count": 0, "covered": 0}
    for hits, branch_hits in files.values():
        all_lines["count"] += len(hits)
        all_lines["covered"] += sum(1 for c in hits.values() if c)
        all_branches["count"] += len(branch_hits)
        all_branches["covered"] += sum(1 for c in branch_hits.values() if c)
    lines, branches, listing = production(files, Path(args.root))
    no_branches = {"count": 0, "covered": 0}
    for label, line_counts, branch_counts in (
        ("llvm-cov JSON totals:", totals["lines"], totals.get("branches", no_branches)),
        ("all code (lcov):", all_lines, all_branches),
        ("production code (lcov):", lines, branches),
    ):
        print(figure(label, "line", line_counts))
        print(figure(label, "branch", branch_counts))
    if args.uncovered:
        out = Path(args.uncovered)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(
            "Uncovered production lines and branches (branches: line (uncovered of total))\n"
            + "".join(f"{row}\n" for row in listing),
            encoding="utf-8",
        )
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
    cov.add_argument("--lcov", required=True)
    cov.add_argument("--root", required=True)
    cov.add_argument("--uncovered")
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
