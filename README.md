# Rust & Robbery

[![CI](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmarcelpetrick%2FRust_and_Robbery%2Fmain%2FCargo.toml&query=%24.workspace.package.license&label=license&color=blue)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/marcelpetrick/Rust_and_Robbery?sort=semver)](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest)
[![Line coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/marcelpetrick/Rust_and_Robbery/badges/line-coverage.json)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml)
[![Branch coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/marcelpetrick/Rust_and_Robbery/badges/branch-coverage.json)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmarcelpetrick%2FRust_and_Robbery%2Fmain%2Frust-toolchain.toml&query=%24.toolchain.channel&label=rust&color=orange)](rust-toolchain.toml)
[![Bevy](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmarcelpetrick%2FRust_and_Robbery%2Fmain%2FCargo.toml&query=%24.workspace.dependencies.bevy.version&label=bevy&color=232326)](Cargo.toml)
[![Release build](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/release.yml/badge.svg)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/release.yml)
[![Downloads](https://img.shields.io/github/downloads/marcelpetrick/Rust_and_Robbery/total)](https://github.com/marcelpetrick/Rust_and_Robbery/releases)
[![Release date](https://img.shields.io/github/release-date/marcelpetrick/Rust_and_Robbery)](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest)
[![Last commit](https://img.shields.io/github/last-commit/marcelpetrick/Rust_and_Robbery)](https://github.com/marcelpetrick/Rust_and_Robbery/commits/main)
[![Commit activity](https://img.shields.io/github/commit-activity/m/marcelpetrick/Rust_and_Robbery)](https://github.com/marcelpetrick/Rust_and_Robbery/commits/main)
[![Top language](https://img.shields.io/github/languages/top/marcelpetrick/Rust_and_Robbery)](https://github.com/marcelpetrick/Rust_and_Robbery)
[![Repository size](https://img.shields.io/github/repo-size/marcelpetrick/Rust_and_Robbery)](https://github.com/marcelpetrick/Rust_and_Robbery)
[![Open issues](https://img.shields.io/github/issues/marcelpetrick/Rust_and_Robbery)](https://github.com/marcelpetrick/Rust_and_Robbery/issues)
[![Stars](https://img.shields.io/github/stars/marcelpetrick/Rust_and_Robbery?style=social)](https://github.com/marcelpetrick/Rust_and_Robbery/stargazers)

**Sneak into a medieval town at night. Take the loot. Leave unseen. Try not to laugh at the guards.**

[![The court of the Merchant's Mansion at night: lit windows in a half-timbered house, and Gustav with his lantern under the gate torches](docs/screenshots/small/play-mansion.jpg)](docs/screenshots/play-mansion.png)

Rust & Robbery is a free first-person stealth game for Linux and Windows.
You are a thief. You do not fight your way in. You stay in the dark, listen, and slip past.

**[Download the latest release](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest)** for Linux or Windows. No install, no account. Unpack it and play.

## A night in pictures

Every gameplay picture on this page is a frame of the running game at `--quality ultra`, with the on-screen texts hidden
(`--no-hud`). Nothing is painted over. Click one for its full size. The [user manual](docs/user_manual.md#gameplay-pictures) says how to take them yourself.

**The front door is the hard way in.** Bruno walks the hall with his lantern. His boots are loud. Yours had better not be.

[![The mansion hall: a stair climbs to a gallery, two torches light the far wall, and a guard with his back to you walks away](docs/screenshots/small/play-hall.jpg)](docs/screenshots/play-hall.png)

| | |
|---|---|
| [![The mansion kitchen: Ottilie reaches for the pot over the burning hearth and throws a huge shadow on the stairs](docs/screenshots/small/play-kitchen.jpg)](docs/screenshots/play-kitchen.png) | [![The warehouse hall: Lorenz walks by with his lantern, behind him the light of one brazier runs along the floor boards](docs/screenshots/small/play-brazier.jpg)](docs/screenshots/play-brazier.png) |
| The kitchen. Ottilie shouts first and asks later. | The guild warehouse. One fire, one Lorenz, and a lot of dark. |
| [![The harbour quay under the moon: old Ewald stands by the torch of his hut, a lantern moves far behind him](docs/screenshots/small/play-quay.jpg)](docs/screenshots/play-quay.png) | [![Gustav at the mansion gate between two torches, his lantern in his hand](docs/screenshots/small/play-gate.jpg)](docs/screenshots/play-gate.png) |
| The harbour quay. Old Ewald is on watch. More or less. | Gustav at the gate. Anything distracts him, including weather. |

### And what you do there

| | |
|---|---|
| [![Crouched in the shadow at the guild warehouse while a guard with a lantern walks by](docs/screenshots/small/play-shadow.jpg)](docs/screenshots/play-shadow.png) | [![Gustav runs at the thief with his lantern](docs/screenshots/small/play-spotted.jpg)](docs/screenshots/play-spotted.png) |
| Stay in the shadow... | ...or this happens. |
| [![Henrike knocked out by the blackjack, lying on the grass beside her lantern](docs/screenshots/small/play-knockout.jpg)](docs/screenshots/play-knockout.png) | [![The bow fully drawn in the dark street, aimed at the mansion gate](docs/screenshots/small/play-bow.jpg)](docs/screenshots/play-bow.png) |
| A blackjack makes a quiet evening. | Water arrows put out torches. Blunt ones make guards curious. |
| [![A candle on the rampart, just pinched out, and the dark around it](docs/screenshots/small/play-candle.jpg)](docs/screenshots/play-candle.png) | [![The tavern main menu: a table by candlelight and the menu on parchment](docs/screenshots/small/main-menu.jpg)](docs/screenshots/main-menu.png) |
| Pinch out a candle. The dark is yours again. | It all starts at a tavern table. |

**And when it comes to blades.** Gustav saw the thief coming. It did not help him much.

[![At the mansion gate, between its two burning torches, a sword cut from the right meets Gustav, and he jolts back](docs/screenshots/small/play-duel.jpg)](docs/screenshots/play-duel.png)

## The game in motion

![A sword fight at the mansion gate: Gustav takes a cut and parries the next, his first blow misses, the thief catches the second on the sword, and Gustav falls between the gate torches](docs/media/duel.gif)

Three cuts at the gate. His mail buys him one more. It does not buy him a better evening.

| | |
|---|---|
| ![Bruno passes the crouching thief at arm's length and walks on down the hall, his lantern swinging](docs/media/pass.gif) | ![The thief creeps up behind Henrike and knocks her out with the blackjack](docs/media/knockout.gif) |
| Hold your breath. He is not paid to look left. | Good night, Henrike. |
| ![The thief draws the bow and hits a straw target](docs/media/bow.gif) | ![The thief pinches out a candle and the rampart goes dark](docs/media/douse.gif) |
| The bow. Your arms get tired. | One candle less. |

The [release gallery](docs/gallery.md) shows how the look grew from release to release.
The [user manual](docs/user_manual.md) shows the job board, the journal and the other pages.

## Why you will like it

- **Guards who see, hear and investigate.** A guard sees you in the light and hears your steps on stone.
  A noise makes the guard come and look. The guard searches, finds nothing, grumbles and goes back to work.
  Only sight makes a guard sure, and a guard looking for you says things like
  *"Probably rats. Big rats. Rats with boots."*
- **Light and shadow are your tools.** A light gem shows how visible you are. Pinch out candles,
  put out torches with water arrows, crouch in a bush and let the patrol walk past.
- **Writing that is funny on purpose.** The world is grounded: no magic, only candles, stone and mud.
  The people are not. Your mentor, Old Benedikt, on crouching:
  *"Crouch. Lower. No, lower. Think like a disappointed cat."*
  Mother Wrenna, the fence who hires you, on the first job:
  *"Do not ask what is inside the box. I did, and the answer was a toe."*

## What you can do

The game opens at a tavern table: the main menu. **New game** starts the tutorial.
**Missions** opens the job board. Free choice of jobs is on, so you can take the jobs in any order.

### Old Benedikt's Practice Yard

The tutorial has 11 short lessons. The line at the top of the screen always names the next one and its keys.

- Walk, sprint, crouch through a tunnel, jump onto crates and climb a ladder to the rampart.
- Pinch out a candle and watch your light gem go dim.
- Sneak past Gerald, the practice guard, without being seen. If he sees you, he comes at you with a wooden
  practice sword (34 health a hit); the first time he winds up at you, Benedikt tells you how to block.
- Pick up the bow and a quiver. The yard teaches the bow: draw it, hold it (your arms get tired) and hit straw targets.
- Knock out the straw dummy with the blackjack, from behind.
- Take Benedikt's lucky spoon and leave by the gate, unseen.

### The jobs

Two jobs from Mother Wrenna follow the tutorial:

- **The Merchant's Mansion.** Steal a silver reliquary box from the upstairs study.
  Climb the old walnut tree to the study balcony, or take the study key from the steward's desk.
  Gustav at the front gate is distracted by anything, including weather.
- **The Guild Warehouse.** Steal the harbour toll seal from the guild office.
  Climb a drainpipe to the roof, or borrow the loading door key from old Ewald while he sleeps.

You start each job with the bow, the sword, the blackjack and a full quiver:
20 broadhead, 20 water and 20 blunt arrows.
Missions pay for loot and tasks. They pay nothing for knockouts or kills.

### Everywhere

- Use water arrows on flames and blunt arrows as distractions. A noise draws a guard away. It never proves you are there.
- Knock out a guard from behind and carry the body out of sight. Put it down on a rug: that is quieter than stone.
- Swing the sword or the blackjack. Each blow winds up first and lands where the swing meets the guard, never through
  a wall. Cuts go diagonally; hold the button and the sword thrusts. A sword hit rings out, and the guard flinches.
- See your own gloved hands on every grip, and your view lean in with a blow that has a target.
- Guards have bodies. They step round you and each other. A guard who walks into you while you hide notices you.
- Guards fight back. A hunting guard draws his sword, stops about a metre off, winds up with a grunt and strikes for
  50: two blows end you. Step back in his wind-up and cut while he recovers. From the front he parries, so come from
  the side. Two guards take turns; from three on, two can strike at once.
- Block with the sword: hold the right mouse button in his wind-up. Each blocked blow and each cut costs stamina, and a
  block with too little stamina breaks. Servants carry no weapon and keep away, and so does a guard who cannot reach
  you.
- Guards walk through narrow doorways, so a search can follow you into the next room. A sentry leaves his post to
  look at a noise in the open, but never more than 8 m. A blunt arrow can draw Gustav away from the gate.
- Lift a latch, a bar or a bolt to open a mansion door from the right side. Opening one makes a noise.
- Shoot a guard in the head and he falls; in the body he is wounded, slower and angry. A quick shot glances off a guard
  who sees you. A sword cut from the front only wounds a guard who sees you; mail turns a slash, not a thrust.
- Draw the bow and you move at a crouching pace until the next arrow is on the string.
- Shot arrows stay: they stick in wood and drop from stone, one in four of those with a snap. Take them back with F, or
  pull them out of a guard who is down by picking him up.
- Look closely: the town is old. Guards' helmets, swords and mail have rust, and walls show damp, moss, cracks and
  crumbled tops.
- Put an arrow kind on the bow with keys 4 to 8. The string meets the arrow at every draw, and the drawn arrow points
  where you aim.
- Pick low, medium, high or ultra on the Graphics page of the main menu. The choice takes effect at once and is saved.
- Hide in a bush. Crouched in the leaves, you are a quarter as visible. Moving through them rustles, and guards hear it.
- Listen to the floor. Carpet and grass are quiet; wood creaks; gravel crunches.
- Listen for the peg-legged guards in the jobs. On hard floors their wooden peg goes "tock".
- Open treasure chests: tap F to yank the lid open (loud), or hold F to ease it open (silent).
- Meet cats and dogs. A cat screams when you rush past it. A dog smells you even in the dark;
  throw it a piece of meat with G and it forgets you.
- Read the journal (J): the task, a hint with your own keys, and what is done.
- Save and load at any moment with F5 and F9.

Every model and sound and most textures are made by the game's own code. The walls, floors, wood, ground, straw,
leather, cloth, iron, mail and rope wear CC0 photo scans from ambientCG, built into the program; start with
`--generated-textures` to see the generated look instead. Nothing is downloaded while you play.
You hear your steps change with the floor, boards creak, leaves rustle, chests creak, cats hiss and dogs bark.
A harp plays in the menu, and now and then, quietly, in a job (WISH-071, new in v0.6.0). Start with `--no-music` to turn it off.
Versions 0.4.0 and 0.5.0 played no sound by mistake; 0.5.1 fixes that.

## Install

1. Open the [latest release](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest).
2. Download the archive for your system and `SHA256SUMS.txt` into the same folder:
   - Linux: `rust_and_robbery-v<version>-x86_64-unknown-linux-gnu.tar.gz`
   - Windows: `rust_and_robbery-v<version>-x86_64-pc-windows-msvc.zip`
3. Check the download.
   - Linux: run `sha256sum -c SHA256SUMS.txt --ignore-missing`. You see `OK` after the archive name.
   - Windows (PowerShell): run `Get-FileHash -Algorithm SHA256 <archive>.zip`.
     The hash is the same as the line for that file in `SHA256SUMS.txt`.
   - If the check fails, delete the archive and download it again. Do not run it.
4. Unpack the archive. You get a folder with the game, the README, the license and a `licenses` folder with the
   notices of the fonts and libraries.
5. Run the game: `./rust_and_robbery` on Linux, or double-click `rust_and_robbery.exe` on Windows.
   The window opens at the tavern main menu. Press **Enter** for **New game**, read the briefing,
   and press **Enter** again. You stand in the practice yard at night.

The game draws with Vulkan (Linux) or Direct3D 12 or Vulkan (Windows). If the window stays black,
see [Troubleshooting](docs/user_manual.md#15-troubleshooting) in the manual.

## Controls

| Action | Default key |
|---|---|
| Move | W A S D or arrow keys |
| Look | Mouse |
| Jump, or mantle a ledge | Space |
| Crouch (hold) | Ctrl or C |
| Sprint (hold) | Shift |
| Lean left / right | Q / E |
| Interact: pick up, open, carry, pinch out a candle | F |
| Use weapon (click to cut or cosh, hold to thrust with the sword; hold to draw the bow, release to shoot) | Left mouse button |
| Block, or ease the bow (hold with the sword; press with the bow drawn) | Right mouse button |
| Blackjack / sword / bow | 1 / 2 / 3 |
| Broadhead / water / fire / blunt / poison arrow (also takes the bow in hand) | 4 / 5 / 6 / 7 / 8 |
| Next / previous arrow type | Mouse wheel down / up |
| Eat / throw meat for a dog | H / G |
| Tasks at a glance / journal / map | Tab / J / M |
| Quicksave / quickload | F5 / F9 |
| Restart (on the death screen and in the pause menu) | R |
| Pause and free the mouse | Esc |

The [user manual](docs/user_manual.md) explains every key, the screen, the guards, the tools and the missions.

## Build from source

You need:

- [rustup](https://rustup.rs/). It installs the pinned toolchain from `rust-toolchain.toml` by itself.
- On Linux, the system libraries for audio, input and windowing:
  `sudo apt-get install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev`.

Steps:

1. Clone the repository: `git clone https://github.com/marcelpetrick/Rust_and_Robbery.git`.
2. Enter it: `cd Rust_and_Robbery`.
3. Build and start the game: `cargo run --release -p rr_game`.
   Cargo rebuilds what changed, then the game window opens.

Always start the game with `cargo run`, so it is rebuilt first.
An old binary left in `target/` can still show bugs that are already fixed.
To see which build runs, start it with `--version`. It prints one line in the form
`Rust & Robbery <version> (<commit>, release)` and quits. Every start prints this line first.

Useful command-line options:

| Option | Effect |
|---|---|
| `--save-dir <dir>` | Where save files go. Without it the game uses the system's data folder, or an old `saves` folder in the working folder ([manual](docs/user_manual.md#where-your-saves-are)). |
| `--frames <n>` | Quit after `n` frames (smoke test). |
| `--screenshot <path>` | Save a screenshot and quit. |
| `--autoplay` | A scripted thief plays the whole tutorial (or the mission named by `--mission`). Exit code 0 means it succeeded. |
| `--headless` | Run the game rules without a window or GPU (with `--autoplay`, `--script` or `--frames`). |
| `--mission <tutorial\|mansion\|warehouse>` | Start straight in this level. |
| `--menu [main\|jobs\|controls\|graphics\|credits\|about\|briefing\|pause\|journal]` | Open a menu screen even in an automated run. |
| `--script <file>` | Play timed input from a file (see the [end-to-end plan](docs/testing/e2e-plan.md#input-scripts)). |
| `--record <dir>`, `--record-every <n>` | Save every (n-th) rendered frame as a PNG, for clips. |
| `--no-music` | Play without the harp music. |
| `--generated-textures` | Use only the generated textures instead of the photo-scanned ones (for comparison screenshots). |
| `--quality <low\|medium\|high\|ultra>` | Graphics preset for this run only (default: the one chosen on the menu's Graphics page, else `high`); see the [user manual](docs/user_manual.md#graphics-quality). |
| `--no-hud` | Hide the overlay of the playing game for clean pictures: FPS counter, status line, light gem, crosshair, lesson line, objectives list, notices, prompts, subtitles, journal note and debug text. Menus and the pause, journal and map pages stay. Works in a window too. Not with `--headless`. |
| `--uncapped` | For timed `--offscreen` runs: no 60 FPS cap and a wait for the GPU after each frame. The `render:` line at the end gives the frame rate. In a window it changes nothing. Not with `--screenshot`. |
| `--version`, `-V` | Print which build this is and quit. |

## Test

Run the whole pipeline, the same one CI runs:

```sh
./localPipeline.sh
```

It installs the pinned tools, then runs formatting, lints, tests, docs, the release build,
the end-to-end journeys, coverage (at least 99% line and 99% branch),
shell, Python (Ruff and Black), YAML, workflow, Markdown and Mermaid checks, and the security and license audits.
It stops at the first failure. When everything passes, the last line is `PIPELINE PASSED`.

Run one stage only, for example the unit and integration tests: `./localPipeline.sh test`.

Extra prerequisites for the full pipeline: Python 3.11 or newer (`python3`), `curl`, `shellcheck`,
[uv](https://docs.astral.sh/uv/) and Node.js with `npm`.
The E2E stage (`./localPipeline.sh e2e`) runs the end-to-end journeys in the built game, headless
(no window, no GPU): the tutorial, both missions, the main menu, the journal, saves and command-line errors.
See the [end-to-end plan](docs/testing/e2e-plan.md).
When a display or `xvfb-run` is available, it also renders screenshots and checks that none is blank.
That part needs a GPU; on a machine without a display it also needs `xvfb-run` and a Vulkan driver such as Mesa lavapipe.
Without either it prints a line starting with `e2e: SKIP`; `RR_E2E_RENDER=0` skips it on purpose.
CI sets `RR_E2E_RENDER=1`: then the stage fails without a display or `xvfb-run` instead of skipping.
Any other value of `RR_E2E_RENDER` stops the stage.

## Coming next

These are plans for the next releases. They are **not in the game yet**.
Each one is an owner wish in [the wish list](docs/decisions/0002-owner-wishes.md).

- Guards who walk up and down the stairs on their rounds (WISH-086, v0.12.0).
- Fallen guards that lie where they fell, in different poses (WISH-066, v0.12.0).
- Lock picking as a small game, with pins that click and scrape (WISH-069, v0.13.0).
- A satchel you open to choose what to eat and when (WISH-076, v0.13.0).
- A main menu on a drawn town map (WISH-070, v0.14.0).
- Slopes, bumps and hollows outside (WISH-077, later).
- A textured dog, and a look of its own for every key and mission item (WISH-074, WISH-075, v0.13.0).

Version 0.8.0 "the fight" brings sword and blackjack swings with a wind-up, keys for each arrow kind, a glowing fire
arrow, a bow string that meets the arrow, guards with bodies who strike from arm's length and a Graphics page in the
menu. Version 0.8.1 adds the parts lists (SBOMs) in SPDX and CycloneDX to the release page
([plan v0.8.1](plans/v0.8.1.md)); the game is unchanged. Version 0.9.1 "the fight, part 2" brings blows that land
where the swing meets the guard, gloved hands on the grips, diagonal cuts with a hit stop, rusty metal and old walls,
guards who pass narrow doors and fire arrows in the warehouse. It also makes each floor sound the same at every launch.
Version 0.9.0 was tagged but not published: its release run stopped at a failed Windows test, so 0.9.1 is the
first published build of "the fight, part 2". Version 0.10.0 "the fight, part 3" makes arrows matter: an
arrow wounds or kills by where it hits and how far the bow was drawn, a guard who sees you is only wounded by a cut from
the front, mail turns a slash, a drawn bow slows you, and shot arrows stick in wood, drop from stone, stay in guards and
in saves, and can be picked up again. Version 0.11.0 "the fight, part 4" lets guards fight back: they
draw, wind up, strike and take turns, parry a cut from the front and keep away where they cannot reach you, and the
thief blocks with the sword. Next come guards on the stairs and varied falls (v0.12.0), the satchel (v0.13.0), the
night (v0.14.0) and the houses (v0.15.0).
[Plan v0.12.0 "the fight, part 5"](plans/v0.12.0.md) lists the next steps, [the project plan](docs/plan.md) lists every
planned release, and [TODO.md](TODO.md) lists all open work.

## Documentation

- [User manual](docs/user_manual.md)
- [Vision and requirements](docs/vision.md)
- [Architecture (C4)](docs/architecture.md)
- [Requirements traceability](docs/traceability.md)
- [Decisions: project inputs](docs/decisions/0001-project-inputs.md)
- [Decisions: owner wishes](docs/decisions/0002-owner-wishes.md)
- [Plan and milestones](docs/plan.md)
- Design notes: [story](docs/design/story.md), [missions](docs/design/missions.md), [combat](docs/design/combat.md),
  [melee swings](docs/design/melee-swings.md), [wear](docs/design/wear.md), [graphics](docs/design/graphics.md)
- [Review records](docs/reviews/README.md)
- [End-to-end test plan](docs/testing/e2e-plan.md)
- [Coverage and mutation policy](docs/coverage.md)
- [Release gallery: how the game looked at each release](docs/gallery.md)
- [Performance records](docs/performance.md)
- [Dependencies and tools](docs/dependencies.md)
- [Maintenance deferrals](docs/maintenance-deferrals.md)
- [Asset provenance](docs/provenance.md)
- [Changelog](CHANGELOG.md)

## License

Rust & Robbery is free software under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
See [LICENSE](LICENSE).

The game's code makes every model and sound and most textures. The photo-scanned textures come from ambientCG under
CC0 (walls, floors, plaster, wood, paving, ground, straw, leather, fabric, iron, mail and rope; list in
[SOURCES.md](crates/rr_game/assets/textures/SOURCES.md)). The two fonts, IM Fell English and UnifrakturMaguntia,
come under the SIL Open Font License; their license files are in `crates/rr_game/assets/fonts/`.
The [asset provenance](docs/provenance.md) page lists where each asset comes from.
Made by Garlic Buddies.
