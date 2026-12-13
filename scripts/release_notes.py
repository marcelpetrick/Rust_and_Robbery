#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Release notes from the Conventional Commits since the previous version tag.

Usage: python3 -I scripts/release_notes.py <tag> [output.md]

Works with any git object format (this repository uses SHA-256, which
libgit2-based tools such as git-cliff cannot read). Only the standard
library and the git command line are used.
"""

import re
import subprocess
import sys

GROUPS = [
    ("feat", "Features"),
    ("fix", "Bug fixes"),
    ("perf", "Performance"),
    ("refactor", "Refactoring"),
    ("style", "Style"),
    ("revert", "Reverts"),
    ("test", "Tests"),
    ("docs", "Documentation"),
    ("build", "Build"),
    ("ci", "CI"),
    ("chore", "Chores"),
]
# Subjects of another type, or not in the Conventional Commits form.
OTHER = "Other changes"
SUBJECT = re.compile(r"^(?P<type>[a-z]+)(\((?P<scope>[^)]+)\))?!?: (?P<text>.+)$")
VERSION_TAG = re.compile(r"^v\d+\.\d+\.\d+$")


def git(*args):
    return subprocess.run(
        ["git", *args], check=True, capture_output=True, text=True, encoding="utf-8"
    ).stdout


def previous_tag(tag):
    """The newest version tag reachable from tag's parent, or None."""
    tags = git("tag", "--merged", f"{tag}^", "--sort=-version:refname").split()
    return next((t for t in tags if VERSION_TAG.match(t) and t != tag), None)


def notes(tag, subjects):
    names = [name for _, name in GROUPS] + [OTHER]
    groups = {name: [] for name in names}
    kinds = dict(GROUPS)
    for subject in subjects:
        m = SUBJECT.match(subject)
        if not m or m["type"] not in kinds:
            groups[OTHER].append(f"- {subject}")
            continue
        text = m["text"][:1].upper() + m["text"][1:]
        scope = f"**{m['scope']}:** " if m["scope"] else ""
        groups[kinds[m["type"]]].append(f"- {scope}{text}")
    out = [f"## {tag.removeprefix('v')}", ""]
    for name in names:
        if groups[name]:
            out += [f"### {name}", "", *groups[name], ""]
    return "\n".join(out).rstrip() + "\n"


def main(argv):
    if len(argv) not in (2, 3):
        print(__doc__.strip(), file=sys.stderr)
        return 2
    tag = argv[1]
    prev = previous_tag(tag)
    span = f"{prev}..{tag}" if prev else tag
    subjects = git("log", "--no-merges", "--format=%s", span).splitlines()
    text = notes(tag, subjects)
    if len(argv) == 3:
        with open(argv[2], "w", encoding="utf-8") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
