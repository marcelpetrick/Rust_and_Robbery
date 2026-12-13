# Maintenance deferrals

This page lists every accepted exception to a quality or security gate.
Each entry has an ID, the evidence, the reason, and a review date. Recheck every entry at each maintenance cycle.

| ID | Item | Gate | Evidence | Why it is deferred | Alternatives | Recommendation | Status | Next review |
|---|---|---|---|---|---|---|---|---|
| DEF-001 | `ttf-parser` 0.25.1, advisory RUSTSEC-2026-0192 (unmaintained) | `cargo audit`, `cargo deny` | CI audit stage, 2026-12-10. Path: `rr_game` → `bevy` → `bevy_winit` (feature `wayland`) → `winit` (`wayland-csd-adwaita`) → `sctk-adwaita` → `ab_glyph` → `owned_ttf_parser` → `ttf-parser`. | Informational "unmaintained" notice, not a vulnerability. No fixed release exists. The crate only draws window title-bar text on Wayland. | Drop Bevy's `wayland` feature (game then runs through XWayland only; changes supported behaviour), or wait for winit/Bevy to switch crates. | Keep Wayland, ignore only this advisory ID, revisit with the next Bevy release. | Closed 2026-12-12: Wayland now comes through winit with `wayland-csd-adwaita-notitle`, so the font stack is gone (owner decision 2026-12-11, WISH-031) | — |
| DEF-002 | `rodio` 0.22.2 (latest stable 0.23.0), test-only dependency of `rr_game` | latest stable dependencies (AGENTS.md) | `crates.io` lookup and `cargo tree -i rodio@0.22.2`, 2026-12-13: Bevy 0.20.1 (`bevy_audio`) builds `rodio` 0.22.2 | The sink tests of 0.5.2 (D16) make `AudioSink` and `SpatialAudioSink` from Bevy's own `rodio` types; 0.23.0 would be a second, unrelated copy whose types Bevy cannot take. | Drop the sink tests (loses the D16 check). | Keep 0.22.2 and move with the `rodio` version of the next Bevy release. | Open | next Bevy release |
