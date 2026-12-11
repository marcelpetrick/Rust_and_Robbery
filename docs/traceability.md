# Requirements traceability

This page maps requirement IDs from [the vision](vision.md#22-software-and-game-requirements-specification-srs)
to the tests that verify them. Status: **V** verified by an automated test, **P** partly verified, **O** open.

| Requirement | Priority | Status | Verified by |
|---|---|---|---|
| PRD-007 No reward for kills or knockouts | Must | V | `rr_core` `mission::tests::reward_ignores_kills_knockouts_and_alarms` |
| TUT-001 First launch enters the tutorial | Must | V | `rr_game` `tests::game_plugin_runs_headless`; `tests/autoplay_tutorial.rs` plays the whole tutorial headless; the E2E stage runs the release binary with `--headless --autoplay` and checks the result line |
| TUT-008 Hints use actual bindings | Should | V | `rr_core` `mission::tests::hints_use_actual_bindings_including_unicode` |
| CTRL-001 WASD, arrows and mouse | Must | V | `rr_game` input binding tests |
| CTRL-004 Walk, run, crouch, jump, climb, mantle | Must | V | `rr_game` motor and level traversal tests |
| CTRL-006 Running is louder than sneaking | Must | V | `rr_core` `stealth::tests::footsteps_follow_motion_and_stance` |
| CTRL-009 Collision, steps, head clearance, frame-rate independence | Should | V | `rr_game` collision and motor tests (5 ms and 50 ms frames) |
| HLT-002 Food heals only partly | Must | V | `rr_core` `health::tests::food_never_lifts_severe_wounds` |
| HLT-003 Full health each mission | Must | V | `rr_core` `health::tests::new_mission_restores_everything` |
| WPN-001 Blackjack knocks out, does not kill | Must | V | `rr_core` `ai::tests::blackjack_works_on_unaware_guards`, `blunt_arrow_knocks_out_unaware_but_never_kills` |
| WPN-004 Poison acts after a delay | Must | V | `rr_core` `ai::tests::poison_acts_after_a_delay` |
| WPN-007 Water arrows douse flames | Must | V | `rr_core` `light::tests::water_douses_only_nearby_burning_flames`; `rr_game` `equipment::tests::a_water_arrow_puts_out_a_torch_for_light_and_rules` |
| WPN-008 Bow draw, hold fatigue, release | Must | V | `rr_core` bow fatigue and sway tests; `rr_game` `equipment::tests::a_drawn_arrow_hits_the_straw_target`, `cancel_eases_the_string_and_keeps_the_arrow`; `tests/gameplay.rs` `a_loosed_arrow_hits_the_straw_target` |
| AI-002 Small noise gives local suspicion only | Must | V | `rr_core` `ai::tests::noises_alone_never_confirm_a_threat` |
| AI-003 Suspicion decays, search ends | Must | V | `rr_core` `ai::tests::suspicion_decays_back_to_routine`, `unreachable_investigation_still_ends` |
| AI-004 Alerts spread to nearby guards only | Must | V | `rr_core` `ai::tests::ally_call_brings_nearby_guards_only` |
| AI-005 Detection is recoverable | Must | V | `rr_core` `ai::tests::losing_sight_turns_pursuit_into_search`, `search_visits_points_then_guards_then_returns_to_routine` |
| AI-006 Guards react to bodies | Must | V | `rr_core` `ai::tests::finding_a_body_raises_the_alarm_once` |
| WISH-021 Good sound effects | Must | P | `rr_game` `audio::synth::floor_tests` (spectra, stone clack-clack, gravel grains, clean ends), `audio::variety::tests::a_shuffler_never_repeats_a_take_of_the_same_sound`, `audio::tests::the_same_take_never_plays_twice_in_a_row`, `audio::tests::the_bank_holds_every_take_at_its_bus_level`; listening review open |
| WISH-022 Surface and fall noise | Must | V | `rr_core` `stealth::tests::surface_order_holds_for_every_gait`, `only_moving_feet_on_boards_creak_and_crouching_softens_it`, `falling_things_are_louder_when_heavier_faster_and_on_hard_floors`; `rr_game` `bridge::tests::level_floors_keep_the_owners_loudness_order`, `audio::tests::played_footsteps_follow_the_owners_order`, `falls::tests::a_dropped_body_reaches_a_guards_ears` |
| UI-002 FPS counter upper-left | Must | P | Visible in `docs/screenshots/tutorial-yard.png`; automated check open |
| UI-003 Save and load at any time | Must | V | `rr_core` save round-trip tests; `rr_game` `savegame::tests::quicksave_and_quickload_restore_the_world`, `a_fishy_save_is_refused_without_a_crash`; `tests/gameplay.rs` `quicksave_and_quickload_round_trip_the_world`; `tests/missions.rs` (both missions) |
| WISH-016 Main menu with mission selection | Must | P | Rules: `rr_core` `menu::tests::fresh_profile_starts_on_new_game_with_continue_disabled`, `a_quicksave_starts_on_continue`, `up_and_down_wrap_and_skip_continue_when_disabled`, `new_game_with_progress_asks_first_and_defaults_to_no`, `confirm_page_toggles_and_yes_starts_a_new_game`, `mission_rows_follow_campaign_order_and_lock_rules`, `missions_page_wraps_and_starts_playable_jobs_only`, `mission_details_show_best_runs_open_jobs_and_lock_reasons`, `every_shown_string_uses_only_table_glyphs`; best runs: `campaign::profile::tests::finishing_records_the_best_run_also_on_replays`, `best_runs_round_trip_and_old_files_still_load`. Game: `flow::tests::the_game_opens_at_the_menu_with_time_stopped`, `starting_a_mission_swaps_the_level_and_its_rules`, `leaving_a_mission_records_it_in_the_profile`, `continue_loads_the_quicksave_into_its_mission`, `a_new_game_forgets_the_career`; `menu::tests::the_tavern_menu_is_drawn_and_driven_by_keys`, `the_mouse_hovers_and_clicks_rows`; `screens::tests::pause_entries_do_what_they_say`; `tests/missions.rs`. E2E-002 to E2E-005 in the [end-to-end plan](testing/e2e-plan.md); [design](design/menu.md) |
| WISH-018 Medieval tavern look for the menus | Should | P | `menu::art::tests` (painted pictures), `menu::fonts::tests::every_menu_string_has_glyphs`, `menu::tests`, `screens::tests::the_pause_card_shows_over_the_stopped_game`; screenshots: [menu look](design/menu-look.md#4-take-the-screenshots) |
| WISH-017 End-to-end tests for every user journey | Must | P | [End-to-end plan](testing/e2e-plan.md) lists E2E-001 to E2E-021 with status; existing: `autoplay_completes_the_tutorial_headless`, `quicksave_and_quickload_round_trip_the_world`, `walking_reveals_the_map` and the `e2e` stage of `localPipeline.sh` |
| PRD-003 Fixed mission order | Must | P | `rr_core` `campaign::profile::tests::missions_unlock_in_order`, `completed_missions_must_follow_campaign_order`, `menu::tests::mission_rows_follow_campaign_order_and_lock_rules`; game journey E2E-004 open |
| WISH-019 Treasure chests that can be opened | Should | V | Rules: `rr_core` `chest::tests` (`a_tap_opens_fast_and_loud`, `holding_opens_slowly_and_silently`, `a_locked_chest_needs_its_key`, `first_press_takes_the_top_item_and_the_second_takes_the_rest`, `an_empty_chest_says_so`), `campaign::chests::tests`, `save::tests::version_2_files_get_an_empty_chest_list`, `chests_round_trip_in_the_world`. Game: `chests::tests::a_tap_yanks_the_lid_and_gerald_hears_it`, `holding_the_key_opens_the_lid_in_silence`, `a_locked_chest_rattles_until_its_key_is_found`, `the_top_item_comes_first_then_all_the_rest`, `chests_survive_quicksave_quickload_and_restart`; `tests/autoplay_tutorial.rs`; [design](design/chests.md) |
| WISH-020 Better looking pickups | Should | P | `rr_game` `models::pickups::tests::glints_breathe_and_valuables_twinkle_now_and_then`, `valuables_twinkle_only_in_the_light`, `interact::tests` (prompt shows name and value); owner screenshot review open |
| ART-006 Original generated assets | Must | V | `rr_game` texture determinism and tiling tests; [provenance](provenance.md) |

Open items for the tutorial milestone are tracked in the table above with status O or P.
