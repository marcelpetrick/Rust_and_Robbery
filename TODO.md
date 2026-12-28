<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# TODO: what is left after 0.10.0

State on 2026-12-28 (Berlin). The owner asked to finish what was in progress, start nothing new and write down the rest.
This page is the list to pick work from. Details live in the linked pages:

- [docs/plan.md](docs/plan.md): every release, done and planned.
- [plans/v0.11.0.md](plans/v0.11.0.md): the next release in full, red-teamed three times.
- [docs/decisions/0002-owner-wishes.md](docs/decisions/0002-owner-wishes.md): each wish with its acceptance check.
- [questions.md](questions.md): the questions; the owner changes an answer by editing it.

To start again: read this page, make `rc/v0.11.0` from the tag `v0.10.0`, and follow the first row of the next table.

## 1. Left over from 0.10.0

| Task | Why it is open | Done when |
|---|---|---|
| T5, the frame-rate run on a quiet computer (Q48, Q69) | The computer was never quiet: load 48 to 127 on 20 threads during P10 | The 5-minute load is below 1.0, no build runs, and every level is measured once into `docs/performance.md` by section 5 of the [graphics design](docs/design/graphics.md) |
| 60 FPS on `high` (WISH-047) | No profiling run has reached it; the runs are taken on a busy machine | The quiet run shows 60 FPS or more in every view, or names the hot spots to fix |
| `flate2` 1.2.0 (DEF-005) | One day old; it changes the library that unpacks pictures | Next maintenance cycle: taken with a green pipeline, or the entry renewed |
| `rodio`, `puppeteer`, `katex` (DEF-002 to DEF-004) | Bevy and `mermaid-cli` hold them back | Their next releases accept the new versions |
| Known limits of the arrows | Accepted in the review records | Listed in the [changelog](CHANGELOG.md), 0.10.0, "Known limits", and [plan v0.10.0](plans/v0.10.0.md), section 11 |

## 2. Next release: 0.11.0 "the fight, part 4"

Guards fight back: a wind-up you can see, a strike, a recovery, the parry, your block, and turns between guards
(WISH-068). Fighting stays possible, but costly and loud.

### Studies

| Study | Question | State |
|---|---|---|
| S1 to S6 | Stairs, duel numbers, saved fight state, block timing, the guard's poses, journeys | Done: [stairs](docs/reviews/v0.11.0-stairs-study.md), [fight](docs/reviews/v0.11.0-fight-studies.md), [duel model](docs/reviews/v0.11.0-duel-model.md), [poses](docs/reviews/v0.11.0-pose-study.md) |
| S7 | Which tops of today's levels lie out of every guard's reach? Needed before F6. Method: ask `floor_nav` of each floor as section 6.4 of the combat design says, and recount the table of its section 15 | Not started |

### Commits, in this order

The full checks of each row stand in [plan v0.11.0](plans/v0.11.0.md), section 7.

| ID | What | Main files | Needs | State |
|---|---|---|---|---|
| M0 | The duel model as a script with its test | `scripts/duel_model.py` | S2 | Done, in 0.10.0's tree |
| F1a | Guards wind up, strike and recover instead of the catch; a sword hit takes 50, Gerald's practice sword 34; saves become version 6. The largest commit | `rr_core/src/ai/`, `save.rs`, `rr_game/src/guards/`, `vitals.rs`, `savegame.rs` | S3, S4, S6 (done) | Not started |
| F4 | You see the weapon drawn and swung, and hear the grunt, the whoosh and the thud | `guards/model/`, `sfx.rs`, `audio/` | F1a (S5 is done) | Not started |
| F1b | A guard follows a backing player, runs at a drawn bow, keeps you in sight for 2 s | `rr_core/src/ai/` | F1a | Not started |
| F2 | Guards take turns, a third brings a second blow, they stand round you | `rr_core/src/ai/`, `guards/` | F1b | Not started |
| P12 | Profiling run | `docs/performance.md` | F2 | Not started |
| F3 | A guard parries from the front, opens in his strike and recovery, one wound per blow | `rr_core/src/ai/`, `equipment.rs`, `sfx.rs`, `play-duel.txt` | F4, F2 | Not started |
| F5 | Block with the sword, cuts cost stamina, the yard tells you how (Q92) | `equipment.rs`, `health.rs`, `tutorial.rs`, `viewmodel/` | F3 | Not started |
| F6 | A guard who cannot reach you, and every servant, keeps away and calls for help (AI-008) | `rr_core/src/ai/`, `guards/` | F2, S7 | Not started |
| F7 | New timing of the journeys, only if a commit leaves one | `autoplay/` | F6 | Probably not needed (S6) |
| M1, P13, R1, R2 | Maintenance, profiling, version and texts, pictures and clips | See the plan | All above | Not started |

What the studies add to F1a, beyond the plan's row:

- Clear the fight that was running before a load on a guard who is missing from the save.
- Reset the token list and the block before the restart snapshot.
- Save or deliver a pending alarm call before a save.
- Judge presses, contacts and phases by their game time, in order; at an exact tie the guard's contact comes first (S4).

What study S5 adds to F4 (proposed, to be decided when F4 starts):

- The rig aims the blade at the contact; posed with fixed angles alone, the tip falls 0.31 to 0.44 m short.
- Three tests that read the guard's raised arm break once he draws a weapon: F1a should test the values
  `GuardWalk.arm` and `.blow` instead. `an_arrow_in_a_walking_guard_moves_with_him` (`arrows/stay/tests.rs`) needs his left arm.
- After a load in the middle of a search the weapon shows after the 0.6 s of the draw, not at once.
- The look on screen was not seen: look at it on a GPU before F4 merges.

Also open for 0.11.0: the wall case of Q79 as a game test after F2 (if an average player beats three guards, it goes to
the owner before R1), and the edits of the [combat design](docs/design/combat.md) listed in section 11 of the plan.

## 3. After that

### 0.12.0 "the fight, part 5"

No plan file yet. Input: the stairs study (four commits proposed) and sections 11 of the plans v0.10.0 and v0.11.0. Also
three tidy-ups: `BlowLine` and its door `Leaf` into `interact/blow_line.rs`, the dead guard side of `Frame::shield`,
boards and beams under the warehouse roof.

| ID | What the owner asked for | Priority |
|---|---|---|
| WISH-066 | Fallen guards lie where they fell, and they fall in different ways: forward, sideways, to the knees first, or against a wall or a table. | Should |
| WISH-086 | Guards walk stairs: a guard whose round has a post on another floor walks there and back. | Should |

### 0.13.0 "the satchel"

| ID | What the owner asked for | Priority |
|---|---|---|
| WISH-031 | High-quality dependencies; replace weaker ones even at the cost of rework; "the most fancy stuff". | Should |
| WISH-053 | Splendid items and weapons, with nice animations when they are used. | Should |
| WISH-058 | First-person gloved hands: leather gloves hold the bow, draw the string, grip the sword, pinch candles and open chests. | Should |
| WISH-059 | Weapon sway: the bow and the sword move a little as you walk, turn and breathe; calmer when you crouch or stand still. | Could |
| WISH-062 | Loot sounds: each kind of loot gets its own self-rendered pickup sound (coins clink, a ring tinkles, bread is soft). | Could |
| WISH-069 | Picking locks as a small game: 3 to 5 pins, each lifted until it sets with a click; too much force drops a pin with a scrape that guards can hear; a broken pick costs time; the world keeps running. | Should |
| WISH-074 | A textured dog: fur colour and short strands, lighter belly, dark nose and paws, a smoother body at the head and legs. | Should |
| WISH-075 | Every item has its own look: an iron key for each key, and its own model for each mission item; the fallback jar only for jars. | Should |
| WISH-076 | A satchel the player opens: food, keys, loot, arrows and tools with their drawings; the player chooses what to eat and when; the world keeps running; eating takes a moment and makes a small noise; a weight limit. | Should |

### 0.14.0 "the night"

The sound plan of WISH-032 and WISH-052 was written against 0.3.0 and never reviewed: write it again first (Q91).

| ID | What the owner asked for | Priority |
|---|---|---|
| WISH-032 | Natural, self-generated sounds for jumps, steps, running, crouching and hits; owls and a night atmosphere in surround. | Should |
| WISH-051 | A beautiful moon and night sky; the moon drifts slowly across the sky, its invisible light casting the shadows. | Should |
| WISH-052 | Night ambience: owls, crickets, wind in the trees and an occasional bird, from time to time. | Should |
| WISH-060 | HUD restyle: the status line, the light gem and the hints get a parchment-and-ink look that matches the menus. | Could |
| WISH-061 | Town horizon: rooftops, a church tower and a few lit windows beyond the walls, so the levels do not end at a black sky. | Could |
| WISH-070 | A main menu on a drawn town map: aged, stained parchment with torn edges, the three jobs marked on the map, headings and entries in the book letters (UnifrakturMaguntia) with decorated first letters. | Should |
| WISH-078 | Darker nights: faint moon and sky light, thicker drifting fog that glows around flames, more wall torches and braziers, light only where flames glow; every flame can be put out. | Should |

### 0.15.0 "the houses"

| ID | What the owner asked for | Priority |
|---|---|---|
| WISH-063 | Wall carpets: tapestries with woven patterns in faded colours, on a rod, a little uneven at the hem; mostly in the mansion's rooms and halls, a few in the warehouse office. | Should |
| WISH-064 | Houses that look lived-in, not clean: soot, damp stains, chipped plaster, moss, worn floors, cracks and patched spots. | Should |
| WISH-065 | Medieval houses with nooks and crannies: overhanging half-timbered floors, steep uneven roofs, alcoves, niches, window bays, low doorways and crawlspaces; every nook is a dark place to hide or a second way round. | Should |
| WISH-080 | Five real missions plus the training yard, tied by one plot (the Mansion and the Warehouse are jobs 1 and 2). | Must |

### Later, no release named

| ID | What the owner asked for | Priority |
|---|---|---|
| WISH-039 | A storyline across the campaign: the thief starts as an apprentice, takes easy jobs first, then harder and harder goals, and in the end finds out he is the illegitimate son of the last mansion's owner, a very rich man. | Must |
| WISH-040 | Five missions, and you can always retry a mission. | Must |
| WISH-041 | Level layouts with bushes, trees, nooks, crannies and shadowy places; the last mission is the rich father's spooky, dark house with lots of guards. | Must |
| WISH-042 | Servants who are sometimes helpful if you offer them an apple. | Should |
| WISH-043 | 100 % test coverage. | Must |
| WISH-044 | End-to-end tests that show the features work. | Must |
| WISH-045 | Linters and best-practice checks for the Rust code. | Must |
| WISH-047 | Well-modelled figures and houses; while the frame rate stays playable, add more polygons; nice and shiny. | Should |
| WISH-048 | Water to show off: a small creek, a spring or a well. | Should |
| WISH-049 | Glass that can be broken: drinking glasses, bottles and window panes. | Should |
| WISH-050 | A fire arrow sets straw on fire; the fire burns for a while and then dies down. | Should |
| WISH-077 | Natural outdoor ground: gentle slopes, bumps and hollows; floors inside stay level; everything stands on the ground; the player, the guards and the dog walk on it. | Should |
| WISH-080 | Five real missions plus the training yard, tied by one plot (the Mansion and the Warehouse are jobs 1 and 2). | Must |

## 4. Waits for the owner

- **Mutation testing** stays off until the owner writes "now we do mutation testing" (Q53). So there is no mutation badge.
- **Proposed answers that hold unless changed:** Q80, Q81 and Q90 to Q93 in [questions.md](questions.md). Q90 is the big one: the
  attacks come before the stairs, and the falls (WISH-066) come one release later than first said.
- **A listening check on the speakers** (steps, voices, the snap of a broken arrow): only when the owner says so.
- **MAJOR version** (1.0.0): only the owner raises it.
