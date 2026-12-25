#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# release_assets.sh <label> <ref>
# Adds the release assets next to the archives that release_build.sh made in
# dist/: two SBOMs per target that name the same parts (CycloneDX 1.5 and
# SPDX 2.3, both checked, see scripts/sbom.py), the changelog of the commits
# since the previous version tag up to <ref>, and SHA256SUMS.txt over every
# file in dist/. It also writes RELEASE_NOTES.md, the text of the GitHub
# release. Needs cargo, python3 and uv.
# The release workflow and the rehearsal job of CI both call this script.
# Done when it prints "release assets: N files in dist/SHA256SUMS.txt".
set -euo pipefail

TARGETS=(x86_64-unknown-linux-gnu x86_64-pc-windows-msvc)
CARGO_CYCLONEDX_VERSION="0.5.10"
# The documentNamespace of each SPDX file starts with this address.
NAMESPACE_BASE="https://github.com/marcelpetrick/Rust_and_Robbery/releases"

if [[ $# -ne 2 ]]; then
    echo "usage: $0 <label> <ref>" >&2
    exit 2
fi
label="$1"
ref="$2"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
export PATH="$root/target/tools/bin:$PATH"
export UV_CACHE_DIR="${UV_CACHE_DIR:-$root/target/tools/uv-cache}"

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
# The validators of the official formats, from the hashed lock in tools/sbom
# (the tools stage of localPipeline.sh installs the same folder).
validators="$root/target/tools/sbom"
lock="$root/tools/sbom/requirements.txt"
if ! cmp -s "$lock" "$validators/.installed-lock"; then
    command -v uv >/dev/null || { echo "release assets: uv is required (https://docs.astral.sh/uv/)" >&2; exit 1; }
    rm -rf "$validators"
    uv venv --quiet "$validators"
    uv pip sync --quiet --python "$validators/bin/python" --require-hashes "$lock"
    cp "$lock" "$validators/.installed-lock"
fi
work="$root/target/release-assets"
mkdir -p "$work"
for target in "${TARGETS[@]}"; do
    # Only the crates built into the program: build scripts and their
    # crates run on the build machine and are left out.
    cargo cyclonedx --format json --spec-version 1.5 --target "$target" --target-in-filename --no-build-deps
    # The crates the program links on this target, for the check.
    cargo metadata --format-version 1 --locked --filter-platform "$target" >"$work/metadata-$target.json"
    sbom="dist/rust_and_robbery-${label}-${target}-sbom"
    # Adds the fonts and scanned textures, removes the build folder.
    python3 -I scripts/sbom.py complete --root "$root" "crates/rr_game/rr_game_${target}.cdx.json" "$sbom.cdx.json"
    python3 -I scripts/sbom.py spdx --namespace-base "$NAMESPACE_BASE/$label" "$sbom.cdx.json" "$sbom.spdx.json"
    python3 -I scripts/sbom.py check --root "$root" --metadata "$work/metadata-$target.json" "$sbom.cdx.json" "$sbom.spdx.json"
    "$validators/bin/python" -I scripts/sbom_validate.py "$sbom.cdx.json" "$sbom.spdx.json"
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
