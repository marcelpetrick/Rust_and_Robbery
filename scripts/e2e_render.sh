#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# e2e_render.sh — rendered smoke runs of the built game (E2E-021).
#
# Usage: scripts/e2e_render.sh <game binary> [<output folder>]
#
# Draws real frames and saves one screenshot each of: the tutorial yard,
# every weapon in hand (bow drawn, sword and blackjack mid-swing), the
# main menu, its Controls and About pages and the open journal, plus one picture through a
# real window and four frames of a short --record run. Then checks that each PNG has the render size and is
# not blank (scripts/check_png.py). Also checks that runs told to quit
# within their first frames end cleanly (BUG-003).
# The output folder defaults to target/reports/render. These pictures are
# checks only. The documentation pictures in docs/screenshots have other
# names and poses; the screenshot table in docs/user_manual.md (section 16)
# gives their commands.
#
# Needs a GPU (a software renderer such as Mesa lavapipe is fine). Without
# a display it runs under xvfb-run. Each run is limited to 600 seconds,
# because the software renderer is slow.
# Done: the last line is "e2e_render: all pictures passed" and the exit
# code is 0. The logs of the quit runs are kept in <output folder>/quit.

set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
    echo "usage: $0 <game binary> [<output folder>]" >&2
    exit 2
fi
BIN="$1"
OUT="${2:-target/reports/render}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SAVES="$(mktemp -d)"
trap 'rm -rf "$SAVES"' EXIT
mkdir -p "$OUT"

RUNNER=()
if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
    RUNNER=(xvfb-run -a -s "-screen 0 1600x900x24")
fi

shoot() {
    # shoot <name> <game arguments>...
    local name="$1"
    shift
    echo "e2e_render: $name"
    timeout 600 "${RUNNER[@]}" "$BIN" --save-dir "$SAVES" --screenshot "$OUT/$name.png" "$@"
}

# The middle of the yard, looking at the lit gate past the brazier.
YARD=(--spawn "0,0,-6,180,5")
shoot yard --offscreen "${YARD[@]}"
shoot bow --offscreen "${YARD[@]}" --equip bow --pose draw
shoot sword --offscreen "${YARD[@]}" --equip sword --pose swing
shoot blackjack --offscreen "${YARD[@]}" --equip blackjack --pose swing
shoot menu --offscreen --menu main
# The longest page: every action with its key in two columns.
shoot controls --offscreen --menu controls
shoot about --offscreen --menu about
shoot journal --offscreen --menu journal
# One picture through a real window, so the windowed path is drawn too.
shoot window "${YARD[@]}"
# A short recorded run: --record saves every 30th frame of 150. Frame 150
# is the last frame of the run, so its picture is saved too (BUG-003).
echo "e2e_render: record"
rm -rf "$OUT/record"
timeout 600 "${RUNNER[@]}" "$BIN" --save-dir "$SAVES" --offscreen "${YARD[@]}" \
    --frames 150 --record "$OUT/record" --record-every 30 2>&1 | tee "$OUT/record.log"
if grep -q "Failed to send screenshot" "$OUT/record.log"; then
    echo "e2e_render: the record run lost a picture at exit" >&2
    exit 1
fi
recorded="$(find "$OUT/record" -name 'frame-*.png' -printf '%f\n' | sort | tr '\n' ' ')"
expected="frame-000030.png frame-000060.png frame-000090.png frame-000120.png frame-000150.png "
if [[ "$recorded" != "$expected" ]]; then
    echo "e2e_render: the record run saved [$recorded], expected [$expected]" >&2
    exit 1
fi

# BUG-003 (plan v0.7.0-look D66): a run told to quit soon after the start
# ends with exit 0 within QUIT_LIMIT seconds and prints no
# "quit wait: cap reached" line. Cases: 1, 5 and 30 frames in the yard, and
# a script that quits on frame 2 (the quit the menu and a closed window
# take). The binary runs directly under timeout (offscreen runs need no
# display), so the kill reaches a hung run. Each run gets a fresh save
# folder. RR_QUIT_RUNS and RR_QUIT_LIMIT override the run count per case
# and the limit per run.
QUIT_RUNS="${RR_QUIT_RUNS:-2}"
QUIT_LIMIT="${RR_QUIT_LIMIT:-300}"
QUIT_LOGS="$OUT/quit"
rm -rf "$QUIT_LOGS"
mkdir -p "$QUIT_LOGS"
printf '2 exit\n' >"$SAVES/quit-on-frame-2.txt"

quit_case() {
    # quit_case <case name> <game arguments>...
    local name="$1" run log status
    shift
    for ((run = 1; run <= QUIT_RUNS; run++)); do
        log="$QUIT_LOGS/$name-$run.log"
        echo "e2e_render: quit $name, run $run of $QUIT_RUNS"
        status=0
        timeout -k 10 "$QUIT_LIMIT" "$BIN" --save-dir "$(mktemp -d -p "$SAVES")" \
            --offscreen "${YARD[@]}" "$@" >"$log" 2>&1 || status=$?
        if ((status != 0)); then
            echo "e2e_render: quit $name, run $run: exit $status (124 or 137 means killed after $QUIT_LIMIT s)" >&2
            tail -n 20 "$log" >&2
            return 1
        fi
        if grep -q "quit wait: cap reached" "$log"; then
            grep "quit wait:" "$log" >&2
            echo "e2e_render: quit $name, run $run: the exit wait reached its cap" >&2
            return 1
        fi
        grep "quit wait:" "$log" || true
    done
}

quit_case frames-1 --frames 1
quit_case frames-5 --frames 5
quit_case frames-30 --frames 30
quit_case script-exit --script "$SAVES/quit-on-frame-2.txt"

python3 -I "$HERE/check_png.py" --width 1600 --height 900 \
    "$OUT"/{yard,bow,sword,blackjack,menu,controls,about,journal}.png
python3 -I "$HERE/check_png.py" --width 1600 --height 900 \
    "$OUT"/record/frame-{000060,000090,000120,000150}.png
# A window's size depends on the display's scale factor; only check content.
python3 -I "$HERE/check_png.py" "$OUT/window.png"
echo "e2e_render: all pictures passed"
