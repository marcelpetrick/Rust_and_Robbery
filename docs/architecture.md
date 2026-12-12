# Architecture

This page describes how Rust & Robbery is built. It uses the C4 model:
context first, then containers, then one component view per crate.
Each diagram is an editable Mermaid block. The pipeline renders every block (`./localPipeline.sh mermaid`).

**Checked against:** the source tree at commit `ca8ba25`. Every node is a module in that tree, and every arrow is a `use` import or a call in that tree, unless the arrow is dotted and its label says otherwise.
**Update rule:** when a module is added, removed or renamed, update the component view of its crate in the same commit (WISH-011).

## Colours

All diagrams use the vision palette. Text colours are chosen for a contrast of at least 4.5 : 1.

| Colour | Hex | Text | Used for |
|---|---|---|---|
| Candle amber | `#CF9751` | dark `#1E1A16` | People, entry points and exits |
| Oak | `#4D392C` | light `#F3EBDD` | The game system and the `rr_game` crate |
| Moss | `#555D43` | light `#F3EBDD` | Game rules in `rr_core` |
| Ochre | `#8A7346` | white `#FFFFFF` | Level and campaign data |
| Woad | `#40566A` | light `#F3EBDD` | Stored data and the engine boundary |
| Madder | `#713C36` | light `#F3EBDD` | Rules that hold guard and player state |
| Plaster | `#A19A87` | dark `#1E1A16` | Shared helpers |
| Limestone | `#77736B` | white `#FFFFFF` | External systems, and all arrows |

## 1. System context

**View level:** C4 level 1, system context. **Scope:** the whole game and everything it talks to.
**Purpose:** show who uses the game and which outside systems it touches.

```mermaid
flowchart LR
    player([Player<br/>keyboard and mouse])
    dev([Developer])
    game[Rust & Robbery<br/>native desktop game]
    os[(Operating system<br/>window, GPU, input, files)]
    gh[GitHub<br/>source, CI, releases]

    player -->|plays with keyboard and mouse, watches the screen| game
    game -->|opens a window, draws frames, reads input, writes screenshots| os
    dev -->|pushes commits and version tags| gh
    gh -->|builds, tests and publishes release archives| player
    classDef person fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef system fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:3px
    classDef external fill:#77736B,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class player,dev person
    class game system
    class os,gh external
    linkStyle default stroke:#77736B,stroke-width:2px
```

The game has no network features. It needs no account and no online service at runtime.

## 2. Containers

**View level:** C4 level 2, containers. **Scope:** the Cargo workspace and what it runs on.
**Purpose:** show the two crates, the engine and how they depend on each other.

```mermaid
flowchart TB
    player([Player])
    subgraph workspace[Cargo workspace]
        game[rr_game<br/>Bevy application, binary rust_and_robbery]
        core[rr_core<br/>pure game rules and level data, no engine]
    end
    bevy[[Bevy 0.20 engine]]
    os[(Operating system<br/>window, GPU, input, files)]

    player -->|keyboard, mouse, screen| game
    game -->|windows, renders, reads input and runs plugins through| bevy
    bevy -->|talks to the window system and GPU of| os
    game -.->|declared dependency in Cargo.toml, no calls yet at this commit| core
    classDef person fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef gamebox fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef rules fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef engine fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef external fill:#77736B,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class player person
    class game gamebox
    class core rules
    class bevy engine
    class os external
    linkStyle default stroke:#77736B,stroke-width:2px
    style workspace fill:#A19A87,stroke:#4D392C,color:#1E1A16
```

| Container | Responsibility |
|---|---|
| `rr_core` | Light field, visibility and hearing, the guard brain and barks, the bow, inventory, health and injuries, mission and tutorial state, the save format, and the campaign: mission order, briefings, profile and level layouts. It has no engine dependency, so all rules run in plain unit tests. |
| `rr_game` | Window and render setup, command line, procedural textures and meshes, the tutorial yard, the first-person controller with box collision, input bindings and the HUD. |
| Bevy | The engine: window, renderer, input, UI and the plugin schedule. |

At this commit `rr_game` uses its own light estimate for the light gem and does not yet call `rr_core`. Saves are not yet written to disk: `rr_core::save` defines the versioned JSON format, and no module writes a file.

## 3. Components of `rr_core`

**View level:** C4 level 3, components. **Scope:** crate `rr_core`: every module except `animal` (see [the animal design](design/animals.md)), and the 8 files of `campaign`.
**Purpose:** show which rule modules depend on which, and how the campaign data is built from them.

```mermaid
flowchart LR
    subgraph rules[Rules]
        light[light<br/>light sources, occlusion, douse]
        stealth[stealth<br/>visibility, noise, hearing]
        ai[ai, ai::bark and ai::peg<br/>guard moods, senses, voice lines, peg legs]
        bow[bow<br/>draw, hold, fatigue]
        inv[inventory<br/>items, stacks, slots]
        health[health<br/>hit points, injuries, food]
        mission[mission<br/>objectives, tutorial steps, reward]
        save[save<br/>versioned JSON save format]
        chest[chest<br/>lid, lock, tap or hold, taking]
        menu[menu<br/>main menu pages, navigation, mission list]
        journal[journal<br/>task, hint with keys, ticked entries]
    end
    subgraph helpers[Helpers]
        math[math<br/>vectors, clamping]
        rng[rng<br/>seeded SplitMix64]
    end
    subgraph campaign[campaign]
        cmod[campaign mod<br/>mission order, briefings, outcome]
        profile[campaign::profile<br/>progress and pay-outs]
        layout[campaign::layout<br/>boxes, links, lights, people]
        build[campaign::build<br/>layout constructors]
        nav[campaign::nav<br/>reachability grid]
        mansion[campaign::mansion<br/>mission 1 level]
        warehouse[campaign::warehouse<br/>mission 2 level]
        cchests[campaign::chests<br/>chests per level]
    end

    stealth -->|blocks sight and sound with Occlusion| light
    ai -->|hears NoiseEvent from| stealth
    ai -->|takes ArrowKind hits from| inv
    ai -->|draws seeded bark, search and peg-leg choices from| rng
    health -->|reads food heal amounts from| inv
    save -->|stores Guard from| ai
    save -->|stores Health from| health
    save -->|stores Inventory from| inv
    save -->|stores lit LightId values from| light
    save -->|stores mission and tutorial progress from| mission
    save -->|stores Stance from| stealth
    save -->|stores Chest from| chest
    chest -->|makes ChestLid NoiseEvent with| stealth
    chest -->|moves items into| inv
    cchests -->|builds Chest from| chest
    light -->|uses vectors and clamping from| math
    stealth -->|uses vectors and clamping from| math
    ai -->|uses vectors and clamping from| math
    bow -->|uses clamping from| math
    save -->|stores positions as vectors from| math
    cmod -->|builds MissionState and Objective with| mission
    profile -->|computes pay with mission_reward from| mission
    profile -->|reads MissionId and outcome from| cmod
    cmod -->|re-exports Profile from| profile
    menu -->|reads MissionId and mission titles from| cmod
    menu -->|reads unlocks and best runs from| profile
    journal -->|reads objectives, loot and tutorial steps from| mission
    journal -->|reads mission titles from| cmod
    cmod -->|re-exports Layout from| layout
    cmod -->|returns the mission 1 layout from| mansion
    cmod -->|returns the mission 2 layout from| warehouse
    layout -->|places guards by GuardId from| ai
    layout -->|uses boxes and light kinds from| light
    layout -->|uses positions from| math
    build -->|creates guards by GuardId from| ai
    build -->|creates lights with| light
    build -->|fills pieces and items of| layout
    nav -->|walks a grid over| layout
    nav -->|tests boxes with Aabb from| light
    nav -->|uses positions from| math
    mansion -->|is assembled with| build
    mansion -->|is a Layout of| layout
    mansion -->|sets light kinds from| light
    warehouse -->|is assembled with| build
    warehouse -->|is a Layout of| layout
    warehouse -->|sets light kinds from| light
    classDef rule fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef state fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef data fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef helper fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef store fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class light,stealth,bow,mission,menu,journal rule
    class ai,inv,health,chest state
    class save store
    class math,rng helper
    class cmod,profile,layout,build,nav,mansion,warehouse,cchests data
    linkStyle default stroke:#77736B,stroke-width:2px
    style rules fill:#F3EBDD,stroke:#555D43,color:#1E1A16
    style helpers fill:#F3EBDD,stroke:#A19A87,color:#1E1A16
    style campaign fill:#F3EBDD,stroke:#8A7346,color:#1E1A16
```

| Component | Responsibility |
|---|---|
| `light` | Candles, torches, braziers and the moon; illumination at a point; occlusion by boxes; `extinguish` and `douse_near`; saved lit states. |
| `stealth` | Visibility from light, stance, motion and clothing; footstep and landing loudness per surface (carpet, grass, earth, straw, wood, stone, gravel); board creaks; loudness of falling things; perceived loudness with distance and walls. |
| `ai` | Guard moods from Routine to Guarded, senses, suspicion, patrols, search, alarms, and hits by arrows, sword and blackjack. `ai::bark` picks voice lines. `ai::peg` picks the peg-legged guards of a mission from their names and whether they walk a route, and sets their slower pace. |
| `bow` | Draw, hold, release, fatigue and sway. |
| `inventory` | Item kinds, stack limits, the three equipment slots and item descriptions. |
| `health` | 100 hit points, injury levels, food, falls, stamina and death messages. |
| `mission` | Objectives, loot total, reward, tutorial steps with mentor lines and hints. |
| `save` | The save game as versioned JSON (version 4 with cats, dogs, meat and first encounters; older files are migrated); refuses damaged, invalid, unknown-version or newer files. |
| `foliage` | Trees, bushes and loose hedges: trunk colliders, the cover a player hides in (×0.25 crouched, ×0.6 standing) and the rustle of a step through leaves. See [the foliage design](design/foliage.md). |
| `chest` | Treasure chests: locked, closed, opening and open; a tap opens fast with a creak noise, a hold opens slowly and silently; taking the top item, then all. See [the chest design](design/chests.md). |
| `menu` | The main menu as a state machine: entries, sub-pages, up/down/confirm/back navigation, the mission list with lock reasons and best runs, the commands for the game, and one table of every menu string for the font glyph check. |
| `journal` | The thief's journal (WISH-015): from the running mission state, the task to do now, its hint with the player's keys (passed in by name), the lessons, tasks and extras with their marks, and the loot line. |
| `math`, `rng` | Small vector maths and a seeded random number generator, so every rule is deterministic. |
| `campaign` | Mission order and briefings (`mod`), the profile with progress, pay-outs and best runs, level layouts and their constructors, the reachability checker, the mansion and warehouse levels, the treasure chests of every level (`chests`) and where trees and bushes grow (`foliage`, through `plants`). |

## 4. Components of `rr_game`

**View level:** C4 level 3, components. **Scope:** crate `rr_game`, the binary entry point, its build script and 9 modules.
**Purpose:** show how the binary starts the app and which plugin reads which other module.

```mermaid
flowchart LR
    main([main.rs<br/>binary entry point])
    bevy[[Bevy 0.20 engine]]
    cli[cli<br/>command-line options, capture plan]
    boot[bootstrap<br/>window, camera, post-processing, screenshots]
    lib[GamePlugin in lib.rs<br/>adds the gameplay plugins]
    input[input<br/>bindings and action state]
    textures[textures<br/>procedural materials and noise]
    level[level<br/>yard blueprint, meshes, lights, surfaces]
    collision[collision<br/>boxes, capsule sweeps]
    player[player<br/>first-person controller, motor, pause]
    hud[hud<br/>FPS, light gem, subtitles, status]
    build([build.rs<br/>build script])
    version[version<br/>which build runs]

    main -->|parses arguments with| cli
    main -->|builds and runs the app with| boot
    main -->|prints the version line of| version
    build -->|embeds commit, dirty flag and profile into| version
    boot -->|logs the version line of| version
    boot -->|turns options into capture actions with| cli
    boot -->|adds| lib
    boot -->|uses the night sky colour of| level
    boot -->|spawns the camera and sets the cursor policy of| player
    boot -->|adds the engine plugins, camera and screenshots of| bevy
    lib -->|registers the plugin of| input
    lib -->|registers the plugin of| textures
    lib -->|registers the plugin of| level
    lib -->|registers the plugin of| player
    lib -->|registers the plugin of| hud
    level -->|fills the static world of| collision
    level -->|gets materials and noise from| textures
    level -->|creates ladder volumes of| player
    player -->|reads actions from| input
    player -->|sweeps the capsule against| collision
    player -->|reads the layout and surfaces of| level
    hud -->|reads light positions from| level
    hud -->|reads stance, motion, pause and commands from| player
    classDef entry fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef engine fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class main,build entry
    class boot,lib,level,player,hud module
    class cli,input,textures,collision,version support
    class bevy engine
    linkStyle default stroke:#77736B,stroke-width:2px
```

| Component | Responsibility |
|---|---|
| `main.rs` | Parses the command line, prints usage on a bad argument (exit code 2), prints the version line first (and stops there for `--version`), runs the app. |
| `build.rs` | The build script: records the short commit id, whether the tree had uncommitted changes and the build profile, or `unknown` without git (WISH-025). |
| `version` | The version line, for example `Rust & Robbery 0.2.0 (7edf218, release)`, for the terminal, the log, the menu corner and the credits (WISH-025). |
| `cli` | The command-line flags (`--screenshot`, `--frames`, `--spawn`, `--offscreen`, `--headless`, `--autoplay`, `--mission`, `--menu`, `--script`, `--record`, ...), the frame-by-frame capture decision and which frames a recorded run saves. |
| `script` | Input scripts for end-to-end runs (`--script`): parses timed commands and plays them through the action layer and the menu keys; prints state reports. |
| `journal` | The journal on J: draws its parchment card while the single `Overlay` state (none, pause menu or journal; in `player`) is the journal, which pauses the game like the pause menu, and shows "Journal updated (J)" when an entry is ticked. |
| `autoplay` | The scripted player (`--autoplay`): the tutorial lessons and the mission routes (`autoplay::routes`), played through the action layer. |
| `bootstrap` | The thin GPU layer: default plugins, camera, fog, bloom, window or offscreen target, screenshot driver. Excluded from coverage (see `docs/coverage.md`). |
| `GamePlugin` | Adds the input, texture, level, player and HUD plugins. Runs headless in tests. |
| `input` | The 28 actions, their default keys, and the per-frame action state. |
| `textures` | Procedural textures (`noise`, `patterns`) and the material set. |
| `level` | The practice yard blueprint (boxes, props, lights, ladders, surface zones), its meshes and lights; the plants of every level and the `FoliageCover` of each bush and loose hedge. |
| `collision` | Axis-aligned boxes, the player capsule and sweep tests. |
| `player` | Mouse look, walking, crouching, jumping, mantling, ladders, pause and cursor capture; `player::motor` holds the movement rules. |
| `hud` | FPS label, crosshair, light gem, mentor subtitles, status line and pause notice. |
| `animals` | Cats and dogs: spawns the animals of the level from `rr_core::campaign::animals`, builds each tick's `AnimalPerception` (player, line of sight, bump, noises, meat, bodies), runs the `rr_core::animal` brain, walks the animals on the guards' nav grid, sends hiss, scream, growl and bark as `Noise` before the guards think, shows emote subtitles, throws meat on G, shows the first-encounter notes and saves and restores animals, meat and notes. See [the animal design](design/animals.md#9-in-the-game). |
| `animals::model` | The cat and dog bodies from real shapes (torso, head with ears and muzzle, four legs and a tail on seven pivots), their postures, walk bob and tail sway. The meat is a prop in `models::props`, so `models` never depends on `animals`. |

### 4.1 Sound and noise path

**View level:** C4 level 3, components. **Scope:** the `rr_game` modules that make sounds and noise, and the `rr_core` rules they use.
**Purpose:** show that one event feeds both the guards' hearing and the speakers, so what the player hears matches what the guards hear.

```mermaid
flowchart LR
    player[player<br/>FootstepMessage, LandedMessage]
    interact[interact and equipment<br/>Sfx requests, body put down]
    falls[falls<br/>Impact, collapse watcher]
    chests[chests<br/>lids, lock rattle, creak]
    animals[animals<br/>hiss, scream, growl, bark, meat]
    stealth[stealth bridge<br/>footstep, creak and landing noise]
    guards[guards<br/>hear Noise, walk cycle]
    audio[audio<br/>cues, bank, mix, variety]
    synth[audio::synth<br/>floor models, voices]
    rules[[rr_core::stealth<br/>loudness, creak roll, impact loudness]]

    player -->|steps and landings| stealth
    player -->|steps and landings| audio
    interact -->|Impact for a body put down| falls
    interact -->|Sfx requests| audio
    guards -->|incapacitated state| falls
    guards -->|walk phase and stride| audio
    falls -->|Noise| guards
    chests -->|Noise for a tapped lid| guards
    chests -->|Sfx requests: creak, rattle, coins| audio
    chests -->|creak loudness from rr_core::chest| rules
    stealth -->|Noise of steps and landings, heard at the animal| animals
    animals -->|Noise: hiss, scream, growl, bark| guards
    animals -->|Sfx requests: animal sounds| audio
    animals -->|Impact for landed meat| falls
    falls -->|Impact| audio
    stealth -->|Noise| guards
    stealth -->|loudness, creak roll, impact loudness| rules
    falls -->|impact loudness| rules
    audio -->|takes step volume from the noise functions of| stealth
    audio -->|renders takes with| synth
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rule fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class player,interact,guards,audio module
    class falls,stealth,synth,chests,animals support
    class rules rule
    linkStyle default stroke:#77736B,stroke-width:2px
```

| Component | Responsibility |
|---|---|
| `falls` | The `Impact` message for anything that falls, its noise for guards, and the watcher that turns a guard going down into an impact. |
| `chests` | Spawns the treasure chests of the level, turns F into chest presses, moves the lid, sends the creak `Noise` of a tapped lid and asks for creak, rattle and coin sounds. |
| `stealth` | Turns steps, board creaks, landings and steps through foliage into `Noise`. The creak roll comes from the step position, so audio and noise agree. Scales the player's visibility by the `FoliageCover` (spawned by `level`) the feet are in. |
| `audio` | Turns requests, steps, guard footfalls, impacts and door slams into cues; plays one take per cue with pitch and level variation; spatial with a scale of 0.3. |
| `audio::mix` | Bus levels (gated RMS, not LUFS), peak ceiling, distance gain, loudness-to-volume curves. |
| `audio::variety` | Take picking without repeats, pitch and level jitter. |
| `audio::synth` | All recipes; `synth/steps.rs` holds the eight floor models, dropped things, board creak, meat slap and chest lid; `synth/leaves.rs` the leaf rustle; `synth/animals.rs` holds the hiss, scream, meow, purr, bark, growl, chew and whine, three takes each on the Effects bus. |
| `animals` (sound side) | Each animal emote becomes an `Sfx` at the animal and a caption subtitle; hiss, scream, growl and bark also become a `Noise` that guards hear in the same fixed tick. |

## 5. Key design rules

- One source of truth: mission and guard state live in `rr_core` types. The HUD only reads them.
- Rules are tested without a window. The game crate keeps its window and render setup in a thin bootstrap module.
- Guards never read the player position directly. They only get what the perception step lets them see or hear.
- Level data for the missions lives in `rr_core::campaign`, so its layouts and routes are checked by plain tests before any geometry is built.
