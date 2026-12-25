<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Font sources

Both fonts come from Google Fonts (<https://github.com/google/fonts>), added in commit `76978cb` (WISH-009).
`crates/rr_game/src/menu/fonts.rs` builds them into the program. The release SBOMs read this table
(`scripts/sbom.py`): add a row here when a font is added.

Each source link names the file at a fixed commit of that repository. On 2026-12-25 both downloads had the same SHA-256
as the files here (see [the provenance list](../../../../docs/provenance.md#bundled-fonts)).

| File | Font | License | License file | Source |
| --- | --- | --- | --- | --- |
| `IMFellEnglish-Regular.ttf` | IM Fell English | OFL-1.1 | `IMFellEnglish-OFL.txt` | <https://raw.githubusercontent.com/google/fonts/90abd17b4f97671435798b6147b698aa9087612f/ofl/imfellenglish/IMFeENrm28P.ttf> |
| `UnifrakturMaguntia-Book.ttf` | UnifrakturMaguntia | OFL-1.1 | `UnifrakturMaguntia-OFL.txt` | <https://raw.githubusercontent.com/google/fonts/90abd17b4f97671435798b6147b698aa9087612f/ofl/unifrakturmaguntia/UnifrakturMaguntia-Book.ttf> |
