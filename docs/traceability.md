# Requirements traceability

This page maps requirement IDs from [the vision](vision.md#22-software-and-game-requirements-specification-srs)
to the tests that verify them. Status: **V** verified by an automated test, **P** partly verified, **O** open.

| Requirement | Priority | Status | Verified by |
|---|---|---|---|
| PRD-007 No reward for kills or knockouts | Must | V | `rr_core` `mission::tests::reward_ignores_kills_knockouts_and_alarms` |
| TUT-001 First launch enters the tutorial | Must | P | `rr_game` app builder starts in the yard; E2E stage launches the binary |
| TUT-008 Hints use actual bindings | Should | V | `rr_core` `mission::tests::hints_use_actual_bindings_including_unicode` |
| CTRL-001 WASD, arrows and mouse | Must | V | `rr_game` input binding tests |
| CTRL-004 Walk, run, crouch, jump, climb, mantle | Must | V | `rr_game` motor and level traversal tests |
| CTRL-006 Running is louder than sneaking | Must | V | `rr_core` `stealth::tests::footsteps_follow_motion_and_stance` |
| CTRL-009 Collision, steps, head clearance, frame-rate independence | Should | V | `rr_game` collision and motor tests (5 ms and 50 ms frames) |
| HLT-002 Food heals only partly | Must | V | `rr_core` `health::tests::food_never_lifts_severe_wounds` |
| HLT-003 Full health each mission | Must | V | `rr_core` `health::tests::new_mission_restores_everything` |
| WPN-001 Blackjack knocks out, does not kill | Must | V | `rr_core` `ai::tests::blackjack_works_on_unaware_guards`, `blunt_arrow_knocks_out_unaware_but_never_kills` |
| WPN-004 Poison acts after a delay | Must | V | `rr_core` `ai::tests::poison_acts_after_a_delay` |
| WPN-007 Water arrows douse flames | Must | P | `rr_core` `light::tests::water_douses_only_nearby_burning_flames`; game integration open |
| WPN-008 Bow draw, hold fatigue, release | Must | P | `rr_core` bow fatigue and sway tests; game integration open |
| AI-002 Small noise gives local suspicion only | Must | V | `rr_core` `ai::tests::noises_alone_never_confirm_a_threat` |
| AI-003 Suspicion decays, search ends | Must | V | `rr_core` `ai::tests::suspicion_decays_back_to_routine`, `unreachable_investigation_still_ends` |
| AI-004 Alerts spread to nearby guards only | Must | V | `rr_core` `ai::tests::ally_call_brings_nearby_guards_only` |
| AI-005 Detection is recoverable | Must | V | `rr_core` `ai::tests::losing_sight_turns_pursuit_into_search`, `search_visits_points_then_guards_then_returns_to_routine` |
| AI-006 Guards react to bodies | Must | V | `rr_core` `ai::tests::finding_a_body_raises_the_alarm_once` |
| WISH-021 Good sound effects | Must | P | `rr_game` `audio::synth::floor_tests` (spectra, stone clack-clack, gravel grains, clean ends), `audio::variety::tests::a_shuffler_never_repeats_a_take_of_the_same_sound`, `audio::tests::the_same_take_never_plays_twice_in_a_row`, `audio::tests::the_bank_holds_every_take_at_its_bus_level`; listening review open |
| WISH-022 Surface and fall noise | Must | V | `rr_core` `stealth::tests::surface_order_holds_for_every_gait`, `only_moving_feet_on_boards_creak_and_crouching_softens_it`, `falling_things_are_louder_when_heavier_faster_and_on_hard_floors`; `rr_game` `bridge::tests::level_floors_keep_the_owners_loudness_order`, `audio::tests::played_footsteps_follow_the_owners_order`, `falls::tests::a_dropped_body_reaches_a_guards_ears` |
| UI-002 FPS counter upper-left | Must | P | Visible in `docs/screenshots/tutorial-yard.png`; automated check open |
| UI-003 Save and load at any time | Must | P | `rr_core` save round-trip tests; F5/F9 in game open |
| ART-006 Original generated assets | Must | V | `rr_game` texture determinism and tiling tests; [provenance](provenance.md) |

Open items for the tutorial milestone are tracked in the table above with status O or P.
