#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# localPipeline.sh — the one verification entry point for Rust & Robbery.
# CI runs this same script, so a local pass predicts the CI result.
#
# Usage:
#   ./localPipeline.sh            run the default stages in order
#   ./localPipeline.sh <stage>... run only the named stages
#
# Default stages: tools fmt clippy test doc build e2e coverage
#                 shell python yaml actions markdown mermaid audit deny
# On request only: mutants (informational, owner decision 2026-12-10)
#                  clips (GIF clips for the docs; needs a GPU and ffmpeg)
#                  pictures (gameplay pictures for the docs; needs a GPU)
#
# The script stops with a nonzero exit code at the first failure.
# Done: the last line printed is "PIPELINE PASSED".

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

# ---- Pinned tool versions (update deliberately, see docs/dependencies.md) ----
CARGO_LLVM_COV_VERSION="0.9.4"
CARGO_MUTANTS_VERSION="27.1.0"
CARGO_AUDIT_VERSION="0.23.0"
CARGO_DENY_VERSION="0.22.3"
ACTIONLINT_VERSION="1.7.12"
# From actionlint_1.7.12_checksums.txt of the same GitHub release.
ACTIONLINT_SHA256="8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8"
# The Node.js tools (markdownlint-cli2, mermaid-cli, puppeteer) are locked in
# tools/node/package-lock.json, the Python tools (Ruff, Black, yamllint) with
# hashes in tools/python/requirements.txt, and the SBOM validators with
# hashes in tools/sbom/requirements.txt. The tools stage installs exactly
# those trees under target/tools.
# Branch coverage needs the unstable `-Z coverage-options=branch` flag. The
# coverage stage alone enables it on the pinned stable compiler with
# RUSTC_BOOTSTRAP=1 (see docs/dependencies.md). Shipped builds never use it.

# Files excluded from coverage, each justified in docs/coverage.md. A fixed
# value: a wider exclusion needs a row in that table and a commit here.
readonly COVERAGE_EXCLUDE='rr_game/src/(main|bootstrap)\.rs$'

LINE_MIN="99"
BRANCH_MIN="99" # floor reached in the WISH-079 step, see docs/coverage.md
MUTATION_MIN="80"

TOOLS_DIR="$ROOT/target/tools"
export PATH="$TOOLS_DIR/bin:$PATH"
NODE_DIR="$TOOLS_DIR/node"
PYTHON_DIR="$TOOLS_DIR/python"
# Download caches and the browser of mermaid-cli stay under target/tools.
export UV_CACHE_DIR="${UV_CACHE_DIR:-$TOOLS_DIR/uv-cache}"
export npm_config_cache="${npm_config_cache:-$TOOLS_DIR/npm-cache}"
export PUPPETEER_CACHE_DIR="$TOOLS_DIR/puppeteer"
REPORTS="$ROOT/target/reports"
mkdir -p "$REPORTS"

log() { printf '\n==== %s ====\n' "$*"; }

need_cargo_tool() {
    # need_cargo_tool <crate> <binary> <version>
    local crate="$1" bin="$2" version="$3"
    # A here-string, not a pipe: grep -q may close the pipe early, and
    # pipefail would then report the writer's SIGPIPE as a missing tool.
    if grep -q -- "$version" <<<"$("$bin" --version 2>/dev/null)"; then
        return 0
    fi
    cargo install --locked --root "$TOOLS_DIR" "$crate" --version "$version"
}

stage_tools() {
    log "tools: install pinned toolchain and tools"
    rustup show active-toolchain
    rustup component add rustfmt clippy llvm-tools-preview
    need_cargo_tool cargo-llvm-cov cargo-llvm-cov "$CARGO_LLVM_COV_VERSION"
    need_cargo_tool cargo-mutants cargo-mutants "$CARGO_MUTANTS_VERSION"
    need_cargo_tool cargo-audit cargo-audit "$CARGO_AUDIT_VERSION"
    need_cargo_tool cargo-deny cargo-deny "$CARGO_DENY_VERSION"
    if ! grep -q -- "$ACTIONLINT_VERSION" <<<"$(actionlint -version 2>/dev/null)"; then
        install_actionlint
    fi
    command -v shellcheck >/dev/null || { echo "shellcheck is required (apt install shellcheck)"; exit 1; }
    command -v uv >/dev/null || { echo "uv is required (https://docs.astral.sh/uv/)"; exit 1; }
    command -v npm >/dev/null || { echo "Node.js with npm is required"; exit 1; }
    install_node_tools
    install_python_lock "$ROOT/tools/python/requirements.txt" "$PYTHON_DIR"
    # The python stage tests the SBOM validators; release_assets.sh uses the
    # same folder.
    install_python_lock "$ROOT/tools/sbom/requirements.txt" "$TOOLS_DIR/sbom"
    cargo fetch --locked
}

# Downloads actionlint and unpacks it only when its SHA-256 matches the pin.
install_actionlint() {
    local name="actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz"
    local work="$TOOLS_DIR/download"
    rm -rf "$work"
    mkdir -p "$work" "$TOOLS_DIR/bin"
    curl -fsSL -o "$work/$name" \
        "https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/$name"
    printf '%s  %s\n' "$ACTIONLINT_SHA256" "$name" >"$work/SHA256SUMS"
    (cd "$work" && sha256sum -c SHA256SUMS) || { echo "tools: actionlint checksum mismatch"; return 1; }
    tar -xzf "$work/$name" -C "$TOOLS_DIR/bin" actionlint
    rm -rf "$work"
}

# True when the browser of puppeteer can be started, not only its folder.
browser_ready() {
    local shell
    for shell in "$PUPPETEER_CACHE_DIR"/chrome-headless-shell/*/*/chrome-headless-shell; do
        if [ -x "$shell" ]; then
            return 0
        fi
    done
    return 1
}

# Installs the locked Node.js tree. Install scripts stay off; the one that
# is needed, the browser download of puppeteer for mermaid-cli, runs by name.
install_node_tools() {
    local lock="$ROOT/tools/node/package-lock.json"
    if cmp -s "$lock" "$NODE_DIR/.installed-lock" && browser_ready; then
        return 0
    fi
    # The browser folder goes too: a trimmed CI cache leaves it without the
    # program, and the installer refuses to fill such a folder.
    rm -rf "$NODE_DIR" "$PUPPETEER_CACHE_DIR"
    mkdir -p "$NODE_DIR"
    cp "$ROOT/tools/node/package.json" "$lock" "$NODE_DIR/"
    npm ci --prefix "$NODE_DIR" --ignore-scripts --no-audit --no-fund
    (cd "$NODE_DIR/node_modules/puppeteer" && node install.mjs)
    # The installer ends with 0 also when the download failed.
    if ! browser_ready; then
        echo "tools: the browser of puppeteer is missing in $PUPPETEER_CACHE_DIR" >&2
        return 1
    fi
    cp "$lock" "$NODE_DIR/.installed-lock"
}

# install_python_lock <lock> <folder>: installs a hashed Python lock into a
# virtual environment, unless that folder already holds this lock.
install_python_lock() {
    local lock="$1" dir="$2"
    if cmp -s "$lock" "$dir/.installed-lock"; then
        return 0
    fi
    rm -rf "$dir"
    uv venv --quiet "$dir"
    uv pip sync --quiet --python "$dir/bin/python" --require-hashes "$lock"
    cp "$lock" "$dir/.installed-lock"
}

stage_fmt() {
    log "fmt: rustfmt check"
    cargo fmt --all -- --check
}

stage_clippy() {
    log "clippy: lints, warnings are errors"
    # --all-features also lints the end-to-end tests behind the e2e feature.
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
}

stage_test() {
    log "test: unit, integration and doc tests"
    cargo test --workspace --locked
}

stage_doc() {
    log "doc: rustdoc, warnings are errors"
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
}

stage_build() {
    log "build: release binary"
    cargo build --workspace --release --locked
}

# True when frames can be drawn here: a display or xvfb-run.
can_render() {
    [[ -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ]] || command -v xvfb-run >/dev/null
}

# Whether the e2e stage draws frames. RR_E2E_RENDER unset: when it can.
# RR_E2E_RENDER=0: never (machines without any GPU). RR_E2E_RENDER=1: always,
# and the stage fails when it cannot (CI sets this).
render_wanted() {
    case "${RR_E2E_RENDER:-}" in
    0) return 1 ;;
    1) can_render || { echo "e2e: RR_E2E_RENDER=1 needs a display or xvfb-run" >&2; exit 1; } ;;
    "") can_render ;;
    *)
        echo "e2e: RR_E2E_RENDER must be unset, 0 or 1 (got ${RR_E2E_RENDER})" >&2
        exit 1
        ;;
    esac
}

stage_e2e() {
    log "e2e: end-to-end journeys through the built game"
    # Decided first, so a run that must render fails before the long build.
    local render=0
    if render_wanted; then render=1; fi
    # The journeys (crates/rr_game/tests/e2e_*.rs, plan in
    # docs/testing/e2e-plan.md) start the release binary headless. They sit
    # behind the e2e feature so the per-commit test stage skips them.
    cargo test -p rr_game --release --locked --features e2e --test 'e2e_*'
    python3 -I "$ROOT/scripts/check_png.py" --self-test
    if ((render)); then
        log "e2e: rendered smoke runs (screenshots checked for blank frames)"
        "$ROOT/scripts/e2e_render.sh" "$ROOT/target/release/rust_and_robbery" "$REPORTS/render"
    else
        echo "e2e: SKIP rendered smoke runs (no display, no xvfb-run, or RR_E2E_RENDER=0)"
    fi
}

stage_clips() {
    log "clips: GIF clips of the scripted tutorial run into docs/media"
    command -v ffmpeg >/dev/null || { echo "clips: ffmpeg is required"; return 1; }
    cargo build -p rr_game --release --locked
    local bin="$ROOT/target/release/rust_and_robbery"
    local work="$ROOT/target/clips"
    local frames="$work/frames"
    # The clips of single scenes, checked before the long run starts.
    local -a scenes
    mapfile -t scenes < <(grep -v '^#' "$ROOT/docs/media/scripts/clips.txt" | tr -d ' ')
    local row picture
    for row in "${scenes[@]}"; do
        picture="$(cut -d '|' -f 2 <<<"$row")"
        [[ -n "$(scene_options "$picture")" ]] || { echo "clips: no row $picture in pictures.txt" >&2; return 1; }
    done
    rm -rf "$work"
    mkdir -p "$frames" "$ROOT/docs/media"
    # Every 6th frame of a 60 frames per second run gives 10 frames per
    # second of game time. The run prints the frame of each lesson change.
    local runner=()
    if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
        runner=(xvfb-run -a -s "-screen 0 1600x900x24")
    fi
    # Clean clips at the best preset; RR_CLIP_OPTIONS replaces both options.
    local -a options
    read -r -a options <<<"${RR_CLIP_OPTIONS---no-hud --quality ultra}"
    timeout 3600 "${runner[@]}" "$bin" --offscreen --autoplay --save-dir "$work/saves" \
        --record "$frames" --record-every 6 "${options[@]}" | tee "$work/autoplay.log"
    # Plain assignments, so a missing lesson line stops the stage here.
    local sneak bow aim dummy complete last
    sneak="$(lesson_frame 6)"
    bow="$(lesson_frame 7)"
    aim="$(lesson_frame 8)"
    dummy="$(lesson_frame 9)"
    complete="$(lesson_frame 10)"
    last="$(find "$frames" -name 'frame-*.png' | sort | tail -n 1 | sed 's/.*frame-0*\([0-9][0-9]*\)\.png/\1/')"
    [[ -n "$last" ]] || { echo "clips: no frames were recorded"; return 1; }
    make_clip sneak "$sneak" "$bow" start
    make_clip bow "$aim" "$dummy" start
    make_clip complete "$complete" "$last" end
    local name first end
    for row in "${scenes[@]}"; do
        IFS='|' read -r name picture first end <<<"$row"
        scene_clip "$name" "$picture" "$first" "$end"
    done
    rm -rf "$frames"
    ls -l "$ROOT"/docs/media/*.gif
}

stage_pictures() {
    log "pictures: gameplay pictures of the scripted scenes into docs/screenshots"
    cargo build -p rr_game --release --locked
    # The scenes, frames and spawns are listed in docs/media/scripts/pictures.txt.
    "$ROOT/scripts/play_pictures.sh" "$ROOT/target/release/rust_and_robbery" "$ROOT/docs/screenshots"
    small_pictures
}

# Small copies for the README, so the page loads fast; each links to its
# full picture. 960 pixels are twice the width of a table column on GitHub.
small_pictures() {
    command -v ffmpeg >/dev/null || { echo "pictures: ffmpeg is required for the small copies" >&2; return 1; }
    local small="$ROOT/docs/screenshots/small" picture
    rm -rf "$small"
    mkdir -p "$small"
    for picture in "$ROOT"/docs/screenshots/play-*.png "$ROOT/docs/screenshots/main-menu.png"; do
        ffmpeg -y -loglevel error -i "$picture" -vf "scale=960:-1:flags=lanczos" -q:v 3 \
            "$small/$(basename "$picture" .png).jpg"
    done
    du -sh "$small"
}

# The app frame on which tutorial lesson $1 began, from the autoplay log.
lesson_frame() {
    local frame
    frame="$(sed -n "s/^autoplay: frame \([0-9]*\) | lesson $1 .*/\1/p" "$ROOT/target/clips/autoplay.log")"
    [[ -n "$frame" ]] || { echo "clips: no start frame for lesson $1" >&2; return 1; }
    echo "$frame"
}

# scene_options <picture>: the game options of a row of the picture list.
scene_options() {
    sed -n "s/^$1  *|.*|\([^|]*\)$/\1/p" "$ROOT/docs/media/scripts/pictures.txt"
}

# scene_clip <clip> <picture> <first frame> <end frame>: a clip of one scene
# of the picture list. It uses the names runner, bin, work, frames and
# options of stage_clips.
scene_clip() {
    local name="$1" picture="$2" first="$3" end="$4"
    local -a scene
    read -r -a scene <<<"$(scene_options "$picture")"
    rm -rf "$frames"
    mkdir -p "$frames"
    { cat "$ROOT/docs/media/scripts/$picture.txt"; echo "$end report"; } >"$work/$name.txt"
    timeout 900 "${runner[@]}" "$bin" --offscreen --save-dir "$work/saves-$name" \
        --script "$work/$name.txt" --frames "$((end + 1))" "${scene[@]}" \
        --record "$frames" --record-every 6 "${options[@]}" >"$work/$name.log" 2>&1
    grep "^script: frame $end | .* phase playing " "$work/$name.log" ||
        { echo "clips: $name: the scene is not playing on frame $end" >&2; return 1; }
    make_clip "$name" "$first" "$end" start
}

# make_clip <name> <first frame> <end frame> <start|end>: at most 10 s of
# the recorded frames in the range (its start or its end), 480 px wide at
# 10 frames per second, under 3 MB (fewer colours when needed).
make_clip() {
    local name="$1" first="$2" end="$3" keep="$4"
    local work="$ROOT/target/clips/$name"
    local max=600
    if ((end - first > max)); then
        if [[ "$keep" == end ]]; then first=$((end - max)); else end=$((first + max)); fi
    fi
    rm -rf "$work"
    mkdir -p "$work"
    local i=0 f
    for ((f = first + (6 - first % 6) % 6; f < end; f += 6)); do
        local src
        src="$ROOT/target/clips/frames/$(printf 'frame-%06d.png' "$f")"
        [[ -f "$src" ]] || continue
        ln -s "$src" "$work/$(printf '%04d.png' "$i")"
        i=$((i + 1))
    done
    ((i > 0)) || { echo "clips: no frames for $name ($first..$end)"; return 1; }
    local gif="$ROOT/docs/media/$name.gif"
    # A busy clip compresses worse: fewer colours, then a narrower picture,
    # until it fits in 3 MB.
    local step colours width size=0
    for step in 128:480 96:480 64:480 64:440 48:440; do
        colours="${step%:*}"
        width="${step#*:}"
        ffmpeg -y -loglevel error -framerate 10 -i "$work/%04d.png" \
            -vf "scale=$width:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=$colours:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
            "$gif"
        size="$(stat -c %s "$gif")"
        ((size < 3000000)) && break
    done
    echo "clips: $name.gif has $i frames, $colours colours, $width pixels wide, $size bytes"
    ((size < 3000000)) || { echo "clips: $name.gif is 3 MB or more"; return 1; }
}

stage_coverage() {
    log "coverage: line >= ${LINE_MIN}% and branch >= ${BRANCH_MIN}%"
    RUSTC_BOOTSTRAP=1 cargo llvm-cov --workspace --branch --locked \
        --ignore-filename-regex "$COVERAGE_EXCLUDE" \
        --json --output-path "$REPORTS/coverage.json"
    RUSTC_BOOTSTRAP=1 cargo llvm-cov report --branch \
        --ignore-filename-regex "$COVERAGE_EXCLUDE" \
        --lcov --output-path "$REPORTS/coverage.lcov"
    RUSTC_BOOTSTRAP=1 cargo llvm-cov report --branch --summary-only \
        --ignore-filename-regex "$COVERAGE_EXCLUDE"
    # The gate and the badges use production code only: it drops the
    # #[cfg(test)] items and test-only files (docs/coverage.md, Scope).
    python3 -I "$ROOT/scripts/quality_gate.py" coverage "$REPORTS/coverage.json" \
        --lcov "$REPORTS/coverage.lcov" --root "$ROOT" \
        --uncovered "$REPORTS/uncovered.txt" \
        --line-min "$LINE_MIN" --branch-min "$BRANCH_MIN" --badge-dir "$REPORTS/badges"
}

stage_mutants() {
    log "mutants: mutation score >= ${MUTATION_MIN}%"
    # cargo-mutants exits nonzero when mutants survive; the gate below decides.
    cargo mutants --workspace --no-shuffle --output "$REPORTS" || true
    python3 -I "$ROOT/scripts/quality_gate.py" mutants "$REPORTS/mutants.out/outcomes.json" \
        --min "$MUTATION_MIN" --badge-dir "$REPORTS/badges"
}

stage_shell() {
    log "shell: shellcheck"
    shellcheck localPipeline.sh scripts/*.sh
}

stage_python() {
    log "python: Ruff lint, Black format check and the script tests"
    "$PYTHON_DIR/bin/ruff" check scripts
    "$PYTHON_DIR/bin/black" --check scripts
    python3 -I -B -m unittest discover -s scripts/tests -p "test_*.py"
}

stage_yaml() {
    log "yaml: yamllint"
    "$PYTHON_DIR/bin/yamllint" --strict .
}

stage_actions() {
    log "actions: actionlint"
    actionlint
}

stage_markdown() {
    log "markdown: markdownlint-cli2 and local links"
    "$NODE_DIR/node_modules/.bin/markdownlint-cli2"
    python3 -I "$ROOT/scripts/check_links.py" "$ROOT"
}

stage_mermaid() {
    log "mermaid: render every diagram"
    "$ROOT/scripts/render_mermaid.sh" "$NODE_DIR/node_modules/.bin/mmdc" "$REPORTS/mermaid"
}

stage_audit() {
    log "audit: RustSec advisories"
    # Narrow exceptions are listed with reasons in docs/maintenance-deferrals.md.
    cargo audit --deny warnings
}

stage_deny() {
    log "deny: licenses, bans, sources, advisories"
    cargo deny --locked check
}

DEFAULT_STAGES=(tools fmt clippy test doc build e2e coverage shell python yaml actions markdown mermaid audit deny)
ALL_STAGES=("${DEFAULT_STAGES[@]}" mutants clips pictures)

if [[ $# -eq 0 ]]; then
    set -- "${DEFAULT_STAGES[@]}"
fi

for stage in "$@"; do
    if [[ " ${ALL_STAGES[*]} " != *" ${stage} "* ]]; then
        echo "Unknown stage: ${stage}. Known: ${ALL_STAGES[*]}" >&2
        exit 2
    fi
    "stage_${stage}"
done

log "PIPELINE PASSED"
