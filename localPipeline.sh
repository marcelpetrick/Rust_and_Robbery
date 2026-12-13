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
MARKDOWNLINT_CLI2_VERSION="0.24.2"
YAMLLINT_VERSION="1.38.0"
ACTIONLINT_VERSION="1.7.12"
MERMAID_CLI_VERSION="12.2.0"
RUFF_VERSION="0.17.7"
BLACK_VERSION="26.12.0"
# Branch coverage needs the unstable `-Z coverage-options=branch` flag. The
# coverage stage alone enables it on the pinned stable compiler with
# RUSTC_BOOTSTRAP=1 (see docs/dependencies.md). Shipped builds never use it.

# Files excluded from coverage, each justified in docs/coverage.md.
COVERAGE_EXCLUDE="${COVERAGE_EXCLUDE:-rr_game/src/(main|bootstrap)\\.rs$}"

LINE_MIN="99"
BRANCH_MIN="94" # ratchet floor, see docs/coverage.md; target 99
MUTATION_MIN="80"

TOOLS_DIR="$ROOT/target/tools"
export PATH="$TOOLS_DIR/bin:$PATH"
REPORTS="$ROOT/target/reports"
mkdir -p "$REPORTS"

log() { printf '\n==== %s ====\n' "$*"; }

need_cargo_tool() {
    # need_cargo_tool <crate> <binary> <version>
    local crate="$1" bin="$2" version="$3"
    if "$bin" --version 2>/dev/null | grep -q -- "$version"; then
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
    if ! actionlint -version 2>/dev/null | grep -q "$ACTIONLINT_VERSION"; then
        mkdir -p "$TOOLS_DIR/bin"
        local url="https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz"
        curl -fsSL "$url" | tar -xz -C "$TOOLS_DIR/bin" actionlint
    fi
    command -v shellcheck >/dev/null || { echo "shellcheck is required (apt install shellcheck)"; exit 1; }
    command -v uvx >/dev/null || { echo "uv is required (https://docs.astral.sh/uv/)"; exit 1; }
    command -v npx >/dev/null || { echo "Node.js with npx is required"; exit 1; }
    cargo fetch --locked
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

# True when frames can be drawn here: a display or xvfb-run, and not
# switched off with RR_E2E_RENDER=0 (for machines without any GPU).
can_render() {
    [[ "${RR_E2E_RENDER:-1}" != "0" ]] &&
        { [[ -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ]] || command -v xvfb-run >/dev/null; }
}

stage_e2e() {
    log "e2e: end-to-end journeys through the built game"
    # The journeys (crates/rr_game/tests/e2e_*.rs, plan in
    # docs/testing/e2e-plan.md) start the release binary headless. They sit
    # behind the e2e feature so the per-commit test stage skips them.
    cargo test -p rr_game --release --locked --features e2e --test 'e2e_*'
    python3 -I "$ROOT/scripts/check_png.py" --self-test
    if can_render; then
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
    rm -rf "$work"
    mkdir -p "$frames" "$ROOT/docs/media"
    # Every 6th frame of a 60 frames per second run gives 10 frames per
    # second of game time. The run prints the frame of each lesson change.
    local runner=()
    if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
        runner=(xvfb-run -a -s "-screen 0 1600x900x24")
    fi
    timeout 3600 "${runner[@]}" "$bin" --offscreen --autoplay --save-dir "$work/saves" \
        --record "$frames" --record-every 6 | tee "$work/autoplay.log"
    # Plain assignments, so a missing lesson line stops the stage here.
    local douse sneak bow aim dummy complete last
    douse="$(lesson_frame 5)"
    sneak="$(lesson_frame 6)"
    bow="$(lesson_frame 7)"
    aim="$(lesson_frame 8)"
    dummy="$(lesson_frame 9)"
    complete="$(lesson_frame 10)"
    last="$(find "$frames" -name 'frame-*.png' | sort | tail -n 1 | sed 's/.*frame-0*\([0-9][0-9]*\)\.png/\1/')"
    [[ -n "$last" ]] || { echo "clips: no frames were recorded"; return 1; }
    make_clip douse "$douse" "$sneak" start
    make_clip sneak "$sneak" "$bow" start
    make_clip bow "$aim" "$dummy" start
    make_clip complete "$complete" "$last" end
    rm -rf "$frames"
    ls -l "$ROOT"/docs/media/*.gif
}

# The app frame on which tutorial lesson $1 began, from the autoplay log.
lesson_frame() {
    local frame
    frame="$(sed -n "s/^autoplay: frame \([0-9]*\) | lesson $1 .*/\1/p" "$ROOT/target/clips/autoplay.log")"
    [[ -n "$frame" ]] || { echo "clips: no start frame for lesson $1" >&2; return 1; }
    echo "$frame"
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
    # A busy clip compresses worse: fewer colours until it fits in 3 MB.
    local colours size=0
    for colours in 128 96 64 48; do
        ffmpeg -y -loglevel error -framerate 10 -i "$work/%04d.png" \
            -vf "scale=480:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=$colours:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
            "$gif"
        size="$(stat -c %s "$gif")"
        ((size < 3000000)) && break
    done
    echo "clips: $name.gif has $i frames, $colours colours, $size bytes"
    ((size < 3000000)) || { echo "clips: $name.gif is 3 MB or more"; return 1; }
}

stage_coverage() {
    log "coverage: line >= ${LINE_MIN}% and branch >= ${BRANCH_MIN}%"
    RUSTC_BOOTSTRAP=1 cargo llvm-cov --workspace --branch --locked \
        --ignore-filename-regex "$COVERAGE_EXCLUDE" \
        --json --output-path "$REPORTS/coverage.json"
    RUSTC_BOOTSTRAP=1 cargo llvm-cov report --branch --summary-only \
        --ignore-filename-regex "$COVERAGE_EXCLUDE"
    python3 -I "$ROOT/scripts/quality_gate.py" coverage "$REPORTS/coverage.json" \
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
    uvx "ruff@${RUFF_VERSION}" check scripts
    uvx "black@${BLACK_VERSION}" --check scripts
    python3 -I -B -m unittest discover -s scripts/tests -p "test_*.py"
}

stage_yaml() {
    log "yaml: yamllint"
    uvx "yamllint==${YAMLLINT_VERSION}" --strict .
}

stage_actions() {
    log "actions: actionlint"
    actionlint
}

stage_markdown() {
    log "markdown: markdownlint-cli2 and local links"
    npx --yes "markdownlint-cli2@${MARKDOWNLINT_CLI2_VERSION}"
    python3 -I "$ROOT/scripts/check_links.py" "$ROOT"
}

stage_mermaid() {
    log "mermaid: render every diagram"
    "$ROOT/scripts/render_mermaid.sh" "$MERMAID_CLI_VERSION" "$REPORTS/mermaid"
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
ALL_STAGES=("${DEFAULT_STAGES[@]}" mutants clips)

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
