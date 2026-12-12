#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# e2e_render.sh — rendered smoke runs of the built game (E2E-021).
#
# Usage: scripts/e2e_render.sh <game binary> [<output folder>]
#
# Draws real frames and saves one screenshot each of: the tutorial yard
# (with the default graphics preset, high, and once with each other preset:
# low, medium and ultra), every weapon in hand (bow drawn, sword and
# blackjack mid-swing) and the main menu, plus one picture through a real
# window and three frames of a short --record run. Then checks that each
# PNG has the render size and is not blank (scripts/check_png.py).
# The output folder defaults to target/reports/render. To refresh the
# pictures in the documentation, pass docs/media and review the result.
#
# Needs a GPU (a software renderer such as Mesa lavapipe is fine). Without
# a display it runs under xvfb-run. Each run is limited to 600 seconds,
# because the software renderer is slow.
# Done: the last line is "e2e_render: all pictures passed" and the exit
# code is 0.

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
# The same view with each other graphics preset (WISH-033).
for quality in low medium ultra; do
    shoot "yard-$quality" --offscreen "${YARD[@]}" --quality "$quality"
done
shoot bow --offscreen "${YARD[@]}" --equip bow --pose draw
shoot sword --offscreen "${YARD[@]}" --equip sword --pose swing
shoot blackjack --offscreen "${YARD[@]}" --equip blackjack --pose swing
shoot menu --offscreen --menu main
# One picture through a real window, so the windowed path is drawn too.
shoot window "${YARD[@]}"
# A short recorded run: --record saves every 30th frame of 150.
echo "e2e_render: record"
rm -rf "$OUT/record"
timeout 600 "${RUNNER[@]}" "$BIN" --save-dir "$SAVES" --offscreen "${YARD[@]}" \
    --frames 150 --record "$OUT/record" --record-every 30

python3 -I "$HERE/check_png.py" --width 1600 --height 900 \
    "$OUT"/{yard,yard-low,yard-medium,yard-ultra,bow,sword,blackjack,menu}.png
python3 -I "$HERE/check_png.py" --width 1600 --height 900 \
    "$OUT"/record/frame-{000060,000090,000120}.png
# A window's size depends on the display's scale factor; only check content.
python3 -I "$HERE/check_png.py" "$OUT/window.png"
echo "e2e_render: all pictures passed"
