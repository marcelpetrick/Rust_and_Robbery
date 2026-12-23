# Decision record 0004: End-to-end tests, clips and the mutation gate

Purpose: record how WISH-017 (end-to-end tests) and the clip part of WISH-001 are met, and the owner decision on mutation testing.
Git history gives the timestamp of each change to this file.

## Inputs

- WISH-017 (owner): "we need the end to end tests".
- Owner decision, 2026-12-10: keep the high line coverage gate; mutation testing does not block the pipeline for now ("we need progress"); run the slow end-to-end suite once per batch of commits and in CI on every push, not after every commit. See [owner wishes](0002-owner-wishes.md).
- WISH-001: short GIF clips of the game in the documentation.

## Decisions

| ID | Decision | Rationale |
|---|---|---|
| DEC-E2E-001 | Mutation testing is informational. The `mutants` stage is no longer in the default stage list of `localPipeline.sh` (run it with `./localPipeline.sh mutants`), and the CI job "Mutation score (informational)" keeps `continue-on-error: true`. The 80 % target stays; the mutation badge was removed by the owner decision of 2026-12-11 ([owner wishes](0002-owner-wishes.md), WISH-010 and WISH-003). | Owner decision of 2026-12-10. A mutation run takes hours; in the default list it made a full local run impractical. The line and branch coverage gates stay blocking. |
| DEC-E2E-002 | The end-to-end tests are `crates/rr_game/tests/e2e_*.rs`. They start the built binary (`CARGO_BIN_EXE_rust_and_robbery`) through its normal entry point and sit behind the cargo feature `e2e` (`required-features`). The `e2e` stage runs them against the release build. | A plain `cargo test` (the per-commit `test` stage, the coverage run and the Windows job) skips them, as the owner asked. Clippy runs with `--all-features`, so they are still linted on every commit. No new dependency or tool is needed. |
| DEC-E2E-003 | Journeys that need input use `--script <file>`: timed logical actions that go through `VirtualInput` (the action layer the keyboard feeds) and `MenuNav` (the message the menu keys produce). A `report` command prints one state line for the tests to check. Script runs advance game time by exactly 1/60 s per frame. | The same input path as a player, without faking key codes. Fixed time steps make frame numbers mean the same game time on every machine, so the journeys are repeatable. |
| DEC-E2E-004 | The scripted player (`--autoplay`) also completes the mansion (Walnut Tree route) and the warehouse (Dirty Skylight route), the documented no-kill, no-knockout routes. It plays only while a level is on screen, so a run can start in the main menu. The warehouse run ends as a partial success (230 of 250 crowns, one alarm). | These routes need no fighting, so the bot stays simple. A partial success still completes the job and unlocks the next one; leaving out the strongbox keeps the bot away from Pieter's end of the office. |
| DEC-E2E-005 | Rendered smoke runs (`scripts/e2e_render.sh`) take screenshots of the yard, each weapon in hand, the main menu and one windowed frame, each run limited to 600 s. `scripts/check_png.py` (Python standard library only) rejects missing, broken, one-colour and near-black pictures. The switch `RR_E2E_RENDER` decides: unset, the stage renders when a display or `xvfb-run` is available and otherwise prints an `e2e: SKIP` line; `RR_E2E_RENDER=0` skips them on purpose where there is no GPU at all; `RR_E2E_RENDER=1` requires them, and the stage fails without a display and without `xvfb-run`. CI sets `RR_E2E_RENDER=1`, so CI never skips them. Any other value stops the stage. This replaces the earlier opt-in rule (`CI` or `RR_E2E_RENDER=1`, see [owner wishes](0002-owner-wishes.md)); the screenshots replace its rendered `--frames 120` run and its `e2e-tutorial.png` picture. Consequence: on a machine with a display or `xvfb-run` but no GPU, the `e2e` stage fails at the first picture unless `RR_E2E_RENDER=0` is set. Status: awaiting owner confirmation. | Short, bounded runs suit the slow software renderer in CI. The checker needs no new tool. A visible SKIP line keeps a skipped check from looking like a pass. |
| DEC-E2E-006 | Clips come from `./localPipeline.sh clips` (not a default stage): one rendered autoplay run with `--record <dir> --record-every 6`, cut at the lesson changes that the bot prints with their frame numbers, turned into `docs/media/{douse,sneak,bow,complete}.gif` by ffmpeg (palettegen and paletteuse, 480 px wide, 10 frames per second, at most 10 s and under 3 MB (3,000,000 bytes) each, the limit `localPipeline.sh` enforces). | Recording every 6th frame of a 60 frames per second run gives 10 frames per second of game time with a sixth of the disk use. Cutting at lesson changes keeps the clips on the action when the route changes. The stage needs a GPU and ffmpeg (already used for media, LGPL/GPL, open source), so it runs on demand. |

## Acceptance

- `./localPipeline.sh e2e` passes: every `e2e_*` test passes, the checker's self-test passes, and the rendered runs pass or print the SKIP line.
- The CI job "End-to-end journeys (Linux)" passes on every push and pull request.
- The journey list with test names is in the [end-to-end plan](../testing/e2e-plan.md).
