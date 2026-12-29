<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Open questions

Each question has a proposed answer marked **GO**. To change one, edit its "Answer" line (for example write
**NO** or **LATER**, or your own words). The answers are read when the next plan is made and are then recorded in
`docs/decisions/0002-owner-wishes.md`.

## Waiting for the owner: ask again later (owner, 2026-12-23)

Nothing waits. The owner answered Q42, Q44 and Q45 on 2026-12-24.

## New since 0.7.0: please look at these (2026-12-24)

On 2026-12-24 the owner accepted every proposed answer of Q46 to Q55: "yes, sounds reasonable, get them done". The
answers are recorded in `docs/decisions/0002-owner-wishes.md`.

## New for 0.8.0: please look at these (2026-12-24)

Q56, Q57, Q58 and Q60 come from the review of [plan v0.8.0](plans/v0.8.0.md#5-open-questions), Q61 to Q63 from the
review of [the combat design](docs/design/combat.md), Q65 from the cut of 0.8.0 to what is built (plan v0.8.0, D17),
Q64 and Q66 from the build of the guards' bodies, Q67 from the red team of the plan's last revisions. Each proposed
**GO** holds unless you change it, so the plan and the wish list already follow it. Q59 was withdrawn: your words "update the readme and the photos so the reader can see and
enjoy" answer it.

## Decided for 0.8.0 and 0.9.0 (2026-12-25)

The owner wrote on 2026-12-25: "move forward where questions are" and "answer them yourself. make a pretty, nice to play
game", "appealing to the user" (typing slips corrected). So Q56 to Q58 and Q60 to Q71 are decided as proposed. You can
still change any answer here.

Q68 to Q70 come from [plan v0.9.0](plans/v0.9.0.md#5-open-questions): how the rest of the fight is cut into
releases, the quiet frame-rate run, and the blackjack's reach. Q71 comes from the fix of BUG-006, Q73 from BUG-008 and Q74 from its fix (both decided GO on 2026-12-25). Each proposed **GO** holds unless you change it, so the
plan and the wish list already follow it.

Q72 comes from the review of the blows that land (stream A of plan v0.9.0). It is decided as proposed on the same word
of the owner, and you can change it like the others. Q75 comes from the review of the hit stop (V4 of plan v0.9.0) and
is decided the same way on 2026-12-26.

Q76 to Q79 come from the study of the fight's numbers (N1 of plan v0.9.0,
[record](docs/reviews/v0.9.0-numbers.md), section 9) and are answered on 2026-12-26 on your word to answer open
questions (2026-12-25). Q76 keeps your own words, so its proposal is written down as the other choice; Q77 to Q79 are
decided as proposed. You can change each answer here.

Q80 to Q82 come from [plan v0.10.0](plans/v0.10.0.md#5-open-questions). The proposed **GO** of Q80 and Q81 holds unless
you change it; Q82 is decided on your word to answer open questions, and you can change it too. Q82 moves the guards
who walk stairs to 0.11.0, so Q80 applies from then. Q83 comes from study T1 of the same plan and is decided the same
way; you can change it too. Q84 comes from the review of the drawn bow in the same plan and is decided the same way;
you can change it too.

## Q1. First-person gloved hands

You see your own hands in leather gloves: they hold the bow, draw the string, grip the sword, pinch candles and
open chests.

- Answer: **GO** (owner, 2026-12-12)
- Target: v0.6.0, together with the bow-draw fix and the weapon review.

## Q2. Weapon sway

The bow and the sword move a little as you walk, turn and breathe, instead of being fixed to the screen. Small, and
calmer when you crouch or stand still.

- Answer: **GO** (proposed)
- Target: v0.6.0, with the weapon work.

## Q3. HUD restyle

The status line, the light gem and the hints get a parchment-and-ink look that matches the menus, instead of plain
text on the picture.

- Answer: **GO** (proposed)
- Target: v0.6.0 or v0.7.0, whichever has room.

## Q4. Town horizon

Rooftops, a church tower and a few lit windows beyond the walls, so the levels do not end at a black sky. Far away,
cheap to draw, no new collisions.

- Answer: **GO** (proposed)
- Target: v0.6.0, with the moon and sky work.

## Q5. Loot sounds

Each kind of loot gets its own pickup sound: coins clink, a ring tinkles, bread is soft. Self-rendered, as all sounds.

- Answer: **GO** (proposed)
- Target: v0.6.0, with the night ambience.

## Q6. Gerald and the peg leg

The tutorial guard Gerald always has two good legs today; peg legs appear only in the missions.

- Answer: **GO for "Gerald keeps both legs"** (proposed). The tutorial stays predictable, and the manual already says
  so.

## Q7. Carpets on the walls

Wall carpets (tapestries) hang in the houses: woven patterns in faded colours, on a rod, a little uneven at the hem.
Mostly in the mansion's rooms and halls, a few in the warehouse office.

- Answer: **GO** (owner, 2026-12-12: "add carpets to the wall")
- Target: v0.6.0.

## Q8. Houses that look lived-in, not clean

Walls, plaster and timber get dirt and wear: soot above torches and fireplaces, damp stains near the ground, chipped
plaster, moss on outer stone, worn paths on floors, a few cracks and patched spots. Textures stay CC0 or self-made.

- Answer: **GO** (owner, 2026-12-12: "make the houses less looking clean")
- Target: v0.6.0, with the texture work.

## Q9. Medieval houses with nooks and crannies

Today the levels are built from plain boxes: straight walls, flat rooms, square openings. The buildings get a real
medieval shape and more places to hide:

- **Outside:** half-timbered upper floors that overhang the street, steep uneven roofs with dormers and chimneys,
  crooked lines, stone ground floors, shutters, wooden stairs on the outside, lean-to sheds.
- **Inside:** alcoves and wall niches, deep window bays with seats, exposed beams, low doorways, a cellar under stairs,
  corners behind chimneys, a gallery or a crawlspace under the roof.
- **Play:** every nook is a dark place to hide or a second way round, not only decoration. Guards' routes and the
  light still have to work; the autoplay routes and the 0.5.0 save points must still pass.

- Answer: **GO** (owner, 2026-12-12: "medieval houses", "more nooks and crannies")
- Target: v0.6.0 starts with the mansion (the largest level); the yard and the warehouse follow in v0.7.0 if v0.6.0
  gets too big. The plan says which.

## Q10. Fallen guards lie where they fell, in different ways

A guard who is knocked out or killed stays on the ground until you move him. The fall differs: forward onto the face,
sideways, crumpling to the knees first, slumping against a wall or a table when one is near. It depends on the hit's
direction and the guard's pose, with a little chance in it, so two falls rarely look the same. The body lies on the
real floor (no floating, no sinking), and carrying and dropping it still works.

- Answer: **GO** (owner, 2026-12-12: "dead guards shall lay around, different fall style, not always fall to the back")
- Target: v0.6.0, with the guard work.

## Q11. Start the missions with the best gear

The training yard starts without the bow; you find it there in lesson 8. Every other job starts with the best gear:
the bow with a full quiver of every arrow kind, the sword, the blackjack and some meat for the dogs. A study checks the
balance, the briefings and the tests first.

- Answer: **GO** (owner, 2026-12-12: "only for training mission without bow, else I want to start with best gear")
- Study result: every job starts with the same kit (blackjack and sword); the bow and quiver exist only as pickups in
  the yard, so the missions can never have a bow.
- Decision (proposed, **GO**): the Mansion and the Warehouse start with the bow, the sword and the blackjack, and 20
  broadhead, 20 water and 20 blunt arrows. Fire and poison arrows stay at 0 until they work (fire arrows: v0.6.0). No
  food or meat at the start. The yard stays as it is.
- Target: patch 0.5.1, with the sound fix.

## Q12. No sound

The game plays no sound on the owner's Linux machine. 0.4.0 is silent too, so the fault is older. A study finds the root
cause; the fix ships as patch 0.5.1 as soon as it is tested.

- Answer: **GO** (owner, 2026-12-12: "I could not hear any sound, check if they are implemented")

## Q13. Weapon swings that connect, and guards at arm's length

- **Swings:** the sword and the blackjack swing in a real arc: wind-up, swing through, follow-through and back, with
  the gloved hands of Q1. A hit lands when the blade or club meets the guard in the swing, with a hit sound and a short
  flinch or fall of the guard, not as an invisible check.
- **No overlap:** the guards' bodies and yours never pass into each other. A guard stops at arm's length and attacks
  from there; you can't walk into a guard either.

- Answer: **GO** (owner, 2026-12-12: "make the weapon animations better, they have to swing and hit the guard; guards
  and my body do not overlap, guards attack from arm's length away")
- Target: v0.6.0, with the weapon work (the weapon review's fixes F1 to F13) and the hands of Q1. The no-overlap part
  may be a fix in 0.5.1 if the study shows it is small and safe.

## Q14. Rethink the whole combat system

A review of all combat, then a new design: the player's sword, blackjack and bow; the guards' attacks; damage, health,
blocking, knockouts; sounds; what guards do when they see a fight. Guards get realistic attack animations: a readable
wind-up, a swing or thrust, a recovery, so you can see a blow coming and step back or block. The game stays a stealth
game: fighting is possible but costly and loud.

- Answer: **GO** (owner, 2026-12-12: "review and rethink the whole combat system", "give them realistic attack
  animations")
- Target: plan and studies for v0.6.0; the implementation may span v0.6.0 and v0.7.0. The plan says which.

## Q15. Picking locks: a small game

Locked chests and doors can be picked. Each lock has 3 to 5 pins. You work the pick along the pins and lift each one
until it sets with a click you hear and see. Pushing too hard drops a pin and makes a scrape that a nearby guard can
hear; a broken pick costs time. The world keeps running while you pick, so you watch your back. Harder locks (the
mansion strongbox) have more pins and less room for error. A key still opens its lock at once. All sounds are
self-rendered; the lock view is drawn in the parchment style of the menus.

- Answer: **GO** (owner, 2026-12-12: "how to open locked boxes? maybe a mini game? think about it and implement")
- Target: v0.6.0, after a design study (controls, difficulty per lock, noise, saves, tests).

## Q16. 0.5.1: which pictures to retake

Keep the pictures and clips of 0.5.0, except the four with the version line (main menu, About, job board, controls) and
any picture or clip the fixes change.

- Answer: **GO** (proposed)

## Q17. 0.5.1: fallback for "you can't walk into guards"

The arm's-length work lands as two commits: guards keep their distance (guard side), then you can't walk into a guard
(player side). If only the player side breaks the scripted tutorial run, 0.5.1 ships the guard side alone and the player
side moves to v0.6.0. If the guard side fails (for example a patrol stalls), all of it moves to v0.6.0 and 0.5.1 ships
the sound and the starting gear alone; if then the whole tip passes every check, you are asked before anything is
dropped.

- Answer: **GO** (proposed)

## Q18. Priority of the two fixes

Starting gear (WISH-056) and arm's length (WISH-057) are recorded as "Must", because they fix faults you reported.

- Answer: **GO** (proposed)

## Q19. 0.5.1: the starting kit is smaller than "best gear" (Q11)

Q11 said a full quiver of every arrow kind and some meat. The 0.5.1 kit leaves out fire and poison arrows (they do
nothing yet; fire arrows come in v0.6.0) and meat and food (a full stack makes a level's own meat pickup vanish, a fault
that is fixed first). They are added when they work.

- Answer: **GO** (proposed)

## Q20. Say on the 0.4.0 and 0.5.0 release pages that they play no sound

Add one "Known issue" line to the published v0.4.0 page (v0.5.0 already has it): "plays no sound; fixed in 0.5.1".
Editing a release page publishes text.

- Answer: **GO** (proposed)

## Q21. Arm's length moves to v0.6.0

The arm's-length work grew beyond "small and safe" (Q13's condition for 0.5.1). It brings new guard rules (a guard that
is blocked feels it and walks on, guards step round you, a new wall check) and leaves open points: a crouched player one
step below a guard can no longer be caught, a guard waits in a narrow passage until you move, a player landing on a
guard from high up stays inside it. So 0.5.1 ships the sound and the starting gear only; the arm's-length work moves to
v0.6.0, where the open points are fixed and it is part of the combat redesign (Q14). The code is kept on its branch.

- Answer: **GO** (coordinator's decision under Q13; you can revert it)

## Q22. Main menu: a parchment map in book letters (v0.6.0)

You asked (2026-12-12): make the main menu more appealing: a real map rendered on parchment, medieval, not so clean,
with the pretty book letters (the blackletter font UnifrakturMaguntia the title already uses). Proposal: the menu shows a drawn map of the town and its three jobs (yard, mansion,
warehouse) on aged, stained, torn-edged parchment, generated by the game (no outside art); headings and menu entries
use the book-letter font with a coloured first letter; the controls stay as they are. This is a new feature, so it
comes in v0.6.0 (MINOR), not in the 0.5.1 fix release. Recorded as WISH-070.

- Answer: **GO** (proposed; you can revert it)

## Q23. Harp music in the main menu (v0.6.0)

You asked (2026-12-12): some harp music in the main menu. Proposal: a calm harp tune, synthesized by the game itself
(plucked strings, no recordings, so the audio rule "self-rendered or CC0" holds), looped without a hard cut, on the
music bus with its own volume, fading out when a job starts. Comes with Q22 in v0.6.0. Recorded as WISH-071.

- Answer: **GO** (you said "ok?" and the proposal follows it; you can revert it)

## Q24. One arrow kills a guard (v0.6.0, combat redesign)

You asked (2026-12-12): why do the guards die from one arrow? Today this is a rule, not a bug: a broadhead or fire
arrow kills a guard who has not noticed you (`rr_core` `ai/mod.rs:747`); an alert guard survives one hit. With a full
quiver this makes the bow too strong. Proposal: only a head shot kills an unaware guard; a body shot wounds (the guard
staggers, shouts and then hunts you, and a wounded guard is slower); an alert guard needs two or three body hits; a
guard who is hit reacts in the direction of the arrow. This changes agreed behaviour, so it comes with the combat
redesign (Q14) in v0.6.0. Recorded as WISH-072.

- Answer: **GO** (proposed; you can revert it)

## Q25. Shot arrows stay and can be picked up (v0.6.0)

You asked (2026-12-12): arrows shall stick where they hit, so you can pick them up later. Today a broadhead sticks
but is cleared after a few seconds, and blunt arrows drop and vanish (`rr_game` `arrows.rs`). Proposal: an arrow that
hits wood, earth, a target or a guard stays stuck there; an arrow that hits stone or metal drops to the ground; you
pick each one up with the use key and it returns to the quiver; about one in four breaks when it hits stone and cannot
be picked up; water, fire and poison arrows are used up; the stuck arrows are kept in the quicksave; at most 60 lie in a
mission, the oldest goes first. Recorded as WISH-073.

- Answer: **GO** (proposed; you can revert it)

## Q26. A textured dog (v0.6.0)

You asked (2026-12-12): make the dog textured, not just polygons. Proposal: the dog gets a fur texture (colour, short
fur strands, a lighter belly, dark nose and paws) and a smoother body with more polygons at the head and legs, made
like the guards' textures (generated by the game, or CC0 from ambientCG and listed in `SOURCES.md`); the same look in
the yard, the mansion and the warehouse; the frame time stays within the budget. Recorded as WISH-074.

- Answer: **GO** (proposed; you can revert it)

## Q27. Every item has its own look; a key is a key (v0.6.0)

You asked (2026-12-12): why are keys shown as a silvery flask? A key is a key, so design more in-game items. Why: every
mission item without its own model falls back to the same jar (`rr_game` `models/pickups.rs:107`); only the goblet,
the spoon and the purse have models. Proposal: an iron key with a ring bow and bit for each key, and its own model for
each mission item (candlestick, signet ring, ledger, letter with seal, jewel box, pouch of spice, dagger, map case);
the jar stays only for jars; a test fails when a mission item has no model of its own; the satchel screen (Q28) shows
each item's drawing. Recorded as WISH-075.

- Answer: **GO** (proposed; you can revert it)

## Q28. A satchel you open, and you decide what to eat (v0.6.0)

You asked (2026-12-12): how can I eat an apple or bread, do I have an inventory? Be creative, so I decide when I eat.
Today `H` eats from the satchel and the game picks the food; there is no screen. Proposal: `Tab` opens the satchel, a
leather bag drawn on parchment: food, keys, loot (with its value), arrows and tools in pockets, each with its drawing
and its one-line joke. You pick an item with the mouse or the keys and eat it with `E` (or drop it). The world keeps
running while the satchel is open, so it is a risk near guards. Eating takes a moment, the hands show it (gloved hands,
WISH-058), and a crunch is a small noise; an apple heals 5 and bread 10 as now; you cannot eat at full health. `H`
stays as a quick "eat the smallest food that is enough". The satchel has a weight limit: heavy loot makes you slower
and louder. Recorded as WISH-076.

- Answer: **GO** (proposed; you can revert it)

## Q29. Natural ground: bumpy and sloped (v0.6.0, may continue in v0.7.0)

You asked (2026-12-12): make the terrain not flat, bumpy and sloped, more natural. Proposal: the outdoor ground becomes
a height field with gentle slopes (up to about 15°), small bumps and hollows, puddles in the low places, ruts along the
roads and a raised bank along walls; the floors inside houses stay level; houses, props and lights stand on the ground
where it is (no floating, no sinking); the player, the guards and the dog walk on it, and slopes slow them a little;
guards still reach every patrol point (a test walks every route); sight lines can be blocked by a rise. Because the
change touches movement, guard paths and every placed object, a study comes first and the work may continue into
v0.7.0. Recorded as WISH-077.

- Answer: **GO** (proposed; you can revert it)

## Q30. Darker nights: more fog, more torches, light only where flames glow (v0.6.0)

You asked (2026-12-12): more fog, more torches, only light where the candles or torches glow. Proposal: the moon and
sky light drop to a faint blue so that open ground away from flames is dark (the light gem near its lowest); thicker
ground fog that drifts and glows around each flame; more wall torches and braziers along the routes, each a real light
that casts shadows and flickers; every flame can be doused (water arrow) or pinched (candles), so you make your own
dark paths; guards carry lanterns on some routes. A test checks the light level at points away from all flames stays
below the "hidden" threshold, and near a torch above "seen". The frame time stays within the budget: more shadowed
lights cost time, so the profiling run checks it. Recorded as WISH-078.

- Answer: **GO** (proposed; you can revert it)

## Q31. The maintenance cycle: branch coverage to 99 % (planned)

You asked (2026-12-12) for the full repository maintenance cycle, without mutation testing. 0.5.1 does the quick parts
(dependencies, Dependabot, docs, README and badges, root folder, release, cleanup). The cycle's gate of 99 % branch
coverage is far above the project's ratchet (93 %, now 94.07 %: about 150 more branches must be tested). Proposal: a
coverage stream in v0.6.0 raises it step by step, and the CI gate rises with each step until it reaches 99 %. Recorded
as WISH-079. No mutation badge until you say "now we do mutation testing".

- Answer: **GO** (proposed; you can revert it)

## Q32. Five real missions with a plot, plus the training yard (v0.6.0 to v0.8.0)

You asked (2026-12-12): develop more missions with plot, so there are five real missions plus the training one, and
review them: does the plot fit? Proposal: a story study now writes the campaign: one plot across five jobs (the
Mansion and the Warehouse stay as jobs 1 and 2, three new jobs follow), each with its client, target, twist, new
mechanic and level sketch, the cast that already exists (Mother Wrenna, Old Benedikt, Gerald) and the game's tone; a
fresh review checks that the plot fits the jobs already in the game and holds together. Then each new mission is
planned, red-teamed and built as its own stream, about one per release (v0.6.0 to v0.8.0), each with an autoplay
journey test like the two missions now. Recorded as WISH-080.

- Answer: **GO** (proposed; you can revert it)

## Q33. Neutral wording in docs/vision.md

The review found passages in `docs/vision.md` (your vision document) that describe how the project is made instead of
the game. Proposal: reword them neutrally ("the project shows what a small, test-first team can build"; "contributors
may prototype") and drop section 18. Done in 0.5.1, recorded in 0002.

- Answer: **GO** (proposed; you can revert it)

## Q34. The concept art pictures and their origin note

The four concept-art pictures in `docs/concept-art/` carry origin data inside the files (the image tool's name), and
`docs/provenance.md` says honestly how they were made. Proposal: keep both as they are, because removing an honest
origin note would hide where the pictures come from; the pictures are only reference art and are not in the game.
Alternative: remove the four pictures and their note from the repository.

- Answer: **keep them** (proposed; you can change it to "remove them")

## How the work is done (owner, 2026-12-12)

Plans first, then a revision of the plans (red team), then studies (small prototypes and measurements that answer the
open questions of the plan), and only then the implementation.

## Note

Adding Q2 to Q5 makes v0.6.0 bigger. If it gets too big, the plan moves the latest items to v0.7.0 and says so.

## Q35. Where the game keeps its saves

The game writes saves to `./saves` next to where it is started. A review (game #11) proposes the platform data folder:
Windows `%APPDATA%`, Linux `$XDG_DATA_HOME` or `~/.local/share`, under `rust_and_robbery/saves`. When only `./saves`
exists, the game reads it, so no save is lost. `--save-dir` stays. This changes documented behaviour.

- Answer: **GO for v0.6.0, not in 0.5.2** (proposed)

## Q36. The text when a save is refused

When a quicksave would not load back, the game shows "Could not save: save file content is invalid: the save would
not load back". "Content is invalid" sounds like a broken file on disk, but nothing was written and the old save
stays. Proposed text: "Could not save: the save would not load back. Nothing was written." (A review found that "Your last save
is kept" is wrong when the first quicksave of a mission is refused: there is no earlier save.)

- Answer: **GO for 0.5.2** (proposed; a text change with a test, no change to the save format)

## Q37. Split v0.6.0 into smaller releases

The v0.6.0 plan had four old streams and thirty new wishes: far more than the ten commits of your release cadence.
The old streams also started at v0.2.0 and v0.3.0 and now clash with the 0.5.2 code. Proposal (`plans/v0.6.0.md`, D61):
v0.6.0 "the look" (graphics presets, scanned textures, five more texture sets, clean quit, platform save folder, branch
coverage 95 %); v0.7.0 "the fight" (weapons, arm's length, combat redesign, arrows that wound and stay); v0.8.0 "the
satchel" (item models, satchel, gloved hands, sway, loot sounds, textured dog); v0.9.0 "the night" (darker nights,
moon, night sounds, horizon, menu map, harp, HUD); v0.10.0 "the houses" (carpets, weathered medieval houses, mission 3);
then natural ground, missions 4 and 5 and the quality work. Each release raises branch coverage by at least one point.
This moves mission 3 from v0.6.0 to v0.10.0 (WISH-080 promised one new mission per release from v0.6.0, WISH-040 five
missions by v0.8.0), and WISH-061, WISH-064, WISH-077 and WISH-078 out of v0.6.0. v0.6.0 is still large: about 60 commits on the release branch (recounted 2026-12-14, 41 so far; the many plan revisions and run records count too), about 72
when each stream commit counts and the merges do not. Leaving the save folder out would save only about 3, so the proposal keeps it. Also moved: lock picking (WISH-069) to v0.8.0, sound v2
(WISH-032) to v0.9.0, and the story parts, richer figures, water, glass and burning straw (WISH-039 to WISH-042,
WISH-047 to WISH-050) to after v0.10.0.

- Answer: **GO** (proposed; you can revert it)

## Q38. Profiling runs when the code did not change; the release tail

Your rule: a profiling run after every five commits. In v0.6.0 many commits change only documents (plan revisions,
records, the story). Proposal: when a run is due but the game code is the same as at the last run (no change under `crates/` or the toolchain file, and only version
lines in the Cargo files), the record says in one line
"code unchanged since Pn" with both commit IDs, instead of a new 20-minute measurement. A version bump alone counts as unchanged
(only the `version =` lines differ), so the release commits (bump, media) need no new run, as in 0.5.2. Any change to the code still gets a full run.

- Answer: **GO** (proposed; you can revert it)

## Q39. The release tail: tag on the media commit, gallery row after the tag

Your rules say "the last commit bumps the version" and "each public release adds its gallery row". In 0.5.2 the tag went
on the media commit after the bump, so the screenshots show the released version, and the gallery row came after the
tag, because it is taken from the published build. Proposal: keep doing both: bump, then media, tag on the media
commit; the gallery row is the first commit of the next release branch.

- Answer: **GO** (proposed; you can revert it)

## Q40: real sword and club swings with visible hands (2026-12-14)

Owner: "can you render real swings with the sword or with the club, so that we can see the hand animations also flying.
make a thought process. check how other games animate this. do research, then review and fix this for our game. it
shall look neat and nice."

The swing code exists on the old branch `wip/weapons` (sword cuts and thrust, blackjack strike, from v0.3.0) and is part
of v0.7.0 "the fight" (WISH-034, WISH-053, WISH-067; the gloved hands of WISH-058 stay in v0.8.0 by D61, except the hands on the weapon grips, which X1 brings forward).

Proposed answer (**GO**): now, while v0.6.0 runs, render the current swings of `wip/weapons` frame by frame (stills and a
short clip each) and write a swing study under `docs/design/`: research on how other games animate first-person melee
(wind-up, fast strike at about 60-70 % of the arc, follow-through, return; hands always on the grip; the arc readable on
screen), a review of our swings against it, and the fix list. The fixes are built test-first as the first stream of
v0.7.0, right after the v0.6.0 release, with a clip review before merge. v0.6.0 stays as planned.

- Answer: **GO**

## Q41: install the Mesa software renderer for the CI-like runs (2026-12-14)

The v0.6.0 studies S1 and S3 need Mesa's software Vulkan driver (lavapipe), the renderer the CI runners use. It is not
installed here (`pacman -Q vulkan-swrast`: not found). Installing it needs your password.

Proposed answer (**GO**): you run `! sudo pacman -S --needed vulkan-swrast` once. Done when
`ls /usr/share/vulkan/icd.d/lvp_icd.x86_64.json` shows the file. Until then the GPU parts run, and the Mesa parts wait.
If you prefer not to install it, the Mesa figures come from the first CI run of the quit branch instead (D66 allows
this: "the first CI run of the quit branch shows the real times").

- Answer: **GO**, done by the owner on 2026-12-14 (`vulkan-swrast` 1:26.2.7-1 installed; `lvp_icd.json` present).

## Q42. Sound check (2026-12-22)

May the sound check (WISH-021) record the silent output `rr_silent`, so that nothing plays on your speakers? Or do you
want to unmute and have the normal output recorded? Without an answer it is not run. 0.6.0 and 0.6.1 shipped with the
automated audio tests only, and their release notes say that this check is open.

- Answer: **GO** (owner, 2026-12-24): the check records the silent output `rr_silent`, so nothing plays on the speakers. It may be
  recorded now; it does not wait for an unmuted machine. (Before: **LATER**, owner, 2026-12-23.)

## Q43. Release numbers move up by one (2026-12-22)

Tonight's release has a new feature (harp music), so it takes 0.6.0. "The look" becomes 0.7.0 and every later planned release moves up by one.

- Answer: **GO** (proposed; you can revert it)

## Q44. A chest saved in the first moment of holding the key (2026-12-23)

Until now such a lid flew open loudly after a quickload, as docs/design/chests.md said. The fix keeps it closed: nobody holds the key after a load.

- Answer: **GO** (owner, 2026-12-24): keep it. The lid stays shut after a load, as shipped in 0.6.0.

## Q45. Do you like the harp? (2026-12-23)

0.6.0 plays a harp in the menu and, quietly, in a job (WISH-071). Start the game and listen in the main menu. Is the
tune right, and is it loud enough? `--no-music` turns it off.

- Answer: **GO** (owner, 2026-12-24): keep the harp as it is.

## Q46. Three README pictures show something slightly different (2026-12-24)

WISH-082 asked for an arrow in flight. In a still picture it is only a few pixels wide, so the README shows a drawn bow
aimed at the guard at the mansion gate instead. The guard on patrol carries a lantern, not a torch. The knock-out shows
the guard lying on the ground.

- Answer: **GO** (owner, 2026-12-24): the three pictures are fine as they are.

## Q47. A private folder name in three old commits (2026-12-24)

Three commits before 0.7.0 name a private folder of the work computer in review notes. It is no password or key, and the
files of today no longer have it. Removing it from the history means rewriting public commits and moving the tag
`v0.7.0`, which breaks existing copies of the repository.

- Answer: **GO** (owner, 2026-12-24): leave the history. No public commit is rewritten, and the tag `v0.7.0` stays where it is.

## Q48. Frame rates on a quiet computer (2026-12-24)

The figures of 0.7.0 were measured while other programs kept the computer busy, so single runs differ by up to a factor
of two ([graphics design, section 7](docs/design/graphics.md#7-results)). The medians meet every limit, but some single
pairs do not. A clean run needs the computer for itself for about two hours, with no other builds.

- Answer: **GO** (owner, 2026-12-24): one measuring run before 0.8.0, at a time when the computer is quiet (no other builds or
  runs).

## Q49. Which graphics preset is the default (2026-12-24)

The game starts with `high`. On the busy test computer that gave 18 to 33 frames per second, `low` 40 to 47. `low` has
no torch shadows and no soft corner shadows. The goal of 60 at `high` (WISH-047) is not reached yet.

- Answer: **GO** (owner, 2026-12-24): `high` stays the default. The work on speed comes after the quiet run of Q48.

## Q50. Choose the graphics preset in the menu (2026-12-24)

Today the preset is only a start option (`--quality`), and it is not saved. Proposal: a menu entry "Graphics" with the
four presets, saved with the profile.

- Answer: **GO** (owner, 2026-12-24): a menu entry "Graphics" with the four presets, saved with the profile, in a later
  release; planned for 0.8.0 (WISH-084).

## Q51. Quitting while the window is minimised (2026-12-24)

Since 0.6.1 a quit waits a moment for the graphics card. While the window is minimised or hidden, that wait can last
until you show the window again ([review record](docs/reviews/v0.6.1-quit.md), section 4). Proposal: study a time limit
of about two seconds. It changes agreed behaviour, so it needs your answer.

- Answer: **GO** (owner, 2026-12-24) for 0.8.0: a study of a time limit of about two seconds. The study sets the value.
- Studied (2026-12-24, [study record](docs/reviews/v0.8.0-quit.md)): no time limit. A quit in a minimised window ended
  within about 1 s on KDE, and a limit of 2 s made the game crash when you quit during the first seconds. The study
  also found a crash in 0.7.0 when you quit while the game still prepares its graphics; it is fixed as BUG-004: the quit
  now waits until the graphics card is done; after a cold start the game ended 10 to 13 s after the quit (0.7.0
  crashed 11 to 14 s after it). If you still want the time limit, write it here.

## Q52. Old and new save folder both hold saves (2026-12-24)

The game then uses the new data folder and leaves the old `saves` folder alone. Only a line in the terminal says so.
Proposal: one short notice in the main menu.

- Answer: **GO** (owner, 2026-12-24) for 0.8.0: one short notice in the main menu (WISH-085).

## Q53. When does mutation testing start? (2026-12-24)

Mutation testing changes the code on purpose to see whether the tests notice. You postponed it. The goal of the
maintenance cycle, a score of 80 %, is therefore not measured for any release so far.

- Answer: **GO** (owner, 2026-12-24): after 0.8.0 is published, not before. It still starts only when you write "now we do
  mutation testing"; you have not written it yet.

## Q54. Open points of the story (2026-12-24)

[The story design](docs/design/story.md#17-the-owners-decisions), section 17, asked for your decision before the
job that needs it is built. Change single letters if you like only some.

- a) With free choice on, the yard and jobs 1 and 2 stay open in any order; job 3 opens after them, then job 4, then 5.
  This changes WISH-036.
- b) New names: Eberhard and Ludolf Krähenfeld, Anselm Dürr, the Weidenhof.
- c) Old Benedikt is the client of job 5.
- d) Job 2 counts as harder than job 1.
- e) "Guards" in WISH-039 means armed people.
- f) Lock picking (WISH-069) also opens doors and cages, not only boxes.
- g) Eberhard died a natural death; it was no murder.
- h) An item shows its line of text when you pick it up and in the satchel.
- Answer: **GO** (owner, 2026-12-24) for a) to h). Recorded in [the story design](docs/design/story.md#17-the-owners-decisions),
  section 17.

## Q55. The next release: the fight (2026-12-24)

Proposal: 0.8.0 brings weapons that swing and connect, guards who keep arm's length, gloved hands, the bow fix and the
new combat rules. The plan, its review and the studies come first. The satchel (0.9.0) and the darker nights (0.10.0)
follow.

- Answer: **GO** (owner, 2026-12-24). The plan is [plans/v0.8.0.md](plans/v0.8.0.md).

## Q56. The fight in two steps (2026-12-24)

You accepted "the new combat rules" for 0.8.0 (Q55). All of it is about 40 commits, four times your cadence of a release
after about every tenth commit. Proposal: 0.8.0 brings the swings, the bow fix, guards at arm's length, blows that
connect, the hands on the weapon grips and the cleaned pictures (about 27 commits). A second step, v0.9.0 "the fight,
part 2", brings the guard attacks with wind-up, strike, recovery and blocking (WISH-068; its design stays in 0.8.0),
arrows that wound (WISH-072), varied falls (WISH-066) and arrows that stay (WISH-073). The satchel becomes v0.10.0, the
night v0.11.0 and the houses v0.12.0, as in Q43. Other choices: everything in 0.8.0, published later; or 0.8.0 after the
swings and the small items only. With the cut, the check of WISH-067 asks for a flinch or today's fall, because the
varied falls come in v0.9.0.

- Answer: **GO** (decided 2026-12-25, on the owner's word) for the cut, as v0.9.0 "the fight, part 2"
- Overtaken in one point by Q67 (2026-12-25): blows that connect and the hands on the weapon grips come in v0.9.0.

## Q57. Weapons first, other items with the satchel (2026-12-24)

"Splendid items and weapons" (WISH-053): 0.8.0 reviews and fixes the weapons in your hand and the arrows. The pickups
and tools get their look with their own models (WISH-075) in the satchel release, v0.10.0.

- Answer: **GO** (decided 2026-12-25, on the owner's word)

## Q58. Which gloved hands come in 0.8.0 (2026-12-24)

You read "gloved hands" for 0.8.0 (Q55). Proposal: in 0.8.0 the hands hold every weapon: the sword, the blackjack and
the bow, with the right hand at the arrow's nock. The hands that pinch candles and open chests (WISH-058) come with the
satchel, v0.10.0.

- Answer: **GO** (decided 2026-12-25, on the owner's word)
- Overtaken in one point by Q67 (2026-12-25): the hands on the weapon grips come in v0.9.0, not in 0.8.0.

## Q60. Studies before the fight, pictures before the studies (2026-12-24)

Your rule says "implement only after the studies". Proposal: each fight stream waits for the study that answers its
questions (the combat design, the port list, the guard distances, the swept blow, the quit limit), and fight work done
earlier stays on its branch until then. The cleaned README pictures and the graphics menu change no combat rule and need
no study, so they may be merged as soon as they are reviewed; the pictures are then published at once.

- Answer: **GO** (decided 2026-12-25, on the owner's word)

## Q61. The blackjack reach and the yard route (2026-12-24, reworded after the third review of the design)

The new blows land where the weapon meets the body, at the moment it meets it. The blackjack lands 0.23 s after you press
the key. Today it hits at the press, up to 1.85 m away (1.87 m crouched), in a wide cone of ±53°.

Proposal for 0.8.0: the blackjack reaches 1.5 m on the ground at every height, in an arc of ±30°, and the arm is
stretched in the swing so you see it reach that far
([combat design, section 4.2](docs/design/combat.md#42-reach-and-arc-090-k1)).
A patrol walks on at 1.4 m/s during those 0.23 s. So, to knock out a patrol who walks away from you, you must press
within:

| You | 0.8.0 (1.5 m, ±30°) | Today (±53°) | 0.8.1 (±53°, at the blow) |
|---|---|---|---|
| stand still | 1.18 m | 1.85 m | 1.53 m |
| follow him crouched | 1.55 m | 1.87 m | 1.92 m |
| walk after him | 1.87 m | 1.85 m | 2.22 m |
| guard standing at his post | 1.50 m | 1.85 m | 1.85 m |

Walking after him works as today. Following crouched, you must come about a third of a metre closer, which takes about
1.6 s more behind him. Standing still, you must let him come about two thirds of a metre closer. The same reach from
standing still would need a 2.2 m blackjack.

Added on 2026-12-25, after the review of the blows that land: "today" above is v0.7.0, which hit at the press. Since
0.8.0 the blow lands 0.23 s after the press, and 0.8.1, which you play now, judges its 1.9 m cone (1.85 m on the
ground standing, 1.87 m crouched) at that moment. The last column shows it. Against 0.8.1 every row is about 0.35 m
shorter, so the blackjack from behind gets harder in 0.9.0: a crouched follower needs about 1.8 s more behind the
patrol. The 0.8.0 column now ships with 0.9.0 (Q67), and its arc grows by the guard's body (Q72).

The scripted run through the training yard strikes the straw dummy from 1.0 to 1.6 m away. With 1.5 m, its stop moves
0.2 m closer (0.8 to 1.4 m), so every blow lands with 0.1 m to spare. The study of the swept blow (S4) measures the reach
from the tip within 5 cm; if the tip comes out shorter, the pose leans further or the stop moves closer again.

- Answer: **GO** (decided 2026-12-25, on the owner's word) for "the blackjack reaches 1.5 m at ±30°, the arm stretched; the yard stop 0.2 m closer".
  Other choice: a longer reach than the swing shows (about 2.2 m to match today for a player who stands still).
- Overtaken in one point by Q67 (2026-12-25): the reach, the stretched arm and the yard stop come with blows that
  connect in v0.9.0, not in 0.8.0. 0.8.0 keeps today's cone, judged at the contact.

## Q62. Who dies from one sword blow (2026-12-24)

Today a sword blow kills every guard who is not hunting you, even one who is looking straight at you while he
investigates a noise, or who has just felt a blackjack from the front. That makes a silent cut from the front the fastest
way in. Proposal for 0.9.0: a sword blow kills at once only a guard who is not hunting you and does not see you at that
moment; a blade in the back stays deadly. A guard who sees you is wounded, shouts and fights. 0.8.0 keeps today's rule.
This changes agreed behaviour ([combat design, section 8](docs/design/combat.md#8-damage-wounds-and-knockouts-090-wish-072)).

- Answer: **GO** (decided 2026-12-25, on the owner's word)
- Note (2026-12-25, [plan v0.9.0](plans/v0.9.0.md), revision 2, D1): this rule comes in **0.10.0** with the wound points
  (WISH-072), not in 0.9.0, because it needs the guard's sight at the moment of the blow. 0.9.0 keeps today's rule.
  The answer stands.
- Note (2026-12-26): Q78 asks whether a guard who sees you only faintly in the dark counts as not seeing you. Decided
  GO: no, this answer stands as agreed. It is built in [plan v0.10.0](plans/v0.10.0.md).
- Note (2026-12-26, [plan v0.10.0](plans/v0.10.0.md), revision 5): "sees you" here means a guard who is awake. A
  sleeper who is neither bumped nor hunting counts as not seeing you, so a sword kills him from every side (Q83). The
  answer stands.

## Q63. Sprint stays free; a drawn bow slows you (2026-12-24)

Today sprinting costs no stamina; only the bow uses it. The combat design keeps it so: running away is meant to work
(5.5 m/s against a guard's 3.8 m/s). But today you can also walk backwards at full pace with a drawn bow and shoot a
guard who walks after you. Proposal for 0.9.0: within 2 m a guard runs after a player who backs off, he follows a step
while he winds up and strikes, and a drawn bow slows you to crouching speed (1.6 m/s), so walking backwards and shooting
no longer wins a fight for free ([combat design, section 4.6](docs/design/combat.md#46-moving-with-a-drawn-bow-0100)).
This changes how the bow handles.

Free sprint still leaves one loop open (corrected 2026-12-24 after the second review of the design): you draw while you
back away, loose as the guard winds up, and sprint out of his reach before his blow lands (0.75 s from his wind-up to
his blow, against 0.6 s to draw). That gives about one arrow every 1.4 s against a lone guard, without being hurt; three body
hits drop him, and each hit is a shout that calls other guards. A sprint that costs stamina would close it, but running
away would then work less well. In 0.8.0, as today, a player who walks backwards can also cut a lone guard twice
without being caught; the guard's parry closes that in 0.9.0 ([combat design, section 12](docs/design/combat.md#12-difficulty-in-numbers)).

- Answer: **GO** (decided 2026-12-25, on the owner's word) for both: sprint stays free, and a drawn bow slows you in 0.9.0. The archer loop goes to the
  study of the 0.9.0 numbers, which may come back to you with it.
- Note (2026-12-25, [plan v0.9.0](plans/v0.9.0.md), revision 2, D1): the drawn bow that slows you, the guard who
  follows a player who backs off and the decision on the archer loop come in **0.11.0** with the guard attacks (WISH-068), not in
  0.9.0. Sprint stays free. The answer stands.
- Note (2026-12-26): the study of the numbers came back with the archer loop as Q77. Decided GO: it stays a known
  limit, with no new rule. Q81 proposes that the drawn bow slows you from 0.10.0, one release earlier.

## Q64. Pieter's first post moves 2 m (2026-12-24)

In the warehouse, Pieter walks a round of two posts on the upper floor. His first post lies in a corner that his own
desk closes off. Until now he reached it only by walking through the desk, because guards upstairs planned their way
on the grid of the ground floor (BUG-005). Now each guard plans on the grid of his own floor, so he can no longer reach
that post. Proposal: his first post moves 2 m north, from (10.75, −4.75) to (10.75, −6.75), out of the corner; the
second post stays. In a test run of 150 s he reached 26 posts and walked 136.5 m (before: 23 posts and 145 m, through
the desk). This changes a guard route.

A save keeps each guard's round, so a quicksave from 0.7.0 still holds the old post. After such a load the post moves to
the nearest place Pieter can reach (tested).

The same rule moves one post of Bruno in the mansion: his library post lies behind a door that guards never pass. His
round now ends beside the library door, in the hall. Guards also skip a post on another floor and walk the posts of their
own floor.

- Answer: **GO** (decided 2026-12-25, on the owner's word)

## Q65. Fire arrows in the warehouse (2026-12-24)

Fire and poison arrows are built: each has its own key (6 and 8, from v0.8.0), and a fire arrow glows. No level holds
one: the mission kit and the quiver that can be picked up hold broadhead, water and blunt arrows only. Proposal for 0.9.0: place
a few fire arrows in the warehouse, to be found there. Poison arrows stay unplaced for now.

- Answer: **GO** (decided 2026-12-25, on the owner's word)

## Q66. Guards stay on their own floor (2026-12-25)

Three guards have a post on another floor: Bruno (the gallery, in the mansion), Ottilie (the cellar, in the mansion)
and Lorenz (two posts in the loft, in the warehouse). No guard can climb a stair on the walk grid. In 0.7.0 each of
them stood still for good below that post after the first lap; Ottilie stood at the foot of the servants' stair.

In 0.8.0 each of them skips the post on the other floor and walks the posts of his own floor. Bruno walks the hall,
Ottilie walks between her two kitchen posts, and Lorenz walks the warehouse hall, from beside his desk to the foot of
the stair. This changes two routes of [the mission design](docs/design/missions.md):

- **The Kitchen Door (mansion).** The design says "time it while she is in the cellar". Ottilie no longer goes to the
  cellar. Her post at (10.25, 1.75) is about 1.8 m from the kitchen door. The player slips in while she walks to her
  other post, 5 m away, or stands there. The route is listed as no-knockout; that it still is, is not checked
  in a game run.
- **Ewald's Nail (warehouse).** The design says "take the office key and the purse while Lorenz is upstairs". Lorenz
  no longer goes upstairs. His first post is beside his desk and his third at the foot of the stair this route climbs.
  The player takes the key and the purse while he stands at the stair, and climbs while he is back at his desk. The
  timing is not checked in a game run. This route was never claimed as no-knockout.

Bruno no longer crosses the gallery, so the front-gate route meets him only in the hall.

- Answer: **GO** (decided 2026-12-25, on the owner's word): keep it for 0.8.0. Guards who walk stairs become a wish for 0.9.0.

## Q67. What ships in 0.8.0, what waits for 0.9.0 (2026-12-25)

You accepted Q55: 0.8.0 brings weapons that swing and connect, guards at arm's length, gloved hands, the bow fix and the
new combat rules. Q56 cut that into two steps. On 2026-12-24 you wrote "get all done and fixed. and a new release on
github". Since 0.7.0 there are 48 commits (without merges), about five times your cadence of a release after about
every tenth commit. So 0.8.0 ships what is built ([plan v0.8.0](plans/v0.8.0.md), decision D17). This departs from
Q55 in these points.

Ships in 0.8.0: the ported sword and blackjack swings, the drawn bow, arrows on 4 to 8 and the glowing fire arrow; the
lower sword at rest with a thin trail; the bow string fix (WISH-054); guards at arm's length, with a raised arm, and
guards who plan on their own floor (WISH-057, BUG-005); the Graphics page, the old-saves notice and the quit fix; the
clean README pictures.

Moves to 0.9.0 "the fight, part 2":

- blows that land where the swing meets the guard (WISH-067), with the blackjack reach of Q61;
- the gloved hands on the weapon grips (WISH-058, Q58);
- the diagonal cuts, the speed curve and the hit stop of the swings (WISH-034);
- the weapons part of WISH-053 (the look list and the clips of each weapon, Q57);
- the check of the sword and blackjack glitches (BUG-002).

- Answer: **GO** (decided 2026-12-25, on the owner's word) for "0.8.0 ships what is built; the five points above move to 0.9.0". Other choice: hold
  0.8.0 until they are built.

## Q68. The rest of the fight in two more releases (2026-12-25)

0.9.0 "the fight, part 2" brings blows that land where the swing meets the guard, gloved hands on the grips, diagonal
cuts with a hit stop, fire arrows to find in the warehouse and guards who pass narrow doors
([plan v0.9.0](plans/v0.9.0.md)). That is about 19 commits, nearly twice your cadence of a release after about every
tenth commit. The rest of the fight is about 24 more commits (estimate). Proposal: two more releases, each one you
can feel.

- **0.10.0 "the fight, part 3":** one arrow no longer kills every unaware guard, a head shot does and a body shot wounds
  (WISH-072); shot arrows stay and can be picked up (WISH-073); guards walk stairs to their posts again (WISH-086).
- **0.11.0 "the fight, part 4":** guards attack with a wind-up you can see, strike, recover, parry, and you can block
  (WISH-068); fallen guards fall in different ways (WISH-066).

So the satchel becomes 0.12.0, the night 0.13.0 and the houses 0.14.0. This changes the release plan. Two wishes come
one release later than you were told: WISH-072 (a Must) was promised for 0.9.0 in Q56, and WISH-086 for 0.9.0 in
Q66; both move to 0.10.0, because their numbers are not yet checked and they change what a save holds.

- Answer: **GO** (decided 2026-12-25, on the owner's word). Other choice: one release 0.10.0 with all of it (about 24 commits, published later), the
  satchel 0.11.0.
- Note (2026-12-26): Q82 proposes that guards who walk stairs (WISH-086) come in 0.11.0, not 0.10.0. The rest of this
  answer stands.

## Q69. The quiet frame-rate run, if the computer is never quiet (2026-12-25)

You asked for one frame-rate run on a quiet computer (Q48). It did not happen before 0.8.0, because the computer was
busy all night. For 0.9.0 it starts when the computer is quiet (the 5-minute load below 1.0 and no build running) or
when you say the computer is free. Proposal: if neither happens within 24 hours after the release batch passes its
pipeline, 0.9.0 ships without the run, the release report says so, and the run moves to 0.10.0. This changes Q48.

- Answer: **GO** (decided 2026-12-25, on the owner's word)

## Q70. The blackjack's reach and what you see (2026-12-25)

The cosh reaches 1.5 m (Q61), but the drawn blackjack's head reaches only about 0.90 m in front of you (study of
0.8.0). Wish WISH-067 asks that a blow lands where the weapon is seen to meet the guard, within 5 cm. Proposal: with
the cosh the view steps forward a little at the moment of the blow, as far as a study measures; if a gap is still left,
it stays a known limit with its figure, and the cosh keeps its 1.5 m. This changes the check of WISH-067 for the cosh
if a gap is left.

- Answer: **GO** (decided 2026-12-25, on the owner's word). Other choice: the cosh reaches only as far as its head is seen, and the yard stop moves
  closer to match.

## Q71. Guards walk through the narrow doors (2026-12-25)

Every inner door of the two missions is 1.0 m wide. Until now no guard could walk through one: the walk grid had no
free cell in such a doorway (BUG-006, the same since 0.7.0). From 0.9.0 guards pass these doors in both directions. The
fix moves the cells of the walk grid by half a cell; walls, furniture and the guard's body keep the same distance. This
changes how guards move in the houses:

- **Bruno (mansion)** walks into the library to his post again, as [the mission design](docs/design/missions.md) always
  planned. His round takes about 33 s instead of 23 s; about 10 s of it are in the library. In 0.8.0 his library post
  counted beside the library door, in the hall (Q64). On the front-gate route, take the love letters while he is in the
  hall. That timing is not checked in a game run.
- **A search or a chase crosses the rooms of the ground floor.** Until now the library, the dining room, the steward's
  room and the kitchen were safe from a guard in the hall, and the cook could not leave the kitchen. Now Bruno can follow
  you into every one of these rooms, and Ottilie can follow you from the kitchen into the hall, and through the pantry
  into the steward's room.
- **Rooms with one way out.** The dining room and the guest room have one doorway a guard can use. Caught inside,
  hide in the dark until the search ends. The library has a second way out since BUG-008 (Q73): from inside, F draws
  the bolts of its garden doors. Once they are open, guards walk through them too. Measured at nine alarm spots with the thief out of play: searching guards stood in these
  doorways at most 1.9 s at a time and 4.7 s in all, and were back on their rounds within 90 s. Two guards who meet
  head-on in a doorway both cross and give way at most 3.0 s. The worst case, about 40 s (a search of 25 s and 15 s on
  guard), comes from reading the code, not from a game run.
- **Albrecht Fuchs**, once awake, can leave his bedroom: to the gallery and the guest room, and into the study and the
  maids' room once you hold the study key, which opens both doors. Until now he stayed in his bedroom. The Walnut Tree
  route does not take that key.
- **Pieter (warehouse)** can follow you out of the office into the loft once you hold the office key, which opens the
  office door. The Dirty Skylight route does not take that key. But the gap between his desk and the south wall is open
  to him again, as in 0.7.0, and his search now reaches it.
- **Gaps behind furniture.** Some gaps of 1.0 m between furniture and a wall open too, so a search reaches them: behind
  the steward's desk, west of the library shelves, beside the servants' stair, a strip of the cellar, by the kennel,
  beside the study shelf, behind the tea chests in the warehouse hall, and behind Pieter's desk.
- **The Dirty Skylight run of the autoplay changed.** It raised 2 alarms in the 0.8.0 test run. The scripted player now
  acts at a fixed place in each frame, so the test run and the built game play the same run; before, the built game
  counted 2 alarms where the tests counted 1. The run no longer hangs on the rope in Pieter's view: it backs off the
  foot of the rope, waits on the dark office floor until Pieter walks his round again and Matthias walks west, then
  climbs out without a stop. It raises 1 alarm in both: Pieter, 2 m away at the end of his beat, hears the last step of
  the climb down by the office floor and then sees the thief at the lit desk. A step on the office floor carries about
  3.3 m, and the foot of the rope lies within that of nearly all of Pieter's beat, so a run without an alarm needs
  several timed waits; the autoplay does not try. At the top of a rope, a ladder, a pipe or a tree, the step off
  threw the thief up and he landed loudly (since 0.1.0); this is fixed in 0.9.0 (BUG-007).
- Rounds that do not change: Ottilie and Pieter keep to their rooms on their rounds (Ottilie about 10.8 s, Pieter about
  11.5 s, as in 0.8.0), and Lorenz, Matthias and the guards outdoors have no inner door on their rounds.
- A quicksave from 0.8.0 or 0.7.0 sends each guard on the round of the level data, found by his id, so Bruno walks
  into the library again after such a load. A guard whose round is not in the level data, such as Gerald past the
  gate of the yard, keeps the round of the save.

- Answer: **GO** (decided 2026-12-25, on the owner's word): guards use the inner doors from
  0.9.0. Other choices: let only Bruno's round use the library door and keep chases out of the side rooms (a new rule
  for doors), or keep 0.8.0 as it is.

## Q72. A blow that crosses a body hits it (2026-12-25)

The new blows of 0.9.0 hit a guard only when his middle lies in the blow's arc: ±50° for a cut, ±15° for a thrust and
±30° for the blackjack. Close in front of you a guard is wide, so his body can fill the crosshair or the blade's way
while his middle lies outside the arc. Then a thrust missed a lone guard 0.8 m away at 15° to 22°, and a cut missed one
0.6 to 0.8 m away at 52° to 75°. The wide cone of 0.8.1 (±53°) hit both.

Proposal: a blow hits a guard when any part of his body lies in the arc. His body reaches 0.3 m to each side of his
middle, so the arc grows on both sides by the angle those 0.3 m cover:

| Distance on the ground | 0.6 m | 0.8 m | 1.0 m | 1.2 m | 1.5 m |
|---|---|---|---|---|---|
| The arc grows by | 30.0° | 22.0° | 17.5° | 14.5° | 11.5° |
| Cut (±50°) | ±80.0° | ±72.0° | ±67.5° | ±64.5° | ±61.5° |
| Thrust (±15°) | ±45.0° | ±37.0° | ±32.5° | ±29.5° | ±26.5° |
| Blackjack (±30°) | ±60.0° | ±52.0° | ±47.5° | ±44.5° | ±41.5° |

The reach stays as agreed and is still measured on the ground from your middle to his: 1.6 m for a cut, 1.75 m for a
thrust, 1.5 m for the blackjack. So a guard whose middle stands 1.65 m away is out of a cut's reach, although his body
comes within 1.35 m. The first guard the blade
meets still takes the blow, and a guard in front still shields the one behind him. A guard whose middle lies beyond the
edge of a cut, with his body reaching over it, is met while the blade stands at that edge: at the start of the cut or at
its end. The same holds for the straw dummy.

Two limits came from the second review of the blows that land (2026-12-25):

- Close in, the arc grows by no more than 30°, as much as for a guard 0.6 m away, where two bodies touch. Leaning
  brings your eye nearer than that to a guard beside you; without the limit a cut or the blackjack would hit him behind
  your shoulder.
- A thrust or the blackjack takes a guard whose middle lies in the arc before a nearer guard whose body only reaches
  over its edge. So a knock-out aimed at the guard under the crosshair does not land on the face of the guard beside
  him, who would then be startled. Of two guards who only reach over the edge, the nearer takes it.

- Answer: **GO** (decided 2026-12-25, on the owner's word to answer open questions). Other choice: keep the arc for the
  middle only, so that a blow which visibly crosses a guard at close range can miss.

## Q73. The doors that only a link crosses open (2026-12-25)

Four doors of the mansion are marked in the level data as crossed only by a link: the front gate, the front door, the
kitchen door and the library's garden doors. In the game each one is a shut door that nobody can open, and nothing on
screen says so (BUG-008, the same since 0.2.0). So two routes of [the mission design](docs/design/missions.md) cannot be
played: The Kitchen Door stops at the kitchen door, and Gustav's Gate stops at the front gate and cannot leave by the
front door. The Walnut Tree route and the warehouse are not affected.

Proposal: you open such a door with the use key from the side the design allows. A notice says what you did, and the
door stays open until a restart, like a door opened with a key.

- The kitchen door opens from both sides: it is left on the latch for the cat.
- The front door and the garden doors open from inside only: they are barred and bolted.
- The front gate opens from both sides, as Gustav's gate. It groans, so Gustav comes to look. Getting past him quietly
  is a question of its own (Q74).
- Guards may walk through a link door once you have opened it, as through a door opened with a key.
- Looking at such a door shows what it is, in the style of key doors and chests: "Open the kitchen door (on the latch)",
  or "Open the front door (barred from the inside)" on the far side of a one-way door. Opening it shows a notice, for
  example "Left on the latch for the cat. The cat will get the blame.", and makes the noise of a door.
- A save keeps an opened link door open. Its id goes into the list of open doors that saves already have
  (`open_doors`), so the save version stays 4. A save of 0.8.0 or earlier names no link door, so all four load shut.
  0.8.x reads that list only for the yard's swinging doors, so it ignores the new ids (read from the code of
  `v0.8.0`, `savegame.rs` line 618; not tried with a 0.8.x build).

- Answer: **GO** (2026-12-25, on the owner's word to answer open questions), with two changes to the first proposal: a
  save keeps an opened link door open instead of shutting it on a load, and each such door tells the player what it is
  and gives a notice after opening. Built for 0.9.0 on `wip/doors`.
- Other choices: keep the doors shut and take the two routes out of the mission design; or let the thief pass only by
  the link, as a step through a door that is never seen open.

## Q74. A quiet way past Gustav (2026-12-25)

Since BUG-008 is fixed, the front gate opens, and Gustav's Gate can be walked through the real doors. But no quiet way
past Gustav is known. He stands 1.25 m inside the gate, and a crouched step on the cobbles reaches him within about
4.6 m. A noise thrown far down the street does not reach him through the wall; a blunt arrow into the court turns him
for about 5 s, but he does not walk over to look. In a study on 2026-12-25 he raised the alarm in all seven tries:
three sneaks through the gate after an arrow into the court, and four approaches from behind for the cosh. The mission
design promises "Gustav is distracted by anything, including weather".

Proposal: Gustav walks over to look at a noise he hears, as other guards do, instead of only turning to it: a blunt
arrow into the court then sends him a few metres from the gate, and the thief slips through behind him. Built test
first, with a game test that passes him without an alarm, for 0.9.0 after the door work.

- Answer: **GO** (2026-12-25, on the owner's word to answer open questions), built for 0.9.0 on `wip/doors` as BUG-009,
  with one change to the proposal: only a lure sends him, and not as far as he likes. A lure is a blunt arrow that lands,
  a thrown or dropped thing or a door, heard in the open on his floor while he is on his round. He walks at most 8 m from
  his posts, looks around for 4 s and goes back; on the way back, until he is on his round again, a lure only turns him
  (while he still looks around, a noise moves his look, as for every guard, never beyond the 8 m). Matthias, the
  warehouse sentry, follows the same rule on the roof. A study before the fix corrected the question in one point: an
  arrow within about 8 m of Gustav already sent him to look; one 8.3 to 11.4 m off only turned him. Checked by the game
  test `a_blunt_arrow_into_the_court_draws_gustav_off_and_the_thief_slips_past`, red before the fix.
- Other choices: a softer strip of ground by the gate (earth instead of cobbles); or leave him as he is and tell in the
  mission design that the cosh, after an alarm, is the way in.

## Q75. Where the cut is fastest (2026-12-26)

Q67 moved the speed curve of the swings to 0.9.0. The swing study (X7) asks for the fastest moment of each cut at 60
to 70 % of its arc, with the contact at that moment. Since 0.9.0 a cut lands on each body when the blade of the rules
passes him, and that blade sweeps the arc at an even pace ([combat design](docs/design/combat.md), section 4.2). The
drawn cut follows that blade (section 8 of the [swing study](docs/design/melee-swings.md)), so its key pose stands at
50 % of the arc, where the blade crosses the middle of the view. Measured on the drawn cut, its point is fastest at
0.37 of the arc time on a cut from the right and at 0.64 on a cut from the left. So the agreed check of X7 (0.6 to 0.7)
is not met.

Proposal: the cut keeps its key pose and its rule blade at 50 % of the arc, because the drawn blade is then where the
blow hits. A quick click reaches the key pose 0.195 s after the press.

- Answer: **GO** (decided 2026-12-26, on the owner's word to answer open questions). You can change it like the others.
- Other choice: the key pose at 65 % of the arc (0.2175 s after a quick click), as X7 planned. The drawn point would
  then stand about 0.2 of the half picture away from the blade that hits, and it needs `SLASH_CONTACT` 0.65 and a new
  bound in section 8 of the swing study.

## Q76. Does a head shot drop a guard who is already fighting you? (2026-12-26)

Your words for WISH-072: "a head shot kills". From 0.10.0 an arrow in the head kills every guard, also one who is
hunting or fighting you, as long as a broadhead or fire arrow leaves the bow at three quarters of a full draw or more
(0.45 s of the 0.6 s draw). A quicker shot at a guard who already knows about you glances off and only startles him; a
guard who has not noticed you dies from a head shot at any draw ([combat design](docs/design/combat.md), section 8).

The study of the numbers found one weakness: the bow is steady, so a player who aims well can hit the heads of two or
three guards who run at him from 10 m before they reach him. Three guards are then not death for an archer, as they are
for a swordsman.

Proposal of the study (not taken): a head shot kills a guard who has not noticed you; a guard who is hunting you takes
4 points from it, so two head hits, or a head and a body hit, drop him. Then three guards who come at an archer reach
him.

- Answer: **GO** for your own words (decided 2026-12-26, on your word to answer open questions): a head shot kills,
  also a guard who is fighting, with the draw rule above. The weakness stays a known limit in the combat design
  (sections 8 and 15).
- Other choice: the proposal above (4 points from a head shot on a hunting guard).

## Q77. The archer loop stays open (2026-12-26)

Sprinting stays free (Q63). So once guards attack (0.11.0), a player can draw while he backs off, shoot, and sprint out
of a lone guard's reach before his blow lands: one arrow about every 1.0 to 1.4 s. Three body hits drop the guard; that
takes 12 to 16 m of open floor and makes three shouts, which call every guard within 15 m.

Proposal: keep it as a known limit and add no rule. A lone guard may be beaten this way; closing the loop would need a
sprint that costs stamina, and then running away would work less well.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions).
- Other choice: sprinting costs stamina, which closes the loop and makes running away harder.

## Q78. Does a guard who barely sees you count as not seeing you? (2026-12-26)

You agreed in Q62 that a sword blow from the front only wounds a guard who sees you, even faintly. In the dark a guard
who faces a crouched player sees him very faintly and only bumps into him after about 22 s; under Q62 a frontal blow
then wounds him, and he shouts. A threshold (a faint sighting counts as unseen) would let that blow kill, but it would
also let a guard who is looking into a noise, or who was just startled, die from the front, which Q62 was made to stop.

Proposal: keep Q62 as agreed. A blade in the back still kills.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions). Built in 0.10.0
  ([plan v0.10.0](plans/v0.10.0.md)).
- Other choice: a faint sighting (strength below 0.2) counts as unseen.

## Q79. Is a wall at your back an answer to three guards? (2026-12-26)

From 0.11.0 guards take places round you in a fight: two stand opposite each other, three about a third of a circle
apart. In a corridor with room behind you they cannot, so they stay in front of you, and an average player who steps
back beats three of them in about half of the modelled fights. With your back right against a wall you cannot step back
at all; that case was not modelled.

Proposal: accept the corridor as the player's answer to a crowd, and measure the wall case in the game once guards
attack (0.11.0), deciding then.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions).
- Other choice: model the wall case now, before guards attack, and decide before 0.11.0 is planned.

## Q80. Do guards follow you up and down stairs in a chase? (2026-12-26)

From 0.10.0 guards walk stairs on their rounds (WISH-086): Bruno crosses the gallery again, Ottilie goes down to the
cellar and Lorenz walks the loft. Your wish asks for rounds only. A guard who also chases you up a stair takes away
today's way out of a fight, running up a stair; and the guards' answer to a player they cannot reach (they call for help
and back off out of sight) comes only in 0.11.0.

Proposal: in 0.10.0 guards use stairs on their rounds and on the way back to them. A guard who hunts you stays on his
floor and stops at the foot or the top of the stair, as today. Chases across floors are decided with the guard attacks
in 0.11.0.

- Answer: **GO** (proposed 2026-12-26; holds unless you change it).
- Other choice: hunting guards follow you up and down stairs from 0.10.0.
- Note (2026-12-26, [plan v0.10.0](plans/v0.10.0.md), revision 2): with Q82 guards walk stairs from 0.11.0, so this
  answer applies from 0.11.0. The answer stands.

## Q81. The drawn bow slows you from 0.10.0 (2026-12-26)

You agreed in Q63 that a drawn bow slows you to crouching speed (1.6 m/s), and the plan of 0.9.0 put that into 0.11.0.
From 0.10.0 a guard wounded by an arrow or a cut is slower (WISH-072): at most 2.85 m/s instead of 3.8 m/s. Without the
slow bow, a player who walks backwards at 3.0 m/s with a drawn bow stays ahead of a wounded guard for ever and shoots
him down.

Proposal: the slow bow comes in 0.10.0, together with the slower wounded guard. The guard who runs at you while you
hold a drawn bow near him comes with the guard attacks in 0.11.0.

- Answer: **GO** (proposed 2026-12-26; holds unless you change it).
- Other choice: keep the slow bow in 0.11.0, and the wounded guard keeps his full speed until then.
- Note (2026-12-26, [plan v0.10.0](plans/v0.10.0.md), revision 2): 1.6 m/s is the most you move with a drawn bow, at a
  sprint and on a ladder too, in any direction. A check of the plan found that a sprint backwards would otherwise still
  reach 2.9 m/s. The answer stands.

## Q82. Guards walk stairs in 0.11.0, not 0.10.0 (2026-12-26)

In Q66 and Q68 guards who walk stairs to their posts (WISH-086) were put into 0.10.0. The plan for 0.10.0 then counted
about 16 commits, twice your cadence of a release after about every tenth commit. A check of the plan found that the
stairs are the least ready part: today a guard's floor is known only by the height of his feet, so a guard on a stair
would stand on no floor, and three autoplay routes near the moved posts would need new timing.

Proposal: 0.10.0 brings the arrows that wound and stay, the wound points, who dies from one sword blow, and the drawn
bow that slows you (about 11 commits). Guards who walk stairs come in 0.11.0, built there before the guards' answer to a
player they cannot reach, which needs the walk grid of each floor anyway. Three small clean-ups that nobody sees, and
the boards and beams under the warehouse roof, move with them. Nothing you asked for in your own words moves.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions of 2026-12-25; you can change it).
- Other choice: keep the stairs in 0.10.0 (about 16 commits, two more studies and a commit that times the routes
  again).
- Note (2026-12-26, [plan v0.10.0](plans/v0.10.0.md), revision 3): the plan came in one commit with the numbers study,
  so 0.10.0 counts 10 commits, not about 11. The answer stands.
- Note (2026-12-26, [plan v0.10.0](plans/v0.10.0.md), revision 5): the arrows that stay are split into two commits
  after study T2, so 0.10.0 counts 11 commits. The answer stands.

## Q83. Does a sleeper see you with his eyes shut? (2026-12-26)

A sleeper sees 1.0 m with his eyes shut. Study T1 of [plan v0.10.0](plans/v0.10.0.md#5-open-questions) measured what
Q62 does to him when you cut him from the front. Within 1.0 m from eye to eye he sees you faintly, even in the dark, so
under Q62 the blow only wounds him: he wakes and shouts. From 1.0 m to the sword's reach of 1.6 m he sees nothing and
dies. A hand's breadth would decide whether a sleeper wakes up screaming.

Proposal: a sleeper who is neither bumped nor hunting counts as not seeing you, whatever he sees, so a sword kills him
from every side, and an arrow treats him as a guard who has not noticed you. "Sees you" in Q62 means a guard who is
awake. A sleeper you have just bumped into counts as awake for this rule: from the front he is wounded, from behind he
dies.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions; you can change it). Built in 0.10.0
  ([plan v0.10.0](plans/v0.10.0.md), D5, commit A2).
- Other choice: Q62 to the letter: a sleeper cut from the front within 1.0 m is wounded, even in the dark; from 1.0 to
  1.6 m, or from behind, he dies.

## Q84. Does the slow bow also hold while you nock the next arrow? (2026-12-26)

A review of the drawn bow found that the slowing ends the moment you loose. During the 0.35 s while the next arrow comes
onto the string you can sprint again. Draw for 0.45 s, loose, sprint while you nock, and again: by the review's count
you back away at about 3 m/s and loose more than one arrow a second. A wounded guard runs 2.85 m/s at most, so he never
catches you, and you shoot him down.

Proposal: the slowing also holds for the 0.35 s after a shot, until the next arrow is on the string, also if you put the
bow away. Then a wounded guard catches a player who shoots as fast as he can while he backs away. Only a sprint with the
bow slack between shots still gains ground, and that costs shots.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions; you can change it). Built in 0.10.0
  ([plan v0.10.0](plans/v0.10.0.md), D18, as a fix of commit B1).
- Other choice: the slowing ends with the shot. Then a player who shoots and sprints outruns a wounded guard until the
  guard's run at a drawn bow comes in 0.11.0.
- Note: the same review closed three more gaps of the drawn bow without a new rule. The string is not drawn in the air,
  and a jump with a drawn bow leaves at 1.6 m/s. With a drawn bow you never run: your steps, how well you are seen and
  the word on screen are those of a walk. On a ladder 1.6 m/s is your whole speed.

## Q85. How do you see and hear that an arrow broke? (2026-12-26)

From 0.10.0 one arrow in four that drops off stone breaks. A review of that change found that a broken arrow gives no
sign: it makes the same sound as any arrow on stone and is gone on the spot, like an arrow that flies over the edge of
the level. In 0.9.1 an arrow on stone stayed in view for a minute. Once you can pick arrows up, you would lose arrows
without knowing why.

Proposal: a broken arrow snaps. You hear a dry wooden snap at the hit, made by the game's own sound generator like
every other sound, and you see four to six small wooden splinters spring off the wall and fall towards the floor. They are
gone after half a second. At most two breaks show their splinters at once. No guard hears the snap, because the
arrow's impact has already made its noise there. The splinters give no light and are not saved. An arrow lost at the
edge of the level or in water gives neither.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions; you can change it). Built in 0.10.0
  ([plan v0.10.0](plans/v0.10.0.md), D10, as a fix of commit B3a).
- Other choice: no sign; a broken arrow is simply gone, and the manual says that one arrow in four breaks on stone.
- Note: the same review fixed two more things without a new rule. A fire arrow never breaks: it burns on where it
  lies, as D10 says. A dropped arrow lies along the wall it fell from, so its head and its flame stay out of the wall.

## Q86. What happens to an arrow in a guard's back when he falls on it? (2026-12-26)

An arrow that a guard keeps moves with the part of his body it sits in. A guard who dies falls onto his back. A review
of commit B3b found that an arrow shot into his back, the usual kill from behind, then lies under the floor: from above
nothing shows, you cannot pick it up, and on an upper floor it could stick out of the ceiling below.

Proposal: the arrow slips out of him. In the first frame in which its nock or any part of its shaft would be drawn below
the floor he lies on, it leaves his body and lies flat on that floor beside him: a hand's breadth (5 cm) clear of his
body with his arms out, on the side it sat, level with where it sat, and clear of the walls. If a wall stands on that
side or the floor there is more than 10 cm higher or lower, it lies on his other side; if both are blocked, beyond his
feet. It stays whole and makes no sound, and from then on it is an arrow on the floor like any other. In a fall it slips
out when its nock reaches the floor, part way down, so it is never seen under the floor and does not jump. The same
happens after a load, when you put a body down (in that frame) and when you shoot a guard who already lies. An arrow
that stays above the floor (in his front, his side or his head) stays in him.

- Answer: **GO** (decided 2026-12-26, on your word to answer open questions; you can change it). Built in 0.10.0
  ([plan v0.10.0](plans/v0.10.0.md), D10, as a fix of commit B3b).
- Other choice: the arrow stays in him but turns to lie flat along his back, or it breaks when he falls on it.
- Note: the same review fixed more without a new rule. An arrow that stays in him is now drawn with him in the very
  frame a body is put down, a yard door that turns back half way drops the arrows in the box it leaves, and an arrow
  that meets a yard door in the tick it starts to swing no longer sticks in the empty doorway.

## Q87. What does the use key do on an arrow when the quiver is full? (2026-12-27)

You carry at most 20 arrows of a kind. With 20 broadheads you point at one more, stuck in a door, and press the use key.
The review of the commit that lets you take arrows back asked whether the press should then use the door behind it.

Proposal: the press takes nothing, and a note says that the quiver is full. The door, the chest or the body behind the
arrow is used by aiming beside the arrow, which is small. So one press never does a thing you did not point at.

- Answer: **GO** (decided 2026-12-27, on your word to answer open questions; you can change it). Built in 0.10.0
  ([plan v0.10.0](plans/v0.10.0.md), D10).
- Other choice: with a full quiver the arrow is not offered, and the press goes to the thing behind it.

## Q90. The rest of the fight in two releases, guard attacks first? (2026-12-27)

What is left of the fight is about 20 commits and 3 profiling runs: guards who strike back, the block, guards who take
turns, the guards' answer to a player they cannot reach, guards who walk stairs, and fallen guards who fall in
different ways. That is about twice your cadence of a release after about every tenth commit
([plan v0.11.0](plans/v0.11.0.md), section 2).

Proposal: 0.11.0 "the fight, part 4" brings the guard attacks, the parry, the block, sword stamina, guards who take
turns (two share one blow, a third brings a second, and they stand round you), the yard's block hint (Q92) and the
guards' answer to a player they cannot reach: they call for help and back off out of sight. It counts 12 commits, 14
with the profiling runs. 0.12.0 "the fight, part 5" brings guards who walk stairs (WISH-086), the varied falls
(WISH-066) and three tidy-ups. The satchel moves to 0.13.0, the night to 0.14.0, the houses to 0.15.0.

This changes three earlier answers. WISH-066, one of your own wishes, comes one release later than Q68 said. Q82 put
the stairs before the guards' answer to a player they cannot reach; here that answer comes first and works on each
floor as guards walk it today. And one part of Q80 changes: a hunting guard at the foot of a stair who cannot reach you
no longer stands there as today. He calls for help unless he has already shouted in this hunt, backs off out of your
sight and waits. After 2 s without seeing you he searches round his hiding place, and 20 s after he first backed off
he gives up and goes back to his round. He also gives up when his search round the hiding place finds nothing.
After that, seeing you where he cannot fight you does not start a new hunt: a servant, who fights nobody, walks his
round past you. He forgets you only after he has walked his round for 10 s in all without seeing you; if he sees you
after that, he starts a new hunt. An armed guard who sees you where he can reach you starts a new hunt at once. Chases
across floors are decided with the stairs.

- Answer: **GO** (proposed 2026-12-27; holds unless you change it).
- Other choice: guards who take turns move to 0.12.0, so 0.11.0 counts 13 with the runs. An earlier draft of the plan
  proposed this, but with one shared blow and no places round you, an average player beats three guards in about 71 %
  of the modelled duels, so the fight would be easier than designed for a whole release. Or the stairs and the falls
  first and the attacks in 0.12.0 (guards then keep today's catch for one more release); or one release of about 23
  commits with the runs, published later.

## Q91. Natural sound waits for the night? (2026-12-27)

Natural sound (WISH-032: steps, jumps and hits that sound real, owls, sound in space) targets 0.13.0, the night, which
Q90 makes 0.14.0. Its plan was written against the code of 0.3.0, was never reviewed, and counts 19 commits.

Proposal: 0.11.0 brings only the fight's own sounds: a grunt as a guard winds up, the whoosh of his blow, a clang for a
parry or a block, and a thud when he hits you. They are made like today's sounds and checked by the same analysis
tests. The sound plan is written again against the code of that time and checked before the night release.

- Answer: **GO** (proposed 2026-12-27; holds unless you change it).
- Other choice: the sound work comes forward as a release of its own after 0.11.0 (about 19 commits; the satchel and
  the rest then move once more).

## Q92. How does Gerald fight in the yard, and who tells you about the block? (2026-12-27)

From 0.11.0 a guard's sword hits for 50, so two hits kill you. In the yard, Gerald would kill a beginner who spoils the
sneak lesson, and no lesson teaches the block, the answer to a guard's blow.

Proposal: Gerald fights with a wooden practice sword. It hits for 34 and is blunt, so three hits drop you. The first
time he winds up at you in a visit to the yard, the mentor tells you which key raises the block, and, if your hands are
empty, which key takes up the sword first. This is a hint, not a twelfth lesson: a new lesson would change every saved
tutorial and the "Lesson 4 of 11" labels, and it would need a Gerald who strikes on cue. The controls menu and the manual call the right mouse button "Block, or ease the bow".

- Answer: **GO** (proposed 2026-12-27; holds unless you change it).
- Other choice: a block lesson after the blackjack lesson (one commit more, a change to the saved tutorials and new
  timing for the tutorial journey); or Gerald keeps a real sword and nobody mentions the block.

## Q93. Which duel model counts from now on? (2026-12-27)

The numbers of the fight rest on a duel model whose script was not kept. It is rebuilt from the written rules as
`scripts/duel_model.py` ([record](docs/reviews/v0.11.0-duel-model.md)). It gives the same verdicts: one guard is a
fair fight, two are a reason to run, three are death. In two rows it does not give the old shares: a skilled player who
steps back beats two guards in 92 % (mail: 84 % since the guards got their final places) of the duels, where the old record says 75 % (67 %). The old record
does not say enough to find out why.

Proposal: the new script is the reference, because everybody can run it again. The verdicts stay, and the numbers of
the fight do not change.

- Answer: **GO** (proposed 2026-12-27; holds unless you change it).
- Other choice: two guards become harder for a skilled player, for example with a shorter pause between their blows.

## Q94. Do guards chase you up and down stairs now? (2026-12-28, for 0.12.0)

Proposal: not yet. They walk stairs on their rounds only. A hunting guard on a stair finishes it and hunts on that
floor; at the foot of a stair he calls, backs off and waits, as in 0.11.0.

- Answer: **GO** (proposed 2026-12-28; holds unless you change it).
- Other choice: guards follow you over stairs (a chase rule on flights, about two commits more, and running up a
  stair is no longer a way out).

## Q95. Which falls? (2026-12-28, for 0.12.0)

Proposal: onto the face, the back, the knees, either side, curled up after the blackjack, and sitting against a wall
or a table close behind. Folding over a table or a railing waits: table boxes are solid down to the floor and
railings count as air, so the body would hang or sink. A guard's weapon goes back into its scabbard, and a body you
put down lies on its back.

- Answer: **GO** (proposed 2026-12-28; holds unless you change it).
- Other choice: tables and railings now (a study and one commit more).

## Q96. Ewald's Nail without a journey of its own? (2026-12-28, for 0.12.0)

Proposal: a game test measures Lorenz's trip to the loft and checks the route's window; the mission design's route
text is rewritten from it.

- Answer: **GO** (proposed 2026-12-28; holds unless you change it).
- Other choice: a fourth autoplay journey (one commit more, and the longest journey).

## Q97. You block a guard on a stair with your body: does he fight? (2026-12-28, for 0.12.0)

Proposal: yes, from the tread, with the stair reach of the combat design (he reaches 1.6 m).

- Answer: **GO** (proposed 2026-12-28; holds unless you change it).
- Other choice: he waits or turns back, which makes a stair a safe place to stand.

## Q98. How do several guards stand round you? (2026-12-29, for 0.11.0)

Proposal, as built: a guard who fights you alone just comes at you and gets no place. With two or more, one
who reaches you strikes from where he stands, and the others take places on a circle of 1.0 m round you. A guard walks
round to his place only between blows, a step further out (1.05 m), and only to a place he can walk to round you and
from which he has a free line. In a corridor or a doorway, where there is no such place, he strikes from the front.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).
- Other choice: every guard walks to a place on the circle, also when he is alone (he circles you more, and his first
  blow comes later).

## Q99. What does a guard do who cannot reach you? (2026-12-29, for 0.11.0)

Proposal, as built: an armed guard who has you out of reach stands still and watches you for one second, on ledges as
on ladders, ropes and high treads of a stair. Then he shouts the alarm once per hunt, walks to the nearest spot out of
your sight (at most 10 m of walking) and waits there; after 20 s he gives up. Servants and sleepers do this at once,
because they carry no weapon.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).
- Other choice: he runs to the wall below you during that second (as before; he then often loses sight of you and
  only searches).

## Q100. May a skilled player win now and then against three guards? (2026-12-29, for 0.11.0)

With the places as built (Q98), the [duel model](docs/reviews/v0.11.0-duel-model.md) lets a skilled player who steps
back beat three guards in up to 5 % of the duels; before it was at most 1 %. An average player still loses to three in
99.5 % of them or more, in the open and with his back to a wall.

Proposal: leave it. Three guards stay a reason to run, and a rare win by a very good player is a story to tell.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).
- Other choice: a shorter pause between the blows of three guards.

## Q101. The small rules added while building the fight: keep them? (2026-12-29, for 0.11.0)

While the fight was built, some details had to be decided that the design did not state. Each is written down as a
"difference" in the [review record](docs/reviews/v0.11.0-fight.md), with its reason and its test. The ones you may
notice: a guard with a peg leg follows a little slower; the first guard who reaches you keeps his spot and the others
walk round; you must press the block again after a quickload, unless it was up when you saved.

Proposal: keep them all.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).

## Q102. A guard who fights you on a stair: where does a blow throw him? (2026-12-29, for 0.12.0)

Proposal: along the stair. He strikes from his tread and never walks round you there. A blow that staggers him slides
him along the treads, away from you; a slide past the end of the stair stops on that floor.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).
- Other choice: a staggered guard stays on his tread (simpler, but a blow then wins you no room on a stair).

## Q103. Does a guard who circles you fall on his face? (2026-12-29, for 0.12.0)

Proposal: no. Only a guard who runs at you or after you (a chase, an approach, a search) falls forward when you cut him
down. A guard who walks round you before his blow falls by the side of the blow, though he moves fast.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).
- Other choice: every guard who moves fast falls forward, also while he circles you.

## Q104. Does a guard killed on a stair sit against the steps? (2026-12-29, for 0.12.0)

Proposal: no. A body on a stair lies along the treads. Only a wall or a table close behind him sits him down.

- Answer: **GO** (proposed 2026-12-29; holds unless you change it).
- Other choice: the step behind him counts as a wall, and a guard killed on a stair sits on it (one more fall to fit
  to the treads).
