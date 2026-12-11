#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Publishes shields.io badge files to the "badges" branch of origin.
#
# Usage: scripts/publish_badges.sh <badge.json>...
#
# Works in the current checkout, so the branch has the same object format
# as the repository (SHA-256 here; a fresh "git init" would make SHA-1,
# which GitHub refuses for this repository). Badges written by other jobs
# stay; a push that loses a race is retried on top of the new tip.
# Done when it prints "badges published" or "badges unchanged".
set -euo pipefail

if [[ $# -eq 0 ]]; then
    echo "usage: $0 <badge.json>..." >&2
    exit 2
fi
files=()
for f in "$@"; do
    if [[ ! -f "$f" ]]; then
        echo "missing badge file: $f" >&2
        exit 1
    fi
    files+=("$(realpath "$f")")
done
names=("${files[@]##*/}")

work="$(mktemp -d)"
cleanup() {
    git worktree remove --force "$work" >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT

for attempt in 1 2 3 4 5; do
    cleanup
    if git fetch --quiet origin badges 2>/dev/null; then
        git worktree add --quiet --detach "$work" FETCH_HEAD
    else
        git worktree add --quiet --detach "$work"
        git -C "$work" switch --quiet --orphan badges-publish
    fi
    cp -- "${files[@]}" "$work/"
    git -C "$work" add -- "${names[@]}"
    if git -C "$work" diff --cached --quiet; then
        echo "badges unchanged"
        exit 0
    fi
    git -C "$work" \
        -c user.name="github-actions[bot]" \
        -c user.email="41898282+github-actions[bot]@users.noreply.github.com" \
        commit --quiet -m "badges: update from ${GITHUB_SHA:-a local run}"
    if git -C "$work" push --quiet origin HEAD:refs/heads/badges; then
        echo "badges published"
        exit 0
    fi
    echo "push lost a race, retrying ($attempt of 5)" >&2
    sleep $((attempt * 3))
done
echo "could not publish the badges" >&2
exit 1
