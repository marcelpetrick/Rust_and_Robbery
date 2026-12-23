#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# render_mermaid.sh <mmdc> <output-dir>
# <mmdc> is the mermaid-cli program installed from tools/node (tools stage).
# Extracts every ```mermaid block from first-party Markdown and renders it to SVG.
# Fails if any diagram does not render. Done: prints "mermaid: N diagrams rendered".
set -euo pipefail

mmdc="$1"
out="$2"
mkdir -p "$out"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
count=0
cfg="$out/puppeteer.json"
printf '{"args":["--no-sandbox"]}\n' > "$cfg"

while IFS= read -r -d '' md; do
    rel="${md#"$root"/}"
    awk -v prefix="$out/$(echo "$rel" | tr '/' '_')" '
        /^```mermaid/ { n++; file = prefix "_" n ".mmd"; inside = 1; next }
        /^```/ && inside { inside = 0; close(file); next }
        inside { print > file }
    ' "$md"
done < <(find "$root" -name '*.md' -not -path '*/target/*' -not -path '*/.git/*' -not -path '*/node_modules/*' -print0)

for mmd in "$out"/*.mmd; do
    [[ -e "$mmd" ]] || continue
    "$mmdc" -q -p "$cfg" -i "$mmd" -o "${mmd%.mmd}.svg"
    if grep -q "Syntax error" "${mmd%.mmd}.svg"; then
        echo "mermaid: render error in $mmd" >&2
        exit 1
    fi
    count=$((count + 1))
done
echo "mermaid: ${count} diagrams rendered"
