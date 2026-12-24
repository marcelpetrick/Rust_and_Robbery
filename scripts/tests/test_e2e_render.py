# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of e2e_render.sh, run with a stub game: the BUG-003 quit block,
the yard pictures of the graphics presets (WISH-033) and the Graphics page
(WISH-084)."""

import importlib.util
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "e2e_render.sh"

# The stub stands in for the game: a screenshot or record run copies a
# picture that passes check_png.py; a quit run prints what STUB_QUIT says.
STUB = r"""#!/usr/bin/env bash
set -euo pipefail
if [[ -n "${STUB_LOG:-}" ]]; then
    echo "$*" >>"$STUB_LOG"
fi
shot="" record=""
while (($#)); do
    case "$1" in
    --screenshot) shot="$2"; shift ;;
    --record) record="$2"; shift ;;
    esac
    shift
done
if [[ -n "$shot" ]]; then
    if [[ -n "${STUB_HOLD_CAP:-}" && "$shot" == */"$STUB_HOLD_CAP" ]]; then
        echo "screenshot hold: cap reached, 2 pipelines waiting, 600 frames" >&2
    else
        echo "screenshot hold: 2 frames" >&2
    fi
    if [[ -n "${STUB_BLANK:-}" && "$shot" == */"$STUB_BLANK" ]]; then
        cp "$STUB_BLANK_PNG" "$shot"
    else
        cp "$STUB_PNG" "$shot"
    fi
    exit 0
fi
if [[ -n "$record" ]]; then
    mkdir -p "$record"
    for frame in 30 60 90 120 150; do
        cp "$STUB_PNG" "$record/$(printf 'frame-%06d.png' "$frame")"
    done
    exit 0
fi
line="quit wait: 3 uncounted frames, 0.05 s"
case "$STUB_QUIT" in
one) echo "$line" >&2 ;;
none) ;;
two) echo "$line" >&2; echo "$line" >&2 ;;
cap) echo "quit wait: cap reached, 1 pipelines waiting, 0 pictures pending, 600 uncounted frames, 10.00 s" >&2 ;;
fail) echo "$line" >&2; exit 1 ;;
slow) sleep 20; echo "$line" >&2 ;;
tick) sleep 0.5; echo "$line" >&2 ;;
esac
"""


def load_check_png():
    path = ROOT / "scripts" / "check_png.py"
    spec = importlib.util.spec_from_file_location("check_png", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class QuitBlock(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        tmp = Path(cls.tmp.name)
        row = (bytes(range(256)) * 19)[: 1600 * 3]
        png = tmp / "picture.png"
        png.write_bytes(load_check_png().encode(1600, 900, row * 900))
        cls.blank = tmp / "blank.png"
        cls.blank.write_bytes(load_check_png().encode(1600, 900, bytes(1600 * 3 * 900)))
        cls.stub = tmp / "game"
        cls.stub.write_text(STUB, encoding="utf-8")
        cls.stub.chmod(0o755)
        cls.png = png

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def run_block(self, quit_mode, **env):
        """Runs the script with the stub. One run per case unless env sets
        RR_QUIT_RUNS; a setting given as None keeps its default."""
        out = tempfile.mkdtemp(dir=self.tmp.name)
        full = {k: v for k, v in os.environ.items() if not k.startswith("RR_QUIT_")}
        # A display, so the script calls the stub directly, not xvfb-run.
        full.update(
            DISPLAY=":stub",
            STUB_PNG=str(self.png),
            STUB_BLANK_PNG=str(self.blank),
            STUB_QUIT=quit_mode,
        )
        settings = {"RR_QUIT_RUNS": "1", **env}
        full.update({k: v for k, v in settings.items() if v is not None})
        return subprocess.run(
            ["bash", str(SCRIPT), str(self.stub), out],
            capture_output=True,
            text=True,
            encoding="utf-8",
            env=full,
            timeout=300,
            check=False,
        )

    def assert_fails(self, done, message):
        self.assertNotEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn(message, done.stderr)
        self.assertNotIn("all pictures passed", done.stdout)

    def test_one_wait_line_per_run_passes_and_prints_the_times(self):
        done = self.run_block("one", RR_QUIT_RUNS="2")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(
            done.stdout.splitlines()[-1], "e2e_render: all pictures passed"
        )
        runs = re.findall(
            r"^e2e_render: quit (\S+), run (\d) of 2: exit 0 in \d+\.\d s, "
            r"quit wait: 3 uncounted frames, 0\.05 s$",
            done.stdout,
            re.MULTILINE,
        )
        self.assertEqual(
            runs,
            [
                (name, run)
                for name in (
                    "frames-1",
                    "frames-5",
                    "frames-30",
                    "uncapped-30",
                    "script-exit",
                )
                for run in ("1", "2")
            ],
        )
        self.assertRegex(
            done.stdout,
            r"(?m)^e2e_render: quit block: 10 runs in \d+\.\d s \(budget 600 s\)$",
        )

    def test_one_quit_case_runs_uncapped(self):
        # The exit wait of an uncapped run is paced by its own pause
        # (cli.rs held_frame_wait), so the block runs it as a case of its own.
        log = Path(tempfile.mkdtemp(dir=self.tmp.name)) / "calls.txt"
        done = self.run_block("one", STUB_LOG=str(log))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        calls = log.read_text(encoding="utf-8").splitlines()
        uncapped = [c for c in calls if "--uncapped" in c]
        self.assertEqual(len(uncapped), 1, calls)
        self.assertTrue(
            uncapped[0].endswith(
                "--offscreen --spawn 0,0,-6,180,5 --frames 30 --uncapped"
            ),
            uncapped[0],
        )
        self.assertIn("e2e_render: quit uncapped-30, run 1 of 1\n", done.stdout)

    def test_a_run_without_the_wait_line_fails(self):
        self.assert_fails(
            self.run_block("none"),
            'quit frames-1, run 1: 0 "quit wait: N uncounted frames" lines, expected 1',
        )

    def test_a_run_with_two_wait_lines_fails(self):
        self.assert_fails(
            self.run_block("two"),
            'quit frames-1, run 1: 2 "quit wait: N uncounted frames" lines, expected 1',
        )

    def test_a_run_that_reached_the_cap_fails(self):
        self.assert_fails(
            self.run_block("cap"), "quit frames-1, run 1: the exit wait reached its cap"
        )

    def test_a_run_that_exits_with_an_error_fails(self):
        # With the default settings: 5 runs per case, and 120 s per run, more
        # than the 600-frame cap takes on Mesa.
        done = self.run_block("fail", RR_QUIT_RUNS=None)
        self.assertIn("e2e_render: quit frames-1, run 1 of 5\n", done.stdout)
        self.assert_fails(done, "quit frames-1, run 1: exit 1 after ")
        self.assertRegex(
            done.stderr,
            r"(?m)^e2e_render: quit frames-1, run 1: exit 1 after \d+\.\d s "
            r"\(124 or 137 means killed after 120 s\)$",
        )

    def test_a_spent_budget_fails_before_the_next_run(self):
        self.assert_fails(
            self.run_block("one", RR_QUIT_BUDGET="0"),
            "the quit block spent its budget of 0 s (RR_QUIT_BUDGET) after 0 runs",
        )

    def test_a_run_is_stopped_when_the_budget_runs_out(self):
        done = self.run_block("slow", RR_QUIT_BUDGET="1")
        self.assert_fails(
            done,
            "quit frames-1, run 1: stopped after 1 s, "
            "when the quit block had spent its budget of 1 s (RR_QUIT_BUDGET)",
        )

    def test_the_budget_is_for_the_whole_block_not_for_each_case(self):
        # Each run takes 0.5 s; a budget of 1 s holds two runs. A budget
        # per case would pass every case.
        done = self.run_block("tick", RR_QUIT_BUDGET="1")
        self.assert_fails(
            done,
            "the quit block spent its budget of 1 s (RR_QUIT_BUDGET) after 2 runs",
        )
        passed = re.findall(
            r"(?m)^e2e_render: quit (\S+), run 1 of 1: exit 0 ", done.stdout
        )
        self.assertEqual(passed, ["frames-1", "frames-5"])

    def test_the_yard_is_shot_and_checked_with_every_preset(self):
        log = Path(tempfile.mkdtemp(dir=self.tmp.name)) / "calls.txt"
        done = self.run_block("one", STUB_LOG=str(log))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        calls = log.read_text(encoding="utf-8").splitlines()
        for quality in ("low", "medium", "ultra"):
            with self.subTest(quality=quality):
                shots = [c for c in calls if f"/yard-{quality}.png " in c]
                self.assertEqual(len(shots), 1, calls)
                self.assertIn(f"--quality {quality}", shots[0])
                self.assertIn("--offscreen --spawn 0,0,-6,180,5", shots[0])
                self.assertIn(f"e2e_render: yard-{quality}\n", done.stdout)
        # The default picture keeps the default preset.
        default = [c for c in calls if "/yard.png " in c]
        self.assertEqual(len(default), 1, calls)
        self.assertNotIn("--quality", default[0])
        # A blank picture of any preset fails the run.
        for quality in ("low", "medium", "ultra"):
            with self.subTest(blank=quality):
                done = self.run_block("one", STUB_BLANK=f"yard-{quality}.png")
                self.assertNotEqual(done.returncode, 0, done.stdout)
                self.assertIn(f"yard-{quality}.png", done.stdout + done.stderr)
                self.assertNotIn("all pictures passed", done.stdout)

    def test_the_graphics_page_is_shot_and_checked(self):
        # WISH-084: the Graphics page is drawn and passes the picture check.
        log = Path(tempfile.mkdtemp(dir=self.tmp.name)) / "calls.txt"
        done = self.run_block("one", STUB_LOG=str(log))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        calls = log.read_text(encoding="utf-8").splitlines()
        shots = [c for c in calls if "/graphics.png " in c]
        self.assertEqual(len(shots), 1, calls)
        self.assertTrue(shots[0].endswith(" --offscreen --menu graphics"), shots[0])
        self.assertIn("e2e_render: graphics\n", done.stdout)
        done = self.run_block("one", STUB_BLANK="graphics.png")
        self.assertNotEqual(done.returncode, 0, done.stdout)
        self.assertIn("graphics.png", done.stdout + done.stderr)
        self.assertNotIn("all pictures passed", done.stdout)

    def test_a_picture_taken_at_the_hold_cap_fails(self):
        # A picture not blank but taken while pipelines still waited fails.
        for name in ("yard", "yard-low", "menu"):
            with self.subTest(name=name):
                done = self.run_block("one", STUB_HOLD_CAP=f"{name}.png")
                self.assert_fails(
                    done,
                    f"e2e_render: {name}: the screenshot hold reached its cap, "
                    "so the picture may lack shaders",
                )
                self.assertIn(f"e2e_render: {name}\n", done.stdout)
        # Each shot's hold line is shown in the output.
        done = self.run_block("one")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("screenshot hold: 2 frames", done.stdout)

    def test_a_setting_that_is_not_a_whole_number_fails(self):
        for name, least, value in (
            ("RR_QUIT_RUNS", 1, "2.5"),
            ("RR_QUIT_LIMIT", 1, "0"),
            ("RR_QUIT_BUDGET", 0, "-1"),
            ("RR_QUIT_BUDGET", 0, "08"),
        ):
            with self.subTest(name=name, value=value):
                done = self.run_block("one", **{name: value})
                self.assert_fails(
                    done,
                    f"{name} must be a whole number of at least {least} (got {value})",
                )
                # Checked before the first picture run.
                self.assertNotIn("e2e_render: yard", done.stdout)


if __name__ == "__main__":
    unittest.main()
