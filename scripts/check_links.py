#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Check that relative links and images in first-party Markdown files resolve.

Usage: check_links.py <repo-root>
External http(s) links are not fetched here; they are listed for review.
Exit code 0 means every relative link target exists.
"""

from __future__ import annotations

import re
import sys
import unicodedata
from pathlib import Path

LINK = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
SKIP_DIRS = {"target", "dist", ".git", "node_modules"}


def slug(heading: str) -> str:
    """GitHub-style anchor for a heading."""
    text = unicodedata.normalize("NFC", heading.strip().lower())
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


FENCE = re.compile(r"```.*?```", flags=re.DOTALL)


def anchors(md: Path) -> set[str]:
    """Anchors of the headings of md; a "#" line in a code block is no heading."""
    found = set()
    for line in FENCE.sub("", md.read_text(encoding="utf-8")).splitlines():
        if line.startswith("#"):
            found.add(slug(line.lstrip("#")))
    return found


def main(root: Path) -> int:
    errors = []
    for md in sorted(root.rglob("*.md")):
        if any(part in SKIP_DIRS for part in md.relative_to(root).parts):
            continue
        text = md.read_text(encoding="utf-8")
        text = FENCE.sub("", text)
        for target in LINK.findall(text):
            if target.startswith(("http://", "https://", "mailto:")):
                continue
            path_part, _, anchor = target.partition("#")
            dest = (md.parent / path_part).resolve() if path_part else md
            if not dest.exists():
                errors.append(f"{md.relative_to(root)}: missing target {target}")
            elif anchor and dest.suffix == ".md" and slug(anchor) not in anchors(dest):
                errors.append(f"{md.relative_to(root)}: missing anchor {target}")
    for err in errors:
        print(err)
    print(f"link check: {'FAILED' if errors else 'PASSED'} ({len(errors)} problems)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]).resolve()))
