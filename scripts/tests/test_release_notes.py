# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of release_notes.py: every commit of a release shows in its notes."""

import importlib.util
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock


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


GIT_ENV = {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "Test",
    "GIT_AUTHOR_EMAIL": "test@example.invalid",
    "GIT_COMMITTER_NAME": "Test",
    "GIT_COMMITTER_EMAIL": "test@example.invalid",
}


class Span(unittest.TestCase):
    """previous_tag and main in a small SHA-256 repository."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        env = mock.patch.dict(os.environ, GIT_ENV)
        env.start()
        self.addCleanup(env.stop)
        old = os.getcwd()
        os.chdir(tmp.name)
        self.addCleanup(os.chdir, old)
        self.dir = Path(tmp.name)
        self.git("init", "-q", "--object-format=sha256", "-b", "main")
        for subject, tag in (
            ("feat: one", "v0.1.0"),
            ("fix: two", "v0.2.0"),
            ("docs: three", "pre-rc/x"),
            ("feat: four", "v0.3.0"),
            ("feat: five", None),
        ):
            self.git(
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                subject,
            )
            if tag:
                self.git("tag", tag)

    def git(self, *args):
        subprocess.run(["git", *args], check=True, capture_output=True)

    def test_previous_tag_is_the_newest_older_version_tag(self):
        self.assertEqual(release_notes.previous_tag("v0.3.0"), "v0.2.0")
        self.assertEqual(release_notes.previous_tag("v0.2.0"), "v0.1.0")
        self.assertIsNone(release_notes.previous_tag("v0.1.0"))

    def test_notes_span_the_commits_since_the_previous_tag(self):
        out = self.dir / "notes.md"
        self.assertEqual(
            release_notes.main(["release_notes.py", "v0.3.0", str(out)]), 0
        )
        self.assertEqual(
            out.read_text(encoding="utf-8"),
            "## 0.3.0\n\n### Features\n\n- Four\n\n### Documentation\n\n- Three\n",
        )

    def test_rehearsal_notes_end_at_a_commit(self):
        self.assertEqual(
            release_notes.previous_tag("v0.4.0-rehearsal", "HEAD"), "v0.3.0"
        )
        stdout = io.StringIO()
        with mock.patch("sys.stdout", stdout):
            code = release_notes.main(
                ["release_notes.py", "v0.4.0-rehearsal", "--ref", "HEAD"]
            )
        self.assertEqual(code, 0)
        self.assertEqual(
            stdout.getvalue(), "## 0.4.0-rehearsal\n\n### Features\n\n- Five\n"
        )


if __name__ == "__main__":
    unittest.main()
