# Architecture

This page describes how Rust & Robbery is built. It uses the C4 model:
context first, then containers, then one component view per crate.
Each diagram is an editable Mermaid block. The pipeline renders every block (`./localPipeline.sh mermaid`).

**Checked against:** the source tree at commit `ab19cb2` on `rc/v0.5.1`, the content of release 0.5.1 (the version number is raised in the release commit), with `Cargo.toml` and `Cargo.lock` of that commit and the Bevy 0.20.1 sources.
Every component node is a module in that tree. In views 3 and 4, every arrow is a `use` import or a call in that tree, unless the arrow is dotted and its label says otherwise. View 4.1 states its own arrow rule.
**Update rule:** when a module is added, removed or renamed, update the component view of its crate in the same commit (WISH-011).

## Colours

All diagrams use the vision palette. Text colours are chosen for a contrast of at least 4.5 : 1.

| Colour | Hex | Text | Used for |
|---|---|---|---|
| Candle amber | `#CF9751` | dark `#1E1A16` | People, entry points and exits; the messages of view 4.1 |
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
    player([Player<br/>keyboard, mouse, screen, speakers])
    dev([Developer])
    game[Rust & Robbery<br/>native desktop game]
    os[(Operating system<br/>window, GPU, input, sound device, files)]
    browser[Web browser<br/>of the player]
    gh[GitHub<br/>source, CI, releases]

    player -->|plays with keyboard and mouse, watches the screen, hears the speakers| game
    game -->|opens a window, draws frames, reads input, plays sound, writes saves and screenshots| os
    game -->|asks the system to open the project page in| browser
    browser -->|shows the project page on| gh
    dev -->|pushes commits and version tags| gh
    gh -->|builds, tests and publishes release archives| player
    classDef person fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef system fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:3px
    classDef external fill:#77736B,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class player,dev person
    class game system
    class os,browser,gh external
    linkStyle default stroke:#77736B,stroke-width:2px
```

The game has no network code. It needs no account and no online service at runtime. The About page only asks the
operating system to open the project page in the browser (`xdg-open`, `open` on macOS, `cmd /C start` on
Windows), and only in a normal windowed run (WISH-028).

## 2. Containers

**View level:** C4 level 2, containers. **Scope:** the Cargo workspace and what it runs on.
**Purpose:** show the two crates, the engine and how they depend on each other.

```mermaid
flowchart TB
    player([Player])
    subgraph workspace[Cargo workspace]
        game[rr_game<br/>Bevy application, binary rust_and_robbery]
        core[rr_core<br/>pure game rules, level data and save format, no engine]
    end
    bevy[[Bevy 0.20.1 engine<br/>with bevy_audio]]
    audioout[[rodio 0.22 and cpal 0.17<br/>audio output libraries]]
    saves[(Save folder<br/>saves, or the folder of the save-dir option:<br/>profile.json and one quicksave per mission)]
    os[(Operating system<br/>window, GPU, input, sound device, files)]

    player -->|keyboard, mouse, screen, speakers| game
    game -->|calls the rules, the campaign, the starting kit and the save format of| core
    game -->|opens windows, renders, reads input, runs plugins and plays synthesized sound through| bevy
    game -->|writes and reads profile and quicksave JSON in| saves
    bevy -->|bevy_audio plays the samples through| audioout
    audioout -->|cpal sends the samples to the sound device of| os
    bevy -->|talks to the window system and GPU of| os
    saves -.->|is a folder on the file system of| os
    classDef person fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef gamebox fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef rules fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef engine fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef external fill:#77736B,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class player person
    class game gamebox
    class core rules
    class bevy,audioout,saves engine
    class os external
    linkStyle default stroke:#77736B,stroke-width:2px
    style workspace fill:#A19A87,stroke:#4D392C,color:#1E1A16
```

| Container | Responsibility |
|---|---|
| `rr_core` | Light field, visibility and hearing, the guard brain and barks, the animal brain, the bow, inventory, health and injuries, chests, foliage, mission and tutorial state, the menu and journal texts, the save format, and the campaign: mission order, briefings, the starting kit of each mission, profile, level layouts, chests and plants. It has no engine dependency (only `serde` and `serde_json`), so all rules run in plain unit tests. |
| `rr_game` | Window and render setup, command line, procedural textures, meshes and models, the tutorial yard and the mission levels, the first-person controller with box collision, guards and animals, items and chests, synthesized sound, menus, journal, map, HUD, saves and the scripted player. It calls `rr_core` from 27 of its modules (table of view 4). |
| Bevy | The engine: window (`winit`, X11 and Wayland), renderer, input, UI and the plugin schedule; `bevy_audio` plays sound. Only the Bevy features listed in `Cargo.toml` are built (WISH-031). |
| rodio and cpal | The audio output under `bevy_audio` (`Cargo.lock`: `bevy_audio` needs `rodio` 0.22.2, which needs `cpal` 0.17.3). `cpal` opens the system's sound device (ALSA on Linux). |
| Save folder | `saves` in the working directory, or the folder given with `--save-dir`. `profile.json` holds the campaign profile (`flow`); `quicksave-<mission>.json` holds one `rr_core::save` save of version 4 per mission (`savegame`). Both are written through a temporary file and a rename. A damaged profile is copied to `profile.json.bad`. |

The game ships no asset files to load at run time: textures, meshes and sounds are generated in code at start-up, and
the two menu fonts are compiled into the binary from `crates/rr_game/assets/fonts`.

**How the sound reaches the speakers (0.5.1, WISH-021).** A windowed run and an `--offscreen` run add Bevy's
`DefaultPlugins`, which hold Bevy's audio plugin, before `GamePlugin` (`bootstrap::build_app`). The game's
`audio::AudioPlugin` then calls `add_audio_source` for its `SynthSound` asset. That registers the asset store and
Bevy's playback systems for this sound type (`bevy_audio-0.20.1/src/lib.rs`). Each cue spawns an `AudioPlayer` of a
`SynthSound`, and Bevy plays it through rodio and cpal to the sound device. If Bevy's audio plugin is added after the
game's plugin, `finish` stops the start with the message "add Bevy's audio plugin before the game's AudioPlugin".
A `--headless` run has no Bevy audio plugin: the game keeps only the sound store, and nothing is heard.

## 3. Components of `rr_core`

**View level:** C4 level 3, components. **Scope:** crate `rr_core`: every module except `animal` (see [the animal design](design/animals.md)), and the 9 files of `campaign`. Arrows to and from `animal` are left out.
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
        foliage[foliage<br/>trees, bushes, cover, rustle]
        menu[menu<br/>main menu pages, navigation, mission list]
        journal[journal<br/>task, hint with keys, ticked entries]
    end
    subgraph helpers[Helpers]
        math[math<br/>vectors, clamping]
        rng[rng<br/>seeded SplitMix64]
    end
    subgraph campaign[campaign]
        cmod[campaign mod<br/>mission order, briefings, outcome, starting kit]
        profile[campaign::profile<br/>progress and pay-outs]
        layout[campaign::layout<br/>boxes, links, lights, people]
        build[campaign::build<br/>layout constructors]
        nav[campaign::nav<br/>reachability grid]
        mansion[campaign::mansion<br/>mission 1 level]
        warehouse[campaign::warehouse<br/>mission 2 level]
        cchests[campaign::chests<br/>chests per level]
        cfoliage[campaign::foliage<br/>plants per level]
    end

    stealth -->|blocks sight and sound with Occlusion| light
    stealth -->|takes the chest lid creak loudness from| chest
    stealth -->|takes the leaf rustle loudness from| foliage
    stealth -->|draws the seeded board creak roll from| rng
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
    save -->|stores the MissionId of the save from| cmod
    chest -->|makes ChestLid NoiseEvent with| stealth
    chest -->|moves items into| inv
    chest -->|uses positions from| math
    foliage -->|gives trunks and hedges Aabb boxes from| light
    foliage -->|reads Stance and MotionState from| stealth
    foliage -->|seeds the look of each plant with| rng
    foliage -->|uses vectors from| math
    cchests -->|builds Chest from| chest
    cchests -->|fills chests with items from| inv
    cchests -->|places chests with positions from| math
    cchests -->|reads MissionId from| cmod
    cfoliage -->|builds Plant lists from| foliage
    cfoliage -->|reads MissionId from| cmod
    light -->|uses vectors and clamping from| math
    stealth -->|uses vectors and clamping from| math
    ai -->|uses vectors and clamping from| math
    bow -->|uses clamping from| math
    save -->|stores positions as vectors from| math
    cmod -->|builds MissionState and Objective with| mission
    cmod -->|builds the starting kit of each mission, starting_inventory, from| inv
    cmod -->|places the yard cat with a position from| math
    profile -->|computes pay with mission_reward from| mission
    profile -->|reads MissionId and outcome from| cmod
    cmod -->|re-exports Profile from| profile
    cmod -->|re-exports the chests of every level from| cchests
    cmod -->|re-exports the plants of every level from| cfoliage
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
    class light,stealth,bow,mission,menu,journal,foliage rule
    class ai,inv,health,chest state
    class save store
    class math,rng helper
    class cmod,profile,layout,build,nav,mansion,warehouse,cchests,cfoliage data
    linkStyle default stroke:#77736B,stroke-width:2px
    style rules fill:#F3EBDD,stroke:#555D43,color:#1E1A16
    style helpers fill:#F3EBDD,stroke:#A19A87,color:#1E1A16
    style campaign fill:#F3EBDD,stroke:#8A7346,color:#1E1A16
```

| Component | Responsibility |
|---|---|
| `light` | Candles, torches, braziers and the moon; illumination at a point; occlusion by boxes; `extinguish` and `douse_near`; saved lit states. |
| `stealth` | Visibility from light, stance, motion and clothing; footstep and landing loudness per surface (carpet, grass, earth, straw, wood, stone, gravel); board creaks; loudness of falling things, of a yanked chest lid and of a rustle; perceived loudness with distance and walls. |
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
| `campaign` | Mission order and briefings (`mod`); the starting kit of each mission (`starting_inventory`, 0.5.1, WISH-056: the yard keeps its old kit, the jobs start with the bow, the sword, the blackjack and 20 broadhead, 20 water and 20 blunt arrows); the profile with progress, pay-outs and best runs; level layouts and their constructors; the reachability checker; the mansion and warehouse levels; the treasure chests of every level (`chests`) and where trees and bushes grow (`foliage`, through `plants`). |

## 4. Components of `rr_game`

**View level:** C4 level 3, components. **Scope:** crate `rr_game`: the binary entry point, its build script and all 39 modules, drawn in seven groups. An arrow to or from a group box stands for imports of at least one module in that group. The diagram draws the start-up path, the plugin registration, the calls into `rr_core` and Bevy that this page explains, and the main links between groups. The table lists every import of every module, so a missing arrow does not mean that there is no import.
**Purpose:** show how the binary starts the app and which plugin reads which other module.

```mermaid
flowchart LR
    main([main.rs<br/>binary entry point])
    buildrs([build.rs<br/>build script])
    bevy[[Bevy 0.20.1 engine]]
    core[[rr_core<br/>rules, campaign, save format]]
    subgraph g_start[Start-up and automated runs]
        cli[cli<br/>options, capture plan]
        version[version<br/>which build runs]
        boot[bootstrap<br/>engine plugins, camera, screenshots]
        lib[GamePlugin in lib.rs<br/>adds the 28 gameplay plugins]
        script[script<br/>timed input for end-to-end runs]
        autoplay[autoplay<br/>scripted player and routes]
    end
    subgraph g_flow[Flow, menus and saves]
        flow[flow<br/>screens, profile, prepare_run]
        menu[menu<br/>main menu, job board, briefing]
        screens[screens<br/>pause, death, summary]
        journal[journal<br/>journal card on J]
        tutorial[tutorial<br/>lessons, objectives]
        savegame[savegame<br/>quicksave, quickload, restart]
        about[about<br/>About page, link opener]
    end
    subgraph g_world[World]
        level[level<br/>yard blueprint, meshes, lights]
        mlevel[mission_level<br/>mission levels from layouts]
        models[models<br/>procedural models]
        textures[textures<br/>procedural materials]
        sky[sky<br/>dome, stars, moon]
        mist[mist<br/>ground mist]
        collision[collision<br/>boxes, capsule sweeps]
        navg[nav<br/>grid and A* paths]
        bridge[bridge<br/>engine and rule types]
    end
    subgraph g_play[Player and items]
        input[input<br/>bindings, action state]
        player[player<br/>controller, motor, pause]
        vitals[vitals<br/>health, damage, death]
        stealth[stealth<br/>light field, noise]
        interact[interact<br/>loot, doors, bodies, inventory]
        chests[chests<br/>treasure chests]
        equipment[equipment<br/>bow, sword, blackjack]
        arrows[arrows<br/>arrows in flight]
        viewmodel[viewmodel<br/>weapons in hand]
    end
    subgraph g_npc[Guards, animals and falls]
        guards[guards<br/>bodies, senses, brain]
        animals[animals<br/>cats and dogs]
        falls[falls<br/>Impact]
    end
    subgraph g_sound[Sound]
        audio[audio<br/>synthesized sound]
        sfx[sfx<br/>Sfx requests]
    end
    subgraph g_screen[On-screen display]
        hud[hud<br/>light gem, subtitles, status]
        map[map<br/>parchment map]
        dbg[debug_overlay<br/>guard overlay on F3]
        text[text<br/>HUD-safe text]
    end

    main -->|parses arguments with| cli
    main -->|prints the version line of| version
    main -->|builds and runs the app with| boot
    buildrs -.->|embeds at build time the commit, dirty flag and profile into| version
    boot -->|logs the version line of| version
    boot -->|turns options into capture actions with| cli
    boot -->|adds the default engine plugins, camera and screenshots of| bevy
    boot -->|adds after the engine plugins| lib
    boot -->|adds for autoplay runs the plugin of| autoplay
    boot -->|adds for script runs the plugin of| script
    lib -->|registers the plugins of| g_flow
    lib -->|registers the plugins of| g_world
    lib -->|registers the plugins of| g_play
    lib -->|registers the plugins of| g_npc
    lib -->|registers the plugins of| g_sound
    lib -->|registers the plugins of| g_screen
    flow -->|prepare_run sets the starting kit from campaign::starting_inventory of| core
    savegame -->|builds and parses the SaveGame JSON with the save format of| core
    mlevel -->|builds mission levels from the campaign layouts of| core
    g_npc -->|runs the guard and animal brains of| core
    audio -->|registers SynthSound with add_audio_source and plays AudioPlayer entities through| bevy
    autoplay -->|plays through the action state of| input
    script -->|plays through the action state of| input
    g_play -->|reads the level, collision boxes, models and textures of| g_world
    g_npc -->|walks on the nav grid and level of| g_world
    g_npc -->|reads the player state and Noise of| g_play
    g_play -->|sends Sfx requests through| sfx
    g_npc -->|sends Sfx requests through| sfx
    audio -->|reads steps, landings and door swings of| g_play
    audio -->|reads impacts and guard walks of| g_npc
    g_flow -->|resets, saves and restores the state of| g_play
    g_flow -->|resets, saves and restores the state of| g_npc
    player -->|stops the world outside the game screens of| flow
    g_screen -->|shows the stance, light and health of| g_play
    classDef entry fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef engine fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef rules fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    class main,buildrs entry
    class boot,lib,flow,menu,screens,journal,tutorial,savegame,level,mlevel,player,stealth,interact,chests,equipment,arrows,guards,animals,audio,hud,map module
    class cli,version,script,autoplay,about,models,textures,sky,mist,collision,navg,bridge,input,vitals,viewmodel,falls,sfx,dbg,text support
    class bevy engine
    class core rules
    linkStyle default stroke:#77736B,stroke-width:2px
```

Every arrow of the diagram is in the table: the "Uses in `rr_game`" column lists, for each module, the modules of the
crate it imports (`use crate::…` or a `crate::` path, outside tests and comments). `GamePlugin` registers 28
plugins; `about`, `autoplay`, `bootstrap`, `bridge`, `cli`, `collision`, `nav`, `script`, `sfx`, `text` and
`version` add none through it (`bootstrap` adds the autoplay and script plugins itself).

| Component | Group | Responsibility | Uses in `rr_game` | Uses in `rr_core` |
|---|---|---|---|---|
| `main.rs` | Start-up | Parses the command line, prints usage on a bad argument (exit code 2), prints the version line first (and stops there for `--version`), prepares the `--record` folder, runs the app. | bootstrap, cli, version | — |
| `build.rs` | Start-up | The build script: records the short commit id, whether the tree had uncommitted changes and the build profile, or `unknown` without git (WISH-025). | — | — |
| `version` | Start-up | The version line, for example `Rust & Robbery 0.2.0 (7edf218, release)`, for the terminal, the log, the menu corner and the credits (WISH-025). | — | — |
| `cli` | Start-up | The command-line flags (`--screenshot`, `--frames`, `--spawn`, `--offscreen`, `--save-dir`, `--headless`, `--autoplay`, `--mission`, `--equip`, `--pose`, `--menu`, `--open-chests`, `--script`, `--record`, `--record-every`, `--version`), the frame-by-frame capture decision and which frames a recorded run saves. | script | campaign, inventory |
| `bootstrap` | Start-up | The thin GPU layer: Bevy's default plugins (with Bevy's audio plugin) for a window or an offscreen target, or the headless engine; camera, fog, bloom, screenshot driver; adds `GamePlugin` after the engine plugins, and the autoplay and script plugins when asked. Excluded from coverage (see `docs/coverage.md`). | about, autoplay, chests, cli, debug_overlay, flow, guards, level, mission_level, player, savegame, script, version, viewmodel | — |
| `GamePlugin` in `lib.rs` | Start-up | Adds the 28 gameplay plugins, from input to the menu. `add_headless_engine` gives tests and `--headless` runs the engine parts without window, renderer or audio output. | input, textures, level, sky, mist, models, mission_level, player, vitals, stealth, guards, falls, animals, interact, chests, equipment, arrows, viewmodel, tutorial, journal, map, screens, savegame, audio, debug_overlay, hud, flow, menu (their plugins) | — |
| `script` | Start-up | Input scripts for end-to-end runs (`--script`): parses timed commands and plays them through the action layer and the menu keys; prints state reports. | flow, hud, input, journal, menu, mission_level, player | campaign, menu |
| `autoplay` | Start-up | The scripted player (`--autoplay`): the tutorial lessons and the mission routes (`autoplay::routes`), played through the action layer. | arrows, bridge, flow, guards, hud, input, interact, level, mission_level, nav, player, script, tutorial | campaign, inventory, mission |
| `flow` | Flow | Which screen is up, the campaign profile (`profile.json` in the save folder) and the moves between menu, briefing, mission and debrief. `prepare_run` starts a run: the mission state, the tutorial and the starting kit from `rr_core::campaign::starting_inventory` (0.5.1, WISH-056). | animals, arrows, chests, cli, collision, equipment, guards, hud, interact, journal, level, map, mission_level, player, savegame, tutorial, vitals | campaign, menu, mission |
| `menu` | Flow | The main menu, the job board and the briefing on screen (`art`, `fonts`, `view`); the two fonts are compiled into the binary from `crates/rr_game/assets/fonts`. Sends `MenuSound` for the tavern menu sounds. | about, flow, input, journal, screens, textures, version | campaign, journal, menu, mission |
| `screens` | Flow | Full-screen overlays in the level: the pause menu, the death screen and the mission summary with its debrief. | flow, hud, input, interact, menu, player, tutorial, vitals | menu, mission |
| `journal` | Flow | The journal on J (WISH-015): draws its parchment card while the single `Overlay` state (none, pause menu or journal; in `player`) is the journal, which pauses the game like the pause menu, and shows "Journal updated (J)" when an entry is ticked. | flow, hud, input, interact, menu, mission_level, player, screens, tutorial | campaign, journal, mission |
| `tutorial` | Flow | Old Benedikt's lessons in order, their checks, hints with the player's real keys, the objectives panel and mission statistics. | bridge, collision, guards, hud, input, interact, level, player | journal, mission |
| `savegame` | Flow | Quicksave (F5), quickload (F9) and restart: one `rr_core` `SaveGame` per mission (`quicksave-<mission>.json`), written atomically through a temporary file; reads the old `quicksave.json` too. | animals, arrows, audio, bridge, chests, equipment, falls, flow, guards, hud, input, interact, journal, level, map, mission_level, player, screens, textures, tutorial, vitals | ai, animal, campaign, chest, light, save, stealth |
| `about` | Flow | The About page (WISH-028): what the game is built with, and opening the project page in the system browser (`xdg-open`, `open` on macOS, `cmd /C start` on Windows), in a normal windowed run only. | — | — |
| `level` | World | The practice yard blueprint (boxes, props, lights, ladders, surface zones), its meshes and lights; the plants of every level and the `FoliageCover` of each bush and loose hedge. | bridge, collision, mist, models, player, textures | campaign, foliage |
| `mission_level` | World | Mission levels built from the `rr_core::campaign` layouts: conversion, dressing, look and scene. | collision, level, mist, models, player, textures | ai, campaign, light, math |
| `models` | World | Procedural models: mesh building blocks, props, pickups, furniture, fixtures, foliage and flames. | bridge, interact, level, stealth, textures | foliage, inventory, rng |
| `textures` | World | Procedural textures (`noise`, `patterns`, `craft`) and the material set. | — | — |
| `sky` | World | The night sky: a dark dome, a seeded star field and the moon. | level, player, textures | rng |
| `mist` | World | Low ground mist: each mist patch of the layout becomes one fog volume. | level, player, textures | — |
| `collision` | World | Axis-aligned boxes, the player capsule and sweep tests. | — | — |
| `nav` | World | Grid navigation and A* path finding for walking characters. | collision | — |
| `bridge` | World | Conversions between engine types and the engine-free types of `rr_core`. | collision, level, player | light, math, stealth |
| `input` | Player | The 28 actions, their default keys, and the per-frame action state. | — | — |
| `player` | Player | Mouse look, walking, crouching, jumping, mantling, ladders, pause and cursor capture; `player::motor` holds the movement rules. Sends `FootstepMessage` and `LandedMessage`. | collision, flow, input, level | — |
| `vitals` | Player | Player health: fall damage, damage from guards, eating and death, with `rr_core::health`. | player | health |
| `stealth` | Player | The stealth bridge: rebuilds the `rr_core` light field each tick, turns steps, board creaks, landings and rustles into `Noise`, and scales the player's visibility by the `FoliageCover` the feet are in. | bridge, level, player | foliage, light, stealth |
| `interact` | Player | The interact key: loot, food, the bow and quiver, candles, doors and unconscious bodies; holds the player's inventory, which starts as the tutorial kit. | bridge, chests, collision, falls, guards, hud, input, level, models, player, sfx, stealth, textures | campaign, chest, inventory, mission, stealth |
| `chests` | Player | Spawns the treasure chests of the level, turns F into chest presses, moves the lid, sends the `Noise` of a yanked lid and asks for creak, rattle and coin sounds. | bridge, hud, input, interact, level, mission_level, models, player, sfx, stealth, textures | campaign, chest, inventory |
| `equipment` | Player | Equipment in hand: slots and arrows, the bow's draw and release, blackjack and sword blows, and eating. | arrows, bridge, guards, hud, input, interact, player, sfx, stealth, viewmodel, vitals | ai, bow, health, inventory, rng, stealth |
| `arrows` | Player | Arrows in flight: gravity, a swept segment against the level, guards and targets, and what each arrow kind does on impact. | bridge, collision, guards, interact, level, player, sfx, stealth | ai, inventory, stealth |
| `viewmodel` | Player | First-person models of the bow, blackjack and sword, their poses, and arrow meshes. | arrows, cli, equipment, interact, level, models, player, stealth, textures | inventory |
| `guards` | Guards and animals | Guards: bodies (`guards::model`), senses, the `rr_core::ai` brain, walking, catching and the alarm horn. | bridge, collision, hud, level, mission_level, models, nav, player, sfx, stealth, textures, vitals | ai, campaign, health, light, math, stealth |
| `animals` | Guards and animals | Cats and dogs: spawns the animals of the level from `rr_core::campaign::animals`, builds each tick's perception, runs the `rr_core::animal` brain, walks the animals on the guards' nav grid, sends hiss, scream, growl and bark as `Noise`, throws meat on G, shows the first-encounter notes. `animals::model` builds the bodies. See [the animal design](design/animals.md#9-in-the-game). | bridge, collision, falls, guards, hud, input, interact, level, mission_level, models, player, sfx, stealth, textures | animal, campaign, inventory, journal, light, math, stealth |
| `falls` | Guards and animals | The `Impact` message for anything that falls, its `Noise` for guards, and the watcher that turns a guard going down into an impact. | bridge, guards, level, stealth | stealth |
| `audio` | Sound | Synthesized sound: see [section 4.1](#41-sound-and-noise-path). | bridge, falls, guards, hud, interact, level, menu, player, sfx, stealth | rng, stealth |
| `sfx` | Sound | The `Sfx` request message and the `SoundId` list, so gameplay rules are tested without audio. | — | — |
| `hud` | Display | FPS label, crosshair, light gem, subtitles and the stance, health and equipment line. Sends `LineStarted` when a subtitle line starts. | player, stealth, text, vitals | health |
| `map` | Display | The parchment map on M, revealed as the player explores. | collision, hud, level, player, textures | — |
| `debug_overlay` | Display | The guard debug overlay on F3: view cones, last known positions and states. | bridge, guards, hud, player | ai |
| `text` | Display | Text that the HUD font can show. | — | — |

### 4.1 Sound and noise path

**View level:** C4 level 3, components. **Scope:** the `rr_game` modules that make sounds and noise, and the `rr_core` rules they use; since 0.5.1 also the Bevy messages between them and the audio output down to the sound device.
**Purpose:** show that one event feeds both the guards' hearing and the speakers, so what the player hears matches what the guards hear.
**Arrows:** a solid arrow carries a Bevy message (a hexagon) from a module that writes it, or to a module that reads it, or carries the samples from Bevy to the sound device. A dotted arrow is a `use` import or a call, from the module that uses to the module it uses.

```mermaid
flowchart LR
    player[player<br/>steps and landings]
    interact[interact<br/>loot, doors, bodies]
    equipment[equipment<br/>bow, blows]
    arrows[arrows<br/>arrows in flight]
    chests[chests<br/>lids, lock rattle, coins]
    falls[falls<br/>Impact, collapse watcher]
    animals[animals<br/>hiss, scream, growl, bark, meat]
    stealth[stealth bridge<br/>steps, creaks, landings, rustles]
    guards[guards<br/>hear Noise, walk cycle, alarm horn]
    hud[hud<br/>subtitles]
    menu[menu<br/>tavern menu]
    steps{{FootstepMessage and LandedMessage}}
    noise{{Noise}}
    sfxmsg{{Sfx}}
    impact{{Impact}}
    line{{LineStarted}}
    menusound{{MenuSound}}
    audio[audio<br/>cues, bank, mix, variety]
    synth[audio::synth<br/>recipes]
    source[audio::source<br/>SynthSound asset]
    rules[[rr_core::stealth<br/>loudness, creak roll, impact loudness]]
    chestrules[[rr_core::chest<br/>lid states, yanked lid noise]]
    bevyaudio[[Bevy audio<br/>bevy_audio 0.20.1]]
    output[[rodio 0.22 and cpal 0.17]]
    device[(Sound device<br/>of the operating system)]

    player -->|writes| steps
    steps -->|read by| stealth
    steps -->|read by| audio
    stealth -->|writes| noise
    interact -->|writes| noise
    equipment -->|writes| noise
    arrows -->|writes| noise
    chests -->|writes for a yanked lid| noise
    falls -->|writes| noise
    animals -->|writes hiss, scream, growl, bark| noise
    noise -->|heard by| guards
    noise -->|heard by| animals
    interact -->|writes| sfxmsg
    equipment -->|writes| sfxmsg
    arrows -->|writes| sfxmsg
    chests -->|writes creak, rattle, coins| sfxmsg
    animals -->|writes animal sounds| sfxmsg
    guards -->|writes the alarm horn| sfxmsg
    sfxmsg -->|read by| audio
    interact -->|writes for a body put down| impact
    animals -->|writes for landed meat| impact
    falls -->|writes for a guard going down| impact
    impact -->|read by| falls
    impact -->|read by| audio
    hud -->|writes| line
    line -->|read by, mumbled in the voice of the speaker| audio
    menu -->|writes| menusound
    menusound -->|read by| audio
    falls -.->|watches the incapacitated state of| guards
    audio -.->|reads the walk phase and stride of| guards
    audio -.->|reads the door swings of| interact
    audio -.->|takes step volume from the noise functions of| stealth
    audio -.->|takes footstep loudness from| rules
    stealth -.->|loudness, creak roll| rules
    falls -.->|impact loudness| rules
    chests -.->|takes lid events and the yanked lid noise from| chestrules
    audio -.->|renders takes with| synth
    audio -.->|stores each take as| source
    source -.->|implements Decodable of| bevyaudio
    audio -.->|registers SynthSound with add_audio_source, spawns AudioPlayer of| bevyaudio
    bevyaudio -->|plays the samples through| output
    output -->|sends the samples to| device
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rule fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef message fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef external fill:#77736B,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class player,interact,equipment,arrows,guards,audio module
    class falls,stealth,synth,source,chests,animals,hud,menu support
    class steps,noise,sfxmsg,impact,line,menusound message
    class rules,chestrules,bevyaudio,output rule
    class device external
    linkStyle default stroke:#77736B,stroke-width:2px
```

| Component | Responsibility |
|---|---|
| `falls` | The `Impact` message for anything that falls, its noise for guards, and the watcher that turns a guard going down into an impact. |
| `chests` | Spawns the treasure chests of the level, turns F into chest presses, moves the lid, sends the `Noise` of a yanked lid and asks for creak, rattle and coin sounds. |
| `stealth` | Turns steps, board creaks, landings and steps through foliage into `Noise`. The creak roll comes from the step position, so audio and noise agree. Scales the player's visibility by the `FoliageCover` (spawned by `level`) the feet are in. |
| `audio` | Builds the sound bank at start-up. Each frame it turns effect requests, menu sounds, the player's and the guards' steps, board creaks, landings, impacts and door slams into cues; plays one take per cue as an `AudioPlayer` of a `SynthSound`, with pitch and level variation, spatial with a world scale of 0.3 (`mix::WORLD_SCALE`); mumbles each new subtitle line in its speaker's voice. Registers `SynthSound` with Bevy's `add_audio_source` when Bevy's audio plugin is present, and stops the start if that plugin comes after it. |
| `audio::source` | `SynthSound`: synthesized mono PCM in memory as a Bevy audio asset. Its `Decodable` implementation hands the samples to rodio as they are, so no file decoder is needed. |
| `audio::mix` | Bus levels for steps, effects, voices and menu sounds (gated RMS, not LUFS), peak ceiling, distance gain, loudness-to-volume curves. |
| `audio::variety` | Take picking without repeats, pitch and level jitter. |
| `audio::synth` | All recipes. `synth/steps.rs` holds the eight floor models, dropped things, board creak, peg-leg tock, meat slap and chest lid; `synth/chest.rs` the fast and slow lid creak and the lock rattle; `synth/menu.rs` the tavern menu sounds; `synth/leaves.rs` the leaf rustle; `synth/animals.rs` the hiss, scream, meow, purr, bark, growl, chew and whine, three takes each on the Effects bus. |
| `animals` (sound side) | Each animal emote becomes an `Sfx` at the animal and a caption subtitle; hiss, scream, growl and bark also become a `Noise` that guards hear in the same fixed tick. |
| Bevy audio, rodio and cpal | `add_audio_source` adds the asset store and the playback systems for `SynthSound` (`bevy_audio-0.20.1/src/lib.rs`). Bevy plays each `AudioPlayer` through rodio; rodio uses cpal to reach the sound device. |

## 5. Key design rules

- One source of truth: mission and guard state live in `rr_core` types. The HUD only reads them.
- Rules are tested without a window. The game crate keeps its window and render setup in a thin bootstrap module.
- Guards never read the player position directly. They only get what the perception step lets them see or hear.
- Level data for the missions lives in `rr_core::campaign`, so its layouts and routes are checked by plain tests before any geometry is built. So does the starting kit of each mission (`starting_inventory`), which `flow::prepare_run` applies.
- Sound is made in code. Gameplay sends requests and messages, and only `audio` turns them into sound, so every rule is tested without an audio device.
