#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Licence notices of every crate built into the game, for one target.

Usage:
  third_party_licenses.py --target <triple> --output <file.md>
                          [--package rr_game] [--metadata <cargo-metadata.json>]

Reads `cargo metadata --filter-platform <triple>` (or a saved copy), follows
the normal dependencies of the package (not dev or build dependencies), and
writes one Markdown file: a table of the crates and, for each crate, the
full text of every licence file it ships (LICENSE*, LICENCE*, COPYING*,
NOTICE*, COPYRIGHT*, UNLICENSE*). A crate that ships no licence file gets
its declared licence expression and authors, and the standard text from
tools/licenses/ at the end. Such a crate under a licence without a
standard text there (for example BSD or ISC, whose notice is the crate's
own copyright line) stops the script with exit code 1.

Only the Python standard library and cargo are used. Exit code 0 means
the file was written.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENCE_FILE = re.compile(
    r"^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)", re.IGNORECASE
)
OPERATORS = {"OR", "AND"}


def licence_ids(expression: str) -> set[str]:
    """The licence identifiers of an SPDX expression (exceptions left out)."""
    ids: set[str] = set()
    tokens = [t for t in re.split(r"[\s()/]+", expression) if t]
    skip = False
    for token in tokens:
        if skip:
            skip = False
        elif token == "WITH":
            skip = True
        elif token not in OPERATORS:
            ids.add(token)
    return ids


def fence(text: str) -> str:
    """A code fence longer than any run of backticks in text."""
    longest = max((len(run) for run in re.findall(r"`+", text)), default=0)
    return "`" * max(3, longest + 1)


def linked_packages(meta: dict, package: str) -> list[dict]:
    """Packages reached from package through normal dependencies, sorted,
    without the workspace members."""
    by_id = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    members = set(meta["workspace_members"])
    start = [i for i in members if by_id[i]["name"] == package]
    if not start:
        raise ValueError(f"{package} is not a workspace member")
    seen: set[str] = set()
    queue = list(start)
    while queue:
        current = queue.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                queue.append(dep["pkg"])
    found = [by_id[i] for i in seen - members]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def licence_files(pkg: dict) -> list[Path]:
    folder = Path(pkg["manifest_path"]).parent
    files = {f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.match(f.name)}
    if pkg.get("license_file"):
        files.add(folder / pkg["license_file"])
    return sorted(files)


def render(meta: dict, package: str, target: str, texts: Path) -> str:
    """The Markdown text of the notices file."""
    crates = linked_packages(meta, package)
    out = [
        "# Third-party licences",
        "",
        f"The {package} program for `{target}` is built with the {len(crates)} crates below.",
        "Each section gives the licence the crate declares and the licence files it ships.",
        "",
        "| Crate | Version | Licence |",
        "|---|---|---|",
    ]
    out += [
        f"| {p['name']} | {p['version']} | {p.get('license') or 'none'} |"
        for p in crates
    ]
    needed: set[str] = set()
    shown: dict[str, str] = {}
    for pkg in crates:
        expression = pkg.get("license") or ""
        out += ["", f"## {pkg['name']} {pkg['version']}", ""]
        out.append(f"Licence: `{expression}`.")
        if pkg.get("authors"):
            out.append(f"Authors: {', '.join(pkg['authors'])}.")
        if pkg.get("repository"):
            out.append(f"Source: <{pkg['repository']}>.")
        files = licence_files(pkg)
        if not files:
            ids = licence_ids(expression)
            missing = sorted(i for i in ids if not (texts / f"{i}.txt").is_file())
            if not ids or missing:
                raise ValueError(
                    f"{pkg['name']} {pkg['version']} ships no licence file and "
                    f"tools/licenses has no standard text for {', '.join(missing) or 'it'}"
                )
            needed |= ids
            out += [
                "",
                "This crate ships no licence file. The copyright belongs to its authors.",
                "The standard licence text is under Standard licence texts below.",
            ]
        for path in files:
            text = path.read_text(encoding="utf-8", errors="replace").rstrip()
            out += ["", f"### {path.name}", ""]
            if text in shown:
                # Many crates ship the same Apache-2.0 text; print it once.
                out.append(f"Same text as {shown[text]} above.")
                continue
            shown[text] = f"{path.name} of {pkg['name']} {pkg['version']}"
            mark = fence(text)
            out += [f"{mark}text", text, mark]
    if needed:
        out += ["", "## Standard licence texts"]
        for licence in sorted(needed):
            text = (texts / f"{licence}.txt").read_text(encoding="utf-8").rstrip()
            mark = fence(text)
            out += ["", f"### {licence}", "", f"{mark}text", text, mark]
    return "\n".join(out) + "\n"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--package", default="rr_game")
    parser.add_argument("--metadata")
    args = parser.parse_args(argv)
    if args.metadata:
        meta = json.loads(Path(args.metadata).read_text(encoding="utf-8"))
    else:
        meta = json.loads(
            subprocess.run(
                [
                    "cargo",
                    "metadata",
                    "--format-version",
                    "1",
                    "--locked",
                    "--filter-platform",
                    args.target,
                ],
                check=True,
                capture_output=True,
                text=True,
                encoding="utf-8",
                cwd=ROOT,
            ).stdout
        )
    try:
        text = render(meta, args.package, args.target, ROOT / "tools" / "licenses")
    except ValueError as e:
        print(f"third-party licences: FAILED ({e})", file=sys.stderr)
        return 1
    out = Path(args.output)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")
    print(f"third-party licences: {out} written")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
