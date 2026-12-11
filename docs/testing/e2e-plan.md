# End-to-end test plan

Purpose: list every user journey of Rust & Robbery that an end-to-end test must cover, say how each one runs, and show which ones exist today. Requirement: WISH-017. The requirement IDs come from [the vision](../vision.md#22-software-and-game-requirements-specification-srs) and [the owner wishes](../decisions/0002-owner-wishes.md).

## 1. Terms

- **End-to-end test (E2E):** starts the built game through its normal entry point, the `rust_and_robbery` binary, follows a complete player journey and checks the final result and the exit code.
- **Headless run:** the game runs its rules without a window or a graphics card: `--headless`. A scripted player (`--autoplay`) presses the keys.
- **Rendered smoke run:** the game draws real frames on Linux under a virtual display (`xvfb-run`) or into an offscreen image (`--offscreen`), saves a screenshot (`--screenshot <path>`) and exits.
- **In-process journey test:** a `cargo test` that builds the real game plugins inside the test process and drives them frame by frame. It is faster than an E2E run but does not start the binary. Where only such a test exists, the status says so.
- **Status:** **Exists** (an automated check runs today), **Partial** (part of the journey is checked, the gap is named), **Planned** (no check yet).

## 2. When the suite runs

| Where | When | Command |
|---|---|---|
| Local | Once per batch of commits, before you push. Not after every small commit: the suite builds a release binary and renders frames, which takes minutes. | `./localPipeline.sh e2e` (it builds the release binary when it is missing; run `./localPipeline.sh build e2e` to rebuild it first) |
| Local, every commit | The fast stages only. They include the in-process journey tests. | `./localPipeline.sh fmt clippy test` |
| CI | Every push and every pull request, job "Build, test, lint and E2E (Linux)" in `.github/workflows/ci.yml`. | `./localPipeline.sh tools fmt clippy test doc build e2e ...` |

How to see that the run is complete: the last line printed is `==== PIPELINE PASSED ====` and the exit code is 0. In CI, the screenshot is uploaded as the artifact `e2e-screenshot`.

## 3. How to run one journey by hand

1. Build the game: `cargo build -p rr_game --release --locked`. Done when `target/release/rust_and_robbery` exists.
2. Run the tutorial headless: `target/release/rust_and_robbery --headless --autoplay --save-dir target/e2e-saves`. Done when the last line starts with `autoplay: mission complete` and `echo $?` prints 0.
3. Run a rendered smoke run on a machine without a display: `xvfb-run -a -s "-screen 0 1280x720x24" target/release/rust_and_robbery --autoplay --save-dir target/e2e-saves --screenshot target/reports/e2e-tutorial.png`. Done when the PNG exists and is not empty.

## 4. Journey list

| ID | Journey | Requirements | Runner | Status |
|---|---|---|---|---|
| E2E-001 | Tutorial completed by the scripted player | TUT-001, TUT-003, TUT-004, UI-003 | Rendered (binary); headless (in-process) | Exists |
| E2E-002 | Start → main menu → New game → tutorial complete | WISH-016, TUT-001 | Headless | Planned |
| E2E-003 | Continue from the newest quicksave | WISH-016, UI-003, UI-006 | Headless | Planned |
| E2E-004 | Mission select respects the lock order | WISH-016, PRD-003, MSN-001 | Headless | Partial |
| E2E-005 | Main menu Quit and New game confirmation | WISH-016 | Headless | Planned |
| E2E-006 | Mansion completed | WISH-005, MSN-001, MSN-003, PRD-004 | Headless and rendered | Planned |
| E2E-007 | Warehouse completed | WISH-005, PRD-003 | Headless and rendered | Planned |
| E2E-008 | Death and reload | UI-003, HLT-001 | Headless | Partial |
| E2E-009 | Damaged save shows a message | UI-006 | Headless | Partial |
| E2E-010 | F5 quicksave and F9 quickload round trip | UI-003, UI-005, UI-006 | Rendered (binary, inside E2E-001); headless (in-process) | Exists |
| E2E-011 | Pause menu Quit exits the game | BUG-001 | Headless | Partial |
| E2E-012 | Walking reveals the map | UI-001 | Headless | Partial |
| E2E-013 | Journal shows the current task | WISH-015 | Headless and rendered | Planned |
| E2E-014 | Sword drawn and used | WPN-009, WPN-010, CTRL-002 | Rendered | Planned |
| E2E-015 | Blackjack drawn and used | WPN-001, CTRL-002 | Rendered | Planned |
| E2E-016 | Bow drawn and each arrow type used | WPN-002 to WPN-008, TUT-004 | Rendered | Planned |
| E2E-017 | A cat calms down | WISH-006 | Headless | Planned |
| E2E-018 | A dog eats meat | WISH-007 | Headless | Planned |
| E2E-019 | First-encounter notes appear once | WISH-008 | Headless | Planned |
| E2E-020 | Command-line errors exit with code 2 and usage | ENG-010 | Binary only | Partial |
| E2E-021 | Rendered frames are not blank | ENG-010, TEC-003 | Rendered | Partial |

## 5. Journeys

Each journey lists its entry point, the steps, the expected result and the failure paths that the test must also check.

### E2E-001 Tutorial completed by the scripted player

- Entry point: `rust_and_robbery --autoplay --save-dir <dir> --screenshot <png>` under `xvfb-run` (rendered). Planned: the same with `--headless` instead of `--screenshot`.
- Steps: the scripted player walks every tutorial step, quicksaves and quickloads once, lifts the purse and leaves by the gate.
- Expected: exit code 0; the last line starts with `autoplay: mission complete` and names time, loot, reward, alarms and the quickload.
- Failure paths: the player dies or the frame limit runs out: exit code 1 and a line that says why.
- Evidence today: the rendered binary run in the `e2e` stage of `localPipeline.sh`; the headless journey as the in-process test `autoplay_completes_the_tutorial_headless` (`crates/rr_game/tests/autoplay_tutorial.rs`). No headless binary run yet.

### E2E-002 Start → main menu → New game → tutorial complete

- Entry point: `rust_and_robbery --headless --autoplay --save-dir <empty dir>` after the main menu screen exists, with the scripted player choosing menu entries.
- Steps: launch with an empty profile; the menu appears (or not, see the open TUT-001 decision in [the menu design](../design/menu.md#6-decision-tut-001-and-the-start-screen)); choose New game; complete the tutorial.
- Expected: exit code 0; the profile file in the save folder lists `tutorial` as completed and has a best run for it.
- Failure paths: Continue is disabled with an empty profile; New game with an existing profile asks "Start over?" first.
- Evidence today: menu rules in `rr_core::menu` tests. The game screen does not exist yet.

### E2E-003 Continue from the newest quicksave

- Entry point: headless run with a save folder that holds a quicksave from an earlier run.
- Steps: first run: start the tutorial, quicksave (F5), quit. Second run: the menu starts on Continue; choose it.
- Expected: the world matches the quicksave: player position, items, guards and lights (UI-005).
- Failure paths: without a quicksave, Continue is skipped by the navigation; a damaged quicksave shows the message of E2E-009 and stays in the menu.

### E2E-004 Mission select respects the lock order

- Entry point: headless run with a prepared profile in the save folder.
- Steps: for each profile (none completed, tutorial completed, all completed) open Missions and try to start every row.
- Expected: only completed missions and the next mission start; a locked row shows its reason and starts nothing.
- Failure paths: a profile with missions out of order is refused with a message (`ProfileError::OutOfOrder`).
- Evidence today: rules only, in `rr_core`: `menu::tests::mission_rows_follow_campaign_order_and_lock_rules`, `menu::tests::missions_page_wraps_and_starts_playable_jobs_only`, `campaign::profile::tests::completed_missions_must_follow_campaign_order`.

### E2E-005 Main menu Quit and New game confirmation

- Entry point: headless run with a profile that has progress.
- Steps: choose New game, answer No; choose New game, answer Yes; then from the menu press Back and Confirm.
- Expected: No keeps the profile; Yes resets it and starts the tutorial; Back then Confirm quits with exit code 0.
- Failure paths: Back on "Start over?" acts as No.

### E2E-006 Mansion completed

- Entry point: `rust_and_robbery --headless --autoplay --mission mansion --save-dir <dir>`. Today `--mission` builds the level, but `--autoplay` only knows the tutorial.
- Steps: the scripted player follows one documented route of [the mission design](../design/missions.md), takes the Silver Reliquary Box and reaches the turnip cart.
- Expected: exit code 0; the completion line names the mission and the reward; the profile lists `mansion` as completed.
- Failure paths: leaving without the box does not complete the mission; an alarm does not change the reward (PRD-007).

### E2E-007 Warehouse completed

- Entry point: `rust_and_robbery --headless --autoplay --mission warehouse --save-dir <dir>`, with a profile in which the mansion is completed.
- Steps: the scripted player follows one documented route of [the mission design](../design/missions.md), takes the Harbour Toll Seal from the guild office and reaches the rowing boat at the quay steps.
- Expected: exit code 0; the completion line names the mission and the reward; the profile lists `warehouse` as completed and has a best run for it.
- Failure paths: reaching the boat without the seal does not complete the mission; starting the warehouse with a profile in which the mansion is not completed is refused (locked).

### E2E-008 Death and reload

- Entry point: headless run with a scenario that makes the player fall to death.
- Steps: quicksave, die, read the death screen, quickload.
- Expected: the death screen names the cause; after F9 the player is alive at the quicksave position.
- Failure paths: F9 without a quicksave shows "No quicksave yet." and stays on the death screen.
- Evidence today: in-process test `savegame::tests::death_can_be_undone_by_loading`. No binary run.

### E2E-009 Damaged save shows a message

- Entry point: headless run with a save folder that holds a cut-off or garbled `quicksave-tutorial.json` (one quicksave file per mission).
- Steps: press F9.
- Expected: a message says the save is damaged; the game keeps running and the file is not overwritten.
- Failure paths: a save of another version gives the version message.
- Evidence today: `savegame::tests::reading_tells_missing_damaged_and_unreadable_apart` in `rr_game` and the `rr_core::save` tests. No binary run.

### E2E-010 F5 quicksave and F9 quickload round trip

- Entry point: the rendered binary run of E2E-001 (the scripted player quicksaves and quickloads once), and an in-process test.
- Steps: walk, change the world (pick up an item, open a door, put out a light), press F5, change the world again, press F9.
- Expected: guards, items, lights, doors, mission progress and time match the moment of F5; the E2E-001 completion line reports the quickload.
- Failure paths: F9 without a quicksave shows "No quicksave yet." and changes nothing; a damaged quicksave is E2E-009.
- Evidence today: `quicksave_and_quickload_round_trip_the_world` (`crates/rr_game/tests/gameplay.rs`) compares the world; the binary run checks only the completion line.

### E2E-011 Pause menu Quit exits the game

- Entry point: `rust_and_robbery --headless` with the scripted player, once for a mouse click and once for the keyboard.
- Steps: press Esc to open the pause menu; choose Quit.
- Expected: the process exits with code 0 within a few frames (BUG-001).
- Failure paths: Esc again closes the pause menu and the game goes on; the Quit key does nothing outside the pause menu.
- Evidence today: unit tests `screens::tests::the_pause_menu_resumes_restarts_and_quits` and `the_quit_key_leaves_only_from_the_menu`. No binary run that checks the exit code.

### E2E-012 Walking reveals the map

- Entry point: in-process test today; planned: headless binary run of the scripted player.
- Steps: open the map at the start; walk through two rooms; open the map again; quicksave and quickload; open the map again.
- Expected: cells the player walked through are revealed, others stay hidden; the reveal state is the same after the quickload.
- Failure paths: a map opened before any walking shows only the start area.
- Evidence today: in-process test `walking_reveals_the_map` (`crates/rr_game/tests/gameplay.rs`). The save and load part and the binary run are planned.

### E2E-013 Journal shows the current task

- Entry point: headless run of the scripted player in the tutorial; rendered run with `--screenshot` for the picture.
- Steps: press J at the start of the tutorial, after the first step, and after the purse is lifted.
- Expected: the active objective with a hint that names the real key bindings, the optional objectives, and done items ticked (WISH-015). The rendered run saves a screenshot of the open journal that passes E2E-021.
- Failure paths: J again closes the journal; the journal does not pause guards unless the pause menu is open.

### E2E-014 to E2E-016 Weapons drawn and used

- Entry point: rendered run with `--screenshot`, one run per weapon, with a scenario that gives the weapon and places a target.
- Steps: select the weapon by its number key, draw it, use it on the target.
- Expected: sword: the hit connects and the target reacts (WPN-009). Blackjack: an unaware guard is knocked out, not killed (WPN-001). Bow: draw, hold and release; one shot per arrow type: broadhead, water (a flame goes out), fire, blunt, poison (delayed effect). Each run saves a screenshot of the drawn weapon in the player's hands (the viewmodel); the image passes the check of E2E-021.
- Failure paths: an empty slot number does nothing; a bow without arrows does not fire.

### E2E-017 A cat calms down

- Entry point: headless run with a scenario that places the player near a cat.
- Steps: run close to the cat, then stand still near it.
- Expected: the cat hisses or screams, which is a noise event guards can hear; while the player waits, the cat calms; when calm it may rub on the player's legs.
- Failure paths: a guard in hearing range investigates the scream; a leg rub never happens while the cat is annoyed.

### E2E-018 A dog eats meat

- Entry point: headless run with a scenario that places the player and a piece of meat near a dog.
- Steps: approach the dog until it is suspicious, then drop or throw the meat.
- Expected: the dog barks (a noise event), goes to the meat, eats it and calms down.
- Failure paths: without meat the dog keeps barking and guards come to look; the meat is used up once eaten.

### E2E-019 First-encounter notes appear once

- Entry point: headless run with a scenario that has a cat and a dog.
- Steps: meet a cat, then a dog, then a second cat; quicksave and quickload; meet a cat again.
- Expected: one note per animal kind, shown once, also after loading (WISH-008).
- Failure paths: an animal behind a wall or out of range does not trigger the note.

### E2E-020 Command-line errors exit with code 2 and usage

- Entry point: the binary with bad arguments, for example `--frames abc`, `--mission häuschen 🏠`, `--headless --screenshot a.png`, an unknown flag.
- Expected: exit code 2; standard error shows the error line and the usage line; no window opens.
- Evidence today: the parser unit tests in `crates/rr_game/src/cli.rs` check every message, including non-Latin text and emoji. No test runs the binary and checks the exit code.

### E2E-021 Rendered frames are not blank

- Entry point: every rendered run that saves a screenshot (E2E-001, E2E-013 to E2E-016).
- Steps: run the game with `--screenshot <png>`; then run the pixel check on the file.
- Expected: the PNG exists, has the requested size and is not blank: its pixels are not all one colour and not all near black.
- Failure paths: a missing file, a zero-byte file, a black frame or a one-colour frame fails the `e2e` stage with the file name in the message.
- Evidence today: the `e2e` stage checks only that the file is not empty (`test -s`). The pixel check is planned as a Python script under `scripts/` that the `e2e` stage calls for every screenshot.

## 6. Planned work, in order

1. Profile load and save in the game (`rr_core::campaign::Profile` is not yet written to disk). E2E-002 to E2E-007 depend on a profile file.
2. Pixel check for screenshots (E2E-021), then add it to every rendered run.
3. Binary checks for exit codes: CLI errors (E2E-020) and pause menu Quit (E2E-011).
4. Main menu screen in the game, then E2E-002 to E2E-005.
5. Mission routes for the scripted player, then E2E-006 and E2E-007.
6. A scenario option for focused runs (death, damaged save, weapons, animals): E2E-008, E2E-009 and E2E-013 to E2E-019.

Each new check is added to the `e2e` stage of `localPipeline.sh`, so CI and the local run stay the same. Update the status column in section 4 in the same commit as the check.
