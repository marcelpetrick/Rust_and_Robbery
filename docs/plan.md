# Plan

This page is the working plan for Rust & Robbery. It lists the milestones, what is done, and what comes next.
Requirement IDs refer to [the vision](vision.md) and the [owner wishes](decisions/0002-owner-wishes.md).
Update this page whenever a slice is merged.

## Milestone overview

```mermaid
flowchart LR
    m0[M0 Workspace and pipeline]:::done --> r1[v0.1.0 tutorial]:::done
    r1 --> r2[v0.2.0 first missions]:::done
    r2 --> r3[v0.3.0 health, version line]:::done
    r3 --> r4[v0.4.0 journal, animals, free choice, About]:::done
    r4 --> r5[v0.5.0 guards, foliage, profiling]:::done
    r5 --> r51[v0.5.1 sound heard, best gear]:::done
    r51 --> r52[v0.5.2 hardening fixes]:::done
    r52 --> rh[v0.6.0 the harp: harp music, maintenance]:::done
    rh --> r61[v0.6.1 a clean quit]:::done
    r61 --> r6[v0.7.0 the look: presets, scanned textures]:::done
    r6 --> r7[v0.8.0 the fight: weapons, reach, graphics menu]:::done
    r7 --> r81[v0.8.1 the parts list: SBOMs]:::done
    r81 --> r8[v0.9.0 the fight, part 2: blows that land, hands, rust and old walls]:::active
    r8 --> r8b[v0.10.0 the fight, part 3: arrows that wound and stay, stairs]:::next
    r8b --> r8c[v0.11.0 the fight, part 4: guard attacks, falls]:::next
    r8c --> r9[v0.12.0 the satchel: items, hands]:::next
    r9 --> r10[v0.13.0 the night: dark, moon, menu map]:::next
    r10 --> r11[v0.14.0 the houses, mission 3]:::next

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
| Release v0.2.0 (menu, missions, chests, sky, sound) | WISH-004 | Tag `v0.2.0`, release page with Linux and Windows builds, SBOM, checksums |
| Release notes from a stdlib script (git-cliff cannot read SHA-256 repositories) | WISH-004 | `scripts/release_notes.py` |
| Coverage badges published from the SHA-256 checkout | WISH-003 | `scripts/publish_badges.sh`, `badges` branch |
| Mutation testing postponed, manual CI job only (owner decision 2026-12-11) | WISH-010 | `.github/workflows/ci.yml`, decision record 0002 |
| Health regenerates while standing still | WISH-023 | `crates/rr_core/src/health.rs`, `crates/rr_game/src/vitals.rs` |
| Version line at startup, `--version`, menu corner and credits | WISH-025 | `crates/rr_game/build.rs`, `crates/rr_game/src/version.rs`, `e2e_cli.rs` |
| Release v0.3.0 (health regeneration, version line, tavern menu sounds) | WISH-023, WISH-025, WISH-004 | Tag `v0.3.0` |
| Journal on J | WISH-015 | `crates/rr_core/src/journal`, `crates/rr_game/src/journal`, [review](reviews/v0.4.0-journal.md); release v0.4.0 |
| Cats and dogs in the levels, meat, first-encounter notes | WISH-006..008 | `crates/rr_core/src/animal`, `crates/rr_game/src/animals`, [review](reviews/v0.4.0-animals.md); release v0.4.0 |
| About page: Garlic Buddies, author, mail, project page, libraries | WISH-028 | `crates/rr_game/src/about`, [review](reviews/v0.4.0-about.md); release v0.4.0 |
| Free choice of jobs; clear numbered tutorial; one quirky, explanatory voice for all texts | WISH-036, WISH-037 | [review](reviews/v0.4.0-story.md); release v0.4.0 |
| Lean dependencies: unused Bevy features dropped, ttf-parser gone (part of WISH-031) | WISH-031 | `Cargo.toml`, `docs/dependencies.md`; release v0.4.0 |
| More natural prop and fixture models | WISH-024 | `crates/rr_game/src/models`, reviews [models2](reviews/v0.5.0-models2.md) and [fixtures](reviews/v0.5.0-models2-fixtures.md); release v0.5.0 |
| Trees and bushes to hide in, with rustle noise | WISH-027 | `crates/rr_core/src/foliage.rs`, `crates/rr_game/src/models/foliage`, [review](reviews/v0.5.0-foliage.md); release v0.5.0 |
| Guards pass 2: body shape, idle life, peg legs with limp and "tock" steps | WISH-024, WISH-030 | `crates/rr_game/src/guards/model`, `crates/rr_core/src/ai/peg.rs`, [review](reviews/v0.5.0-guards2.md); release v0.5.0 |
| Release v0.4.0 (journal, animals, free choice of jobs, About page) | — | Tag `v0.4.0` |
| Release v0.5.0 (prop and guard models, foliage, peg legs, gallery, profiling) | — | Tag `v0.5.0` |
| Release v0.5.1 (sound heard again, missions start with the best gear) | WISH-021, WISH-056 | Tag `v0.5.1` |
| Release v0.5.2 (guards stay out of walls, checked quicksaves, menu and map fixes) | — | Tag `v0.5.2` |
| Release v0.6.0 (the harp, maintenance cycle, branch coverage gate at 99 %) | WISH-071, WISH-079 | Tag `v0.6.0` |
| Release v0.6.1 (a clean quit) | BUG-003 | Tag `v0.6.1` |
| Release v0.7.0 (the look: graphics presets, photo-scanned textures, saves in the data folder) | WISH-029, WISH-033, WISH-038, WISH-081, WISH-083 | Tag `v0.7.0` |
| Release v0.8.0 (the fight: swings with a wind-up, arrow keys, bow string fix, guards at arm's length, Graphics page) | WISH-034, WISH-035, WISH-054, WISH-057, WISH-084 | Tag `v0.8.0` |
| Release v0.8.1 (the parts list: SBOMs on the release page) | WISH-087 | Tag `v0.8.1` |

## In progress

State on 2026-12-26 04:27 (Berlin): the fire arrows (F1, WISH-035) are built on `wip/fire`: two bundles with 7 fire arrows
in the warehouse. Their review found one MEDIUM and three LOW problems; all four are fixed on the branch, with a larger
halo on `low` and a warehouse roof that reads as old lead ([review record](reviews/v0.9.0-fire-arrows.md)). Open: the
larger halo and the new roof seen on a GPU, and the merge into `rc/v0.9.0`.

State on 2026-12-26 02:04 (Berlin): the gloved hands, the diagonal cuts, the drawn blackjack at contact, the thrust to
the middle and the view step of stream B (V1, V3, WISH-058, WISH-034) are merged into `rc/v0.9.0` (`43087d9`), so
the reach-and-tip check of WISH-067 exists (`viewmodel::swing::tests::reach_and_tip_agree_within_5_cm`). Open for
v0.9.0: stream C on `wip/doors` (C3, G1 and the doors and sentry fixes BUG-007 to BUG-009), the fire arrows (F1),
the hit stop (V4), the weapons look list (W1), a review record of stream B, the profiling runs, pictures and frame
time; then B1 and B2.

State on 2026-12-26 01:28 (Berlin): the blows that land (K1a to K1c, WISH-067) and the rust and old walls (stream E,
WISH-088 and WISH-089) are in `rc/v0.9.0`, with their review records ([hits](reviews/v0.9.0-hits.md),
[wear](reviews/v0.9.0-wear.md)). Open for them: V3 (the drawn blackjack and the reach-and-tip check), a review of the
last two fix commits, pictures and frame time.

State on 2026-12-25 20:39 (Berlin): [plan v0.9.0 "the fight, part 2"](../plans/v0.9.0.md) is at revision 2, with
red team pass 1 worked in and the numbers of the wear study S6 copied in. v0.9.0 brings blows that land where
the swing meets the guard (K1, WISH-067), gloved hands on the weapon grips (V1), the remaining swing fixes (V3, V4),
slight rust on weapons and guards' gear and old, worn walls (stream E, WISH-088 and WISH-089, the owner's wish of
2026-12-25), the weapons review and the BUG-002 check, fire arrows in the warehouse (Q65) and guards who pass 1.0 m
doorways (BUG-006): 22 planned commits, three profiling runs included, about 25 with review fixes. If it grows, the fire
arrows drop first, then the doorway fix; the wear stays. The rest of the fight follows in two releases (D1, Q68):
v0.10.0 "the fight, part 3" with arrows that wound and stay, who dies from one sword blow (Q62) and guards who walk
stairs; v0.11.0 "the fight, part 4" with guard attacks, sword stamina, the drawn bow that slows you (Q63) and varied
falls. The satchel moves to v0.12.0, the night to v0.13.0 and the houses to v0.14.0 (note in
[decision record 0002](decisions/0002-owner-wishes.md)). The repair of the swept arc runs on `wip/arc`, the doorway
study on `wip/doors`, the wear study on `wip/wear`.

State on 2026-12-25 15:30 (Berlin): v0.8.1 ("the parts list") is the latest published release ([plan v0.8.1](../plans/v0.8.1.md)):
the SBOMs in SPDX and CycloneDX on every release page (WISH-087), reviewed and fixed
([review record](reviews/v0.8.1-sbom.md)); the game does not change.

State on 2026-12-25 09:04 (Berlin): v0.8.0 ("the fight") is published. It ships with what is built, with the bow string fix
([plan v0.8.0](../plans/v0.8.0.md), revision 7, decision D17, amended 2026-12-25; Q67 puts the cut to the owner). Merged into `rc/v0.8.0`: the ported weapons, the
lower sword at rest and its thin trail, the tests that load 0.7.0 saves, the graphics preset in the menu (WISH-084,
Q50), the notice about old saves (WISH-085, Q52), the fix of a quit during a cold start (BUG-004,
[study record](reviews/v0.8.0-quit.md)) and the maintenance cycle; their merges are reviewed
([record](reviews/v0.8.0-merges.md)). On 2026-12-25 `wip/reach2` merged as well: guards at arm's length with a raised
arm (R1), the thief's body (R2) and a walk grid per floor (BUG-005), reviewed and fixed in the branch
([review record](reviews/v0.8.0-guards.md)); guards keep to their own floor (Q66). The bow string fix (WISH-054, V5)
merged on 2026-12-25 (`40d97ce`), and the fixes of its two review rounds followed (`b83a62d`, `6604452`, [record](reviews/v0.8.0-bow.md)); the
pose pictures of the sword and the bow and a clip of a full draw and shot were looked at on a GPU. The release candidate was reviewed on 2026-12-25
([record](reviews/v0.8.0-release.md)): a thief who lets go of a ladder inside a guard now lands beside him, and
Pieter's moved post has one figure. The profiling run P8 is recorded (`0ad97c3`, measured at `b83a62d`), and red team
pass 3 of the plan's revisions 4 to 6 is worked into revision 7.
The second step, v0.9.0 "the fight, part 2", brings the gloved hands on the weapon
grips (V1), the remaining swing fixes (V3, V4), blows that connect (K1), the weapons review and the BUG-002 check (Q67),
guards who walk stairs (WISH-086), the guard attacks, arrows that wound and stay, varied falls, and an old town that shows its age (worn metal and old walls, WISH-088 and WISH-089). The satchel stays at v0.10.0, the night at v0.11.0 and the houses at
v0.12.0 (notes in [decision record 0002](decisions/0002-owner-wishes.md)). The studies S1, S2, S4 and S5 are done; S3 (merged with
`wip/reach2`) is done but for the recount of the upstairs tops, which moves to 0.9.0; the rule of S4 waits on `study/arc` with two review findings ([record](reviews/v0.8.0-arc-study.md)). This outline
of v0.9.0 was replaced by plan v0.9.0, revision 2 (state of 2026-12-25 20:39 above). The README pictures
were taken again at `ultra` without the HUD and published first, from `wip/photo` (WISH-082). The 0.7.0 sound check
(WISH-021) on the silent output `rr_silent` is recorded: silent without the game, heard with it
([release record](reviews/v0.7.0-release.md)).

State on 2026-12-24 08:10 (Berlin): v0.7.0 ("the look") is published, by
[plan v0.7.0 "the look"](../plans/v0.7.0-look.md), revision 32. It brings the graphics presets (WISH-033), the photo-scanned textures and
five more sets (WISH-029, WISH-038), the tuned night look (WISH-083), saves in the platform data folder (WISH-081) and
gameplay pictures in the README (WISH-082). The frame-rate limits are met by the median of their pairs, measured on a
busy computer ([graphics design, section 7](design/graphics.md#7-results)). The recorded sound check (WISH-021) waited
for the owner (Q42, plan decision D79); it ran on the silent output on 2026-12-24. Before it came v0.6.1 (BUG-003) and v0.6.0 ("the harp"), both on 2026-12-23.
Every later planned release moved up by one number on 2026-12-22 (note in
[decision record 0002](decisions/0002-owner-wishes.md)).

The swing study for v0.8.0 ("the fight") is in [melee swings](design/melee-swings.md). The other wishes below have
their release in their rows (decision D61 of the plan, question Q37). `plans/v0.7.0.md` is an older quality plan, not
"the look".

| Slice | Requirements | Branch | State |
|---|---|---|---|
| Harp music made in code in the main menu and, quietly, in a job | WISH-071 (owner 2026-12-12; brought forward 2026-12-22) | `wip/harp` | Merged into `rc/harp` (`3d7beda`); published in v0.6.0 |
| Maintenance cycle: dependencies, security, documents, badges; three review rounds | WISH-079 (owner 2026-12-12) | `wip/docs1` and the review branches | Review round 1 fixes merged (`5de214f`, `c446537`, `c0cbf2d`, `1146c67`); review round 2 fixes merged (`1e0cd6c`); review rounds 1 to 3 done, no HIGH or MEDIUM open ([record](reviews/v0.6.0-review-rounds.md)); review round 4 done; profile run P6 recorded; published in v0.6.0; the mutation gate waits for the owner |
| Photo-scanned CC0 textures (ambientCG) | WISH-029 (owner 2026-12-11) | `wip/textures` | Merged; release v0.7.0 |
| Five more CC0 texture sets: wool, linen, iron, chainmail, rope | WISH-038 (owner 2026-12-11) | `wip/textures2` | Merged; release v0.7.0 |
| Sword and blackjack swings, refined bow, draw sound, arrows on 4 to 8, glowing fire arrow | WISH-034, WISH-035 (owner 2026-12-12; swings with hands 2026-12-14, Q40) | `wip/weapons2`, `wip/swing` | Merged: the port and the fixes X2 and X3, release v0.8.0; the fixes X1 and X4 to X6 of the swing study ([melee swings](design/melee-swings.md)) merged into `rc/v0.9.0` (`43087d9`), X7 to X9 (V4) open, release v0.9.0 (plan v0.8.0, D17, Q67); the pose pictures of the sword and the bow looked at on a GPU on 2026-12-25 (the blackjack's poses open); the fire arrows in the warehouse (F1, Q65) built on `wip/fire`, their glow looked at on a GPU on 2026-12-26 |
| Graphics presets: ambient occlusion, anti-aliasing, soft shadows, grading, torch flicker | WISH-033 | `wip/graphics` | Merged; frame rates measured ([graphics design, section 7](design/graphics.md#7-results)); release v0.7.0 |
| Sound v2: natural steps, hits, owls, night ambience, spatial reverb | WISH-032 | `wip/sound2` | Plan written, red team next; release v0.13.0 |
| Particles, audio engine, physics, CI hardening | WISH-031 | — | Planned; release v0.12.0 |
| Storyline: apprentice to heir, the illegitimate son of the last mansion's owner | WISH-039 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Five missions (three new levels), retry any mission | WISH-040 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Level layouts with foliage, nooks and shadowy places; the spooky dark house with many guards | WISH-041 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Servants who may help for an apple | WISH-042 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| 100 % line and branch coverage gate | WISH-043 (owner 2026-12-12) | `wip/quality` | Planned; release after v0.14.0 |
| End-to-end journeys for every new feature | WISH-044 (owner 2026-12-12) | `wip/quality` | Planned; release after v0.14.0 |
| More Rust checks: unused dependencies, spelling, stricter lints | WISH-045 (owner 2026-12-12) | `wip/quality` | Planned; release after v0.14.0 |
| More detailed figures, houses and props while High stays at 60 FPS or more | WISH-047 (owner 2026-12-12) | — | Planned; release after v0.14.0; until then every profiling run reports the floor of 60 FPS on High |
| Water: a creek, spring or well | WISH-048 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Breakable glass: glasses, bottles, window panes | WISH-049 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Fire arrows set straw alight; the fire dies down | WISH-050 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Moon drifts slowly, nicer moon and sky, moonlight shadows follow | WISH-051 (owner 2026-12-12) | — | Planned; release v0.13.0 |
| Night ambience: owls, crickets, wind, birds | WISH-052 (owner 2026-12-12) | `wip/sound2` (night part) | Planned; release v0.13.0 |
| Splendid items and weapons, nice use animations | WISH-053 (owner 2026-12-12) | `wip/weapons` | Planned; weapons and arrows in v0.9.0 (plan v0.8.0, D17), pickups and tools in v0.12.0 (Q57) |
| Bow draw looks wrong (defect) | WISH-054 (owner 2026-12-12) | `wip/bowstring` | Merged into `rc/v0.8.0` on 2026-12-25 (V5, `40d97ce`; review fixes `b83a62d`, [review record](reviews/v0.8.0-bow.md)); pictures and a clip of a full draw and shot looked at on a GPU; done for release v0.8.0; taken again from the release build before the tag; the hands of the defect come with WISH-058 in v0.9.0 |
| Gallery of screenshots per release (training yard) | WISH-055 (owner 2026-12-12) | `rc/v0.5.1` | Gallery up to v0.8.1; each release adds its row |
| Profiling every five commits, hot spots fixed | WISH-046 (owner 2026-12-12) | `wip/perf` | In progress: runs P1 to P9 and the one-line records P5a to P5f in `docs/performance.md` (P6 to P9 on a busy machine: builds compared in pairs only); the runs due between P7 and P8 were missed, and P8 names that; next runs every five commits on the integration branch; hot-spot fixes come in the release whose run finds them |
| README pictures show gameplay, not menus | WISH-082 (owner 2026-12-14) | `wip/media`, then `rc/v0.7.0` (C13) | Release v0.7.0: eight scenes. For v0.8.0: eleven scenes with headless checks (a drawn bow replaces the arrow in flight, Q46), taken at `ultra` without the HUD from the release build, merged and published first (D15 of plan v0.8.0) |
| The new look tuned until it is beautiful | WISH-083 (owner 2026-12-23) | `wip/look` | Merged; [review record](reviews/v0.7.0-look.md); release v0.7.0 |
| Sound plays again: the synthesized sounds reach the audio player (0.4.0 and 0.5.0 were silent) | WISH-021 (owner 2026-12-12) | `rc/v0.5.1` | Merged (`bd76fe5`); the release build is heard (S4 at `502d7e1`; 0.7.0 on `rr_silent` on 2026-12-24); listening review open; release v0.5.1 |
| Missions start with the best gear; the yard keeps its bow lesson | WISH-056 (owner 2026-12-12) | `rc/v0.5.1` | Merged (`e723cbf`), reviewed; release v0.5.1 |
| No body overlap; guards strike from arm's length | WISH-057 (owner 2026-12-12) | `wip/reach`, rebuilt on `wip/reach2` | Merged into `rc/v0.8.0` on 2026-12-25: guard side and raised arm (R1) and the thief's body (R2) (study S3), reviewed and fixed in the branch ([review record](reviews/v0.8.0-guards.md)); a let-go of a ladder inside a guard lands beside him (release candidate review, #4); release v0.8.0; first build on `wip/reach` (Q21) |
| First-person gloved hands | WISH-058 (owner 2026-12-12) | `wip/swing` | The hands on the weapon grips merged into `rc/v0.9.0` (`43087d9`, V1), release v0.9.0; the rest of the wish in v0.12.0 (Q58; plan v0.8.0, D17) |
| Weapon sway while walking, turning and breathing | WISH-059 (owner 2026-12-12) | — | Planned; release v0.12.0 |
| HUD in parchment and ink | WISH-060 (owner 2026-12-12) | — | Planned; release v0.13.0 |
| Town horizon: rooftops, a church tower, lit windows | WISH-061 (owner 2026-12-12) | — | Planned; release v0.13.0 |
| Own pickup sound for each kind of loot | WISH-062 (owner 2026-12-12) | — | Planned; release v0.12.0 |
| Wall carpets in the mansion and the warehouse office | WISH-063 (owner 2026-12-12) | — | Planned; release v0.14.0 |
| Weathered, lived-in houses: furniture, laundry, clutter, worn floors, soot | WISH-064 (owner 2026-12-12) | — | Planned; release v0.14.0; the wear of walls moved to WISH-089 (plan v0.9.0, D15) |
| Medieval houses with nooks and crannies | WISH-065 (owner 2026-12-12) | — | Planned; release v0.14.0 |
| Fallen guards lie where they fell, in varied falls | WISH-066 (owner 2026-12-12) | — | Planned; release v0.11.0 "the fight, part 4" (Q68) |
| Weapon swings that connect | WISH-067 (owner 2026-12-12) | `wip/arc` | In progress: merged into `rc/v0.9.0` (K1a to K1c, [review record](reviews/v0.9.0-hits.md)); the reach-and-tip check came with V3 (`43087d9`); release v0.9.0 |
| Combat system rethought, realistic guard attacks | WISH-068 (owner 2026-12-12) | — | Design done (0.8.0 rules settled); guard attacks in v0.11.0 (Q68) |
| Lock picking as a small game | WISH-069 (owner 2026-12-12) | — | Planned; release v0.12.0 |
| Main menu on a parchment town map in book letters | WISH-070 (owner 2026-12-12) | — | Planned; release v0.13.0 |
| Arrows wound; only a head shot kills an unaware guard | WISH-072 (owner 2026-12-12) | — | Planned; release v0.10.0 "the fight, part 3" (Q68) |
| Shot arrows stay and can be picked up | WISH-073 (owner 2026-12-12) | — | Planned; release v0.10.0 "the fight, part 3" (Q68) |
| A textured dog | WISH-074 (owner 2026-12-12) | — | Planned; release v0.12.0 |
| Every item has its own model; a key is a key | WISH-075 (owner 2026-12-12) | — | Planned; release v0.12.0 |
| A satchel to open; the player chooses what to eat | WISH-076 (owner 2026-12-12) | — | Planned; release v0.12.0 |
| Natural outdoor ground: slopes, bumps and hollows | WISH-077 (owner 2026-12-12) | — | Planned; release after v0.14.0 |
| Darker nights: more fog and torches, light only where flames glow | WISH-078 (owner 2026-12-12) | — | Planned; release v0.13.0 |
| Branch coverage raised to 99 % step by step | WISH-079 (owner 2026-12-12) | `wip/cov` | Done: the gate rose from 94 % to 99 % on 2026-12-23 (2868 of 2880 production branches, 99.58 %); the CI coverage job is green on `main` since v0.6.0 |
| Five real missions with one plot, plus the training yard | WISH-080 (owner 2026-12-12) | — | Story text in v0.7.0 (`docs/design/story.md`); mission 3 in v0.14.0, missions 4 and 5 after v0.14.0 |
| Saves in the platform data folder; an old `./saves` is still read | WISH-081 (owner 2026-12-12, Q35) | `wip/savedir` | Merged (C9); the Windows CI job passed on `wip/savedir` at `07ea6a9` (run 51475850938) ([review record](reviews/v0.7.0-savedir.md)); release v0.7.0 |
| A run told to quit soon after the start (1, 5 or 30 frames) ends cleanly (defect F-B3a) | BUG-003 (profiling 2026-12-12) | `wip/quit` | Fixed (changelog, 0.6.1); GPU and Mesa checks done; release v0.6.1 |
| A player who quits during a cold start no longer crashes the game | BUG-004 (study of Q51, 2026-12-24) | `wip/quit2` | Merged into `rc/v0.8.0` ([study record](reviews/v0.8.0-quit.md)); release v0.8.0 |
| Graphics page in the main menu; the preset is saved with the profile | WISH-084 (owner 2026-12-24, Q50) | `wip/menu` | Merged into `rc/v0.8.0`; release v0.8.0; branch review fixed ([review record](reviews/v0.8.0-menu.md)) |
| Main menu notice about an old `./saves` folder left alone | WISH-085 (owner 2026-12-24, Q52) | `wip/menu` | Merged into `rc/v0.8.0`; release v0.8.0; branch review fixed ([review record](reviews/v0.8.0-menu.md)) |
| Guards walk stairs to their posts on another floor | WISH-086 (Q66, 2026-12-25) | — | Planned; release v0.10.0 "the fight, part 3" (Q68) |
| SBOMs in SPDX and CycloneDX on every release page | WISH-087 (owner 2026-12-25) | `rc/v0.8.1` | Done, published with v0.8.1 on 2026-12-25 (`7f39e18`, `ba9b82b`); reviewed and fixed ([review record](reviews/v0.8.1-sbom.md)); changelog 0.8.1 ([plan v0.8.1](../plans/v0.8.1.md)) |
| Worn metal: slightly rusty weapons, helmets and fittings, not new gear for every guard | WISH-088 (owner 2026-12-25) | `wip/wear` | In progress: merged into `rc/v0.9.0` ([review record](reviews/v0.9.0-wear.md), [wear design](design/wear.md)); not every listed picture is named as accepted; release v0.9.0 |
| Old walls: chipped stones, cracks, damp, rust streaks, fallen plaster, rubble, moss; drawn only | WISH-089 (owner 2026-12-25) | `wip/wear` | In progress: merged into `rc/v0.9.0` ([review record](reviews/v0.9.0-wear.md), [wear design](design/wear.md)); frame time runs open; release v0.9.0 |

Review records of the merged streams (reviewed commit, findings, fixes, checks): [docs/reviews](reviews/README.md).

The WISH-023 to WISH-025 rows are in [decision record 0002](decisions/0002-owner-wishes.md).
Assumptions for WISH-023: idle means no movement input in any stance; moving or taking damage restarts the 2 s timer;
no healing while the world is paused.

## Next

1. Finish v0.9.0 ("the fight, part 2") by [plan v0.9.0](../plans/v0.9.0.md): stream C on `wip/doors`, the fire
   arrows (F1), the hit stop (V4), the weapons look list (W1), the profiling runs and the quiet frame-rate run (Q48,
   Q69), which no quiet hour allowed before 0.8.0; then B1 and B2.
2. Mutation testing only when the owner says "now we do mutation testing" (Q53).

## Open questions

Nothing waits for the owner: on 2026-12-25 the owner asked the coordinator to answer the open questions, so Q56 to Q58 and
Q60 to Q70 of [the question list](../questions.md) are decided as proposed, and the owner can still change them; Q61 to Q67 reach `main` with the release, and the release report names them to the owner: Q56 (the fight in two steps), Q57 (WISH-053 split), Q58 (gloved hands on the weapon grips), Q60
(the order of studies and streams), Q61 (the blackjack reaches 1.5 m at ±30°, and the yard stop moves 0.2 m closer), Q62
(who dies from one sword blow; v0.10.0 since plan v0.9.0 revision 2), Q63 (sprint stays free; a drawn bow slows you;
v0.11.0 since plan v0.9.0 revision 2), Q64 (Pieter's first
post moves 2 m, BUG-005), Q65 (a few fire arrows in the warehouse in 0.9.0), Q66 (guards stay on their own floor) and Q67 (what ships in 0.8.0,
what waits for 0.9.0).
Plan v0.9.0 adds Q68 (the rest of the fight in two more releases, v0.10.0 and v0.11.0), Q69 (0.9.0 may ship without
the quiet frame-rate run after 24 hours without a quiet computer), Q70 (the blackjack's reach and what you see) and
Q72 (a blow that crosses a body hits it), each with a proposed GO.
New owner inputs go into [decision record 0002](decisions/0002-owner-wishes.md) first.
