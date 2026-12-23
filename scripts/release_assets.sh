#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# release_assets.sh <label> <ref>
# Adds the release assets next to the archives that release_build.sh made in
# dist/: one CycloneDX SBOM per target, the changelog of the commits since
# the previous version tag up to <ref>, and SHA256SUMS.txt over every file in
# dist/. It also writes RELEASE_NOTES.md, the text of the GitHub release.
# The release workflow and the rehearsal job of CI both call this script.
# Done when it prints "release assets: N files in dist/SHA256SUMS.txt".
set -euo pipefail

TARGETS=(x86_64-unknown-linux-gnu x86_64-pc-windows-msvc)
CARGO_CYCLONEDX_VERSION="0.5.10"

if [[ $# -ne 2 ]]; then
    echo "usage: $0 <label> <ref>" >&2
    exit 2
fi
label="$1"
ref="$2"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
export PATH="$root/target/tools/bin:$PATH"

# Every target of the release has its archive (same list as the build matrix).
for target in "${TARGETS[@]}"; do
    if ! compgen -G "dist/rust_and_robbery-${label}-${target}.*" >/dev/null; then
        echo "release assets: no archive for $target in dist/" >&2
        exit 1
    fi
done

if ! grep -q -- "$CARGO_CYCLONEDX_VERSION" <<<"$(cargo cyclonedx --version 2>/dev/null)"; then
    cargo install --locked --root "$root/target/tools" cargo-cyclonedx --version "$CARGO_CYCLONEDX_VERSION"
fi
for target in "${TARGETS[@]}"; do
    cargo cyclonedx --format json --spec-version 1.5 --target "$target" --target-in-filename
    cp "crates/rr_game/rr_game_${target}.cdx.json" \
        "dist/rust_and_robbery-${label}-${target}-sbom.cdx.json"
done

# git-cliff cannot read SHA-256 repositories, so a stdlib script groups the
# Conventional Commits since the previous version tag.
python3 -I scripts/release_notes.py "$label" RELEASE_NOTES.md --ref "$ref"
cp RELEASE_NOTES.md "dist/rust_and_robbery-${label}-CHANGELOG.md"

files=()
for f in dist/*; do
    [[ -f "$f" && "$f" != dist/SHA256SUMS.txt ]] && files+=("${f#dist/}")
done
(cd dist && sha256sum -- "${files[@]}" >SHA256SUMS.txt && sha256sum -c --quiet SHA256SUMS.txt)
cat dist/SHA256SUMS.txt
echo "release assets: ${#files[@]} files in dist/SHA256SUMS.txt"
