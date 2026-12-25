<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Melee swings: study and fix list

Status: 2026-12-14. Study for the owner's wish of 2026-12-14 (question Q40, notes under WISH-034, WISH-058 and
WISH-067 in `docs/decisions/0002-owner-wishes.md`). X2 and X3 are built in v0.8.0 (V2), merged before their
clip review, which is not done yet. X1 and X4 to X9 are built in v0.9.0 "the fight, part 2", test first, and pass a clip
review before they merge ([plan v0.8.0](../../plans/v0.8.0.md), D17).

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
| X4 | Diagonal cuts: the first cut runs from high right to low left, the next from low left to high right, and so on. | The tip's screen path of each cut has a vertical extent of at least half its horizontal extent; consecutive cuts mirror each other. | F4 |
| X5 | Blackjack: the strike ends with the head of the blackjack in the lower middle third of the screen at contact, then a short bounce. | Project the head at the contact time: it lies inside the middle third horizontally and the lower half vertically. | F5 |
| X6 | Thrust: a short pull back (no more than 8 cm), then the point travels to the middle of the screen and forward at least 35 cm; a small forward nudge of the camera (no shake). | At contact the point lies within 10 % of the screen centre and at least 35 cm further forward than at rest. | F6 |
| X7 | Speed curve: the fastest moment of each cut at 60 to 70 % of the arc; contact at that moment. Control returns at the end of the follow-through; the recovery to rest can be cut short by a new blow. | Sample the tip speed: its maximum lies between 0.6 and 0.7 of the arc time; a second blow started during the recovery begins from the current pose (no jump). | F8 |
| X8 | Hit stop: on a hit against a guard or the straw dummy, the viewmodel holds still for 4 frames (about 65 ms); the camera kick stays as small as today. | A pure function of the hit time gives a frozen pose for 4 frames and the normal pose after. | §4 |
| X9 | Keep the quick wind-up (F7) and the timing totals (F8): no blow gets longer than today. | The sum of each blow's phases stays at or under today's sum. | F7, F8 |

Done when every test of X1 to X9 passes, the three sheets of section 2 are recorded again from the fixed build, and the
review of the new sheets finds none of F1 to F6.
