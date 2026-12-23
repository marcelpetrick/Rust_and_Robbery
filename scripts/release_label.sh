#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# release_label.sh
# Prints the release tag for the version in Cargo.toml, for example "v0.6.0".
# The release workflow compares it with the pushed tag; the rehearsal job of
# CI uses it with a "-rehearsal" suffix.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="$(grep -m1 -E '^version = ' "$root/Cargo.toml" | cut -d'"' -f2)"
[[ -n "$version" ]] || { echo "release label: no version in Cargo.toml" >&2; exit 1; }
echo "v$version"
