<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Melee swings: study and fix list

Status: 2026-12-14. Study for the owner's wish of 2026-12-14 (question Q40, notes under WISH-034, WISH-058 and
WISH-067 in `docs/decisions/0002-owner-wishes.md`). X2 and X3 are built in v0.8.0 (V2), merged before their
clip review, which is not done yet. X1 and X4 to X9 are built in v0.9.0 "the fight, part 2", test first, and pass a clip
review before they merge ([plan v0.8.0](../../plans/v0.8.0.md), D17). 2026-12-26: X1, X4 to X6 and X8 and X9 are
built, X7 for the control (its speed curve is overtaken by section 8, [Q75](../../questions.md)); the still pictures are accepted, the clips are
not taken yet.

## 1. Question

How do the first-person sword and blackjack swings look today, how do other games make such swings read well, and what
must change so that our swings look neat, with the hands visible?

## 2. Method

1. Build the branch that holds the swings (`wip/weapons`, `a5da913`, based on v0.3.0) as a release build.
2. Record every frame at 60 frames per second in the training yard (`--spawn 0,0,-6,180,5`, `--offscreen`,
   `--record`), with sound sent to a silent output. The input scripts:
   - sword: a tap of the attack key at frame 40 and frame 100 (two cuts), a hold from frame 170 to 200 (thrust);
   - blackjack (`--equip blackjack`): a tap at frame 40 and frame 110.
3. Put every third or fourth frame on a contact sheet (below) and review the sheets.
4. Read the timing constants in `crates/rr_game/src/viewmodel/blow.rs` and the rest poses in `pose.rs` on that branch.
5. Compare with published practice (section 4).

You can see that the method is complete when the three sheets below exist and every finding in section 3 points to a
frame range.

## 3. What the frames show

Sword, first cut, frames 40 to 96 (every third frame):

![Sword cut, frames 40 to 96](melee/v0.3.0-sword-cut.png)

Sword thrust, frames 168 to 232 (every fourth frame):

![Sword thrust, frames 168 to 232](melee/v0.3.0-sword-thrust.png)

Blackjack strike, frames 40 to 100 (every third frame):

![Blackjack strike, frames 40 to 100](melee/v0.3.0-blackjack.png)

| # | Finding | Frames | Weight |
| --- | --- | --- | --- |
| F1 | No hand, glove or forearm is ever seen. The weapons float in the air, so the swing has no body behind it. | all | high |
| F2 | The sword at rest is too big and too upright: the blade crosses half the screen from the lower right corner and hides the view. | 76 to 96 | high |
| F3 | The cut trail is a wide, flat, grey sheet that is as bright at its far end as near the blade. It reads as a paper strip, not as motion. | 55 to 61 | high |
| F4 | The cut is a flat stroke from right to left. A diagonal stroke (high right to low left, then back from low left to high right) reads as a real cut and shows more of the blade. | 55 to 64 | medium |
| F5 | The blackjack strike leaves the screen at the bottom right: the contact is never seen. The player cannot tell when the blow lands. | 49 to 58 | high |
| F6 | The thrust is pulled back far to the right and then goes only a little forward. The point never reaches the middle of the screen, so it does not read as a stab forward. | 180 to 212 | medium |
| F7 | The wind-up of the cut is clear (the blade rises on the right), and it is quick (0.12 s). Keep it. | 40 to 52 | good |
| F8 | The timing is close to good practice: wind-up 0.12 s, arc 0.15 s, recovery 0.25 s (cut); raise 0.16 s, strike 0.07 s (blackjack). Only the speed curve and the arc need changes. | — | good |

## 4. How other games do it

- **Readable phases.** A swing has anticipation (the wind-up that warns), the strike, the follow-through and the
  return. The fastest moment lies at about 60 to 70 % of the arc, not at the end
  ([sword melee animation guide](https://mocaponline.com/blogs/mocap-news/sword-melee-animation-guide)).
- **Control comes back early.** A long follow-through makes a game feel slow. Mark the frame where the player may act
  again, and let the follow-through finish only when no new input comes
  ([the 12 principles of animation in video games](https://www.gamedeveloper.com/production/the-12-principles-of-animation-in-video-games)).
- **Keep the weapon in view in first person.** Obsidian's combat designer names this the main problem: a sword raised
  above the head leaves the frame, and the player loses the stage of the attack. Camera shake felt bad, so they moved
  it to the HUD and used a short hit stop (a freeze of a few frames) on contact
  ([PC Gamer on Avowed's hit stop](https://www.pcgamer.com/games/rpg/if-youve-been-worried-about-avowed-not-looking-punchy-enough-obsidians-combat-designer-has-a-hitstop-animation-superpower-that-might-reassure-you)).
- **Exaggerate in first person.** Arkane found that first-person moves must be bigger than they would look from
  outside, or they read as weak ([GDC: Arkane's Colantonio on first-person melee](https://www.gamedeveloper.com/pc/gdc-arkane-s-colantonio-takes-on-first-person-melee)).
- **Arms are part of the weapon.** First-person animation is about the hands, the body and the weapon together; the
  arms move with every swing ([GDC: Giving Purpose to First-Person Animation](https://gdcvault.com/play/1017633/Animation-Bootcamp-Giving-Purpose-to)).
- **Procedural layers on top of keys.** Engines offset a weapon target in code (sway, kick, lean) on top of the
  authored poses ([CryEngine: procedural weapon animations](https://cryengine.com/docs/static/engines/cryengine-3/categories/1114113/pages/1605638)).
  Community answers for Mordhau-like swings use the same idea: key poses plus inverse kinematics for both arms
  ([forum thread](https://devforum.roblox.com/t/how-do-games-like-mordhau-chivalry-2-and-criminality-achieve-their-procedural-weapon-animation-swings/3129339)).
- **Separate short clips per hit.** Halo 2 uses one first-person clip per combo hit and a quick return to idle when a
  combo breaks ([Halo 2 first-person animations](https://learn.microsoft.com/en-us/halo-master-chief-collection/h2/art/animation/animationsfpanims)).

Our design already uses key poses blended by pure functions of time (`viewmodel/swing.rs`). That fits the procedural
approach above; it needs hands, better keys and a better curve, not a new system.

## 5. Fix list (X2 and X3 in v0.8.0, the rest in v0.9.0)

Each fix is test first: a pure-function test that fails on today's poses, then the change, then a clip review of the
recorded frames (the method of section 2) against this list.

| # | Fix | Test that shows it | Answers |
| --- | --- | --- | --- |
| X1 | Gloved right hand and forearm on every grip (WISH-058); the left hand joins the sword for the thrust and rests near the pommel at rest. The hand is part of the pose, so it moves with every key. | In every key and at 50 sample times of each blow, the hand's grip point lies on the weapon's grip within 1 cm; the forearm never crosses the near plane. Built in v0.9.0 (V1) for the right hand on every grip and for both bow hands (left on the grip, right at the nock through the draw): `viewmodel::hands::tests::the_fist_sits_on_the_grip_through_every_blow_and_draw`, `viewmodel::hands::tests::hands_and_arms_keep_off_the_near_plane`. The left hand on the sword is not built yet. | F1 |
| X2 | Lower, turned rest pose for the sword: grip lower right, blade leaning away to the upper left at about 35° from upright; blade in screen space at most 40 % of the screen height. Built in v0.8.0 (V2): the hand sits at (0.40, −0.26, −0.50) m, the blade leans 1.25 rad forward and 0.2 rad to the right. In the picture the point lies at 50 % of the height, the blade covers 36 % of the height, leans 35° and stays right of the middle third (its leftmost point at 0.43 of the half width). | Project the blade tip and hilt with the viewmodel camera: the tip stays below 60 % of the screen height and the blade covers at most 40 %. Built: `viewmodel::pose::tests::the_sword_rests_low_on_the_right_clear_of_the_middle` projects every blade vertex at 40 moments of the idle sway. | F2 |
| X3 | A thin trail: a tapered streak of 3 to 4 samples behind the outer third of the blade, alpha from 0.35 at the blade to 0 at the tail, shown only while the tip moves faster than a set speed. Built in v0.8.0 (V2) with a lower peak: 4 edges 8 ms apart from the point to the start of the outer third, alpha 0.22 at the point falling with the square of the age to 0 at the tail and to 0 at the hilt side, the tail a quarter of the width. It shows in the fast part of a blow while the point moves faster than 4 m/s, and stops at the end of the fast part. The alpha rides on the vertex colours of the ribbon; Bevy 0.20.1 multiplies them into the base colour and blends each quad smoothly, so no texture is needed. The ribbon is lit by the fill lamp, the night ambient and the exposure like the blade (matt, no highlight, colour no lighter than the blade's silver) and added to the picture, so it only brightens and darkens with the blade at night; the old self-lit trail ignored the exposure and shone at night. On screen it was looked at in the trail pose picture on a GPU on 2026-12-25 (plan v0.8.0, checklist row 9). | Trail alpha falls along the samples; no trail at rest or during the wind-up; trail width at the tail is at most a quarter of the width at the blade. Built: `viewmodel::swing::tests::the_trail_follows_the_point_through_the_fast_part_only`, `viewmodel::swing::tests::the_trail_is_a_short_thin_streak_that_fades_to_nothing`, `viewmodel::swing::tests::every_trail_edge_stays_in_the_picture_and_off_the_near_plane`, `viewmodel::tests::the_trail_is_lit_like_the_blade_and_never_brighter`. | F3 |
| X4 | Diagonal cuts: the first cut runs from high right to low left, the next from low left to high right, and so on. | The tip's screen path of each cut has a vertical extent of at least half its horizontal extent; consecutive cuts mirror each other. Built in v0.9.0 (V3): `viewmodel::swing::tests::cuts_run_diagonally_and_each_retraces_the_last`. | F4 |
| X5 | Blackjack: the strike ends with the head of the blackjack in the lower middle third of the screen at contact, then a short bounce. | Project the head at the contact time: it lies inside the middle third horizontally and the lower half vertically. Built in v0.9.0 (V3): `viewmodel::swing::tests::the_blackjack_lands_low_in_the_middle_third`. | F5 |
| X6 | Thrust: a short pull back (no more than 8 cm), then the point travels to the middle of the screen and forward at least 35 cm; a small forward nudge of the camera (no shake). | At contact the point lies within 10 % of the screen centre and at least 35 cm further forward than at rest. Built in v0.9.0 (V3), the camera nudge being the view step of section 6: `viewmodel::swing::tests::a_thrust_pulls_back_before_the_lunge`, `viewmodel::swing::tests::a_thrust_drives_the_point_to_the_middle`. | F6 |
| X7 | Speed curve: the fastest moment of each cut at 60 to 70 % of the arc; contact at that moment. Control returns at the end of the follow-through; the recovery to rest can be cut short by a new blow. | Sample the tip speed: its maximum lies between 0.6 and 0.7 of the arc time; a second blow started during the recovery begins from the current pose (no jump). Built in v0.9.0 (V4) for the control: a blow may start 0.55 s after the last one began, even while that one comes back, and eases in over 0.11 s from where the weapon is drawn: `viewmodel::tests::a_blow_started_during_the_recovery_starts_from_the_current_pose`, `equipment::tests::a_press_during_a_thrust_recovery_strikes_once_the_gate_is_open`. Overtaken for the speed curve by section 8 ([Q75](../../questions.md), decided 2026-12-26 on the owner's word to answer open questions; the owner can revert it; plan v0.9.0, D7): the cut's key pose stays at 50 % of the arc, where the rule's evenly sweeping blade crosses the view centre; the point is fastest at 0.37 of the arc time on a cut from the right and at 0.64 from the left (sampled at 1000 moments with `swing::tip_speed`, 2026-12-26). | F8 |
| X8 | Hit stop: on a hit against a guard or the straw dummy, the viewmodel holds still for 4 frames (about 65 ms); the camera kick stays as small as today. | A pure function of the hit time gives a frozen pose for 4 frames and the normal pose after. Built in v0.9.0 (V4) as 65 ms of game time at any frame rate, not as frames: from the frame in which the blow lands on a body the drawn weapon and the view's kick stand still, while the rules, the gate, the guards and the sound run on (`viewmodel::blow::Shown`). A miss or a blow that a wall stops has none; a new blow ends what is left of it: `viewmodel::blow::tests::the_hit_stop_lasts_65_ms_at_any_frame_rate` (30, 60 and 144 fps), `viewmodel::blow::tests::the_hit_stop_holds_the_pose_but_not_the_rules`, `viewmodel::blow::tests::a_hit_stop_never_stacks_and_a_new_blow_ends_it`, `equipment::tests::the_hit_stop_starts_on_a_body_never_on_a_miss_or_a_wall`, `equipment::tests::a_press_at_the_gate_is_not_delayed_by_a_hit_stop`, `viewmodel::tests::the_drawn_sword_and_the_kick_stand_still_while_a_hit_stops`. Not seen in a clip. | §4 |
| X9 | Keep the quick wind-up (F7) and the timing totals (F8): no blow gets longer than today. | The sum of each blow's phases stays at or under today's sum. Built in v0.9.0 (V4): the thrust's recovery is 0.22 s, so no blow is longer than the gate of 0.55 s between two blows (slash 0.52 s, thrust 0.55 s, cosh 0.51 s): `viewmodel::blow::tests::the_phases_have_the_planned_lengths`, `viewmodel::blow::tests::no_blow_is_longer_than_the_gate_and_none_acts_after_it`. | F7, F8 |

Done when every test of X1 to X9 passes, the three sheets of section 2 are recorded again from the fixed build, and the
review of the new sheets finds none of F1 to F6.

## 6. Study S3: the reach at contact (plan v0.9.0)

**Question.** Can the contact poses show each blow's reach on level ground within 5 cm: 1.6 m for a slash, 1.75 m for a
thrust and 1.5 m for a cosh? The tools are arm stretch, a lean of the shoulder and a step of the view of up to 0.6 m.
What does it cost at the near plane, for X5 and for X6?

**Measure.** The reach the player sees is the horizontal distance from the eye to the far end of the weapon at the
contact time, with a level view: the sword's point or the end of the sap. The view's step forward at that moment is
added to it. The rules measure their reach the same way: on level ground, from the eye. Run
`cargo test -p rr_game --lib -- --nocapture reach_and_tip_agree_within_5_cm every_blow_stays_within_the_arms_reach a_thrust_drives_the_point_to_the_middle`
to print every figure below. The reach numbers are the rules' own: `viewmodel::step::reach` reads them from
`rr_core::arc` (`Strike::reach`), so a change to the rules shows in the test at once.

**S4 not reproduced.** S4 of plan v0.8.0 gave 1.41 m, 1.47 m and 0.90 m for the 0.8.0 poses. With the measure above,
the same poses give 1.395 m, 1.467 m and 0.758 m. The contact keys did not change between 0.8.0 and this study. The
thrust agrees; the slash is 1.5 cm short and the cosh 14 cm short of the S4 figures. The S4 method is not recorded, so the
cause is not known.

**Method.**

1. Arm first. The shoulder model of `viewmodel::hands` has an upper arm of 0.30 m and a forearm of 0.24 m from the
   elbow to the cuff. The shoulder may lean forward up to 0.20 m. Each contact pose stretches the arm until the lean is
   nearly used up. At contact the slash leans 0.188 m, the thrust 0.196 m and the cosh 0.184 m. Just after the slash's
   contact the lean peaks at 0.195 m. `viewmodel::swing::tests::every_blow_stays_within_the_arms_reach` checks 200
   moments of every blow and prints the lean at contact and at most.
2. Then the view. The step makes up what the arm cannot reach. It grows from the end of the wind-up (from the start
   of a cosh) to the contact, and it eases back by the end of the blow. The view steps only when there is something
   to hit: when the step starts, a standing guard, a sleeper or a dummy must lie in the blow's arc within its reach,
   with a free line. The arc's own rule (`rr_core::arc::first_hit`) judges that, with heights counted from the last
   ground contact (`PlayerFooting`), each guard's own eyes and the line test of the hit itself
   (`viewmodel::step::BlowLine`, final release review of 0.9.0, #2 and #3). The step keeps its target by the same arc: a body counts
   while any part of it lies in the arc, its centre within the half arc plus asin(0.3 m / d), d no less than 0.6 m
   (Q72, `rr_core::arc::Strike::body_in_arc`, which the rule uses too). So a body that the rule finds only by its rim
   is kept, and the step does not turn back on the next frame (third swing review, #2). The step decides in the frame
   in which the cut begins, after the blow of that frame has landed. The body that this blow has landed on counts as
   standing for the step, so a cut that fells a guard on its starting edge still steps, at every frame rate (#5). There is no margin beyond the reach (second swing review,
   #2): a miss makes no sound, so a step for a body the blow cannot reach would tell the player who stands in the
   dark. The step keeps the level direction it starts in (#4). Once its target leaves the blow's arc, the step eases
   back, and it does not come back within that blow, even if the target does. A miss into the air never moves the
   camera. Reason: comfort. A lurch at nothing is the move that is most likely to make a player feel sick, and it
   shows nothing that the player needs. A pinned pose for screenshots has no start, so it asks every frame: a
   picture of a step needs a guard or a dummy in front. Only the camera moves: the eye that the rules
   aim, strike and reach from stays where it is. The other readers of the camera's place are the sky, the mist, the
   choice of the lamps that cast shadows and the sound listener. None of them is a rule of play.
3. Comfort cap. The camera itself moves at most 3.0 m/s (`STEP_TOP_SPEED`) during a step. That is the walking speed
   (`walk_speed`) and the speed at which the eye drops into a crouch. The game already moves the camera this fast
   when a key is pressed. The eased curve peaks at 1.5 times its mean speed. So the longest step is 3.0 m/s × the
   shorter of rise time and fall time ÷ 1.5. The step is kept as a place in the world (`ViewStep::offset`), and each
   frame it moves at most 3.0 m/s × the frame time towards where the blow wants it. So a turn of the view does not
   swing a stepped camera round, and a step that must shrink eases back. Only when the camera would otherwise come
   nearer than the clearance to a box, a door leaf or a body does it move back faster.
4. Walls and bodies. Every collision box is widened by 0.2 m across (`STEP_CLEARANCE`) and by 0.1 m in height
   (`STEP_HEADROOM`), and every standing body by 0.2 m round its 0.3 m radius. A crate top 2 cm below the crouched eye
   therefore stops the step too. A door's collider jumps to the end of its swing at once, so the step leaves out the
   collider of a door that still swings and checks every door leaf where it stands now, as a box turned with the leaf
   (#5). A ray along the level view gives the free distance to the first widened box or body,
   and the step stops there. So the view stays 0.2 m across from a wall it meets at a slant, and from a corner beside
   its path. The world camera's near plane is 0.05 m. When a blow is dropped, the step eases back at the same top
   speed.

**Result** (from the test output):

| Blow | Reach | Far end at contact | Step | Step peak speed | Seen | Gap | Far end on screen |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Slash (either side) | 1.60 m | 1.519 m | 0.081 m | 1.61 m/s | 1.600 m | 0 | (0.03, −0.03) |
| Thrust (either side) | 1.75 m | 1.547 m | 0.203 m | 1.45 m/s | 1.750 m | 0 | (0.07, −0.04) |
| Cosh | 1.50 m | 1.005 m | 0.460 m | 3.00 m/s | 1.465 m | 0.035 m | (0.22, −0.38) |

Screen points are in half-picture units: 0 is the middle and ±1 is the edge. The cosh spreads its step over the raise
and the strike (0.23 s), so its step is capped by comfort. The cap leaves a gap of 3.5 cm, which is inside the 5 cm. This
is the known limit of question Q70. A softer cap at the lean speed of 1.75 m/s would change only the cosh: a step of
0.27 m and a gap of 0.23 m. The slash and the thrust close their gaps at either cap.

**Checks.**

- Near plane: hands and sleeves stay at least three times the near plane from the eye in every pose
  (`viewmodel::hands::tests::hands_and_arms_keep_off_the_near_plane`). The weapons keep their clearance
  (`viewmodel::pose::tests::nothing_in_hand_comes_near_the_near_plane`).
- X5: the sap lands at (0.22, −0.38), in the middle third and the lower half
  (`viewmodel::swing::tests::the_blackjack_lands_low_in_the_middle_third`). After the picture review of v0.9.0 the
  wrist at contact turns 0.2 rad to the left and the head tips further down (`COSH_HIT`), so head and shaft read as a
  blow that comes down in the middle.
- X6: the hand pulls back 2.5 cm from the right wind-up and 7.5 cm from the left one. The point ends 0.07 across from
  the middle. It goes 0.285 m further forward than at rest by the pose alone and 0.488 m with the step. The check
  counts the step as the camera nudge of X6. Without the step the 35 cm of X6 is not met, so a thrust into the air,
  which does not step, shows only the 0.285 m of the pose (`viewmodel::swing::tests::a_thrust_pulls_back_before_the_lunge`, `viewmodel::swing::tests::a_thrust_drives_the_point_to_the_middle`).
- Reach: `viewmodel::swing::tests::reach_and_tip_agree_within_5_cm` (the name and module of combat design section 13)
  prints the table above and checks each blow against the reach of `rr_core::arc`.
- Speed: `viewmodel::step::tests::the_view_step_stays_at_or_below_4_m_per_s` (the name of V3 in plan v0.9.0) checks
  the eased step against the 3.0 m/s cap, which is below D17's 4.0 m/s, and that it is nearly still at its start, at
  the contact and at its end. In the game's step system,
  `a_turn_during_a_cosh_moves_the_camera_no_faster_than_the_top_speed`,
  `turning_towards_a_near_wall_brings_the_view_back_gently` and
  `looking_straight_down_eases_the_view_back_and_steps_no_more` check the camera's real movement;
  `a_box_that_appears_in_the_way_pushes_the_view_back_at_once` checks the one faster move.
- Something to hit: `a_miss_into_the_air_never_moves_the_camera`,
  `only_a_body_within_the_reach_and_the_arc_lets_the_view_step` and `a_body_just_beyond_the_reach_gives_no_step` (all in
  `viewmodel::step::tests`) cover the reach without a margin, the arc, dummies and guards that lie down, and a guard
  behind a wall. `the_aim_counts_the_feet_where_they_last_stood` covers the height of the last ground contact.
  `a_flick_away_from_the_target_eases_the_step_back_along_its_own_line`,
  `a_target_that_vanishes_mid_blow_lets_the_step_ease_back`, `the_step_keeps_a_target_only_inside_the_arc` and
  `a_blow_decides_once_when_its_step_begins` cover the fixed direction and the target that leaves the arc.
  `every_body_the_step_aims_at_it_keeps` checks that the decision and the keeping judge the arc alike, rim bodies
  included, and `viewmodel::tests::a_cut_that_kills_as_it_begins_still_steps_at_30_and_60_fps` runs the real blow and
  step at 30 and 60 frames per second.
- Walls: `viewmodel::step::tests::the_view_step_never_passes_a_collision_box` puts a wall, a door and a crate 0.4 m
  ahead and a guard 0.6 m ahead. It also covers a wall at four slants, a crate corner 5 cm beside the path, and a grid
  of posts round the path. `a_crate_top_just_below_the_crouched_eye_stops_the_step` and
  `a_swinging_door_leaf_stops_the_step` cover the headroom and the door leaf;
  `a_door_that_swings_shut_limits_the_step_by_its_leaf_not_its_collider` and
  `only_the_boxes_of_swinging_doors_give_way_to_their_leaves` cover the collider of a swinging door.
  `viewmodel::tests::the_view_steps_with_a_thrust_stops_short_of_a_wall_and_comes_back` runs the same check in the
  game: no step into the air, then a step towards a standing guard, past a guard who is knocked out, short of a wall,
  short of a training dummy that stands and then lies down, and short of the guard once he wakes.

**Decision.** Keep the arm-first poses and the 3.0 m/s cap, now on the camera's real movement. Step only when there
is something to hit (swing review, 2026-12-25; plan v0.9.0, D17). The slash and the thrust show their reach exactly; the cosh
keeps a gap of 3.5 cm (Q70). The far ends are not yet checked on a rendered picture: the clip review of section 2 does
that.

## 7. Picture review of v0.9.0: hands, bow and blackjack

**Input.** The review of the first pictures of the gloved hands (2026-12-25) asked for six changes. The table names
what changed and the check that holds it.

| Note | Change | Check |
| --- | --- | --- |
| 1. The draw hand at full draw is too big and too near | The grip at full draw goes lower (`BOW_DRAWN` y −0.188 m). The nock ends just below the lower left corner, so only the hooked fingers and part of the glove show at the edge. The arrow on the shelf stays in view. | `viewmodel::hands::tests::at_full_draw_only_a_corner_of_the_draw_glove_shows`, `viewmodel::pose::tests::drawing_brings_the_string_back_to_the_cheek` |
| 2. Fingers | Each hand is one closed skin over its skeleton (see below): the fingers taper to 92 % at the tip, creases 1 mm deep and a little darker ring the joints, the knuckles are set back by up to 1.8 mm, and the middle and ring fingers curl in other ways. On the bow string the index finger above the arrow and the middle and ring fingers below it hook the string; the little finger curls loosely under the ring finger, and the thumb hangs relaxed | `every_hand_is_one_closed_skin_that_faces_outwards`, `no_face_lies_inside_the_leather`, `the_fingers_close_round_each_grip_and_none_enters_it`, `the_draw_hand_hooks_the_string_with_three_fingers_and_keeps_clear`, `the_little_finger_and_the_thumb_of_the_draw_hand_hang_relaxed` (`viewmodel::glove::tests`), `viewmodel::hands::tests::no_two_fingers_curl_alike` |
| 3. Sleeves | Folds near the elbow and the cuff, a taper, a broken outline, wool of the palette. A leather bracer on the bow arm, built in metres on a holder of its own that follows the forearm without its stretch (second swing review, #1). It is open on the inner side of the forearm and laced across the gap through six pairs of holes; two flat straps 12 mm wide go round it over the lace, each with an 18 mm iron buckle on the back of the arm (#6) | `a_sleeve_is_cloth_folded_at_its_ends_and_within_its_taper`, `the_bow_arm_wears_a_bracer_laced_on_the_inner_side`, `the_bracer_rides_the_forearm_unstretched_with_its_lace_inside` (`viewmodel::hands::tests`), `viewmodel::tests::the_bow_arm_carries_its_bracer`, `viewmodel::tests::the_bracer_keeps_its_size_in_the_world` |
| 4. Bow string | 2.5 mm thick (`STRING_RADIUS`); the serving is 3.2 mm over the last 7 % at the nock | `viewmodel::tests::the_string_is_a_thin_cord_served_at_the_nock` |
| 5. Blackjack at contact | The wrist turns 0.2 rad to the left, and the head tips further down (`COSH_HIT`). The sap lands at (0.22, −0.38), still within X5. | `viewmodel::swing::tests::the_blackjack_lands_low_in_the_middle_third` |
| 6. Glove leather | Dark tan brown leather (never the pink of bare skin) with a flat roughness of 0.7, worn lighter at the knuckles, the finger tips and where the palm rubs the grip, in a smooth blend. Its texture runs round the hand without a seam. Cord stitches run along the finger sides and in three lines down the back of the hand. Each glove has three pieces: the fine leather and the stitches, both fine detail, and a plain leather of at most 1,200 triangles that only the low preset shows. Each piece is spawned with the visibility of the preset in use, so the two skins never show together, not even on the frame they are spawned (third swing review, #6) | `the_leather_is_worn_lighter_at_the_knuckles_and_the_tips`, `the_leather_is_dark_warm_brown_with_a_soft_sheen`, `the_joints_crease_the_leather_and_shade_it`, `the_texture_runs_round_a_finger_without_a_seam`, `the_stitches_lie_on_the_leather`, `every_hand_keeps_to_its_triangle_budget`, `the_leather_is_dark_tan_on_the_scan_and_on_the_painted_texture` (`viewmodel::glove::tests`), `graphics::tests::plain_detail_is_shown_only_at_low`, `viewmodel::tests::the_gloves_show_one_skin_from_the_frame_they_are_spawned` |

**One organic glove (WISH-058, 2026-12-25).** The first gloves were tubes, a box and caps laid over each other. Now
each hand is one closed surface. A distance field gives, for any point, how far it lies outside the hand. The field
is made of tapered capsules: one for each finger bone, a thumb with its ball, several wide ones for the palm, the
wrist, and a flared cuff with a rolled edge. The capsules of one finger meet plainly, so neighbouring fingers stay
apart. Fingers, thumb and cuff blend into the palm by a smooth minimum. Creases 1 mm deep ring the finger joints. The
grip, or the bow string and the arrow, is cut out of the field with 0.6 mm of room (1.2 mm round the string). So no
leather lies inside them, even in the flat middle of a triangle. `viewmodel::skin` samples the field on a grid of
3.5 mm cubes near the surface. It joins one corner in each crossed cube into a mesh ("surface nets"). It then thins
the mesh by quadric error to 2,500 triangles with the stitches (1,200 for the low preset), and keeps the corners where
the leather lies on the grip or the string as sampled. Last, it moves every corner onto the surface and takes its
normal from the field. Nothing is random, and the work split over threads gives what one pass would give, so the
meshes are the same on every run (`the_same_hands_come_out_on_every_run`, which also pins how often the field is
sampled and how many triangles the raw skin has, each within 1 %: the skeletons use sines and angles, which another
platform's maths library may round a little differently in the last bits, so a few cubes of the grid may fall the
other way there; the closed skin and the budgets stay exact on every platform;
`the_skin_does_not_depend_on_how_the_grid_is_split`, `the_near_field_gives_the_same_distances_to_the_last_bit`;
the mesher's own checks are in `viewmodel::skin::tests`).

**Glove colour (coordinator, 2026-12-25).** The first organic glove was a reddish brown (hue 17°, saturation 0.63 in
sRGB) and could pass for bare skin in torch light. The leather is now a dark tan: about sRGB (0.27, 0.20, 0.14) new
and (0.39, 0.30, 0.21) worn, hue 25° to 40° and saturation under 0.5
(`the_leather_is_dark_warm_brown_with_a_soft_sheen`). The creases are 1 mm deep (was 0.7 mm) and darken the leather
by up to 30 % over a band 13 mm wide round each joint, wide enough that the corners of the thinned skin near every
joint pick it up (`the_joints_crease_the_leather_and_shade_it`). "Light creases" is read as these joint creases; the
fine wrinkle grain of the leather scan is unchanged.

The vertex colours are set against the mean colour of the leather scan, sRGB (0.389, 0.219, 0.159), as measured from
the scan (`SCAN_MEAN`). Under `--generated-textures`, or when the scan fails to decode, the glove wears the painted
leather, whose mean is sRGB (0.282, 0.196, 0.139); with the same vertex colours it would show an olive grey of hue 49°.
So the glove's material carries a tint that brings the mean of the texture in use to the scan's, channel by channel in
linear light (`leather_tint`, from `GameMaterials::scan_mean` or else the painted mean). Over the scan the tint is 1
within 1 %; over the painted leather it lifts the red most. The glove then shows the same tan over either texture
(third swing review, #4; `the_leather_is_dark_tan_on_the_scan_and_on_the_painted_texture`).

**Build time (coordinator, 2026-12-25).** The limit is 60 ms for all four gloves together in a release build, and no
frame in play may wait for them. A start-up system (`viewmodel::glove::build_gloves`) builds them beside the texture
step (`the_hands_are_built_at_start_up`); it asks for nothing the texture step writes, so the scheduler can run both
at once. Each hand meshes the grid in four slabs side by side, lays its stitches while
the grid is sampled, and settles each thinned skin on threads of its own while the thinning goes on. When the system
refuses a thread, as a machine with a low thread limit may, that part is done in the calling thread instead
(`viewmodel::skin::start`): the gloves are then built more slowly, never not at all (third swing review, #7;
`a_run_the_system_refuses_a_thread_for_is_done_in_the_caller`). Coarse blocks
of 8 cubes skip far space with one sample. Measured in a release build (thin LTO, one code unit) on a shared machine
with a load average of about 10, the gloves alone, not beside the textures (2026-12-25): 29 to 31 ms for all four
together, 22 to 23 ms for one hand (before: 169 ms for all four), on a machine with 20 cores. Most of these steps
left every corner as it was (checked with a fingerprint of all four meshes). Splitting the grid into slabs did not at
first: the field cut down to a block gave a slightly different value in the last bits near the palm, so a point on a
slab boundary depended on which slab sampled it. The palm now keeps more of its capsules in that cut-down field, which
gives the same values as the whole field, and the meshes changed by these last bits. The raw triangle counts stayed
the same (13,604, 12,652, 14,140 and 11,516), every corner is still settled onto the same field, and the closed-skin,
budget, grip and string tests pass. The look after this change is not verified by a picture.

**Changed checks.** Note 1 moves the nock out of the picture near full draw. Two checks of the agreed look change with
it. The nock must be in view only up to a draw of 0.7, not over the whole draw. At full draw the nock must lie just
below the lower edge, from −1.0 to −1.15, not just above it. The arrow head stays in view at every draw.

**Checked on pictures (2026-12-26).** The looks were first judged on flat-shaded test renders without textures or
light. Pictures of the bow at three draws, the sword and the blackjack, with the gloves, sleeves and bracer, were then
looked at on a GPU (1920x1080, `ultra`) and accepted ([swing record](../reviews/v0.9.0-swing.md), section 4). Not
seen yet: the hands moving through a blow in a clip.

## 8. The drawn cut and the arc of the rule (third swing review, 2026-12-26)

**Question.** The rule's blade sweeps the arc of a cut evenly in the phase of the fast part, from 50° on one side of
the view (phase 0) to 50° on the other (phase 1), and a body whose centre lies in the arc is hit as the blade passes
its bearing (`rr_core::arc`). On the world camera (72° high, 16:9) the edges show at 0.92 of the half picture. Before
this change the drawn point ran from +0.64 to −0.47 of the half picture, so a guard hit near an edge stood half a
picture away from the point. Does the drawn point show where the blade of the rule stands?

**Change.** The wind-up and the follow-through of a cut turn further out (`WIND_RIGHT`, `FOLLOW_LEFT`; the cut from
the left runs the same path back), and the fast arc runs half even and half eased (`viewmodel::swing::cut_ease`)
instead of fully eased. The contact pose, the reach table of section 6 and the diagonal of X4 stay. The point now runs
from (0.850, 0.872) to (−0.842, −0.507) of the half picture, and at every moment of the fast arc it lies within 0.081
of the bearing at which the rule's blade stands (`viewmodel::swing::tests::the_drawn_cut_sweeps_the_arc_of_the_rule`
checks 0.12 for both cuts at 201 moments and prints these figures). The shoulder leans 0.195 m at most, the thrust
still pulls back between 2 and 8 cm before it strikes, the hilt stays in the picture, and no pose jumps.

**Bodies on the rim.** A body whose centre lies beyond an edge but whose body reaches over it (Q72) is hit while the
blade stands at that edge: at the start of the cut or at its end. The point then stands at that edge of the picture,
where the near side of that body is, short of its centre. This is the rule's own moment, not a gap of the drawing.

**Changed check.** The cut now leaves its wind-up at half its mean speed, so the point is fast from the start of the
fast arc: 4 ms in it moves faster than the trail speed (4 m/s), where before it moved slower. The old check that the
first moments of a cut stay below the trail speed no longer holds. The trail still waits until two of its samples lie
inside the cut, 8 ms in (`the_trail_follows_the_point_through_the_fast_part_only`); the speed rule of X3 is still
checked by the thrust's slow start.

**Pictures.** Each of these commands holds the sword at one moment of the fast arc of a cut (0, 25, 50, 75 and 100 per
cent; 0 is the end of the wind-up, 50 the contact):

```sh
for side in right left; do
    for at in 0 25 50 75 100; do
        ./target/release/rust_and_robbery --offscreen --save-dir target/reports/render/saves \
            --spawn 0,0,-6,180,5 --equip sword --pose "cut-$side-$at" \
            --screenshot "target/reports/render/cut-$side-$at.png"
    done
done
```

Done when the ten pictures exist. `cut-right-0` is the same pose as `windup` and `cut-right-50` the same as `swing`.
The ten pictures were looked at on a GPU on 2026-12-26 (1920x1080, `ultra`) and accepted, with pictures of the bow
at three draws, the sword and the blackjack ([swing record](../reviews/v0.9.0-swing.md), section 4).
