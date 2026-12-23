#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# release_build.sh <label> <target>
# Builds the game for one target and packs dist/rust_and_robbery-<label>-<target>
# as .zip (Windows) or .tar.gz (others). The archive holds the program,
# LICENSE, README.md, the font licences and licenses/THIRD-PARTY.md (the
# licence notices of every crate built in). The release workflow and the
# rehearsal job of CI both call this script, so their steps cannot drift.
# Done when it prints "release build: dist/<archive> ready".
set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "usage: $0 <label> <target>" >&2
    exit 2
fi
label="$1"
target="$2"
# The label becomes part of a file name: no "/" (as in a branch name rc/x).
if [[ ! "$label" =~ ^[A-Za-z0-9._-]+$ ]]; then
    echo "release build: label may hold only letters, digits, '.', '_' and '-': $label" >&2
    exit 2
fi
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
# Windows runners name the interpreter python, the others python3.
python="$(command -v python3 || command -v python)"

cargo build -p rr_game --release --locked --target "$target"

name="rust_and_robbery-${label}-${target}"
rm -rf "dist/$name"
mkdir -p "dist/$name/licenses"
cp LICENSE README.md "dist/$name/"
# The two fonts are built into the binary; their OFL licences travel with it.
cp crates/rr_game/assets/fonts/*-OFL.txt "dist/$name/licenses/"
notices="dist/$name/licenses/THIRD-PARTY.md"
"$python" -I scripts/third_party_licenses.py --target "$target" --output "$notices"
# Spot checks: the engine is always listed. On Linux the window decorations
# link tiny-skia (BSD-3-Clause), whose copyright line must travel along.
grep -q '^## bevy ' "$notices" || { echo "release build: $notices lacks bevy" >&2; exit 1; }
if [[ "$target" == *linux* ]] && ! grep -q '^## tiny-skia ' "$notices"; then
    echo "release build: $notices lacks tiny-skia" >&2
    exit 1
fi

if [[ "$target" == *windows* ]]; then
    cp "target/$target/release/rust_and_robbery.exe" "dist/$name/"
    archive="$name.zip"
    (cd dist && 7z a "$archive" "$name" >/dev/null)
else
    cp "target/$target/release/rust_and_robbery" "dist/$name/"
    archive="$name.tar.gz"
    tar -C dist -czf "dist/$archive" "$name"
fi
echo "release build: dist/$archive ready"
