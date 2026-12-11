# Plan

This page is the working plan for Rust & Robbery. It lists the milestones, what is done, and what comes next.
Requirement IDs refer to [the vision](vision.md) and the [owner wishes](decisions/0002-owner-wishes.md).
Update this page whenever a slice is merged.

## Milestone overview

```mermaid
flowchart LR
    m0[M0 Workspace and pipeline]:::done --> m1[M1 Walkable tutorial yard]:::done
    m1 --> m2[M2 Stealth, guards, bow, saves]:::done
    m2 --> r1[Release v0.1.0 tutorial]:::done
    r1 --> m4[M4 Menu, missions, art, chests, sound, sky]:::done
    m4 --> r2[Release v0.2.0 first missions]:::active
    r2 --> m5[M5 Animals in the world, journal]:::next

    classDef done fill:#555D43,stroke:#4D392C,color:#F3EBDD
    classDef active fill:#CF9751,stroke:#4D392C,color:#1E1A16
    classDef next fill:#77736B,stroke:#4D392C,color:#F3EBDD
```

Colour key: moss green is done, candle amber is in progress, limestone grey is next.

## Done

| Slice | Requirements | Evidence |
|---|---|---|
| Cargo workspace, pinned toolchain, strict lints | ENG-002, ENG-005, ENG-007 | `Cargo.toml`, `rust-toolchain.toml` |
| Local pipeline and GitHub workflows (CI, release) | ENG-006, ENG-015, PERF-005 | `localPipeline.sh`, `.github/workflows/` |
| Engine-free rules: light, stealth, guard AI, inventory, health, bow, mission, save | AI-001..006, HLT-002, WPN-001, WPN-008, PRD-007 | `crates/rr_core`, 100% line and branch coverage |
| Walkable tutorial yard, procedural textures, controller, HUD | TUT-001, CTRL-001, CTRL-004, CTRL-009, UI-002, ART-006 | `crates/rr_game`, `docs/screenshots/tutorial-yard.png` |
| Campaign order, mission definitions, profile, mansion and warehouse layout data | WISH-005, MSN-001..004, PRD-003 | `crates/rr_core/src/campaign`, `docs/design/missions.md` |
| Medieval OFL fonts bundled | WISH-009 | `crates/rr_game/assets/fonts/` |
| Audit exception for `ttf-parser` approved | DEF-001 | `docs/maintenance-deferrals.md` |
| GitHub About text and topics | — | Repository page |
| Guards, bow and arrows, loot, sound, tutorial flow, map, per-mission F5/F9 saves, pause that stops the world, autoplay E2E | TUT-003..005, WPN-002..008, UI-001, UI-003, AI-001..006, BUG-001 | `crates/rr_game`, `./localPipeline.sh e2e` |
| Main menu rules with mission select and lock order | WISH-016 | `crates/rr_core/src/menu` |
| Release v0.1.0 (tutorial) | WISH-004 | Tag `v0.1.0` |
| Tavern main menu, job board, briefing and parchment pause card | WISH-016, WISH-018 | `crates/rr_game/src/menu`, `docs/screenshots/main-menu.png` |
| Mansion and warehouse playable from briefing to debrief | WISH-005, MSN-001..005, PRD-003 | `crates/rr_game/src/mission_level`, `tests/missions.rs`, `e2e_missions.rs` |
| Night sky with moon and stars, ground mist lit by torches | WISH-013, WISH-014 | `crates/rr_game/src/sky`, `crates/rr_game/src/mist`, `docs/screenshots/moon-sky.png` |
| Art pass: weapon viewmodels, detailed guards, furnished levels | ART-006 | `crates/rr_game/src/models`, `docs/screenshots/sword.png` |
| Surface footsteps, creaks, clacks and fall noise | WISH-021 | `crates/rr_game/src/audio`, `crates/rr_game/src/falls` |
| Openable treasure chests and pickup glint | WISH-019, WISH-020 | `crates/rr_game/src/chests.rs`, `docs/design/chests.md` |
| End-to-end journeys, input scripts, frame recording, GIF clips | WISH-017, WISH-001 | `crates/rr_game/tests/e2e_*.rs`, `docs/media/` |
| Version line at startup, `--version`, menu corner and credits | WISH-025 | `crates/rr_game/build.rs`, `crates/rr_game/src/version.rs`, `e2e_cli.rs` |

## In progress

| Slice | Requirements | State |
|---|---|---|
| Release v0.2.0 | WISH-004 | Prepared on branch `next`: version 0.2.0, changelog, full pipeline passed. Tag and pipeline release next. |
| Cat and dog rules with first-encounter explanations | WISH-006..008 | Rules merged (`crates/rr_core/src/animal`, 100% coverage); game integration next |

## Next

1. Release v0.2.0: merge `next` into `main`, green CI, tag `v0.2.0`, release built by the pipeline (WISH-004).
2. Animals in the world (WISH-006..008) and the journal on J (WISH-015).
3. Quality: branch coverage ratchet towards 99%, mutation score at least 80% (WISH-010).

## Open questions

None at the moment. New owner inputs go into [decision record 0002](decisions/0002-owner-wishes.md) first.
