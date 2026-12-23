# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of check_links.py: links and anchors in Markdown files."""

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


check_links = load("check_links")


def check(files):
    """Exit code and output of the link check on a tree of Markdown files."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, text in files.items():
            (root / name).write_text(text, encoding="utf-8")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = check_links.main(root)
        return code, out.getvalue()


class Anchors(unittest.TestCase):
    def test_a_comment_in_a_code_block_is_not_a_heading(self):
        code, out = check(
            {
                "a.md": "```bash\n# build the game\ncargo build\n```\n\n[build](#build-the-game)\n"
            }
        )
        self.assertEqual(code, 1)
        self.assertIn("a.md: missing anchor #build-the-game", out)

    def test_headings_with_accents_resolve_across_files(self):
        code, out = check(
            {
                "a.md": "# Start\n\nSee [the café](b.md#über-das-café).\n",
                "b.md": "## Über das Café\n",
            }
        )
        self.assertEqual((code, out), (0, "link check: PASSED (0 problems)\n"))

    def test_missing_file(self):
        code, out = check({"a.md": "[x](gone.md)\n"})
        self.assertEqual(code, 1)
        self.assertIn("a.md: missing target gone.md", out)


if __name__ == "__main__":
    unittest.main()
