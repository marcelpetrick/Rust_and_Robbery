# End-to-end test plan

Purpose: list every user journey of Rust & Robbery that an end-to-end test must cover, say how each one runs, and show which ones exist today. Requirement: WISH-017. The requirement IDs come from [the vision](../vision.md#22-software-and-game-requirements-specification-srs) and [the owner wishes](../decisions/0002-owner-wishes.md).

## 1. Terms

- **End-to-end test (E2E):** starts the built game through its normal entry point, the `rust_and_robbery` binary, follows a complete player journey and checks the final result and the exit code.
- **Headless run:** the game runs its rules without a window or a graphics card: `--headless`. A scripted player (`--autoplay`) presses the keys, or an input script (`--script <file>`, see section 3) does.
- **Input script:** a text file of timed logical actions (`10 menu confirm`, `40 press quicksave`). It goes through the same action layer as the keyboard. Its `report` command prints one state line that a test can check.
- **Rendered smoke run:** the game draws real frames on Linux under a virtual display (`xvfb-run`) or into an offscreen image (`--offscreen`), saves a screenshot (`--screenshot <path>`) and exits.
- **In-process journey test:** a `cargo test` that builds the real game plugins inside the test process and drives them frame by frame. It is faster than an E2E run but does not start the binary. Where only such a test exists, the status says so.
- **Status:** **Exists** (an automated check runs today), **Partial** (part of the journey is checked, the gap is named), **Planned** (no check yet).

## 2. When the suite runs

| Where | When | Command |
|---|---|---|
| Local | Once per batch of commits, before you push. Not after every small commit: the suite builds a release binary and renders frames, which takes minutes. | `./localPipeline.sh e2e` |
| Local, every commit | The fast stages only. They include the in-process journey tests (`tests/autoplay_*.rs`, `tests/gameplay.rs`, `tests/missions.rs`). | `./localPipeline.sh fmt clippy test` |
| CI | Every push and every pull request, job "End-to-end journeys (Linux)" in `.github/workflows/ci.yml`. It starts after the job "Build, test and lint (Linux)" passes. | `./localPipeline.sh e2e` |

The `e2e` stage does three things:

1. It runs the end-to-end tests `crates/rr_game/tests/e2e_*.rs` against the release binary: `cargo test -p rr_game --release --locked --features e2e --test 'e2e_*'`. The tests sit behind the cargo feature `e2e`, so a plain `cargo test` (the per-commit `test` stage) skips them.
2. It checks the blank-frame checker on made-up pictures: `python3 -I scripts/check_png.py --self-test`.
3. It runs the rendered smoke runs (`scripts/e2e_render.sh target/release/rust_and_robbery target/reports/render`) as the switch `RR_E2E_RENDER` says. The stage reads it before the long build:
   - Unset: it renders when a display or `xvfb-run` is available. Otherwise it prints a line that starts with `e2e: SKIP`.
   - `RR_E2E_RENDER=0`: it never renders and prints the `e2e: SKIP` line. Use it on a machine with `xvfb-run` but no GPU at all.
   - `RR_E2E_RENDER=1`: it must render. Without a display and without `xvfb-run`, the stage fails with `e2e: RR_E2E_RENDER=1 needs a display or xvfb-run`. CI sets `RR_E2E_RENDER=1`, so a CI run never skips the rendered runs.
   - Any other value: the stage fails with `e2e: RR_E2E_RENDER must be unset, 0 or 1`.

How to see that the run is complete: the last line printed is `==== PIPELINE PASSED ====` and the exit code is 0. In CI, the screenshots are uploaded as the artifact `e2e-render`.

## 3. How to run one journey by hand

1. Build the game: `cargo build -p rr_game --release --locked`. Done when `target/release/rust_and_robbery` exists.
2. Run the tutorial headless: `target/release/rust_and_robbery --headless --autoplay --save-dir target/e2e-saves`. Done when the last line starts with `autoplay: mission complete | mission tutorial` and `echo $?` prints 0.
3. Run a mission the same way: add `--mission mansion` or `--mission warehouse`.
4. Run one end-to-end test file: `cargo test -p rr_game --release --features e2e --test e2e_menu`. Done when the summary says `test result: ok`.
5. Run the rendered smoke runs on a machine with a GPU: `scripts/e2e_render.sh target/release/rust_and_robbery`. Done when the last line is `e2e_render: all pictures passed`. These pictures are checks only: they do not replace the documentation pictures in `docs/screenshots/`, which have other names and poses. To refresh those, use the commands of the screenshot table in [the manual](../user_manual.md#screenshots), section 16.

### Input scripts

`--script <file>` plays a text file of timed commands. Each line is `<frame> <command> [<word>]`. Frames count from the start of the run; game time moves one 60th of a second per frame. Lines starting with `#` are comments.

| Command | Effect |
|---|---|
| `press <action>` | Holds the action for one frame. |
| `hold <action>`, `release <action>` | Holds the action until it is released. |
| `menu up`, `menu down`, `menu confirm`, `menu back` | Sends one menu key. |
| `report` | Prints `script: frame … \| screen … \| mission … \| phase … \| paused … \| at x,y,z \| notice … \| bark … \| menu notice … \| journal open or closed \| journal note … \| quality … \| saves notice …`. `quality` is the graphics preset in use (WISH-084); `saves notice` is the main menu's line about old saves, or `none` (WISH-085). |
| `journal` | Prints the journal of the running mission, one line per entry that starts with `journal:`, with `[x]` done, `[>]` now and `[ ]` open. Works with `--autoplay` too. |
| `exit` | Ends the run with exit code 0. |

Action names: `forward`, `back`, `left`, `right`, `jump`, `crouch`, `sprint`, `lean-left`, `lean-right`, `interact`, `attack`, `cancel`, `slot-1` to `slot-3`, `next-arrow`, `previous-arrow`, `eat`, `throw-meat`, `map`, `inventory` (the objectives panel), `journal`, `quicksave`, `quickload`, `restart`, `debug-overlay`, `pause`, `quit`.

Add `--menu main` to start in the main menu. With `--autoplay` as well, the script drives the menus and the scripted player plays once a level is on screen. Example: `target/release/rust_and_robbery --headless --menu main --autoplay --script newgame.txt --save-dir /tmp/rr` with `newgame.txt` holding `10 menu confirm` and `20 menu confirm` starts a new game, confirms the briefing and plays the tutorial.

A bad script stops the game before it starts: exit code 2 and a message that names the file and the line.

## 4. Journey list

| ID | Journey | Requirements | Runner | Status |
|---|---|---|---|---|
| E2E-001 | Tutorial completed by the scripted player | TUT-001, TUT-003, TUT-004, UI-003 | Headless (binary and in-process) | Exists |
| E2E-002 | Start → main menu → New game → tutorial complete | WISH-016, TUT-001 | Headless (binary) | Exists |
| E2E-003 | Continue from the newest quicksave | WISH-016, UI-003, UI-006 | Headless (binary) | Exists |
| E2E-004 | With free choice off, mission select respects the lock order | WISH-016, WISH-036, PRD-003, MSN-001 | Headless (binary) | Exists |
| E2E-005 | Main menu Quit and New game confirmation | WISH-016 | Headless (binary) | Exists |
| E2E-006 | Mansion completed | WISH-005, MSN-001, MSN-003, PRD-004 | Headless (binary and in-process) | Exists |
| E2E-007 | Warehouse completed | WISH-005, PRD-003 | Headless (binary and in-process) | Partial |
| E2E-008 | Death and reload | UI-003, HLT-001 | Headless (binary) | Partial |
| E2E-009 | Damaged save shows a message | UI-006 | Headless (binary) | Exists |
| E2E-010 | F5 quicksave and F9 quickload round trip | UI-003, UI-005, UI-006 | Headless (binary, inside E2E-001; in-process) | Exists |
| E2E-011 | Pause menu Quit exits the game | BUG-001 | Headless (binary) | Exists |
| E2E-012 | Walking reveals the map | UI-001 | Headless (in-process) | Partial |
| E2E-013 | Journal shows the current task | WISH-015 | Headless (binary and in-process) and rendered | Exists |
| E2E-014 | Sword drawn and used | WPN-009, WPN-010, CTRL-002 | Rendered | Partial |
| E2E-015 | Blackjack drawn and used | WPN-001, CTRL-002 | Rendered | Partial |
| E2E-016 | Bow drawn and each arrow type used | WPN-002 to WPN-008, TUT-004 | Rendered | Partial |
| E2E-017 | A cat calms down | WISH-006 | Headless | Planned |
| E2E-018 | A dog eats meat | WISH-007 | Headless | Planned |
| E2E-019 | First-encounter notes appear once | WISH-008 | Headless | Planned |
| E2E-020 | Command-line errors exit with code 2 and usage | ENG-010 | Binary only | Exists |
| E2E-021 | Rendered frames are not blank | ENG-010, TEC-003, WISH-033 | Rendered | Exists |
| E2E-022 | The game says which build runs | WISH-025 | Binary only | Exists |
| E2E-023 | The About page opens the project page | WISH-028 | Headless (binary) and rendered | Exists |
| E2E-024 | Free choice: a fresh profile takes the warehouse from the job board | WISH-036, PRD-003 | Headless (binary) | Exists |
| E2E-025 | Saves go to the platform data folder; an old `saves` folder is still used | WISH-081 | Headless (binary) | Exists |
| E2E-026 | The Graphics page switches the preset at once and keeps it | WISH-084 | Headless (binary) | Exists |
| E2E-027 | The main menu names an old `saves` folder left alone | WISH-085 | Headless (binary) | Exists |

The automated checks per journey:

| ID | Automated check (file: test) |
|---|---|
| E2E-001 | `e2e_tutorial.rs`: `the_scripted_player_completes_the_tutorial`; `e2e_cli.rs`: `an_autoplay_run_cut_short_fails_with_code_1`; in-process `autoplay_tutorial.rs`: `autoplay_completes_the_tutorial_headless` |
| E2E-002 | `e2e_menu.rs`: `new_game_from_the_main_menu_plays_the_tutorial` |
| E2E-003 | `e2e_saves.rs`: `continue_resumes_the_newest_quicksave` |
| E2E-004 | `e2e_menu.rs`: `with_free_choice_off_the_job_board_starts_only_unlocked_jobs` |
| E2E-005 | `e2e_menu.rs`: `new_game_asks_before_wiping_progress`, `back_then_confirm_quits_from_the_main_menu` |
| E2E-006 | `e2e_missions.rs`: `the_scripted_player_completes_the_mansion`, `reaching_the_cart_without_the_box_completes_nothing`; in-process `autoplay_missions.rs`: `autoplay_completes_the_mansion_headless` |
| E2E-007 | `e2e_missions.rs`: `the_scripted_player_completes_the_warehouse`, `with_free_choice_off_a_finished_job_out_of_campaign_order_still_counts`, `with_free_choice_a_job_out_of_campaign_order_is_recorded`; in-process `autoplay_missions.rs`: `autoplay_completes_the_warehouse_headless` |
| E2E-008 | `e2e_saves.rs`: `a_deadly_fall_shows_the_death_screen_until_restart` |
| E2E-009 | `e2e_saves.rs`: `a_damaged_quicksave_is_reported_and_kept` |
| E2E-010 | `e2e_tutorial.rs`: `the_scripted_player_completes_the_tutorial` (`quickload ok`); in-process `gameplay.rs`: `quicksave_and_quickload_round_trip_the_world` |
| E2E-011 | `e2e_saves.rs`: `quit_ends_the_game_only_from_the_pause_menu` |
| E2E-012 | in-process `gameplay.rs`: `walking_reveals_the_map` |
| E2E-013 | `e2e_journal.rs`: `j_opens_the_journal_over_the_stopped_game_and_j_or_esc_close_it`, `the_journal_ticks_lessons_off_as_the_scripted_player_learns_them`, `the_journal_can_open_at_start_over_any_mission` (`--menu journal`); in-process `journal.rs`: `tutorial_lessons_tick_off_in_the_journal`, `taking_the_reliquary_ticks_the_target_in_the_mansion`; `scripts/e2e_render.sh`: screenshot `journal.png`, checked by `scripts/check_png.py` in the CI `e2e` job (CI log not checked here); the documentation picture `docs/screenshots/journal.png` was rendered again from the 0.5.2 release build with the manual's `--menu journal` command and matched the committed picture ([media record of v0.5.2](../reviews/v0.5.2-media.md), RMSE 0.16 %) |
| E2E-014 to E2E-016 | `scripts/e2e_render.sh`: screenshots of every weapon pose (`sword.png`, `sword-windup.png`, `sword-swing.png`, `sword-thrust.png`, `blackjack-windup.png`, `blackjack-swing.png`, `bow-halfdraw.png`, `bow-draw.png`); in-process: `equipment::tests::a_blow_lands_at_its_contact_not_at_the_press`, `number_keys_choose_arrows_and_take_up_the_bow`, `drawing_creaks_up_and_a_weak_release_dry_fires`, `a_loosed_fire_arrows_light_sticks_lights_around_and_burns_down` |
| E2E-020 | `e2e_cli.rs`: `bad_arguments_exit_with_code_2_and_the_usage_line`, `a_frame_limited_headless_run_exits_cleanly` |
| E2E-021 | `scripts/e2e_render.sh` with `scripts/check_png.py` (eighteen pictures and four recorded frames); the checker's own `--self-test` |
| E2E-022 | `e2e_cli.rs`: `the_version_flag_prints_the_build_and_exits`, `a_frame_limited_headless_run_exits_cleanly` |
| E2E-023 | `e2e_menu.rs`: `the_about_page_is_reached_by_keys_and_opens_the_project_page`, `the_about_page_opens_from_the_command_line`; `scripts/e2e_render.sh`: `about.png` |
| E2E-024 | `e2e_menu.rs`: `a_fresh_profile_takes_the_warehouse_from_the_job_board`, `the_free_choice_row_switches_the_setting_and_seals_the_board` |
| E2E-025 | `e2e_cli.rs`: `without_save_dir_the_platform_folder_keeps_the_save_for_the_next_run`, `an_old_saves_folder_is_used_while_the_platform_folder_is_empty`, `a_platform_folder_that_cannot_be_made_falls_back_to_saves`, `a_closed_stderr_does_not_stop_the_game`, `a_closed_stdout_does_not_stop_the_game` |
| E2E-026 | `e2e_menu.rs`: `the_graphics_page_switches_the_preset_at_once_and_keeps_it`, `a_damaged_preset_starts_at_high_and_keeps_the_career` |
| E2E-027 | `e2e_cli.rs`: `the_menu_names_an_old_saves_folder_left_alone` |

## 5. Journeys

Each journey lists its entry point, the steps, the expected result and the failure paths that the test must also check.

### E2E-001 Tutorial completed by the scripted player

- Entry point: `rust_and_robbery --headless --autoplay --save-dir <dir>`.
- Steps: the scripted player learns the 11 lessons in order, quicksaves and quickloads once, takes the lucky spoon and leaves by the gate unseen.
- Expected: exit code 0; the last line starts with `autoplay: mission complete | mission tutorial` and names time, loot, reward, alarms and the quickload; one line per lesson with its frame number, in lesson order (a lesson done early is logged in the same frame as the lesson after it, so the frame numbers never fall but may repeat); `quicksave-tutorial.json` and `profile.json` (tutorial completed, with a best run) in the save folder.
- Failure paths: the player dies or the frame limit runs out: exit code 1 and a line that says why.
- Evidence today: `e2e_tutorial.rs` and `e2e_cli.rs` (binary, the frame-limit failure path); the in-process test `autoplay_completes_the_tutorial_headless`. The player-dies path is checked only by the unit rules of the result line.

### E2E-002 Start → main menu → New game → tutorial complete

- Entry point: `rust_and_robbery --headless --menu main --autoplay --script <file> --save-dir <empty dir>`.
- Steps: launch with an empty profile; the main menu appears with New game selected; Confirm (New game, no question with an empty profile); Confirm on the tutorial briefing; the scripted player completes the tutorial.
- Expected: exit code 0; the reports show the main menu, then the tutorial briefing; the profile file in the save folder lists `tutorial` as completed.
- Failure paths: Continue is disabled with an empty profile (the menu starts on New game); New game with an existing profile asks "Start over?" first (E2E-005); a script that never leaves the menu ends after two minutes of game time with a `FAILED` line and exit code 1 (`autoplay::tests::a_run_that_never_reaches_a_level_fails_in_time`).
- Evidence today: `e2e_menu.rs`: `new_game_from_the_main_menu_plays_the_tutorial`.

### E2E-003 Continue from the newest quicksave

- Entry point: two headless runs with one save folder and an input script each.
- Steps: first run (`--mission tutorial`): walk forward, quicksave (F5), report, exit. Second run (`--menu main`): the menu starts on Continue; choose it; report.
- Expected: the second run is in the tutorial level, playing, within 5 cm of the position reported at the quicksave. The full world comparison (items, guards, lights, UI-005) is the in-process test of E2E-010.
- Failure paths: without a quicksave, Continue is skipped by the navigation (rules test); a damaged quicksave shows the message of E2E-009 and stays in the menu (`a_damaged_quicksave_is_reported_and_kept`).
- Evidence today: `e2e_saves.rs`: `continue_resumes_the_newest_quicksave`.

### E2E-004 With free choice off, mission select respects the lock order

- Entry point: `rust_and_robbery --headless --menu main --script <file>` with a prepared profile in the save folder that has free choice of jobs off (`"free_choice": false`).
- Steps: open Missions; with nothing completed try the mansion; with the tutorial completed try the mansion and the warehouse.
- Expected: the next mission opens its briefing; a locked row starts nothing and the main menu screen stays up.
- Failure paths: a profile that repeats a mission or lists missions out of campaign order is refused (`ProfileError::OutOfOrder`), and so is one with a repeated best run or a best run for a job never completed (`ProfileError::BadBestRuns`): rules test only.
- Evidence today: `e2e_menu.rs`: `with_free_choice_off_the_job_board_starts_only_unlocked_jobs`; rules in `rr_core`: `menu::tests::mission_rows_follow_campaign_order_and_lock_rules`, `menu::tests::missions_page_wraps_and_starts_playable_jobs_only`, `campaign::profile::tests::completed_missions_must_be_distinct_and_in_campaign_order`. The locked reason on screen is not checked by a binary run.

### E2E-005 Main menu Quit and New game confirmation

- Entry point: `rust_and_robbery --headless --menu main --script <file>` with a profile that has progress.
- Steps: choose New game, answer No; choose New game, press Back; choose New game, answer Yes; in another run press Back and Confirm on the main page.
- Expected: No and Back keep the profile and the main menu; Yes resets the profile and opens the tutorial briefing; Back then Confirm quits with exit code 0 (the run has no frame limit, so only Quit can end it in time).
- Failure paths: Back on "Start over?" acts as No.
- Evidence today: `e2e_menu.rs`: `new_game_asks_before_wiping_progress`, `back_then_confirm_quits_from_the_main_menu`.

### E2E-006 Mansion completed

- Entry point: `rust_and_robbery --headless --autoplay --mission mansion --save-dir <dir>`, with a profile in which the tutorial is completed.
- Steps: the scripted player follows the Walnut Tree route of [the mission design](../design/missions.md): over the ivy, across the garden behind Henrike, up the walnut tree, through the study window; it pinches the desk candle, takes the Silver Reliquary Box, the inkwell and the petty cash, and goes back the same way to the turnip cart.
- Expected: exit code 0; the completion line names the mission and the reward; the profile lists `mansion` as completed and has a best run for it.
- Failure paths: reaching the cart without the box does not complete the mission (`reaching_the_cart_without_the_box_completes_nothing`). That an alarm does not change the reward (PRD-007) is a rules test in `rr_core` only.
- Evidence today: `e2e_missions.rs` and the in-process `autoplay_missions.rs`. The route is in `crates/rr_game/src/autoplay/routes.rs`.

### E2E-007 Warehouse completed

- Entry point: `rust_and_robbery --headless --autoplay --mission warehouse --save-dir <dir>`, with a profile in which the mansion is completed.
- Steps: the scripted player follows the Dirty Skylight route of [the mission design](../design/missions.md): along the dark water's edge, up the drainpipe, across the roof behind Matthias, down the skylight rope while Pieter walks away; it pinches the desk candle, takes the Harbour Toll Seal and the astrolabe, climbs out and reaches the rowing boat at the quay steps.
- Expected: exit code 0; the completion line names the mission and the reward; the profile lists `warehouse` as completed and has a best run for it.
- Failure paths: with free choice off, the job board does not start the warehouse while the mansion is not completed (E2E-004). A warehouse run started another way (here `--mission`) still counts once finished, because a finished job always counts (MENU-A10 in [the menu design](../design/menu.md)): `with_free_choice_off_a_finished_job_out_of_campaign_order_still_counts`.
- Evidence today: `e2e_missions.rs` and the in-process `autoplay_missions.rs`.
- Gaps (why Partial): "reaching the boat without the seal does not complete the mission" has no binary run (the boat is far from the start and Sigrun walks the quay). The route meets one alarm on the way and takes 230 of the 250 crowns, so the run ends as a partial success.

### E2E-008 Death and reload

- Entry point: `rust_and_robbery --headless --mission tutorial --spawn -4,40,-5,0 --script <file>`: the player starts 40 m above the yard.
- Steps: fall and die; press F9 without a quicksave; press R.
- Expected: the phase is `dead` after the landing; F9 shows "No quicksave yet." and the phase stays `dead`; R restarts the run (phase `playing`, back at the start position).
- Failure paths: F9 without a quicksave stays on the death screen.
- Evidence today: `e2e_saves.rs`: `a_deadly_fall_shows_the_death_screen_until_restart`; in-process `savegame::tests::death_can_be_undone_by_loading`.
- Gaps (why Partial): quicksave, die, quickload back to life is in-process only; the death cause text on the screen is not checked by a binary run.

### E2E-009 Damaged save shows a message

- Entry point: `rust_and_robbery --headless --mission tutorial --script <file>` with a save folder that holds a cut-off `quicksave-tutorial.json` (one quicksave file per mission); then `--menu main` with the same folder.
- Steps: press F9 in the level; choose Continue in the menu.
- Benedikt says "That save file smells of fish." A notice gives the reason and the game keeps running. The menu card shows the same line with the reason in parentheses and the menu stays open. The file stays unchanged and both runs exit with code 0.
- Failure paths: a save of another version gives the version message (rules test only).
- Evidence today: `e2e_saves.rs`: `a_damaged_quicksave_is_reported_and_kept`; `savegame::tests::reading_tells_missing_damaged_and_unreadable_apart` in `rr_game` and the `rr_core::save` tests.

### E2E-010 F5 quicksave and F9 quickload round trip

- Entry point: the headless binary run of E2E-001 (the scripted player quicksaves and quickloads once), and an in-process test.
- Steps: walk, change the world (pick up an item, open a door, put out a light), press F5, change the world again, press F9.
- Expected: guards, items, lights, doors, mission progress and time match the moment of F5; the E2E-001 completion line reports the quickload.
- Failure paths: F9 without a quicksave shows "No quicksave yet." and changes nothing; a damaged quicksave is E2E-009.
- Evidence today: `quicksave_and_quickload_round_trip_the_world` (`crates/rr_game/tests/gameplay.rs`) compares the world; the binary run checks only the completion line.

### E2E-011 Pause menu Quit exits the game

- Entry point: `rust_and_robbery --headless --mission tutorial --script <file>`, without a frame limit.
- Steps: press Q while playing; press Esc to open the pause menu; press Q.
- Expected: Q while playing does nothing (the run goes on, not paused); after Esc the game is paused; Q then ends the process with code 0 (BUG-001). Without a frame limit only Quit can end the run before the test's time limit.
- Failure paths: the Quit key does nothing outside the pause menu (checked); Esc again closes the pause menu (unit test only).
- Evidence today: `e2e_saves.rs`: `quit_ends_the_game_only_from_the_pause_menu`; unit tests `screens::tests::pause_entries_do_what_they_say`, `the_quit_key_leaves_only_from_the_menu` and `hovered_and_clicked_rows_act` (the mouse click).

### E2E-012 Walking reveals the map

- Entry point: in-process test today; planned: headless binary run of the scripted player.
- Steps: open the map at the start; walk through two rooms; open the map again; quicksave and quickload; open the map again.
- Expected: cells the player walked through are revealed, others stay hidden; the reveal state is the same after the quickload.
- Failure paths: a map opened before any walking shows only the start area.
- Evidence today: in-process test `walking_reveals_the_map` (`crates/rr_game/tests/gameplay.rs`). The save and load part and the binary run are planned.

### E2E-013 Journal shows the current task

- Entry point: `rust_and_robbery --headless --mission tutorial --script <file>` (keys), the same with `--autoplay` (progress), and a rendered run `--offscreen --menu journal --screenshot <file>` for the picture.
- Steps: print the journal at the start (script command `journal`); press J; hold forward for half a second; press J; press J, then Esc. With the scripted player, print the journal at frames 1, 900, 1800 and 2700.
- Expected: at the start the task is "Lesson 1 of 11: Look around and walk" with the hint "Walk with W A S D and look around with the mouse. A few steps will do." (the real keys), the lessons, the tasks and the extra credit are listed, and the loot line shows. J opens the journal over the paused game: the player does not move while it is open. J closes it, and Esc closes it without opening the pause menu. With the scripted player, the ticked lessons grow from print to print, always come first, and the task is the lesson the player last started (WISH-015). The rendered run saves a picture of the open journal that passes E2E-021.
- Failure paths: J again closes the journal; Esc closes it and the game goes on; a death or a new level shuts it (unit tests `journal::tests::the_journal_shuts_when_the_level_stops_playing`); a load is not news (`a_loaded_game_is_not_news`).
- In-process: `tests/journal.rs` checks every frame of the tutorial that the journal ticks exactly the lessons the tutorial counts as done, and that taking the Silver Reliquary Box in the mansion ticks the target and moves the task on to the cart.

### E2E-014 to E2E-016 Weapons drawn and used

- Entry point: rendered run with `--screenshot`, one run per weapon, with a scenario that gives the weapon and places a target. Today: `scripts/e2e_render.sh` takes one screenshot per weapon pose with `--equip <weapon> --pose <rest|windup|swing|thrust|halfdraw|draw>` (the cut poses `cut-<left|right>-<0|25|50|75|100>` are left out; eight pictures: the sword at rest, wound up, cutting and thrusting; the blackjack wound up and striking; the bow half and fully drawn) and checks that each is not blank. In-process tests drive the blows, the arrow keys, the draw and the fire arrow on targets in the yard (`equipment::tests`), but not through the built binary. Using the weapon on a target is still planned (why Partial).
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

- Entry point: the binary with bad arguments, for example `--frames abc`, `--mission häuschen 🏠`, `--headless --screenshot a.png`, an unknown flag, `--record-every 0`, a bad or missing `--script` file.
- Expected: exit code 2; standard error shows the error line and the usage line; standard output stays empty; no window opens.
- Evidence today: `e2e_cli.rs`: `bad_arguments_exit_with_code_2_and_the_usage_line`; the parser unit tests in `crates/rr_game/src/cli.rs` and `crates/rr_game/src/script/tests.rs` check every message, including non-Latin text and emoji.

### E2E-021 Rendered frames are not blank

- Entry point: `scripts/e2e_render.sh`: the yard (default preset `high`, and once each with `--quality low`, `medium` and `ultra`, WISH-033), every weapon pose (the sword at rest, wound up, cutting and thrusting, the blackjack wound up and striking, the bow half and fully drawn), the main menu, its Controls page, its Graphics page (WISH-084), the About page, the open journal (all `--offscreen`, 1600 × 900), the yard through a real window under `xvfb-run`, and frames 60, 90, 120 and 150 of a 150-frame `--record` run, which must save exactly the frames 30 to 150 and lose none at exit. Each picture run is limited to 600 seconds. The same script checks BUG-003: `--offscreen --frames` 1, 5 and 30, `--offscreen --frames 30 --uncapped` and a script that quits on frame 2 must each end with exit 0, and each run's log must hold exactly one `quit wait: N uncounted frames` line and no `quit wait: cap reached` line. Its settings: `RR_QUIT_RUNS` runs per case (default 5), `RR_QUIT_LIMIT` seconds per run (default 120) and `RR_QUIT_BUDGET` seconds for the whole block (default 600; when it is spent, the block fails with a message). CI sets none of them. A run's limit is longer than the 600-frame exit cap takes on Mesa lavapipe (about 80 s), so a wait that does not end prints its `quit wait: cap reached` line before the kill. Each quit run prints its seconds and the block its total. `scripts/tests/test_e2e_render.py` runs the script with a stub game and checks each of these verdicts.
- Steps: run the game with `--screenshot <png>`; then run `scripts/check_png.py` on the files.
- Expected: the PNG exists, has the render size and is not blank: the brightness varies (standard deviation at least 3 of 255) and at least 1 % of the pixels are brighter than 24 of 255. The tutorial yard screenshot in `docs/screenshots` measures a mean of 37, a spread of 26 and 58 % lit pixels.
- Failure paths: a missing file, a zero-byte file, a broken or cut-off PNG, a black frame or a one-colour frame fails the `e2e` stage with the file name in the message. A `--record` folder that cannot be created stops the game at the start with exit code 2 (`e2e_cli.rs`). `check_png.py --self-test` proves each of these verdicts on made-up pictures in every `e2e` run, also where nothing can be rendered.
- Evidence today: `scripts/e2e_render.sh` and `scripts/check_png.py` in the `e2e` stage.

### E2E-022 The game says which build runs

- Entry point: the binary with `--version`, with `-V`, and a normal headless run (`--headless --frames 30`).
- Expected: `--version` and `-V` exit with 0 and print one line in the form `Rust & Robbery <version> (<commit>, <profile>)`, with nothing on standard error. The profile is `release` in the `e2e` stage, which builds with `--release`, and `debug` in a plain `cargo test` build; the test checks it. The commit in the line is the one `git rev-parse --short HEAD` reports for the checkout, or `unknown` without git. A normal run prints the same line first.
- Failure paths: a bad command line prints no version line (E2E-020); an unknown flag such as `-v` is refused (`cli::tests`).
- Evidence today: `e2e_cli.rs`: `the_version_flag_prints_the_build_and_exits`, `a_frame_limited_headless_run_exits_cleanly`.

### E2E-023 The About page opens the project page

- Entry point: the binary with `--headless --menu main --script <file>`, and with `--headless --menu about --script <file>`; rendered: `--offscreen --menu about --screenshot about.png` in `scripts/e2e_render.sh`.
- Steps: from New game press Down five times (Missions, Controls, Graphics, Credits, About), Confirm to open the About page, Confirm on "Open the project page", Back to the main page, Back to select Quit, Confirm to quit.
  The second run starts on the About page and presses Confirm at once.
- Expected: standard output has exactly one line `link: not opened in this run: https://github.com/marcelpetrick/Rust_and_Robbery` (a headless run never starts a browser); the report shows the main menu with no menu notice; the run ends through Quit with exit code 0 and no frame limit.
  The rendered About page passes the check of E2E-021.
- Failure paths: a browser program that cannot start, or that ends with an error, shows "Could not open the browser. The address is shown above." on the page and the game keeps running (`menu::tests::the_about_page_is_reached_by_keys_and_opens_the_project_page`, `menu::tests::a_browser_program_that_fails_later_shows_the_note`, `about::tests::a_missing_browser_is_an_error_not_a_crash`, `a_started_program_that_fails_is_reported_later`); an unknown `--menu` page is refused with exit code 2 (E2E-020).
- Evidence today: `e2e_menu.rs`: `the_about_page_is_reached_by_keys_and_opens_the_project_page`, `the_about_page_opens_from_the_command_line`.

### E2E-024 Free choice: a fresh profile takes the warehouse from the job board

- Entry point: `rust_and_robbery --headless --menu main --script <file> --autoplay` with an empty save folder.
- Steps: open Missions, move down twice to the warehouse, take it, take the job on the briefing; the scripted player plays it.
- Expected: exit code 0; the briefing of the warehouse shows; the last line starts with `autoplay: mission complete | mission warehouse`; `profile.json` lists only the warehouse as completed, with a best run and money, and free choice still on.
- Failure paths: switching the free choice row off is saved in the profile and seals the mansion again, so Confirm on it starts nothing. A job finished after the switch still counts (E2E-007, MENU-A10).
- Evidence today: `e2e_menu.rs`: `a_fresh_profile_takes_the_warehouse_from_the_job_board`, `the_free_choice_row_switches_the_setting_and_seals_the_board`; rules in `rr_core`: `campaign::profile::tests::free_choice_opens_every_job_and_keeps_the_list_in_campaign_order`, `a_0_3_0_profile_loads_with_free_choice_on`, `menu::tests::the_free_choice_row_toggles_the_setting_and_the_locks`; game: `flow::tests::switching_free_choice_saves_the_profile_and_keeps_the_board`.

### E2E-025 Saves go to the platform data folder

- Entry point: `rust_and_robbery --headless --mission tutorial --script <file>` without `--save-dir`, started in a fresh working folder, with `HOME`, `XDG_DATA_HOME` and `APPDATA` set for the game only (the platform folder is below `XDG_DATA_HOME` on Linux and below `APPDATA` on Windows).
- Steps: walk, quicksave (F5), report, quit. Then, with the same variables, start `--headless --menu --script <file>` in another fresh working folder and confirm Continue.
- Expected: exit code 0; `quicksave-tutorial.json` is in `<data>/rust_and_robbery/saves`, and the working folder has no `saves` folder; stderr has the line `rust_and_robbery: save folder <data>/rust_and_robbery/saves (the platform data folder)`. The second run opens on the main menu and resumes the tutorial where the first run saved.
- Failure paths: a working folder with a filled `saves` folder and an empty platform folder: the save lands in `saves`, the platform folder stays empty, and the stderr line names `saves`. `XDG_DATA_HOME` under a file, so the platform folder cannot be made: the save lands in `saves` of the working folder, and stderr says `rust_and_robbery: cannot create the save folder <path>: <reason>; saves go to saves instead`. A closed stderr (the reading end of the pipe closed before the game starts): a `--frames 30` run and the run whose platform folder cannot be made both end with 0, and the save lands in `saves`. A closed stdout (the same, on standard output): a cut-short `--autoplay --frames 30` run ends with 1 and a script run with 0, neither with the 101 of a panic, and the script's save lands. Every rule and every variable case is a unit test in `savegame::root_tests`.
- Evidence today: `e2e_cli.rs`: `without_save_dir_the_platform_folder_keeps_the_save_for_the_next_run`, `an_old_saves_folder_is_used_while_the_platform_folder_is_empty`, `a_platform_folder_that_cannot_be_made_falls_back_to_saves`, `a_closed_stderr_does_not_stop_the_game`, `a_closed_stdout_does_not_stop_the_game`. The last two prove the closed outputs. `cli::tests::a_line_is_written_whole_and_a_failed_write_is_ignored` proves the shared writer, and the lints `clippy::print_stdout` and `clippy::print_stderr` keep `println!` and `eprintln!` out of the production code.

### E2E-026 The Graphics page switches the preset

- Entry point: `rust_and_robbery --headless --menu --frames 600 --save-dir <dir> --script <file>` with a fresh save folder.
- Steps: Down three times from New game to Graphics, Enter, report; Down to ultra, Enter, report; Esc, report; exit. Then a second run with the same save folder reports and exits.
- Expected: exit code 0; the reports show `quality high` before and `quality ultra` after the choice, the main menu screen throughout and `menu notice none`; `profile.json` holds `"graphics": "ultra"` and no finished job; the second run starts with `quality ultra`.
- Failure paths: a profile whose `graphics` value is `"überhoch 🔥"` starts with `quality high` and no `profile.json.bad` appears. The run then takes high on the Graphics page (Down three times, Enter, Enter), so the game writes the profile: the written file no longer holds the damaged value, holds `high`, and keeps the finished job and the 115 crowns. `--quality` winning for one run without being saved is a game test of the built app (`bootstrap::tests::the_command_line_preset_wins_over_the_saved_one_and_without_it_the_saved_one_is_used`, with a saved preset that differs from the named one) and of the flow (`flow::tests::a_preset_from_the_command_line_is_shown_in_use_and_never_saved`), because `--headless` refuses `--quality`. The rendered Graphics page (`graphics.png`) passes the check of E2E-021.
- Not checked here: the picture of a live switch on a graphics card (MENU-A13 in [the menu design](../design/menu.md)).

### E2E-027 The main menu names an old saves folder left alone

- Entry point: `rust_and_robbery --headless --menu --script <file>` without `--save-dir`, in a fresh working folder, with `HOME` and a data folder whose name holds "ü" and an emoji, and a profile in the platform folder.
- Steps: report, exit. Then the same with a `saves` folder in the working folder that holds a profile.
- Expected: exit code 0 both times. The first report shows `saves notice none`. The second shows the line "Your saves now live in <platform folder, cut to 40 visible characters behind ...>. The old ones in <the working folder with saves, as a whole path, cut the same way> are left alone; nobody has touched them." The old profile is unchanged.
- Evidence today: `e2e_cli.rs`: `the_menu_names_an_old_saves_folder_left_alone`; the rule and the shortening are unit tests (MENU-A14).

Every binary run of the e2e tests gets its own fresh `HOME`, `XDG_DATA_HOME` and `APPDATA` (`e2e_support::run_game`), so no run writes into the folders of the person who runs the tests, even without `--save-dir`.

## 6. Planned work, in order

1. A scenario option for focused runs (animals, weapons on a target): E2E-014 to E2E-019, and the open parts of E2E-008.
2. A binary run that reaches the warehouse boat without the seal (E2E-007).
3. The map reveal through a binary run with a quicksave and quickload (E2E-012).

Each new check is added to the `e2e` stage of `localPipeline.sh` (a new `crates/rr_game/tests/e2e_*.rs` file also needs a `[[test]]` entry with `required-features = ["e2e"]` in `crates/rr_game/Cargo.toml`), so CI and the local run stay the same. Update the status column in section 4 in the same commit as the check.
