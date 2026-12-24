#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# e2e_render.sh — rendered smoke runs of the built game (E2E-021).
#
# Usage: scripts/e2e_render.sh <game binary> [<output folder>]
#
# Draws real frames and saves one screenshot each of: the tutorial yard
# (with the default graphics preset, high, and once with each other preset:
# low, medium and ultra), every weapon pose in hand
# (sword at rest, wound up, cutting and thrusting;
# blackjack wound up and striking; bow half and fully drawn), the main
# menu, its Controls, Graphics and About pages and the open journal, plus
# one picture through a real window and four frames of a
# short --record run. Fails when a picture run prints "screenshot hold: cap
# reached" (the picture was taken while shaders were still being built).
# Then checks that each PNG has the render size and is not blank
# (scripts/check_png.py). Also checks that runs told to quit
# within their first frames end cleanly (BUG-003).
# The output folder defaults to target/reports/render. These pictures are
# checks only. The documentation pictures in docs/screenshots have other
# names and poses; the screenshot table in docs/user_manual.md (section 16)
# gives their commands.
#
# Needs a GPU (a software renderer such as Mesa lavapipe is fine). Without
# a display it runs under xvfb-run. Each picture run is limited to 600
# seconds, because the software renderer is slow. The quit runs have their
# own limits: RR_QUIT_RUNS runs per case (default 5), RR_QUIT_LIMIT seconds
# per run (default 120) and RR_QUIT_BUDGET seconds for the whole quit block
# (default 600). A run's limit is longer than its 600-frame exit cap takes
# on Mesa lavapipe (about 80 s), so a wait that does not end prints its
# "quit wait: cap reached" line before the kill. Each quit run prints its
# seconds, and the block prints its total, so a CI log gives the figures.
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

whole_number() {
    # whole_number <setting> <value> <least>: stops unless value >= least.
    if [[ ! "$2" =~ ^(0|[1-9][0-9]*)$ ]] || (("$2" < "$3")); then
        echo "e2e_render: $1 must be a whole number of at least $3 (got $2)" >&2
        exit 2
    fi
}

# The quit block's settings, checked before the first run.
QUIT_RUNS="${RR_QUIT_RUNS:-5}"
QUIT_LIMIT="${RR_QUIT_LIMIT:-120}"
QUIT_BUDGET="${RR_QUIT_BUDGET:-600}"
whole_number RR_QUIT_RUNS "$QUIT_RUNS" 1
whole_number RR_QUIT_LIMIT "$QUIT_LIMIT" 1
whole_number RR_QUIT_BUDGET "$QUIT_BUDGET" 0

RUNNER=()
if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
    RUNNER=(xvfb-run -a -s "-screen 0 1600x900x24")
fi

shoot() {
    # shoot <name> <game arguments>...
    # The run's output goes to the screen and to <name>.log. A picture
    # taken when the screenshot hold reached its cap may lack shaders even
    # when it is not blank, so that line fails the run (WISH-083).
    local name="$1"
    shift
    echo "e2e_render: $name"
    timeout 600 "${RUNNER[@]}" "$BIN" --save-dir "$SAVES" --screenshot "$OUT/$name.png" "$@" 2>&1 |
        tee "$OUT/$name.log"
    if grep -q "^screenshot hold: cap reached" "$OUT/$name.log"; then
        echo "e2e_render: $name: the screenshot hold reached its cap, so the picture may lack shaders" >&2
        exit 1
    fi
}

# The middle of the yard, looking at the lit gate past the brazier.
YARD=(--spawn "0,0,-6,180,5")
shoot yard --offscreen "${YARD[@]}"
# The same view with each other graphics preset (WISH-033).
for quality in low medium ultra; do
    shoot "yard-$quality" --offscreen "${YARD[@]}" --quality "$quality"
done
# Each weapon pose: picture name, weapon, pose.
WEAPON_SHOTS=(
    "sword sword rest"
    "sword-windup sword windup"
    "sword-swing sword swing"
    "sword-thrust sword thrust"
    "blackjack-windup blackjack windup"
    "blackjack-swing blackjack swing"
    "bow-halfdraw bow halfdraw"
    "bow-draw bow draw"
)
WEAPON_PNGS=()
for shot in "${WEAPON_SHOTS[@]}"; do
    read -r name weapon pose <<<"$shot"
    shoot "$name" --offscreen "${YARD[@]}" --equip "$weapon" --pose "$pose"
    WEAPON_PNGS+=("$OUT/$name.png")
done
shoot menu --offscreen --menu main
# The longest page: every action with its key in two columns.
shoot controls --offscreen --menu controls
# The Graphics page with the four presets (WISH-084).
shoot graphics --offscreen --menu graphics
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
# ends with exit 0 within QUIT_LIMIT seconds, and its log holds exactly one
# "quit wait: N uncounted frames" line and no "quit wait: cap reached" line.
# A run without the line did not wait, so the fix is not in place. Cases:
# 1, 5 and 30 frames in the yard, 30 frames with --uncapped (no frame cap:
# its held frames are paced by their own pause, held_frame_wait in cli.rs),
# and a script that quits on frame 2 (the quit the menu and a closed window
# take). The binary runs directly under timeout (offscreen runs need no
# display), so the kill reaches a hung run.
# Each run gets a fresh save folder. The whole block stops with an error
# when it has spent QUIT_BUDGET seconds; it never skips a run silently.
QUIT_LOGS="$OUT/quit"
QUIT_DONE=0
rm -rf "$QUIT_LOGS"
mkdir -p "$QUIT_LOGS"
printf '2 exit\n' >"$SAVES/quit-on-frame-2.txt"

microseconds() {
    # The wall clock in microseconds (the decimal mark depends on the locale).
    echo "${EPOCHREALTIME/[.,]/}"
}

seconds() {
    # seconds <microseconds>: as seconds with one decimal.
    printf '%d.%d' $(($1 / 1000000)) $(($1 % 1000000 / 100000))
}

quit_case() {
    # quit_case <case name> <game arguments>...
    local name="$1" run log status limit left start took waits
    shift
    for ((run = 1; run <= QUIT_RUNS; run++)); do
        left=$((QUIT_BUDGET - ($(microseconds) - QUIT_START) / 1000000))
        if ((left <= 0)); then
            echo "e2e_render: the quit block spent its budget of $QUIT_BUDGET s (RR_QUIT_BUDGET) after $QUIT_DONE runs;" \
                "raise RR_QUIT_BUDGET or lower RR_QUIT_RUNS" >&2
            return 1
        fi
        limit=$((left < QUIT_LIMIT ? left : QUIT_LIMIT))
        log="$QUIT_LOGS/$name-$run.log"
        echo "e2e_render: quit $name, run $run of $QUIT_RUNS"
        status=0
        start="$(microseconds)"
        timeout -k 10 "$limit" "$BIN" --save-dir "$(mktemp -d -p "$SAVES")" \
            --offscreen "${YARD[@]}" "$@" >"$log" 2>&1 || status=$?
        took="$(seconds $(($(microseconds) - start)))"
        QUIT_DONE=$((QUIT_DONE + 1))
        if ((status != 0)); then
            tail -n 20 "$log" >&2
            if ((limit < QUIT_LIMIT && (status == 124 || status == 137))); then
                echo "e2e_render: quit $name, run $run: stopped after $limit s, when the quit block had spent its budget of $QUIT_BUDGET s (RR_QUIT_BUDGET)" >&2
            else
                echo "e2e_render: quit $name, run $run: exit $status after $took s (124 or 137 means killed after $limit s)" >&2
            fi
            return 1
        fi
        if grep -q "quit wait: cap reached" "$log"; then
            grep "quit wait:" "$log" >&2
            echo "e2e_render: quit $name, run $run: the exit wait reached its cap" >&2
            return 1
        fi
        waits="$(grep -cE '^quit wait: [0-9]+ uncounted frames, ' "$log" || true)"
        if ((waits != 1)); then
            grep "quit wait:" "$log" >&2 || true
            echo "e2e_render: quit $name, run $run: $waits \"quit wait: N uncounted frames\" lines, expected 1" >&2
            return 1
        fi
        echo "e2e_render: quit $name, run $run of $QUIT_RUNS: exit 0 in $took s, $(grep -E '^quit wait: ' "$log")"
    done
}

QUIT_START="$(microseconds)"
quit_case frames-1 --frames 1
quit_case frames-5 --frames 5
quit_case frames-30 --frames 30
quit_case uncapped-30 --frames 30 --uncapped
quit_case script-exit --script "$SAVES/quit-on-frame-2.txt"
echo "e2e_render: quit block: $QUIT_DONE runs in $(seconds $(($(microseconds) - QUIT_START))) s (budget $QUIT_BUDGET s)"

python3 -I "$HERE/check_png.py" --width 1600 --height 900 \
    "$OUT"/{yard,yard-low,yard-medium,yard-ultra,menu,controls,graphics,about,journal}.png "${WEAPON_PNGS[@]}"
python3 -I "$HERE/check_png.py" --width 1600 --height 900 \
    "$OUT"/record/frame-{000060,000090,000120,000150}.png
# A window's size depends on the display's scale factor; only check content.
python3 -I "$HERE/check_png.py" "$OUT/window.png"
echo "e2e_render: all pictures passed"
