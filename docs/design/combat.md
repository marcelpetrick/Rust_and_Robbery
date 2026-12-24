<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Combat design

Status: 2026-12-24, revision 2 (study S1 of [plan v0.8.0](../../plans/v0.8.0.md)). Revision 1 at `0d8102c` went
through red team pass 1; this revision works in its findings ([review record](../reviews/v0.8.0-combat-design.md)).
Red team pass 2 is open. Nothing here is built yet unless it is marked "today".
Purpose: say how a fight works in v0.8.0 "the fight" and v0.9.0 "the fight, part 2", with a number, a reason and a test
for each rule, so the streams can be built test first.
Owner wishes (see [owner wishes](../decisions/0002-owner-wishes.md)): WISH-068 "review and rethink the whole combat
system", "give them realistic attack animations"; WISH-034, 035, 053, 054, 057, 058, 066, 067, 072 and 073.
Requirements: PRD-007, WPN-001 to WPN-011, HLT-001 to HLT-005, AI-001 to AI-008, DEC-006 and DEC-007 of
[the vision](../vision.md) and [the traceability table](../traceability.md).
Rules: `rr_core::ai`, `rr_core::health`, `rr_core::stealth`, `rr_core::body` (new, from `wip/reach`). Game side:
`rr_game::equipment`, `rr_game::guards`, `rr_game::viewmodel`, `rr_game::falls`. Look of the blows: [the melee swings
study](melee-swings.md) (fixes X1 to X9).
Owner questions of this design: Q61 (the yard route and the blackjack reach), Q62 (who dies from one sword blow) and
Q63 (sprint stays free, a drawn bow slows you) in [the question list](../../questions.md). Each proposed GO holds unless the owner changes it.

## 1. What the player should feel (the target of 0.9.0)

0.8.0 keeps today's guard blow and damage (section 5); points 3 and 4 hold fully only from 0.9.0.

1. **Readable.** Every blow, yours or a guard's, shows its wind-up before it lands; you can tell why you were hit.
2. **Fair.** The rules are the same for both sides: reach is measured on the ground, centre to centre, with the feet
   at most 1.6 m apart in height. A blow lands where the weapon is seen to meet the body, never through a wall.
3. **Tense.** In 0.9.0 two sword hits kill you. One guard is a fight you can win; two are a fight you should leave. In
   0.8.0 the catch of today stays (34 every 1.5 s, one cooldown for all guards), so two guards hurt no more than one.
4. **Loud, risky, never the best way.** Each wound is a shout, each parry or block a clang, each fallen guard a body
   drop, and the shout calls guards within 15 m. Blows and blocks cost stamina; wounds slow you; healing is slow (0.5 HP
   per second standing still: the 34 HP of one catch take 68 s). A fight never pays (PRD-007): loot, objectives and
   rewards are the same whether you fight, knock out or sneak, and bodies raise the alarm (AI-006). Running away works
   while you are not severely wounded: sprint 5.5 m/s (×0.8 = 4.4 m/s wounded) beats a guard's 3.8 m/s; severely
   wounded (×0.6 = 3.3 m/s) it does not. Sprint costs no stamina, today and in both steps; in 0.9.0 a drawn bow slows
   you to 1.6 m/s, so you cannot shoot while you back away from a guard (Q63).
5. **A little funny.** Refusals, misses and stand-offs get a dry line ("Never the front. He saw that coming.").

## 2. Today (v0.7.0) in numbers

| Rule | Value | Where |
|---|---|---|
| Player blow | Damage in the frame of the key press; reach 1.9 m from the eye to a point 1.2 m above the guard's feet, inside a cone (dot > 0.6, about 53°); no wall test; lying and carried guards are skipped; one blow per 0.55 s | `equipment::melee`, `in_reach`, `MELEE_REACH`, `SWING_TIME` |
| Sword on a guard | An unaware guard (not alerted, pursuing or searching) dies; an alert guard is wounded, shouts, and dies from the second wound | `ai::wound`, `AwarenessState::is_alert`, `LETHAL_WOUNDS` 2 |
| Blackjack | Knocks out from behind (dot < −0.2); refused from the front or by a braced guard (alerted or pursuing, facing his last known point, dot ≥ 0.3), who is then startled (Investigating) | `ai::knock_out`, `KNOCKOUT_FACING_DOT` |
| Arrows | Broadhead and fire kill an unaware guard; an alert guard dies from the second. Blunt knocks out an unaware guard. Water startles. Poison kills after 5 s | `ai::hit_by_arrow` |
| Guard blow | A pursuing guard with sight catches the player at 1.6 m eye to eye: 34 damage (always `Blade`), no wind-up, then 1.5 s cooldown. The cooldown is one shared timer for all guards; a load sets it to 0 | `ai::CATCH_DISTANCE`, `guards::CATCH_DAMAGE`, `CatchCooldown`, `savegame` |
| Who catches | Every pursuing person: sentries and patrols (Ottokar's kit, `Tier::Professional`, mail), servants, sleepers and Gerald (Gerald's kit, `Tier::Militia`). Dogs never bite | `guards::mission_guard`, `guards::model`, `animal::dog` |
| Player health | 100 HP; bruised below 80 %, wounded below 55 %, severe below 30 % (speed ×0.95, ×0.8, ×0.6; stamina cap 0.9, 0.7, 0.45); a severe wound sticks | `health` |
| Stamina | Regains 0.25 × cap per second; only the bow uses it today; sprint is free | `health::STAMINA_REGEN_PER_SEC`, `equipment` |
| Healing | 1 HP per 2 s standing still; food 5 to 18 HP; never lifts a severe wound; full health at each new mission | `IdleRegen`, `FoodKind::heal_amount` |
| Player moves | Walk 3.0 m/s, crouch 1.6 m/s, sprint 5.5 m/s, ground acceleration 30 m/s², mantle up to 1.6 m | `player::motor` |
| Player falls | No damage up to 7 m/s, then 12 HP per m/s | `fall_damage` |
| Noise of a fight | The swing is silent for guards; a wound makes a shout (loudness 2.0, alarm call heard within 15 m); a falling body makes `BodyDrop` 0.9 × floor | `stealth`, `falls::watch_collapses` |
| Bodies | Nothing keeps a guard out of the player's body | — |

## 3. What stays exactly as today, in both steps

- Health, injury levels and effects, food, idle healing, full health per mission, death and restore by loading (HLT-001
  to HLT-005; `health::tests`, `vitals::tests::lethal_damage_ends_the_attempt_once`). Player falls and landing noise.
- The blackjack: from behind only, refused by a braced guard; a knocked-out guard stays down
  (`equipment::tests::the_sword_cuts_straw_and_the_blackjack_naps_a_guard_from_behind`).
- Water, blunt and poison arrows; the bow's draw, fatigue, sway and cancel (WPN-004 to WPN-008); in 0.9.0 a drawn bow
  also slows the player (section 4.6). One blow per 0.55 s.
- No reward or penalty for any outcome (PRD-007). Guard senses, alarm calls (15 m), bodies (AI-001 to AI-006).
- Sprint costs no stamina (Q63). Dogs never bite and are never in the arc of a blow.

## 4. Player weapons

### 4.1 Timing of a blow (0.8.0)

Times in seconds from the key press. The port (W2, `viewmodel::blow` of `wip/weapons`) brings the phases; V4 moves the
slash contact (X7) and trims the thrust recovery so that no blow is longer than today (X9).

| Blow | Wind-up | Fast part | Contact | Recovery | Sum | Test |
|---|---|---|---|---|---|---|
| Sword slash (tap) | 0.12, longer while the key stays held (below) | arc 0.15 | max(0.12, release) + a share of the arc. W2: + 0.075 (50 %), 0.195 for a quick tap; V4: + 0.0975 (65 %), 0.2175 | 0.25 | 0.52 for a quick tap | `slash_contact_lies_at_sixty_five_percent_of_the_arc` (new, V4) |
| Sword thrust (hold) | 0.12, then wait until the hold reaches 0.30 | pull 0.09, lunge 0.12 | 0.51 after the press | 0.22 (port: 0.26) | 0.55 + the wait | `the_phases_have_the_planned_lengths` (branch, updated in V4) |
| Blackjack cosh | raise 0.16 | strike 0.07 | 0.23 | bounce 0.08, back 0.20 | 0.51 | `every_blow_starts_and_ends_at_rest` (branch) |

- A tap held longer than 0.12 s waits wound up until the key is let go and then cuts (`blow.rs` of `wip/weapons`).
  So a slash lands at max(0.12, release) + 0.0975 s; a click of 0.2 s cuts at 0.2975 s. Held to 0.30 s it turns into
  the thrust. The wait is the player's own time, like holding a drawn bow; it is not part of the blow. Reason: a tap must
  cut at once, and only a deliberate hold may turn into the slower, longer thrust. Test (new, V4):
  `a_held_tap_cuts_0_0975_s_after_its_release`.
- A hit adds a hit stop of 65 ms (X8) on top, only on a hit. The next blow may start 0.55 s after the last one began; if
  the old one is still recovering, the new one starts from the current pose. Tests (new):
  `the_hit_stop_lasts_65_ms_at_any_frame_rate`, `a_blow_started_during_the_recovery_starts_from_the_current_pose`.
- Switching weapons, loading or leaving play drops a blow in progress; a paused game holds it (branch:
  `switching_weapons_mid_blow_drops_it`, `a_blow_ends_when_play_ends`).

### 4.2 Reach and arc (0.8.0, K1; S4 confirms each number from the tip within 5 cm)

| Blow | Reach on the ground, centre to centre | Arc | Reason |
|---|---|---|---|
| Slash | 1.6 m | from 50° right to 50° left of the view (or back) | arm and blade; outreaches the guard's 1.25 m by a step |
| Thrust | 1.75 m | ±15° of the view centre | the lunge adds 15 cm; it trades time for reach |
| Cosh | 1.3 m | ±20° of the view centre | a short club needs a short distance; it is a sneak tool |

- The first guard the arc meets takes the blow; then the dummies. Today's cone (1.9 m, ±53°, at the press) goes.
  Height: the target's feet lie at most 1.6 m above or below the player's, the same rule as for a guard's blow
  (section 5); the eyes are never compared. Tests: `the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps`,
  `a_guard_outside_the_arc_is_not_hit`, `reach_and_tip_agree_within_5_cm`.
- **No blow through a wall.** At contact the line from the attacker's eye to the target's chest (1.2 m above the feet)
  must be free of walls and closed doors. Lying, carried and dead guards and animals are never in the arc (today's code
  already skips lying and carried guards). This holds for the player from 0.8.0 (K1) and for a guard's blow (section 5:
  today's catch needs sight; section 6). Reason: K1 writes the arc anew and the sight ray exists, so one ray per target
  is the least code; a cut through a wall would break "readable". Tests: `a_blow_through_a_wall_misses` (K1),
  `lying_carried_and_dead_guards_are_never_in_the_arc` (K1), `a_door_shut_during_the_wind_up_stops_the_blow` (0.9.0).
- The yard autoplay strikes the dummy from 1.0 to 1.6 m (plan v0.8.0, section 3). A 1.3 m cosh misses beyond 1.3 m.
  Proposed: the yard route stops 0.3 m closer (0.7 to 1.3 m), and the cosh keeps 1.3 m. Q61 asks the owner. The far end
  of the new spread meets the cosh's reach exactly, so S4's tip check (±5 cm) decides whether the stop must also be
  tightened. Test: `autoplay_completes_the_tutorial_headless`.

### 4.3 What a blow does (rules)

| Target | 0.8.0 (today's rule, at contact) | 0.9.0 |
|---|---|---|
| Unaware guard, sword | dies ("unaware" as today: not alerted, pursuing or searching) | dies only if he does not see the player at contact (section 8, Q62) |
| Alert guard, sword | 1st hit wounds (shout, flinch), 2nd kills | wound points, section 8; openings, section 6 |
| Guard in front, blackjack | refused, startled | refused, startled |
| Guard from behind, blackjack | knocked out unless braced | the same |

A thrust has the same rule as a slash in 0.8.0; it differs only in look, reach and time. Reason: D9 keeps the save
format, and armour is a 0.9.0 rule. Test: `a_thrust_and_a_slash_wound_alike` (new, K1).

0.8.0 keeps today's meaning of "unaware", so a guard who investigates, or who was startled by a refused blackjack, still
dies from one sword blow from the front, as in v0.7.0. Reason: changing it changes agreed behaviour (Q62) and needs the
guard's sight at the moment of the blow, so it comes with the wound points of 0.9.0.

### 4.4 Rule changes of the port, kept or changed (D3, D4)

| Rule of `wip/weapons` | Decision | Test |
|---|---|---|
| Damage at contact, not at the key press | kept: what is seen and what is felt happen together | `a_blow_lands_at_its_contact_not_at_the_press` (branch) |
| A held attack waits wound up and turns the cut into a thrust after 0.30 s | kept, with the 0.22 s recovery of 4.1 and the contact rule of a held tap | `a_long_hold_turns_the_slash_into_a_thrust` (branch), `a_held_tap_cuts_0_0975_s_after_its_release` (new) |
| A nocked fire arrow adds 0.12 light at the archer | kept (section 11) | `only_a_nocked_fire_arrow_lights_the_archer` (branch) |
| Choosing an arrow (4 to 8) takes the bow in hand, from slack | kept; without a bow a note says so | `choosing_an_arrow_puts_it_on_the_bow`, `number_keys_choose_arrows_and_take_up_the_bow` (branch) |
| `land_blow` writes its own `BodyDrop` noise | changed: dropped; `falls::watch_collapses` already sends it | `a_knockout_makes_one_body_drop_noise` (new) |
| No "braced" refusal | changed: today's refusal stays, judged at contact | `a_braced_guard_refuses_the_blackjack_at_contact` (new) |

### 4.5 Sword stamina (0.9.0)

Each sword blow costs 0.15 stamina, and stamina does not come back during a blow; with less than 0.15 the blow does not
start ("Your arm files a complaint."). Reason: the vision says stamina matters for the sword. A full bar gives six blows
in a row (0.90), then 0.6 s of rest per blow for a healthy player (0.15 at 0.25 per second). Test:
`a_sword_blow_costs_stamina_that_does_not_return_mid_blow` (new).

### 4.6 Moving with a drawn bow (0.9.0)

While the bow is drawn or held drawn, the player moves at most 1.6 m/s, the crouch speed. Reason (pass 1, #4): today a
drawn bow does not slow the player (`interact.rs` scales the speed only by injury and load), so a player could back away
at 3.0 m/s and shoot a guard who walks after him; a wounded guard (×0.75, 2.85 m/s) never caught up. Q63 asks the owner.
Test: `a_drawn_bow_slows_the_player_to_crouch_speed` (new).

## 5. Guards at arm's length (0.8.0, WISH-057, R1 and R2)

Numbers of `rr_core::body` (`wip/reach`, study S3 of plan v0.5.1). The reach changes from 1.6 m eye to eye to 1.25 m
on the ground, with the stand-off of 1.0 m. Damage (34), cooldown (1.5 s, shared) and the catch without a wind-up stay in
0.8.0. Red team pass 1 added five rules that the reach needs (marked "pass 1"): the height of a blow, the wall test
(section 4.2), the bump into a hidden player, two guards in a narrow passage, and the raised arm before the catch.
"(branch)" marks a test that exists on `wip/reach`; the rest are new.

| Rule | Value | Decision | Test |
|---|---|---|---|
| Body radius, contact | 0.3 m, 0.6 m | kept | `the_numbers_leave_an_arm_between_the_bodies` (branch) |
| Stand-off of a pursuing guard | 1.0 m | kept | `a_pursuing_guard_keeps_its_stand_off_and_others_only_do_not_touch` (branch) |
| Guard reach | 1.25 m on the ground | kept | `a_pursuing_guard_strikes_from_arms_length_and_never_closer` (branch) |
| Bodies block (same floor) | feet less than 1.0 m apart in height | changed: the branch (`body::within_reach`) compares the eyes. Guard eyes are 1.57 to 1.72 m (`model::eye_height`); a crouched eye (0.88 m) one 0.3 m step down is 0.99 to 1.14 m below them, mostly "another floor" | `a_crouched_player_one_step_below_is_caught` |
| Height of a blow (pass 1) | a blow reaches feet up to 1.6 m above or below the attacker's, at the weapon's reach on the ground, both sides | changed: the draft said "1.0 m or more: out of reach both ways", which made every crate or wall from 1.0 to 1.6 m high (the mantle height) a safe perch. Today's 1.6 m eye to eye still reaches a player 1.2 m up at 0.5 m (1.35 m) | `a_player_on_a_1_5_m_crate_is_caught`, `a_player_1_7_m_up_is_out_of_reach_both_ways` |
| Player above reach | feet more than 1.6 m higher | 0.8.0: the guard keeps today's pursuit below him; 0.9.0: he keeps away (section 6). Reason: no new guard behaviour in 0.8.0 | the test above |
| Stairs | the steepest stair piece (mansion cellar stair, 3.0 m up over 3.0 m, 45°) puts a guard at 1.25 m at most 1.25 m lower | kept: within the 1.6 m of a blow; no stair rule needed | `a_guard_on_a_45_degree_stair_strikes_the_player_above` |
| Blows while closing in | from 1.25 m down to 1.0 m | kept in 0.8.0: today's catch at a shorter range; gone in 0.9.0 | `pursuit_catches_at_arms_length_on_the_ground` (branch) |
| Held sense, another guard | arrived within 1.1 m when a guard's body cut the step short | kept: a patrol post under another guard must not stall a guard | `a_guard_held_by_another_on_his_post_counts_as_arrived` |
| Held sense, the player (pass 1) | a guard whose step the player's body cuts short feels him: suspicion 1.0, last known point the player's, as an alarm call (AI-004) | changed: with R2 a hidden player in a doorway would stop a patrol, which would turn round after 3 s and never notice him | `a_guard_who_bumps_a_hidden_player_notices_him`; `a_hidden_player_standing_on_a_patrol_post_does_not_stall_the_guard` (branch; its check becomes "the guard notices him") |
| Step round | a guard whose step another guard cuts short steps round him, anticlockwise | changed: kept for guard against guard. Against the player it no longer comes up, because his body is felt (row above) | `a_guard_steps_round_another_guard` |
| Guard and guard | keep 0.6 m apart, as guard and player; when the step round finds no free place (a passage under 1.2 m), the guard with the higher id waits until the other has passed; a held guard who makes no progress for 3 s counts as arrived | new: the branch only keeps guards off the player. Pass 1: without the wait two patrols could not pass in a 1.0 m door | `two_guards_a_metre_apart_do_not_overlap`, `two_patrols_meeting_in_a_one_metre_door_both_pass`, `a_guard_does_not_wait_for_ever_in_a_one_metre_passage` |
| Guard wall check | 0.3 to 1.8 m above the feet, as the nav grid | kept: a cut step never ends in a wall | `a_guard_step_cut_short_into_a_wall_is_not_taken` (branch) |
| Player walks into a guard | stops at 0.6 m; lying, carried or other-floor guards do not block | kept (R2) | `the_player_cannot_walk_through_a_standing_guard`, `guards_lying_down_carried_or_on_another_floor_do_not_block` (branch) |
| Player drops onto a guard | the landing moves out to 0.6 m, towards where the player came from | new: the branch leaves him inside | `a_player_who_drops_onto_a_guard_ends_outside_him` |
| Guard saved inside the player | moved out to 0.6 m when the guards spawn; the save stays as saved | new | `a_guard_saved_inside_the_player_is_moved_apart_at_spawn` (game); `published_v0_7_0_quicksaves_round_trip` keeps "loaded equals saved" |
| Raised arm before the catch (pass 1) | a pursuing guard within 2.0 m raises his weapon arm in 0.2 s; the catch needs the arm up | new: a load sets `CatchCooldown` to 0, so a guard next to a loaded player would catch at once with no arm shown. A guard who runs in at 3.8 m/s covers the 0.75 m from 2.0 to 1.25 m in 0.2 s, so his catch is not delayed; after a load the first catch comes 0.2 s after the arm starts to rise | `a_guard_next_to_a_loaded_player_raises_his_arm_before_the_catch` (game) |

R1 shows the blow: the raised arm of the table above; on the catch frame the arm is at its contact key and follows
through for 0.3 s. Tests (new): `a_pursuing_guard_raises_his_arm_within_two_metres`,
`the_guard_arm_shows_contact_on_the_catch_frame`. The wind-up comes in 0.9.0.

The arm, its 0.2 s and the bump rule live in `rr_game` and in the guard's suspicion of today; 0.8.0 saves no new field
(section 14). Whether patrols meet in 1.0 m doors in today's levels is not verified; S3 runs both autoplay journeys.

## 6. Guard attacks (0.9.0, WISH-068)

### 6.1 Who fights

| Who | Spawned today as | 0.8.0 | 0.9.0 | Damage per blow (0.9.0) | Sword blows that drop him when alert: slash / thrust |
|---|---|---|---|---|---|
| Sentry, patrol (mansion, warehouse) | Ottokar's kit, `Tier::Professional`, mail | today's catch, 34 | fights with the sword | 50 `Blade` | 3 / 2 |
| Gerald (yard) | Gerald's kit, `Tier::Militia` | today's catch, 34 | fights with the sword | 50 `Blade` | 2 / 2 |
| Servant, sleeper | Gerald's kit (`Tier::Militia`, a sword in its scabbard) | today's catch, 34 | unarmed (Q54 e: "guards" are armed people): wears the kit without the sword; never takes the token; keeps away and calls for help (6.4, AI-008) | none | 2 / 2 |
| Watchman | no level spawns one | — | fights with the club | 34 `Blunt` | 2 / 2 |
| Dog | dog | never bites (`animal::dog`) | never bites; never in the arc | none | — |

Sentries and patrols take the tier of the job's employer (AI-007), set in the level data. Both employers of today's jobs
are rich (job 1, a cloth merchant who owns half the docks; job 2, the Harbour Guild, [story](story.md)), so both keep
`Professional` and look as today. Reason: AI-007 is met by data, and no armed guard of today changes his look or his
pictures. Servants and sleepers lose the sword they wear today, so pictures that show one change. Tests:
`role_and_job_give_the_tier_weapon_and_damage_of_the_table`, `servants_and_sleepers_carry_no_sword`.

### 6.2 States of a guard blow

A guard fights only while hunting (in pursuit, or in a fight state below). The catch of today goes; a blow is a sequence
of states with set times.

| State | Time | Guard does | Player sees and hears | Test (new) |
|---|---|---|---|---|
| Approach | until 1.0 m | within 2.0 m his speed is the player's speed away from him plus 1.4 m/s, at most 3.8 m/s: he walks up to a still player and runs after one who backs away; he runs (3.8 m/s) while the player holds a drawn bow within 4 m; weapon raised; parries a frontal melee blow (±60°) | footsteps, a bark ("There you are!"); a clang on a parry | `a_guard_walks_up_to_a_still_player_with_his_weapon_up`, `a_backpedalling_player_is_reached_within_2_s` |
| Stand-off | a pause of 0.4 to 0.8 s, seeded; 0 s while the player holds a drawn bow within 4 m | faces the player at 1.0 m, shuffles round to free space; parries a frontal melee blow | the weapon held ready; a clang on a parry | `a_ready_guard_parries_a_blow_from_the_front`, `a_drawn_bow_within_4_m_cuts_the_pause` |
| Wind-up | 0.6 s | steps after a player who backs away, at up to 1.4 m/s; turns at most 1.5 rad/s; parries a frontal melee blow; a wound does not stop him | the weapon goes back over the shoulder (club: up high); a grunt | `guard_attack_phases_have_their_set_times`, `slash_spam_never_cancels_a_wind_up` |
| Strike | 0.15 s, contact at its end | rooted; a wound does not stop the blow | a fast swing and a whoosh; a hit thuds, a block clangs, a miss gets a line ("Hold still!") | `a_strike_lands_only_within_1_25_m_and_60_degrees`, `a_wound_in_the_strike_does_not_stop_the_blow` |
| Recovery | 0.8 s | rooted, weapon low, off balance; no parry | the guard sways, off balance | `a_guard_in_recovery_takes_a_frontal_blow` |
| Stagger | 0.25 s | after a wound in the wind-up, the strike or the recovery: no parry; slides 0.5 m back (less where the guard wall check stops him), then Approach again; his pause starts when he arrives | a flinch, a curse | `a_cut_in_the_recovery_staggers_the_guard_back` |

### 6.3 Rules

- **Pause and token.** There is one attack token: one blow to watch at a time. A guard winds up only while he holds it.
  Each guard is ready after his own pause in stand-off, which starts on arrival, after each recovery and after each
  flinch, and runs on during another guard's blow. A ready guard takes the token when it is free; if two are
  ready, the one who waited longer; equal waits go to the lower id. The token is free at the end of a strike and when its
  holder falls or leaves the fight (out of reach, beyond 2.5 m, or not seen for 2 s; section 6.3). Reason: readable, yet two guards strike about twice as
  often as one. Tests: `the_token_passes_at_the_end_of_a_strike`, `the_token_is_free_when_its_holder_falls`,
  `equal_waits_give_the_token_to_the_lower_id`.
- **Hit at contact** when the player is within 1.25 m on the ground, with the feet at most 1.6 m apart in height, within
  ±60° of the guard's facing, and the line from the guard's eye to the player's chest is free of walls and closed doors
  (section 4.2). Damage as in 6.1. Reason: the vision's "one or two meaningful hits": two sword hits kill a healthy
  player.
- **Openings.** From the front (within ±60° of his facing) a guard can be wounded by a melee blow only in the strike,
  the recovery and the stagger; a frontal melee blow in approach, stand-off or wind-up is parried (clang). From the side
  or behind, and by arrows, he can be wounded in any state. No wound stops a wind-up or a strike once begun. A wound in
  approach or stand-off makes him flinch (0.25 s) and starts a new pause. A wound in the wind-up, the strike or the
  recovery makes him stagger, after the contact of his blow if it is still to come; so each blow of his gives one
  opening, and a cut from the side in the wind-up uses it up. A wound in the stagger adds its points and does not restart
  it. Reason (pass 1, #1): with "a wound cancels the wind-up", fast clicking (a blow every 0.55 s against a 0.6 s
  wind-up) froze a guard for good; with no cancel at all, neither clicking nor circling nor a point-blank arrow can,
  which keeps "you do not fight your way in" and needs no cancel path.
- **Step back.** From 1.0 m the player needs 0.25 m to leave the reach. After a reaction time of 0.25 s, 0.5 s are left
  until contact (wind-up 0.6 + strike 0.15 − 0.25). In the wind-up the guard steps after a player who backs away, at up
  to 1.4 m/s, so only the player's speed above 1.4 m/s opens the gap. With the ground acceleration of 30 m/s² the 0.25 m
  (0.30 m, to stay within his own slash at 1.3 m) take 0.23 s (0.26 s) walking at 3.0 m/s, 0.31 s (0.36 s) walking
  wounded (2.4) and 0.18 s (0.19 s) sprinting; walking severely wounded (1.8) they take 0.68 s, crouched (1.6) or with a
  drawn bow (1.6, section 4.6) 1.3 s: too late. So a step back started up to 0.45 s into the wind-up avoids the blow on
  foot or sprinting, and a crouched archer who backs away is hit. Reason (pass 1, #4): a rooted wind-up gave a backing
  player 1.55 s of a still target in every blow. Tests: `stepping_back_during_the_wind_up_avoids_the_blow` (game test),
  `a_backpedalling_archer_is_hit`.
- **Side step.** In the wind-up the guard turns at most 1.5 rad/s, so a player who circles him on 1.0 m leaves the ±60°
  of the strike in 0.70 s walking (too late for the 0.75 s from wind-up start, after the reaction time) and in 0.26 s
  sprinting (worked by hand, without the acceleration). Sprinting round him dodges the blow and gives a cut from the
  side; each wound is still a shout. Test: `a_player_who_sprints_round_the_wind_up_is_not_hit`.
- **Guards who see a fight.** A guard who sees a colleague in a fight (approach to stagger) treats it as an alarm call
  from that colleague (AI-004): full suspicion, last known point the colleague's, then pursuit once he sees the player.
  A guard who sees a colleague fall treats him as a body (AI-006). Test: `a_guard_who_sees_a_fight_joins_it`.
- **Sight in a fight.** In a fight state the player within 2.5 m counts as seen for 2 s after the guard last saw him,
  whatever the guard's facing. Reason (pass 1, #9 d): the guard sees 110°, so a player who circles him would otherwise
  turn the fight into a search in which the guard is no longer braced. Test:
  `a_player_who_circles_a_guard_stays_seen_for_two_seconds`.
- **Leaving the fight.** If the player is out of reach for 1.0 s, the guard goes back to Approach; beyond 2.5 m to
  Pursuit; without sight (after the 2 s above) to today's search. Tests:
  `a_player_out_of_reach_for_a_second_is_approached_again`, `a_player_beyond_2_5_m_is_pursued`, `a_fight_without_sight_for_2_s_becomes_a_search`.
- **Time.** The timers run on game time: a paused game holds every phase. Phases, blocks and contacts are judged when a
  timer crosses a phase boundary, not on the frame after, so the result is the same at 10, 30 and 144 frames per second.
  Tests: `a_paused_game_holds_a_guard_blow`, `guard_attack_phases_hold_at_10_30_and_144_fps`,
  `a_winding_up_guard_turns_at_most_1_5_rad_per_s`.

### 6.4 Keep away (0.9.0, AI-008)

A guard who cannot reach the player for 1.0 s (feet more than 1.6 m apart in height, or no path to within 1.25 m), and
every servant or sleeper in pursuit, keeps away: he calls for help (an alarm shout, loudness 2.0, AI-004), backs off to
the nearest point of his path within 10 m that the player's eye cannot see, and waits there, listening. If no such point
exists, he backs off to 4 m. He comes back into the fight when the player is within reach again. Reason: one behaviour
serves both the guard below a ledge and the unarmed servant; a guard who stood below and kept watch would be a still
target for arrows. Tests: `a_guard_below_a_ledge_calls_and_backs_out_of_sight`,
`a_servant_in_pursuit_never_takes_the_token_and_keeps_away`.

### 6.5 Diagram

Purpose of the diagram: the states of one guard in a fight in 0.9.0, with what moves him from one to the next. View
level: a state view of one rule (`rr_core::ai`), not a C4 view.

```mermaid
stateDiagram-v2
    [*] --> Pursuit: sees the player
    Pursuit --> Fight: within 2.0 m
    Pursuit --> Search: sight lost
    state Fight {
        [*] --> Approach
        Approach --> StandOff: at 1.0 m
        StandOff --> Approach: out of reach for 1.0 s
        StandOff --> StandOff: wounded - flinch 0.25 s, new pause
        StandOff --> WindUp: takes the token
        WindUp --> Strike: after 0.6 s
        Strike --> Recovery: contact - hit, blocked or missed, token passes
        Strike --> Stagger: wounded - after the contact
        Recovery --> Stagger: wounded
        Recovery --> StandOff: after 0.8 s
        Stagger --> Approach: after 0.25 s
    }
    Fight --> Pursuit: beyond 2.5 m
    Fight --> Search: not seen for 2 s
    Fight --> KeepAway: cannot reach for 1.0 s
    Pursuit --> KeepAway: unarmed
    KeepAway --> Fight: armed and within reach again
    Fight --> Down: killed or knocked out
    Down --> [*]
```

## 7. Blocking (0.9.0)

| Rule | Value | Reason | Test |
|---|---|---|---|
| Input | the `Cancel` action with the sword in hand (default: right mouse button) | no new binding; the same button eases a drawn bow | `cancel_with_the_sword_raises_a_block` |
| Raise | only with 0.25 stamina or more; below it the block does not rise ("Your arm says no.") | pass 1, #5: a broken block at 0 stamina still halved each blow, so pressing again kept 50 % for ever | `a_block_cannot_be_raised_below_a_quarter_stamina` |
| When it counts | raised before the strike phase begins and held at contact; raised during the strike is too late | WISH-068: "blocked during the wind-up" | `a_block_raised_during_the_wind_up_stops_the_blow` (game test) |
| Cost | 0.25 stamina per blocked blow; 0.05 per second while held; no regeneration while held, nor for 1.5 s after a blocked or broken blow | against one sword guard: timed blocks (held 0.45 s each) stop four blows from a full bar and the fifth hits; held all along, two blocks hold and the third breaks (section 12). Without the 1.5 s, stamina returns 0.425 per 2.15 s cycle against a cost of 0.2725, so timed blocks never run out; with 1.0 s they stop eight blows | `a_block_costs_a_quarter_of_the_stamina`, `a_held_block_regains_no_stamina`, `timed_blocks_against_one_guard_run_out` |
| Broken block | under 0.25 stamina at contact (a block raised with little stamina and held): half the damage passes, stamina goes to 0, and the block stays down until the button is pressed again | blocking buys time, not victory | `a_broken_block_lets_half_the_blow_through` |
| While blocking | walk ×0.5, no attack | a turtle must choose | `a_blocking_player_walks_at_half_speed` |
| Does not stop | blows from beyond ±60° of the view, arrows, falls, and anything with the blackjack or the bow in hand ("A blackjack parries nothing. It knows its place.") | a block is a sword skill, aimed at one guard | `a_block_does_not_stop_a_blow_from_the_side` |

The input in the vision's control table (R for cancel) differs from the code, where `Cancel` is the right mouse button
and R restarts. This design names the action, not the key; the vision table is a proposal and the code and manual win.

## 8. Damage, wounds and knockouts (0.9.0, WISH-072)

Guards get wound points instead of a count; an alert guard falls at 6.

"Unaware" in 0.9.0 means: not hunting (not alerted, pursuing or searching) and not seeing the player at the moment of
the hit (`sees_player` 0). A hit from behind (dot < −0.2) is always outside the 110° view, so a blade in the back
stays deadly. A guard who is not hunting but sees the player is wounded like an alert guard: he is alerted, shouts and
takes the points of the "alert" column. Reason (pass 1, #6): today a guard who investigates and stares at the player, or
who was just startled by a refused blackjack, dies from a sword blow from the front, which makes the silent frontal kill
the fastest way in, against PRD-007. This changes agreed behaviour, so Q62 asks the owner. The same meaning holds for
broadhead and fire arrows; blunt, water and poison arrows keep today's rules (section 3). The blackjack keeps its own rule (from behind, refused if braced). Test:
`a_sword_from_the_front_wounds_an_investigating_guard`.

| Hit | Unaware guard | Alert guard (points) | Professional (mail) | Test |
|---|---|---|---|---|
| Arrow, head (top 0.30 m of the guard's height) | dies | dies | dies | `a_head_hit_kills_an_unaware_guard` |
| Arrow, body | wounded: alert, shouts, turns to the arrow, slower | 2 (falls to the third) | 2 | `a_body_hit_wounds_and_alerts_an_unaware_guard`, `an_alert_guard_survives_two_body_hits_and_falls_to_the_third` |
| Sword slash | dies | 3 (two slashes) | 2 (three slashes) | `mail_turns_a_slash_but_not_a_thrust` |
| Sword thrust | dies | 3 | 3 (two thrusts) | the same |
| Blackjack from behind | knocked out | refused if braced, else knocked out | the same | today's tests |

- A wounded guard moves at ×0.75 (walk and run: 2.85 m/s). Test: `a_wounded_guard_moves_slower`.
- A wound sets the guard's state as in section 6.3 (flinch or stagger); arrows are never parried.
- Turning tests: `ai::tests::broadhead_and_fire_kill_unaware_guards` becomes the head and body tests above;
  `alert_guard_survives_one_wound_and_shouts` keeps its first half and loses "the second kills".
- Reasons: the bow is too strong with a full quiver (WISH-072); a thrust beats mail, which gives the hold a purpose and
  teaches the player to look at the guard. The tier moves from the guard model into `rr_core` (`ai::Guard`), so the rule
  can be tested there.

## 9. Health and healing

No change in either step (section 3). In 0.9.0 the numbers meet: a sword guard takes a healthy player to 50 HP
(wounded, speed ×0.8) with one hit and kills with the second. A club (a watchman, whom no level spawns yet) takes him to
66 (bruised), 32 (wounded), dead. Idle healing (0.5 HP per second) cannot outrun a fight. In 0.8.0 the catch of 34
stays: 66, 32, dead. Test: `two_guard_sword_hits_kill_a_healthy_player`.

## 10. Falls (the player's stay as today)

- Guards, 0.8.0 (K1): a hit that does not drop a guard plays a flinch of 0.25 s, held in `rr_game` and not saved; a hit
  that drops him plays today's fall. Test: `a_wound_plays_a_flinch_of_a_quarter_second`.
- Guards, 0.9.0 (WISH-066): the fall follows the hit direction (from behind: forward onto the face; from the side:
  twisted to that side; from the front: back or to the knees), the pose (running: forward) and a seeded chance; a wall
  or table within 0.6 m behind gives a slump; a blackjack gives the curl. The body rests on the floor and stays.

## 11. Noise and light

| Source | 0.8.0 | 0.9.0 | Test |
|---|---|---|---|
| Sword swing in the air | sound for the player only (today) | the same | — |
| Hit on a guard | hit sound (new `SoundId`, sword) or today's thud (blackjack); for guards the shout or the fall | the same | `a_sword_hit_plays_the_blade_hit_once` |
| Block or parry | — | `NoiseKind::Clash`, loudness 1.2 (heard up to about 6 m through a wall and 12 m in the open: the review's estimate, not verified) | `a_clash_is_heard_by_a_guard_in_the_next_room` |
| First stand-off of a guard | — | an alarm shout (2.0), calls guards within 15 m | `a_guard_who_starts_a_fight_calls_for_help` |
| Keep away | — | an alarm shout (2.0), calls guards within 15 m | `a_guard_below_a_ledge_calls_and_backs_out_of_sight` |
| Wound, body fall | shout 2.0, `BodyDrop` 0.9 × floor (today) | the same | today's tests |
| Nocked fire arrow | +0.12 light at the archer (a third of a candle) | the same | `carried_light_adds_to_the_light_around_but_never_past_full` |
| Fire arrow in flight and 8 s after it sticks | 0.12 light, gameplay reach 2.0 m; rendered 420 lm, 4 m | the same | `fire_arrows_burn_in_flight_and_a_while_after_sticking` |

In the dark (0.03) a crouched, still archer with a burning arrow is more than four times as visible, and the light gem
still reads 0: the fire arrow is a risk, not a beacon (WPN-006 asks "visible, risky").

## 12. Difficulty in numbers

All figures come from the rules above, computed step by step, not measured in the game. 0.9.0: pause P = 0.4 to 0.8
(0.6 in the tables, the range in brackets), wind-up W = 0.6, strike S = 0.15, recovery R = 0.8, stagger 0.25.

**A still player.** Seconds until a player who stands still and does nothing is dead, from the moment the first guard
is in reach. Today and 0.8.0: three catches of 34 at 0, 1.5 and 3.0 s, one shared cooldown. 0.9.0: a guard alone hits
at P + W + S, then every R + P + W + S (2.15 s); with more guards the token passes at each strike end (section 6.3).

| Guards | Today and 0.8.0 | 0.9.0, every armed guard of today's levels (sword, 50) | 0.9.0, a watchman (club, 34; none spawned yet) |
|---|---|---|---|
| one | 3.0 | 3.5 (3.1 to 3.9) | 5.65 (5.05 to 6.25) |
| two | 3.0 | 2.1 (1.9 to 2.3) | 3.5 (3.1 to 3.9) |
| three | 3.0 | 2.1 (1.9 to 2.3) | 2.85 (2.65 to 3.05) |

**A blocking player, one sword guard (0.9.0).** Held all along from the start: blocks at 1.35 and 3.5 s, broken at
5.65 s (25 passes), hits at 7.8 and 9.95 s: dead at 9.95 s. Timed blocks (raised 0.45 s before each contact): blocks at
1.35, 3.5, 5.65 and 7.8 s; at 9.95 s the bar is below 0.25 and the blow hits (50 HP left, stamina cap 0.7); blocks at 12.1
and 14.25 s; dead at 16.4 s.

**A fighting player, 0.8.0 (today's rules with the arc).** Against alert guards (two cuts each), first contact 0.22 s
after a press made as a guard comes into reach, a blow every 0.55 s: one guard falls at 0.77 s for 34 HP, two at 1.87 s
for 68 HP, three at 2.97 s against the third catch at 3.0 s.

**A skilled player against one alert guard, 0.9.0.** On foot, not crouched, he steps back to 1.3 m in each wind-up and cuts so that the blow
lands at the guard's contact (a slash pressed 0.22 s before it, a thrust 0.51 s before it). After each wound the guard
staggers to 1.8 m and walks back to 1.0 m in 0.57 s, then pauses and winds up again. Gerald (militia): two cuts, 3.5 s
(3.1 to 3.9). A sentry or patrol in mail: two thrusts, 3.5 s (3.1 to 3.9), or three slashes, 5.7 s (5.1 to 6.3).
Each cut is a shout that calls guards within 15 m, and each stand-off begins with an alarm shout.

Test: `the_time_to_beat_a_still_player_matches_the_design_table` (new, 0.9.0) drives `ai::tick` with a still player at
10, 30 and 144 frames per second and compares the time of death with this table; it does not recompute the formula.
Test: `timed_blocks_against_one_guard_run_out` checks the blocking line the same way.

## 13. Tests per acceptance item

A name with a `tests::` path exists today; a name with its module in brackets is new (or comes from a branch).

| Wish, item | Test (crate, module) | Release |
|---|---|---|
| 057: 0.6 m apart (±0.005 m); stand-off about 1.0 m; walk-in stops at 0.6 m; another floor does not block; a patrol post under the player does not stall; a crouched player one step below is caught | the tests of the section 5 table, one per row; the guard tests add a ±0.005 m check to each 0.6 m figure | 0.8.0 |
| 057: a blow at 1.25 m, standing and crouched, not at 1.4 m | `a_guard_strikes_at_1_25_m_standing_and_crouched_but_not_at_1_4_m` (`body`) (new) | 0.8.0 |
| 057 (pass 1): a player on a 1.5 m crate is caught; a hidden player who is bumped is noticed; two patrols pass in a 1.0 m door | `a_player_on_a_1_5_m_crate_is_caught` (`body`), `a_guard_who_bumps_a_hidden_player_notices_him` (`ai`), `two_patrols_meeting_in_a_one_metre_door_both_pass` (`guards`) | 0.8.0 |
| 057: the autoplay still passes | `autoplay_completes_the_tutorial_headless`, `tests/autoplay_missions.rs` | 0.8.0 |
| 067: reach from the tip at contact, within 5 cm | `reach_and_tip_agree_within_5_cm` (`viewmodel::swing`) | 0.8.0 |
| 067: the first guard in the arc takes the hit at 30, 60, 144 fps; never through a wall | `the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps`, `a_blow_through_a_wall_misses` (`equipment`) | 0.8.0 |
| 067: a hit sound and a flinch or today's fall | `a_sword_hit_plays_the_blade_hit_once`, `a_wound_plays_a_flinch_of_a_quarter_second` | 0.8.0 |
| 067: the tutorial cosh route passes | `autoplay_completes_the_tutorial_headless` | 0.8.0 |
| 068: the design is red-teamed | record `docs/reviews/v0.8.0-combat-design.md` (pass 1 worked in; pass 2 open) | 0.8.0 |
| 068: wind-up, strike, recovery with set times | `guard_attack_phases_have_their_set_times`, `guard_attack_phases_hold_at_10_30_and_144_fps`, `slash_spam_never_cancels_a_wind_up` (`ai`) | 0.9.0 |
| 068: a blow avoided by stepping back | `stepping_back_during_the_wind_up_avoids_the_blow` (`guards`); `a_backpedalling_player_is_reached_within_2_s`, `a_backpedalling_archer_is_hit` (`ai`) | 0.9.0 |
| 068: a blow blocked during the wind-up | `a_block_raised_during_the_wind_up_stops_the_blow`, `timed_blocks_against_one_guard_run_out` (`equipment`) | 0.9.0 |
| 068: a fight makes noise that guards hear | `a_clash_is_heard_by_a_guard_in_the_next_room` (`guards`) | 0.9.0 |
| 072: a head hit kills an unaware guard; a body hit wounds and alerts | `a_head_hit_kills_an_unaware_guard` (`ai`), `a_body_hit_wounds_and_alerts_an_unaware_guard` | 0.9.0 |
| 072: an alert guard survives two body hits and falls to the third | `an_alert_guard_survives_two_body_hits_and_falls_to_the_third` (`ai`) | 0.9.0 |
| 072: a wounded guard moves slower | `a_wounded_guard_moves_slower` (`ai`) | 0.9.0 |
| 072: an arrow from the north turns the guard north | `an_arrow_from_the_north_turns_the_guard_north` (`arrows`) | 0.9.0 |
| 066: each direction its own fall; same seed, same fall; wall or table gives the slump | `each_hit_direction_gives_its_own_fall` (`falls`), `the_same_seed_gives_the_same_fall`, `a_wall_behind_gives_the_slump` | 0.9.0 |
| 066: the body rests on the floor; carrying still works | `a_fallen_body_rests_on_the_floor` (`falls`), today's carry tests | 0.9.0 |
| 073: wood keeps an arrow; stone drops it and breaks one in four (seeded) | `an_arrow_in_wood_stays` (`arrows`), `an_arrow_on_stone_breaks_one_time_in_four` | 0.9.0 |
| 073: a picked-up arrow adds one, up to 20 | `a_picked_up_arrow_adds_one_up_to_the_limit` (`inventory`) | 0.9.0 |
| 073: an arrow in a guard falls with the body; save and load keep stuck arrows; at most 60 | `an_arrow_in_a_guard_falls_with_him` (`arrows`), `stuck_arrows_survive_save_and_load` (`savegame`), `the_sixty_first_arrow_removes_the_oldest` (`arrows`) | 0.9.0 |

## 14. Saves and releases

- 0.8.0 adds no saved field (D9, `SAVE_VERSION` 4): the blow in progress, the flinch, the raised arm and its 0.2 s, and
  the hit stop live in `rr_game` and are dropped by a load; the bump into a hidden player uses the guard's suspicion
  and last known point, which are saved today. Test: `published_v0_7_0_quicksaves_round_trip` (C2b).
- 0.9.0 saves more of `ai::Guard` (fight state and timer, pause, wound points, tier, slowed, the keep-away point), the
  token holder, the block, the fall pose and the stuck arrows, so it raises `SAVE_VERSION` to 5. A version 4 guard
  loads in Pursuit or calm as saved, with one old wound as 3 points. Test:
  `a_version_4_save_loads_with_old_wounds_as_points`.

## 15. Open points

- Red team pass 2 of this revision is open (S1 is done when no HIGH or MEDIUM finding is left).
- Q61: the yard route 0.3 m closer, or a longer cosh; S4 gives the reach from the tip. Q62: who dies from one sword
  blow (0.9.0). Q63: sprint stays free, and a drawn bow slows the player (0.9.0). Each proposed GO holds unless the owner
  changes it.
- Not verified here: whether patrols meet in 1.0 m doors in today's levels, and whether the bump rule (section 5) lets
  the tutorial autoplay pass when the scripted player stands in Gerald's way (S3 runs both autoplay journeys); the
  stair angles come from the piece boxes in `campaign::mansion` and `campaign::warehouse`, not from a walk in the game
  (the yard, `rr_game::level`, has no stair piece); the state diagram was not rendered here; the clash distances (1.2) are set by their 0.9.0 test. Blood (WPN-003) and fire on objects (WPN-006) stay open.
