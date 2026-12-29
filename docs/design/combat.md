<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Combat design

Status: 2026-12-26, revision 6 (study N1 of [plan v0.9.0](../../plans/v0.9.0.md),
[record](../reviews/v0.9.0-numbers.md), merged with the 0.9.0 changes into `rc/v0.10.0`): **the numbers of the wound
points (0.10.0) and of the guard attacks (0.11.0) are checked; Q76 to Q79 are decided.** Revision 5 (2026-12-24, study
S1 of [plan v0.8.0](../../plans/v0.8.0.md)) settled the 0.8.0 rules. Revision 1 at `0d8102c` went through red team pass 1, revision 2 at
`4fba467` through pass 2, revision 3 at `f2a5cc3` worked in the findings of pass 2, and revision 4 at `545d2ed` set
the height rule decided on 2026-12-24 and recounted every raised top and stair of today's levels against it (record,
section 11) ([review record](../reviews/v0.8.0-combat-design.md)). Revision 4 went through red team pass 3; this
revision works in its ten findings (record, section 12; marked "pass 3"). Settled (the release of each is in the table below): the timing, reach,
height, arc and wall rules of the player's blows (section 4), and the guards at arm's length with the bump and the
narrow passage (section 5). Revision 6 works in study N1 (marked "N1"): the numbers of sections 4.3 to 4.6, 6 to 9 and 12, checked against seven
criteria and red-teamed twice, with owner questions Q76 to Q79. At the merge with 0.9.0 the slash keeps its contact at
0.195 s (Q75), and the figures of section 12 that N1 computed with 0.2175 s are recomputed or marked there.
Plan v0.10.0, revision 3 (2026-12-26), adds the knocked-out guard to section 8 and the stuck arrows of its red team
pass 2 to sections 13 and 14; the revision number of this design stays.
Built in 0.10.0 (2026-12-26 on): commits A1 to A3 of plan v0.10.0 (the wound points, who dies from
one sword blow, the sword lines; [record](../reviews/v0.10.0-wounds.md)) and the material half of B3a (what every
surface is made of and the drop rule; [record](../reviews/v0.10.0-arrows.md)). Since 2026-12-27 also there: B1 and B2, the slow drawn bow, the zones scaled to the guard, the draw power
and the flinch of an arrow wound ([record](../reviews/v0.10.0-bow.md)); the arrow side of B3a and B3b, arrows that drop,
break, stay and are saved ([record](../reviews/v0.10.0-arrows.md)), with the review fixes and Q84 to Q86; and B4,
picking a shot arrow up, with Q87. Sections 4.6, 8, 13 and 14 say what is in the game and what is
not. The revision number of this design stays.
Built in 0.11.0 (2026-12-28 and 2026-12-29, not released): F1a to F6 of [plan v0.11.0](../../plans/v0.11.0.md), the
guard attacks, the parry, keep away and the block. The "As built" parts of sections 4.5, 6 and 7 say how; where an
older sentence differs from them, the "As built" parts win.
Unless the table below says "built", a rule is not built yet; "today" means v0.7.0.
**Release split** ([plan v0.8.0](../../plans/v0.8.0.md), D17, 2026-12-24; [plan v0.9.0](../../plans/v0.9.0.md), D1 and
D14, 2026-12-25). This table says which release builds each rule; it wins over a release named elsewhere in this file.

| Rules | Release | State on 2026-12-27 |
| --- | --- | --- |
| The phases of each blow and the hit at its contact (4.1, W2) | 0.8.0 | built |
| Guards at arm's length, with the height and wall rules for the guard's blow (section 5, R1 and R2) | 0.8.0 | built; `wip/reach2` merged into `rc/v0.8.0` on 2026-12-25 after its review ([record](../reviews/v0.8.0-guards.md)) |
| The player's arc, reach and one-target rule, with the height and wall rules for the player's blow (4.2, K1), the flinch and the hit sound (sections 10 and 11) | 0.9.0 | built; `wip/arc` merged into `rc/v0.9.0` on 2026-12-25 ([record](../reviews/v0.9.0-hits.md)); the reach-and-tip check came with V3 (`reach_and_tip_agree_within_5_cm`, merged on 2026-12-26) |
| The speed curve, early control and hit stop (4.1, V4) | 0.9.0 | built; the slash keeps its key pose at 50 % of the arc (Q75) |
| Who dies from one sword blow (the "0.9.0" column of 4.3, Q62, Q83), the wound points of blades and arrows and the slower wounded guard (section 8), and the sword lines (section 8) | 0.10.0 | built on `rc/v0.10.0` (A1 to A3 of [plan v0.10.0](../../plans/v0.10.0.md); [record](../reviews/v0.10.0-wounds.md)), not released |
| Moving with a drawn bow (4.6, Q63; moved by Q81); the draw power of an arrow, the zone spheres scaled to the guard, the flinch and turn of an arrow wound (section 8) | 0.10.0 | built on `rc/v0.10.0` (B1 and B2 of [plan v0.10.0](../../plans/v0.10.0.md), with the fixes of the review of B1 and Q84; [record](../reviews/v0.10.0-bow.md)), not released; numbers checked by N1 ([record](../reviews/v0.9.0-numbers.md)) |
| Arrows that stay, drop from stone and are picked up (WISH-073) | 0.10.0 | built: the material of every surface and the drop rule, and the saved record (section 14), on `rc/v0.10.0`; the arrow side of B3a and B3b, with Q85 and Q86, and B4, the pickup, with Q87, also there ([record](../reviews/v0.10.0-arrows.md)); not released |
| Sword stamina (4.5), guard attacks and keep away (section 6, with the guard's run at a drawn bow), blocking (section 7), the guard's damage to the player (section 9) and the difficulty (section 12) | 0.11.0 | numbers checked by N1; the duel model was run again with the slash contact of 0.195 s (study S2, section 12); built by 2026-12-29 (F1a to F6 of [plan v0.11.0](../../plans/v0.11.0.md), the "As built" parts of sections 4.5, 6 and 7), not released |
| The varied falls (section 10, WISH-066) | 0.12.0 | not built; moved from 0.11.0 by [plan v0.11.0](../../plans/v0.11.0.md), D1 |

Until K1, the player's blow keeps today's cone (1.9 m from the eye, about 53°), judged at its contact, with no wall
test. The guard's blow reaches 1.25 m on level ground, so in 0.8.0 the player outreaches a guard by more than in v0.7.0
(not measured in the game).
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

"0.9.0" in this heading names the step of the design; the release table above names the releases. 0.8.0 keeps
today's guard blow and damage (section 5). Point 2 holds for both sides from K1 (0.9.0). Points 3 and 4 hold
fully only from 0.11.0, with the guard attacks; the wound points of 0.10.0 are their first part (release table above).

1. **Readable.** Every blow, yours or a guard's, shows its wind-up before it lands; you can tell why you were hit.
2. **Fair.** The rules are the same for both sides: reach is measured on the ground, centre to centre. With the feet
   0.3 to 1.6 m apart in height a slash, a thrust and a guard's blow all reach 1.6 m; the cosh reaches 1.5 m at every
   height; less than 0.3 m apart each weapon keeps its own reach; further apart than 1.6 m, none. On level ground a
   blow lands where the weapon is seen to meet the body; in the height band it may land beyond the visible tip
   (section 15). Never through a wall.
3. **Tense.** From 0.11.0 two sword hits kill you. One guard is a fight you can win; two are a fight you should leave;
   three are death, because from three guards on a second token lets two of them wind up together (6.3, N1). Until
   then the catch of today stays (34 every 1.5 s, one cooldown for all guards), so two guards hurt no more than one.
4. **Loud, risky, never the best way.** Each wound is a shout, each parry or block a clang, each fallen guard a body
   drop, and the shout calls guards within 15 m. Blows and blocks cost stamina; wounds slow you; healing is slow (0.5 HP
   per second standing still: the 34 HP of one catch take 68 s). A fight never pays (PRD-007): loot, objectives and
   rewards are the same whether you fight, knock out or sneak, and bodies raise the alarm (AI-006). Running away works
   while you are not severely wounded: sprint 5.5 m/s (×0.8 = 4.4 m/s wounded) beats a guard's 3.8 m/s; severely
   wounded (×0.6 = 3.3 m/s) it does not. Sprint costs no stamina, today and in every step; from 0.10.0 a drawn bow
   slows you to 1.6 m/s (Q81), so you cannot walk backwards and shoot a guard who follows you (Q63). Free sprint leaves one
   loop open: draw while backing, loose, then sprint out of his wind-up (0.75 s from wind-up to contact against a 0.6 s
   draw): about one arrow every 1.0 to 1.4 s without being hurt (section 12). It stays a known limit (N1; Q77).
5. **A little funny.** Refusals, misses and stand-offs get a dry line ("Never the front. He saw that coming.").

## 2. Today (v0.7.0) in numbers

| Rule | Value | Where |
|---|---|---|
| Player blow | Damage in the frame of the key press; reach 1.9 m from the eye to a point 1.2 m above the guard's feet, inside a cone (dot > 0.6, about 53°); no wall test; lying and carried guards are skipped; one blow per 0.55 s | `equipment::melee`, `in_reach`, `MELEE_REACH`, `SWING_TIME` |
| Sword on a guard | An unaware guard (not alerted, pursuing or searching) dies; an alert guard is wounded, shouts, and dies from the second wound | `ai::wound`, `AwarenessState::is_alert`, `LETHAL_WOUNDS` 2 (both gone since A1 of 0.10.0: section 8) |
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
  (`equipment::tests::the_sword_cuts_straw_and_the_blackjack_naps_a_guard_from_behind`). Its reach and arc change
  with every blow of K1 (section 4.2, 0.9.0). 0.9.0 adds one case: a guard
  in a fight state is braced from every side (section 6.3; built in F1b of 0.11.0).
- Water, blunt and poison arrows; the bow's draw, fatigue, sway and cancel (WPN-004 to WPN-008); from 0.10.0 a drawn bow
  also slows the player (section 4.6, Q81). One blow per 0.55 s.
- No reward or penalty for any outcome (PRD-007). Guard senses, alarm calls (15 m), bodies (AI-001 to AI-006).
- Sprint costs no stamina (Q63). Dogs never bite and are never in the arc of a blow.

## 4. Player weapons

### 4.1 Timing of a blow (0.8.0; V4 in 0.9.0)

Times in seconds from the key press. The port (W2, `viewmodel::blow` of `wip/weapons`) brings the phases; V4 moves the
slash contact (X7) and trims the thrust recovery so that no blow is longer than today (X9).
v0.8.0 ships the W2 values: the slash contact 0.195 s after a quick tap, a thrust recovery of 0.26 s (so the thrust is
0.04 s longer than X9 allows) and no hit stop. Every "V4" value below is 0.9.0.

| Blow | Wind-up | Fast part | Contact | Recovery | Sum | Test |
|---|---|---|---|---|---|---|
| Sword slash (tap) | 0.12, longer while the key stays held (below) | arc 0.15 | max(0.12, release) + a share of the arc: + 0.075 (50 %), 0.195 for a quick tap. V4 kept 50 % (planned: 65 %, 0.2175; [Q75](../../questions.md), decided 2026-12-26 on the owner's word to answer open questions; the owner can revert it) | 0.25 | 0.52 for a quick tap | `a_tapped_slash_swishes_then_lands_once_then_ends` |
| Sword thrust (hold) | 0.12, then wait until the hold reaches 0.30 | pull 0.09, lunge 0.12 | 0.51 after the press | 0.22 (port: 0.26) | 0.55 + the wait | `the_phases_have_the_planned_lengths` (branch, updated in V4) |
| Blackjack cosh | raise 0.16 | strike 0.07 | 0.23 | bounce 0.08, back 0.20 | 0.51 | `every_blow_starts_and_ends_at_rest` (branch) |

- A tap held longer than 0.12 s waits wound up until the key is let go and then cuts (`blow.rs` of `wip/weapons`).
  So a slash reaches its key pose at max(0.12, release) + 0.075 s (its target is hit when the blade passes it,
  section 4.2); a click of 0.2 s reaches it at 0.275 s. Held to 0.30 s it turns into
  the thrust. The wait is the player's own time, like holding a drawn bow; it is not part of the blow. Reason: a tap must
  cut at once, and only a deliberate hold may turn into the slower, longer thrust. Test:
  `a_short_hold_waits_wound_up_and_cuts_on_release`.
- A hit adds a hit stop of 65 ms (X8) on top, only on a hit. The hit stop holds only the drawn pose; the blow's rule
  timer, the 0.55 s gate and the game run on, so the drawn blow ends up to 65 ms after its rules (pass 3, #9). The next
  blow may start 0.55 s after the last one began; if the old one is still recovering, in its rules or in its drawn
  pose, the new one starts from the current pose. Tests: `the_hit_stop_lasts_65_ms_at_any_frame_rate`,
  `the_hit_stop_holds_the_pose_but_not_the_rules`, `a_blow_started_during_the_recovery_starts_from_the_current_pose`.
  As built in V4: the stop starts in the frame in which the blow lands on a guard or the straw dummy, from the pose
  that frame shows, and holds the drawn weapon and the view's kick (not the view step); a miss or a blow that a wall
  stops has none (`the_hit_stop_starts_on_a_body_never_on_a_miss_or_a_wall`). A new blow ends what is left of a stop
  and eases in over 0.11 s, before its fast part begins (`a_press_at_the_gate_is_not_delayed_by_a_hit_stop`). The
  rules' last moment, a held thrust's contact at 0.51 s, lies before the gate, so a new blow never cuts one short
  (`no_blow_is_longer_than_the_gate_and_none_acts_after_it`).
- Switching weapons, loading or leaving play drops a blow in progress; a paused game holds it (branch:
  `switching_weapons_mid_blow_drops_it`, `a_blow_ends_when_play_ends`, `a_quickload_drops_a_blow_in_progress`).

### 4.2 Reach and arc (0.9.0, K1)

S4 (2026-12-24, on `study/arc`, [record](../reviews/v0.8.0-arc-study.md)) did not confirm the level-ground numbers from
the tips of the ported poses: they reach 1.41 m as seen for the slash, 1.47 m for the thrust and 0.90 m for the cosh, and
no arm stretch brings the blackjack to 1.5 m. The rule keeps 1.5 m for the cosh; the look follows with K1. The check of
each level-ground number from the tip within 5 cm stays open until then.

| Blow | Reach on the ground, centre to centre | Arc | Reason |
|---|---|---|---|
| Slash | 1.6 m | from 50° right to 50° left of the view (or back) | arm and blade; on level ground it outreaches the guard's 1.25 m by a step |
| Thrust | 1.75 m; 1.6 m with the feet 0.3 to 1.6 m apart (below) | ±15° of the view centre | the lunge adds 15 cm; it trades time for reach |
| Cosh | 1.5 m at every height | ±30° of the view centre | a sneak tool: behind a walking patrol it must stay close to the v0.7.0 blackjack (pass 3, #5; below). The arm is stretched in the pose so that the tip shows the 1.5 m on level ground; S4 found the drawn blackjack shorter; the look follows with K1 (0.9.0) |

- **A body in the arc** (Q72, decided 2026-12-25 on the owner's word to answer open questions; review of the blows that
  land, #2). A target counts when any part of its body lies in the arc: a column of 0.3 m radius (`body::BODY_RADIUS`)
  for a guard and for the dummy. For a target `d` metres away on the ground the half arc of the table above grows on
  both sides by asin(0.3 / max(d, 0.6)): at most 30°, as much as at 0.6 m, where two bodies touch. The reach is not changed: it is still measured on the ground, centre to centre
  (from the eye to the target's feet), with the numbers of the table. So a guard whose centre stands 1.65 m away is out of
  a slash's reach, although his body comes within 1.35 m. Reason: close in front a guard is wide; with only his centre counted a
  thrust missed a lone guard 0.8 m away at 15° to 22°, whose body covers the crosshair, and a slash missed one 0.6 to
  0.8 m away at 52° to 75°, whose body the blade visibly crosses (0.8.1's cone of ±53° hit both). The half arc a body
  fills, by distance:

  | Distance on the ground | 0.6 m | 0.8 m | 1.0 m | 1.2 m | 1.5 m | 1.6 m | 1.75 m |
  |---|---|---|---|---|---|---|---|
  | The body adds | 30.0° | 22.0° | 17.5° | 14.5° | 11.5° | 10.8° | 9.9° |
  | Slash (±50°) | ±80.0° | ±72.0° | ±67.5° | ±64.5° | ±61.5° | ±60.8° | out of reach |
  | Thrust (±15°) | ±45.0° | ±37.0° | ±32.5° | ±29.5° | ±26.5° | ±25.8° | ±24.9° |
  | Cosh (±30°) | ±60.0° | ±52.0° | ±47.5° | ±44.5° | ±41.5° | out of reach | out of reach |

  A body nearer than 0.6 m adds 30°, as at 0.6 m (second hit review, #2). Leaning brings the eye that close (nearer than
  0.6 m) to a guard 17° to 163° to the side, and within 0.3 m of one 69° to 111° to the side (third hit review, #3).
  Without the cap a body 0.3 m away would add 90°, and a cut or a cosh would hit a guard behind the shoulder line,
  although the part of his body inside the wider arc lies within √(d² − 0.09) m of the eye
  (0 m at 0.3 m, 0.18 m at 0.35 m), where no blade goes. When a slash meets a target whose body lies in the arc: one whose bearing lies inside the arc is met
  when the blade passes its bearing, as below. One whose bearing lies beyond an edge, with its body reaching over that
  edge, is met while the blade stands at that edge: at the starting edge in the frame whose phase rises through 0, at
  the far edge in the frame whose phase rises through 1. Its bearing, its distance and the reach are then taken from
  where the eye, its feet and the view stand at that moment. Assumption, open for the owner: the blade meets a body at
  its centre's bearing, not at the near edge of the body, so the order in which the blade meets two bodies inside the
  arc is the order of their centres, as before Q72. The first target met still wins, at any frame rate, and the nearer
  guard's body still shields the farther (below). A thrust or a cosh takes a guard whose centre lies in the arc before
  a nearer guard whose body only reaches over its rim (second hit review, #3; Q72): a knock-out aimed at the guard
  under the crosshair does not land on the face of a guard beside him. Of several only on the rim, the nearest takes
  it; dummies follow the same order, after every guard. Tests: `a_blow_that_crosses_a_body_hits_it`,
  `a_body_over_an_edge_is_met_while_the_blade_stands_there`, `a_guard_outside_the_arc_is_not_hit`,
  `the_reach_and_the_arc_include_their_edges`,
  `a_thrust_or_a_cosh_takes_the_body_under_the_crosshair_before_one_on_the_rim` (`arc`), and in the game
  `a_blow_that_crosses_a_body_hits_it` and `a_cut_held_wound_up_meets_nobody_until_it_is_let_go` (`equipment`).
- Contact with each target is the moment the blade passes its bearing. One blow hits one target (WISH-067; pass 3,
  #7): a swept slash hits the first guard whose bearing the blade passes while he is in reach; it hits a dummy only
  if, when the blade passes the dummy, no guard is in reach within the arc. A blow that does not sweep hits, at its
  contact, the guard nearest on the ground within reach and arc, or, with no guard there, the nearest dummy; one whose
  centre lies in the arc comes before one whose body only reaches over its rim (Q72). "In reach"
  means within the reach of the height rule and with a free line (both below). Today's cone (1.9 m, ±53°, at the press) goes. The contact of 4.1 is the key pose of the
  blow (X7). Swept at an even pace, the slash reaches its key pose at 50 % of its 100° arc, at the view centre (V4
  kept 50 %, [Q75](../../questions.md); the 65 % planned before would lie 15° past the centre); so a guard at 50° on the
  side where the arc starts is hit up to 0.075 s before the key pose, one straight ahead at it, and one at 50° on the
  far side up to 0.075 s after it. A guard over the starting edge (Q72) is
  met with the one at 50° there, one over the far edge with the one at 50° on that side. S4 measures the real bearing
  times on the speed curve. The thrust (±15°) and the cosh (±30°) do not sweep: they hit at their contact.
- **A turning view and moving bodies** (arc study reviews of `6f77fbd` and `72d693e`, 2026-12-25). The player may
  turn and move while the blade sweeps, and guards walk. Each frame the game gives:
  - the phase of the blow at the start and at the end of the frame;
  - where the eye stood and where each target's feet stood, at both ends of the frame;
  - the view at the end of the frame and the signed turn of the view during the frame, as the mouse turned it.

  Each frame starts where the last one ended. Within a frame the rule takes the phase, the turn and every movement as
  running evenly, and each target's bearing as changing evenly from its bearing at the start (start positions, start
  view) to its bearing at the end (end positions, end view). So a body that walks or strafes past the blade cannot jump
  across it between two frames. A slash hits a target when the blade passes the target's bearing while the bearing
  lies inside the arc. Reach, height and the free line are judged at that moment, from where the eye and the feet
  stand then; a thrust or a cosh is judged at its contact. A guard whom the turning view or his own walk carries into
  the arc is hit when the blade passes him there; one carried out before the blade arrives is not.
  - The blade moves only while the phase rises. A blade held wound up, or running back, hits nobody, however the view
    turns. Held, it waits just below phase 0, where the cut has not begun, so a guard whose body reaches over the
    starting edge is met when the cut starts, not in the frame that ends the wind-up (second hit review, #1). It waits
    at phase −0.001 (`arc::WOUND_UP`), more than ten times further below 0 than the tolerance of 10⁻⁴ rad at the edge
    (5.7 · 10⁻⁵ in phase for a slash), so a guard a hair beyond the edge (50° to 50.0057°) is not met there either
    (third hit review, #2). Tests: `a_wound_up_blade_stands_clear_of_the_edge_where_the_cut_begins` (`arc`),
    `a_cut_held_wound_up_meets_nobody_until_it_is_let_go` (`equipment`). The phase rises from below 0 into the sweep,
    so a guard on the starting edge is hit in the frame that brings the blade to that edge.
  - A frame may turn the view by up to two full circles either way (a flick during a stall). The signed turn tells a
    turn of 190° right from one of 170° left. The game keeps the turn of each frame as the mouse made it
    (`PlayerState::turn`), not rebuilt from the view's yaw, which is kept within one circle (review of the blows that
    land, #4). A frame that turns further, or any number that is not finite (NaN or infinite), hits nobody. Test in the
    game: `a_flick_of_more_than_half_a_circle_in_one_frame_turns_the_way_the_mouse_went`.
  - What is left, and its bound. The rule finds each meeting in the right frame. Two things can move the moment of a
    meeting within that frame: a phase curve that is not even within the frame (an eased curve), and the true bearing
    of a moving body, which bends a little between the ends of a frame. They change a hit only in three cases:
    - The guard stands near an edge at that moment: on the eased test curve within one frame's turn of the arc's edge
      or of the edge his body reaches over it (Q72; at most 10° at 300°/s and 30 fps); for moving bodies within a tenth
      of the guard's change of bearing in that frame of either edge, or within a hundredth of his movement in that frame
      of the reach's edge.
    - The guard's bearing runs faster than the blade (about 667°/s across the view) within one frame. He can then pass
      the blade and back between two frame ends. That needs, for example, 7 m/s across the view at 0.6 m (bodies touch
      at 0.6 m), or a fast turn against a fast step.
    - Two targets are met in the same frame, and the order of their meetings flips (not measured).

    Measured on the reference runs: no difference at all for a patrol walking across at 1.4 m/s, a player strafing at
    3 m/s, or an eye moving at 4 m/s, at 30, 60 and 144 fps. With all three at once and a view turning at up to 300°/s,
    7 of 24 000 runs differ, each within the bound above. On the eased curve 80 of 21 600 runs differ. (Before Q72:
    18 and 53; a body over an edge adds the edge of its body as a second edge on the eased curve, and is judged from
    where it stands, which removes most moving cases. Before the 30° cap of the second hit review: 4 of 24 000; close
    bodies now have an edge where their bearing runs fast.) Nobody is hit twice in any sweep. One blow still hits one
    target, because the game stops asking after a hit.
  - A meeting exactly on the end of a frame. The bearing at the end of a frame is taken from where the eye, the feet
    and the view stand at that end, as the next frame takes its start, so the two agree to the last bit and the
    meeting falls in one of the two frames (second hit review, open point; 565 of 4000 such meetings of a walking
    guard were lost before). Left open: a view that turns in the next frame starts it at its end heading less the
    turn, which can differ from the last frame's end heading in the last bit; a meeting within about 1e-7 of the phase
    of that frame end (an estimate of the review, not measured here) can then still fall between the two frames.

  Tests: `a_turning_view_misses_no_guard_the_blade_crosses_and_hits_none_twice`,
  `on_an_eased_sweep_frame_rates_differ_only_near_the_edges_of_the_arc`,
  `a_patrol_walking_across_is_hit_as_the_reference_finds_at_30_60_and_144_fps`,
  `a_strafing_player_hits_as_the_reference_finds_at_30_60_and_144_fps`,
  `an_eye_that_moves_during_the_blow_hits_as_the_reference_finds`,
  `a_patrol_a_strafe_and_a_moving_eye_together_hit_as_the_reference_finds`,
  `a_meeting_on_the_end_of_a_frame_is_found_in_one_of_the_two_frames`,
  `the_two_movers_of_the_review_are_hit_at_30_60_and_144_fps`,
  `a_wound_up_blade_hits_nobody_the_view_carries_past_its_edge`,
  `a_turn_of_half_a_circle_or_more_in_one_frame_keeps_its_way`, `a_number_that_is_not_finite_hits_nobody`. The
  reference of the sweeps is written apart from the rule: positions in double precision and the true angle at every
  10 µs (50 µs for the turning sweeps).
- **A body in the way** (coordinator, 2026-12-25, after the review of `72d693e`). A guard whose body (a column of
  0.3 m radius, `body::BODY_RADIUS`) covers the line from the attacker's eye to a farther target shields that target.
  The nearer guard takes the blow at the moment the blade reaches the farther one, while his own body lies in the arc,
  even with his centre just outside it. Of several such guards the nearest takes it. The shield must himself be in
  reach, with a free line (a guard on the floor above shields nobody). A guard whose body lies outside the arc shields
  nobody: a guard behind the shoulder line, however near a lean brings him to the eye, takes no blow meant for one in
  front (third hit review, #1). Two guards side by side, whose bodies leave the line free, are hit in the order the
  blade meets them. Assumptions, open for the owner: a dummy shields only another dummy, never a guard;
  of two targets met at the same moment the nearer counts first. This replaces the 0.01° rule of the first fix pass,
  which let a slash reach a guard standing just behind another one. Tests:
  `a_guard_in_front_shields_the_one_behind_him` (two in a row), `a_guard_behind_the_shoulder_line_shields_nobody`,
  `a_guard_out_of_reach_shields_nobody`,
  `two_guards_side_by_side_are_hit_in_the_order_the_blade_meets_them`,
  `two_guards_at_one_bearing_give_the_hit_to_the_nearer`.
  Tests of the arc: `the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps`,
  `a_guard_outside_the_arc_is_not_hit`,
  `reach_and_tip_agree_within_5_cm` (on level ground: the feet less than 0.3 m apart, pass 3, #3),
  `a_slash_lands_when_the_blade_passes_the_targets_bearing`, `a_thrust_between_two_guards_hits_the_nearer`,
  `a_sweep_passes_a_dummy_while_a_guard_stands_in_the_arc`.
- **The cosh behind a patrol** (pass 3, #5; coordinator, 2026-12-24: the blackjack must not become a weaker stealth
  tool than in v0.7.0). The cosh lands 0.23 s after the press, while a patrol walks on at 1.4 m/s. So the player must
  press within these distances on the ground; v0.7.0 hit at the press within 1.85 m standing and 1.87 m crouched, in a
  cone of ±53°:

  | The player | Press within, 1.5 m and ±30° | Revision 4, 1.3 m and ±20° | v0.7.0 | 0.8.1 |
  |---|---|---|---|---|
  | stands still while the patrol walks away | 1.18 m | 0.98 m | 1.85 m | 1.53 m |
  | follows him crouched (1.6 m/s) | 1.55 m | 1.35 m | 1.87 m | 1.92 m |
  | walks after him (3.0 m/s) | 1.87 m | 1.67 m | 1.85 m | 2.22 m |
  | the guard stands at his post | 1.50 m | 1.30 m | 1.85 m | 1.85 m |

  Only the player who walks after the patrol keeps v0.7.0's distance. A crouched follower must come 0.32 m nearer
  (1.6 s more behind him, closing at 0.2 m/s), a still player 0.67 m nearer, and the arc is narrower. Equal distances
  would need 1.83 m (crouched) and 2.18 m (still) at the contact. Q61 shows the owner these figures.

  Against 0.8.1, which players have now (review of the blows that land, #3, 2026-12-25): 0.8.1 judges its cone of
  1.9 m from the eye to the chest (1.2 m) at the contact, 0.23 s after the press (`in_reach` at tag `v0.8.1`). On the
  ground that is 1.85 m standing (eye 1.62 m) and 1.87 m crouched (eye 0.88 m), and the press distances are those
  numbers plus the closing speed times 0.23 s. So the knockout from behind gets harder in 0.9.0: every row loses about
  0.35 m (about 19 %), a crouched follower needs about 1.8 s more behind the patrol, and the arc shrinks from ±53° to
  ±30° plus the guard's body (±41.5° at 1.5 m, ±47.5° at 1.0 m; Q72). The release notes of 0.9.0 say so (plan v0.9.0,
  section 13). Tests:
  `a_crouched_player_following_a_walking_patrol_coshes_him` (press at 1.50 m),
  `the_cosh_behind_a_walking_patrol_lands_from_the_press_distances_of_the_table` (each row hit at 0.01 m inside, missed
  at 0.01 m beyond).
- Height, for every blow of both sides (section 5): the target's feet lie at most 1.6 m above or below the attacker's.
  From 0.3 m to 1.6 m apart (both ends included) a slash, a thrust and a guard's blow all reach 1.6 m on the ground,
  and the cosh 1.5 m, as at every height. Below 0.3 m each weapon keeps its own reach: slash 1.6 m, thrust 1.75 m, cosh
  1.5 m, guard 1.25 m. 0.3 m is where the guard wall check begins (section 5): a guard cannot step onto anything higher.
  Reach never compares the eyes (the wall test below uses them only as the ends of a line). A player in the air or in a mantle counts at the height of his last ground contact, for
  this rule and for the bodies (section 5; pass 3, #4): a jump changes no reach. In the band a blow is judged by these
  numbers, not by the tip: it may land up to about 1 m beyond the tip seen on level ground (section 15; pass 3, #3).
  Reason (pass 2, #1; revision 4, 2026-12-24): with each weapon's own reach the sword (1.6 m) cut down
  the guards below the 1.5 m crate stack of the warehouse hall, and none of them reached back. Revision 3 gave every
  blow 1.25 m in the band; that left spots out of the guard's reach on tops where v0.7.0's catch reached everywhere (the
  steward's desk for every guard; the kitchen table, the warehouse sacks and the yard shed's table for the tallest
  guard) and larger spots than this rule everywhere else (record, section 11). With 1.6 m for the sword and the guard alike, height gives neither side the longer reach, and a
  guard at the foot of a stair reaches up it as the player reaches down. What the rule does not close: a top whose
  middle lies more than 1.6 m from the nearest place a guard can stand stays out of every melee reach (section 15).
  The player's blow takes this rule and its tolerance (1 mm of height) from `body`, so both sides judge a height alike
  (review of `72d693e`, #5). Tests: `in_the_height_band_slash_thrust_and_guard_reach_1_6_m` (`body`: 1.60 m reached,
  1.61 m not, with the feet 0.30 m and 1.60 m apart), `the_height_rule_is_the_one_of_the_guards_blow` (`arc`), `at_0_29_m_of_height_each_weapon_keeps_its_reach` (guard 1.25 m, thrust 1.75 m),
  `the_cosh_reaches_1_5_m_at_every_height`, `a_player_on_the_hall_crates_and_the_guard_below_reach_alike` (standing
  and crouched), `a_player_on_a_table_and_the_guard_beside_it_reach_alike`, `a_jump_does_not_change_the_reach`.
  The two "reach alike" tests came with K1 (K1b, 0.9.0): the player's blow now takes the height rule of `body`, so both
  sides reach alike (guard review of 0.8.0, #7).
- **No blow through a wall.** At contact the blow needs a free line from the attacker's eye to the target's eye or to
  the target's chest (a guard's chest 1.2 m above his feet, the player's chest as `stealth` takes it today; a dummy has
  only its chest). Free means that no collision box of the level cuts the line: walls, closed doors, furniture, crates
  and the top either side stands on. A swinging door counts where it is seen (final release review of 0.9.0, #3): a
  door that is open or opening by its leaf where it is drawn, a door that is shut or told to shut by its shut box at
  once (`viewmodel::step::BlowLine`, which the view step uses too). The guard's catch (since 0.11.0 the hit at his
  contact, 6.3) makes the same test over the occluders of `stealth` (`guards::perceive`), and the eye-to-eye line is the same line both ways, so a player on a top and a guard below reach each other alike (pass 3, #10): from a crouched player on a 1.5 m
  top to a guard 1.6 m away, the line to the guard's chest crosses the near edge of the top at 1.42 m (blocked), the
  line to his eye at 1.72 m or higher (free). Unconscious and dead guards (`is_incapacitated`), carried guards and animals
  are never in the arc; a sleeper in his bed is (today's code already skips incapacitated and carried guards). This holds for the player from 0.9.0 (K1) and for a guard's blow from 0.8.0 (section 5:
  today's catch needs sight; section 6). Reason: K1 writes the arc anew and the catch's sight test exists, so the same two
  lines per target are the least code; a cut through a wall would break "readable". Tests: `a_blow_through_a_wall_misses` (K1),
  `unconscious_dead_and_carried_guards_are_never_in_the_arc`, `a_sleeper_in_bed_is_in_the_arc` (K1),
  `a_door_shut_during_the_wind_up_stops_the_blow` (0.9.0).
- The yard autoplay strikes the dummy from 1.0 to 1.6 m (plan v0.8.0, section 3: it stops 1.3 m from the dummy, give
  or take `ARRIVE` 0.3 m). A 1.5 m cosh misses beyond 1.5 m. Proposed: the yard stop moves 0.2 m closer (0.8 to
  1.4 m). That leaves 0.1 m to the cosh's reach, twice S4's tip tolerance (±5 cm); if S4 finds the tip shorter, the stop
  moves closer again. Q61 asks the owner. Test: `autoplay_completes_the_tutorial_headless`.

### 4.3 What a blow does (rules)

| Target | 0.8.0 (today's rule, at contact) | 0.9.0 |
|---|---|---|
| Unaware guard, sword | dies ("unaware" as today: not alerted, pursuing or searching) | dies only if he does not see the player at contact (section 8, Q62) |
| Alert guard, sword | 1st hit wounds (shout, flinch), 2nd kills | wound points, section 8; openings, section 6 |
| Guard in front, blackjack | refused, startled | refused, startled |
| Guard from behind, blackjack | knocked out unless braced | the same |

A thrust has the same rule as a slash in 0.8.0; it differs only in look and time, and from K1 in reach. Reason: D9 keeps the save
format, and armour is a 0.9.0 rule. Test: `a_thrust_and_a_slash_wound_alike` (new, K1). Since 0.10.0 the test asserts 3
points for each on a guard without mail, and mail turns a slash (section 8;
`a_slash_on_mail_gives_two_points_and_a_thrust_three`, `equipment`). The flinch of K1 is only a
look: it stops neither the guard's walk nor his catch (section 10). As built in 0.11.0 the catch is gone, and in a
fight a wound in the approach or the stand-off roots the guard for 0.25 s, one in a later phase staggers him (6.3, F3).

0.8.0 keeps today's meaning of "unaware", so a guard who investigates, or who was startled by a refused blackjack, still
dies from one sword blow from the front, as in v0.7.0. Reason: changing it changes agreed behaviour (Q62) and needs the
guard's sight at the moment of the blow, so it comes with the wound points of 0.9.0.

The column "0.9.0" of the table is built for 0.10.0 with the wound points (release table above, Q62; A2 of plan
v0.10.0). "Does not see the
player" there keeps the meaning the owner agreed to in Q62: a sighting strength (`ai::sees_player`) of 0. So a guard
who faces the player with a free line within 18 m sees him, even in the dark, where a crouched player gives a strength
of about 0.02, and a sword from the front wounds him. Study N1 (2026-12-25, [record](../reviews/v0.9.0-numbers.md),
finding 6) asked whether a faint sighting should count as unseen (record, section 9, drafted question C). Decided GO in
[Q78](../../questions.md) (2026-12-26, on the owner's word to answer open questions): Q62 stays as agreed, and a blade in
the back still kills.

### 4.4 Rule changes of the port, kept or changed (D3, D4)

| Rule of `wip/weapons` | Decision | Test |
|---|---|---|
| Damage at contact, not at the key press | kept: what is seen and what is felt happen together | `a_blow_lands_at_its_contact_not_at_the_press` (branch) |
| A held attack waits wound up and turns the cut into a thrust after 0.30 s | kept, with the 0.22 s recovery of 4.1 and the contact rule of a held tap | `a_long_hold_turns_the_slash_into_a_thrust`, `a_short_hold_waits_wound_up_and_cuts_on_release` |
| A nocked fire arrow adds 0.12 light at the archer | kept (section 11) | `only_a_nocked_fire_arrow_lights_the_archer` (branch) |
| Choosing an arrow (4 to 8) takes the bow in hand, from slack | kept; without a bow a note says so | `choosing_an_arrow_puts_it_on_the_bow`, `number_keys_choose_arrows_and_take_up_the_bow` (branch) |
| `land_blow` writes its own `BodyDrop` noise | changed: dropped; `falls::watch_collapses` already sends it | `a_knockout_makes_one_body_drop_noise` (new) |
| No "braced" refusal | changed: today's refusal stays, judged at contact | `a_braced_guard_refuses_the_blackjack_at_contact` (new) |

### 4.5 Sword stamina (0.9.0)

Each sword blow costs 0.15 stamina, and stamina does not come back during a blow; with less than 0.15 the blow does not
start ("Your arm files a complaint."). Reason: the vision says stamina matters for the sword. A full bar gives six blows
in a row (0.90), then 0.6 s of rest per blow for a healthy player (0.15 at 0.25 per second). Test:
`rr_core::block::tests::a_sword_blow_costs_stamina_that_does_not_return_mid_blow` (built in F5).

Built in 0.11.0 (release table). Checked by N1 (record, section 4): a player who steps back and cuts in each recovery
spends 0.15 per blow of the guard and never runs short; one who blocks and cuts spends 0.40 per blow of the guard and
still drops Gerald (two slashes) or a sentry in mail (two thrusts) before the bar runs out; a skilled or average player
(section 12) takes no hit doing so.

As built in F5 of 0.11.0: the cut is decided and paid in the block's fixed step (`vitals::block`), before the cut
moves, at the start of that step; a press with less than 0.15 or with the block held up starts nothing and costs
nothing. Game tests: `a_cut_begun_in_the_step_its_block_was_raised_wins`,
`a_block_held_up_refuses_a_cut_and_a_tired_arm_complains`.

### 4.6 Moving with a drawn bow (0.10.0)

While the bow is drawn or held drawn, the player moves at most 1.6 m/s, the crouch speed. Reason (pass 1, #4): today a
drawn bow does not slow the player (`interact.rs` scales the speed only by injury and load), so a player could back away
at 3.0 m/s and shoot a guard who walks after him; a wounded guard (×0.75, 2.85 m/s) never caught up. Q63 asks the owner.
Test: `a_drawn_bow_slows_the_player_to_crouch_speed` (new).

Built in 0.10.0 with the slower wounded guard of section 8 (release table; Q81, proposed GO, 2026-12-26): at ×0.75 a
wounded guard would otherwise never catch a player who backs away at 3.0 m/s with a drawn bow. The 1.6 m/s is a cap on every speed of the player's step, walking, sprinting, crouching and climbing, in
any direction, applied after the speed factor of injury and load; a slower player stays slower. A product would not do:
sprinting backwards at 5.5 × 1.6 / 3.0 = 2.93 m/s would still outrun a wounded guard (plan v0.10.0, red team #1, D18).
"Drawn" means drawing or held at full draw, here and in the guard's run of 6.2
("while the player holds a drawn bow within 4 m"). N1 (finding 9): the archer loop of section 12 was computed with this
meaning; if only a bow held at full draw counted, the loop would be 0.2 s shorter.

Review of B1 (2026-12-26, [record](../reviews/v0.10.0-bow.md)): the cap must hold the speed the player has, not only the
speed he aims for, and it must hold for the shot's whole cycle. So:

- **Real speed.** On the ground the speed falls to 1.6 m/s at once, and a jump with the cap set leaves at 1.6 m/s at most.
  Nothing brakes in the air: a leap over a gap must not end short.
- **No draw in the air.** The string is not drawn while the player is in the air or pulls himself up onto a ledge. A
  press there waits, and the draw starts once he stands or holds a ladder, if the button is still held. A draw begun on
  the ground goes on when he walks off an edge or jumps.
- **The nock (Q84).** The cap also holds for the 0.35 s after a shot while the next arrow comes onto the string
  (`RENOCK`), with the bow in hand or put away. Without it, draw 0.45 s, loose and sprint while nocking gave about 3 m/s.
- **Nobody runs.** With the cap set the sprint key is ignored: motion, footsteps, visibility and the word on screen are
  the walk's, or the sneak's when crouched. A player slowed by injury or load moves at his walk pace, up to the cap.
- **Ladder.** On a ladder 1.6 m/s is the whole speed, the lean into the rungs included; against a wall he rises at
  1.6 × 1.6 / 1.79 = 1.43 m/s. A kick off the ladder leaves at 1.6 m/s over the ground.

In the game the review's two loops back away at 1.69 m/s (sprint back, jump, draw on landing, loose in the air) and
1.59 m/s (draw, loose, sprint while nocking), and a wounded guard strikes after 2.92 s and 1.42 s from 3 m.

**Built** in B1 and its review fixes (plan v0.10.0, D18; [record](../reviews/v0.10.0-bow.md)). The cap is
`player::SpeedCap`, a resource that is not saved. `equipment::cap_the_step` sets it each frame after `use_bow` from
`equipment::bow_cap(bow, since_release)`: 1.6 m/s (`DRAWN_BOW_SPEED`) while the bow draws or is held, and for `RENOCK`
after a shot; none otherwise. `player::scaled_params` applies it after the speed factor, the climb speed included, and
hands it to the motor as `MoveParams::speed_cap`, which holds the real speed on the ground and on a ladder.
`equipment::may_draw` starts a draw only on the ground or on a ladder. The cap is set in `Update`, so it holds from the
fixed ticks of the next frame. Tests: `equipment::tests::a_drawn_bow_slows_the_player_to_crouch_speed`,
`equipment::tests::a_wounded_guard_closes_to_fight_range_on_a_player_who_backs_away_with_a_drawn_bow`,
`equipment::tests::a_backpedalling_archer_is_hit_in_the_game` (0.11.0, F1b: the blow then lands),
`equipment::tests::a_wounded_guard_closes_to_fight_range_on_an_archer_who_kites_him`, `equipment::tests::a_draw_waits_for_the_ground_or_a_ladder`,
`equipment::tests::a_press_in_the_air_draws_once_he_stands`, `equipment::tests::the_cap_holds_while_the_next_arrow_is_nocked`,
`equipment::tests::nobody_runs_with_a_drawn_bow`, `player::tests::phases_and_speed_scaling`,
`player::motor::tests::a_speed_cap_holds_at_once_where_the_body_has_a_hold` and
`player::motor::tests::a_speed_cap_holds_the_whole_speed_on_a_ladder_and_its_kick`.

## 5. Guards at arm's length (0.8.0, WISH-057, R1 and R2)

In 0.8.0 the height and wall rules of this section hold for the guard's blow. The player's blow follows them with K1
(0.9.0).

Numbers of `rr_core::body` (`wip/reach`, study S3 of plan v0.5.1). The reach changes from 1.6 m eye to eye to 1.25 m
on the ground (1.6 m with the feet 0.3 to 1.6 m apart, revision 4), with the stand-off of 1.0 m. Damage (34), cooldown (1.5 s, shared) and the catch without a wind-up stay in
0.8.0. Red team pass 1 added five rules that the reach needs (marked "pass 1"): the height of a blow, the wall test
(section 4.2), the bump into a hidden player, two guards in a narrow passage, and the raised arm before the catch. Red
team pass 2 changed three of them (marked "pass 2"): the height of a blow, the bump and the narrow passage. Revision 4
sets the reach in the height band (marked "rev. 4"). Red team pass 3 defined the bump, the meeting of two guards, the
height of a player in the air and where a landing moves him (marked "pass 3").
"(branch)" marks a test that exists on `wip/reach`; the rest are new.

| Rule | Value | Decision | Test |
|---|---|---|---|
| Body radius, contact | 0.3 m, 0.6 m | kept | `the_numbers_leave_an_arm_between_the_bodies` (branch) |
| Stand-off of a pursuing guard | 1.0 m | kept | `a_pursuing_guard_keeps_its_stand_off_and_others_only_do_not_touch` (branch) |
| Guard reach | 1.25 m on the ground; 1.6 m with the feet 0.3 to 1.6 m apart (next rows) | kept on level ground; rev. 4: 1.6 m in the height band | `a_pursuing_guard_strikes_from_arms_length_and_never_closer` (branch), `in_the_height_band_slash_thrust_and_guard_reach_1_6_m` |
| Bodies block (same floor; pass 3) | feet less than 1.0 m apart in height; a player in the air or in a mantle counts at the height of his last ground contact | kept: blocking already compares the feet on the branch (`body::keep_clear` with `same_floor` on the guard's feet and `player.position()`, which returns the feet, `player/mod.rs:182`). Changed for the catch: `body::within_reach` compares the eyes and takes the 1.0 m window of `same_floor`; guard eyes are 1.57 to 1.72 m (`model::eye_height`) and a crouched eye (0.88 m) one 0.3 m step down is 0.99 to 1.14 m below them, mostly "another floor". The catch takes the height band of 4.2 instead (next row), not a feet window of 1.0 m. Pass 3 (#4): a sprint jump lifts the feet 1.08 m and keeps them above 1.0 m for 0.253 s, 1.39 m of travel at 5.5 m/s, where 1.2 m passes a standing guard; `keep_player_clear` moves only the position back, so the speed is kept | `a_crouched_player_one_step_below_is_caught`, `a_sprint_jump_does_not_pass_through_a_standing_guard` |
| Height of a blow (pass 1, pass 2, rev. 4) | a blow reaches feet up to 1.6 m above or below the attacker's, both sides; from 0.3 m (where the guard wall check begins) to 1.6 m apart a slash, a thrust and a guard's blow reach 1.6 m on the ground; the cosh reaches 1.5 m at every height; below 0.3 m each weapon keeps its own reach (guard 1.25 m) | changed: the draft said "1.0 m or more: out of reach both ways", which made every top from 1.0 to 1.6 m high (the mantle height) a safe perch. Pass 2: with each weapon's own reach, a player on the warehouse hall stack (1.5 m high, x 10.0 to 11.4, z −2.5 to 0.0, the wall 0.1 m east of it) cut every guard below with the sword, and none reached back. Revision 3 gave every blow 1.25 m from 0.3 m up, which left spots out of the guard's reach on tops where v0.7.0's catch reached everywhere (the steward's desk; for the tallest guard also the kitchen table, the sacks and the shed table). Rev. 4 (2026-12-24): 1.6 m for the sword and the guard alike. Every raised top of today's levels was recounted against the places the guard grid lets a guard stand (record, section 11): out of reach stay the middle of the warehouse tea chests (1.5 m), of the mansion's dining table (0.8 m; its six chairs keep guards off its long sides) and of the yard's tunnel roof (1.45 m), and slivers of the hall stack and the dye crates. Each was out of the guard's reach in v0.7.0 too, and for a standing player each is smaller now (section 15) | `a_player_on_a_1_5_m_crate_is_caught` (a crate where the guard stands within 1.6 m), `in_the_height_band_slash_thrust_and_guard_reach_1_6_m`, `at_0_29_m_of_height_each_weapon_keeps_its_reach`, `the_cosh_reaches_1_5_m_at_every_height`, `a_player_on_the_hall_crates_and_the_guard_below_reach_alike`, `a_player_on_a_table_and_the_guard_beside_it_reach_alike`, `a_player_1_7_m_up_is_out_of_reach_both_ways`; the two "reach alike" tests came with K1 (K1b, 0.9.0), when the player's blow took the height rule |
| Player above reach | feet more than 1.6 m higher, or 0.3 to 1.6 m higher and more than 1.6 m away on the ground | 0.8.0: the guard keeps today's pursuit below him; 0.9.0: he keeps away (section 6; built in F6 of 0.11.0: an armed guard first watches him for 1.0 s, Q99). Reason: no new guard behaviour in 0.8.0 | the tests above |
| Stairs (rev. 4) | no conscious guard stands on a stair: guards keep the height they start at (`guards::follow_path` keeps `feet.y`, on rc and on `wip/reach`; only a carried, unconscious body is put down elsewhere), and every step from 0.3 m up blocks their grid. A pursuing guard stops at the foot, beside the steps or at the top, and the player on the steps is in the height band of the row above | rev. 4: on the steps both sides reach 1.6 m and the cosh 1.5 m; on the first tread of the main stair and of the warehouse stair (0.19 and 0.20 m up) each weapon keeps its own reach. A guard at the foot reaches all of treads 1 to 3 of the main stair (feet up to 0.58 m), 1 and 2 of the servants' stair (0.64 m) and 1 to 5 of the warehouse stair (1.0 m), part of the treads above them up to 1.6 m of height, and none higher (record, section 11). Revision 3 assumed two fighters on the same stair; that never happens in 0.8.0. For a guard who climbs (a later release), the rule still holds: on a 45° stair 1.0 m on the ground is 1.0 m of height, the bodies block below 1.0 m of height, so he stops 1.0 m away or nearer (about 0.67 to 1.0 m on 0.33 m treads, where the feet climb in steps) and strikes (inside 1.6 m) | `a_guard_at_the_foot_of_a_stair_strikes_up_to_1_6_m_away_and_1_6_m_up` (game), `on_a_stair_the_thrust_reaches_1_6_m`, `on_a_45_degree_stair_a_climbing_guard_stops_at_1_0_m_and_reaches` (`body`) |
| Blows while closing in | from 1.25 m (1.6 m in the height band) down to 1.0 m | kept in 0.8.0: today's catch at a shorter range; gone with the catch in 0.11.0 (F1a) | `pursuit_catches_at_arms_length_on_the_ground` (branch; removed in F1a, now `ai::tests::pursuit_runs_at_the_player_and_leaves_the_blow_to_the_fight`) |
| Held sense, another guard | arrived within 1.1 m when a guard's body cut the step short | kept: a patrol post under another guard must not stall a guard | `a_guard_held_by_another_on_his_post_counts_as_arrived` |
| Bump into the player (pass 1, pass 2, pass 3) | a bump is a frame on which the player's body cuts short a step the guard tried, at the 0.6 m contact (not the 1.0 m stand-off of a pursuing guard); a guard standing still is not bumped (a player who walks into his back is stopped by his body, row "Player walks into a guard", but not felt). A bumped guard sees the player at full strength (sight 1.0), in every state, for 1.0 s after the last bumped frame, as long as he has a line of sight to him (`Perception::line_of_sight`; light and view cone aside). A still, hidden player is then caught 1.63 s after a Routine guard bumps him: suspicious at 0.25 s (he stops to look; no more bumps), investigating at 0.5 s (he walks at the player's position, 0.6 m away and so beyond `ARRIVE_RADIUS` 0.5 m, and bumps again), alerted at 0.83 s (he stands and faces the player; the last bump), pursuit after the reaction time at 1.43 s, still inside the 1.0 s, the arm in 0.2 s. A searching guard runs at the last known point, bumps the player and pursues at once: caught 0.2 s later | changed: with R2 a hidden player in a doorway would stop a patrol, which would turn round after 3 s and never notice him. Pass 2 (#3): "as an alarm call" worked only for calm guards; a searching guard who ran to the player's last known point pressed against him for the whole search. Without the 1.0 s the bump ends as soon as the guard stops to look (suspicious at 0.25 s), so he would stand there and never alert. The line of sight keeps the 1.0 s from reaching through a wall. Pass 3 (#2): "while the bump lasts" was not defined; the branch's `GuardWalk::held` stays true while the guard stands still, so a guard bumped once would see the player from any distance for as long as he stood | `a_guard_who_bumps_a_hidden_player_notices_him`, `a_searching_guard_who_bumps_a_hidden_player_pursues_him`, `a_bump_is_not_felt_through_a_wall`, `a_bumped_guard_standing_still_does_not_see_a_player_who_walks_away`; `a_hidden_player_standing_on_a_patrol_post_does_not_stall_the_guard` (branch; its check becomes "the guard notices him") |
| Step round | a guard whose step another guard cuts short steps round him, anticlockwise | changed: kept for guard against guard. Against the player it no longer comes up, because his body is felt (row above) | `a_guard_steps_round_another_guard` |
| Guard and guard (pass 1, pass 2, pass 3) | keep 0.6 m apart, as guard and player. Two guards who walk towards each other (headings more than 90° apart) and whose step round finds no free place (a passage under 1.2 m): a hunting guard (alerted, pursuing or searching) has right of way over a calm one; of two hunting or two calm guards, the one with the higher id gives way. The one who gives way walks back along his path until he stands 0.6 m to one side of the other's path, or 1.5 m clear of the passage, waits there until the other has passed, at most 3 s, then goes on. "Passed" means that the other's centre lies more than 0.6 m beyond him along his path, or that the other has stopped walking. In such a passage a guard who catches up with one walking the same way (headings 90° or less apart) follows him at 0.6 m and counts neither as held nor as waiting. When the guard in front stands still (a sentry on his post, or one who stopped), the held guard counts as arrived after 3 s (at once when his post lies within 1.1 m, row "Held sense, another guard") and goes to his next post | new: the branch only keeps guards off the player. Pass 1: without the wait two patrols could not pass in a 1.0 m door. Pass 2 (#2): in a 1.0 m passage two centres side by side are at most 0.4 m apart (1.0 − 2 × 0.3), less than the 0.6 m contact, and the lower id can step aside only 0.2 m; a guard who waited in place stood on the very spot the other needed. Pass 3 (#1): the rule never said that the two meet head-on, so a guard who caught up with one walking the same way met "both walk": with the higher id he waited for ever for one who never passed, with the lower id the guard in front walked back into him; and a pursuer gave way to a calm patrol by id alone | `two_guards_a_metre_apart_do_not_overlap`, `two_patrols_meeting_in_a_one_metre_door_both_pass`, `a_guard_does_not_wait_for_ever_in_a_one_metre_passage` (a sentry in the passage), `a_guard_behind_a_walking_guard_in_a_passage_follows_him`, `a_pursuing_guard_does_not_give_way_to_a_patrol`, `a_guard_who_gives_way_goes_on_after_3_s_at_most` |
| Guard wall check | 0.3 to 1.8 m above the feet, as the nav grid | kept: a cut step never ends in a wall | `a_guard_step_cut_short_into_a_wall_is_not_taken` (branch) |
| Player walks into a guard | stops at 0.6 m; lying, carried or other-floor guards do not block; a player in the air counts at the height of his last ground contact (row "Bodies block") | kept (R2) | `the_player_cannot_walk_through_a_standing_guard`, `guards_lying_down_carried_or_on_another_floor_do_not_block` (branch) |
| Player drops onto a guard (pass 3) | the landing (from the air, or when he lets go of a ladder on the ground: release candidate review of 0.8.0, #4) moves him to the nearest free spot 0.6 m from the guard (his body clear of every collision box and 0.6 m from every standing guard), trying first the way he came; if none is free, he stays and may only take steps that move him away from the guard | new: the branch leaves him inside. Pass 3 (#6): "towards where he came from" can lie inside the box he dropped from: a guard stands at least 0.3 m from a box, the player needs 0.6 m from the guard plus 0.3 m from the box face, and `clear_step` refuses a step that ends in a wall | `a_player_who_drops_onto_a_guard_ends_outside_him`, `a_player_who_drops_onto_a_guard_0_4_m_from_a_crate_ends_on_the_free_side`, `a_player_who_climbs_down_onto_a_guard_lands_beside_him` |
| Guard saved inside the player (pass 3) | when the guards spawn, the guard moves to the nearest free spot 0.6 m from the player, trying first the line from the player through the guard (behind the guard, against his facing, when the centres meet); if none is free, he stays and the player may only step away from him, as in the row above; the save stays as saved | new; pass 3 (#6) gave it a direction | `a_guard_saved_inside_the_player_is_moved_apart_at_spawn` (game); `published_v0_7_0_quicksaves_round_trip` keeps "loaded equals saved" |
| Raised arm before the catch (pass 1) | a pursuing guard within 2.0 m raises his weapon arm in 0.2 s; the catch needs the arm up | new: a load sets `CatchCooldown` to 0, so a guard next to a loaded player would catch at once with no arm shown. A guard who runs in at 3.8 m/s covers the 0.75 m from 2.0 to 1.25 m in 0.197 s, so his catch comes at most 3 ms later than without the arm. In the height band (rev. 4) he reaches from 1.6 m, which he passes 0.105 s after 2.0 m, so the arm holds his first catch back by up to 0.095 s, to about 1.24 m; after a load the first catch comes 0.2 s after the arm starts to rise. Gone in 0.11.0 with the catch (F1a) and the raised arm (F3) | `a_guard_next_to_a_loaded_player_raises_his_arm_before_the_catch` (game; removed in F1a, now `savegame::tests::a_quicksave_in_the_middle_of_a_fight_goes_on_as_without_the_load`) |

R1 shows the blow: the raised arm of the table above; on the catch frame the arm is at its contact key and follows
through for 0.3 s. Since 0.11.0 the guard holds his drawn weapon through the blow instead (section 6; F3 removed the
raised arm): test `the_weapon_is_in_hand_through_the_blow_and_its_damage_lands_at_contact`.

The arm and its 0.2 s (gone since F3 of 0.11.0), the 1.0 s of a bump and the height of the player's last ground contact live in `rr_game`; the bump reaches the rules as a flag of
`Perception`, which is built anew each frame. 0.8.0 saves no new field (section 14). Whether patrols meet in 1.0 m doors in today's levels is not verified; S3 runs both autoplay journeys.

## 6. Guard attacks (0.9.0, WISH-068)

Built in 0.11.0 (release table); "0.9.0" in the headings of sections 6 to 9 names the step of the design, not the
release. Study N1 of [plan v0.9.0](../../plans/v0.9.0.md) checked the numbers of sections 4.3 to 4.6, 6 to 9 and 12
([record](../reviews/v0.9.0-numbers.md)); what it changed is marked "N1".

**As built in F1a of plan v0.11.0** (`rr_core::ai::fight`; [record](../reviews/v0.11.0-fight.md), section F1a). The
catch is gone. Built: the states Approach, Stand-off, Wind-up, Strike and Recovery with the times of 6.2 (Stagger is
defined and first used by F3); the seeded pause; one attack token shared by all guards, taken in the step the wind-up
starts; the hit at contact (reach of `GUARD_BLOW`, ±60°, a free line); damage by weapon (6.1, with Gerald's practice
sword); one call for help per hunt, and a shout at each wound or found body (plan D21); out of reach for 1.0 s back to Approach, beyond 2.5 m back to Pursuit.
Timers count whole microseconds, and a boundary inside a step hands the rest of the step on, so the result is the same at
10, 30 and 144 frames per second. Differences from 6.2 and 6.3 until the later commits of 0.11.0:

- The approach ends once the player is within the guard's reach (1.25 m on the ground), not at 1.0 m, and runs at the
  guard's walk speed (1.4 m/s, the speed of 6.2 for a still player). Reason: without the places of 6.3 (F2), a guard
  whom another body or a wall keeps beyond 1.0 m would never strike, and section 12 counts the time to beat from "in
  reach". Following a backing player and holding 1.0 m come with F1b (below).
- In the stand-off he moves at his run speed towards the player, and the body rules of section 5 stop him at the
  stand-off distance. The wind-up, the strike and the recovery are rooted; the step after a backing player and the turn
  of at most 1.5 rad/s come with F1b (built, below).
- A guard who loses sight of the player searches at once, as before; the 2 s of sight in a fight come with F1b (built,
  below).
- No parry, flinch or stagger yet (F3, built, below); no second token and no places (F2, built, below); the block is saved but not raised (F5, built: section 7);
  unarmed guards follow and hold the stand-off without a blow until keep away (F6, built, below).

**As built in F1b of plan v0.11.0** ([record](../reviews/v0.11.0-fight.md), section F1b). In the approach a guard moves
at the speed at which the player backs away from him plus his walk speed (1.4 m/s), at most his run speed (3.8 m/s),
and at his run speed while the player holds a drawn bow within 4 m on the ground (`BOW_THREAT_RANGE`; drawing or
held, 4.6, from `Perception::player_bow`). The stand-off holds 1.0 m at the run speed, a wounded guard too (review of
F1b). In the wind-up and the strike
he steps after the player at his walk speed, a wounded guard too, and turns at most 1.5 rad/s (`FIGHT_TURN_RATE`,
turned by `guards::guard_move` from the saved phase); the recovery is rooted. A drawn bow within 4 m cuts the pause to
0 (plan D14). In a fight state the player within 2.5 m counts as seen for 2 s after the guard last saw him
(`SIGHT_MEMORY`, the saved `Fight.unseen`, carried across the phases; one check, `fight::in_view`, serves the tick
and the token). The 2 s count only while the player is in play (`fight::forget_player`: a dead or departed player is
not remembered), and the last known point moves only while the guard really sees him, so the search after 2 s, or
unseen beyond 2.5 m, starts where he last saw him (review of F1b). A guard in a fight state is braced from every side
(`ai::knock_out`). Differences from 6.2:

- The approach ends at the stand-off only while the player backs away: within 1.0 m plus the player's step in that
  tick plus 1 cm (`STAND_OFF_SLACK`). Against a player who does not back away it still ends in reach, as built in
  F1a. Reason: ended in reach, a guard began his wind-up at 1.25 m from an archer who backs away at 1.6 m/s (no pause
  at a drawn bow), and the contact came at 1.40 m, out of reach; ended only at 1.0 m, a guard held farther off by a
  body or a wall would never strike a still player.
- The peg-leg pace still slows every step of a peg-legged guard, his step in the wind-up and the strike too; 6.2 does
  not name the peg leg.

**As built in F2 of plan v0.11.0** ([record](../reviews/v0.11.0-fight.md), section F2). One or two guards in a
fight share one token, three or more two (`SECOND_TOKEN_FROM`); a second wind-up starts no sooner than 0.3 s after the
first holder's (`SECOND_TOKEN_LAG`), and when a guard leaves and two are left, a blow under way runs to its end. Two or
more guards in a fight get places on the circle of 1.0 m round the player (`fight::places_from`, the rule of the duel
model round the anchor): the anchor keeps his bearing, the others spread evenly in the order of their bearings, so a
second stands opposite the first and three stand about 120° apart. The anchor is the guard with the lowest id of those
who reach the player from where they stand along a free line; with none in reach, the guard nearest to him. An anchor
in reach gets no place and strikes from where he stands, as a lone guard does (review of F2). The game moves each other
place to the nearest cell to which the guard can walk round the player (`guards::cells_round`): joined to his own cell
(for a guard inside the stand-off also to the cell where his step out ends) over cells within 2.0 m of the player,
no nearer than the stand-off and at least 0.6 m from the bodies of his colleagues; from which the player is within his
reach, with a free line to him, and at least 0.6 m from the spots given before it (a place, or the feet of a guard who
has none); of equal cells the one nearer the guard. A guard without such a cell gets no place either and strikes from
where he stands. The floor query `guards::cells_in_reach`, which joins cells on the static grid alone, stays as built
for keep away (F6). A guard winds up only within 0.3 m of his place (`PLACE_TOLERANCE`). A guard who sees a colleague
in a fight takes it as that colleague's call (AI-004). Differences from 6.3:

- A guard walks round to his place only in the stand-off (`fight::toward_place`, at most 90° of the circle ahead,
  so he goes round and not through the player); the approach runs as in F1b. A guard inside the stand-off steps out to
  1.05 m first (`STEP_OUT`), because the body rules of section 5 let a guard inside 1.0 m move only outward.
- A guard who fights alone gets no place: he strikes from where his approach ends, as in F1b. Reason: a lone guard
  held off by a wall or a stair, 1.6 m away and 1.6 m below (section 4.2), would otherwise never strike.
- A place needs a free line to the player, the line of the hit. Reason: without it a place behind a short wall, reached
  round its end, drew a guard out of the fight beyond 2.5 m.
- Where no floor grid is loaded (bare test worlds), the place is the point on the circle; on a grid without such a
  cell there is none (review of F2). Reason: a place that the guard could reach on the grid only through the player's
  body, or past a colleague's, kept him from ever striking. In a corridor 1 m wide nobody struck; at a doorway with
  three guards the second token stayed unused.
- The anchor is the lowest id of the guards in reach, not of all who fight as in the duel model (review of F2). Reason:
  an anchor held behind a colleague kept the place in front for himself, so the colleague there was sent away. So no
  state is left in which every guard in reach waits for a place: while one guard reaches the player along a free line,
  one of those has no place and is ready after his pause, as a lone guard is.

**As built in F3 of plan v0.11.0** ([record](../reviews/v0.11.0-fight.md), section F3). The openings of 6.3 live in
`rr_core::ai::fight::openings`. From the front (±60°) a guard parries a melee blow in the approach, the stand-off and
the wind-up; the strike, the recovery and the stagger are open. After a melee wound he parries every melee blow from
any side until the strike of the next blow he begins (`Lock`; a wound in the wind-up locks through the strike of the
blow after it). A wound in the approach or the stand-off roots him for 0.25 s (`FLINCH`), and in the stand-off his new
pause starts after it; a wound in the wind-up or the strike staggers him once his contact has come (his blow still
lands); a wound in the recovery staggers him at once. The stagger slides him 0.5 m back from the player over its
0.25 s (`STAGGER_SLIDE`; each fixed step moves him his share of it, straight back with no path; a wall or a hole stops
him), then he approaches again. Arrows are never parried and set no lock, and an arrow in the
stagger does not restart it. The flinch, the owed stagger and the lock are saved in his fight (`Fight.hurt`, version
6). A parry plays one clang (`SoundId::SteelClang`), makes a `NoiseKind::Clash` of loudness 1.2 at his chest, sets
`GuardWalk.parry` for his pose, and gives no wound, no bark and no blade-hit sound; the player's sword stops in its hit
stop as on a body. The player's blows run on the fixed clock (study S4): attack presses and releases are stamped with
the moment of the frame that reads them on the fixed clock (`equipment::stamp_attack`, after `send_commands`, through
`equipment::fixed_stamp`: the time the fixed steps have run and still owe, plus the frame's step; the world clock runs
one frame ahead for each pause, so a stamp on it came later and later), `equipment::melee` runs
in `FixedUpdate` after the guards and the damage, splits each step at the stamped edges and finds where in the step
the blade meets a body (`arc::first_hit_at`); the cut is judged on the guard's fight as it stood at that moment
(`openings::cut`, projected from the start of the step), and its wound is carried on to the end of the step. The
drawn sword follows in `Update` (`equipment::show_blow`). `GuardWalk.arm` and `.blow` are gone: the rig of F4 shows
the drawn weapon. Differences from 6.3 and S4:

- Within one fixed step (1/60 s) the guard's step runs first, so his contact in the step of a cut comes first even when
  the cut came a few milliseconds earlier in it; at an exact tie the guard's contact comes first, as S4 proposes. A
  guard given a token in the step of a cut is judged at the cut's moment: a cut at or after the grant finds him in the
  wind-up it began, which a wound does not stop; a wound before it makes him flinch in his stand-off and draw a new
  pause, and the next step frees the token. With a drawn bow close by he has no pause, but a flinch still roots him:
  he is ready, and winds up, only when it ends. The stagger's slide keeps its speed with a peg leg and while he gives
  way, and its last step, in which the stagger ends, goes straight back too.
- Edges are stamped when a frame reads them, not when the button moved: at 10 fps a press can be stamped up to a frame
  late (S4: the native input path has no timestamps; not verified).
- "The rule ends when he leaves the fight": the lock is part of his fight, so it ends when the fight ends (pursuit or
  search); going back to the approach keeps it, because the approach is a fight state of 6.2.
- A parried cut stops the drawn sword in its hit stop like a cut into a body. Reason: the blade meets his blade.

**As built in F4 of plan v0.11.0** (the look and the sounds of 6.2; records [poses](../reviews/v0.11.0-guard-poses.md)
and [sounds](../reviews/v0.11.0-fight-sounds.md)). A guard carries the weapon of his look (`Look.weapon`, 6.1): he
draws it in 0.6 s from his alert, holds it while he hunts and sheathes it when he is back on his round; the scabbard
is empty while it is in his hand. Servants and sleepers carry nothing, Gerald the practice sword. The rig poses the
weapon arm from the phase of his fight and its progress (`Guard.fight`) and the time since his last parry
(`GuardWalk.parry`, set from F3 on): ready in the approach and the stand-off, back over the shoulder in the wind-up
(club: up high), a chop that puts the tip over the reach at the contact, low in the recovery, thrown back in the
stagger. The raised empty arm of 0.8.0 is gone: an unarmed guard never strikes, so his arm hangs. The grunt plays at the
start of each wind-up, from the guard's mouth; the whoosh at each strike, in front of him towards the player; the thud
once for each hit, in the player's head (`audio::fight`, from the `GuardEvent`s of F1a). The clang (`SoundId::SteelClang`) was
built with the grunt, the whoosh and the thud in the same stream (commit `dff911d`); F3 plays it for a parry and F5 for
a block. The tip test poses the end of the strike; the frame that the game draws at
the contact already shows the recovery up to one step in, because the fight rules move on at the boundary (record of
the poses, "Join").

**As built in F6 of plan v0.11.0** ([record](../reviews/v0.11.0-fight.md), section F6; `rr_core::ai::keep_away` and
`rr_game::guards::keep_away`). Keep away (6.4) belongs to the hunt, not to the fight: the guard stays in pursuit, holds
no token and no sight memory, and his keep away sits in a record of its own, `Guard.away` (`KeepAway`, saved): the
keep-away point, the time unseen there, the time without a cell, the clock of the hunt, whether his first search said
its line, and the give-up mark with its time. A servant or sleeper keeps away from his first sight in pursuit. An
armed guard keeps away once no cell of his floor has reached the player for 1.0 s (`CUT_OFF_LIMIT`); in that second
he stands and watches the player when no fight is under way; a fight under way goes on, and a blow in its wind-up or
strike when the second runs out runs to the end of its strike before he keeps away. The game asks the floor query of F2 (`guards::cells_in_reach`) in every fixed step for each armed guard who
hunts or holds the give-up mark (`keep_away::asks_floor`) and hands the answer over as `Perception.cut_off`; a player
more than 1.6 m above his feet counts as out of reach too. When he starts to keep away he calls for help unless he has
shouted in this hunt (D21), with no bark line of its own. His point is 4 m from the player straight back
(`back_off`) until the game finds a hiding place (`keep_away::hiding_place`): the first free cell of his floor within
10 m of walking (breadth first over the four neighbours), no nearer to the player on the ground than he stands, from
whose centre at his eye height the player's eye is hidden. He walks there at his walk speed, facing where he saw the
player. The ways out of D10: after 2 s unseen (`LOST_AFTER`) he searches centred at his point, with `LostTarget` only
the first time in a hunt; a guard who cannot fight and sees the player in a search keeps away again at once, with no
`Spotted` and no shout; an armed guard goes back to the fight once a cell reaches the player; the clock of the hunt
(`KEEP_AWAY_LIMIT`, 20 s from the first keep away, through the searches) ends the hunt with Guarded and
`SearchGiveUp`; a guard who fights then fights on and gives up when he would keep away again. The give-up mark is set
whenever a hunt with keep away ends. It hides from his sight a player he cannot fight (a bump too), counts its 10 s
(`GIVE_UP_MEMORY`) only in Routine while he does not see the player, and goes with a wound, a call or a body, and for an
armed guard at once when he sees the player where he can fight him.

### 6.1 Who fights

| Who | Spawned today as | 0.8.0 | 0.9.0 | Damage per blow (0.9.0) | Sword blows that drop him when alert: slash / thrust |
|---|---|---|---|---|---|
| Sentry, patrol (mansion, warehouse) | Ottokar's kit, `Tier::Professional`, mail | today's catch, 34 | fights with the sword | 50 `Blade` | 3 / 2 |
| Gerald (yard) | Gerald's kit, `Tier::Militia` | today's catch, 34 | fights with a wooden practice sword (Q92, plan v0.11.0 D23): three hits drop a healthy player | 34 `Blunt` | 2 / 2 |
| Servant, sleeper | Gerald's kit (`Tier::Militia`, a sword in its scabbard) | today's catch, 34 | unarmed (Q54 e: "guards" are armed people): wears the kit without the sword; never takes the token; keeps away and calls for help (6.4, AI-008) | none | 2 / 2 |
| Watchman | no level spawns one | — | fights with the club | 34 `Blunt` | 2 / 2 |
| Dog | dog | never bites (`animal::dog`) | never bites; never in the arc | none | — |

Sentries and patrols take the tier of the job's employer (AI-007), set in the level data. Both employers of today's jobs
are rich (job 1, a cloth merchant who owns half the docks; job 2, the Harbour Guild, [story](story.md)), so both keep
`Professional` and look as today. Reason: AI-007 is met by data, and no armed guard of today changes his look or his
pictures. Servants and sleepers lose the sword they wear today, so pictures that show one change. Tests:
`guards::tests::role_and_job_give_the_tier_weapon_and_damage_of_the_table` (0.11.0, F1a), `servants_and_sleepers_carry_no_sword`,
`real_servants_and_sleepers_carry_nothing_and_gerald_the_practice_sword` (0.11.0, F4).

### 6.2 States of a guard blow

A guard fights only while hunting (in pursuit, or in a fight state below). The catch of today goes; a blow is a sequence
of states with set times.

| State | Time | Guard does | Player sees and hears | Test (all built in 0.11.0) |
|---|---|---|---|---|
| Approach | until 1.0 m (as built: until in reach, 1.25 m, against a player who does not back away; F1a, F1b) | within 2.0 m his speed is the player's speed away from him plus 1.4 m/s, at most 3.8 m/s: he walks up to a still player and runs after one who backs away; he runs (3.8 m/s) while the player holds a drawn bow within 4 m; weapon raised; parries a frontal melee blow (±60°) | footsteps, a bark ("There you are!"); a clang on a parry | `a_guard_walks_up_to_a_still_player_with_his_weapon_up`, `a_backpedalling_player_is_reached_within_2_s` |
| Stand-off | a pause of 0.4 to 0.8 s, seeded; 0 s while the player holds a drawn bow within 4 m | faces the player and holds 1.0 m: moves with a player who backs away, at up to 3.8 m/s; takes his place round the player (6.3, N1; as built only with two or more guards: a lone guard gets none, Q98); parries a frontal melee blow | the weapon held ready; a clang on a parry | `a_ready_guard_parries_a_blow_from_the_front`, `a_drawn_bow_within_4_m_cuts_the_pause`, `a_guard_in_stand_off_holds_a_metre_from_a_backing_player` |
| Wind-up | 0.6 s | steps after a player who backs away, at up to 1.4 m/s (a wounded guard too); turns at most 1.5 rad/s; parries a frontal melee blow; a wound does not stop him | the weapon goes back over the shoulder (club: up high); a grunt at its start, heard from every side: the cue for a guard out of view (N1) | `guard_attack_phases_have_their_set_times`, `slash_spam_never_cancels_a_wind_up` |
| Strike | 0.15 s, contact at its end | as in the wind-up: steps after a backing player at up to 1.4 m/s, turns at most 1.5 rad/s; a wound does not stop the blow | a fast swing and a whoosh; a hit thuds, a block clangs, a miss gets a line ("Hold still!"; as built a miss gets no line) | `a_strike_lands_only_within_1_25_m_and_60_degrees`, `a_wound_in_the_strike_does_not_stop_the_blow` |
| Recovery | 0.8 s | rooted, weapon low, off balance; no parry | the guard sways, off balance | `a_guard_in_recovery_takes_a_frontal_blow` |
| Stagger | 0.25 s | after a wound in the wind-up, the strike or the recovery: after a melee wound, parries every melee blow (one wound per blow, 6.3); slides 0.5 m back (less where the guard wall check stops him), then Approach again; his pause starts when he arrives | a flinch, a curse | `a_cut_in_the_recovery_staggers_the_guard_back` |

### 6.3 Rules

- **Pause and tokens (N1).** A guard fights the player while he is in a fight state of 6.2 (approach to stagger) and
  within 2.5 m of him; a guard who keeps away (6.4) or searches does not count. While one or two guards fight the player
  there is one attack token: one blow to watch at a time. While three or more fight him there are two: a second guard may begin his wind-up when the first has been
  winding up for 0.3 s or more (or is in his strike), so two blows can be under way, their contacts at least 0.3 s
  apart. A guard winds up only while he holds a token and stands within 0.3 m of his place (next rule; as built, a guard
  with no place counts as at it).
  Each guard is ready after his own pause in stand-off, which starts on arrival, after each recovery and after each
  flinch, and runs on during another guard's blow. A ready guard takes a token when one is free; if two are
  ready, the one who waited longer; equal waits go to the lower id. A token is free at the end of a strike and when its
  holder falls or leaves the fight by one of the three cases of "Leaving the fight" below; a holder who goes back to
  Approach drops his wind-up. When a guard falls and two are left, the second token is taken by nobody new; a blow under
  way runs to its end. Reason: readable, yet two guards strike about twice as often as one. N1 (record, section 4): with
  one token, three guards who walk to their places round the player (next rule) lose to a skilled player in 79 % of the
  modelled duels (militia; 69 % in mail), because every blow comes alone and gives one opening; with the second token
  from three guards on, no modelled player wins (0 of 150 at each skill and tier). Two tokens already at two guards
  killed every modelled player (first model run, record, section 4), which makes two guards death, not a reason to run. Tests: `the_token_passes_at_the_end_of_a_strike`, `the_token_is_free_when_its_holder_falls`,
  `equal_waits_give_the_token_to_the_lower_id`, `two_guards_share_one_token`,
  `a_third_guard_brings_a_second_token_0_3_s_behind_the_first`.
- **Places round the player (N1).** A guard in approach or stand-off makes for the free place on the circle of 1.0 m
  round the player that lies farthest round from the other guards there: a second guard goes opposite the first, a
  third into the middle of the widest gap (three at about 120°). He walks round at his run speed and keeps 0.6 m from
  every body; where a wall, furniture or a door frame leaves no such place, he takes the free place nearest to it.
  A place counts only where he can walk to it round the player's body and his colleagues' (review of F2); a guard
  with none, and the first guard in reach (the anchor), strike from where they stand, so in a corridor that the player
  fills the guard in front strikes and one held behind him waits. The places move with the player. As built (F2, Q98): a guard walks round to his place only in the stand-off,
  after a step out to 1.05 m; the anchor keeps his bearing and the others spread evenly round the player; a guard who
  fights alone gets no place and strikes from where his approach ends; a place needs a cell he can walk to and a free
  line to the player, and in a corridor or a doorway, with no such place, he strikes from the front (section 6, "As
  built in F2"). He winds up only within 0.3 m of his place, so the walk round (about 0.8 s to the far
  side) delays his first blow. Reason (N1, record, section 4): with every guard in front of him, a player steps back out
  of each blow and cuts each recovery, and an average player beats two guards in every modelled duel and three in 56 %.
  With the places, a second guard stands where a step back from the first leads, and he winds up out of view: two
  guards beat an average player in 88 % of the duels (militia) and 98 % (sentries in mail), a skilled one in 25 % and
  33 %. A corridor or a doorway with room behind the player takes the places away; that is the player's answer and a
  known limit (section 15). A wall right behind him was not modelled (record, section 9, drafted question D); Q79 (GO, 2026-12-26) accepts the
  corridor and measures the wall case in the game in 0.11.0 (done in F2 and F5: section 12, "The wall case"). Tests: `a_second_guard_takes_the_place_opposite_the_first`, `a_third_guard_splits_the_widest_gap`,
  `a_wall_behind_the_player_moves_the_places_to_his_sides`.
- **Hit at contact** when the player is within the guard's reach on the ground (1.25 m, or 1.6 m with the feet 0.3 to
  1.6 m apart, section 4.2), with the feet at most 1.6 m apart in height, within
  ±60° of the guard's facing, and the line of section 4.2 (eye to eye, or eye to chest) is free of collision boxes. Damage as in 6.1. Reason: the vision's "one or two meaningful hits": two sword hits kill a healthy
  player.
- **Openings.** From the front (within ±60° of his facing) a guard can be wounded by a melee blow only in the strike,
  the recovery and a stagger that an arrow caused, and never twice per blow of his (below); a frontal melee blow in approach, stand-off or wind-up is parried (clang). From the side
  or behind, and by arrows, he can be wounded in any state. No wound stops a wind-up or a strike once begun. A wound in
  approach or stand-off makes him flinch (0.25 s) and starts a new pause. A wound in the wind-up, the strike or the
  recovery makes him stagger, after the contact of his blow if it is still to come. **One wound per blow:** in a fight
  state, after a melee wound he parries every further melee blow, from any side (clang), until the strike of the next
  blow he begins; the strike of a blow he had already begun does not count. Arrows are never parried and do not start
  this, and an arrow in the stagger adds its points without restarting it. The rule ends when he leaves the fight. So each blow of his gives one
  opening, and a cut from the side in the wind-up uses it up. Reason (pass 1, #1): with "a wound cancels the wind-up",
  fast clicking (a blow every 0.55 s against a 0.6 s wind-up) froze a guard for good; with no cancel at all, neither
  clicking nor circling nor a point-blank arrow can, which keeps "you do not fight your way in" and needs no cancel
  path. Pass 2 (#7): a side cut 0.2 to 0.45 s into the wind-up staggered him after his contact, and the next cut 0.55 s
  later landed in that stagger, so Gerald fell in one blow of his. "Until his next pause" would not close it: a side cut
  in stand-off starts a new pause, and the next cut lands in it. Tests: `a_guard_takes_one_melee_wound_per_blow`,
  `a_cut_into_the_stagger_is_parried`.
- **Step back.** From 1.0 m the player needs 0.25 m to leave the reach. After a reaction time of 0.25 s, 0.5 s are left
  until contact (wind-up 0.6 + strike 0.15 − 0.25). In the stand-off the guard holds 1.0 m (up to 3.8 m/s); in the
  wind-up and the strike he steps after a player who backs away, at up to 1.4 m/s, so only the player's speed above
  1.4 m/s opens the gap; only the recovery is rooted. With the ground acceleration of 30 m/s² the 0.25 m (0.30 m, to stay
  within his own slash at 1.3 m) take 0.23 s (0.26 s) walking at 3.0 m/s, 0.31 s (0.36 s) walking wounded (2.4) and
  0.18 s (0.19 s) sprinting. So a step back avoids the blow when it starts at most 0.52 s (0.49 s) into the wind-up
  walking, 0.44 s (0.39 s) walking wounded and 0.57 s (0.56 s) sprinting. Slower players are hit: started 0.25 s in,
  the gap at contact is 1.18 m walking severely wounded (1.8 m/s), 1.09 m crouched or with a drawn bow (1.6 m/s,
  section 4.6) and 1.045 m walking with the block up (1.5 m/s); an archer who backs away at 1.6 m/s from the guard's
  arrival is 1.15 m away at contact, whatever the pause. These figures hold with the feet less than 0.3 m apart; in the
  height band (a top, a stair) the guard reaches 1.6 m, and a step back must open more than that. Reason (pass 1, #4; pass 2, #5): a rooted wind-up gave a
  backing player 1.55 s of a still target in every blow; a rooted stand-off and strike still let a crouched or
  blocking player back out of reach (1.30 m and 1.255 m at contact) and an archer gain 0.96 m in a 0.6 s pause.
  N1 recomputed the latest starts (0.52 s walking, 0.437 s walking wounded).
  Tests: `stepping_back_during_the_wind_up_avoids_the_blow` (game test), `a_backpedalling_archer_is_hit`,
  `a_crouched_player_backing_from_the_stand_off_is_hit`.
- **Readable wind-ups (N1).** From the start of a wind-up a player has 0.6 s to raise a block and 0.52 s (healthy,
  walking) or 0.44 s (wounded) to start a step back. People answer a signal they wait for in about 0.2 to 0.25 s, and
  need about 0.1 to 0.15 s more for each doubling of the choices (literature in the record, not verified here). With
  0.05 s until the pose shows and 0.05 s of input and frame delay, the modelled players answer 0.32 s (skilled), 0.38 s
  (average) and 0.48 s (novice) after the start. So the block leaves 0.28, 0.22 and 0.12 s to spare, the step back 0.20,
  0.14 and 0.04 s, and wounded 0.12, 0.06 and −0.04 s. A guard more than 45° off the view is heard by his grunt; the
  turn adds about 0.15 s, and the block then leaves 0.13, 0.07 and −0.03 s. The wind-up stays 0.6 s: each 0.05 s less takes
  0.05 s from every margin, so the wounded average player's step back (0.06 s) would fall under 0.05 s at 0.55 s; and a guard
  out of view is meant to be a danger. Each modelled player keeps one answer for a whole duel, so he answers a signal he
  waits for; a player who must first choose between a block and a step back needs about 0.1 s more, which is the
  novice's margin. A wounded player who is not skilled should block rather than step back.
  Test: `guard_attack_phases_have_their_set_times`.
- **Side step.** In the wind-up and the strike the guard turns at most 1.5 rad/s, so a player who circles him on 1.0 m leaves the ±60°
  of the strike in 0.70 s walking (too late for the 0.75 s from wind-up start, after the reaction time) and in 0.26 s
  sprinting (worked by hand, without the acceleration). Sprinting round him dodges the blow and gives a cut from the
  side; each wound is still a shout. Test: `a_player_who_sprints_round_the_wind_up_is_not_hit`.
- **Braced in a fight.** A guard in a fight state (approach to stagger) is braced from every side: the blackjack is
  refused with a dry line. Pursuit and Alerted keep today's rule
  (braced while he faces his last known point). Reason (pass 2, #6): the sight rule below moves his last known point to
  the player, so a player who sprints round him on 1.0 m (4 rad/s against his 1.5 rad/s) is behind him (dot below −0.2)
  after 0.44 s and would cosh him in his rooted recovery: a silent knockout in mid-fight. Test:
  `a_fighting_guard_refuses_the_blackjack_from_behind`.
- **Guards who see a fight.** A guard who sees a colleague in a fight (approach to stagger) treats it as an alarm call
  from that colleague (AI-004): full suspicion, last known point the colleague's, then pursuit once he sees the player.
  A guard who sees a colleague fall treats him as a body (AI-006). Test: `a_guard_who_sees_a_fight_joins_it`.
- **Sight in a fight.** In a fight state the player within 2.5 m counts as seen for 2 s after the guard last saw him,
  whatever the guard's facing. "Saw" means a sighting strength above 0, as pursuit keeps a player today (`ai::pursuit`),
  so darkness alone does not end a fight; leaving his view cone or his line of sight does (N1, finding 7). Reason (pass 1, #9 d): the guard sees 110°, so a player who circles him would otherwise
  turn the fight into a search in which the guard is no longer braced. The 2 s count only while the player is in play,
  and the guard's last known point stays where he last saw him, so the search after the 2 s starts there. Tests:
  `a_player_who_circles_a_guard_stays_seen_for_two_seconds`, `a_search_after_the_2_s_starts_where_he_last_saw_the_player`,
  `no_guard_winds_up_over_a_dead_player`.
- **Leaving the fight.** If the player is out of reach for 1.0 s, the guard goes back to Approach; beyond 2.5 m to
  Pursuit; without sight (after the 2 s above) to today's search. As built, an armed guard whom no cell of his floor lets
  reach the player for 1.0 s keeps away instead (6.4, F6). Tests:
  `a_player_out_of_reach_for_a_second_is_approached_again`, `a_player_beyond_2_5_m_is_pursued`, `a_fight_without_sight_for_2_s_becomes_a_search`.
- **Time.** The timers run on game time: a paused game holds every phase. Phases, blocks and contacts are judged when a
  timer crosses a phase boundary, not on the frame after, so the result is the same at 10, 30 and 144 frames per second.
  Tests: `a_paused_game_holds_a_guard_blow`, `guard_attack_phases_hold_at_10_30_and_144_fps`,
  `a_winding_up_guard_turns_at_most_1_5_rad_per_s`.

### 6.4 Keep away (0.11.0, AI-008)

A guard who cannot reach the player for 1.0 s (feet more than 1.6 m apart in height, or no path to within his reach of
section 4.2), and
every servant or sleeper in pursuit, keeps away: he calls for help (an alarm shout, loudness 2.0, AI-004), backs off to
the nearest point of his path within 10 m that the player's eye cannot see, and waits there, listening. If no such point
exists, he backs off to 4 m. He comes back into the fight when the player is within reach again. Reason: one behaviour
serves both the guard below a ledge and the unarmed servant; a guard who stood below and kept watch would be a still
target for arrows. Tests: `a_guard_below_a_ledge_calls_and_backs_out_of_sight`,
`a_servant_in_pursuit_never_takes_the_token_and_keeps_away`.

As built in F6 (section 6, "As built in F6"; Q99): keep away is not a fight phase. The guard stays in pursuit, and his
keep away is a record of its own, `Guard.away`. An armed guard first stands and watches the player for 1.0 s
(`CUT_OFF_LIMIT`); a fight under way goes on in that second. A player more than 1.6 m above his feet counts as out of
reach too. He calls for help only if he has not shouted in this hunt (D21). His hiding place is the first cell of his
floor within 10 m of walking that is no nearer to the player and from which the player's eye is hidden; he walks there
at his walk speed. After 2 s unseen he searches round that place. 20 s after his first keep away in the hunt he gives
up and goes back to his round; then a player he cannot fight starts no new hunt until he has walked his round for 10 s
without seeing him (the give-up mark). Only an armed guard comes back into the fight. So the guard below a ledge does
stand still for that one second, which the reason above wanted to avoid.

"No path to within his reach" (N1, pass 3 point 2): the guard asks the walk grid of his own floor (`guards::floor_nav`,
0.25 m cells) for a free cell joined to his own from which the player is within reach: 1.25 m from the cell when their
feet differ by less than 0.3 m, 1.6 m when they differ by 0.3 to 1.6 m, and none beyond. Distances are taken from the
cell's centre, where a path ends. He asks in every fixed step while he hunts or holds the give-up mark (as built in
F6), so a player who steps to the edge of a top is reached again in the next step; a new plan alone would ask only
while the player's nearest free cell lies in the guard's part ([reach study](../reviews/v0.11.0-reach-study.md), 3.4). After 1.0 s without such a cell he keeps away. Reason: the record of
revision 4 (section 11) counted tops on one grid for every floor (BUG-005); N1 recounted them on the walk grid of each
floor (record, section 6). That recount ran on `d4c81c9`, before 0.9.0 centred the cells on the quarter-metre lattice
and opened the 1.0 m doorways (BUG-006, `2e7d656`) and the link doors (BUG-008), so the figures below come from the
older lattice. The recount for 0.11.0 ran on today's grids, before the guards walk stairs (0.12.0, D10, Q90), in the
[reach study](../reviews/v0.11.0-reach-study.md); its figures follow in brackets. In the warehouse, the tea chests keep
1.3 to 2.2 m² out of 1.6 m (farthest spot 1.9 to 2.1 m; now 0.25 to 0.64 m², 1.85 to 1.98 m), the hall stack and the dye crates almost none; upstairs, the one top in Fuchs's part of the mansion's upper
floor (0.6 m high) and the two in Pieter's part of the warehouse loft (0.7 and 0.8 m) lie within 1.6 m of a free cell
centre except for 0.14 m² and 0.08 m²; none is beyond 1.6 m of a cell's edge (now both are fully in reach, but the
guest room top, now joined to Fuchs's part, keeps 0.60 m² beyond a centre and 0.39 m² beyond an edge). Tests:
`a_guard_keeps_away_when_no_cell_of_his_floor_reaches_the_player`, `a_player_at_the_edge_of_a_top_is_reached_again`,
`the_floor_query_reaches_the_edges_of_the_tops_but_not_their_middles` (the tops of the reach study on each level).

### 6.5 Diagram

Purpose of the diagram: the states of one guard in a fight, as designed for 0.9.0 and built in 0.11.0, with what moves
him from one to the next. View level: a state view of one rule (`rr_core::ai`), not a C4 view. As built, keep away is
not a state of the fight: the guard stays in pursuit and his keep away is the record `Guard.away` (6.4). The diagram
draws it as a state of its own so that it reads easily.

```mermaid
stateDiagram-v2
    [*] --> Pursuit: sees the player
    Pursuit --> Fight: within 2.0 m
    Pursuit --> Search: sight lost
    state Fight {
        [*] --> Approach
        Approach --> StandOff: in reach, or at 1.0 m from a backing player
        Approach --> Approach: wounded - flinch 0.25 s
        StandOff --> Approach: out of reach for 1.0 s
        StandOff --> StandOff: wounded - flinch 0.25 s, new pause
        StandOff --> WindUp: takes a token, at his place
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
    Pursuit --> KeepAway: unarmed, or armed and cannot reach for 1.0 s
    KeepAway --> Fight: armed and within reach again
    KeepAway --> Search: not seen for 2 s
    Search --> KeepAway: sees a player he cannot fight
    KeepAway --> Guarded: gives up 20 s after the first keep away
    Guarded --> [*]: back to his round
    Fight --> Down: killed
    Down --> [*]
```

## 7. Blocking (0.9.0)

| Rule | Value | Reason | Test |
|---|---|---|---|
| Input | the `Cancel` action with the sword in hand (default: right mouse button) | no new binding; the same button eases a drawn bow | `cancel_with_the_sword_raises_a_block` |
| Raise | only with 0.25 stamina or more; below it the block does not rise ("Your arm says no.") | pass 1, #5: a broken block at 0 stamina still halved each blow, so pressing again kept 50 % for ever | `a_block_cannot_be_raised_below_a_quarter_stamina` |
| When it counts | raised before the strike phase begins and held at contact; raised during the strike is too late | WISH-068: "blocked during the wind-up" | `a_block_raised_during_the_wind_up_stops_the_blow` (game test) |
| During a blow (N1) | the block does not rise while a sword blow of the player is under way; pressed then, it rises when the blow ends (0.52 s after a tap is pressed, 0.73 s after a thrust is pressed) | the rule did not say; a cut that could be cancelled into a block would let a player cut and block within one blow of the guard. So a counter costs its recovery | `a_block_pressed_during_a_blow_rises_when_it_ends` |
| Cost | 0.25 stamina per blocked blow; 0.05 per second while held; no regeneration while held, nor for 1.5 s after a blocked or broken blow (as built: lowering the block starts no pause; with the block down, no cut under way and no caught blow in the last 1.5 s, stamina comes back at once) | against one sword guard the count depends on how early each block is raised (its lead before the contact): from a full bar, a lead of 0.16 s (just before the strike) stops six blows, 0.45 s four, and 0.6 s or more three, the fourth breaking; held all along, two blocks hold and the third breaks (section 12). Without the 1.5 s, stamina returns 0.425 per 2.15 s cycle against a cost of 0.2725, so timed blocks never run out; with 1.0 s they stop eight blows | `a_block_costs_a_quarter_of_the_stamina`, `a_held_block_regains_no_stamina`, `timed_blocks_against_one_guard_run_out` |
| Broken block | under 0.25 stamina at contact (a block raised with little stamina and held): half the damage passes, stamina goes to 0, and the block stays down until the button is pressed again | blocking buys time, not victory | `a_broken_block_lets_half_the_blow_through` |
| While blocking | walk ×0.5, no sprint (as built: a raised block holds the sprint, as a drawn bow does; `player::simulate_player`), no attack | a turtle must choose | `a_blocking_player_walks_at_half_speed` |
| Does not stop | blows from beyond ±60° of the view, arrows, falls, and anything with the blackjack or the bow in hand ("A blackjack parries nothing. It knows its place.") | a block is a sword skill, aimed at one guard | `a_block_does_not_stop_a_blow_from_the_side` |

N1 (record, section 4): the block is the tool against one guard. Against one, every modelled player who blocks and
cuts in the recovery wins (a novice takes a hit in 17 % of the duels). Against two, the cut after a block leaves no
time to block the other guard's blow, and a player who only blocks is dead after about 5.6 s.

As built in F5 of 0.11.0 (`rr_core::block`, `vitals::block`; [record](../reviews/v0.11.0-fight.md), section F5):

- Each press and release of `Cancel` carries its game time (study S4), and each guard contact meets the block as it
  stands at the contact's moment. Raised before the strike began counts; raised at its exact start is late. At the
  same moment the contact comes first, so a release at the contact's moment still blocks.
- A block raised and a sword cut begun in the same fixed step: the cut wins, and the block rises when the cut ends if
  the button is still down. A block up at the start of a step refuses a cut pressed in it, also when it is let go
  later in that step.
- A button held across a load comes back as held, not as a press: a raised block stays raised and ages on, a block
  raised inside the strike stays late, and a broken block stays down until the button is pressed again (D20).
- A blocked or broken blow plays the clang once and makes a clash (section 11); only the damage that passes thuds.
- With the bow in hand the bow keeps the stamina as before, but regains nothing in the 1.5 s after a caught blow.
- A raised block holds the sprint, as a drawn bow does (record, section F5, "After the join with the review of F3";
  `vitals::block::tests::a_blocking_player_walks_at_half_speed`).
- The yard: the first time in a visit that Gerald winds up at the player, Old Benedikt says how to block, with the
  player's key, and names the sword's key when the sword is not in hand (Q92, D23).

The input in the vision's control table (R for cancel) differs from the code, where `Cancel` is the right mouse button
and R restarts. This design names the action, not the key; the vision table is a proposal and the code and manual win.

## 8. Damage, wounds and knockouts (0.9.0, WISH-072)

Guards get wound points instead of a count; an alert guard falls at 6.

**Built** for 0.10.0 (plan v0.10.0, A1 to A3; the heading keeps its old release number, because other pages link to
it). `ai::Guard.points` replaces the count. The constants of `rr_core::ai` are
`LETHAL_POINTS` 6, `SLASH_POINTS` 3, `MAIL_SLASH_POINTS` 2, `THRUST_POINTS` 3, `BODY_ARROW_POINTS` 2, `WOUNDING_DRAW`
0.75 and `WOUNDED_PACE` 0.75. `ai::Sight` is the sighting strength and whether a bump gave it; `guards::LastSight`
holds it for each guard, written by `guard_think` on each fixed tick. `BEHIND_DOT` is −0.2. `ai::SLEEPER_VIEW` is 1.0 m, and
`ai::Guard::asleep` is true while a guard has those eyes. "Behind" is a rule of the blade only: an arrow in the back of
a bumped guard who is not hunting glances off below 0.75 of a draw and wounds at 0.75 or more. A bumped guard is
Suspicious by contact, because his suspicion rises with the bump; he is still not hunting. A sleeper who sees a lit thief
long enough turns Suspicious without a bump; from then on he is awake, and a blade from the front only wounds him
([record](../reviews/v0.10.0-wounds.md), section 8.5). A head hit counts when one step of the flight meets the body and
the head (`an_arrow_that_meets_body_and_head_in_one_step_takes_the_head`, `arrows`).

**Built in B2** (plan v0.10.0, D6 to D8; [record](../reviews/v0.10.0-bow.md)). `arrows::guard_spheres`
puts the body sphere's centre 1.15 m and the head's 1.65 m above the feet, each × the guard's height / 1.80 m
(`STANDARD_HEIGHT`, from `GuardInfo.body.height`; a guard without `GuardInfo`, only in tests, counts as 1.80 m); the
radii stay 0.32 m and 0.16 m, and a lying guard keeps 0.25 m for both. Each arrow carries the draw power the bow loosed
it at (`Arrow.power`) to `hit_by_arrow`, and `fly_arrows` hands the rule the guard's `LastSight`. An arrow wound that
leaves him standing sends `flinch::Wounded`, as a sword wound does. An alerted guard turns to where the arrow came from
(A1's `take_points` sets his last known place). Tests: `arrows::tests::the_head_sphere_scales_with_the_guards_height`,
`arrows::tests::an_arrow_at_the_knees_flies_on`, `arrows::tests::an_arrow_from_the_north_turns_the_guard_north`,
`arrows::tests::an_arrow_wound_plays_a_flinch`, `equipment::tests::a_quick_shot_glances_off_an_alert_guard_in_the_game`,
`equipment::tests::a_quick_shot_glances_off_an_investigating_guard_in_the_game` and, in `rr_core`,
`ai::tests::behind_is_a_rule_of_the_blade_only`. A wound and a load in the same frame leave no flinch: the load runs after
`flinch::start_flinches` (`flinch::tests::a_wound_and_a_load_in_the_same_frame_leave_no_flinch`).

**Sword lines** (plan v0.10.0, D9). A sword wound says one of four lines of its own (`Bark::Cut`): "Ow! That's sharp,
that is!", "Hey! I only just had this tunic mended!", "Right. Now it's personal." and "Ow! Wait, wait! I wasn't ready!"
An arrow, poison and a startle keep the hurt lines.

"Unaware" in 0.10.0 means: not hunting (not alerted, pursuing or searching) and not seeing the player at the moment of
the hit (a sighting strength of 0, as agreed in Q62; section 4.3). A blade in the back (dot < −0.2) kills a guard who is not
hunting even if he sees the player, which he can only because he bumped into him (`sees_player` gives a bumped guard
1.0 in any direction); a hunting guard takes the points of the "alert" column from every side, from behind too, as
today (plan v0.10.0, D5). Test: `a_hunting_guard_cut_from_behind_takes_points`. A sleeper sees 1.0 m with his eyes shut
(`SLEEPER_VIEW`), so a thief within 1.0 m of his face gives him a faint sighting even in the dark (study T1 of plan
v0.10.0: 0.0117 at 0.509 m from eye to eye in the dark); a sleeper who is neither bumped nor hunting counts as unaware
whatever his sighting strength, so a sword kills him from every side and an arrow treats him as unaware. "Sees you" in
Q62 means a guard who is awake ([Q83](../../questions.md), decided 2026-12-26 on the owner's word to answer open
questions; plan v0.10.0, D5). A sleeper who has just bumped into the player counts as bumped: wounded from the front,
killed from behind. Test: `a_sleeper_who_is_not_bumped_counts_as_unaware`. A guard who is not hunting but sees the player is wounded like an alert guard: he is alerted, shouts and
takes the points of the "alert" column. Reason (pass 1, #6): today a guard who investigates and stares at the player, or
who was just startled by a refused blackjack, dies from a sword blow from the front, which makes the silent frontal kill
the fastest way in, against PRD-007. This changes agreed behaviour, so Q62 asks the owner. The same meaning holds for
broadhead and fire arrows; blunt, water and poison arrows keep today's rules (section 3). A guard who lies knocked out or dead (`is_incapacitated`) is unaware whatever his sighting strength, because `sees_player` does not read the state: the hit rules check the state first, before the zone, the draw power and the strength, so a broadhead, a fire arrow or a sword still kills him (plan v0.10.0, D5; test `only_lethal_hits_affect_the_unconscious`). The blackjack keeps its own rule (from behind, refused if braced). Test:
`a_sword_from_the_front_wounds_an_investigating_guard`.

| Hit | Unaware guard | Alert guard (points) | Professional (mail) | Test |
|---|---|---|---|---|
| Arrow, head (the head sphere, below; N1) | dies | dies | dies | `a_head_hit_kills_an_unaware_guard` |
| Arrow, body | wounded: alert, shouts, turns to the arrow, slower | 2 (falls to the third) | 2 | `a_body_hit_wounds_and_alerts_an_unaware_guard`, `an_alert_guard_survives_two_body_hits_and_falls_to_the_third` |
| Sword slash | dies | 3 (two slashes) | 2 (three slashes) | `mail_turns_a_slash_but_not_a_thrust` |
| Sword thrust | dies | 3 | 3 (two thrusts) | the same |
| Blackjack from behind | knocked out | refused if braced (in a fight state from every side, 6.3), else knocked out | the same | today's tests, `a_fighting_guard_refuses_the_blackjack_from_behind` |

- A wounded guard moves at ×0.75 when he walks, runs or approaches (2.85 m/s at most); in the wind-up and the strike he
  still steps after a backing player at up to 1.4 m/s (6.2), and in the stand-off he still holds 1.0 m (N1, finding 1: at
  1.05 m/s an archer who backs away at 1.6 m/s left every blow). Test: `a_wounded_guard_moves_slower`.
- **Where an arrow hits (N1).** Head and body are the two spheres the arrow code already tests (`arrows.rs`): the head
  0.16 m round a point 1.65 m above the feet, the body 0.32 m round a point 1.15 m up, for a guard 1.80 m tall. The
  heights of both points scale with the guard's height (× height / 1.80 m; hired guards are 1.66 to 1.85 m, Ottokar
  1.68 m with his head point at 1.54 m, Gerald 1.84 m); the radii stay. A lying guard keeps today's 0.25 m for both. The
  arrow takes the zone of the sphere its flight meets first; when it meets both in the same step, the head. Today both
  spheres give the same hit without a zone (`HitThing::Guard`), so the zone is new. The draft's "top 0.30 m of the
  guard's height" matched neither sphere. An arrow below the body sphere (under about 0.83 m) misses the guard, as
  today. Tests: `the_head_sphere_scales_with_the_guards_height`, `an_arrow_at_the_knees_flies_on`.
- **Draw power (N1).** A broadhead or fire arrow wounds or kills a guard who is not unaware (the alert columns) only
  when loosed at three quarters of a full draw or more (draw power 0.75, after 0.45 s of the 0.6 s draw). A weaker one
  glances off: the guard is startled, as by a water arrow, and takes no points. An unaware guard, and the blunt, water
  and poison arrows, keep the rules of the table at any power, so a quick head shot at an unaware guard still kills
  (WISH-072). Reason (N1, finding 3): today an arrow may leave at a power of 0.2, after 0.12 s; with the
  0.35 s to take the next arrow that is one arrow every 0.47 s. An archer who meets an alert guard coming at him from
  4 m puts two such arrows into him before he arrives and a third into his wind-up, and drops him unhurt. At 0.75 an
  archer who stands and draws while the guard runs at him from 1.3 to 4.2 m takes one blow, from nearer two (section
  12). Test: `an_arrow_below_three_quarters_draw_glances_off`.
- **Arrow kinds by state and tier (N1).** Points as in the table; "unaware" as above.

  | Kind | Unaware guard | Alert guard, militia | Alert guard, mail (`Professional`) | Note |
  |---|---|---|---|---|
  | Broadhead, head | dies | dies | dies (the kettle hat does not stop it) | the owner's "a head shot kills" (WISH-072) |
  | Broadhead, body | 2 points, alerted, turns to the arrow, slower | 2 | 2 | three body hits drop an alert guard |
  | Fire | as broadhead | as broadhead | as broadhead | adds the light of section 11 |
  | Blunt, head or body | knocked out | startled, no points | startled, no points | today's rule (section 3) |
  | Water | startled | startled | startled | today's rule |
  | Poison | dies 5 s later | dies 5 s later | dies 5 s later | today's rule; no level holds one (Q65) |
  | Broadhead or fire below 0.75 draw | as above | startled, no points | startled, no points | N1 (draw power) |

- **Known limit (N1, finding 4).** The bow's sway at a steady hand is 0.02, a spread of 0.0016 rad (2 mm at 1 m,
  3 cm at 20 m), so a player who aims can hit the head of a guard who runs straight at him. A head hit drops even an
  alert guard, so a skilled archer drops two or three guards who come at him from 10 m before they arrive (an arrow every 0.8 s at
  0.75 of a draw, against their 2.6 s at 3.8 m/s), and three guards are not death for him. The owner's wish says "a head shot kills",
  and the owner's words stay: a head hit kills every guard, also one who is fighting ([Q76](../../questions.md),
  decided 2026-12-26 on the owner's word to answer open questions; record, section 9, drafted question A). So the
  table keeps "dies" and this limit stays. The alternative written down in Q76 is not taken: a head hit kills a guard
  who has not noticed the player, and a hunting guard takes 4 points from it (two head hits, or a head and a body hit,
  drop him); then three guards who come at an archer reach him. The owner can still choose it.
- A wound sets the guard's state as in section 6.3 (flinch or stagger); arrows are never parried.
- Turning tests: `ai::tests::broadhead_and_fire_kill_unaware_guards` becomes the head and body tests above;
  `alert_guard_survives_one_wound_and_shouts` keeps its first half and loses "the second kills".
- Reasons: the bow is too strong with a full quiver (WISH-072); a thrust beats mail, which gives the hold a purpose and
  teaches the player to look at the guard. The tier moves from the guard model into `rr_core::ai` as a type that the hit rule
  takes, so the rule can be tested there; the game reads it from the guard's look. It is not a field of `ai::Guard` and
  is not saved (plan v0.10.0, D4).

## 9. Health and healing

No change in either step (section 3). In 0.9.0 the numbers meet: a sword guard takes a healthy player to 50 HP
(wounded, speed ×0.8) with one hit and kills with the second. A club (a watchman, whom no level spawns yet) takes him to
66 (bruised), 32 (wounded), dead; so does Gerald's practice sword in the yard (34 `Blunt`, Q92, built in 0.11.0:
`ai::fight::tests::three_practice_sword_hits_drop_a_healthy_player`). Idle healing (0.5 HP per second) cannot outrun a fight. In 0.8.0 the catch of 34
stays: 66, 32, dead. Test: `two_guard_sword_hits_kill_a_healthy_player`.

N1 (record, section 7): after one sword hit the player is wounded (50 HP), so he sprints at 4.4 m/s against the guard's
3.8 m/s and still gets away: from a standstill 1.0 m from the guard (acceleration 30 m/s², the guard keeping pace up to
3.8 m/s) he is beyond 2.5 m, where the fight ends, after about 2.6 to 2.9 s (healthy about 1.0 to 1.1 s; the range
spans two computations that disagree, record, section 7). A broken block at 50 HP lets 25 HP through and leaves him severely wounded (25 HP, sprint
3.3 m/s), and then running from a healthy guard fails. His step back needs a start within 0.44 s of the wind-up instead
of 0.52 s. A sword hit never leaves him severely wounded on its own: 100, 50, dead. Down a floor to get away, by the fall
rule of section 2: stepping off costs 15 HP from 3.5 m (the mansion) and 22 HP from 4.0 m (the warehouse); a jump off
the edge rises first and costs 30 and 36 HP. After one sword hit even the step off the warehouse loft leaves 28 HP, which
is severely wounded; from the mansion's upper floor it leaves 35 HP.

## 10. Falls (the player's stay as today)

- Guards, 0.9.0 (K1): a hit that does not drop a guard plays a flinch of 0.25 s, held in `rr_game` and not saved; a hit
  that drops him plays today's fall. The flinch is only a look: it stops neither his walk nor his catch (as built in 0.11.0 the catch is gone,
  and a wound in the approach or the stand-off of a fight also roots him for 0.25 s, 6.3). Test:
  `a_wound_plays_a_flinch_of_a_quarter_second`. In 0.9.0 only a sword wound flinches: an arrow that wounds sends no
  flinch, because `arrows.rs` stays out of stream A (plan v0.9.0, D8). Arrow wounds flinch with WISH-072 in 0.10.0
  (review of the blows that land, 2026-12-25).
- Guards, 0.9.0 (WISH-066): the fall follows the hit direction (from behind: forward onto the face; from the side:
  twisted to that side; from the front: back or to the knees), the pose (running: forward) and a seeded chance; a wall
  or table within 0.6 m behind gives a slump; a blackjack gives the curl. The body rests on the floor and stays. Not
  built: the falls moved to 0.12.0 (plan v0.11.0, D1).

## 11. Noise and light

| Source | 0.8.0 | 0.9.0 (the hit sound with K1) | Test |
|---|---|---|---|
| Sword swing in the air | sound for the player only (today) | the same | — |
| Hit on a guard | today's sounds; for guards the shout or the fall | hit sound (new `SoundId`, sword) or today's thud (blackjack); for guards the shout or the fall | `a_sword_hit_plays_the_blade_hit_once` |
| Block or parry | — | `NoiseKind::Clash`, loudness 1.2: heard up to 6.3 m through a wall and 12.0 m in the open, computed by N1 from `stealth::perceived_loudness_dyn` (record, section 8); in the game (F3) Gerald hears it 5 m away through a wall and not 7 m away | `a_clash_is_heard_by_a_guard_in_the_next_room` |
| First stand-off of a guard | — | an alarm shout (2.0), calls guards within 15 m; as built only from a guard who has not shouted in this hunt (D21) | `a_guard_who_starts_a_fight_calls_for_help` |
| Keep away | — | an alarm shout (2.0), calls guards within 15 m; as built only from a guard who has not shouted in this hunt (D21) | `a_guard_below_a_ledge_calls_and_backs_out_of_sight` |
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
at P + W + S, then every R + P + W + S (2.15 s); with two guards the token passes at each strike end, and from three
guards on a second token lets a second wind-up start 0.3 s after the first (section 6.3, N1). Before N1, three guards
gave 2.1 s with the sword, as two, and 2.85 s with the club.

| Guards | Today and 0.8.0 | 0.9.0, every armed guard of today's levels (sword, 50) | 0.9.0, a watchman (club, 34; none spawned yet) |
|---|---|---|---|
| one | 3.0 | 3.5 (3.1 to 3.9) | 5.65 (5.05 to 6.25) |
| two | 3.0 | 2.1 (1.9 to 2.3) | 3.5 (3.1 to 3.9) |
| three | 3.0 | 1.65 (1.45 to 1.85) | 2.1 (1.9 to 2.3) |

As built in 0.11.0, sentries and patrols carry the sword (50), but Gerald in the yard carries a practice sword (34
`Blunt`, 6.1), so the club column holds for him. The duel model below (N1, and `scripts/duel_model.py` with its
`GUARD_DAMAGE` of 50) gives every guard the sword, the militia guard too.

**A blocking player, one sword guard (0.9.0).** Held all along from the start: blocks at 1.35 and 3.5 s, broken at
5.65 s (25 passes), hits at 7.8 and 9.95 s: dead at 9.95 s. Timed blocks (raised 0.45 s before each contact): blocks at
1.35, 3.5, 5.65 and 7.8 s; at 9.95 s the bar is below 0.25 and the blow hits (50 HP left, stamina cap 0.7); blocks at 12.1
and 14.25 s; dead at 16.4 s. The count depends on the lead: raised 0.16 s before each contact (just before the strike),
six blocks from a full bar, the seventh blow hits at 14.25 s, dead at 22.85 s; raised 0.6 s or more before, three
blocks, the fourth breaks, dead at 14.25 s. The duel model of study S2 gives 20.7 s, not 22.85 s, for the lead of
0.16 s: after the hit the bar reaches 0.25 only in the strike, and a block raised then is late (7; [record](../reviews/v0.11.0-duel-model.md), section 3).

**A fighting player with the arc (from K1, 0.9.0, before the guard attacks).** Not computed for 0.8.0, whose cone
reaches 1.9 m. Against alert guards (two cuts each), first contact 0.195 s
after a quick click made as a guard comes into reach, a blow every 0.55 s: one guard falls at 0.745 s for 34 HP, two at
1.845 s for 68 HP, three at 2.945 s against the third catch at 3.0 s. These times hold for guards straight ahead, at the
bearing of the key pose (50 % of the arc, section 4.2 and [Q75](../../questions.md)). A guard at 50° on the side where
the cut starts is hit up to 0.075 s sooner. One at 50° on the far side of the cut that kills him, or over its far edge
(Q72), is hit up to 0.075 s later: more than the 0.055 s margin, so the third guard can fall after the third catch.

**A backing player with the arc (from K1, 0.9.0, before the guard attacks).** Not computed for 0.8.0, whose cone
reaches 1.9 m. As in v0.7.0, a player who walks backwards (3.0 m/s) can cut a lone guard who runs after
him (3.8 m/s) without being caught: the guard closes at 0.8 m/s, so he stays between the sword's reach and his own
(1.25 m) for 0.44 s with the slash (1.6 m) and 0.62 s with the thrust (1.75 m), against 0.32 s in v0.7.0 (1.85 m from the
eye against 1.6 m eye to eye). After the cut a backwards sprint loses only 0.011 m of the gap, so two such cycles kill an
alert guard for 0 HP. The parry in approach closes this (built in F3 of 0.11.0). Reason (pass 2, #4): 0.8.0 keeps today's catch; the
loop is today's, 37 % wider for the slash and 95 % for the thrust. The window exists on level ground only: with the feet
0.3 to 1.6 m apart (a player on a top or on a stair, the guard below) the slash, the thrust and the guard all reach
1.6 m, so there is none (revision 4).

**An archer who sprints, 0.9.0.** Free sprint (Q63) leaves one loop: the archer backs away at 1.6 m/s while he draws
(0.6 s), looses, and sprints off; the guard arrives at 1.0 m and winds up, but from his wind-up to contact (0.75 s) the
sprinting archer gets out of reach (1.48 m at contact for an archer who starts the draw as the guard, 1.0 m away, starts
his wind-up). Drawing from a sprint whenever the gap is 2.15 m or more, the guard never comes within 1.0 m and the gap
is back after 1.38 s: about one arrow every 1.4 s, at 0 HP and no stamina (the bow drains stamina only when held past its fatigue onset); three body hits drop an alert guard (section 8). Each hit is a
shout. N1 (finding 8) recomputed it: back to a gap of 2.15 m after 1.371 s, the guard never nearer than 1.01 m. With the
draw power rule of section 8 an archer may loose at 0.45 s of draw, which shortens the loop to 1.03 s (nearest 1.34 m).
Each arrow of the loop carries the fight 5.2 m (3.9 m at 0.45 s) across the floor, so three body hits need 12 to 16 m of
open floor, and each hit is a shout that calls the guards within 15 m. N1 keeps it as a known limit and adds no rule:
it is a fight against one guard, which may be won, and closing it needs a sprint that costs stamina, which Q63 rules
out. Decided GO in [Q77](../../questions.md) (2026-12-26, on the owner's word to answer open questions; record,
section 9, drafted question B): a known limit, no new rule.

**A skilled player against one alert guard, 0.9.0.** On foot, not crouched, he steps back to 1.3 m in each wind-up and cuts so that the blow
lands at the guard's contact (a slash pressed 0.195 s before it, a thrust 0.51 s before it). After each wound the guard
staggers to 1.8 m and, wounded (×0.75, section 8), walks back to 1.0 m in 0.76 s, then pauses and winds up again.
Gerald (militia): two cuts, 3.7 s (3.3 to 4.1). A sentry or patrol in mail: two thrusts, 3.7 s (3.3 to 4.1), or three
slashes, 6.1 s (5.5 to 6.7). Before N1 the walk back ignored the slowing (0.57 s), which gave 3.5 s and 5.7 s. N1
computed these figures with the slash contact that V4 had planned (0.2175 s, pressed 0.22 s before the guard's
contact); 0.9.0 keeps 0.195 s (Q75). Recomputed at the merge into `rc/v0.10.0` (2026-12-26): the cut is timed to land
at the guard's contact, so only the press moves, 0.0225 s later; each cycle is P + W + S, then 0.25 + 0.76 + P + W + S
(2.36 s), and the times stay.
Each cut is a shout that calls guards within 15 m, and each stand-off begins with an alarm shout (as built, only the
first of a guard who has not shouted in this hunt, D21).

**Duels by number and tier (N1, 0.9.0 rules with the changes of N1).** A step-by-step model of the rules on a flat
floor (record, section 4): the guards come at the player from the front, walk to their places of 6.3 and wind up only
there; each draws his pause from 0.4 to 0.8 s; one token for one or two guards and two from three on. The player
answers each wind-up after 0.05 s for the pose to show, his reaction time and 0.05 s of input and frame delay, plus
0.15 s for a guard more than 45° off his view, and 0.15 s more when the answer falls within 0.3 s of his last. Reaction
times: skilled 0.22 s, average 0.28 s, novice 0.38 s (spread 0.03, 0.05, 0.08 s). "Blocks" raises the block 0.35 s
into each wind-up and cuts in the recovery when no other guard winds up; "steps back" steps to 1.3 m and cuts in the
recovery (a thrust against a lone guard in mail). 150 duels each; the share won, then in brackets the share won without
a hit, and the share dead.

| Guards (militia / mail) | Stands still | Blocks: skilled, average, novice | Steps back: skilled, average, novice |
|---|---|---|---|
| one, militia | dead at 3.5 s (table above) | won 100 (100) %, 100 (100) %, 100 (83) % | won 100 (100) %, 100 (100) %, 78 (54) %, dead 22 % |
| one, mail | dead at 3.5 s | won 100 (100) %, 100 (100) %, 100 (83) % | won 100 (100) %, 100 (100) %, 77 (54) %, dead 23 % |
| two, militia | dead at 2.1 s | dead, at about 5.6 s | won 75 (70) %, 12 (3) %, 1 (0) % |
| two, mail | dead at 2.1 s | dead, at about 5.6 s | won 67 (65) %, 2 (0) %, 0 % |
| three, militia or mail | dead at 1.65 s | dead, at about 3.8 s | dead, every one of them, at about 1.6 to 2.0 s |

So one guard is a fight an average player wins without a hit (a novice should block), two are a fight only a skilled
player should take, and he loses about one in three, and three are death; running stays open (section 9). Without the
places of 6.3 (every guard in front, as in a corridor with room behind the player), an average player who steps back
beats two guards in every duel (98 % without a hit) and three in 56 %, a skilled one three in 99 %; that is the known
limit of section 15. Without the second token, a skilled player beats three guards on their places in 79 % (militia)
and 69 % (mail). Without the delay for a second answer the two-guard figures do not change (first model run).

The duel model took the slash contact at 0.2175 s, as V4 had planned; 0.9.0 keeps 0.195 s (Q75). The shares above are
not rerun: the model's scripts were not kept (record, section 15). In the model a player cuts a guard 0.2 s after that
guard's contact, deep in his 0.8 s recovery, so the earlier contact lands each cut 0.0225 s sooner in the same recovery,
while the blow still ends 0.52 s after the press. The shares are expected to move by less than the spread of 150 duels
(not verified). Study S2 of 0.11.0 rebuilt the model as `scripts/duel_model.py` and ran it with 0.195 s
([record](../reviews/v0.11.0-duel-model.md), section 6; run again on 2026-12-29 after F2's anchor fix and F5): two rows
move, by at most 2 points per cell, and no verdict of C1 or C2 changes. The rebuilt model gives a skilled player who
steps back 92 % (militia) and 84 % (mail) against two guards, not 75 % and 67 % (Q93). Against three guards on their
places he now wins at most 5 % of 150 duels at 0.195 s (3 % of 600), not none; no average or novice player wins.

**The wall case (Q79, D15; measured in the game in F2 of 0.11.0).** A still, lit thief stands with his back 0.3 m from
a wall 6 m wide; two or three swordsmen come at him from 2 m in front, five fights each with seeded pauses, steps of
1/60 s (`guards::tests::with_his_back_to_a_wall_two_and_three_guards_strike_from_his_sides`). No place lies in the
wall: every wind-up comes from his front half, the places move to his sides. Two guards: 10 wind-ups, 5 of them from
more than 45° off his front (so heard by the grunt, 6.3), dead after 2.40 to 2.55 s from the start (review of F2;
F2 measured 2.38 to 2.55 s). Three guards:
15 wind-ups, 10 from more than 45°, dead after 1.93 to 2.05 s. These times include the walk in from 2 m, so they are
longer than the table above, which starts in reach. The shares of a fighting player (blocks, steps back) were not
measured in F2: it has no parry, flinch, stagger or block (F3, F5), and a player with his back to the wall cannot step
back. Measured in F5 with the duel model (`scripts/duel_model.py wall`; the model's wall has no end, and its still player dies
about 0.25 s later than the game above): an average player against militia, contact 0.195 s, won % (without a hit %),
in the open and with his back to the wall. Stepping back: one guard 100 (100) and 0; two 12 (5) and 0; three 0 and 0.
Blocking: one 100 (100) in both; two and three 0 in both. Both (he steps back while the step can dodge and the wall
leaves room, else he blocks): one 100 (100) in both; two 39 (28) and 20 (1); three 0.5 (0.3) and 0. Three guards beat
an average player who steps back and blocks, in the open and at the wall, so no owner question arises (plan v0.11.0,
checklist row 8). [Record](../reviews/v0.11.0-fight.md), section F5.

**Point-blank archer (N1).** An alert guard runs at an archer who stands and draws: the drawn bow makes him run
(3.8 m/s, 2.85 m/s wounded) and cuts his pause to 0, so his blow lands 0.75 s after he arrives at 1.0 m. Arrows do not
stop a wind-up, and a wound in it staggers him only after his contact (6.3). Each body hit is two points; the third
drops him. Loosed at 0.75 of a draw (0.45 s, the least that wounds him under the draw power rule of section 8), the
arrows leave every 0.8 s: from 1.2 m or nearer the archer takes two blows and dies, from 1.3 to 4.2 m one, from 4.3 m
none. At full draw (every 0.95 s): two blows from under 2.5 m, one from 2.5 to 5.2 m, none from 5.3 m. Without the rule,
arrows at the least power (0.12 s of draw, every 0.47 s) dropped him at 1.06 s whatever the range, after one blow from
1.0 m and before his first from 4 m.

**Hiding in the dark (N1).** Visibility is the light at the chest × 0.6 crouched × 0.75 still (1.0 moving, 1.35
running) × 0.88 for the thief's dark wool; a guard's sighting strength is 2 × visibility × (1 − distance / 18 m), and his
suspicion grows by 1.2 × that per second (`stealth::player_visibility`, `ai::sees_player`). A calm guard who stares at
the player turns suspicious at 0.3 and investigates at 0.6 (about half the times below); then he walks to him at 1.4 m/s
and bumps him; he pursues 1.43 s after the bump (section 5, `a_guard_who_bumps_a_hidden_player_notices_him`). Where
the strength is 0.2 or more, an alert (suspicion 1.0) and the reaction time of 0.6 s can start a pursuit by sight before
the bump (marked "p"). Seconds until the bump or, if earlier, that pursuit, for a player who stays where he is, at 1 m
and at 8 m:

| Light at the player | Crouched, still | Crouched, moving | Standing, walking |
|---|---|---|---|
| Dark (0.03) | 22.6 s at 1 m, 43.2 s at 8 m | 17.0 s, 33.7 s | 10.3 s, 22.3 s |
| Dark with a nocked fire arrow (0.15) | 4.7 s, 12.9 s | 3.6 s, 11.0 s | 2.3 s, 6.0 s p |
| Moonlit open ground (0.25) | 3.0 s, 9.8 s | 2.3 s, 6.0 s p | 1.5 s, 3.9 s p |
| A candle's light (0.55) | 1.5 s, 3.9 s p | 1.2 s, 3.1 s p | 0.8 s, 2.1 s p |

In the dark a player who does not move is safe for over 20 s at arm's length, and the guard's walk over warns him: a
player can slip away while the guard walks over (not computed), so hiding stays the best way. Before N1 the table gave
the time to an alert at a fixed distance (37 s and 63 s) and ignored the walk and the bump. A guard already in pursuit or
in a fight keeps the player while he stands in his view cone with a free line, however dark (6.3, "Sight in a fight").

Inputs of every figure here: time step 1 ms for the still-player tables of revision 2, 0.1 ms for the figures
recomputed in revision 3; the player's ground acceleration 30 m/s², reaction time 0.25 s; draw
0.6 s; the guard's run 3.8 m/s and his follow 1.4 m/s; stamina regained at 0.25 × cap per second with the caps of
`health.rs` ([review record](../reviews/v0.8.0-combat-design.md), sections 3 and 7).

Test: `ai::fight::tests::the_time_to_beat_a_still_player_matches_the_design_table` (built in F1a of 0.11.0) runs the
fight rules of `rr_core` with a still player at 10, 30 and 144 frames per second and checks the time of death against
the still-player table for one, two and three guards. Test: `rr_core::block::tests::timed_blocks_against_one_guard_run_out`
(built in F5) checks the counts of the blocking line: held all along, two blocks and a break; at leads of 0.16, 0.45
and 0.6 s, six, four and three blocks.

## 13. Tests per acceptance item

A name with a `tests::` path exists today; a name with its module in brackets is new (or comes from a branch). Every
test of the rows marked 0.11.0 exists since 0.11.0; those of WISH-066 are still to be written (0.12.0).

| Wish, item | Test (crate, module) | Release |
|---|---|---|
| 068 (F1a): the blow's phases and times, the same at 10, 30 and 144 fps; one token for all guards (two from three guards since F2); the hit within reach, ±60° and a free line; damage by weapon; one shout per hunt; the ways out of a fight; a version 6 save goes on as without the load | `ai::fight::tests::guard_attack_phases_have_their_set_times`, `ai::fight::tests::guard_attack_phases_hold_at_10_30_and_144_fps`, `ai::fight::tests::slash_spam_never_cancels_a_wind_up`, `ai::fight::tests::a_strike_lands_only_within_1_25_m_and_60_degrees`, `ai::fight::tests::a_guard_walks_up_to_a_still_player_with_his_weapon_up`, `ai::fight::tests::a_paused_game_holds_a_guard_blow`, `ai::fight::tests::two_guard_sword_hits_kill_a_healthy_player`, `ai::fight::tests::three_practice_sword_hits_drop_a_healthy_player`, `ai::fight::tests::a_guard_who_starts_a_fight_calls_for_help`, `ai::fight::tests::a_guard_shouts_once_per_hunt`, `ai::fight::tests::a_player_beyond_2_5_m_is_pursued`, `ai::fight::tests::a_player_out_of_reach_for_a_second_is_approached_again`, `ai::fight::tests::a_dropped_guard_ends_his_fight_and_frees_the_token`, `ai::fight::tests::a_blow_under_way_keeps_the_token`, `ai::fight::tests::the_time_to_beat_a_still_player_matches_the_design_table`; `guards::tests::role_and_job_give_the_tier_weapon_and_damage_of_the_table`, `guards::tests::stepping_back_during_the_wind_up_avoids_the_blow`, `guards::tests::a_blow_through_a_wall_misses`, `guards::tests::a_blow_writes_its_wind_up_strike_and_hit_events_once`, `guards::tests::the_weapon_is_in_hand_through_the_blow_and_its_damage_lands_at_contact` (the raised arm's test until F3); `save::tests::a_version_5_save_loads_with_no_fight_under_way`, `savegame::tests::a_quicksave_in_the_middle_of_a_fight_goes_on_as_without_the_load`, `savegame::tests::a_loaded_token_holder_who_no_longer_fights_frees_the_token`, `savegame::tests::a_load_that_does_not_hold_a_fighting_guard_ends_his_fight` | 0.11.0, built (F1a) |
| 068 (F1b): the approach follows a backing player and runs at a drawn bow within 4 m, which also cuts the pause; the stand-off holds 1.0 m, a wounded guard too; the wind-up and the strike step after him at 1.4 m/s, a wounded guard too, and turn at most 1.5 rad/s; the player counts as seen for 2 s in a fight, only while he is in play, and the search starts where he was last seen; braced in a fight; a version 6 save in the middle of the 2 s goes on as without the load | `ai::fight::tests::a_backpedalling_player_is_reached_within_2_s`, `ai::fight::tests::a_guard_in_stand_off_holds_a_metre_from_a_backing_player`, `ai::fight::tests::a_drawn_bow_within_4_m_cuts_the_pause`, `ai::fight::tests::a_backpedalling_archer_is_hit`, `ai::fight::tests::a_crouched_player_backing_from_the_stand_off_is_hit`, `ai::fight::tests::a_fighting_guard_refuses_the_blackjack_from_behind`, `ai::fight::tests::a_player_who_circles_a_guard_stays_seen_for_two_seconds`, `ai::fight::tests::a_fight_without_sight_for_2_s_becomes_a_search`, `ai::fight::tests::a_wounded_guard_in_stand_off_holds_a_metre_from_a_backing_player`, `ai::fight::tests::a_search_after_the_2_s_starts_where_he_last_saw_the_player`; `guards::tests::no_guard_winds_up_over_a_dead_player`, `guards::tests::a_winding_up_guard_turns_at_most_1_5_rad_per_s`, `guards::tests::a_player_who_sprints_round_the_wind_up_is_not_hit`, `guards::tests::a_blow_through_a_wall_misses`; `equipment::tests::a_backpedalling_archer_is_hit_in_the_game`; `savegame::tests::a_quicksave_in_the_middle_of_the_sight_memory_goes_on_as_without_the_load` | 0.11.0, built (F1b) |
| 068 (F2): one token for one or two guards, two from three on, the second wind-up 0.3 s behind the first; places round the player, moved to his sides by a wall behind him, chosen from the cells of the guard's floor that reach the player; a wind-up only within 0.3 m of the place; a guard who sees a fight joins it; a version 6 save with two tokens held, or in the middle of the 1.0 s out of reach, goes on as without the load | `ai::fight::tests::two_guards_share_one_token`, `ai::fight::tests::the_token_passes_at_the_end_of_a_strike`, `ai::fight::tests::the_token_is_free_when_its_holder_falls`, `ai::fight::tests::equal_waits_give_the_token_to_the_lower_id`, `ai::fight::tests::a_third_guard_brings_a_second_token_0_3_s_behind_the_first`, `ai::fight::tests::a_guard_who_cannot_reach_his_place_leaves_the_token_free`, `ai::fight::tests::a_second_guard_takes_the_place_opposite_the_first`, `ai::fight::tests::a_third_guard_splits_the_widest_gap`, `ai::fight::tests::a_guard_walks_round_the_player_to_his_place`, `ai::fight::tests::the_time_to_beat_a_still_player_matches_the_design_table`; `guards::tests::the_floor_query_finds_the_cells_from_which_the_player_is_within_reach`, `guards::tests::a_wall_behind_the_player_moves_the_places_to_his_sides`, `guards::tests::a_guard_on_the_grid_reaches_his_place_within_0_3_m`, `guards::tests::a_guard_who_sees_a_fight_joins_it`, `guards::tests::with_his_back_to_a_wall_two_and_three_guards_strike_from_his_sides`; `savegame::tests::a_quicksave_with_two_tokens_held_loads_back_equal`, `savegame::tests::a_quicksave_in_the_middle_of_the_second_out_of_reach_goes_on_as_without_the_load`; review of F2: `ai::fight::tests::the_anchor_given_keeps_his_bearing`, `guards::tests::two_guards_in_a_corridor_strike_a_still_thief_from_the_front`, `guards::tests::three_guards_at_a_doorway_use_the_second_token_when_two_reach_him`, `guards::tests::three_guards_from_one_side_in_the_open_all_strike`, `guards::tests::a_guard_held_behind_a_colleague_does_not_stop_the_others`, `guards::tests::a_guard_boxed_in_by_colleagues_strikes_from_where_he_stands`, `guards::tests::places_lie_only_where_a_guard_can_walk_round_the_thief`, `guards::tests::whenever_a_guard_reaches_the_thief_one_who_reaches_him_has_no_place`, `guards::tests::the_free_line_is_asked_only_until_a_place_is_found` | 0.11.0, built (F2) |
| 057: 0.6 m apart (±0.005 m); stand-off about 1.0 m; walk-in stops at 0.6 m; another floor does not block; a patrol post under the player does not stall; a crouched player one step below is caught | the tests of the section 5 table, one per row; the guard tests add a ±0.005 m check to each 0.6 m figure | 0.8.0 |
| 057: on level ground a blow at 1.25 m, standing and crouched, not at 1.4 m | `a_guard_strikes_at_1_25_m_standing_and_crouched_but_not_at_1_4_m` (`body`) (new) | 0.8.0 |
| 057 (pass 1): a player on a 1.5 m crate is caught; a hidden player who is bumped is noticed; two patrols pass in a 1.0 m door | `a_player_on_a_1_5_m_crate_is_caught` (`body`), `a_guard_who_bumps_a_hidden_player_notices_him` (`ai`), `two_patrols_meeting_in_a_one_metre_door_both_pass` (`guards`) | 0.8.0 |
| 057 (pass 2, rev. 4): from 0.3 to 1.6 m of height the slash, the thrust and the guard reach 1.6 m (1.60 m reached, 1.61 m not) and the cosh 1.5 m; at 0.29 m each weapon keeps its own reach; a guard at the foot of a stair reaches up it, and a climbing guard on a 45° stair stops at 1.0 m and reaches; a searching guard who bumps a hidden player pursues him; no bump through a wall; a sentry in a passage does not hold a patrol for ever | `in_the_height_band_slash_thrust_and_guard_reach_1_6_m`, `at_0_29_m_of_height_each_weapon_keeps_its_reach`, `the_cosh_reaches_1_5_m_at_every_height`, `a_player_on_the_hall_crates_and_the_guard_below_reach_alike`, `a_player_on_a_table_and_the_guard_beside_it_reach_alike` (both with K1), `on_a_45_degree_stair_a_climbing_guard_stops_at_1_0_m_and_reaches` (`body`), `on_a_stair_the_thrust_reaches_1_6_m` (`equipment`), `a_guard_at_the_foot_of_a_stair_strikes_up_to_1_6_m_away_and_1_6_m_up` (`guards`), `a_searching_guard_who_bumps_a_hidden_player_pursues_him`, `a_bump_is_not_felt_through_a_wall` (`ai`), `a_guard_does_not_wait_for_ever_in_a_one_metre_passage` (`guards`) | 0.8.0 (the player's half with K1, 0.9.0) |
| 057 (pass 3): a guard behind a walking guard in a passage follows him; a pursuer does not give way to a patrol; a guard who gives way goes on after 3 s at most; a bumped guard standing still does not see a player who walks away; a sprint jump does not pass a standing guard and changes no reach; a player who drops beside a guard near a crate ends on the free side | `a_guard_behind_a_walking_guard_in_a_passage_follows_him`, `a_pursuing_guard_does_not_give_way_to_a_patrol`, `a_guard_who_gives_way_goes_on_after_3_s_at_most` (`guards`), `a_bumped_guard_standing_still_does_not_see_a_player_who_walks_away` (`ai`), `a_sprint_jump_does_not_pass_through_a_standing_guard` (`player`), `a_jump_does_not_change_the_reach` (`body`), `a_player_who_drops_onto_a_guard_0_4_m_from_a_crate_ends_on_the_free_side` (`player`) | 0.8.0 |
| 057: the autoplay still passes | `autoplay_completes_the_tutorial_headless`, `tests/autoplay_missions.rs` | 0.8.0 |
| 067: reach from the tip at contact, within 5 cm, on level ground (feet less than 0.3 m apart); the hit stop holds the pose, not the rules | `reach_and_tip_agree_within_5_cm` (`viewmodel::swing`), `the_hit_stop_holds_the_pose_but_not_the_rules` (`viewmodel::blow`) | 0.9.0 |
| 067: the first guard in the arc takes the hit at 30, 60, 144 fps, when the blade passes him; one blow hits one target (a thrust the nearer of two guards; a sweep passes a dummy while a guard stands in the arc); never through a wall; never an unconscious, dead or carried guard | `the_first_guard_in_the_arc_takes_the_hit_at_30_60_and_144_fps`, `a_slash_lands_when_the_blade_passes_the_targets_bearing`, `a_thrust_between_two_guards_hits_the_nearer`, `a_sweep_passes_a_dummy_while_a_guard_stands_in_the_arc`, `a_blow_through_a_wall_misses`, `unconscious_dead_and_carried_guards_are_never_in_the_arc`, `a_sleeper_in_bed_is_in_the_arc` (`equipment`) | 0.9.0 |
| 067 (Q72): a blow that crosses a body hits it, by at most 30° beyond the arc; a body over an edge of a slash is met while the blade stands there, not while it waits wound up; a thrust or a cosh takes the body under the crosshair before one on the rim; a flick of more than half a circle in one frame keeps its way | `a_blow_that_crosses_a_body_hits_it`, `a_body_over_an_edge_is_met_while_the_blade_stands_there`, `a_thrust_or_a_cosh_takes_the_body_under_the_crosshair_before_one_on_the_rim` (`arc`), `a_blow_that_crosses_a_body_hits_it`, `a_cut_held_wound_up_meets_nobody_until_it_is_let_go`, `a_flick_of_more_than_half_a_circle_in_one_frame_turns_the_way_the_mouse_went` (`equipment`) | 0.9.0 |
| 067: a hit sound and a flinch or today's fall | `a_sword_hit_plays_the_blade_hit_once`, `a_wound_plays_a_flinch_of_a_quarter_second` | 0.9.0 |
| 067: the tutorial cosh route passes (the yard stop 0.2 m closer, Q61); the cosh lands behind a walking patrol from the press distances of 4.2 | `autoplay_completes_the_tutorial_headless`, `a_crouched_player_following_a_walking_patrol_coshes_him`, `the_cosh_behind_a_walking_patrol_lands_from_the_press_distances_of_the_table` (`equipment`) | 0.9.0 |
| 068: the design is red-teamed | record `docs/reviews/v0.8.0-combat-design.md` (passes 1 to 3 worked in; revision 4 sets the height rule; revision 5 settles the 0.8.0 rules) | 0.8.0 |
| 068: wind-up, strike, recovery with set times | `ai::fight::tests::guard_attack_phases_have_their_set_times`, `ai::fight::tests::guard_attack_phases_hold_at_10_30_and_144_fps`, `ai::fight::tests::slash_spam_never_cancels_a_wind_up` | 0.11.0, built (F1a) |
| 068: a blow avoided by stepping back | `guards::tests::stepping_back_during_the_wind_up_avoids_the_blow`; `ai::fight::tests::a_backpedalling_player_is_reached_within_2_s`, `ai::fight::tests::a_backpedalling_archer_is_hit`, `ai::fight::tests::a_crouched_player_backing_from_the_stand_off_is_hit`, `ai::fight::tests::a_guard_in_stand_off_holds_a_metre_from_a_backing_player` | 0.11.0, built (F1a, F1b) |
| 068: one wound per blow of his; no knockout in a fight | `ai::fight::openings::tests::a_guard_takes_one_melee_wound_per_blow`, `ai::fight::openings::tests::a_cut_into_the_stagger_is_parried`, `ai::fight::tests::a_fighting_guard_refuses_the_blackjack_from_behind` | 0.11.0, built (F1b, F3) |
| 068: a blow blocked during the wind-up | `vitals::block::tests::a_block_raised_during_the_wind_up_stops_the_blow`, `rr_core::block::tests::timed_blocks_against_one_guard_run_out` | 0.11.0, built (F5) |
| 068: a fight makes noise that guards hear | `guards::tests::a_clash_is_heard_by_a_guard_in_the_next_room` | 0.11.0, built (F3) |
| 068 (N1): two guards share one token and a third brings a second, 0.3 s behind the first; places round the player, moved to his sides by a wall behind him; a block pressed during a blow rises when it ends; keep away when no cell of the guard's floor reaches the player, and a player at the edge of a top is reached again | `ai::fight::tests::two_guards_share_one_token`, `ai::fight::tests::a_third_guard_brings_a_second_token_0_3_s_behind_the_first`, `ai::fight::tests::a_second_guard_takes_the_place_opposite_the_first`, `ai::fight::tests::a_third_guard_splits_the_widest_gap`, `guards::tests::a_wall_behind_the_player_moves_the_places_to_his_sides`, `rr_core::block::tests::a_block_pressed_during_a_blow_rises_when_it_ends`, `vitals::block::tests::a_block_pressed_during_a_blow_rises_when_it_ends`, `guards::keep_away::tests::a_guard_keeps_away_when_no_cell_of_his_floor_reaches_the_player`, `guards::keep_away::tests::a_player_at_the_edge_of_a_top_is_reached_again` | 0.11.0, built (F2, F5, F6) |
| 068 (F6, D10): every servant in pursuit and a guard with no cell of his floor in reach for 1.0 s keep away, call once per hunt and back out of sight; the floor query reaches the edges of the tops but not their middles; the ways out of D10 (a search centred at his point, keep away again without running in, back to the fight, the clock of 20 s, the give-up mark); one alarm for a player who stays on a top for 60 s or steps in and out at its edge; the yard's retry after the spoiled sneak; a quicksave in each timer goes on as without the load | `a_servant_in_pursuit_never_takes_the_token_and_keeps_away`, `an_armed_guard_keeps_away_after_a_second_without_a_cell`, `a_fight_under_way_goes_on_while_he_counts_and_a_blow_begun_ends_before_he_keeps_away`, `a_guard_keeping_away_who_loses_the_player_searches_and_goes_back_to_his_round`, `a_search_from_keep_away_is_centred_at_the_hiding_place`, `a_guard_who_cannot_fight_you_and_finds_you_in_his_search_keeps_away_again_without_running_in`, `keep_away_gives_up_20_s_after_it_first_began_in_a_hunt`, `a_guard_who_fights_when_the_clock_runs_out_fights_on_and_gives_up_when_he_would_keep_away`, `a_search_from_keep_away_that_ends_early_sets_the_give_up_mark`, `the_give_up_mark_counts_only_on_his_round_out_of_sight`, `a_call_a_wound_or_a_body_clears_the_give_up_mark`, `a_guard_who_gave_up_starts_a_new_hunt_when_he_can_fight_you`, `a_player_at_the_edge_of_a_top_who_steps_in_and_out_raises_one_alarm`, `a_player_in_view_on_a_top_for_60_s_raises_one_alarm_when_the_clock_runs_out`, `a_player_in_view_on_a_top_for_60_s_raises_one_alarm_when_the_search_ends_early` (`ai::keep_away`), `a_save_in_the_middle_of_keep_away_round_trips` (`save`); `a_guard_below_a_ledge_calls_and_backs_out_of_sight`, `a_guard_keeps_away_when_no_cell_of_his_floor_reaches_the_player`, `a_player_at_the_edge_of_a_top_is_reached_again`, `the_floor_query_reaches_the_edges_of_the_tops_but_not_their_middles`, `the_floor_query_runs_only_for_armed_guards_who_hunt_or_hold_the_mark`, `the_hiding_place_is_the_nearest_cell_the_player_cannot_see_and_not_towards_him`, `a_quicksave_in_the_middle_of_keep_away_goes_on_as_without_the_load` (`guards::keep_away`), `the_sneak_retry_finds_gerald_on_his_round_after_he_kept_away` (`tutorial`), `the_harp_comes_back_after_a_guard_kept_away` (`audio::music`) | 0.11.0, built (F6) |
| 072: a head hit kills an unaware guard; a body hit wounds and alerts | `a_head_hit_kills_an_unaware_guard` (`ai`), `a_body_hit_wounds_and_alerts_an_unaware_guard` | 0.10.0 |
| 072: an alert guard survives two body hits and falls to the third | `an_alert_guard_survives_two_body_hits_and_falls_to_the_third` (`ai`) | 0.10.0 |
| 072 (N1, D4): mail turns a slash and not a thrust; a thrust and a slash on a guard without mail give 3; each guard has the tier of his role | `mail_turns_a_slash_but_not_a_thrust` (`ai`), `a_slash_on_mail_gives_two_points_and_a_thrust_three`, `a_thrust_and_a_slash_wound_alike` (`equipment`), `each_guard_gets_the_tier_of_his_role` (`guards`) | 0.10.0 |
| 072: a head hit at three quarters of a draw kills an alert guard, a quicker one glances off; a body hit wounds an unaware guard; head before body in one step | `a_head_hit_at_three_quarters_draw_kills_an_alert_guard`, `a_quick_head_shot_glances_off_an_alert_guard` (`ai`), `a_broadhead_in_the_body_wounds_an_unaware_guard`, `an_arrow_that_meets_body_and_head_in_one_step_takes_the_head` (`arrows`) | 0.10.0 |
| 072: a wounded guard moves slower | `a_wounded_guard_moves_slower` (`ai`), `a_wounded_guard_gives_way_at_three_quarters_pace` (`guards`) | 0.10.0 |
| 072 (Q62, Q78): a sword from the front wounds a guard who sees the player; a blade in the back kills a guard who is not hunting, also a bumped one; a hunting guard cut from behind takes points | `a_sword_from_the_front_wounds_an_investigating_guard`, `a_blade_in_the_back_kills_a_bumped_guard_who_is_not_hunting`, `a_hunting_guard_cut_from_behind_takes_points` (`equipment`) | 0.10.0 |
| 072 (Q62, Q83): faint sight in the dark counts; the sight of the last fixed tick is read, also after a load; a guard who is down sees nothing; a quicksave while a guard sees the player loads back | `a_sword_from_the_front_wounds_a_guard_who_sees_the_player_faintly_in_the_dark`, `the_first_blow_after_a_load_reads_the_last_fixed_tick`, `a_guard_who_is_down_sees_nothing_on_his_next_tick` (`equipment`), `a_quicksave_while_a_guard_sees_the_player_loads_back` (`savegame`) | 0.10.0 |
| 072 (Q83): a sleeper dies from a blade from any side unless he has bumped into the player; woken, he is only wounded | `a_sleeper_who_is_not_bumped_counts_as_unaware` (`ai`), `a_real_sleeper_dies_from_a_cut_in_bed_and_is_only_wounded_once_awake` (`equipment`) | 0.10.0 |
| 072 (A2): the rules of the two rows above, in the core | `a_quick_shot_glances_off_an_investigating_guard_who_sees_the_player`, `a_blade_kills_only_a_guard_who_is_not_hunting_and_does_not_see_it_coming` (`ai`) | 0.10.0 |
| 072 (D9): a sword wound has lines of its own; an arrow keeps the old ones; a pending line survives a save | `a_sword_wound_gets_a_line_of_its_own`, `an_arrow_wound_keeps_the_stick_lines` (`ai`), `a_save_with_a_sword_bark_pending_round_trips`, `a_version_4_save_with_a_hurt_bark_pending_loads` (`save`) | 0.10.0 |
| Q63, Q81: a drawn bow caps every speed of the player at 1.6 m/s, sprint and ladder included; a slower player stays slower; nobody runs with the cap set; no draw starts in the air | `equipment::tests::a_drawn_bow_slows_the_player_to_crouch_speed`, `equipment::tests::a_wounded_guard_closes_to_fight_range_on_a_player_who_backs_away_with_a_drawn_bow`, `equipment::tests::a_draw_waits_for_the_ground_or_a_ladder`, `equipment::tests::a_press_in_the_air_draws_once_he_stands`, `equipment::tests::nobody_runs_with_a_drawn_bow`, `player::tests::phases_and_speed_scaling`, `player::motor::tests::a_speed_cap_holds_at_once_where_the_body_has_a_hold`, `player::motor::tests::a_speed_cap_holds_the_whole_speed_on_a_ladder_and_its_kick` | 0.10.0, built (B1 and its review fixes) |
| Q84: the cap holds for `RENOCK` after a shot, with the bow in hand or put away; a wounded guard catches an archer who kites him | `equipment::tests::the_cap_holds_while_the_next_arrow_is_nocked`, `equipment::tests::a_wounded_guard_closes_to_fight_range_on_an_archer_who_kites_him` | 0.10.0, built (review fixes of B1) |
| 072: an arrow from the north turns the guard north | `arrows::tests::an_arrow_from_the_north_turns_the_guard_north` | 0.10.0, built (B2) |
| 072 (D8): an arrow wound that leaves the guard standing plays the flinch; a head kill and a glance play none; a load in the same frame drops it | `arrows::tests::an_arrow_wound_plays_a_flinch`, `flinch::tests::a_wound_and_a_load_in_the_same_frame_leave_no_flinch` | 0.10.0, built (B2 and the review fixes of B1) |
| 072 (N1): a broadhead or fire arrow below three quarters of a draw glances off a guard who is not unaware, in the game too, where the arrow carries its draw power and the game reads the guard's sighting strength; the head sphere scales with the guard's height; an arrow at the knees flies on; "behind" is a rule of the blade only | `ai::tests::an_arrow_below_three_quarters_draw_glances_off`, `ai::tests::behind_is_a_rule_of_the_blade_only` (`rr_core`), `arrows::tests::the_head_sphere_scales_with_the_guards_height`, `arrows::tests::an_arrow_at_the_knees_flies_on` (it passed before B2 and guards the scaling), `equipment::tests::a_quick_shot_glances_off_an_alert_guard_in_the_game`, `equipment::tests::a_quick_shot_glances_off_an_investigating_guard_in_the_game` | 0.10.0, built (the glance in `ai` with A1, the rest in B2) |
| 066: each direction its own fall; same seed, same fall; wall or table gives the slump | `each_hit_direction_gives_its_own_fall` (`falls`), `the_same_seed_gives_the_same_fall`, `a_wall_behind_gives_the_slump` | 0.12.0 (moved by plan v0.11.0, D1); to be written |
| 066: the body rests on the floor; carrying still works | `a_fallen_body_rests_on_the_floor` (`falls`), today's carry tests | 0.12.0 (moved by plan v0.11.0, D1); to be written |
| 073 (B3a, built): every collider has a material that keeps or drops; floor zone, covering and collider in that order; the drop point and the break | `every_collider_of_each_level_has_a_stuff`, `stuff_keeps_wood_earth_and_straw_and_drops_stone_and_metal`, `a_top_face_reads_the_floor_zone_and_a_side_its_covering`, `a_floor_zone_counts_only_at_its_floor`, `the_drop_point_lies_on_the_highest_box_below`, `an_arrow_in_a_railing_drops_at_its_foot`, `every_railing_face_has_a_drop_point` (`level::stuff`) | 0.10.0 |
| 073 (saves, built): a damaged or surplus record is dropped alone; what a save writes loads back | `a_stuck_arrow_far_away_or_not_a_number_is_dropped`, `a_stuck_arrow_in_a_guard_who_is_not_in_the_save_is_dropped`, `any_stuck_arrows_are_written_and_load_back_as_written` (`save`) | 0.10.0 |
| 073: wood keeps an arrow; stone drops it and breaks one in four (seeded by the level's name and the count of impacts, which a start and a load set to 0) | `arrows::tests::an_arrow_in_wood_stays`, `level::stuff::tests::an_arrow_on_stone_breaks_one_time_in_four`, `arrows::tests::one_dropped_arrow_in_four_breaks_by_the_count`, `arrows::tests::the_count_of_arrows_starts_at_0_at_a_mission_start_and_a_load` | 0.10.0, built (B3a and B3b) |
| 073: a picked-up arrow adds one, up to 20; at 20 it stays and a note says so; the arrow under the crosshair wins and the thing beside it stays usable; only broadheads and blunt arrows at rest are offered, in the world or in a guard who is down; shouldering a body pulls its arrows, and those that do not fit lie beside it | `interact::tests::a_picked_up_arrow_adds_one_up_to_the_limit` (in `interact`: the pickup is a game rule; `rr_core` `inventory` stops at 20 with its own tests), `interact::tests::the_arrow_under_the_crosshair_wins_and_the_door_beside_it_opens`, `interact::tests::an_arrow_in_a_chest_lid_leaves_the_chest_usable`, `interact::tests::only_arrows_that_stay_are_offered`, `interact::tests::an_arrow_in_a_standing_guard_stays_and_one_in_a_lying_guard_is_taken`, `interact::tests::shouldering_a_body_pulls_its_arrows`, `interact::tests::shouldering_a_body_with_room_takes_every_arrow`, `interact::tests::a_blunt_arrow_dropped_from_the_door_is_taken_like_a_broadhead`, `interact::tests::an_arrow_is_reached_as_far_as_other_things`, `interact::tests::the_arrow_under_the_crosshair_wins_over_loot_in_front_of_it`, `interact::tests::arrows_are_offered_by_name_and_a_shouldered_body_says_what_it_gave`, `interact::tests::an_arrow_that_does_not_fit_lies_beside_the_body_like_one_that_slipped_out`, `interact::tests::an_arrow_on_the_floor_above_is_not_taken_through_the_ceiling`, `interact::tests::a_press_is_done_before_a_save_or_load_of_the_same_frame` | 0.10.0, built (B4), in review |
| 073: an arrow in a guard falls with the body; save and load keep stuck arrows; at most 60 | `arrows::stay::tests::an_arrow_in_a_guard_falls_with_him`, `savegame::tests::stuck_arrows_survive_save_and_load`, `arrows::stay::tests::the_sixty_first_arrow_removes_the_oldest`, `arrows::stay::tests::sixty_stuck_arrows_stay_within_their_limits` | 0.10.0, built (B3b) |
| 073 (plan v0.10.0, pass 2): a dropped arrow lies on the floor of the shooter's side below the hit, without a noise; an arrow in a walking guard moves with him; a fire arrow that hits a guard is used up; opening a chest drops the arrows in its top | `level::stuff::tests::an_arrow_on_the_upstairs_outer_wall_drops_on_the_shooters_side`, `arrows::tests::a_dropped_arrow_makes_no_second_noise`, `arrows::stay::tests::an_arrow_in_a_walking_guard_moves_with_him`, `arrows::stay::tests::a_fire_arrow_that_hits_a_guard_is_used_up`, `chests::tests::opening_a_chest_drops_the_arrows_in_its_top` | 0.10.0, built (B3a and B3b) |
| 073 (B3a, the arrow side): a broadhead sticks where the material keeps and drops where it does not; a blunt arrow drops from every material and lies at a guard's feet; a broadhead that glances off lies at his feet unbroken; a fire arrow that drops burns on where it lies; at the level's edge with nothing below the arrow is gone; a box without a material keeps; the tie rule holds in flight | `arrows::tests::a_blunt_arrow_drops_from_wood`, `arrows::tests::a_glancing_arrow_drops_at_his_feet_unbroken`, `arrows::tests::a_fire_arrow_that_drops_from_stone_burns_where_it_lies`, `arrows::tests::an_arrow_at_the_edge_of_the_level_is_gone_at_once`, `arrows::tests::where_an_arrow_comes_to_rest`, `arrows::tests::the_material_at_the_hit_decides_and_a_box_without_one_keeps`, `arrows::tests::arrows_point_along_their_flight`, `arrows::tests::a_blunt_arrow_knocks_out_an_unaware_guard_with_a_loud_thud`, `arrows::tests::the_nearest_hit_wins` | 0.10.0, built |
| 073 (Q85): a fire arrow never breaks; a dropped arrow lies along the face it fell from, clear of the walls, and across a walled stair; a broken arrow snaps and throws splinters, at most two breaks at once; a load or a mission start takes the splinters away | `arrows::tests::a_fire_arrow_never_breaks_off_stone`, `arrows::tests::a_dropped_arrow_lies_along_the_wall_out_of_it`, `arrows::lying::tests::a_dropped_arrow_stays_out_of_the_wall_and_the_corner`, `arrows::lying::tests::an_arrow_too_long_for_its_room_lies_in_the_middle`, `arrows::lying::tests::a_dropped_arrow_lies_along_the_face_it_hit`, `arrows::lying::tests::an_arrow_dropped_on_walled_stairs_lies_across_its_step`, `arrows::lying::tests::an_end_more_than_a_little_above_what_is_under_it_turns_the_arrow`, `arrows::lying::tests::an_arrow_with_no_face_to_lie_across_keeps_its_line`, `arrows::lying::tests::a_step_of_just_sag_keeps_the_arrow_along_at_any_height`, `arrows::tests::a_broken_arrow_snaps_and_splinters`, `arrows::tests::only_a_broken_arrow_snaps`, `arrows::tests::at_most_two_breaks_show_their_splinters`, `arrows::splinters::tests::a_break_throws_four_to_six_splinters_off_the_face`, `arrows::splinters::tests::a_splinter_flies_lands_and_lies_still`, `arrows::splinters::tests::splinters_fly_past_a_stray_child_and_go_with_their_break`, `audio::synth::tests::an_arrow_snap_is_short_dry_and_bright`, `flow::tests::a_load_or_a_mission_start_takes_the_splinters_away` | 0.10.0, built (review fixes of B3a) |
| 073 (B3b): water, fire and poison arrows are used up; an arrow in a guard sits in the drawn part it follows and goes only with him; leaves and lids drop the arrows in them; a carried body keeps its arrows; a burning fire arrow is not saved; a new mission and a restart clear the arrows | `arrows::tests::a_poison_arrow_is_used_up_at_impact`, `arrows::tests::a_fire_arrow_is_used_up_when_it_burns_out_or_is_put_out`, `arrows::stay::tests::an_arrow_in_a_guard_sits_in_the_part_it_follows`, `arrows::stay::tests::every_axis_lies_in_its_drawn_part_and_no_two_meet`, `arrows::stay::tests::an_arrow_goes_with_its_guard_and_only_with_him`, `arrows::stay::tests::an_arrow_in_a_carried_body_goes_with_it_and_stays_when_it_is_put_down`, `arrows::stay::tests::a_new_mission_and_a_restart_clear_the_arrows_that_stay`, `link_doors::tests::arrows_stuck_in_a_link_door_go_with_its_leaves`, `link_doors::tests::a_guard_with_arrows_beside_an_opening_link_door_keeps_them`, `flow::tests::an_arrow_in_a_key_door_drops_when_it_opens`, `interact::tests::an_arrow_in_a_yard_door_drops_when_it_swings`, `interact::tests::an_arrow_in_the_open_box_of_a_yard_door_drops_when_it_closes_or_turns_back`, `interact::tests::an_arrow_that_meets_a_yard_door_in_the_tick_it_starts_to_swing_does_not_hang_in_the_doorway`, `savegame::tests::a_burning_fire_arrow_is_not_saved`, `arrows::stay::tests::records_list_an_arrow_without_a_number_last_and_skip_a_holder_that_is_no_guard`, `arrows::stay::tests::a_record_held_by_a_guard_not_in_this_level_is_left_out` | 0.10.0, built (B3b and its review fixes) |
| 073 (Q86): an arrow that a guard who is down would draw below his floor slips out and lies beside him | `arrows::stay::slip::tests::an_arrow_in_his_back_slips_out_as_he_falls_and_one_in_his_front_or_side_stays`, `arrows::stay::slip::tests::on_an_upper_floor_it_lies_on_that_floor`, `arrows::stay::slip::tests::a_body_put_down_lets_the_arrow_slip_out_in_that_frame`, `arrows::stay::slip::tests::after_a_load_the_arrow_slips_out_as_he_falls_or_lies_where_it_lay`, `arrows::stay::slip::tests::a_lying_guard_keeps_an_arrow_above_the_floor_and_lets_one_below_it_slip_out_at_once` | 0.10.0, built (review fixes of B3b) |

## 14. Saves and releases

- 0.11.0 raises `SAVE_VERSION` to 6 (plan v0.11.0, D13; built in F1a). Saved: each guard's `fight` (phase, time in it,
  pause, time out of reach, time unseen, and since F3 his `hurt`: the flinch left, the stagger owed after his contact
  and the lock of one wound per blow; all times in microseconds), `shouted` (he has shouted in this hunt, D21) and, since
  F6, `away` (keep away: the keep-away point, the time unseen there, the time without a cell, the clock of the hunt,
  whether his first search said its line, and the give-up mark); beside the guards the
  holders of the attack token in the order they took it, the player's `block`, and the alarm calls of the last step,
  which colleagues hear in the next. The parry marker is a look, dropped by a load. A
  version 5 save loads with no fight under way, no token held, the block down and no call pending; a guard who hunts
  (alerted, in pursuit or searching) counts as having shouted, so a load adds no alarm. A saved token holder who no longer
  fights frees the token in the first step. Tests: `save::tests::a_version_5_save_loads_with_no_fight_under_way`,
  `a_save_in_the_middle_of_a_fight_round_trips`, `version_6_saves_whose_token_holder_no_longer_fights_load_as_written`;
  `savegame::tests::a_quicksave_in_the_middle_of_a_fight_goes_on_as_without_the_load`.
- 0.8.0 adds no saved field (D9, `SAVE_VERSION` 4), and neither do K1 and V4 in 0.9.0: the blow in progress, the flinch
  (K1), the raised arm and its 0.2 s, and the hit stop (V4) live in `rr_game` and are dropped by a load, as are the 1.0 s of a bump and the height of the player's
  last ground contact (section 5); what a bump raised (suspicion, state, last known point) is saved today. A player
  loaded in the air counts at the height of his feet at the load until he lands. Test: `published_v0_7_0_quicksaves_round_trip` (C2b).
- 0.10.0 saves the wound points of `ai::Guard` and the stuck arrows (kind, place, direction, holder, oldest first; an
  arrow in a guard in the frame of his `GuardBody`; plan v0.10.0, D11), so it raises `SAVE_VERSION` to 5. The tier comes from the guard's look and the slowing from his
  points, so neither is saved; the sighting strength of Q62 is not saved either, and a load starts it
  unseen. A version 4 guard loads in his saved
  state, with one old wound as 3 points. Test:
  `a_version_4_save_loads_with_old_wounds_as_points` ([plan v0.10.0](../../plans/v0.10.0.md)).
- 0.10.0, built in A1 (`rr_core::save`). One old wound is `POINTS_PER_OLD_WOUND` 3 points. A guard who is not dead loads
  with at most 5 points. A stuck-arrow record has `kind`, `pos`, `dir` and `holder`, and is made only by
  `StuckArrow::new` (place in millimetres, direction a unit vector in three decimals). On load and before writing, a
  record that `StuckArrow::new` did not make is made again; a record is dropped if its kind is not broadhead or blunt,
  its direction is zero or not finite, its place is not finite or more than `STUCK_ARROW_REACH` (4096 m) from the origin
  on an axis, or its guard is not in the save; the newest `MAX_STUCK_ARROWS` (60) are kept. One such record never costs
  the save. One limit: a file whose record holds `null` or a number too large for an `f32` is refused whole, as any such
  file is. A pending `Bark::Cut` is saved like any line; `Hurt` keeps its shape for version 4 saves.
  The longest record measured 308 bytes, the next 304, and sixty 18,244 bytes (limits 340 bytes and 20 KiB).
- **The saved arrows, built in B3b**. `arrows::stay::records` fills `WorldState.stuck_arrows` in
  `savegame::capture`, oldest first, each record made by `StuckArrow::new`: only broadheads and blunt arrows, a guard
  holder by his `GuardId`, never a fire, water or poison arrow. `arrows::stay::restore`, called by `savegame::apply`
  after the doors, spawns each record and puts the held ones on their bodies at once. A record held by a guard who is not
  in the level is left out. An arrow without a number is listed last, as the newest.
- **Arrows that stay, as built** (plan v0.10.0, D10; the material half of B3a on `rc/v0.10.0`, the rest on
  `rc/v0.10.0`). The material of a collider is `level::blueprint::Stuff`; the lookup and the drop rule are in
  `level::stuff` (`material_at`, `floor_zone`, `first_hit`, `drop_point`, `breaks`). Readings taken: an `Air` box (the level edge, the quay
  edge, the rope guard, a railing) never catches a dropped arrow; coverings count on sides and undersides only; water
  drops; flames and coals are `Air`; a floor zone counts on a top face only when the top lies at most 0.2 m
  (`ZONE_FLOOR`) above the zone's floor side. Known limits: an arrow that meets a drawn baluster, post or rail of a
  mission railing drops; the open room under tables, chairs and benches and the open sides of four-poster beds stay
  solid, so an arrow there stays in the face of the box, in the air. A dropped arrow lies on the top of the box itself.
  In a test that builds a `StaticWorld` by hand, a box without a material counts as not `Air`, and an arrow keeps
  there.
- **The arrow side of B3a** ([record](../reviews/v0.10.0-arrows.md), section 8). Arrows use the rule: a
  broadhead sticks where the material keeps and drops at once where it does not, onto the highest box below, silent;
  one in four of the drops off a hard material breaks, seeded by the level's name and `arrows::ShotCount`. Readings:
  the count counts impacts on a box, a guard or the dummy, and an arrow that falls out of the world is not counted (A1);
  a blunt arrow drops from every material and lies at a guard's feet, unbroken; one in the yard's dummy is gone (A2);
  only a drop off a hard material breaks, never one off `Air` or `Water` and never a fire arrow (A3); a box without a
  material keeps (A4); a lying arrow lies flat (A5); "at his feet" is 0.1 m out from his middle past where the arrow met
  him, dropped like any arrow (A6); a glance is a broadhead whose outcome is `Startled`, and it lies at his feet; a fire
  arrow on a guard is used up, a glance included (A7).
- **Arrows that stay, B3b** (record, section 9). No lifetime: an arrow at rest stays, at most 60
  (`MAX_STUCK_ARROWS`; `arrows::stay::keep_the_newest` removes the oldest, whatever holds it). Water and poison arrows are
  used up at impact; a fire arrow at rest is used up once it has burnt out (8 s) or is put out, its light with it. A
  broadhead that wounds or kills a guard stays in him (`arrows::stay::HeldBy`), with its place and direction in the
  frame of his body at rest. Readings: the drawn arrow follows the one of his eleven drawn parts whose axis lies nearest
  its tip, so a load finds the same part without a field (B1, B2); at the hit it keeps its flight direction and its tip
  moves onto the axis of the drawn part nearest its line of flight within 0.7 m past the hit (B3); only broadheads that
  do not glance off stay in a guard (B4); the 60 count every arrow at rest, a save keeps the newest 60 broadheads and
  blunt arrows (B5); off a leaf an arrow goes back the way it came, seen from above, to the edge of the leaf's box and
  0.1 m beyond, onto the highest box below, silent and unbroken (B6); a chest drops the arrows in its top as soon as its
  lid is above 0 (B7); a yard door drops the arrows in the end box its collider leaves, as it starts from an end and as
  it turns back half way (B8); a carried, shouldered or dropped body keeps its arrows (B9); no arrow in a guard burns
  (B10); a loaded arrow has no speed, age 0 and full draw power (B11). The follow runs in `PostUpdate`, after
  everything that poses or moves a guard; `fly_arrows` runs after `level::sync_static_world`. Known limits: the lying
  hit spheres stay at a guard's feet, so an arrow shot at a lying guard sits in his shins or feet; an arrow in the open
  room of a table, chair, bench or bed stays in the face of its box, in the air.
- **Picking an arrow up, B4** (record, section 10). The use key takes the broadhead or blunt
  arrow at rest under the crosshair, in the world or in a guard who is down and not carried, one at a time: "Take the
  arrow" or "Take the blunt arrow"; the note is "Took 1 broadhead arrow". It plays the pickup sound and makes no noise.
  At 20 of its kind the arrow stays and the note says "No room: you carry 20 broadhead arrows already". Shouldering a
  body pulls its arrows in the same press: those that fit go into the quiver, the rest lie beside him ("Pulled 2
  arrows out of Gerald; the quiver is full, 1 drops beside the body"). Readings: shot arrows join the things in an open
  chest in the first list of `pick_with_priority`, where the nearest on the view ray wins, so an arrow wins only while
  the crosshair passes through its grab sphere of 0.15 m round the middle of the shaft that shows (`ARROW_GRAB`), and a
  door, chest or body round it stays usable when aimed beside it; aimed at the arrow it also wins over a coin or a
  candle in front of it (C1); at 20 the press uses nothing behind the arrow (C2, Q87); an arrow in a guard who stands is not
  offered (C3); the prompt and the notes are those of the other pickups (C4); an arrow pulled out that does not fit
  lies on the floor beside him by the rule of Q86, and loses its hold in the same command (C6); a lying arrow offers the back half of its shaft (C7), 1 cm above it, so the floor it lies on hides it from below. A narrower priority was built and dropped,
  because a lying guard's sphere sits at his feet (C8). The reach is `REACH`, 2.3 m to the sphere, as for every thing.
- **Broken and lying arrows** (plan v0.10.0, D10, review fixes of the arrow side of B3a; [Q85](../../questions.md),
  decided 2026-12-26 on the owner's word to answer open questions). A fire arrow never breaks: it lies and burns for
  8 s where it lies. A dropped arrow lies flat along the face it dropped from (`arrows::lying`): off a wall along the
  wall, the way its flight went along it, and after a square hit to the left of the wall's outward normal seen from
  above; off a floor, a ceiling or a guard it points where it flew. It slides along its own line until its point and
  its nock keep 0.01 m from every box that is not `Air`, so its head and the flame of a fire arrow stay in front of the
  wall, also in a corner; in a gap shorter than an arrow it lies in the middle. A broken arrow snaps: a dry wooden snap
  at the hit (`SoundId::ArrowSnap`, rendered by the game like every sound, 0.22 s, peak 0.6) and four to six wooden
  splinters, seeded by the impact's number, that spring off the face, fall towards the floor below and are gone after
  0.5 s (`arrows::splinters`). At most two breaks show splinters at once. The snap is no noise for the guards, the
  splinters give no light and are not saved. An arrow lost at the level's edge or a water arrow that bursts gives
  neither. Tests: the Q85 row of section 13.
- **An arrow in a guard who lies on it** (plan v0.10.0, D10, review fixes of B3b; [Q86](../../questions.md), decided
  2026-12-26 on the owner's word to answer open questions). A guard falls onto his back, so an arrow in his back, his
  seat or the backs of his legs would reach below the floor he lies on. In the first frame in which a guard who is down
  and not carried would draw an arrow's nock or any part of its shaft below his floor (the height of his feet), the
  arrow slips out (`arrows::stay::slip`): in a fall when its nock reaches the floor, part way down; after a load; in
  the frame a body is put down; in the frame it hits a guard who lies. It lies flat on his floor beside him, 0.05 m clear
  of his widest point with his arms out, on the side its tip sat, level with where it sat, pointing to his head when it
  rose in flight and to his feet otherwise; on his other side when a wall stands there or the floor lies more than
  0.1 m off his own; beyond his feet when both sides are blocked; along its line clear of the walls (`arrows::lying`).
  It stays whole, makes no sound and no noise, and is then an arrow of the world. An arrow above the floor stays in him.
  Tests: the Q86 row of section 13 (`arrows::stay::slip`).
- 0.11.0 saves the rest of the fight (fight state and timer, pause, the keep-away point, the parry after a melee wound),
  the token holders (up to two, N1), the block and the fall pose, so it raises `SAVE_VERSION` to 6. As built, version 6
  holds what the first point of this section lists: the keep-away point lives in `Guard.away`, not in the fight, and
  the fall pose is not saved; it moves with the falls to 0.12.0 (plan v0.11.0, D1). The place a guard
  walks to round the player (6.3, N1) is derived from the guards in the fight and is not saved.

## 15. Open points

- Red team pass 3 read revision 4 and found five MEDIUM and five LOW findings; revision 5 works in all ten, #3 and #5
  as the coordinator decided (record, section 12). No further pass was run: the coordinator settled the 0.8.0
  rules on that basis.
- Known limits, stated so the owner sees them (section 12): with the arc (K1), as in v0.7.0, a player who walks backwards can cut
  a lone guard twice without being caught (slash window 0.44 s, thrust 0.62 s); the parry in approach closes it (built in
  F3 of 0.11.0). From 0.11.0 an archer who sprints out of each wind-up shoots a lone guard about once every 1.4 s without being
  hurt (Q63). N1 keeps this loop as a known limit: 1.0 to 1.4 s per arrow, 12 to 16 m of open floor and three shouts
  for three body hits (section 12; record, drafted question B; decided GO in Q77).
- Known limits of N1 (section 12): the places of 6.3 need room round the player. In a corridor or a doorway with room
  behind him the guards stand in front of him, and those who reach him strike from where they stand (review of F2), and an average player who steps back beats two of them in every modelled
  duel and three in 56 %; that is the player's answer to a crowd and is left open (Q79, decided GO on 2026-12-26). With
  his back right against a wall he cannot step back at all; that case was not modelled (record, drafted question D) and
  is measured in the game once guards attack (0.11.0), which decides it. F2 measured it against a still player (section
  12, "The wall case"): the places move to his sides. F5 measured the shares of a fighting player with the duel model:
  three guards beat an average player at the wall as in the open, so no owner question arises (section 12). A head hit drops even an alert guard, so a
  skilled archer drops two or three charging guards before they arrive (section 8; record, drafted question A; Q76
  keeps the owner's words, so this limit stays).
- Known limit of the cosh (pass 3, #5; section 4.2): behind a patrol walking away, a player who walks after him presses
  from 1.87 m, as in v0.7.0 (1.85 m), but one who follows crouched must press within 1.55 m (v0.7.0: 1.87 m) and one
  who stands still within 1.18 m (1.85 m), in an arc of ±30° plus the guard's body (Q72; v0.7.0: ±53°). Against 0.8.1,
  which judged its cone at the contact too, every row is about 0.35 m shorter (1.53 m, 1.92 m and 2.22 m in 0.8.1).
  Q61 shows the owner these figures.
- Known limit of the height band (pass 3, #3): there a blow is judged by the reach of 4.2, not by the tip. The tip is
  drawn for level ground, where the attacker's eye lies 1.65 m from the target's chest for the slash, 1.80 m for the
  thrust and 1.56 m for the cosh. With the attacker 1.6 m higher these become 2.58 m, 2.58 m and 2.52 m, so the blow
  lands up to 0.92 m (slash), 0.78 m (thrust) and 0.96 m (cosh) beyond the tip seen on level ground; with the attacker
  1.6 m lower, up to 0.33 m (slash), 0.19 m (thrust) and 0.35 m (cosh). So `reach_and_tip_agree_within_5_cm` checks the
  feet less than 0.3 m apart only, and "a blow lands where the weapon is seen to meet the body" (section 1) holds on
  level ground. The same holds for the guard: R1 must show a blow that meets a body 1.6 m away on the ground and up to
  1.6 m higher or lower, while his arm is drawn for 1.25 m on level ground; until R1's pose shows it, the guard's blow
  in the band also lands beyond what is seen. A pose that leans down into the band, for the player and for the guard,
  may close this in a later release; it is not part of K1 (V4's stretch of the cosh's arm serves the level-ground
  tip only).
- Known limit that the height rule of revision 4 does not close, for the player from K1 (record, section 11): a top whose middle lies
  more than 1.6 m from the nearest place a guard can stand is out of every melee reach, so a player there can shoot the
  guard below and neither can strike the other. The premise of the rule, that a guard reaches the middle of the dining
  table and of the hall stack (nearest stands 1.40 to 1.55 m), holds for the hall stack only for a guard pressed to the
  box, which the 0.25 m cells of the guard grid do not allow, and not for the dining table, whose six chairs keep
  guards 1.8 m or more from its middle. What remains in today's levels, as the
  distance from the farthest spot to the nearest guard and the area out of 1.6 m (from a guard pressed to the box to
  one who stops at the centre of the nearest free cell, where a pursuit ends):

  | Top | Height | Farthest spot | Out of 1.6 m |
  |---|---|---|---|
  | Warehouse tea chests, 3.0 × 3.0 m | 1.5 m | 1.80 to 2.13 m | 0.68 to 2.19 m² of 9.15 m² |
  | Mansion dining table, 3.0 × 2.0 m (chairs on both long sides) | 0.8 m | 1.80 to 2.13 m | 0.20 to 1.15 m² of 6.13 m² |
  | Yard tunnel roof, 2.6 × 3.2 m | 1.45 m (lintel), 1.6 m (walls) | 1.66 to 2.01 m | 0.04 to 0.76 m² of 8.47 m² |
  | Warehouse hall stack, by the east wall | 1.5 m | 1.50 to 1.83 m | 0 to 0.15 m² of 3.09 m² |
  | Warehouse dye crates, 2.0 × 2.0 m | 1.2 m | 1.30 to 1.63 m | 0 to 0.006 m² of 4.10 m² |

  The figures for the centre of the nearest free cell come from the walk grid of 0.8.0. From 0.9.0 its cells are
  centred on the quarter-metre lattice (BUG-006), which moves each such centre by up to 0.18 m. The
  [reach study](../reviews/v0.11.0-reach-study.md) of 0.11.0 counted them again: every farthest spot and every area
  lies inside the ranges above, except the tea chests' area (0.64 m², below 0.68 m²); the upper ends are smaller, and
  the tunnel roof has 7.08 m² to stand on, not 8.47 m².

  Out of reach both ways, as in v0.7.0: the tops more than 1.6 m up (the yard's top crate, 2.0 m, where the goblet
  lies; the tunnel's beam, 1.71 m; the yard's rampart, 4.0 m; the tops of section 3.3 of the reach study). Every spot in the table was out of the guard's reach in v0.7.0 too, and for a
  standing player each is smaller now (a player crouching on the dining table had his eyes level with the guard's, so
  v0.7.0's catch reached about 1.6 m there, as now). On the stairs no guard climbs (section 5): the treads more than 1.6 m above the floor, and the parts of
  lower treads more than 1.6 m from the foot, are out of reach of a guard below (main stair from tread 9, 1.75 m up,
  and the wall side of treads 4 to 8; servants' stair from tread 6 and parts of treads 3 to 5; warehouse stair from
  tread 7, 1.40 m up, and part of tread 6); a guard upstairs reaches the top treads. 0.11.0 answers all of them with
  keep away (6.4, F6). Narrowing them before keep away needs a longer reach in the band (2.13 m closes every top here) or guards
  who stand nearer; neither is part of this revision.
- Found while recounting, recorded as BUG-005 in [the owner wishes](../decisions/0002-owner-wishes.md) and not
  changed here: guards plan on one grid at the ground floor's height (its 0.3 to 1.8 m band is absolute), and they keep
  their height. So a guard who starts upstairs (Fuchs, Pieter) is held by the furniture of the floor below, not by his
  own, and can walk out over the open hall; a hall guard can stand over the well of the mansion's cellar stair and
  reaches its top five treads from straight above. No guard enters the cellar. Study S3 confirmed it with red tests on the real levels, and R1 fixed it test
  first: each guard plans on the grid of his own floor (`wip/reach2`, merged on 2026-12-25). N1 recounted the tops on the walk grid of each floor
  (record, section 6; 6.4), on `d4c81c9`, before the BUG-006 shift of the cells, so this recount is not the one of
  0.9.0 that the note above waits for; it was taken again in the reach study of 0.11.0, before keep away was built (6.4). On that older grid, upstairs, the tops in Fuchs's and Pieter's parts are within 1.6 m of a free cell centre but
  for 0.14 m² and 0.08 m², as the record of revision 4 read them. The other tops of those floors stand in rooms whose cells the walk
  grid does not join to the guard's route (the guest room no longer: it is joined to Fuchs's part, reach study 3.2); no guard of that floor reaches a player there, and keep away (6.4) answers
  him. On the ground floor the recount agrees with the record of revision 4 (dining table 2.10 m against 2.13 m).
- Study N1 of [plan v0.9.0](../../plans/v0.9.0.md) (2026-12-25, [record](../reviews/v0.9.0-numbers.md)) checked the
  numbers of sections 4.3 to 4.6, 6 to 9 and 12 against seven criteria (one guard a fair fight, two a reason to run,
  three death, readable, never cheated, hiding the best way, no free bow win). Its own pass found three HIGH, six MEDIUM
  and five LOW findings, and a second pass in a fresh context five HIGH, five MEDIUM and six LOW; all are worked in or
  drafted as owner questions (record, section 10). The drafted questions A to D are Q76 to Q79 of
  [the question list](../../questions.md), each decided GO on 2026-12-26 on the owner's word to answer open questions;
  the owner can revert each. It changed the design as marked "N1": two tokens from three guards
  on, places round the player and a wind-up only at the place (6.3), no block during a blow (7), broadhead and fire
  arrows that wound an alert guard only from 0.75 of a draw, and hit zones from the code (8), and the reach-aware query
  of keep away (6.4). "Unaware" keeps the agreed strength of 0 (Q62; drafted question C, Q78). The clash distances are
  computed: 12.0 m in the open, 6.3 m through a wall. A crouched, still player in the dark is bumped after 22.6 s at
  arm's length (section 12). The three points of pass 3:
  1. The archer loop: a known limit (section 12). A jump changes no reach, because a player counts at the height of his
     last ground contact (section 5).
  2. Keep away on the walk grid of each floor with each weapon's reach: 6.4 and the recount in the BUG-005 point above.
  3. Fighting and blocking players against two and three guards: section 12, "Duels by number and tier".
- Q61: the cosh reaches 1.5 m at ±30° with the arm stretched, and the yard stop moves 0.2 m closer (0.8 to 1.4 m); S4
  found the drawn blackjack shorter than 1.5 m, so the look follows with K1, and the yard stop moves with K1 (0.9.0). Q62: who dies from one sword blow (0.9.0). Q63: sprint stays free, and a drawn bow
  slows the player (0.9.0). Each proposed GO holds unless the owner changes it.
- Not verified here: whether patrols meet in 1.0 m doors in today's levels, and whether the bump rule (section 5) lets
  the tutorial autoplay pass when the scripted player stands in Gerald's way (S3 ran both autoplay journeys; both
  passed, as recorded in the S3 result of plan v0.8.0); the tops
  and stairs of section 11 of the record come from the boxes of `campaign::mansion`, `campaign::warehouse`,
  `mission_level::dress` and `level::blueprint` and the rule of the guard grid, not from a walk in the game (the
  yard has no stair piece); the bump times, the cosh distances and the jump come from the code's numbers and arithmetic,
  not from a run (record, section 12); the state diagram was not rendered here; the clash distances (1.2) are computed by N1; in the game
  `guards::tests::a_clash_is_heard_by_a_guard_in_the_next_room` (F3 of 0.11.0) checks one point of them: heard 5 m away
  through a wall, not 7 m. Blood (WPN-003) and fire on objects (WPN-006) stay open.
