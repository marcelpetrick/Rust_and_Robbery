<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Combat design

Status: 2026-12-24, draft for its red team (study S1 of [plan v0.8.0](../../plans/v0.8.0.md)). Nothing here is built yet
unless it is marked "today".
Purpose: say how a fight works in v0.8.0 "the fight" and v0.9.0 "the fight, part 2", with a number, a reason and a test
for each rule, so the streams can be built test first.
Owner wishes (see [owner wishes](../decisions/0002-owner-wishes.md)): WISH-068 "review and rethink the whole combat
system", "give them realistic attack animations"; WISH-034, 035, 053, 054, 057, 058, 066, 067, 072 and 073.
Requirements: PRD-007, WPN-001 to WPN-011, HLT-001 to HLT-005, AI-001 to AI-008, DEC-006 and DEC-007 of
[the vision](../vision.md) and [the traceability table](../traceability.md).
Rules: `rr_core::ai`, `rr_core::health`, `rr_core::stealth`, `rr_core::body` (new, from `wip/reach`). Game side:
`rr_game::equipment`, `rr_game::guards`, `rr_game::viewmodel`, `rr_game::falls`. Look of the blows: [the melee swings
study](melee-swings.md) (fixes X1 to X9).

## 1. What the player should feel

1. **Readable.** Every blow, yours or a guard's, shows its wind-up before it lands; you can tell why you were hit.
2. **Fair.** The rules are the same for both sides: reach is measured on the ground, centre to centre, on the same
   floor. A blow lands where the weapon is seen to meet the body.
3. **Tense.** Two sword hits kill you. One guard is a fight you can win; two are a fight you should leave.
4. **Loud, risky, never the best way.** Each wound is a shout, each parry or block a clang, each fallen guard a body
   drop, and the shout calls guards within 15 m. Blows and blocks cost stamina; wounds slow you; healing is slow. A
   fight never pays (PRD-007): loot, objectives and rewards are the same whether you fight, knock out or sneak, bodies
   raise the alarm (AI-006), and sneaking past is faster. Running away works: sprint 5.5 m/s beats a guard's 3.8 m/s.
5. **A little funny.** Refusals, misses and stand-offs get a dry line ("Never the front. He saw that coming.").

## 2. Today (v0.7.0) in numbers

| Rule | Value | Where |
|---|---|---|
| Player blow | Damage in the frame of the key press; reach 1.9 m from the eye to a point 1.2 m above the guard's feet, inside a cone (dot > 0.6, about 53°); one blow per 0.55 s | `equipment::melee`, `MELEE_REACH`, `SWING_TIME` |
| Sword on a guard | An unaware guard dies; an alert guard is wounded, shouts, and dies from the second wound | `ai::wound`, `LETHAL_WOUNDS` 2 |
| Blackjack | Knocks out from behind (dot < −0.2); refused from the front or by a braced guard (alerted or pursuing, facing his last known point, dot ≥ 0.3), who is then startled | `ai::knock_out`, `KNOCKOUT_FACING_DOT` |
| Arrows | Broadhead and fire kill an unaware guard; an alert guard dies from the second. Blunt knocks out an unaware guard. Water startles. Poison kills after 5 s | `ai::hit_by_arrow` |
| Guard blow | A pursuing guard with sight catches the player at 1.6 m eye to eye: 34 damage (always `Blade`), no wind-up, then 1.5 s cooldown. The cooldown is one shared timer for all guards | `ai::CATCH_DISTANCE`, `guards::CATCH_DAMAGE`, `CatchCooldown` |
| Player health | 100 HP; bruised below 80 %, wounded below 55 %, severe below 30 % (speed ×0.95, ×0.8, ×0.6); a severe wound sticks | `health` |
| Healing | 1 HP per 2 s standing still; food 5 to 18 HP; never lifts a severe wound; full health at each new mission | `IdleRegen`, `FoodKind::heal_amount` |
| Player falls | No damage up to 7 m/s, then 12 HP per m/s | `fall_damage` |
| Noise of a fight | The swing is silent for guards; a wound makes a shout (loudness 2.0, alarm call heard within 15 m); a falling body makes `BodyDrop` 0.9 × floor | `stealth`, `falls::watch_collapses` |
| Bodies | Nothing keeps a guard out of the player's body | — |

## 3. What stays exactly as today, in both steps

- Health, injury levels and effects, food, idle healing, full health per mission, death and restore by loading (HLT-001
  to HLT-005; `health::tests`, `vitals::tests::lethal_damage_ends_the_attempt_once`). Player falls and landing noise.
- The blackjack: from behind only, refused by a braced guard; a knocked-out guard stays down
  (`equipment::tests::the_sword_cuts_straw_and_the_blackjack_naps_a_guard_from_behind`).
- Water, blunt and poison arrows; the bow's draw, fatigue, sway and cancel (WPN-004 to WPN-008). One blow per 0.55 s.
- No reward or penalty for any outcome (PRD-007). Guard senses, alarm calls (15 m), bodies (AI-001 to AI-006).

## 4. Player weapons

### 4.1 Timing of a blow (0.8.0)

Times in seconds from the key press. The port (W2, `viewmodel::blow` of `wip/weapons`) brings the phases; V4 moves the
slash contact (X7) and trims the thrust recovery so that no blow is longer than today (X9).

| Blow | Wind-up | Fast part | Contact | Recovery | Sum | Test |
|---|---|---|---|---|---|---|
| Sword slash (tap) | 0.12 | arc 0.15 | W2: 0.195 (50 % of the arc); V4: 0.22 (65 %) | 0.25 | 0.52 | `slash_contact_lies_at_sixty_five_percent_of_the_arc` (new, V4) |
| Sword thrust (hold) | 0.12, then wait until the hold reaches 0.30 | pull 0.09, lunge 0.12 | 0.51 after the press | 0.22 (port: 0.26) | 0.55 + the wait | `the_phases_have_the_planned_lengths` (branch, updated in V4) |
| Blackjack cosh | raise 0.16 | strike 0.07 | 0.23 | bounce 0.08, back 0.20 | 0.51 | `every_blow_starts_and_ends_at_rest` (branch) |

- The wait for a thrust is the player's own time, like holding a drawn bow; it is not part of the blow. Reason: a tap
  must cut at once, and only a deliberate hold may turn into the slower, longer thrust.
- A hit adds a hit stop of 65 ms (X8) on top, only on a hit. The next blow may start 0.55 s after the last one began; if
  the old one is still recovering, the new one starts from the current pose. Tests (new):
  `the_hit_stop_lasts_65_ms_at_any_frame_rate`, `a_blow_started_during_the_recovery_starts_from_the_current_pose`.
- Switching weapons, loading or leaving play drops a blow in progress; a paused game holds it (branch:
  `switching_weapons_mid_blow_drops_it`, `a_blow_ends_when_play_ends`).

### 4.2 Reach and arc (0.8.0, K1; S4 confirms each number from the tip within 5 cm)

| Blow | Reach on the ground, centre to centre, same floor | Arc | Reason |
|---|---|---|---|
| Slash | 1.6 m | from 50° right to 50° left of the view (or back) | arm and blade; outreaches the guard's 1.25 m by a step |
| Thrust | 1.75 m | ±15° of the view centre | the lunge adds 15 cm; it trades time for reach |
| Cosh | 1.3 m | ±20° of the view centre | a short club needs a short distance; it is a sneak tool |

- The first guard the arc meets takes the blow; then the dummies. Today's cone (1.9 m, ±53°, at the press) goes.
  "Same floor" compares the feet (`animal::same_floor`, under 1.0 m), never the eyes (section 5). Tests:
  `the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps`, `a_guard_outside_the_arc_is_not_hit`,
  `reach_and_tip_agree_within_5_cm`.
- The yard autoplay strikes the dummy from 1.0 to 1.6 m (plan v0.8.0, section 3). A 1.3 m cosh misses beyond 1.3 m.
  Proposed: the yard route stops 0.3 m closer (0.7 to 1.3 m), and the cosh keeps 1.3 m. The plan (S4) gives this
  choice to the owner. Test: `autoplay_completes_the_tutorial_headless`.

### 4.3 What a blow does (rules)

| Target | 0.8.0 (today's rule, at contact) | 0.9.0 |
|---|---|---|
| Unaware guard, sword | dies | dies (a blade in the back stays deadly) |
| Alert guard, sword | 1st hit wounds (shout, flinch), 2nd kills | wound points, section 8 |
| Guard in front, blackjack | refused, startled | refused, startled |
| Guard from behind, blackjack | knocked out unless braced | the same |

A thrust has the same rule as a slash in 0.8.0; it differs only in look, reach and time. Reason: D9 keeps the save
format, and armour is a 0.9.0 rule. Test: `a_thrust_and_a_slash_wound_alike` (new, K1).

### 4.4 Rule changes of the port, kept or changed (D3, D4)

| Rule of `wip/weapons` | Decision | Test |
|---|---|---|
| Damage at contact, not at the key press | kept: what is seen and what is felt happen together | `a_blow_lands_at_its_contact_not_at_the_press` (branch) |
| A held attack turns the cut into a thrust after 0.30 s | kept, with the 0.22 s recovery of 4.1 | `a_long_hold_turns_the_slash_into_a_thrust` (branch) |
| A nocked fire arrow adds 0.12 light at the archer | kept (section 11) | `only_a_nocked_fire_arrow_lights_the_archer` (branch) |
| Choosing an arrow (4 to 8) takes the bow in hand, from slack | kept; without a bow a note says so | `choosing_an_arrow_puts_it_on_the_bow`, `number_keys_choose_arrows_and_take_up_the_bow` (branch) |
| `land_blow` writes its own `BodyDrop` noise | changed: dropped; `falls::watch_collapses` already sends it | `a_knockout_makes_one_body_drop_noise` (new) |
| No "braced" refusal | changed: today's refusal stays, judged at contact | `a_braced_guard_refuses_the_blackjack_at_contact` (new) |

### 4.5 Sword stamina (0.9.0)

Each sword blow costs 0.15 stamina, and stamina does not come back during a blow; with less than 0.15 the blow does not
start ("Your arm files a complaint."). Reason: the vision says stamina matters for the sword. A full bar gives six blows
in a row, then 0.6 s of rest per blow (0.25 per second). Test:
`a_sword_blow_costs_stamina_that_does_not_return_mid_blow` (new).

## 5. Guards at arm's length (0.8.0, WISH-057, R1 and R2)

Numbers of `rr_core::body` (`wip/reach`, study S3 of plan v0.5.1). The only rule change is the reach: 1.25 m on the
ground instead of 1.6 m eye to eye. Damage (34), cooldown (1.5 s, shared) and the catch without a wind-up stay in 0.8.0.
"(branch)" marks a test that exists on `wip/reach`; the rest are new.

| Rule | Value | Decision | Test |
|---|---|---|---|
| Body radius, contact | 0.3 m, 0.6 m | kept | `the_numbers_leave_an_arm_between_the_bodies` (branch) |
| Stand-off of a pursuing guard | 1.0 m | kept | `a_pursuing_guard_keeps_its_stand_off_and_others_only_do_not_touch` (branch) |
| Guard reach | 1.25 m on the ground | kept | `a_pursuing_guard_strikes_from_arms_length_and_never_closer` (branch) |
| Same floor | feet less than 1.0 m apart in height | changed: the branch (`body::within_reach`) compares the eyes. Guard eyes are 1.57 to 1.72 m (`model::eye_height`); a crouched eye (0.88 m) one 0.3 m step down is 0.99 to 1.14 m below them, mostly "another floor" | `a_crouched_player_one_step_below_is_caught` |
| Player above a guard | feet 1.0 m or more higher | kept: out of reach both ways, the same rule for both | `a_player_a_metre_up_is_out_of_reach_both_ways` |
| Blows while closing in | from 1.25 m down to 1.0 m | kept in 0.8.0: today's catch at a shorter range; gone in 0.9.0 | `pursuit_catches_at_arms_length_on_the_ground` (branch) |
| Held sense | arrived within 1.1 m when a body cut the step short | kept: a patrol post under the player must not stall a guard | `a_hidden_player_standing_on_a_patrol_post_does_not_stall_the_guard` (branch) |
| Step round the player | guards not in pursuit, anticlockwise | kept; a held guard who makes no progress for 3 s counts as arrived | `a_guard_does_not_wait_for_ever_in_a_one_metre_passage` |
| Guard wall check | 0.3 to 1.8 m above the feet, as the nav grid | kept: a cut step never ends in a wall | `a_guard_step_cut_short_into_a_wall_is_not_taken` (branch) |
| Player walks into a guard | stops at 0.6 m; lying, carried or other-floor guards do not block | kept (R2) | `the_player_cannot_walk_through_a_standing_guard`, `guards_lying_down_carried_or_on_another_floor_do_not_block` (branch) |
| Player drops onto a guard | the landing moves out to 0.6 m, towards where the player came from | new: the branch leaves him inside | `a_player_who_drops_onto_a_guard_ends_outside_him` |
| Guard and guard | keep 0.6 m apart, as guard and player | new: the branch only keeps guards off the player | `two_guards_a_metre_apart_do_not_overlap` |
| Guard saved inside the player | moved out to 0.6 m when the guards spawn; the save stays as saved | new | `a_guard_saved_inside_the_player_is_moved_apart_at_spawn` (game); `published_v0_7_0_quicksaves_round_trip` keeps "loaded equals saved" |

R1 shows the blow: a pursuing guard within 2.0 m raises his weapon arm; on the catch frame the arm is at its contact key
and follows through for 0.3 s. Tests (new): `a_pursuing_guard_raises_his_arm_within_two_metres`,
`the_guard_arm_shows_contact_on_the_catch_frame`. The wind-up comes in 0.9.0.

## 6. Guard attacks (0.9.0, WISH-068)

A guard fights only in pursuit, with sight. The catch of today goes; a blow is a sequence of states with set times.

| State | Time | Guard does | Player sees and hears | Test (new) |
|---|---|---|---|---|
| Approach | until 1.0 m | runs (3.8 m/s); within 2.0 m walks (1.4 m/s), weapon raised; parries a frontal blow (±60°) | footsteps, a bark ("There you are!"); a clang on a parry | `a_guard_walks_with_his_weapon_up_within_two_metres` |
| Stand-off | a pause of 0.4 to 0.8 s, seeded | faces the player at 1.0 m, shuffles round to free space; parries a frontal blow | the weapon held ready; a clang on a parry | `a_ready_guard_parries_a_blow_from_the_front` |
| Wind-up | 0.6 s | rooted; turns at most 1.5 rad/s | the weapon goes back over the shoulder (club: up high); a grunt | `guard_attack_phases_have_their_set_times` |
| Strike | 0.15 s, contact at its end | rooted | a fast swing and a whoosh; a hit thuds, a block clangs, a miss gets a line ("Hold still!") | `a_strike_lands_only_within_1_25_m_and_60_degrees` |
| Recovery | 0.8 s | rooted, weapon low, off balance; no parry | the guard staggers half a step | `a_guard_in_recovery_takes_a_frontal_blow` |

- **Pause and token.** There is one attack token: one blow to watch at a time. A guard winds up only while he holds it.
  Each guard is ready after his own pause in stand-off, which starts on arrival and after each recovery and runs on
  during another guard's blow. A ready guard takes the token when it is free; if two are ready, the one who waited
  longer. Reason: readable, yet two guards strike about twice as often as one. Test:
  `the_token_passes_at_the_end_of_a_strike`.
- **Hit at contact** when the player is within 1.25 m on the ground, on the same floor and within ±60° of the guard's
  facing. Sword guards (militia, professional) deal 50 `Blade`; watchmen deal 34 `Blunt` with the club. Reason: the
  vision's "one or two meaningful hits": two sword hits kill a healthy player, three club hits do.
- **Openings.** A guard can be wounded from the front only in wind-up, strike and recovery; from the side or behind
  (beyond ±60°) always. A wound during a wind-up cancels it: flinch (0.25 s), back to stand-off with a new pause. So a
  player who backs away and slashes an approaching guard hears clangs, not wounds.
- **Step back.** From 1.0 m the player needs 0.25 m to leave the reach. After a reaction time of 0.25 s, 0.35 s of the
  wind-up are left; walking (3.0 m/s) needs 0.08 s, crouched (1.6) 0.16 s, crouched and severely wounded (0.96) 0.26 s.
  The guard is rooted, so stepping back works if started in the first half of the wind-up. Test:
  `stepping_back_during_the_wind_up_avoids_the_blow` (game test).
- **Guards who see a fight.** A guard who sees a colleague in a fight (approach to recovery) treats it as an alarm call
  from that colleague (AI-004): full suspicion, last known point the colleague's, then pursuit once he sees the player.
  A guard who sees a colleague fall treats him as a body (AI-006). Test: `a_guard_who_sees_a_fight_joins_it`.
- If the player is out of reach for 1.0 s, the guard goes back to Approach; beyond 2.5 m to Pursuit; without sight to
  today's search. A guard who cannot reach a player 1.0 m or more above him backs off to 2.5 m and keeps watch.

Purpose of the diagram: the states of one guard in a fight in 0.9.0, with what moves him from one to the next. View
level: a state view of one rule (`rr_core::ai`), not a C4 view.

```mermaid
stateDiagram-v2
    [*] --> Pursuit: sees the player
    Pursuit --> Approach: within 2.0 m
    Approach --> Pursuit: beyond 2.5 m
    Approach --> StandOff: at 1.0 m
    StandOff --> WindUp: takes the token
    StandOff --> Approach: player out of reach for 1.0 s
    WindUp --> Strike: after 0.6 s
    WindUp --> StandOff: wounded, flinch 0.25 s
    Strike --> Recovery: contact - hit, blocked or missed, token passes
    Recovery --> StandOff: after 0.8 s
    Pursuit --> Search: sight lost
    WindUp --> Down: killed or knocked out
    Recovery --> Down: killed or knocked out
    StandOff --> Down: killed or knocked out
    Down --> [*]
```

## 7. Blocking (0.9.0)

| Rule | Value | Reason | Test |
|---|---|---|---|
| Input | the `Cancel` action with the sword in hand (default: right mouse button) | no new binding; the same button eases a drawn bow | `cancel_with_the_sword_raises_a_block` |
| When it counts | raised before the strike phase begins and held at contact; raised during the strike is too late | WISH-068: "blocked during the wind-up" | `a_block_raised_during_the_wind_up_stops_the_blow` (game test) |
| Cost | 0.25 stamina per blocked blow; 0.05 per second while held, no regeneration while held | at most four blocks from a full bar if raised just in time; held all along against one sword guard, two hold and the third breaks (section 12) | `a_block_costs_a_quarter_of_the_stamina` |
| Broken block | under 0.25 stamina at contact: half the damage passes, stamina goes to 0, and the block stays down until the button is pressed again | blocking buys time, not victory | `a_broken_block_lets_half_the_blow_through` |
| While blocking | walk ×0.5, no attack | a turtle must choose | `a_blocking_player_walks_at_half_speed` |
| Does not stop | blows from beyond ±60° of the view, arrows, falls, and anything with the blackjack or the bow in hand ("A blackjack parries nothing. It knows its place.") | a block is a sword skill, aimed at one guard | `a_block_does_not_stop_a_blow_from_the_side` |

The input in the vision's control table (R for cancel) differs from the code, where `Cancel` is the right mouse button
and R restarts. This design names the action, not the key; the vision table is a proposal and the code and manual win.

## 8. Damage, wounds and knockouts (0.9.0, WISH-072)

Guards get wound points instead of a count; an alert guard falls at 6. Unaware guards keep today's sword rule.

| Hit | Unaware guard | Alert guard (points) | Professional (mail) | Test |
|---|---|---|---|---|
| Arrow, head (top 0.30 m of the guard's height) | dies | dies | dies | `a_head_hit_kills_an_unaware_guard` |
| Arrow, body | wounded: alert, shouts, turns to the arrow, slower | 2 (falls to the third) | 2 | `a_body_hit_wounds_and_alerts_an_unaware_guard`, `an_alert_guard_survives_two_body_hits_and_falls_to_the_third` |
| Sword slash | dies | 3 (two slashes) | 2 (three slashes) | `mail_turns_a_slash_but_not_a_thrust` |
| Sword thrust | dies | 3 | 3 (two thrusts) | the same |
| Blackjack from behind | knocked out | refused if braced, else knocked out | the same | today's tests |

- A wounded guard moves at ×0.75 (walk and run). Test: `a_wounded_guard_moves_slower`.
- Turning tests: `ai::tests::broadhead_and_fire_kill_unaware_guards` becomes the head and body tests above;
  `alert_guard_survives_one_wound_and_shouts` keeps its first half and loses "the second kills".
- Reasons: the bow is too strong with a full quiver (WISH-072); a thrust beats mail, which gives the hold a purpose and
  teaches the player to look at the guard. The tier moves from the guard model into `rr_core` (`ai::Guard`), so the rule
  can be tested there.

## 9. Health and healing

No change in either step (section 3). In 0.9.0 the numbers meet: a sword guard takes a healthy player to 50 HP
(wounded, speed ×0.8) with one hit and kills with the second; a club takes him to 66 (bruised), 32 (wounded), dead.
Idle healing (0.5 HP per second) cannot outrun a fight. Test: `two_guard_sword_hits_kill_a_healthy_player`.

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
| Block or parry | — | `NoiseKind::Clash`, loudness 1.2 | `a_clash_is_heard_by_a_guard_in_the_next_room` |
| First stand-off of a guard | — | an alarm shout (2.0), calls guards within 15 m | `a_guard_who_starts_a_fight_calls_for_help` |
| Wound, body fall | shout 2.0, `BodyDrop` 0.9 × floor (today) | the same | today's tests |
| Nocked fire arrow | +0.12 light at the archer (a third of a candle) | the same | `carried_light_adds_to_the_light_around_but_never_past_full` |
| Fire arrow in flight and 8 s after it sticks | 0.12 light, gameplay reach 2.0 m; rendered 420 lm, 4 m | the same | `fire_arrows_burn_in_flight_and_a_while_after_sticking` |

In the dark (0.03) a crouched, still archer with a burning arrow is more than four times as visible, and the light gem
still reads 0: the fire arrow is a risk, not a beacon (WPN-006 asks "visible, risky").

## 12. Difficulty in numbers

Seconds until a player who stands still and does nothing is dead, from the moment the first guard is in reach.
Today and 0.8.0: three catches of 34 at 0, 1.5 and 3.0 s, one shared cooldown. 0.9.0: pause P = 0.4 to 0.8 (0.6 in the
table, the range in brackets), wind-up W = 0.6, strike S = 0.15, recovery R = 0.8. A guard alone hits at P + W + S, then
every R + P + W + S; with more guards the token passes at each strike end (section 6).

| Guards | Today and 0.8.0 | 0.9.0, sword guards (50) | 0.9.0, watchmen (34) |
|---|---|---|---|
| one | 3.0 | 3.5 (3.1 to 3.9) | 5.65 (5.05 to 6.25) |
| two | 3.0 | 2.1 | 3.5 |
| three | 3.0 | 2.1 | 2.85 |

A player who holds a block against one sword guard lasts about 10 s: blocks at 1.35 and 3.5 s, broken at 5.65 s (25
passes), hits at 7.8 and 9.95 s. A skilled player beats one alert militia guard in about 3 s: step back from the first
wind-up, cut in the recovery, cut again in the next wind-up. Test:
`the_time_to_beat_a_still_player_matches_the_design_table` (new, a rule test over this table, 0.9.0).

## 13. Tests per acceptance item

A name with a `tests::` path exists today; a name with its module in brackets is new (or comes from a branch).

| Wish, item | Test (crate, module) | Release |
|---|---|---|
| 057: 0.6 m apart (±0.005 m); stand-off about 1.0 m; walk-in stops at 0.6 m; another floor does not block; a patrol post under the player does not stall; a crouched player one step below is caught | the tests of the section 5 table, one per row; the guard tests add a ±0.005 m check to each 0.6 m figure | 0.8.0 |
| 057: a blow at 1.25 m, standing and crouched, not at 1.4 m | `a_guard_strikes_at_1_25_m_standing_and_crouched_but_not_at_1_4_m` (`body`) (new) | 0.8.0 |
| 057: the autoplay still passes | `autoplay_completes_the_tutorial_headless`, `tests/autoplay_missions.rs` | 0.8.0 |
| 067: reach from the tip at contact, within 5 cm | `reach_and_tip_agree_within_5_cm` (`viewmodel::swing`) | 0.8.0 |
| 067: the first guard in the arc takes the hit at 30, 60, 144 fps | `the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps` (`equipment`) | 0.8.0 |
| 067: a hit sound and a flinch or today's fall | `a_sword_hit_plays_the_blade_hit_once`, `a_wound_plays_a_flinch_of_a_quarter_second` | 0.8.0 |
| 067: the tutorial cosh route passes | `autoplay_completes_the_tutorial_headless` | 0.8.0 |
| 068: the design is red-teamed | record `docs/reviews/v0.8.0-combat-design.md` | 0.8.0 |
| 068: wind-up, strike, recovery with set times | `guard_attack_phases_have_their_set_times` (`ai`) | 0.9.0 |
| 068: a blow avoided by stepping back | `stepping_back_during_the_wind_up_avoids_the_blow` (`guards`) | 0.9.0 |
| 068: a blow blocked during the wind-up | `a_block_raised_during_the_wind_up_stops_the_blow` (`equipment`) | 0.9.0 |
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

- 0.8.0 adds no saved field (D9, `SAVE_VERSION` 4): the blow in progress, the flinch, the raised arm and the hit stop
  live in `rr_game` and are dropped by a load. Test: `published_v0_7_0_quicksaves_round_trip` (C2b).
- 0.9.0 saves more of `ai::Guard` (attack state and timer, wound points, tier, slowed), the fall pose and the stuck
  arrows, so it raises `SAVE_VERSION` to 5. A version 4 guard loads in Pursuit or calm as saved, with one old wound as 3
  points. Test: `a_version_4_save_loads_with_old_wounds_as_points`.

## 15. Open points

- The reach of 4.2 waits for study S4; the yard route or a longer cosh is the owner's choice (plan v0.8.0, S4). The
  clash loudness (1.2) is set by its 0.9.0 test; not verified here. Blood (WPN-003) and fire on objects (WPN-006) stay
  open.
