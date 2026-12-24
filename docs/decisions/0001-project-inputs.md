# Decision record 0001: Project inputs and baseline choices

Purpose: record the owner's inputs from 2026-12-10 and the choices made from them.
Git history gives the timestamp of each change to this file.

| ID | Input or decision | Source | Rationale | Affected requirement |
|---|---|---|---|---|
| DEC-IN-001 | The game is named **Rust & Robbery**. It replaces the working title *The Quiet Hand*. | Owner | Explicit owner choice from the title ideas list. | PRD-009, DEC-001 |
| DEC-IN-002 | The game should be funny. Humor lives in the writing (mentor lines, guard barks, item texts). Visuals stay muted and grounded. | Owner | Keeps the confirmed muted art direction (ART-003) and adds tone. | ART-003, AUD-001 |
| DEC-IN-003 | Engine: Bevy 0.20.1, the newest stable release on crates.io at project start. | Vision section 14 | Preferred baseline in the vision. Version checked in the registry. | TEC-001, TEC-004, ENG-003 |
| DEC-IN-004 | Toolchain: the latest stable Rust, edition 2024, pinned in `rust-toolchain.toml` (1.100.1 at project start, 1.101.0 since 2026-12-24). | ENG-002, ENG-007 | Newest stable compiler at project start. | ENG-002, ENG-007 |
| DEC-IN-005 | No physics crate in the first slice. Collision uses own axis-aligned boxes (AABB) with swept movement. | Engineering | Fewer dependencies and fully testable code. Revisit with Avian when bodies and props need dynamics. | CTRL-009, TEC-004 |
| DEC-IN-006 | All textures and meshes are generated in code at startup. No downloaded assets. Amended 2026-12-11 by WISH-029: the large surfaces use CC0 photo-scanned textures from ambientCG, bundled in the repository and listed in `crates/rr_game/assets/textures/SOURCES.md`; the generated textures stay as the fallback (`--generated-textures`) and for every other surface. | ART-006, AUD-003, WISH-029 | Original, reproducible assets; provenance is the source code itself, and for the scans the source list. | ART-006, AUD-003, AUD-004 |
| DEC-IN-007 | Workspace has two crates: `rr_core` (rules, no engine) and `rr_game` (Bevy app). | Vision section 15 | Vision allows fewer crates. Pure rules get the strictest tests. | TEC-006, ENG-010 |
| DEC-IN-008 | License: GPL-3.0-or-later for code. | AGENTS.md | Project rule; matches AUD-008 candidate. | AUD-005, AUD-008 |
| DEC-IN-009 | First delivery scope: the tutorial yard slice (M0/M1 and part of M2). The mansion follows later. | TUT-002 | The tutorial is the first quality gate. | TUT-002, MSN-001 |
