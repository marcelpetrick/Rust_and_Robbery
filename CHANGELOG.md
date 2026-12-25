# Changelog

All notable changes are listed here. The format follows Conventional Commits.
The release job writes the GitHub release notes from the commits with `scripts/release_notes.py`; from 0.5.0 on, the
hand-written section of this file is put above them.

## Unreleased

### Features

- **cli:** New option `--no-hud` hides the overlay of the playing game for clean pictures (WISH-082): FPS counter,
  status line, light gem, crosshair, lesson line, objectives list, notices, prompts, subtitles and the journal note. The
  game rules, the `--script` report, menus and the pause, journal and map pages stay as they are. It works in a window
  and with `--screenshot`, `--record` and `--offscreen`; `--headless` refuses it, as it refuses `--quality`.
- **media:** `scripts/play_pictures.sh` takes the README pictures with `--no-hud --quality ultra` unless
  `RR_PICTURE_OPTIONS` names other options (WISH-082).
- **media:** Five new README scenes from real play (WISH-082): the mansion court with the lit house and Gustav's
  lantern, the hall with Bruno walking away below the gallery torches, the warehouse hall with its brazier and Lorenz
  walking past, the quay with the moon, the torch at Ewald's hut and Ewald standing, and Gustav at the gate between two
  burning torches. `play-patrol` and `play-warehouse` are gone; the kitchen picture moves to the pantry door, where
  Ottilie crosses before the hearth without noticing the thief. Each scene has a headless check. A listed picture now
  counts wherever it stands in the README, not only in a table.
- **media:** `./localPipeline.sh clips` records with `--no-hud --quality ultra` unless `RR_CLIP_OPTIONS` names other
  options, and takes three clips of single scenes from `docs/media/scripts/clips.txt`: Bruno passing in the hall, a
  knock-out and a snuffed candle (WISH-001, WISH-082). A headless test keeps every standing guard out of the camera.
- **menu:** A new main-menu entry **Graphics** lists the four presets with one line each on what they do and marks
  the one in use (WISH-084). Enter switches at once and saves the choice with the campaign profile, so the next start
  uses it too. A profile from 0.7.0 loads unchanged with `high`; an unknown value reads as `high` and keeps the
  career. `--quality` still wins for one run and is not saved. `--menu graphics` opens the page.
- **menu:** When the game uses the system's data folder and an old `saves` folder still holds saves, the main menu
  says which folder is used and which one is left alone (WISH-085). It names the old folder with its whole path, so a
  player who starts the game from a launcher can find it. Long folder names are shortened at the front.
- **audio:** The bow has new sounds (WISH-035): three short creaks of the draw, each higher than the one before, a
  new shot with the whoosh of the arrow, and the dull slap of a dry fire. The creaks and the slap are softer than the
  shot (DEC-SND-012).
- **weapons:** Keys 4 to 8 choose the arrow kind (broadhead, water, fire, blunt, poison) and take the bow in hand
  (WISH-035). A new arrow goes onto a slack string, so a draw in progress starts over. An empty kind is refused with a
  short note, and without a bow the choice waits for one. The keys can be rebound on the Controls page, and input
  scripts name them `broadhead-arrow` to `poison-arrow`.
- **weapons:** Sword and blackjack blows now land when the weapon is seen to meet the target, not on the key press
  (WISH-034): a cut lands 0.195 s after a quick click, a cosh 0.23 s after the press. Reach and "from behind" are judged
  at that moment, from the leaned eye, with today's reach and cone. Sword cuts alternate sides, and holding the attack
  key for 0.3 s turns the cut into a thrust (contact 0.51 s after the press). A cut leaves a short fading trail and
  kicks the view a little. Switching weapons, a load or the end of the mission drops a blow; a paused game holds it.
  A cosh from the front gives the guard time to see it coming: it only startles him, and he hunts the player.
  `--pose` takes `windup`, `swing` and `thrust` for pictures of each blow.
- **bow:** The drawn bow comes in towards the cheek, its limbs bend with the draw and ring after the shot, the bow
  jumps forward out of the hand, and tired arms tremble when it is held too long (WISH-035). The nocked arrow rests on
  a leather shelf above the grip. A draw creaks three times, higher each time; the groan now marks the arm tiring at
  full draw. A release with too little draw dry fires: a slap, and the arrow stays on the string. After a shot the
  next arrow is on the string 0.35 s later, also while the bow is put away, and a new draw waits until it is there.
  `--pose halfdraw` shows the bow half drawn.
- **weapons:** A fire arrow burns (WISH-035). On the string it glows and lights the archer a little (0.12, a third of a
  candle): in the dark a crouched archer with a burning arrow is more than four times as easy to see, and the light gem still
  reads dark. In flight and for 8 s after it sticks it lights what is around it, up to 2 m for the rules; a water splash
  puts it out at once.
- **script:** The `report` line of an input script ends with `| quality <preset> | saves notice <text or none>`.

### Fixes

- **viewmodel:** The sword at rest hangs lower and further right, its point forward: the point stays below 60 % of the
  picture height and the blade keeps clear of the crosshair and the middle third (WISH-034, X2). The trail of a cut is
  a thin, faint streak behind the outer third of the blade instead of a milky sheet to the edge of the screen: it fades
  to nothing towards the hilt and at its tail, lasts only for the fast part of the blow, and is lit like the blade and
  only adds light, so it darkens with the blade at night instead of glowing (WISH-034, X3).
- **bow:** The string meets both limb tips and the nock of the arrow at every draw, also while the limbs ring after a
  shot (WISH-054). The arrow's nock sits in the middle of the string, and its shaft lies on the arrow shelf beside the
  grip. Before, the nock hung 14 mm beside the string and the shaft ran through the limb. So the arrow now points a
  little outwards: 13° at rest, 3.6° at full draw. Its odd vane points away from the bow. The shelf moved out under the
  shaft. The fletching of every arrow is 6.5 cm long instead of 11 cm, so at rest it stays behind the grip. A string
  without an arrow stays straight while it rings.
- **app:** A player who quits in the first seconds after a cold start no longer crashes the game (BUG-004). A player's
  quit now waits for the graphics card like every quit: until the shaders it is building are done, at most 600 frames.
  After a cold start the game ended 10 to 13 s after the quit in the study. Before, a player's wait gave up after 60
  frames, and 0.7.0 crashed (exit 139) in 6 of 7 such quits, 11 to 14 s after the quit.

### Documentation

- **design:** The combat design is written (`docs/design/combat.md`, WISH-068): swing timing, reach measured on the
  ground, guards at arm's length for 0.8.0; guard attacks with a wind-up, blocking, arrows that wound and difficulty in
  numbers for 0.9.0, each rule with its test. Revision 2 works in the first review of the design
  (`docs/reviews/v0.8.0-combat-design.md`): no blow through walls, a blow reaches feet up to 1.6 m above or below, a guard notices a
  hidden player he bumps into, wounds no longer cancel a guard's blow, guards run after a player who backs away and a
  drawn bow slows you, and blocking runs out of stamina. New owner questions Q61 to Q63 each carry a proposed answer.
  Revision 3 works in the second review: a guard who bumps into you knows you are there in every state; guards give
  way in narrow doors; a guard takes one wound per blow of his and cannot be knocked out mid-fight. Q63 now names the
  archer loop that free sprint leaves open. Revision 4 sets the height rule: with your feet 0.3 to 1.6 m above or below
  a guard's, your sword and his blow both reach 1.6 m (the blackjack 1.3 m), so height gives neither side the longer
  reach, and a guard at the foot of a stair reaches up it. A recount of every top and stair names what stays out of
  reach: the middle of the warehouse tea chests, of the dining table and of the yard's tunnel roof, and the high treads
  of each stair, all smaller than in 0.7.0 for a standing player. Revision 5 works in the third review and settles the
  rules of 0.8.0: a guard who bumps into you knows you are there for a second after the last bump; guards who meet
  head-on in a narrow passage give way to the one who hunts, and one who catches up follows; a jump does not carry you
  through a guard; a blow hits one target and needs a clear line eye to eye or eye to chest, as a guard's does. The
  blackjack reaches 1.5 m in an arc of ±30°: walking after a patrol you strike from as far as in 0.7.0, crouched or
  standing still from nearer (Q61 is reworded with these figures). Guards upstairs who plan on the ground floor's grid
  are recorded as BUG-005. The numbers of 0.9.0 get their own study.
- **reviews:** The study of Q51 is recorded: a quit in a minimised window ends within about 1 s on KDE, so no time limit
  is built; a limit of 2 s made the game crash during a cold start.
- **plan:** The plan of 0.8.0 "the fight" is written (`plans/v0.8.0.md`) and revised after its first two reviews: weapons
  that swing and connect, guards who keep arm's length and the bow fix, after a combat design and its review. The fight
  comes in two steps: 0.9.0 "the fight, part 2" brings guard attacks with a wind-up, arrows that wound and stay, and
  varied falls. The satchel moves to 0.10.0, the night to 0.11.0 and the houses to 0.12.0. New owner questions Q56 to
  Q58 and Q60 each carry a proposed answer.
- **readme:** A new front page: the mansion first, then a night in pictures, what you do there and four clips. The
  pictures load as small copies and link to the full size (WISH-082).
- **readme:** "Coming next" names the release of each planned item, and the README points to the plan of 0.8.0.
- **questions:** The owner's answers to questions Q42 to Q55 are recorded. The recorded sound check (WISH-021) may now
  run on a silent output, so nothing plays on the speakers.
- **reviews:** The sound check of 0.7.0 (WISH-021) is recorded: the silent output reads nothing without the game and
  carries the game's sound during an autoplay run. The release steps now name that silent output.
- **manual:** Choosing a preset in the menu takes effect at once and shows as soon as a level is on screen; the menu
  itself looks the same. The manual shows the Graphics page (`docs/screenshots/graphics.png`).
- **review:** The branch review of the Graphics page and the old-saves notice is recorded in
  `docs/reviews/v0.8.0-menu.md` (WISH-084, WISH-085).

### Build

- **e2e:** The rendered smoke runs also draw the Graphics page (`graphics.png`, E2E-021). A game test checks
  that `--quality` wins over the saved preset (WISH-084).

### Compatibility

- **saves:** Quicksaves and profiles of 0.7.0 load unchanged; quicksaves stay at version 4 (WISH-081, plan v0.8.0 D9).
  Tests read one quicksave of each level and one profile that the code of 0.7.0 wrote
  (`crates/rr_core/tests/fixtures/save-0.7.0`). Each quicksave loads as it was written and is saved again byte for
  byte, with its open chests, doused candles, knocked-out guards and carried loot. The profile keeps its finished
  yard and its 203 crowns and reads the `high` preset. The game loads each quicksave with F9 and plays on for five
  seconds.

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
