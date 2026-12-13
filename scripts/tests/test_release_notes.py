# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of release_notes.py: every commit of a release shows in its notes."""

import importlib.util
import unittest
from pathlib import Path


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


release_notes = load("release_notes")


class Notes(unittest.TestCase):
    def test_conventional_types_go_to_their_groups(self):
        text = release_notes.notes(
            "v1.2.3",
            [
                "feat(menu): add a door 🚪",
                "fix: mend the latch",
                "refactor(models): build the tube sweep once",
                "style(scripts): format the scripts",
                "revert: feat(sky): a second moon",
            ],
        )
        self.assertEqual(
            text,
            "## 1.2.3\n\n"
            "### Features\n\n- **menu:** Add a door 🚪\n\n"
            "### Bug fixes\n\n- Mend the latch\n\n"
            "### Refactoring\n\n- **models:** Build the tube sweep once\n\n"
            "### Style\n\n- **scripts:** Format the scripts\n\n"
            "### Reverts\n\n- Feat(sky): a second moon\n",
        )

    def test_no_commit_is_left_out(self):
        text = release_notes.notes(
            "v0.1.0", ["wip(x): odd type", 'Revert "feat: a thing"', "fix: real"]
        )
        self.assertEqual(
            text,
            "## 0.1.0\n\n"
            "### Bug fixes\n\n- Real\n\n"
            "### Other changes\n\n"
            "- wip(x): odd type\n"
            '- Revert "feat: a thing"\n',
        )


if __name__ == "__main__":
    unittest.main()
