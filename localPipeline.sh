#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# localPipeline.sh — the one verification entry point for Rust & Robbery.
# CI runs this same script, so a local pass predicts the CI result.
#
# Usage:
#   ./localPipeline.sh            run every stage in order
#   ./localPipeline.sh <stage>... run only the named stages
#
# Stages: tools fmt clippy test doc build e2e coverage mutants
#         shell yaml actions markdown mermaid audit deny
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
# Branch coverage needs the unstable `-Z coverage-options=branch` flag. The
# coverage stage alone enables it on the pinned stable compiler with
# RUSTC_BOOTSTRAP=1 (see docs/dependencies.md). Shipped builds never use it.

# Files excluded from coverage, each justified in docs/coverage.md.
COVERAGE_EXCLUDE="${COVERAGE_EXCLUDE:-rr_game/src/(main|bootstrap)\\.rs$}"

LINE_MIN="99"
BRANCH_MIN="92" # ratchet floor, see docs/coverage.md; target 99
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
    cargo clippy --workspace --all-targets --locked -- -D warnings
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

stage_e2e() {
    log "e2e: the scripted player finishes the tutorial in the built game"
    local bin="$ROOT/target/release/rust_and_robbery"
    local saves="$ROOT/target/e2e-saves"
    cargo build -p rr_game --release --locked
    rm -rf "$saves"
    # Headless: the real game without window or GPU. The run prints one
    # result line and exits 0 only when the mission is complete.
    local result
    if ! result="$("$bin" --headless --autoplay --save-dir "$saves")"; then
        echo "$result"
        echo "e2e: the headless autoplay run failed"
        return 1
    fi
    echo "$result"
    grep -q '^autoplay: mission complete' <<<"$result"
    # Rendered runs need a GPU (a software one is fine). CI has one; a
    # sandbox or a remote shell often has not. Set RR_E2E_RENDER=1 to force.
    if [[ -n "${CI:-}" || "${RR_E2E_RENDER:-0}" == "1" ]]; then
        log "e2e: rendered runs (frame limit and a screenshot; autoplay is proven headless above)"
        local runner=()
        if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
            runner=(xvfb-run -a -s "-screen 0 1280x720x24")
        fi
        # A software renderer is slow, so the rendered runs are short and
        # bounded: a full autoplay at a few frames per second takes hours.
        timeout 600 "${runner[@]}" "$bin" --frames 120
        timeout 600 "${runner[@]}" "$bin" --save-dir "$saves" --screenshot "$REPORTS/e2e-tutorial.png"
        test -s "$REPORTS/e2e-tutorial.png"
    else
        echo "e2e: rendered runs SKIPPED (set RR_E2E_RENDER=1 where a GPU is available)"
    fi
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
    cargo audit --deny warnings --ignore RUSTSEC-2026-0192
}

stage_deny() {
    log "deny: licenses, bans, sources, advisories"
    cargo deny --locked check
}

ALL_STAGES=(tools fmt clippy test doc build e2e coverage mutants shell yaml actions markdown mermaid audit deny)

if [[ $# -eq 0 ]]; then
    set -- "${ALL_STAGES[@]}"
fi

for stage in "$@"; do
    if ! declare -F "stage_${stage}" >/dev/null; then
        echo "Unknown stage: ${stage}. Known: ${ALL_STAGES[*]}" >&2
        exit 2
    fi
    "stage_${stage}"
done

log "PIPELINE PASSED"
