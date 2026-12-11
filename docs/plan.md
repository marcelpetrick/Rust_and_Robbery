# Plan

This page is the working plan for Rust & Robbery. It lists the milestones, what is done, and what comes next.
Requirement IDs refer to [the vision](vision.md) and the [owner wishes](decisions/0002-owner-wishes.md).
Update this page whenever a slice is merged.

## Milestone overview

```mermaid
flowchart LR
    m0[M0 Workspace and pipeline]:::done --> m1[M1 Walkable tutorial yard]:::done
    m1 --> m2[M2 Stealth, guards, bow, saves]:::done
    m2 --> r1[Release v0.1.0 tutorial]:::active
    r1 --> m4[M4 Animals, missions, font, sky, journal]:::active
    m4 --> r2[Release v0.2.0 first missions]:::next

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

## In progress

| Slice | Requirements | State |
|---|---|---|
| Cat and dog rules with first-encounter explanations | WISH-006..008 | Rules merged (`crates/rr_core/src/animal`, 100% coverage); game integration next |
| Night sky with stars and moon, local ground fog | WISH-013, WISH-014 | Paused on branch `wip/sky`, unverified |
| Mansion and warehouse built as 3D levels from the layout data, `--mission` flag | WISH-005, MSN-005 | Paused on branch `wip/mlevel`: compiles, tests unverified |
| User manual and C4 architecture refresh with coloured diagrams | WISH-002, WISH-011, WISH-012 | Draft on branch `wip/missions`; second pass after the gameplay slice is merged |

## Next

Resume order: finish `wip/phase2` first, then merge `wip/sky` and `wip/mlevel` onto it, then the docs draft.

1. Art pass: detailed props built from real shapes (candles with wax drips and animated flames, bread, silver goblet, purse, furniture) and detailed guards that follow the concept art. Owner feedback: no cheap scaled boxes.
2. Game integration: animals in the world, both missions playable in fixed order with briefing and debrief, the journal on J (WISH-015), the medieval font in the UI, the pause-menu Quit fix (BUG-001).
3. Quality: 100% line and branch coverage, mutation score at least 80% (WISH-010), GIF clips (WISH-001).
4. Release chain: full `./localPipeline.sh`, dependency update review, green CI and badges (WISH-003), README and C4 check, tag `v0.1.0`, release built by the pipeline (WISH-004). Then the same for `v0.2.0`.

## Open questions

None at the moment. New owner inputs go into [decision record 0002](decisions/0002-owner-wishes.md) first.
