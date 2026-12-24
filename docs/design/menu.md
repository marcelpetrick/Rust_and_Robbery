# Main menu design

This document describes the main menu: its entries, its pages, how the player moves through them and what the game does next.

- Requirement: WISH-016 (main menu with mission selection), WISH-084 (Graphics page, section 7) and WISH-085 (notice about old saves, section 8). Related: PRD-003 (fixed mission order), TUT-001 (first launch enters the tutorial), UI-003 and UI-006 (quicksave). See [the owner wishes](../decisions/0002-owner-wishes.md) and [the vision](../vision.md).
- Implementation: `crates/rr_core/src/menu/` (rules and text) and the `best` field of `Profile` in `crates/rr_core/src/campaign/profile.rs`. The game screen is in `crates/rr_game/src/menu/`.
- Acceptance checks: `cargo test -p rr_core menu` and `cargo test -p rr_core campaign::profile`. The test names are listed in [the traceability table](../traceability.md).

## 1. Entries

The main page shows eight entries in this order.

| Entry | What it does | When it is disabled |
|---|---|---|
| Continue | Loads the newest quicksave of the current profile. | No quicksave exists. Navigation skips it and a note says "Nothing to continue. You have not stolen anything yet." |
| New game | Resets the profile and starts the tutorial. Asks "Start over?" first when the profile has progress. | Never. |
| Missions | Opens the mission list. | Never. |
| Controls | Shows the key bindings, read-only. | Never. |
| Graphics | Shows the four graphics presets; Enter on one uses it at once and saves it (WISH-084, section 7). | Never. |
| Credits | Shows the credits, read-only. | Never. |
| About | Shows who made the game and with what, and opens the project page in the browser (WISH-028). | Never. |
| Quit | Leaves the game. | Never. |

The selection starts on Continue when it is enabled, otherwise on New game.

## 2. Pages and navigation

Purpose of the diagram: show every page, the inputs that move between pages and the commands that leave the menu. Edges are labelled with the input and the selected row.

```mermaid
flowchart LR
    main[Main page]
    missions[Missions]
    controls[Controls]
    graphics[Graphics]
    credits[Credits]
    about[About]
    confirm[Start over?]
    cont([Command: Continue])
    start([Command: StartMission])
    newgame([Command: NewGame])
    quit([Command: Quit])
    link([Command: OpenProjectPage])
    preset([Command: SetGraphics])
    main -->|Confirm on Continue| cont
    main -->|Confirm on New game, no progress| newgame
    main -->|Confirm on New game, progress| confirm
    main -->|Confirm on Missions| missions
    main -->|Confirm on Controls| controls
    main -->|Confirm on Graphics| graphics
    main -->|Confirm on Credits| credits
    main -->|Confirm on About| about
    main -->|Confirm on Quit| quit
    missions -->|Confirm on a playable mission| start
    missions -->|Back| main
    controls -->|Confirm or Back| main
    graphics -->|Confirm on a preset, page stays| preset
    graphics -->|Back| main
    credits -->|Confirm or Back| main
    about -->|Confirm| link
    about -->|Back| main
    confirm -->|Confirm on Yes| newgame
    confirm -->|Confirm on No, or Back| main
    classDef page fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef command fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    class main,missions,controls,graphics,credits,about,confirm page
    class cont,start,newgame,quit,link,preset command
    linkStyle default stroke:#77736B,stroke-width:2px
```

Rules:

1. Inputs are Up, Down, Confirm and Back, from the keyboard and the mouse. There is no gamepad support: it was removed until gamepad controls are built (owner, 2026-12-11, decision D5 in `plans/v0.4.0.md`).
2. Up and Down wrap around at both ends of every list.
3. On the main page, Up and Down skip disabled entries. Back moves the selection to Quit; a second Confirm then quits.
4. On the mission list, every row can be selected, locked ones too, so the player can read why a mission is locked. Confirm on a locked row does nothing. After the missions comes the row "Free choice of jobs" (section 3); Confirm on it switches the setting.
5. On Controls and Credits, Up and Down do nothing. Confirm and Back return to the main page.
6. On "Start over?", the selection starts on No. Up and Down switch between Yes and No. Back is the same as No.
7. On About, Up and Down do nothing. Confirm returns OpenProjectPage and the page stays open. Back returns to the main page.
8. The game opens the project page on OpenProjectPage. When the browser program cannot start, or starts and then ends with an error, it calls `note_link_failed` and the page shows "Could not open the browser. The address is shown above." until the player leaves the page.
9. After any command except None, OpenProjectPage, SetFreeChoice and SetGraphics, the game leaves the menu (`MenuCommand::keeps_menu_open` holds this rule, and the game asks it). While the menu stays open, a further input in the same frame still counts; after a command that leaves the menu it is dropped. On SetFreeChoice the game saves the setting and the job board stays open (section 3). On SetGraphics the game uses the preset, saves it and the Graphics page stays open (section 7).
10. On Graphics, Up and Down move over the four presets and wrap. Confirm on a preset returns SetGraphics. Back returns to the main page with Graphics selected. The page opens on the preset in use. The mouse picks a row as on the other pages.

## 3. Mission list

The list shows the missions in campaign order (PRD-003): the tutorial, the mansion, the warehouse.

Free choice of jobs (WISH-036, owner 2026-12-12): a row after the missions shows "Free choice of jobs: on" or "Free choice of jobs: off" with a second line that says what it does. It is on by default. While it is on, every mission is Playable or Completed; nothing is Locked. While it is off, the table below applies. Confirm on the row switches the setting, the mission rows change at once, and the game saves the profile. A new game keeps the setting.

The setting only decides which jobs the job board lets the player start. A finished job always counts: it pays, it goes into the completed list and its best run is kept, whatever the setting is at that moment (MENU-A10).

| Status | Rule | Second line of the row |
|---|---|---|
| Completed | The mission is in the profile's completed list. It can be replayed. | "Best haul: 340 crowns. Fastest: 12:05." or, without a recorded best run, "Done. Nobody wrote down the numbers." |
| Playable | Free choice is on, or the mission is the next one after the last completed mission. The tutorial is always playable. | "Not done yet. The job is waiting." |
| Locked | Free choice is off and the mission before it is not completed. | A short reason, for example "Wrenna does not hire strangers. Finish the practice yard first." |

The profile keeps the completed list in campaign order without repeats. With free choice it may have gaps, for example only the warehouse. A file with repeats or a wrong order is refused (`ProfileError::OutOfOrder`). A file is also refused when its best runs repeat a mission or name a mission that is not completed (`ProfileError::BadBestRuns`). A refused file is kept as a backup (MENU-A9).

The list opens on the next mission to play, or on the last mission when the campaign is done.

The best run keeps two values independently: the most loot of any completed run and the fastest completed run. Time is rounded to whole seconds. Replays update the best run but pay no money.

## 4. Text and fonts

All fixed menu strings are in `crates/rr_core/src/menu/text.rs`. `rr_core::menu::static_text()` returns them together with the mission titles. `required_glyphs()` adds the digits and the colon used in numbers. `missing_glyphs(has_glyph)` returns the characters a font lacks, so the game can check its font at startup or in a test. Characters are counted per Unicode code point, because a font maps code points to glyphs. The menu does not cut or pad text; the game lays it out.

The Controls rows come from the game's own key bindings (`rr_game::input::InputBindings`), so the list always shows the real keys. The core crate supplies only the page title and the note. `required_glyphs()` cannot know these labels, so the game must check them itself with `glyphs_of(labels)`.

## 5. Decisions and assumptions

| ID | Decision or assumption | Rationale |
|---|---|---|
| MENU-A1 | "Progress" means: at least one completed mission, or a quicksave. Money alone does not count, because money only comes from completed missions. | A quicksave is unfinished work the player would lose with a new game. |
| MENU-A2 | New game resets the profile and starts the tutorial. Starting the tutorial from the mission list keeps the profile. | Two different player intents: start over, or practise again. |
| MENU-A3 | Best loot and best time are kept independently, not as one best run. | Shows the player both records; avoids a rule for ranking loot against time. |
| MENU-A4 | The `best` field is optional in the profile file and left out while empty. The profile version stays 1. | Older profiles still load; files without best runs stay byte-for-byte the same. |
| MENU-A5 | Locked missions can be selected but not started. | The player can read the reason. |
| MENU-A6 | Key bindings for Controls come from the game, not from `rr_core`. | `rr_core` has no engine types; the bindings live in `rr_game`. |
| MENU-A7 | Free choice of jobs (WISH-036) is the optional profile field `free_choice`. A file without it means on; it is written only when off. The profile version stays 1. | Profiles from v0.3.0 load with free choice on and stay byte-for-byte the same when saved again. A v0.3.0 game cannot read a newer profile that lists a later job without the earlier ones. It then starts with a fresh profile without a message, and its next save overwrites the file. Going back to v0.3.0 after such a job therefore loses money and progress. This is a known data loss; v0.3.0 cannot be changed. From v0.4.0 the game keeps a copy first (MENU-A9). |
| MENU-A8 | The free choice switch is a row on the job board, next to Back, not a separate settings page. A new game keeps it. A completed mission can be replayed even with free choice off. | The setting is about the job board, so it sits there. Starting over is about progress, not preferences. |
| MENU-A9 | When `profile.json` exists but cannot be read (damaged, a newer format, text that is not UTF-8), the game copies it byte for byte to `profile.json.bad` in the save folder, then starts with a new profile. A missing profile is not copied. A later unreadable profile replaces an older `profile.json.bad`. | The next save overwrites an unreadable profile, so without the copy the old money and progress were lost without a trace (review of 2026-12-12). The copy can be renamed back by hand, for example after going back to a newer release. Check: `flow::tests::an_unreadable_profile_is_kept_as_a_backup_before_it_is_replaced`. |
| MENU-A10 | A finished job always counts, pays and records its best run, whatever the free choice setting is now. Free choice only decides which jobs the job board lets the player start. The completed list stays in campaign order and may have gaps. | Without this rule a player who quicksaved a job with free choice on, switched it off and pressed Continue finished the job for nothing: no pay, no record, no message (batch review of v0.4.0, 2026-12-12). Checks: `flow::tests::with_free_choice_off_a_finished_job_still_counts`, `campaign::profile::tests::free_choice_records_the_best_run_of_a_job_out_of_order`, `e2e_missions.rs` `with_free_choice_off_a_finished_job_out_of_campaign_order_still_counts`. |
| MENU-A11 | The graphics preset (WISH-084) is the optional profile field `graphics` with the names `low`, `medium`, `high` and `ultra`. A file without it means `high`; it is written only when not `high`. Any other value (another case, a number, `null`, a list) reads as `high` and keeps the rest of the profile. The profile version stays 1. | Profiles of 0.7.0 load unchanged and are saved again byte for byte. A damaged preset must not cost money and progress, so it does not refuse the file (MENU-A9 is for files that cannot be read at all). Checks: `campaign::profile::tests::a_0_7_0_profile_loads_with_the_high_preset_and_stays_the_same_file`, `a_damaged_preset_falls_back_to_high_and_keeps_the_career`. A 0.7.0 game reading a newer profile ignores the field. |
| MENU-A12 | `--quality` on the command line wins for that run and is never saved. The page marks the preset in use "(in use)" and, while the two differ, the saved one "(saved)", with a note that the saved preset returns at the next start. A choice on the page counts for the run and is saved. Other saves of the profile (free choice, a finished job) keep the saved preset. | The option is for tests, timings and a quick try; the menu is the player's lasting choice. Checks: `flow::tests::the_saved_preset_is_used_at_start_unless_the_command_line_names_one`, `a_preset_from_the_command_line_is_shown_in_use_and_never_saved`. |
| MENU-A13 | A preset chosen on the page applies at once, not at the next start. | Study (code reading, 2026-12-24): the systems of `GraphicsPlugin` compare each camera's `AppliedQuality` with the preset every frame and put the new effects on both cameras in the same frame, so the two cameras never differ in MSAA (`graphics::tests::both_cameras_always_share_one_msaa_setting`; the switch tests go ultra to high to medium and high to ultra to low to medium on live cameras). In Bevy 0.20.1 `prepare_view_targets` (`bevy_render/src/view/mod.rs`) takes the main textures from the texture cache every frame with the MSAA sample count in the key, and `prepare_lights` (`bevy_pbr/src/render/light.rs`) takes the shadow maps from the texture cache every frame at the size of `DirectionalLightShadowMap` and `PointLightShadowMap`. SMAA (`prepare_smaa_textures` in `bevy_anti_alias/src/smaa/mod.rs`), the TAA history (`prepare_taa_history_textures` in `bevy_anti_alias/src/taa/mod.rs`; a new `TemporalAntiAliasing` starts with `reset: true`, so no old history is blended in) and the prepass textures (`prepare_prepass_textures` in `bevy_core_pipeline/src/core_3d/mod.rs`, by `Has<DepthPrepass>` and `Has<NormalPrepass>`) are also taken from the texture cache each frame for the components a camera has now. So MSAA, SMAA, TAA, the prepasses and the shadow map sizes can all change while the game runs. A switch on a real graphics card is not checked automatically (no GPU in CI). |
| MENU-A14 | When the platform data folder is used and an old `saves` folder in the working folder still holds saves (WISH-081 left it alone), the main page shows one notice that names both folders. Each folder name is cut to at most `40` visible characters (graphemes), keeping its end behind "..."; letters the menu font lacks are folded (ë to e) or shown as one "?" per visible character, as on the HUD (`text::hud_safe`). The choice of folder (`savegame::save_root`) stays as it was; `savegame::left_alone` reads the same fact at start-up, before the first write (`OldSaves::at_start`, with the real probe `has_saves`, so `bootstrap.rs` holds no probe choice), and the resource `OldSaves` passes it on. The notice names the old folder with its whole path from the start folder (`savegame::start_folder`), so a player who started the game from a launcher can find it; the test that hides the notice after a fallback compares the folder as the rule names it (`saves`). No notice in every other case, and none after a fallback to `saves`. | Before, only a line in the terminal said so (question Q52). The end of a path names the folder, so it is kept. The menu uses the HUD rule (printable ASCII, `text::font_has`), which is stricter than the body font: a Cyrillic or emoji name would otherwise risk empty boxes, but an accented name such as `zoë` shows as `zoe`, which is not the real folder name. The exact path is in the start-up line on stderr (manual, "Where your saves are"). Checks: `savegame::root_tests::the_old_folder_is_named_only_when_the_platform_folder_wins_over_its_saves`, `at_start_the_old_folder_is_named_only_while_it_holds_saves_and_the_platform_rule_wins`, `the_start_folder_is_the_working_folder`, `menu::view::tests::a_short_path_is_shown_whole_and_a_long_one_keeps_its_end`, `the_old_saves_notice_names_both_folders_only_while_they_differ`; E2E-027. |

## 6. Decision: TUT-001 and the start screen

TUT-001 says: "Fresh first launch enters the tutorial directly without mandatory menu or long introduction." WISH-016 asks for a main menu at the beginning. Both cannot hold for a fresh first launch.

- Option A: a fresh profile with no quicksave skips the menu and starts the tutorial. Every later launch shows the menu.
- Option B: every launch shows the menu, with New game selected, so one key press starts the tutorial.

Decision (owner, 2026-12-10): **Option B.** The game always starts at the main menu. On a fresh profile New game is preselected. WISH-016 replaces the "no mandatory menu" part of TUT-001. See [the owner wishes](../decisions/0002-owner-wishes.md).

Implementation: `crates/rr_game/src/flow.rs` opens the menu at start-up (`open_start_screen`). Automated runs (`--autoplay`, `--screenshot`, `--headless`, `--frames`) and `--mission` go straight into the level; `--menu` forces the menu. Checks: `cli::tests::the_menu_opens_for_normal_launches_and_on_request`, `flow::tests::the_game_opens_at_the_menu_with_time_stopped`, and `rr_core` `menu::tests::fresh_profile_starts_on_new_game_with_continue_disabled`. The look and the screen flow are in [the menu look](menu-look.md).

## 7. Graphics page (WISH-084)

The page lists the four presets of [the graphics design](graphics.md#2-the-presets), cheapest first. Each row has the
name and one line on what the preset does. The preset in use carries "(in use)".

| Row | Second line |
|---|---|
| Low | "Cheap smooth edges, no torch shadows, fewer small stones. For tired machines." |
| Medium | "Smooth edges and soft moon shadows; the two nearest torches cast shadows." |
| High | "Shaded corners, clean edges, three torch shadows. The house recommends it." |
| Ultra | "Everything: steady edges, six torch shadows, contact shadows. Bring a strong machine." |

Under the title: "How hard the painters work. Enter switches at once and keeps the choice for the next night."
While `--quality` chose another preset than the saved one, a second line says: "This run uses the preset from the
command line. The saved one returns at the next start." The saved preset then carries "(saved)".

1. Enter on a preset uses it at once (MENU-A13) and saves it in the profile (MENU-A11). The page stays open.
2. A profile that cannot be written keeps the preset for the run and shows "Could not save: <reason>" on the card.
3. A new game keeps the preset, like free choice of jobs.
4. The pause card has no Graphics entry yet; the preset is chosen in the main menu.

Implementation: `rr_core::settings::GraphicsPreset`, the page in `rr_core::menu`, `FlowRequest::SetGraphics` and
`open_start_screen` in `rr_game::flow`, `GraphicsQuality::from` in `rr_game::graphics`, the rows in
`rr_game::menu::view`. Acceptance: E2E-026 in [the end-to-end plan](../testing/e2e-plan.md).

## 8. Notice about old saves (WISH-085)

When the game uses the platform data folder and an old `saves` folder in the working folder still holds saves, the
main page shows one line between a message and the tagline, for example:

"Your saves now live in ...e/.local/share/rust_and_robbery/saves. The old ones in /home/anna/saves are left alone;
nobody has touched them."

The old folder is named with its whole path from the folder the game was started from, so a player who starts the
game from a launcher can find it. The rule and the shortening of the folder names are MENU-A14. The other pages show no notice. Acceptance: E2E-027 in
[the end-to-end plan](../testing/e2e-plan.md).
