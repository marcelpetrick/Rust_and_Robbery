# Rust & Robbery

[![CI](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/marcelpetrick/Rust_and_Robbery?sort=semver)](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest)
[![Line coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/marcelpetrick/Rust_and_Robbery/badges/line-coverage.json)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml)
[![Branch coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/marcelpetrick/Rust_and_Robbery/badges/branch-coverage.json)](https://github.com/marcelpetrick/Rust_and_Robbery/actions/workflows/ci.yml)
[![Rust 1.100.1](https://img.shields.io/badge/rust-1.100.1-orange.svg)](rust-toolchain.toml)

A first-person medieval stealth game written in Rust.
You are a thief. Stay in the shadows, listen to the guards, take the loot and leave unseen.
The setting is grounded and muted. The writing is not.

> "Crouch. Lower. No, lower. Think like a disappointed cat." — Old Benedikt, your mentor

![In-game screenshot of the practice yard](docs/screenshots/tutorial-yard.png)

## What you can do

The game opens at a tavern table: the main menu. Pick **New game** to start the tutorial,
**Old Benedikt's Practice Yard**, or pick any job on the job board (**Missions**).
Two missions follow the tutorial: **The Merchant's Mansion** and **The Guild Warehouse**.
You start the Mansion and the Warehouse with the bow, the sword, the blackjack and a full quiver of broadhead, water
and blunt arrows. In the practice yard you find the bow in its own lesson.
**Free choice of jobs** is on at the start, so you can take the jobs in any order.
Switch it off on the job board to play them in story order; a job you finish always counts.
The **About** page in the main menu names the makers (Garlic Buddies) and the author with the mail address,
lists the libraries and their licenses, and opens this project page in your browser.

- Walk, sprint, crouch, jump, mantle crates and climb a ladder.
- Watch the light gem. Douse candles to make the yard darker.
- Sneak past Gerald, a nervous guard who sees, hears, investigates and gives up.
- Pick up the bow, draw it, hold it (your arms get tired) and shoot straw targets.
- Use water arrows on flames and blunt arrows as distractions.
- Knock out the straw dummy with the blackjack and carry it away.
- Collect loot, check the explored map, and leave through the gate.
- Open treasure chests: tap F to yank the lid (loud) or hold F to ease it open (silent).
- Meet cats and dogs. A cat screams when you rush past it; wait and it calms down.
  A dog smells you even in the dark; throw it a piece of meat with G and it forgets you.
- Read the journal (J): the task, a hint with your real keys, and what is done. Tab shows the lessons and tasks at a glance.
- Hide in a bush: crouch in it and the guards walk past. Leaves rustle when you push through, and guards hear it.
- Listen for the peg-legged guards: they walk slower, limp, and their wooden peg goes "tock" on hard floors.
- Look around: oaks, birches, pines and hedges outside; four-poster beds, shelves with pots, hanging pans, braziers,
  barrels, crates, ladders and knotted ropes inside. The props are modelled with rounded edges and smooth shading.
- Save and load at any moment with F5 and F9.

## Screenshots

| | |
|---|---|
| ![The tavern main menu](docs/screenshots/main-menu.png) | ![The job board with the three jobs](docs/screenshots/job-board.png) |
| Main menu | Job board |
| ![The parchment pause card over the level](docs/screenshots/pause-card.png) | ![The moon and the stars over the practice yard](docs/screenshots/moon-sky.png) |
| Pause card | Moon and stars over the yard |
| ![The sword in hand in the practice yard](docs/screenshots/sword.png) | ![The merchant's mansion at night](docs/screenshots/mansion.png) |
| Sword in hand | The Merchant's Mansion |
| ![Benedikt's chest, closed](docs/screenshots/chest-closed.png) | ![Benedikt's chest, open, with bread and coins](docs/screenshots/chest-open.png) |
| A chest, closed | The same chest, open |
| ![The journal over the practice yard](docs/screenshots/journal.png) | ![The About page with the makers and the libraries](docs/screenshots/about.png) |
| Journal | About page |
| ![The controls page with every key](docs/screenshots/controls.png) | |
| Controls page | |

![The scripted thief sneaks past Gerald](docs/media/sneak.gif)

Short clips of the scripted tutorial run: [sneaking](docs/media/sneak.gif), [the bow](docs/media/bow.gif),
[a candle put out](docs/media/douse.gif) and [the end of the tutorial](docs/media/complete.gif).

## Controls

| Action | Default key |
|---|---|
| Move | W A S D or arrow keys |
| Look | Mouse |
| Jump / mantle | Space |
| Crouch | Ctrl or C |
| Sprint | Shift |
| Lean left / right | Q / E |
| Interact, pick up, carry | F |
| Use weapon (hold to draw the bow) | Left mouse button |
| Cancel bow draw | Right mouse button |
| Select blackjack / sword / bow | 1 / 2 / 3 |
| Change arrow type | Mouse wheel |
| Eat something from the satchel | H |
| Throw meat for a dog | G |
| Lessons and tasks at a glance | Tab |
| Journal (stops the game) | J |
| Map | M |
| Quicksave / quickload | F5 / F9 |
| Restart after a fall | R |
| Debug overlay | F3 |
| Pause | Esc |

## Install

1. Open the [latest release](https://github.com/marcelpetrick/Rust_and_Robbery/releases/latest).
2. Download the archive for your system (Linux `x86_64` or Windows `x86_64`).
3. Check the download against `SHA256SUMS.txt`: `sha256sum -c SHA256SUMS.txt --ignore-missing`.
   You see `OK` next to the file name.
4. Unpack it and run `rust_and_robbery` (Linux) or `rust_and_robbery.exe` (Windows).
   The game window opens at the tavern main menu.

## Build from source

Prerequisites:

- [rustup](https://rustup.rs/). It installs the pinned toolchain from `rust-toolchain.toml` by itself.
- On Linux, the system libraries for audio, input and windowing:
  `sudo apt-get install libasound2-dev libwayland-dev libxkbcommon-dev`.

Steps:

1. Clone the repository: `git clone https://github.com/marcelpetrick/Rust_and_Robbery.git`.
2. Enter it: `cd Rust_and_Robbery`.
3. Build and start the game: `cargo run --release -p rr_game`.
   The game window opens.

Useful command-line options:

| Option | Effect |
|---|---|
| `--save-dir <dir>` | Where save files go (default `saves/`). |
| `--frames <n>` | Quit after `n` frames (smoke test). |
| `--screenshot <path>` | Save a screenshot and quit. |
| `--autoplay` | A scripted thief plays the whole tutorial (or the mission named by `--mission`). Exit code 0 means it succeeded. |
| `--headless` | Run the game rules without a window or GPU (with `--autoplay`, `--script` or `--frames`). |
| `--mission <tutorial\|mansion\|warehouse>` | Start straight in this level. |
| `--menu [main\|jobs\|controls\|credits\|about\|briefing\|pause\|journal]` | Open a menu screen even in an automated run. |
| `--script <file>` | Play timed input from a file (see the [end-to-end plan](docs/testing/e2e-plan.md#input-scripts)). |
| `--record <dir>`, `--record-every <n>` | Save every (n-th) rendered frame as a PNG, for clips. |
| `--version`, `-V` | Print which build this is and quit, for example `Rust & Robbery 0.2.0 (7edf218, release)`. Every start prints this line first. |

## Test

Run the whole pipeline, the same one CI runs:

```sh
./localPipeline.sh
```

It installs the pinned tools, then runs formatting, lints, tests, docs, the release build,
the end-to-end journeys, coverage (at least 99% line and 93% branch),
shell, Python (Ruff and Black), YAML, workflow, Markdown and Mermaid checks, and the security and license audits.
It stops at the first failure. When everything passes, the last line is `PIPELINE PASSED`.
Mutation testing (target 80%, informational) runs only on request: `./localPipeline.sh mutants`.

Run one stage only, for example the unit and integration tests: `./localPipeline.sh test`.

Extra prerequisites for the full pipeline: `shellcheck`, [uv](https://docs.astral.sh/uv/) and Node.js with `npx`.
The E2E stage (`./localPipeline.sh e2e`, once per batch of commits) runs the end-to-end journeys
in the built game, headless (no window, no GPU): the tutorial, both missions, the main menu, saves and
command-line errors. See the [end-to-end plan](docs/testing/e2e-plan.md).
When a display or `xvfb-run` is available, it also renders screenshots and checks that none is blank.
That part needs a GPU; on a machine without a display it also needs `xvfb-run` and a Vulkan driver such as Mesa lavapipe.
Without either it prints a line starting with `e2e: SKIP`; `RR_E2E_RENDER=0` skips it on purpose.

## Documentation

- [User manual](docs/user_manual.md)
- [Vision and requirements](docs/vision.md)
- [Architecture (C4)](docs/architecture.md)
- [Requirements traceability](docs/traceability.md)
- [Decisions: project inputs](docs/decisions/0001-project-inputs.md)
- [Plan and milestones](docs/plan.md)
- [Release gallery: the practice yard in each release](docs/gallery.md)
- [Performance records](docs/performance.md)
- [Decisions: owner wishes](docs/decisions/0002-owner-wishes.md)
- [Dependencies and tools](docs/dependencies.md)
- [Asset provenance](docs/provenance.md)
- [Changelog](CHANGELOG.md)

## License

Rust & Robbery is free software under the GNU General Public License v3.0 or later.
See [LICENSE](LICENSE). All textures, meshes and sounds are generated by the game's own source code.
