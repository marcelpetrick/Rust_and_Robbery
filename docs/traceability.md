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
| UI-002 FPS counter upper-left | Must | P | Visible in `docs/screenshots/tutorial-yard.png`; automated check open |
| UI-003 Save and load at any time | Must | V | `rr_core` save round-trip tests; `rr_game` `savegame::tests::quicksave_and_quickload_restore_the_world`, `a_fishy_save_is_refused_without_a_crash`; `tests/gameplay.rs` `quicksave_and_quickload_round_trip_the_world`; `tests/missions.rs` (both missions) |
| ART-006 Original generated assets | Must | V | `rr_game` texture determinism and tiling tests; [provenance](provenance.md) |

Open items for the tutorial milestone are tracked in the table above with status O or P.
