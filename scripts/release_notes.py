#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Release notes from the Conventional Commits since the previous version tag.

Usage: python3 -I scripts/release_notes.py <tag> [output.md] [--ref <commit>]

The notes cover the commits after the previous version tag up to <tag>, or
up to <commit> when --ref is given (a release rehearsal before the tag
exists names the planned tag and --ref HEAD).

Works with any git object format (this repository uses SHA-256, which
libgit2-based tools such as git-cliff cannot read). Only the standard
library and the git command line are used.
"""

import argparse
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


def previous_tag(tag, ref=None):
    """The newest version tag other than tag reachable from the parent of ref
    (default: tag), or None."""
    parent = f"{ref or tag}^"
    has_parent = subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", parent],
        capture_output=True,
        check=False,
    )
    if has_parent.returncode != 0:
        return None
    tags = git("tag", "--merged", parent, "--sort=-version:refname").split()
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
    parser = argparse.ArgumentParser(usage=__doc__.strip().splitlines()[2])
    parser.add_argument("tag")
    parser.add_argument("output", nargs="?")
    parser.add_argument("--ref")
    args = parser.parse_args(argv[1:])
    end = args.ref or args.tag
    prev = previous_tag(args.tag, args.ref)
    span = f"{prev}..{end}" if prev else end
    subjects = git("log", "--no-merges", "--format=%s", span).splitlines()
    text = notes(args.tag, subjects)
    if args.output:
        with open(args.output, "w", encoding="utf-8") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
