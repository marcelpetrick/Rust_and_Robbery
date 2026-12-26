# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of play_pictures.sh (WISH-082), run with a stub game, and of the
picture list in docs/media/scripts."""

import importlib.util
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from typing import ClassVar

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "play_pictures.sh"
LIST = ROOT / "docs" / "media" / "scripts" / "pictures.txt"

# The stub stands in for the game. It writes its arguments and the script it
# was given to STUB_LOG, prints the line of the report step with STUB_SHOW,
# saves the frame of --record-every (a picture that passes check_png.py)
# and ends with STUB_EXIT. STUB_CUT=1 prints the line of an autoplay run
# stopped by --frames.
STUB = r"""#!/usr/bin/env bash
set -euo pipefail
frames="" record="" every="" script="" saves=""
for arg in "$@"; do printf '%s\n' "$arg" >>"$STUB_LOG"; done
echo "--" >>"$STUB_LOG"
while (($#)); do
    case "$1" in
    --frames) frames="$2"; shift ;;
    --record) record="$2"; shift ;;
    --record-every) every="$2"; shift ;;
    --script) script="$2"; shift ;;
    --save-dir) saves="$2"; shift ;;
    esac
    shift
done
[[ -d "$saves" ]] || { echo "stub: no save folder" >&2; exit 9; }
[[ -z "$(ls -A "$saves")" ]] || { echo "stub: the save folder is not fresh" >&2; exit 9; }
touch "$saves/quicksave.ron"
cat "$script" >>"$STUB_LOG"
echo "==" >>"$STUB_LOG"
echo "Rust & Robbery 0.0.0 (stub)"
report="$(sed -n 's/^\([0-9]*\) report$/\1/p' "$script")"
echo "script: frame $report | $STUB_SHOW"
if [[ "${STUB_CUT:-0}" == 1 ]]; then
    echo "autoplay: FAILED | stopped by --frames after $frames frames"
fi
if [[ "${STUB_PICTURE:-1}" == 1 && "$every" -le "$frames" ]]; then
    mkdir -p "$record"
    cp "$STUB_PNG" "$record/$(printf 'frame-%06d.png' "$every")"
fi
exit "${STUB_EXIT:-0}"
"""


def load_check_png():
    path = ROOT / "scripts" / "check_png.py"
    spec = importlib.util.spec_from_file_location("check_png", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def readme_problems(readme, names):
    """What breaks the WISH-082 rule in the README: every listed gameplay
    picture is shown somewhere in it, in a table or not, at least eight of
    them, and at most one other picture from docs/screenshots."""
    # An embedded picture or its small copy; a plain link shows nothing.
    shots = re.findall(
        r"!\[[^\]]*\]\(docs/screenshots/(?:small/)?([^)/\s]+)\.(?:png|jpg)\)", readme
    )
    play = [s for s in shots if s.startswith("play-")]
    other = list(dict.fromkeys(s for s in shots if not s.startswith("play-")))
    problems = [f"{n} is not in the README" for n in names if n not in play]
    if len(set(play)) < 8:
        problems.append(f"{len(set(play))} gameplay pictures, not at least 8")
    if len(other) > 1:
        problems.append(f"more than one other picture: {other}")
    return problems


def list_rows(text):
    """The rows of a picture list: (name, frame, shows, options)."""
    rows = []
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        name, frame, shows, options = (cell.strip() for cell in line.split("|"))
        rows.append((name, frame, shows, options))
    return rows


class StubRuns(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        tmp = Path(cls.tmp.name)
        row = (bytes(range(256)) * 19)[: 1600 * 3]
        cls.png = tmp / "picture.png"
        cls.png.write_bytes(load_check_png().encode(1600, 900, row * 900))
        cls.stub = tmp / "game"
        cls.stub.write_text(STUB, encoding="utf-8")
        cls.stub.chmod(0o755)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def scenes(self, rows, scripts):
        """A picture list with its scripts in a folder whose name has a
        space and accents; returns the list file."""
        folder = Path(tempfile.mkdtemp(dir=self.tmp.name)) / "Bilder für ö"
        folder.mkdir()
        (folder / "pictures.txt").write_text(
            "# name | frame | shows | options\n\n" + "".join(r + "\n" for r in rows),
            encoding="utf-8",
        )
        for name, text in scripts.items():
            (folder / f"{name}.txt").write_text(text, encoding="utf-8")
        return folder / "pictures.txt"

    def run_script(self, pictures, *names, **env):
        out = Path(tempfile.mkdtemp(dir=self.tmp.name)) / "Ausgabe ä"
        log = out.parent / "stub.log"
        if env.pop("OLD", "0") == "1":
            out.mkdir()
            (out / "play-one.png").write_bytes(b"old one")
            (out / "play-two.png").write_bytes(b"old two")
        full = {k: v for k, v in os.environ.items() if not k.startswith("RR_PICTURE")}
        # A display, so the script calls the stub directly, not xvfb-run.
        full.update(
            DISPLAY=":stub",
            STUB_PNG=str(self.png),
            STUB_LOG=str(log),
            STUB_SHOW="screen game | phase playing",
            RR_PICTURE_LIST=str(pictures),
        )
        full.update(env)
        done = subprocess.run(
            ["bash", str(SCRIPT), str(self.stub), str(out), *names],
            capture_output=True,
            text=True,
            encoding="utf-8",
            env=full,
            timeout=120,
            check=False,
        )
        calls = log.read_text(encoding="utf-8") if log.exists() else ""
        return done, out, calls

    def assert_fails(self, done, message):
        self.assertNotEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn(message, done.stderr)
        self.assertNotIn("pictures taken", done.stdout)

    TWO = (
        "play-one | 40 | phase playing | --mission mansion --spawn 1,0,2,90,5",
        "play-two | 7 | screen game | --equip bow",
    )
    SCRIPTS: ClassVar[dict[str, str]] = {
        "play-one": "# Walk.\n10 hold forward\n40 release forward\n90 press attack\n",
        "play-two": "\ufeff5 hold crouch\n",
    }

    def test_each_row_gives_its_picture_from_a_fresh_run(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        done, out, calls = self.run_script(
            pictures, RR_PICTURE_OPTIONS="  --quality   high "
        )
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(
            done.stdout.splitlines()[-1], "play_pictures: 2 pictures taken"
        )
        self.assertEqual((out / "play-one.png").read_bytes(), self.png.read_bytes())
        self.assertEqual(
            sorted(p.name for p in out.iterdir()), ["play-one.png", "play-two.png"]
        )
        runs = [run for run in calls.split("==\n") if run]
        self.assertEqual(len(runs), 2)
        first_args, first_script = runs[0].split("--\n", 1)
        args = first_args.splitlines()
        self.assertEqual(args[:2], ["--offscreen", "--save-dir"])
        self.assertEqual(args[3], "--script")
        self.assertEqual(
            args[5:],
            [
                "--frames",
                "41",
                "--record",
                args[8],
                "--record-every",
                "40",
                "--mission",
                "mansion",
                "--spawn",
                "1,0,2,90,5",
                "--quality",
                "high",
            ],
        )
        # The scene's steps in frame order, the report on the picture frame
        # after the steps of that frame; comments and the byte order mark gone.
        self.assertEqual(
            first_script.splitlines(),
            ["10 hold forward", "40 release forward", "40 report", "90 press attack"],
        )
        second_args, second_script = runs[1].split("--\n", 1)
        # Each run has its own fresh save folder.
        self.assertNotEqual(second_args.splitlines()[2], args[2])
        self.assertEqual(second_script.splitlines(), ["5 hold crouch", "7 report"])

    def test_the_pictures_hide_the_overlay_at_ultra_by_default(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        done, _, calls = self.run_script(pictures, "play-two")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        args = calls.split("--\n", 1)[0].splitlines()
        # The row's options first, then the defaults, which win over a row.
        self.assertEqual(
            args[-5:], ["--equip", "bow", "--no-hud", "--quality", "ultra"]
        )
        # An empty setting drops the defaults: the HUD shows, the preset is
        # the game's own.
        done, _, calls = self.run_script(pictures, "play-two", RR_PICTURE_OPTIONS="")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        args = calls.split("--\n", 1)[0].splitlines()
        self.assertEqual(args[-2:], ["--equip", "bow"])
        self.assertNotIn("--no-hud", args)
        self.assertNotIn("--quality", args)

    def test_named_rows_run_alone_and_an_unknown_name_fails(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        done, out, calls = self.run_script(pictures, "play-two")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(
            done.stdout.splitlines()[-1], "play_pictures: 1 pictures taken"
        )
        self.assertEqual([p.name for p in out.iterdir()], ["play-two.png"])
        self.assertEqual(calls.count("==\n"), 1)
        done, _, calls = self.run_script(pictures, "play-two", "play-three")
        self.assert_fails(done, "play_pictures: no row play-three in ")
        self.assertEqual(done.returncode, 2)
        self.assertEqual(calls, "")

    def test_a_report_that_does_not_show_the_event_fails(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        done, out, _ = self.run_script(pictures, STUB_SHOW="screen game | phase dead")
        self.assert_fails(
            done,
            "play_pictures: play-one: the report of frame 40 does not show "
            '"phase playing"',
        )
        self.assertIn("script: frame 40 | screen game | phase dead", done.stderr)
        self.assertFalse((out / "play-one.png").exists())

    def test_a_row_needs_every_shown_text_as_a_whole_field(self):
        rows = [
            'play-one | 40 | phase playing; bark "Grüße, Kätzchen 🐈‍⬛" | --equip bow'
        ]
        pictures = self.scenes(rows, {"play-one": "10 hold crouch\n"})
        shown = (
            'screen game | phase playing | notice none | bark "Grüße, Kätzchen 🐈‍⬛"'
        )
        done, out, _ = self.run_script(pictures, STUB_SHOW=shown)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertTrue((out / "play-one.png").is_file())
        for show, missing in (
            ("screen game | phase playing | bark none", 'bark "Grüße, Kätzchen 🐈‍⬛"'),
            (
                'screen game | phase dead | bark "Grüße, Kätzchen 🐈‍⬛"',
                "phase playing",
            ),
            # A text is a whole field: "phase play" is not "phase playing".
            (
                'screen game | phase playing | bark "Grüße, Kätzchen 🐈‍⬛ Miau"',
                "bark ",
            ),
        ):
            with self.subTest(show=show):
                done, out, _ = self.run_script(pictures, STUB_SHOW=show)
                self.assert_fails(done, f'does not show "{missing}')
                self.assertFalse(out.exists())
        rows = ["play-one | 40 | notice none | --equip bow"]
        pictures = self.scenes(rows, {"play-one": "10 hold crouch\n"})
        done, _, _ = self.run_script(
            pictures, STUB_SHOW="screen game | menu notice none"
        )
        self.assert_fails(done, 'does not show "notice none"')

    def test_a_failure_leaves_the_output_folder_as_it_was(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        old = {"play-one.png": b"old one", "play-two.png": b"old two"}
        # Row one passes, row two does not show its text.
        done, out, _ = self.run_script(pictures, STUB_SHOW="phase playing", OLD="1")
        self.assert_fails(
            done,
            'play_pictures: play-two: the report of frame 7 does not show "screen game"',
        )
        self.assertEqual({p.name: p.read_bytes() for p in out.iterdir()}, old)

    def test_a_bad_picture_fails_and_replaces_nothing(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        small = Path(self.tmp.name) / "small.png"
        small.write_bytes(load_check_png().encode(16, 9, bytes(range(48)) * 9))
        done, out, _ = self.run_script(pictures, STUB_PNG=str(small), OLD="1")
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertNotIn("pictures taken", done.stdout)
        self.assertEqual(
            {p.name: p.read_bytes() for p in out.iterdir()},
            {"play-one.png": b"old one", "play-two.png": b"old two"},
        )

    def test_a_run_that_fails_stops_the_script(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        done, _, _ = self.run_script(pictures, STUB_EXIT="1", STUB_CUT="1")
        self.assert_fails(done, "play_pictures: play-one: the game ended with exit 1")

    def test_an_autoplay_run_may_end_on_its_frame_limit_only(self):
        rows = ["play-bot | 30 | mission tutorial | --autoplay"]
        pictures = self.scenes(rows, {"play-bot": "# Menus only.\n"})
        show = {"STUB_SHOW": "screen game | mission tutorial"}
        done, out, calls = self.run_script(
            pictures, STUB_EXIT="1", STUB_CUT="1", **show
        )
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertTrue((out / "play-bot.png").is_file())
        self.assertIn("\n--autoplay\n", calls)
        done, _, _ = self.run_script(pictures, STUB_EXIT="1", STUB_CUT="0", **show)
        self.assert_fails(done, "play_pictures: play-bot: the game ended with exit 1")
        done, _, _ = self.run_script(pictures, STUB_EXIT="2", STUB_CUT="1", **show)
        self.assert_fails(done, "play_pictures: play-bot: the game ended with exit 2")

    def test_a_missing_frame_fails(self):
        pictures = self.scenes(self.TWO, self.SCRIPTS)
        done, _, _ = self.run_script(pictures, STUB_PICTURE="0")
        self.assert_fails(done, "play_pictures: play-one: frame 40 was not recorded")

    def test_a_bad_list_fails_before_the_first_run(self):
        frame = "frame must be a whole number of at least 1"
        for row, scripts, message in (
            ("play-a | 0 | x | --autoplay", {"play-a": ""}, f"{frame} (got 0)"),
            ("play-a | 08 | x | --autoplay", {"play-a": ""}, f"{frame} (got 08)"),
            ("play-a | 9 | x | --autoplay", {}, "play-a: no input script "),
            ("Play A | 9 | x | --autoplay", {}, 'bad picture name "Play A"'),
            (
                "play-a | 9 |  | --autoplay",
                {"play-a": ""},
                "play-a: the shown text is empty",
            ),
            ("play-a | 9 | x", {"play-a": ""}, "expected 4 cells"),
            (
                "play-a | 9 | x;  ;y | --autoplay",
                {"play-a": ""},
                "play-a: a shown text is empty",
            ),
            (
                "play-a | 9 | x; | --autoplay",
                {"play-a": ""},
                "play-a: a shown text is empty",
            ),
        ):
            with self.subTest(row=row):
                pictures = self.scenes([row], scripts)
                done, _, calls = self.run_script(pictures)
                self.assert_fails(done, message)
                self.assertEqual(done.returncode, 2)
                self.assertEqual(calls, "")

    def test_usage(self):
        done = subprocess.run(
            ["bash", str(SCRIPT)], capture_output=True, text=True, check=False
        )
        self.assertEqual(done.returncode, 2)
        self.assertIn("usage: ", done.stderr)


class PictureList(unittest.TestCase):
    """The committed list: the twelve scenes of WISH-082, each with a script."""

    def test_the_twelve_scenes_of_wish_082_are_listed(self):
        rows = list_rows(LIST.read_text(encoding="utf-8"))
        self.assertEqual(
            [r[0] for r in rows],
            [
                "play-shadow",
                "play-spotted",
                "play-knockout",
                "play-bow",
                "play-candle",
                "play-kitchen",
                "play-mansion",
                "play-hall",
                "play-brazier",
                "play-quay",
                "play-gate",
                "play-duel",
            ],
        )
        step = re.compile(
            r"^\d+ (press|hold|release) [a-z0-9-]+$|^\d+ menu (up|down|confirm|back)$"
        )
        for name, frame, shows, options in rows:
            with self.subTest(name=name):
                self.assertRegex(frame, r"^[1-9][0-9]*$")
                self.assertTrue(shows)
                # Real play: no held pose; the script sets frames and records.
                for flag in ("--pose", "--frames", "--record", "--script"):
                    self.assertNotIn(flag, options.split())
                text = (LIST.parent / f"{name}.txt").read_text(encoding="utf-8")
                self.assertTrue(
                    text.startswith("# SPDX-License-Identifier: GPL-3.0-or-later\n")
                )
                for line in text.splitlines():
                    if line.strip() and not line.startswith("#"):
                        self.assertRegex(line, step)

    def test_the_docs_name_only_listed_play_pictures(self):
        names = {r[0] for r in list_rows(LIST.read_text(encoding="utf-8"))}
        for rel in ("README.md", "docs/user_manual.md"):
            text = (ROOT / rel).read_text(encoding="utf-8")
            for shot in re.findall(r"screenshots/(play-[a-z0-9-]+)\.png", text):
                with self.subTest(doc=rel, picture=shot):
                    self.assertIn(shot, names)

    def test_the_readme_shows_every_scene_and_at_most_one_other_picture(self):
        names = [r[0] for r in list_rows(LIST.read_text(encoding="utf-8"))]
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertEqual(readme_problems(readme, names), [])

    def test_the_readme_rule_finds_each_break(self):
        names = [f"play-{n}" for n in "abcdefgh"]
        cells = [f"| ![{n}](docs/screenshots/{n}.png) |" for n in names]
        free = [f"![{n}](docs/screenshots/{n}.png)" for n in names]
        menu = "| ![Menü 🍺](docs/screenshots/main-menu.png) |"
        hero = "![Hero](docs/screenshots/mansion.png)"
        clip = "![Clip](docs/media/bow.gif)"
        self.assertEqual(readme_problems("\n".join([*cells, menu, clip]), names), [])
        # A gameplay picture counts wherever it stands, in a table or not.
        self.assertEqual(readme_problems("\n".join([hero, *free]), names), [])
        self.assertEqual(readme_problems("\n".join([*free[:4], *cells[4:]]), names), [])
        # A small copy counts, a plain link does not.
        small = [
            f"[![{n}](docs/screenshots/small/{n}.jpg)](docs/screenshots/{n}.png)"
            for n in names
        ]
        self.assertEqual(readme_problems("\n".join(small), names), [])
        links = [f"[{n}](docs/screenshots/{n}.png)" for n in names]
        self.assertEqual(len(readme_problems("\n".join(links), names)), 9)
        # The same other picture twice is one other picture.
        self.assertEqual(readme_problems("\n".join([*cells, menu, menu]), names), [])
        self.assertEqual(
            readme_problems("\n".join([*cells[1:], menu]), names),
            ["play-a is not in the README", "7 gameplay pictures, not at least 8"],
        )
        self.assertEqual(
            readme_problems("\n".join([hero, *cells, menu]), names),
            ["more than one other picture: ['mansion', 'main-menu']"],
        )
        self.assertEqual(
            readme_problems(f"{hero}\n{clip}", names),
            [f"{n} is not in the README" for n in names]
            + ["0 gameplay pictures, not at least 8"],
        )


class PipelineStage(unittest.TestCase):
    """The pictures stage of localPipeline.sh runs on request only."""

    def stages(self, name):
        text = (ROOT / "localPipeline.sh").read_text(encoding="utf-8")
        m = re.search(rf"^{name}=\((.*)\)$", text, re.MULTILINE)
        self.assertIsNotNone(m, name)
        return m[1].split()

    def test_pictures_is_a_stage_on_request_only(self):
        self.assertNotIn("pictures", self.stages("DEFAULT_STAGES"))
        self.assertEqual(
            self.stages("ALL_STAGES"),
            ['"${DEFAULT_STAGES[@]}"', "mutants", "clips", "pictures"],
        )

    def test_the_stage_builds_and_writes_into_the_screenshots(self):
        text = (ROOT / "localPipeline.sh").read_text(encoding="utf-8")
        body = text.split("stage_pictures() {\n", 1)[1].split("\n}\n", 1)[0]
        steps = [
            s.strip()
            for s in body.splitlines()
            if not s.strip().startswith(("#", "log "))
        ]
        self.assertEqual(
            steps,
            [
                "cargo build -p rr_game --release --locked",
                (
                    '"$ROOT/scripts/play_pictures.sh"'
                    ' "$ROOT/target/release/rust_and_robbery"'
                    ' "$ROOT/docs/screenshots"'
                ),
                "small_pictures",
            ],
        )
        self.assertIn("#                  pictures (", text)


if __name__ == "__main__":
    unittest.main()
