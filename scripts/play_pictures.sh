#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# play_pictures.sh — gameplay pictures for the README from real play (WISH-082).
#
# Usage: scripts/play_pictures.sh <game binary> [<output folder>] [<name>...]
#
# Each row of the picture list (docs/media/scripts/pictures.txt) is one
# picture. Its input script, <name>.txt next to the list, plays the scene;
# an --autoplay row lets the scripted player play and the script only adds
# the report. For each row the game runs offscreen with a fresh save
# folder, records only the picture frame and stops one frame later (a run
# told to quit plays no more script steps, so the report of the picture
# frame needs that frame). The report line of the picture frame must show
# every text of the row, each as a whole field (for example the guard's bark,
# the notice of a knock-out or "bark none"); a run whose report differs fails.
# The list chooses texts that differ when the scene goes another way; what no
# field of the report shows is left to the headless test and to a look at the
# picture. The texts of a row are separated by ";", so a text holds no ";".
# The pictures are collected in a work folder and checked by check_png.py.
# Only when every row and that check have passed are they copied to
# <output folder>/<name>.png; a failure leaves the output folder as it was.
# With names, only those rows run.
#
# Settings:
#   RR_PICTURE_OPTIONS  game options for every run, split at spaces; they
#                       come after the row's options, so they win over a
#                       row. Unset, they are "--no-hud --quality ultra":
#                       clean pictures at the best preset. Set it to
#                       replace them, for example "--quality high"; set it
#                       empty for pictures with the HUD at the game's
#                       default preset.
#   RR_PICTURE_LIST     another picture list (tests)
#
# The output folder defaults to target/pictures. Needs a GPU, as the clips
# stage does; without a display it runs under xvfb-run. Each run is limited
# to 900 seconds.
# Done: the last line is "play_pictures: N pictures taken" and the exit code
# is 0. A bad list stops with exit 2 before the first run.

set -euo pipefail

usage() {
    echo "usage: $0 <game binary> [<output folder>] [<name>...]" >&2
    exit 2
}

(($# >= 1)) || usage
BIN="$1"
OUT="${2:-target/pictures}"
shift $(($# >= 2 ? 2 : 1))
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LIST="${RR_PICTURE_LIST:-$HERE/../docs/media/scripts/pictures.txt}"
SCENES="$(dirname "$LIST")"
read -r -a EXTRA <<<"${RR_PICTURE_OPTIONS---no-hud --quality ultra}"

bad_list() {
    echo "play_pictures: $LIST: $*" >&2
    exit 2
}

trim() {
    local text="$1"
    text="${text#"${text%%[![:space:]]*}"}"
    printf '%s' "${text%"${text##*[![:space:]]}"}"
}

# The rows of the list, checked before the first run: name, frame, the texts
# the report of the frame shows (separated by ";"), the game options.
NAMES=() FRAMES=() SHOWS=() OPTIONS=()
while IFS= read -r line || [[ -n "$line" ]]; do
    [[ -z "${line//[[:space:]]/}" || "$(trim "$line")" == "#"* ]] && continue
    IFS='|' read -r -a cells <<<"$line|"
    ((${#cells[@]} == 4)) || bad_list "expected 4 cells (name | frame | shows | options) in: $line"
    name="$(trim "${cells[0]}")"
    frame="$(trim "${cells[1]}")"
    shows="$(trim "${cells[2]}")"
    [[ "$name" =~ ^play-[a-z0-9-]+$ ]] || bad_list "bad picture name \"$name\" (expected play-<words>)"
    [[ "$frame" =~ ^[1-9][0-9]*$ ]] || bad_list "$name: frame must be a whole number of at least 1 (got $frame)"
    [[ -n "$shows" ]] || bad_list "$name: the shown text is empty"
    IFS=';' read -r -a parts <<<"$shows;"
    for part in "${parts[@]}"; do
        [[ -n "$(trim "$part")" ]] || bad_list "$name: a shown text is empty in: $shows"
    done
    [[ -f "$SCENES/$name.txt" ]] || bad_list "$name: no input script $SCENES/$name.txt"
    NAMES+=("$name") FRAMES+=("$frame") SHOWS+=("$shows") OPTIONS+=("$(trim "${cells[3]}")")
done <"$LIST"

# The rows to run: all, or the named ones.
PICK=()
if (($# == 0)); then
    PICK=("${!NAMES[@]}")
fi
for wanted in "$@"; do
    found=""
    for i in "${!NAMES[@]}"; do
        [[ "${NAMES[$i]}" == "$wanted" ]] && found="$i"
    done
    if [[ -z "$found" ]]; then
        echo "play_pictures: no row $wanted in $LIST" >&2
        exit 2
    fi
    PICK+=("$found")
done

RUNNER=()
if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
    RUNNER=(xvfb-run -a -s "-screen 0 1600x900x24")
fi
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/pictures"

fail() {
    echo "play_pictures: $*" >&2
    exit 1
}

# shoot <row index>: one run, one picture in $WORK/pictures.
shoot() {
    local i="$1" name frame shows run status picture report last part
    name="${NAMES[$i]}" frame="${FRAMES[$i]}" shows="${SHOWS[$i]}"
    last=$((frame + 1))
    local -a options
    read -r -a options <<<"${OPTIONS[$i]}"
    run="$WORK/$name"
    mkdir -p "$run/saves"
    # The scene's steps and a report on the picture frame, in frame order;
    # the report comes after the steps of its own frame.
    {
        sed -e '1s/^\xEF\xBB\xBF//' -e '/^[[:space:]]*#/d' -e '/^[[:space:]]*$/d' "$SCENES/$name.txt"
        echo "$frame report"
    } | sort -s -n -k1,1 >"$run/script.txt"
    echo "play_pictures: $name (frame $frame)"
    status=0
    timeout 900 "${RUNNER[@]}" "$BIN" --offscreen --save-dir "$run/saves" --script "$run/script.txt" \
        --frames "$last" --record "$run/frames" --record-every "$frame" \
        "${options[@]}" "${EXTRA[@]}" >"$run/game.log" 2>&1 || status=$?
    # An autoplay run that is still playing ends on its frame limit with 1.
    if ((status == 1)) && [[ " ${options[*]} " == *" --autoplay "* ]] &&
        grep -qxF "autoplay: FAILED | stopped by --frames after $last frames" "$run/game.log"; then
        status=0
    fi
    if ((status != 0)); then
        tail -n 20 "$run/game.log" >&2
        fail "$name: the game ended with exit $status"
    fi
    report="$(grep "^script: frame $frame | " "$run/game.log" || true)"
    local -a texts
    IFS=';' read -r -a texts <<<"$shows"
    for part in "${texts[@]}"; do
        part="$(trim "$part")"
        # A whole field: " | <text> | " inside " | <report> | ".
        if [[ " | $report | " != *" | $part | "* ]]; then
            echo "${report:-no report line}" >&2
            fail "$name: the report of frame $frame does not show \"$part\""
        fi
    done
    picture="$run/frames/$(printf 'frame-%06d.png' "$frame")"
    [[ -f "$picture" ]] || fail "$name: frame $frame was not recorded"
    cp -f "$picture" "$WORK/pictures/$name.png"
    echo "play_pictures: $name: $report"
}

for i in "${PICK[@]}"; do
    shoot "$i"
done
taken=()
for i in "${PICK[@]}"; do
    taken+=("$WORK/pictures/${NAMES[$i]}.png")
done
python3 -I "$HERE/check_png.py" --width 1600 --height 900 "${taken[@]}" ||
    fail "a picture failed the check; the output folder is unchanged"
mkdir -p "$OUT"
cp -f "${taken[@]}" "$OUT/"
echo "play_pictures: ${#PICK[@]} pictures taken"
