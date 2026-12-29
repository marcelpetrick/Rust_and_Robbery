# Changelog

All notable changes are listed here. The format follows Conventional Commits.
The release job writes the GitHub release notes from the commits with `scripts/release_notes.py`; from 0.5.0 on, the
hand-written section of this file is put above them.

## 0.11.0 - 2026-12-29

The fight, part 4: guards fight back. A guard who finds you draws, winds up and strikes instead of catching you, parries
a cut from the front and takes turns with his colleagues, and you block with the sword. Guards who cannot reach you, and
every servant, keep away and call for help. Saves are version 6: this version loads every older save, and 0.10.x refuses
a save of this one. Guards who walk stairs and guards who fall in different ways come in 0.12.0.

### Features

- **guards:** A guard who starts to hunt you draws his weapon, and sheathes it when he goes back to his round; his
  scabbard hangs empty meanwhile. Sentries and patrols carry a sword, Gerald drills in the yard with a wooden practice
  sword, and servants and sleepers carry nothing (WISH-068).
- **ai:** Guards no longer catch you; they fight. A guard walks up, holds about a metre off with his weapon ready and
  waits a moment, takes it back over his shoulder for 0.6 s, chops down at you, and recovers for 0.8 s. A sword hit takes 50 health, so two
  kill you; Gerald's practice sword and a club take 34. Step back during the wind-up and the blow misses. He follows a
  player who backs away, steps after you while he winds up and turns slowly then, so sprinting round him dodges the
  blow too. A drawn bow close by makes him run in and strike at once. In a fight he keeps you in mind for 2 s after he
  loses sight of you, and the blackjack does not work on him. He shouts the alarm once per hunt, and again at each
  wound; a guard called by a colleague calls for help when he reaches you (WISH-068).
- **audio:** A guard grunts as he winds up, and you hear it from every side; his blow whooshes, a hit on you thuds, and
  steel on steel clangs (WISH-068).
- **combat:** A guard who faces you parries your sword in his approach, while he waits and in his wind-up, with a clang
  that guards nearby hear, also through a wall. His strike, his recovery and a stagger from an arrow are your openings,
  and his sides and back are always open: step back from his blow and cut into the recovery, or come at him from the
  side. Each blow of his gives one opening: after a sword wound he parries every cut until the strike of his next blow.
  A wound makes him flinch, or stagger half a metre back once his blow has landed; arrows are never parried. Your cuts
  are judged on the game clock, so they land the same at 10 and at 144 frames a second (WISH-068).
- **combat:** Hold the right mouse button with the sword in hand to block; the controls call it "Block, or ease the
  bow". With the bow in hand it still eases the draw, and the blackjack only gets a remark. A block raised before a
  guard's strike begins stops the blow with a clang; raised during the strike it is too late, and it never stops a blow
  from beyond 60° of your view. Raising it needs a quarter of your stamina, each blocked blow costs another quarter,
  holding it drains stamina, and none comes back while it is up or for 1.5 s after it catches a blow. With
  too little stamina left the block breaks: half the blow gets through, and the block stays down until you press again.
  You walk at half speed while blocking, cannot sprint and cannot cut. Each sword cut costs stamina too, and with too
  little the arm refuses. In the yard Old Benedikt tells you how to block the first time Gerald winds up at you, and
  which key takes up the sword if it isn't in your hand (Q92, WISH-068).
- **ai:** Guards take turns and stand round you. Two guards strike one after the other; from three on, a second may
  wind up 0.3 s after the first, so two blows can be under way. Two or more spread round you, a second opposite the
  first, three about a third of a circle apart, and a wall at your back moves them to your sides; in a corridor or a
  doorway they strike from the front. A guard who sees a colleague fight you comes to help (Q98, WISH-068).
- **ai:** A guard who cannot reach you keeps away. An armed guard who cannot get within reach of you, for example while
  you stand on a high top, a ladder or a rope, watches you for a second; a servant or a sleeper who hunts you does not
  wait. Then he calls for help, once in a hunt, and backs off to a spot near by where you cannot see him, or 4 m from you
  when there is none. He searches after he has lost you for 2 s and gives up 20 s after he first kept away. Then he
  leaves you be where he cannot fight you, until 10 s of his round have passed without a sight of you; an armed guard
  who sees you where he can reach you hunts you again at once (Q99, AI-008, WISH-068).
- **save:** Saves are version 6 and keep a fight in progress, a guard who keeps away and your raised or broken block.
  Older saves load with no fight under way; 0.10.x refuses a version 6 save.

### Known limits

- When steel meets steel in the very step of a quicksave, guards nearby do not hear that one clang after the load.
- Guards stay on their floor in a hunt; those above or below call for help (Q90, 0.12.0).
- The frame rates were not measured on a quiet computer (Q48, Q69).

## 0.10.0 - 2026-12-28

The fight, part 3: arrows that matter. An arrow wounds or kills by where it hits and how far the bow was drawn, a
guard who sees you is no longer killed by one cut from the front, a drawn bow slows you, and the arrows you shoot stay
where they hit, so you can take them back. Saves are version 5: this version loads every older save, and 0.9.x refuses
a save of this one. Guard attacks come in 0.11.0, guards who walk stairs in 0.12.0 (Q90).

### Features

- **combat:** Guards take wound points and fall at 6 (WISH-072). A sword cut gives 3, or 2 against mail, which
  sentries and patrols wear; a thrust gives 3 and goes through mail; a broadhead or fire arrow in the body gives 2, and
  in the head it kills. So a body arrow no longer kills an unaware guard: it wounds and alerts him. A wounded guard
  moves at three quarters of his speed.
- **combat:** A guard who sees you, even faintly in the dark, is only wounded by a blade from the front (Q62). A blade
  in the back still kills a guard who is not hunting you, also one who has just bumped into you. A sleeper dies from a
  blade from any side unless he has just bumped into you (Q83).
- **guards:** A guard who is cut by a sword complains in lines of his own.
- **arrows:** Where an arrow hits depends on the guard: his head and body sit lower on a short guard and higher on a
  tall one (WISH-072). An arrow carries the draw of the bow that loosed it, so a broadhead or fire arrow loosed before
  three quarters of a full draw (0.45 s) glances off a guard who sees you or hunts you: he is startled and takes no
  points. A guard who has not noticed you is hit at any draw.
- **guards:** A guard who lives through an arrow jolts back for a quarter second, as from a sword, and turns to where
  it came from.
- **bow:** A drawn bow slows you to a crouching pace, 1.6 m/s, in every direction and on ladders, also for the 0.35 s
  while the next arrow goes on the string (Q63, Q81, Q84). With the bow drawn, Shift does not make you run, and a
  slower player stays slower. The string draws only while you stand or hold a ladder: a press in the air draws once
  you land, if the button is still held. So a wounded guard, at three quarters of his speed, catches an archer who
  backs away from him.
- **arrows:** Shot arrows stay where they hit (WISH-073). A broadhead sticks in wood, carpet, earth, grass, straw,
  leaves and cloth. On stone, plaster, cobbles, gravel, clay, glass, lead and metal it drops at once to the floor below
  and lies flat along the wall; a blunt arrow drops from everything. One in four arrows that drop off something hard
  breaks, with a dry snap and a few splinters (Q85). A fire arrow never breaks: it burns on where it lies. An arrow in
  a railing or a banister drops at its foot. At most 60 shot arrows stay in a job; the 61st takes away the oldest.
- **arrows:** A broadhead that wounds or kills a guard stays in him, in the part of the body it hit, and walks and falls
  with him. When he falls onto it, it slips out and lies on the floor beside him (Q86). A door that opens and a chest
  lid that lifts drop the arrows in them. Water and poison arrows are used up where they hit, a fire arrow once it has
  burnt out or is put out, or at once when it hits a guard.
- **interact:** Take a shot broadhead or blunt arrow back with F, one at a time, up to 20 of a kind: put the dot on it
  and the prompt says "Take the arrow" or "Take the blunt arrow". Take the arrows out of a guard who is down one by one, or pick him up: that
  pulls out every arrow that fits into the quiver, and the rest drop beside him. Aim beside an arrow, and the door,
  chest or body it sits in is used as before.

### Fixes

- **saves:** A body you put down in the very frame of a quicksave is saved where it lies, not where you picked it up.

### Documentation

- **reviews:** New records: the wound points, the drawn bow and the arrows that stay
  ([reviews](docs/reviews/README.md)).
- **plan:** The plan of 0.10.0 "the fight, part 3" (`plans/v0.10.0.md`) moves guards who walk stairs out of 0.10.0 (Q82), and plan v0.11.0 puts them into 0.12.0 (Q90).
- **questions:** Q76 to Q79 and Q82 to Q87 are decided; Q80 and Q81 keep their proposed GO.
- **manual:** The manual gives the wound points, who dies from one blow, the slow drawn bow and what happens to the
  arrows you shoot, and how to take them back.

### Maintenance

- **deps:** Newer crates that the libraries pull in: `proc-macro2` 1.0.113, `syn` 3.0.11 and `tokio` 1.55.1. `flate2`
  stays at 1.1.11, because 1.2.0 is a day old and changes the library that unpacks pictures (DEF-005). Every pin was
  checked again; the deferrals of `rodio`, `puppeteer` and `katex` stay (`docs/maintenance-deferrals.md`).
- **ci:** GitHub Actions are pinned by commit SHA.

### Compatibility

- **saves:** Saves are version 5. This game loads every older save, with each old wound of a guard as 3 points; an
  older save has no shot arrows in it. The broadhead and blunt arrows that stay are saved, also those in guards; a
  burning fire arrow is not. 0.9.x refuses a version 5 save ("save file version 5 is not supported (expected 4)").

### Known limits

- **arrows:** The open room under tables, chairs and benches and the open sides of four-poster beds count as solid, so
  an arrow shot into them stays in the air where it met the box. An arrow that meets a drawn post or rail of a railing
  drops at its foot.
- **arrows:** An arrow shot at a guard who lies on the floor sits in his shins or feet. A dropped arrow can reach out
  over the edge of a box or an open stair side, one shot in beside a hinge can come down inside the open leaf, and
  the splinters of a break can fly into a wall beside them.
- **arrows:** Which arrow breaks follows the level and the count of arrows since the job started or was loaded, so after
  a load the same arrows break again. A fire arrow that burns when you save is gone after the load.
- **performance:** The quiet frame-rate run (Q48, Q69) was not possible again, so 0.10.0 ships without it. Profiling run
  P10, on a very busy computer, shows no slowdown against 0.9.1, but its spread is too wide to prove the 3 % rule.
- **guards:** Guards still do not walk stairs or attack with a wind-up; the attacks come in 0.11.0, the stairs in 0.12.0 (Q90).

## 0.9.1 - 2026-12-26

The fight, part 2: blows that land where the swing meets the guard, hands you can see and an old town that shows its
age. This is the first published build of "the fight, part 2". Version 0.9.0 was tagged but never published: its
release run stopped when a test on Windows failed once, so it has no release page and no files. 0.9.1 brings
everything 0.9.0 lists, below, and one more fix: each floor now sounds the same at every launch, where before an
overlapping floor could sound, and be heard by guards, as another floor from one launch to the next (BUG-010). On the
release page, the list of commits under this section starts after tag v0.9.0; the lists below cover all of 0.9.0
and 0.9.1.

### Features

- **weapons:** A sword or blackjack blow lands where its swing meets a body, on one target only (WISH-067). A cut
  sweeps 50° to each side and reaches 1.6 m on the ground, a thrust 15° and 1.75 m, the blackjack 30° and 1.5 m. A cut
  hits a guard when the blade passes him, 0.12 to 0.27 s after a quick click; the blackjack still lands 0.23 s after
  the press. A guard counts when any part of his body is in the arc, so a blow that crosses him close in hits him
  (Q72). A nearer guard in the arc takes the blow meant for the one behind him, and a thrust or a cosh takes a guard
  whose middle is in its arc before a nearer one who only reaches over its edge. A sleeper in bed can be hit; a guard
  who lies on the floor, a carried body and animals cannot. With feet 0.3 to 1.6 m apart in height, a cut and a thrust
  reach 1.6 m; further apart, no blow reaches.
- **weapons:** The blackjack from behind needs you closer: it reaches 1.5 m on the ground at the blow instead of
  1.85 m, so behind a walking patrol you press about 0.35 m closer than in 0.8.1 (Q61;
  [combat design](docs/design/combat.md), section 4.2). `--autoplay` coshes the yard's dummy from 0.2 m nearer.
- **audio:** A sword that hits a guard sounds like it: a tick of steel, a dull thump and a rustle of cloth (WISH-067).
  A guard who lives through a sword blow jolts back for a quarter second. The jolt is a look only: he walks, sees and
  strikes as before.
- **hands:** You see your hands: worn leather gloves with stitches and creases and folded wool sleeves on every grip
  of the sword, the blackjack and the bow, with a laced bracer on the bow arm and the right hand at the nock
  (WISH-058). `--quality low` draws a plainer glove. The bow string is thinner, 2.5 mm instead of 4.4 mm.
- **weapons:** Sword cuts are diagonal: from high on the right down to the low left, then back up the same line
  (WISH-034). The blackjack is seen low in the middle of the view when it lands, and a thrust ends with the point in
  the middle. When a blow has a guard, a sleeper or the dummy in its arc and reach, the view steps forward with it and
  back after it: about 0.46 m with the blackjack, 0.2 m with a thrust and 0.08 m with a cut, no faster than you walk
  (3 m/s). It keeps 0.2 m clear of walls, doors and bodies; near one it steps less or eases back faster. A blow into the
  air never steps the view forward. So the tip you see meets the guard where the blow lands. `--pose` takes
  `cut-right-0` to `cut-right-100` and `cut-left-0` to `cut-left-100`, in steps of 25.
- **look:** An old town shows its age (WISH-088, WISH-089). Helmets, plates, lanterns, mail and swords of the guards,
  and the buckles of the unarmed, can carry light rust. How much follows from each guard's name: some are clean, some
  well worn, and each looks the same on every load. Your own blade and fittings have a touch of it too. The walls of
  both jobs and of the practice yard show washes, damp at the foot, moss, rain runs, cracks, repairs, missing stones,
  fallen plaster, chipped caps and crumbled tops, with rubble below. It is all paint and stone: no collider, walk path,
  light or line of sight changes. `--quality low` leaves out the stains and the rubble.
- **levels:** Two bundles of fire arrows lie in the guild warehouse, seven arrows in all: three on the quay by the
  chandlery's wall, four on the roof (WISH-035, Q65). A smouldering slow match shows where each lies. Poison arrows
  are still not placed.
- **levels:** The warehouse roof looks like old lead: flat, pale grey sheets with rolled seams, where it looked like
  rippling water before. It is only drawn: footing and paths are as before.
- **weapons:** A blow that hits holds still for a moment before it follows through, so you feel it land (WISH-034).
  Only the picture holds; the rules run on. After a thrust or a held cut you strike again sooner: a click 0.55 s after
  the last blow began now strikes while the weapon still comes back, instead of being lost, and the new blow starts
  from where the weapon is. The thrust comes back in 0.22 s instead of 0.26 s.
- **media:** A sword fight at the mansion gate joins the README pictures and clips (WISH-082, WISH-001): Gustav sees
  the thief coming, a cut from the right makes him flinch, and a cut from the left fells him before he can strike. The
  scene and its clip have headless checks.

### Fixes

- **levels:** Each floor sounds the same at every launch and every load (BUG-010). Where two floors overlap, as the
  gravel paths over the cobbles and the grass of the mansion court, the wooden stair area over the kitchen's stone and
  the wooden floor over the hall's stone, the floor under your feet could change from one launch to the next, and so
  could how loud your steps were to the guards. In every version since 0.2.0. `--autoplay` runs now give the same
  result each time.
- **weapons:** A blow no longer reaches through a wall or a shut door, and a door shut during the wind-up stops it
  (WISH-067). In 0.8.1 a blow went to any guard in a cone of 1.9 m and ±53°, and one blow could knock every straw
  dummy in reach.
- **guards:** Guards walk through doorways 1.0 m wide (BUG-006, Q71). In the mansion Bruno walks into the library to
  his post again: his round takes about 33 s, about 10 s of it in the library. Fuchs, once awake, can leave his
  bedroom, and a search or a chase can take Ottilie out of the kitchen. Once you hold the warehouse office key, which
  opens the office door, it can take Pieter into the loft. Each mission guard's round comes from the level data, also
  after a load.
- **player:** A climb that ends on top no longer throws you up into the air: you step off onto the top, with no
  landing (BUG-007).
- **mission:** Four mansion doors that only a route crosses can be opened (BUG-008, Q73). The kitchen door, on the
  latch, and the front gate, which groans, open with F from either side; the front door and the garden doors only from
  inside, where F lifts the bar or draws the bolts. Each shows a prompt and a notice and makes the noise of a door, and
  a save keeps it open. So the Kitchen Door route can be played: a game test plays it without an alarm.
- **guards:** A sentry walks over to a lure he hears in the open on his floor: an arrow that lands, a thrown or dropped
  thing, or a door (BUG-009, Q74). Gustav at the mansion gate and Matthias on the warehouse roof go at most 8 m from
  their posts, look around for 4 s and walk back. So Gustav can be passed without an alarm. A noise from beyond a wall
  or from another floor is no lure: they take it like any other noise.

### Documentation

- **design:** The wear design (`docs/design/wear.md`) sets the rust and the wear of each material, item and wall,
  with their budgets. The swing study and the combat design hold the contact poses, the view step and the arc of this release.
- **reviews:** New records: the blows that land, the swing and the hit stop, the weapons in hand, the doors, climbs
  and sentries, the fire arrows, the rusty metal and old walls, and the release candidate.
- **plan:** The plan of 0.9.0 "the fight, part 2" (`plans/v0.9.0.md`) splits the rest of the fight: arrows that
  wound and stay in 0.10.0, guard attacks and falls in 0.11.0 (Q68).
- **questions:** Q56 to Q58 and Q60 to Q75 are decided.
- **manual:** The manual gives the reach and arc of each blow, the hit sound, the flinch and the view step, how to
  climb, and the guards' new ways through the mansion. The README describes the game of 0.9.1.

### Maintenance

- **deps:** Newer crates that the libraries pull in: `cc` 1.16.0, `inventory` 0.3.29, `pxfm` 0.2.4, the
  `wasm-bindgen` family 0.2.131, `js-sys` and `web-sys` 0.3.108 (ENG-012). Every pin was checked again; the
  deferrals of `rodio`, `puppeteer` and `katex` (now 0.19.2) stay (`docs/maintenance-deferrals.md`).
- **deny:** The licence check no longer allows BSL-1.0 and MPL-2.0, which no crate uses (ENG-012).

### Compatibility

- **saves:** Quicksaves stay at version 4 and gain no field; an opened mansion door goes into the list of open doors
  that a save already has. Quicksaves and profiles of 0.8.0 and 0.8.1 load: tests load one quicksave of each level and
  one profile written by 0.8.0. After such a load every guard of the two jobs walks the round of the level data, so
  Bruno goes to his library post again, and the four mansion doors are shut. Whether 0.8.1 loads a save of 0.9.1 is not
  tested.

### Known limits

- **weapons:** A body that only reaches over the edge of a cut is met while the blade stands at that edge, at the start
  or the end of the cut, and bodies inside the arc are met in the order of their middles (Q72). Close in, the arc grows
  by at most 30°.
- **weapons:** The blackjack you see stops 3.5 cm short of its reach (Q70). Standing 0.3 to 1.6 m higher than a guard,
  a blow can land up to about 1 m beyond the tip you see ([combat design](docs/design/combat.md), section 15).
- **guards:** A guard wounded by an arrow does not flinch yet.
- **performance:** The quiet frame-rate run (Q48) was not possible, so 0.9.1 ships without it and the run moves to
  0.10.0 (Q69). Profiling run P9, on a very busy computer, shows no clear slowdown against 0.8.1, but its spread is
  too wide to measure what the hands and the wear cost in frame time. The counted limits hold: the wear takes 8.0 MiB
  of texture memory at `ultra` (limit 16 MiB) and adds at most 4.8 % triangles to a level (limit 5 %).
- **look:** Stains that overlap across two pieces of a wall can blend in an order that changes with the view.
- **fight:** The numbers of wounds, guard attacks and falls come later: who dies from one blow and arrows that wound in
  0.10.0, guard attacks with a wind-up, parries and blocks, and varied falls in 0.11.0 (Q68). Until then a sword hit
  kills an unaware guard and wounds an alert one, and a guard strikes, as in 0.8.1.

## 0.9.0 - 2026-12-26

Tagged, not published. The release run of tag v0.9.0 stopped at its gate when a test on Windows failed once, so
0.9.0 has no release page and no files. Everything it was to bring is in [0.9.1](#091---2026-12-26), with the fix of
BUG-010.

## 0.8.1 - 2026-12-25

The parts list: every release page now says what the game is made of.

### Features

- **release:** Each release page carries two parts lists (SBOMs) for each system, in SPDX 2.3 and CycloneDX 1.5
  (WISH-087). They list every Rust library the program uses on that system, the two fonts and every photo-scanned
  texture, each with its version, licence, source and SHA-256 checksum. Both files of a system name the same parts,
  and the release stops when they do not, when a library the program uses is missing, or when the official format
  checks fail. The libraries that only build scripts use, the Rust standard library and the system libraries the game
  loads are not listed; macro libraries, which run while the game is compiled, are. The manual says how to check a file
  ("Check the parts list").

### Compatibility

- **game:** The game is the same as 0.8.0; quicksaves and profiles of 0.8.0 load unchanged.

## 0.8.0 - 2026-12-25

The fight, part 1: blows you can see coming, a bow that looks right and guards who keep their distance.

### Features

- **weapons:** Sword and blackjack blows have a wind-up and land when the weapon meets the target, not on the key
  press: a cut 0.195 s after a click, a cosh 0.23 s after the press (WISH-034). Cuts alternate sides, and holding the
  attack key for 0.3 s turns a cut into a thrust. Reach and cone stay as in 0.7.0. A cosh from the front only startles
  a guard, and he hunts you. The sword rests lower and to the right, clear of the crosshair, and a fast cut leaves a
  thin, faint streak behind the point that darkens with the blade at night (X2, X3). `--pose` takes `windup`,
  `swing` and `thrust`.
- **bow:** The drawn bow comes in towards the cheek, its limbs bend with the draw and ring after the shot, and tired
  arms tremble when you hold it too long (WISH-035). The arrow rests on a leather shelf above the grip. A release with
  too little draw dry fires: a slap, and the arrow stays on the string. The next arrow is on the string 0.35 s after a
  shot. `--pose halfdraw` shows the bow half drawn.
- **audio:** The bow sounds new (WISH-035): three creaks of the draw, each higher than the one before, a shot with the
  whoosh of the arrow, and the dull slap of a dry fire (DEC-SND-012). The groan now marks an arm tiring at full draw.
- **weapons:** Keys 4 to 8 choose the arrow kind (broadhead, water, fire, blunt, poison) and take the bow in hand
  (WISH-035). An empty kind is refused with a short note. The keys can be rebound on the Controls page, and input
  scripts call them `broadhead-arrow` to `poison-arrow`. No level holds fire or poison arrows yet.
- **weapons:** A fire arrow burns (WISH-035). On the string it glows and lights you a little: in the dark a crouched
  archer with a burning arrow is more than four times as easy to see, though the light gem still reads dark. In flight
  and for 8 s after it sticks it lights what is around it, and a water splash puts it out. No level holds one yet.
- **menu:** A new main-menu page **Graphics** lists the four presets with one line each and marks the one in use
  (WISH-084). Enter switches at once and saves the choice with the campaign profile. A 0.7.0 profile loads with
  `high`. `--quality` still wins for one run and is not saved; `--menu graphics` opens the page.
- **menu:** When the game uses the system's data folder and an old `saves` folder still holds saves, the main menu
  names both folders, the old one with its whole path (WISH-085).
- **cli:** `--no-hud` hides the overlay of the playing game for clean pictures (WISH-082). Rules, menus and the pause,
  journal and map pages stay; `--headless` refuses it, as it refuses `--quality`.
- **media:** The README pictures and clips are taken at `--quality ultra` without the HUD, unless
  `RR_PICTURE_OPTIONS` or `RR_CLIP_OPTIONS` names other options (WISH-001, WISH-082). Five new scenes come from real
  play: the lit mansion court, Bruno in the hall, the warehouse brazier, the quay under the moon and Gustav at the gate.
  The clips show Bruno passing, a knock-out and a snuffed candle. Each scene has a headless check.
- **script:** The `report` line of an input script ends with `| quality <preset> | saves notice <text or none>`.

### Fixes

- **bow:** The string meets both limb tips and the nock of the arrow at every draw, and the arrow lies on its shelf
  beside the grip (WISH-054). Before, the nock hung 14 mm beside the string and the shaft ran through the limb. The
  fletching of every arrow is shorter, and a string without an arrow stays straight while it rings. At full
  draw the arrow points where the shot goes, and a steady bow leaves the crosshair free.
- **app:** A player who quits in the first seconds after a cold start no longer crashes the game (BUG-004). A player's
  quit now waits for the graphics card like every quit: until the shaders it is building are done, at most 600 frames.
  After a cold start the game ended 10 to 13 s after the quit in the study. Before, a player's wait gave up after 60
  frames, and 0.7.0 crashed (exit 139) in 6 of 7 such quits, 11 to 14 s after the quit.
- **guards:** Guards have bodies (WISH-057). They step round you and each other, and in a narrow passage one gives
  way. A hunting guard stops about 1 m off, raises his right arm and strikes 0.2 s later: 1.25 m on level ground, 1.6 m
  when you stand 0.3 to 1.6 m higher or lower. A guard who walks into you while you hide notices you.
- **player:** You stop at a standing guard's body and slide along it, also in a jump or a drop (WISH-057). If you drop
  or climb down a ladder onto a guard, you land beside him.
- **guards:** A guard upstairs finds his way on his own floor (BUG-005): no more walking through his desk or over the
  stairwell below. Guards keep to their own floor (Q66): Bruno, Ottilie and Lorenz no longer stand still for good below
  a post upstairs or in the cellar. A post a guard cannot reach counts at the nearest place he can; Pieter's first post
  in the warehouse moves 2 m north, out of the corner behind his desk.
- **guards:** A guard who glimpses you again looks around afresh where he saw you.
- **guards:** Smaller fixes: a guard whose step you cut short no longer slides over a hole in his floor; Gerald no
  longer skips the first post of his gate round in the tutorial; after a load, a guard saved inside you stands clear
  and every guard's arm starts down.

### Documentation

- **design:** The combat design (`docs/design/combat.md`, WISH-068) is written and passed three reviews: the rules of
  0.8.0 are settled, and the numbers of 0.9.0 get their own study.
- **plan:** The plan of 0.8.0 "the fight" (`plans/v0.8.0.md`) splits the fight in two: 0.8.0 brings the weapons, the
  bow string fix and guards at arm's length; 0.9.0 brings blows that connect, guard attacks and arrows that wound.
- **reviews:** New records: the study of a quit in a minimised window (no time limit needed), the 0.7.0 sound check on
  a silent output, and the reviews of the Graphics page, the weapons, the swept-arc study, the guards at arm's length
  and the merges of 0.8.0.
- **readme:** A new front page with the mansion, a night in pictures and four clips (WISH-082). "Coming next" names
  the release of each item, and the controls list the arrow keys and the thrust.
- **questions:** The owner's answers to Q42 to Q55 are recorded; Q56 to Q58 and Q60 to Q66 carry proposed answers.
- **manual:** The manual shows the Graphics page and says that a chosen preset takes effect at once.

### Build

- **toolchain:** Rust 1.101.0; building from source now needs Rust 1.101 or newer (`rust-version`, ENG-002). Every
  pin was checked again; katex 0.19.1 is deferred (`docs/maintenance-deferrals.md`).
- **e2e:** The rendered smoke runs also draw the Graphics page (`graphics.png`, E2E-021). A game test checks
  that `--quality` wins over the saved preset (WISH-084).

### Compatibility

- **saves:** Quicksaves and profiles of 0.7.0 load unchanged; quicksaves stay at version 4 (WISH-081, plan v0.8.0 D9).
  Tests load one quicksave of each level and one profile written by 0.7.0, check that nothing done is lost, and play
  on for five seconds.
- **saves:** A guard's post that cannot be reached moves to the nearest reachable place when a save loads. In a 0.7.0
  warehouse save, Pieter's first post moves out of the corner behind his desk to the nearest place he can reach.

## 0.7.0 - 2026-12-24

The look: four graphics presets, photo-scanned textures and a tuned night.

### Features

- **saves:** Saves and the campaign profile now live in the system's data folder (WISH-081):
  `%APPDATA%\rust_and_robbery\saves` on Windows, `$XDG_DATA_HOME/rust_and_robbery/saves` or
  `~/.local/share/rust_and_robbery/saves` on Linux. So the game finds them from any start folder. At start-up the game
  prints the folder it uses to stderr. `--save-dir` still wins. When the data folder cannot be made, the game saves
  to `saves` in the working folder and prints why.
- **textures:** Walls, trims, plaster, wood, paving, ground, straw, leather and the guards' quilted cloth wear CC0
  photo-scanned textures from ambientCG, with colour, normal and roughness maps (WISH-029). The scans are built into
  the program and decoded once at start-up; each one is listed in `crates/rr_game/assets/textures/SOURCES.md`. Start
  the game with `--generated-textures` to see the textures it paints in code instead. A scan that cannot be decoded
  falls back to the painted texture with a warning.
- **textures:** Guards and props wear five more CC0 photo scans from ambientCG (WISH-038): knitted wool on tunics,
  hoods, vests and hose; linen on shirts, leg wraps, bolsters, sheets and pillows; iron on kettle hats, plates,
  buckles, fittings, pans and pots; riveted rings on the mail; hemp rope on the climbing ropes and the twine round the
  archery butts. Dyed cloth keeps its colour. Iron and mail are metallic, but rough and grey enough to still catch the
  torch light at night. Limbs and small round parts now carry their textures near real size; the thinnest rods and
  rings show them finer. The wool, linen, iron and chainmail scans meet themselves at the seam round each part; skin,
  hair and the other painted parts keep the whole repeats they had, so they show no new seam. With `--generated-textures` the painted materials are
  unchanged, but on small round parts the painted texture is a little smaller or larger than before, and on guard
  parts of leather, quilting, wool, linen or iron and on fitted parts of wool, linen or iron it can show a seam.
- **graphics:** Four graphics presets, chosen with `--quality low|medium|high|ultra` (default `high`, WISH-033). Every
  preset has the night colour grade. `low` smooths edges with FXAA and has smaller, harder shadows, no torch shadows
  and no vignette. `medium` has 4x MSAA, soft moon shadows as in 0.3.0, shadows from the two nearest torches or
  braziers and a light vignette. `high` has SMAA instead of MSAA, ambient occlusion (soft shadows in corners) and
  three torch shadows. `ultra` adds temporal anti-aliasing with light sharpening, finer ambient occlusion, contact
  shadows, six torch shadows and sharper, larger moon shadow maps. Torches and braziers flicker at 6 to 10 Hz and
  their light moves with the flame; guards and the light gem still read the steady light. The preset is a
  command-line option only: no menu changes it, and it is not saved.
- **graphics:** The night looks better (WISH-083). Torches and braziers no longer throw a dark shadow of their own
  bracket or bowl on the ground. The lawn is darker and greener, plaster no longer outshines the torch light, and the
  moonlight and the night's ambient light are less blue, indoors too. Leaves show their shape, lit windows glow
  through a curtain, roofs and trees stand out against a brighter horizon, and the vignette is lighter. The ground
  mist is thinner, with a low, uneven top, a wide soft rim and holes instead of flat-topped slabs, and it glows less
  beside burning torches and braziers. Low kerb stones edge the yard's paths; they are looks only, change no footstep
  or collision, and `--quality low` leaves them out.
- **hud:** Guard lines, prompts, notices and the status line carry a dark shadow, so they stay readable over
  torch-lit stone.
- **app:** A `--screenshot` waits until the graphics card has built its shaders, at most 600 frames, so the first
  run of a preset no longer saves a black world. While it waits, the game world stands still, so the picture shows the
  world of the frame it came due on. It prints a `screenshot hold:` line to stderr with the frames it waited; a
  `--headless` run never waits.
- **graphics:** The speed of the presets, measured on one graphics card of a busy computer (medians of pairs and runs):
  `high` keeps 92 to 107 % of the frame rate of 0.3.0. `low` draws 1.4 to 2.2 times as many frames as `high`, `ultra`
  63 to 69 %, and `medium` gains little over `high` in most places. The figures and their conditions are in
  [the graphics design, section 7](docs/design/graphics.md#7-results).
- **app:** `--uncapped` is for timed `--offscreen` runs: it lifts the cap of 60 frames per second and waits for the
  graphics card after each frame. In a window it changes nothing, and it cannot be combined with `--screenshot`.
  A rendered automated run prints a `render:` line with its frame rate after the first
  60 frames. The frames a run waits before it quits (BUG-003) keep 60 per second and are not in that line.

### Fixes

- **app:** A closed output no longer stops the game (WISH-081). When the program that reads its messages is gone, the
  game ignores the failed write. Before, an automated run (`--autoplay`, `--script`) and a wrong option then ended with
  exit code 101.

### Documentation

- **media:** The README shows eight pictures from real play and only one menu picture (WISH-082). Each comes from a
  short scripted run, and a headless test checks that its frame shows the scene.

### Compatibility

- **saves:** An old `saves` folder in the working folder is still used while the data folder holds no save, so saves
  of 0.6.1 and older keep loading when you start the game from the same folder. Nothing is copied or moved. When both
  folders hold saves, the data folder wins. To move old saves, copy the files of `saves` into the data folder and
  rename the old folder (see "Where your saves are" in the user manual). Quicksaves stay at version 4.
- **graphics:** The game starts with the `high` look. On a slow computer, start it with `--quality low`.
- **app:** The program is larger: 134 MB, against 119 MB in 0.5.2, because the photo-scanned textures are built in.

### Open checks

- **audio:** The recorded listening check of the sound output (WISH-021) has not been run, as in 0.6.0 and 0.6.1. No
  sound code changed.

## 0.6.1 - 2026-12-23

### Fixes

- **app:** Quitting the game in its first seconds no longer crashes it (BUG-003). A quit now waits until the graphics
  card has finished the work it started: about one second right after the start, and hardly noticeable later. For a
  player the wait is limited to 60 frames, about one second. On a slow machine, a quit in the very first
  moments can still end too early. An automated run (`--frames`, `--offscreen`, `--script`, `--autoplay`) waits at most
  600 frames and prints a `quit wait:` line to stderr with the frames it waited; a `--headless` run quits at once.
- **app:** A recorded run (`--record`) with `--frames N` also saves the picture of its last frame N. Before, that
  picture was lost.

### Compatibility

- **saves:** Quicksaves and profiles of 0.6.0 load unchanged.

### Open checks

- **audio:** The recorded listening check of the sound output (WISH-021) has not been run, as in 0.6.0. No sound code
  changed.
- **known issues:** While the window is minimised or hidden, a quit can wait until the window is shown again.

## 0.6.0 - 2026-12-23

### Features

- **audio:** A harp plays in the main menu and the briefing. Its strings are plucked in code, and the tune is an
  original one in D Dorian that loops without a cut. In a job the harp comes back quietly, now and then, in short
  phrases with long silences between them. It falls silent within 2 s when a job starts or when a guard or a dog
  notices something, and it comes back after 20 s of calm. Guards never hear it. Start the game with `--no-music`
  to play without it.

### Fixes

- **guards:** A guard who sees you carry a body raises one alarm and then gives chase. Before, he raised a new
  alarm with every metre you walked and never chased you. A sleeping guard woken by a noise now sees as far as
  any guard. A guard's cry of pain after a hit is no longer lost when another guard calls out right after it. An
  alerted guard who shrugs off the blackjack from behind no longer gets the line "Never the front".
- **dogs:** A dog barks at a body it finds, even a friendly dog and even when you are far away. Before, it only
  growled and then ignored the body for good. A dog that gives up on meat it cannot reach no longer ignores a
  nearer piece you threw just before: each piece gets its own 15 seconds.
- **player:** Wounds slow you down as the manual says: severely wounded, you move at 60 % of your normal speed.
  Before, only carrying a body slowed you.
- **levels:** The mansion's kitchen fire now lights the kitchen for the guards too, not only on screen. The
  walnut-tree route stays dark.
- **items:** Keys are carried as keys, not as loot worth 0 crowns; the message reads "Took Strongbox Key". Doors
  and chests open with the keys you carry. Things behind a wall or a closed door no longer show a prompt and can
  no longer be taken through it. A thing you have no room for stays where it lies and no longer counts as taken; a
  full quiver now says so. Taking a single arrow reads "Took 1 arrow".
- **saves:** A level start or a load no longer plays a landing sound or makes a landing noise, so a guard near the start no
  longer hears you arrive. A chest lid you held
  half open when you saved stays shut after a load instead of flying open with a creak. Smoke from a candle you had
  just put out is gone after a load. A saved map that does not fit the level loads as unexplored instead of keeping
  what you explored after the save. A damaged quicksave with impossible values is put right on load: health above
  its maximum or below zero, more stamina than your wound allows, a weapon in hand you do not carry, a chest lid
  more than open.
- **menus:** A mouse click on "Take the job" in a briefing now always starts the job, also on a fresh profile. On
  the job board, a key pressed in the same frame as the free-choice switch is no longer lost. A
  profile with a repeated best run, or a best run for a job never finished, is refused and kept as
  `profile.json.bad`, like other damaged profiles.
- **cli:** An option whose value is missing now says so instead of taking the next option as its value.
- **text:** A zero-width joiner joins only emoji, so text around it is counted and wrapped correctly.
- **build:** The coverage gate counts production code only. Before, test code inside the source files counted too.
  The floor for branch coverage rises from 94 % to 99 %.
- **build:** The `-dirty` mark of the build label counts only changes to the sources (`crates/`, `Cargo.toml`,
  `Cargo.lock`).
- **build:** The check tools for Markdown, Mermaid, Python and YAML are installed from lock files with exact
  versions and hashes (`tools/node/package-lock.json`, `tools/python/requirements.txt`) instead of `npx` and
  `uvx`. The locked Rust crates are updated; `rodio` stays at the version Bevy builds (DEF-002)
  and `puppeteer` at the version `mermaid-cli` accepts (DEF-003). A `katex` version with a known advisory is gone from
  the Markdown check.
- **ci:** CI requires the rendered smoke runs (`RR_E2E_RENDER=1`): it fails when it cannot render instead of
  skipping them. A version tag no longer starts a CI run of its own; the release workflow runs the full CI first. A
  release rehearsal packages every target on each push to `main` and `rc/*` branches. The tools stage checks that
  the browser for the diagram check is really there and installs it again when a CI cache lost it.
- **release:** Each archive carries `licenses/THIRD-PARTY.md` with the licence notices of every crate built into
  the game. The release checks its checksum file and that every target has its archive.
- **scripts:** The link check skips code blocks, and the PNG filters of the blank-frame check have tests.
- **docs:** Stale records are corrected, and tests in `scripts/tests/test_docs.py` check them against the code.

### Compatibility

- **saves:** Quicksaves stay at version 4. The published 0.5.1 quicksaves load unchanged (a test checks them). The
  keys of an older quicksave move into the inventory, and its doors stay as they were.

### Open checks

- **audio:** The recorded listening check of the sound output (WISH-021) has not been run for this release. The
  harp is checked by automated tests only.
- **known issues:** A run told to quit within its first seconds can crash on exit (BUG-003, also in 0.5.2; fix
  planned for 0.7.0). The frame rate was compared with 0.5.2 on a busy machine only.

## 0.5.2 - 2026-12-13

### Fixes

- **guards:** A guard who cannot reach where he wants to go no longer walks through walls. He walks to
  the nearest spot he can reach and plans again when a door opens or closes. A door that shuts behind a
  guard no longer lets him step back through it.
- **saves:** A quicksave is checked before it is written. If it would not load back, the game says
  "Could not save: the save would not load back. Nothing was written." and the old quicksave stays. A
  save file with a number that is too large is refused on load, and a refused save names its reason.
- **menus:** A click on a greyed-out row does nothing, a resting mouse no longer moves the highlight, and
  the keys of the main menu no longer act on the Controls page.
- **player:** Arrows, sword and blackjack aim from the leaned view when you lean.
- **items:** A knock-out is heard once, a body is put down on your side of a door, and stamina comes
  back whatever you hold (before, only with the bow in hand).
- **map:** The map frame has the shape of the map, the map paints only changed cells, and an old map notice
  or smoke no longer stays on screen after a mission ends.
- **audio:** Finished sounds are removed also when no sound device is present.
- **campaign:** The patrol checks cover the last leg back to the first point, and a patrol step read from
  a save at the largest index wraps to the first point instead of overflowing.
- **build:** The quality gate fails without coverage data, the release notes list every commit type, the
  mutation job has read-only access, and the branch coverage floor is 94 %.

### Compatibility

- **saves:** Quicksaves stay at version 4. Quicksaves of 0.5.1 load in 0.5.2, and 0.5.1 loads the
  quicksaves of 0.5.2 (checked with the published 0.5.1 build).

## 0.5.1 - 2026-12-13

### Fixes

- **audio:** The game plays sound again. Versions 0.4.0 and 0.5.0 played no sound at all: the synthesized
  sounds were stored but never handed to the audio player. Sounds in the world now start where they happen.
- **campaign:** The Mansion and the Warehouse start with the best gear: the bow, the sword, the blackjack
  and 20 broadhead, 20 water and 20 blunt arrows. The practice yard keeps its bow lesson.
- **release:** The archives carry the licences of the two built-in fonts. Each target gets its own
  software bill of materials, the changelog is attached as a file, and the release stops when the tag
  does not match the version.
- **build:** `serde` and `serde_json` are pinned exactly; eight locked crates are updated.
- **docs:** A new README with live badges. The architecture views are checked against the code and split
  into readable diagrams. The manual lists the mouse wheel (arrow type), F3 and Q, and gives the real
  hearing ranges of a cat's scream and a dog's bark.

### Compatibility

- **saves:** Quicksaves stay at version 4: 0.5.0 quicksaves load in 0.5.1. A 0.5.0 mission quicksave
  keeps the gear it was saved with; restarting the mission gives the new kit.

## 0.5.0 - 2026-12-12

### Compatibility

- **saves:** Quicksaves stay at version 4: 0.4.0 quicksaves load in 0.5.0. A check places the player and
  every guard at each 0.4.0 start and route point, and none of them starts inside a new tree,
  hedge or piece of furniture. A quicksave made somewhere else in a level is not covered by that check.

### Features

- **game:** New prop models: braziers with live flames, torches on iron brackets, barrels, crates,
  tables, benches, bookcases and desks, with bevelled edges and smooth shading.
- **game:** Fixtures: four-poster beds with canopies and blankets, straw pallets, ladders, plank doors,
  knotted climbing ropes, kitchen pots and hanging pans, shelves and archery butts.
- **game:** Trees and bushes: oaks, birches and pines, bushes, clipped and loose hedges in all three
  levels. Crouch in a bush to hide; walking through leaves rustles, and guards hear it.
- **game:** Guards with shaped bodies, faces, fitted hair, draped clothes and hands. A bored guard
  breathes, shifts its weight and glances about. Some guards walk on a wooden peg leg: slower, with
  a limp and a wooden tock on every other step on hard floors.
- **docs:** A release gallery shows the practice yard in every release, and a performance page records
  a CPU profile after each merge.

### Fixes

- **game:** The desk plinth no longer flickers against its pedestal.
- **game:** The yard torches sit in brackets that reach the wall.
- **game:** Ring-shaped tubes (brazier rims, candle rings, the purse cord, the blackjack strap) close
  without a seam or a twist.
- **game:** A bored guard's idle glance fades out when the guard turns alert, instead of stopping at once.
- **game:** Each kitchen pot has its own look.

## 0.4.0 - 2026-12-12

### Compatibility

- **saves:** Quicksaves are now version 4 and store cats, dogs and meat. Version 0.3.0 and older
  cannot load them. Older quicksaves still load.
- **profile:** With free choice of jobs you can finish jobs out of order. Version 0.3.0 cannot read
  such a profile: it starts a new one without a word and overwrites the file at its next save, so
  going back to 0.3.0 loses money and progress. Copy `profile.json` before you go back. From 0.4.0
  on, an unreadable profile is first kept as `profile.json.bad`.
- **controls:** J now opens the journal; the lessons and tasks at a glance stay on Tab.
- **linux:** On Wayland the title bar of the window no longer shows the game's name.

### Features

- **game:** A journal on J: the current task with a hint, the lessons or tasks done so far and the
  loot, on a parchment card over the paused game.
- **game:** Cats and dogs live in the levels. An annoyed cat hisses, then screams and runs, and
  nearby guards come to look. A dog growls, then barks. Throw it meat with G and it forgets you for
  a while. A note explains each animal the first time you meet it, with your real keys.
- **game:** Free choice of jobs: take any job in any order. Switch it off on the job board to play
  the campaign in order. A job you finish always counts and pays, whatever the setting.
- **game:** The tutorial teaches eleven numbered lessons. A lesson done early is ticked at once;
  sneaking past Gerald and the last lesson count only in their turn. The hint line, the objectives
  panel, the journal and the briefing all count them the same way.
- **game:** The briefings, lesson hints, journal lines and job board texts are rewritten: clear about
  what to do, and still the voice of a cheerful thief. The practice guard is Gerald everywhere.
- **game:** An About page in the main menu: who made the game, how to reach the author, the project
  page, the license, the Rust version and each direct dependency with its version and license.

### Fixes

- **game:** A restart or load chosen in the pause menu happens in the same frame, so the next choice
  is not lost.
- **game:** The crouch hints say "hold", because crouch is held by default.
- **game:** The controls page names slot 1 the blackjack and slot 2 the sword, as the game does.

### Build

- **coverage:** The branch coverage floor rises from 92 % to 93 % (measured 93.24 %).

- **deps:** Only the Bevy parts the game uses are built. The title-bar font stack (ttf-parser) is
  gone, and with it a security advisory.
- **ci:** The runners no longer install libudev and drop a flaky package source before updating.

## 0.3.0 - 2026-12-11

### Features

- **game:** Health comes back while you stand or crouch still: 1 point every 2 seconds. Moving,
  taking a hit or pausing restarts the count.
- **game:** The game says which build runs: the first line at startup, `--version` (or `-V`), the
  corner of the main menu and the Credits page, for example `Rust & Robbery 0.3.0 (abc1234, release)`.
- **game:** The menu sounds like a tavern: a knock on the table, a rustle of parchment, a coin clink.

### Fixes

- **game:** Things in an open chest lie on a quilt, large and centred, so you can see them; they no
  longer reach into the closed lid, and aiming at them picks the thing, not the chest.
- **e2e:** The rendered smoke run shows the yard from its middle again.

## 0.2.0 - 2026-12-11

### Features

- **game:** A tavern main menu with New game, Continue, Controls and Credits, and a job board that
  shows each job, its best run and why a locked job is still locked.
- **game:** A parchment pause card over the stopped game: resume, journal, save, load, restart, quit.
- **game:** The Merchant's Mansion and the Guild Warehouse are playable from the menu, from briefing
  to debrief, each with its own guards, loot and route. Missions unlock in a fixed order.
- **game:** Treasure chests: tap F to yank the lid open (loud), hold F to ease it open (silent),
  locked chests need their key. Take the top item, then the rest.
- **game:** Pickups glint softly when you look at them; valuables twinkle in the light.
- **game:** A lower moon, a stronger band of stars and ground mist that torches light up.
- **game:** New models for the bow, the sword and the blackjack in hand, detailed guards with
  clothing and gear, and furnished levels with candles, bread, goblets, purses and furniture.
- **game:** Footsteps that sound like the floor (stone, wood, gravel, carpet), creaking boards,
  clacking stones and loud falls that guards can hear.
- **game:** End-to-end journeys through the built game, scripted input (`--script`), frame
  recording (`--record`) and GIF clips of the tutorial in the docs.

### Fixes

- **game:** The fixed-step world stops in the menus; weapons in hand no longer warp.
- **game:** Locked mission doors are locked again after a restart or a quickload.
- **game:** Sound state is reset when a save is loaded; a profile that cannot be saved is reported.
- **game:** An `--autoplay` run that never reaches a level fails after two minutes instead of
  running forever; a script `exit` is refused together with `--autoplay`.
- **game:** A `--record` folder that cannot be created stops the run with a clear message.
- **game:** Input scripts may start with a UTF-8 byte order mark.

## 0.1.0 - 2026-12-10

### Features

- **core:** Engine-free rules for stealth, guard AI, inventory, health, bow, missions, saves, campaign,
  profile, animals and the main menu.
- **game:** Playable tutorial "Old Benedikt's Practice Yard": guards with sight and hearing, light gem,
  blackjack, sword, bow with broadhead, water and blunt arrows, loot, map, F5/F9 saves, pause menu,
  synthesized sound, night sky with stars and ground mist.
- **game:** Mansion and warehouse levels can be walked with `--mission` (preview; missions follow in 0.2.0).
- **game:** `--autoplay` and `--headless` run the whole tutorial without a player for end-to-end tests.
