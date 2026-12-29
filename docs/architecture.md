# Architecture

This page describes how Rust & Robbery is built. It uses the C4 model:
context first, then containers, then one component view per crate.
Each diagram is an editable Mermaid block. The pipeline renders every block (`./localPipeline.sh mermaid`).

**Checked against:** the source tree at commit `ab19cb2` on `rc/v0.5.1`, the content of release 0.5.1 (the version number is raised in the release commit), with `Cargo.toml` and `Cargo.lock` of that commit and the Bevy 0.20.1 sources. The table "Every import of `rr_game`" and views 4f and 4.1a were checked again against `2ca8a33` on 2026-12-22 (0.5.2 code); `scripts/tests/test_docs.py` (`test_architecture_import_table_matches_code`) compares that table with the imports outside tests on every run. The harp parts ("How the harp plays" in section 2, the `cli`, `bootstrap` and `audio` rows of view 4, views 4h and 4.1) were checked against the merge of `wip/harp` into `rc/harp` on 2026-12-23. The quit wait parts (view 4a, the `cli` and `bootstrap` rows of view 4) were checked against `wip/quit` on top of `d9f4a40` on 2026-12-23. The count of `rr_game` modules that call `rr_core`, view 3a, the `textures` row and the `audio::synth` row were checked again against `43087d9` on `rc/v0.9.0` on 2026-12-26 (0.9.0 code before the release commit). Views 3a, 3c, 4d, 4f and 4g and the `level`, `mission_level`, `arrows`, `interact`, `chests`, `link_doors`, `flow` and `savegame` rows were checked again against the code of 0.10.0 on 2026-12-28: the imports added since 0.9.1 are `level` → `mission_level`, `arrows` → `flinch`, `arrows` → `mission_level`, `chests` → `arrows` and `savegame` → `arrows`, and `test_architecture_import_table_matches_code` passes. Views 3a to 3e, 4a to 4h and 4.1a to 4.1c, the tables of both crates and the parts of the modules new in 0.11.0 (`rr_core::block`, `rr_core::ai::fight` with `ai::fight::openings`, `rr_core::ai::keep_away`; in `rr_game` `guards::keep_away`, `guards::model::rig::draw`, `guards::model::body::weapon`, `guards::model::pose::arm`, `guards::model::pose::fight`, `vitals::block`, `viewmodel::block`, `audio::fight` and `audio::synth::fight`) were checked again against `62f7dd2` on 2026-12-29 (0.11.0 code before the release commit). Each arrow between two modules in these views was compared with the `use` imports and `crate::`, `super::` and `self::` paths outside tests; each message arrow of 4.1a to 4.1c was compared with the `MessageWriter` and `MessageReader` of that message. Not checked again then: the arrows to Bevy, `bootstrap` → `GamePlugin in lib.rs`, `build.rs` → `version` and view 4.1d. The arrows added are `ai` → `health`, `block` → `ai`, `health`, `inventory` and `math`, `campaign::doors` → `campaign::layout`, `campaign::layout` → `inventory`, `campaign::warehouse` → `inventory` (the last three were missing before), `player` → `vitals`, `vitals` → `stealth`, `interact` → `equipment`, and the `Noise`, `Sfx` and `GuardEvent` that `equipment` and `vitals` write; `guards` → `vitals` now carries `GuardBlow`, not `DamagePlayer`. The catch of 0.10.0 is gone from the code and from this page.
Every component node is a module in that tree. In the diagrams of views 3 and 4 (3a to 3e, 4a to 4h), every arrow is a `use` import or a call in that tree, unless the arrow is dotted and its label says otherwise. A label "uses A, B and more of" names items that the module imports; "and more" means that it imports further items. View 4.1 (4.1a to 4.1d) states its own arrow rule.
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
    saves[(Save folder<br/>the platform data folder, an old saves folder<br/>or the folder of the save-dir option:<br/>profile.json and one quicksave per mission)]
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
| `rr_core` | Light field, visibility and hearing, the guard brain and barks, a guard's blow and parry, the keep away of a guard who cannot reach the player, the animal brain, the bow, the arc of a melee blow, the player's block with the sword and the stamina of a cut, inventory, health and injuries, chests, foliage, mission and tutorial state, the menu and journal texts, the save format, and the campaign: mission order, briefings, the starting kit of each mission, profile, level layouts, chests and plants. It has no engine dependency (only `serde` and `serde_json`), so all rules run in plain unit tests. |
| `rr_game` | Window and render setup, command line, procedural textures, meshes and models, the tutorial yard and the mission levels, the first-person controller with box collision, guards and animals, items and chests, synthesized sound, menus, journal, map, HUD, saves and the scripted player. It calls `rr_core` from 31 of its modules (table of view 4). |
| Bevy | The engine: window (`winit`, X11 and Wayland), renderer, input, UI and the plugin schedule; `bevy_audio` plays sound. Only the Bevy features listed in `Cargo.toml` are built (WISH-031). |
| rodio and cpal | The audio output under `bevy_audio` (`Cargo.lock`: `bevy_audio` needs `rodio` 0.22.2, which needs `cpal` 0.17.3). `cpal` opens the system's sound device (ALSA on Linux). |
| Save folder | Chosen at start-up (WISH-081, `savegame::startup_save_root`): the folder given with `--save-dir`; else an existing `saves` folder in the working directory while the platform folder holds no save; else the platform data folder (`%APPDATA%\rust_and_robbery\saves` on Windows, `$XDG_DATA_HOME/rust_and_robbery/saves` or `~/.local/share/rust_and_robbery/saves` elsewhere), made at the first save, with `saves` as the fallback when it cannot be made; else `saves`. The game prints the folder it uses to stderr. `profile.json` holds the campaign profile (`flow`); `quicksave-<mission>.json` holds one `rr_core::save` save of version 6 per mission (`savegame`). Both are written through a temporary file and a rename. A damaged profile is copied to `profile.json.bad`. |

The game ships no asset files to load at run time: meshes, sounds and the generated textures are made in code at
start-up, and the two menu fonts and the CC0 photo-scanned textures (WISH-029, `crates/rr_game/assets/textures`, decoded
once at start-up by `textures::scanned`) are compiled into the binary.

**How the sound reaches the speakers (0.5.1, WISH-021).** A windowed run and an `--offscreen` run add Bevy's
`DefaultPlugins`, which hold Bevy's audio plugin, before `GamePlugin` (`bootstrap::build_app`). The game's
`audio::AudioPlugin` then calls `add_audio_source` for its `SynthSound` asset. That registers the asset store and
Bevy's playback systems for this sound type (`bevy_audio-0.20.1/src/lib.rs`). Each cue spawns an `AudioPlayer` of a
`SynthSound`, and Bevy plays it through rodio and cpal to the sound device. If Bevy's audio plugin is added after the
game's plugin, `finish` stops the start with the message "add Bevy's audio plugin before the game's AudioPlugin".
A `--headless` run has no Bevy audio plugin: the game keeps only the sound store, and nothing is heard.

**How the harp plays (0.6.0, WISH-071).** `audio::music` renders two loops on a thread of its own, so the start does not
wait for them: the whole tune for the menu and the briefing, and quiet phrases with long silences for a job. Each frame it
reads `flow::Screen` and the moods of guards and dogs, moves the level of each loop towards its target in real time
(1.5 s for a full fade; one frame moves a fade by at most 0.1 s, so a slow frame does not cut the music) and sets the
volume of the playing sink. That volume is the level of the loop times Bevy's `GlobalVolume`, so the harp follows the
game's global volume like every other sound. The option `--no-music` turns all of this off.

## 3. Components of `rr_core`

**View level:** C4 level 3, components. **Scope:** crate `rr_core`: every module except `animal` (see [the animal design](design/animals.md)), and the 10 files of `campaign`. Arrows to and from `animal` are left out. The box `ai` stands for `ai` and its parts `ai::bark`, `ai::peg`, `ai::fight` (with `ai::fight::openings`) and `ai::keep_away`.
**Purpose:** show which rule modules depend on which, and how the campaign data is built from them.
**How to read:** the view is drawn as five diagrams, 3a to 3e, so that each one stays readable. Each diagram draws only the arrows that its scope line names, and every arrow of the view is drawn exactly once: 82 in all. A module can appear in more than one diagram. The table after the diagrams describes each module.

### 3a Rules: light, noise, guards, items and plants

**View level:** C4 level 3, components. **Scope:** the rule modules `light`, `stealth`, `ai`, `body`, `arc`, `block`, `inventory`, `health`, `chest`, `foliage` and `bow`, and the arrows between them. Their uses of `math` and `rng` are in 3b.
**Purpose:** show which rule module reads which.

```mermaid
flowchart TB
    ai[ai, ai::bark, ai::peg, ai::fight and ai::keep_away<br/>guard moods, senses, voice lines, peg legs, blows, keep away]
    health[health<br/>hit points, injuries, food]
    stealth[stealth<br/>visibility, noise, hearing]
    chest[chest<br/>lid, lock, tap or hold, taking]
    foliage[foliage<br/>trees, bushes, cover, rustle]
    inv[inventory<br/>items, stacks, slots]
    light[light<br/>light sources, occlusion, douse]
    body[body<br/>body radius, stand-off, reach, right of way]
    arc[arc<br/>which target a blow hits]
    bow[bow<br/>draw, hold, fatigue]
    block[block<br/>sword block, stamina of a cut]

    stealth -->|blocks sight and sound with Occlusion| light
    stealth -->|takes the chest lid creak loudness from| chest
    stealth -->|takes the leaf rustle loudness from| foliage
    stealth -->|reads the nocked ArrowKind for the fire arrow light from| inv
    ai -->|hears NoiseEvent from| stealth
    ai -->|takes ArrowKind hits from| inv
    ai -->|takes the blow reach and the body contact from| body
    ai -->|reads the player's BowState from| bow
    body -->|names the guards it moves by GuardId from| ai
    ai -->|names the damage of a weapon's blow, DamageCause, from| health
    block -->|keeps the player's Block and the microsecond clock, Micros, of| ai
    block -->|spends and holds back the stamina of Health in| health
    block -->|tells the sword from the bow and the blackjack with Equip of| inv
    health -->|reads food heal amounts from| inv
    chest -->|makes ChestLid NoiseEvent with| stealth
    chest -->|moves items into| inv
    foliage -->|gives trunks and hedges Aabb boxes from| light
    foliage -->|reads Stance and MotionState from| stealth
    arc -->|takes the body radius, the contact and the reach of a blow from| body
    classDef state fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef rule fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    class ai,health,chest,inv,block state
    class stealth,foliage,light,body,arc,bow rule
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 3b Helpers: `math` and `rng`

**View level:** C4 level 3, components. **Scope:** the helper modules `math` and `rng`, and every module that uses them.
**Purpose:** show that vectors, clamping and random rolls come from two small shared modules, so every rule is deterministic.

```mermaid
flowchart LR
    light[light<br/>light sources, occlusion, douse]
    math[math<br/>vectors, clamping]
    stealth[stealth<br/>visibility, noise, hearing]
    ai[ai, ai::bark, ai::peg, ai::fight and ai::keep_away<br/>guard moods, senses, voice lines, peg legs, blows, keep away]
    bow[bow<br/>draw, hold, fatigue]
    body[body<br/>body radius, stand-off, reach, right of way]
    arc[arc<br/>which target a blow hits]
    block[block<br/>sword block, stamina of a cut]
    chest[chest<br/>lid, lock, tap or hold, taking]
    foliage[foliage<br/>trees, bushes, cover, rustle]
    save[save<br/>versioned JSON save format]
    cmod[campaign mod<br/>mission order, briefings, outcome, starting kit]
    cchests[campaign::chests<br/>chests per level]
    cdoors[campaign::doors<br/>who may open a link door, its words]
    layout[campaign::layout<br/>boxes, links, lights, people]
    nav[campaign::nav<br/>reachability grid]
    rng[rng<br/>seeded SplitMix64]

    light -->|uses vectors and clamping from| math
    stealth -->|uses vectors and clamping from| math
    ai -->|uses vectors and clamping from| math
    bow -->|uses clamping from| math
    body -->|measures ground distance and height with vectors from| math
    arc -->|measures reach and bearing with vectors from| math
    block -->|tells whether a guard stands in the block arc with vectors from| math
    chest -->|uses positions from| math
    foliage -->|uses vectors from| math
    save -->|stores positions as vectors from| math
    cmod -->|places the yard cat with a position from| math
    cchests -->|places chests with positions from| math
    cdoors -->|tells the side of a door with positions from| math
    layout -->|uses positions from| math
    nav -->|uses positions from| math
    stealth -->|draws the seeded board creak roll from| rng
    ai -->|draws seeded bark, search, peg-leg and stand-off pause choices from| rng
    foliage -->|seeds the look of each plant with| rng
    classDef rule fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef helper fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef state fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef store fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef data fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class light,stealth,bow,foliage,body,arc rule
    class math,rng helper
    class ai,chest,block state
    class save store
    class cmod,cchests,cdoors,layout,nav data
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 3c Save format

**View level:** C4 level 3, components. **Scope:** the module `save` and the modules whose types it stores. Its use of `math` is in 3b.
**Purpose:** show what a save game holds.

```mermaid
flowchart LR
    save[save<br/>versioned JSON save format]
    ai[ai, ai::bark, ai::peg, ai::fight and ai::keep_away<br/>guard moods, senses, voice lines, peg legs, blows, keep away]
    health[health<br/>hit points, injuries, food]
    inv[inventory<br/>items, stacks, slots]
    light[light<br/>light sources, occlusion, douse]
    mission[mission<br/>objectives, tutorial steps, reward]
    stealth[stealth<br/>visibility, noise, hearing]
    chest[chest<br/>lid, lock, tap or hold, taking]
    cmod[campaign mod<br/>mission order, briefings, outcome, starting kit]

    save -->|stores Guard with his fight, keep away and shout, and the player's Block from| ai
    save -->|stores Health from| health
    save -->|stores Inventory from| inv
    save -->|stores lit LightId values from| light
    save -->|stores mission and tutorial progress from| mission
    save -->|stores Stance from| stealth
    save -->|stores Chest from| chest
    save -->|stores the MissionId of the save from| cmod
    classDef store fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef state fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef rule fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef data fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class save store
    class ai,health,inv,chest state
    class light,mission,stealth rule
    class cmod data
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 3d Campaign data, menu and journal

**View level:** C4 level 3, components. **Scope:** the `campaign` modules `mod`, `profile`, `chests` and `foliage`, the rule modules `menu` and `journal`, and the rule modules they read. The level layouts are in 3e, the uses of `math` in 3b.
**Purpose:** show how the mission list, the profile and the chests and plants of each level are built from the rules, and what the menu and the journal read.

```mermaid
flowchart TB
    subgraph campaign[campaign]
        profile[campaign::profile<br/>progress and pay-outs]
        cmod[campaign mod<br/>mission order, briefings, outcome, starting kit]
        cchests[campaign::chests<br/>chests per level]
        cfoliage[campaign::foliage<br/>plants per level]
    end
    menu[menu<br/>main menu pages, navigation, mission list]
    journal[journal<br/>task, hint with keys, ticked entries]
    mission[mission<br/>objectives, tutorial steps, reward]
    inv[inventory<br/>items, stacks, slots]
    chest[chest<br/>lid, lock, tap or hold, taking]
    foliage[foliage<br/>trees, bushes, cover, rustle]
    settings[settings<br/>graphics preset]

    menu -->|reads MissionId and mission titles from| cmod
    menu -->|reads unlocks and best runs from| profile
    journal -->|reads objectives, loot and tutorial steps from| mission
    journal -->|reads mission titles from| cmod
    profile -->|computes pay with mission_reward from| mission
    profile -->|reads MissionId and outcome from| cmod
    cmod -->|re-exports Profile from| profile
    cmod -->|re-exports the chests of every level from| cchests
    cmod -->|re-exports the plants of every level from| cfoliage
    cmod -->|builds MissionState and Objective with| mission
    cmod -->|builds the starting kit of each mission, starting_inventory, from| inv
    cchests -->|builds Chest from| chest
    cchests -->|fills chests with items from| inv
    cchests -->|reads MissionId from| cmod
    cfoliage -->|builds Plant lists from| foliage
    cfoliage -->|reads MissionId from| cmod
    menu -->|reads GraphicsPreset from| settings
    profile -->|stores GraphicsPreset from| settings
    classDef rule fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    classDef data fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef state fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    class menu,journal,mission,foliage,settings rule
    class profile,cmod,cchests,cfoliage data
    class inv,chest state
    linkStyle default stroke:#77736B,stroke-width:2px
    style campaign fill:#F3EBDD,stroke:#8A7346,color:#1E1A16
```

### 3e Level layouts

**View level:** C4 level 3, components. **Scope:** the `campaign` modules `mod`, `layout`, `build`, `nav`, `doors`, `mansion` and `warehouse`, and the rule modules they use. Their uses of `math` are in 3b.
**Purpose:** show how the two mission levels are assembled and checked, and what the rule for link doors reads.

```mermaid
flowchart TB
    subgraph campaign[campaign]
        cmod[campaign mod<br/>mission order, briefings, outcome, starting kit]
        mansion[campaign::mansion<br/>mission 1 level]
        warehouse[campaign::warehouse<br/>mission 2 level]
        nav[campaign::nav<br/>reachability grid]
        build[campaign::build<br/>layout constructors]
        layout[campaign::layout<br/>boxes, links, lights, people]
        cdoors[campaign::doors<br/>who may open a link door, its words]
    end
    ai[ai, ai::bark, ai::peg, ai::fight and ai::keep_away<br/>guard moods, senses, voice lines, peg legs, blows, keep away]
    light[light<br/>light sources, occlusion, douse]
    inv[inventory<br/>items, stacks, slots]

    cmod -->|re-exports Layout from| layout
    cmod -->|returns the mission 1 layout from| mansion
    cmod -->|returns the mission 2 layout from| warehouse
    mansion -->|is assembled with| build
    mansion -->|is a Layout of| layout
    mansion -->|sets light kinds from| light
    warehouse -->|is assembled with| build
    warehouse -->|is a Layout of| layout
    warehouse -->|sets light kinds from| light
    build -->|creates guards by GuardId from| ai
    build -->|creates lights with| light
    build -->|fills pieces and items of| layout
    layout -->|places guards by GuardId from| ai
    layout -->|uses boxes and light kinds from| light
    nav -->|walks a grid over| layout
    nav -->|tests boxes with Aabb from| light
    cdoors -->|judges a door Piece and its Link from| layout
    layout -->|names the kind of an arrow bundle with ArrowKind from| inv
    warehouse -->|places the fire arrow bundles with ArrowKind from| inv
    classDef data fill:#8A7346,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    classDef state fill:#713C36,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef rule fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    class cmod,mansion,warehouse,nav,build,layout,cdoors data
    class ai,inv state
    class light rule
    linkStyle default stroke:#77736B,stroke-width:2px
    style campaign fill:#F3EBDD,stroke:#8A7346,color:#1E1A16
```

### Modules of `rr_core`

| Component | Responsibility |
|---|---|
| `light` | Candles, torches, braziers and the moon; illumination at a point; occlusion by boxes; `extinguish` and `douse_near`; saved lit states. |
| `stealth` | Visibility from light, stance, motion and clothing, with the light of a fire arrow on the string (`carried_light`); footstep and landing loudness per surface (carpet, grass, earth, straw, wood, stone, gravel); board creaks; loudness of falling things, of a yanked chest lid, of a rustle and of steel on steel in a parry or a block (`NoiseKind::Clash`, 1.2, 0.11.0); perceived loudness with distance and walls. |
| `ai` | Guard moods from Routine to Guarded, senses, suspicion, patrols, search, alarms, and hits by arrows, sword and blackjack. A sentry on his round walks over to look at a lure on his floor, judged by the floor under it (`Perception::lure_floor`), and stays within `LURE_LEASH` of his posts while calm (`tethered`, BUG-009). `ai::bark` picks voice lines. `ai::keep_away` holds keep away (combat design 6.4, 0.11.0): a guard who cannot fight the player, because he carries no weapon or because no cell of his floor has reached the player for 1 s (`CUT_OFF_LIMIT`), calls for help once in his hunt, backs off out of the player's sight (at most 10 m of walking, `HIDING_WALK`) and waits; after 2 s without seeing the player he searches (`LOST_AFTER`), 20 s after he first backed off he gives up (`KEEP_AWAY_LIMIT`), and his give-up mark lasts until he has walked his round for 10 s without seeing the player (`GIVE_UP_MEMORY`). `ai::peg` picks the peg-legged guards of a mission from their names and whether they walk a route, and sets their slower pace. A hit counts wound points by the blow, the guard's tier (`Tier`, his gear) and, for an arrow, the zone and the draw power; who dies from one blade depends on his state and on what he saw at the hit (`Sight`); a wounded guard moves at three quarters of his speed (WISH-072). `ai::fight` (0.11.0, WISH-068) holds a guard's blow: approach, stand-off with a seeded pause, wind-up 0.6 s, strike 0.15 s with the contact at its end, recovery 0.8 s, on whole microseconds so the result is the same at any frame rate; the weapon table (`Weapon`: a sword 50 Blade, a practice sword 34 Blunt, a club 34 Blunt); the attack tokens that the guards in a fight share (`share_tokens`: one blow at a time for one or two guards, two from three guards on, the second at least 0.3 s behind the first); one alarm shout per hunt (`Guard.shouted`, D21); a guard who follows a backing player, runs in at a drawn bow within 4 m and keeps the player in sight for 2 s in a fight (`Fight.unseen`, `in_view`). `ai::fight::openings` decides when a guard parries a melee cut: from the front, within 60° of his facing, in his approach, stand-off and wind-up; he is open in his strike, his recovery and a stagger. A melee wound in the approach or the stand-off makes him flinch for 0.25 s (`FLINCH`), one in the wind-up or the strike staggers him at the contact of that blow, and one in the recovery staggers him at once; a stagger lasts 0.25 s (`STAGGER`) and slides him 0.5 m back (`STAGGER_SLIDE`). After a melee wound he parries every cut until his next strike begins (`Lock`, one wound per blow). Arrows are never parried. |
| `animal` | Cats and dogs: small brains that react to the player and can give the player away, ticked like the guard brain (the game gathers an `AnimalPerception`, calls `tick` and applies the `AnimalOutput`); a hiss, scream, growl or bark comes out as a `NoiseEvent` of kind `NoiseKind::Animal`, which animals themselves ignore; a dog smells and eats only meat on its own floor. See [the animal design](design/animals.md). |
| `block` | The player's block with the sword and the stamina of sword fighting (0.11.0, WISH-068, [combat design](design/combat.md) 4.5 and 7), on whole microseconds: `step_block` raises and lowers it (at least 0.25 stamina, not during the player's own blow, a broken block latched down until pressed again), `tick_stamina` drains 0.05 per second while it is up and holds regeneration back for 1.5 s after a caught blow, `judge_contact` and `take_contact` meet a guard's blow in the ±60° arc of `in_block_arc` (blocked for 0.25 stamina, or broken: half the damage), `try_sword_blow` pays 0.15 for a cut. `run_step` cuts a fixed step at each contact and input edge, so each meets the block at its own moment. `viewmodel` reads `since_caught` for the shake of the raised sword. |
| `body` | The bodies of guards and the thief (WISH-057): body radius 0.3 m, contact 0.6 m, the 1.0 m stand-off of a pursuing guard, the reach of a blow by ground distance and height, a step that stops at or slides round a body, and the right of way of two guards who meet in a narrow passage. |
| `bow` | Draw, hold, release, fatigue and sway. |
| `arc` | Which target a melee blow of the player hits, frame by frame (WISH-067, [combat design](design/combat.md) 4.2): a target counts when any part of its body lies in the arc (Q72); the slash sweeps its arc and hits the first target whose bearing the blade passes, or a body over an edge while the blade stands there; the thrust and the cosh hit at their contact, a target whose centre lies in the arc first, then the nearest; reach on the ground with the height band, a free line to the eye or the chest, a dummy only with no guard in the arc. Called by `rr_game::equipment` each frame of a blow (K1b); `first_hit_at` also gives the moment inside the frame at which the blow meets its target, so a cut is judged at its own moment (0.11.0, study S4). |
| `inventory` | Item kinds, stack limits, the three equipment slots and item descriptions. |
| `health` | 100 hit points, injury levels, food, falls, stamina and death messages. |
| `mission` | Objectives, loot total, reward, tutorial steps with mentor lines and hints. |
| `save` | The save game as versioned JSON (version 6 with cats, dogs, meat, first encounters, the wound points of the guards, the shot arrows that stay where they hit, oldest first, an arrow in a guard in the frame of his body, and since 0.11.0 each guard's fight, his keep away and whether he has shouted in his hunt, the holders of the attack token, the player's block and the alarm calls not yet heard; older files are migrated); refuses damaged, invalid, unknown-version or newer files, puts health, equipment in hand, chest lids and the points of a guard on his feet outside their limits right, and drops a damaged stuck arrow alone. |
| `foliage` | Trees, bushes and loose hedges: trunk colliders, the cover a player hides in (×0.25 crouched, ×0.6 standing) and the rustle of a step through leaves. See [the foliage design](design/foliage.md). |
| `chest` | Treasure chests: locked, closed, opening and open; a tap opens fast with a creak noise, a hold opens slowly and silently; taking the top item, then all. See [the chest design](design/chests.md). |
| `menu` | The main menu as a state machine: entries, sub-pages, up/down/confirm/back navigation, the mission list with lock reasons and best runs, the commands for the game, and one table of every menu string for the font glyph check. |
| `settings` | Player settings kept in the profile: the graphics preset (`GraphicsPreset`, WISH-084), read leniently so a damaged value falls back to `high`. |
| `journal` | The thief's journal (WISH-015): from the running mission state, the task to do now, its hint with the player's keys (passed in by name), the lessons, tasks and extras with their marks, and the loot line. |
| `math`, `rng` | Small vector maths and a seeded random number generator, so every rule is deterministic. |
| `campaign` | Mission order and briefings (`mod`); who may open a door that only a link crosses, from which side, and the words the game shows for it (`doors`, BUG-008); the starting kit of each mission (`starting_inventory`, 0.5.1, WISH-056: the yard keeps its old kit, the jobs start with the bow, the sword, the blackjack and 20 broadhead, 20 water and 20 blunt arrows); the profile with progress, pay-outs and best runs; level layouts and their constructors, with the floor under a point (`Layout::floor_under`); the reachability checker; the mansion and warehouse levels; the treasure chests of every level (`chests`) and where trees and bushes grow (`foliage`, through `plants`). |

## 4. Components of `rr_game`

**View level:** C4 level 3, components. **Scope:** crate `rr_game`: the binary entry point, its build script and all 42 modules, in seven groups: start-up and automated runs (4a); flow, menus and saves (4c); world (4d); player and items (4e, 4f); guards, animals and falls (4g); sound (4h and [4.1](#41-sound-and-noise-path)); on-screen display (4e).
**Purpose:** show how the binary starts the app and which plugin reads which other module.
**How to read:** the view is drawn as eight diagrams, so that each one stays readable. 4a shows the start-up path. 4b shows the six plugin groups that `GamePlugin` registers, each as one box that names its modules, and the main links between them. 4h uses the same group boxes. An arrow to or from a group box stands for imports of at least one module in that group. 4c to 4g show the modules inside the groups and the imports between them; each diagram says which imports it draws. Together the diagrams draw the start-up path, the plugin registration, the calls into `rr_core` and Bevy that this page explains, the main links between groups and the imports inside the groups. The table after the diagrams lists every import of every module, so a missing arrow does not mean that there is no import.

### 4a Start-up and automated runs

**View level:** C4 level 3, components. **Scope:** `main.rs`, `build.rs` and the group "Start-up and automated runs": `cli`, `version`, `bootstrap`, `GamePlugin` in `lib.rs`, `script` and `autoplay`; with `input`, the save folder rule of `savegame`, `graphics` and Bevy, which they call.
**Purpose:** show how the binary starts the app, and how scripted and automated runs press keys.

```mermaid
flowchart TB
    main([main.rs<br/>binary entry point])
    buildrs([build.rs<br/>build script])
    cli[cli<br/>options, capture plan, quit wait rule]
    version[version<br/>which build runs]
    boot[bootstrap<br/>engine plugins, camera, screenshots, quit wait]
    lib[GamePlugin in lib.rs<br/>adds the 31 gameplay plugins]
    autoplay[autoplay<br/>scripted player and routes]
    script[script<br/>timed input for end-to-end runs]
    input[input<br/>bindings, action state]
    savegame[savegame<br/>save folder rule]
    graphics[graphics<br/>quality presets]
    bevy[[Bevy 0.20.1 engine]]

    main -->|parses arguments and writes its stdout and stderr lines with| cli
    main -->|prints the version line of| version
    main -->|builds and runs the app with| boot
    main -->|chooses the save folder at start-up with| savegame
    cli -->|carries the save folder chosen at start-up, a SaveRoot of| savegame
    boot -->|inserts the save folder and its state of| savegame
    savegame -->|writes the reason of a fallback with stderr_line of| cli
    buildrs -.->|embeds at build time the commit, dirty flag and profile into| version
    boot -->|logs the version line of| version
    boot -->|turns options into capture actions, decides the quit wait and writes its line with| cli
    boot -->|adds the default engine plugins, camera and screenshots of| bevy
    boot -->|reads the waiting shader pipelines of the render world of| bevy
    boot -->|with --offscreen --uncapped lifts the frame cap and waits for the GPU after each frame in the render world of| bevy
    cli -->|parses --quality into GraphicsQuality of| graphics
    boot -->|adds after the engine plugins| lib
    boot -->|adds for autoplay runs the plugin of| autoplay
    boot -->|adds for script runs the plugin of| script
    autoplay -->|plays through the action state of| input
    script -->|plays through the action state of| input
    cli -->|uses Script, Step and parse_script of| script
    autoplay -->|uses screen_name of| script
    autoplay -->|writes its stdout lines with stdout_line of| cli
    script -->|writes its reports with stdout_line of| cli
    classDef entry fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef engine fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class main,buildrs entry
    class cli,version,autoplay,script,input,savegame support
    class boot,lib,graphics module
    class bevy engine
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4b Plugin groups

**View level:** C4 level 3, components. **Scope:** `GamePlugin` in `lib.rs`, the six groups whose plugins it registers (one box each), and `rr_core`.
**Purpose:** show which group reads which other group.

```mermaid
flowchart TB
    lib[GamePlugin in lib.rs<br/>adds the 31 gameplay plugins]
    g_flow[Flow, menus and saves<br/>flow, menu, screens, journal,<br/>tutorial, savegame, about]
    g_screen[On-screen display<br/>hud, map, debug_overlay, text]
    g_npc[Guards, animals and falls<br/>guards, animals, falls, flinch]
    g_play[Player and items<br/>input, player, vitals, stealth, interact,<br/>chests, link_doors, equipment, arrows, viewmodel]
    g_world[World<br/>level, mission_level, models, textures,<br/>sky, mist, graphics, collision, nav, bridge]
    g_sound[Sound<br/>audio, sfx]
    core[[rr_core<br/>rules, campaign, save format]]

    lib -->|registers the plugins of| g_flow
    lib -->|registers the plugins of| g_world
    lib -->|registers the plugins of| g_play
    lib -->|registers the plugins of| g_npc
    lib -->|registers the plugins of| g_sound
    lib -->|registers the plugins of| g_screen
    g_play -->|reads the level, collision boxes, models and textures of| g_world
    g_npc -->|walks on the nav grid and level of| g_world
    g_npc -->|reads the player state, Noise and the weapon in hand of, and sends each blow's contact to| g_play
    g_play -->|hits guards with blows and arrows, and writes the hit of a guard's blow as GuardEvent of| g_npc
    g_flow -->|resets, saves and restores the state of| g_play
    g_flow -->|resets, saves and restores the state of| g_npc
    g_screen -->|shows the stance, light and health of| g_play
    g_npc -->|runs the guard brain with its fight and keep away, and the animal brains, of| core
    g_play -->|meets each guard's blow with the block and health rules of| core
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef rules fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    class lib,g_flow,g_screen,g_npc,g_play,g_world,g_sound module
    class core rules
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4c Flow, menus and saves

**View level:** C4 level 3, components. **Scope:** the seven modules of the group "Flow, menus and saves", with `player` and `rr_core`. Every import between the seven modules is drawn.
**Purpose:** show how the screens, the menu, the journal, the tutorial and the saves use each other.

```mermaid
flowchart TB
    player[player<br/>controller, motor, pause]
    menu[menu<br/>main menu, job board, briefing]
    about[about<br/>About page, link opener]
    screens[screens<br/>pause, death, summary]
    journal[journal<br/>journal card on J]
    flow[flow<br/>screens, profile, prepare_run]
    savegame[savegame<br/>quicksave, quickload, restart]
    tutorial[tutorial<br/>lessons, objectives]
    core[[rr_core<br/>rules, campaign, save format]]

    player -->|stops the world outside the game screens of| flow
    player -->|uses PauseMenu of| screens
    flow -->|prepare_run sets the starting kit from campaign::starting_inventory of| core
    savegame -->|builds and parses the SaveGame JSON with the save format of| core
    flow -->|uses read_save, apply, write_atomic and more of| savegame
    flow -->|uses Tutorial, LessonTracker, ObjectivesShown and TutorialUpdate of| tutorial
    flow -->|resets JournalSeen and JournalNote of| journal
    menu -->|uses LinkOpener, LinkFailed, ABOUT_KEYS and this_build_line of| about
    menu -->|uses FlowRequest, MenuNotice, MenuState and Screen of| flow
    menu -->|uses all_pause_text and PAUSE_TITLE of| screens
    menu -->|uses all_journal_text of| journal
    menu -->|uses OldSaves, SaveDir and start_folder of| savegame
    screens -->|uses FlowRequest, Screen, Debrief and more of| flow
    screens -->|uses spawn_card, MenuFonts, MenuArt and more of| menu
    screens -->|uses clock of| tutorial
    journal -->|uses Screen and mission_state_for of| flow
    journal -->|uses MenuFonts, MenuArt, ink and sheet of| menu
    journal -->|uses Tutorial and hint_for of| tutorial
    journal -->|uses pause_choices of| screens
    savegame -->|uses RestartRequest, pause_choices and end_input of| screens
    savegame -->|uses Tutorial and LessonTracker of| tutorial
    savegame -->|uses reset_key_doors, clear_loose and PROFILE_FILE of| flow
    savegame -->|resets JournalSeen of| journal
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rules fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    class player,menu,screens,journal,flow,savegame,tutorial module
    class about support
    class core rules
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4d World

**View level:** C4 level 3, components. **Scope:** the ten modules of the group "World", with `rr_core`. Every import between the ten modules is drawn.
**Purpose:** show how the yard and the mission levels are built from models, textures, mist and collision boxes.

```mermaid
flowchart TB
    mlevel[mission_level<br/>mission levels from layouts]
    sky[sky<br/>dome, stars, moon]
    mist[mist<br/>ground mist]
    level[level<br/>yard blueprint, meshes, lights]
    models[models<br/>procedural models]
    bridge[bridge<br/>engine and rule types]
    textures[textures<br/>procedural materials]
    collision[collision<br/>boxes, capsule sweeps]
    navg[nav<br/>grid and A* paths]
    graphics[graphics<br/>quality presets, post-processing, lamp shadows]
    core[[rr_core<br/>rules, campaign, save format]]

    mlevel -->|builds mission levels from the campaign layouts of| core
    mlevel -->|uses LevelBlueprint, spawn_level, LevelLayout and more of| level
    mlevel -->|uses PropKind, ModelLibrary, spawn_prop and more of| models
    mlevel -->|uses GameMaterials, Mat, the scans, the stains and more of| textures
    mlevel -->|uses MistPatch of| mist
    mlevel -->|uses Aabb of| collision
    mlevel -->|marks stains and rubble with FineDetail of| graphics
    mlevel -->|uses the type conversions of| bridge
    level -->|uses PropKind, ModelLibrary, spawn_prop and more of| models
    level -->|uses Mat, GameMaterials, BuildMaterials and value_noise of| textures
    level -->|uses MistPatch of| mist
    level -->|uses FineDetail of| graphics
    level -->|uses Aabb and CollisionWorld of| collision
    level -->|weathers the yard with spawn_weathering, wear and Look, finds coverings in SceneBox of| mlevel
    level -->|uses vec3 of| bridge
    models -->|uses MeshData, to_mesh, GameLight and more of| level
    models -->|uses Mat, GameMaterials, make_image and more of| textures
    models -->|uses v3 of| bridge
    models -->|uses GraphicsQuality of| graphics
    sky -->|uses moon_direction of| level
    sky -->|uses make_image and fbm of| textures
    mist -->|uses LevelLayout, LightKind and GameLight of| level
    mist -->|uses fbm of| textures
    bridge -->|uses LightKind and SurfaceKind of| level
    bridge -->|uses Aabb of| collision
    navg -->|uses Aabb of| collision
    graphics -->|picks the shadowed lamps among GameLight and sets the moon cascades with Moonlight and moon_cascades of| level
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rules fill:#555D43,stroke:#2E3324,color:#F3EBDD,stroke-width:2px
    class mlevel,level,graphics module
    class sky,mist,models,bridge,textures,collision,navg support
    class core rules
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4e Player state and the on-screen display

**View level:** C4 level 3, components. **Scope:** `input`, `player`, `vitals` and `stealth` of the group "Player and items", the four modules of the group "On-screen display", and `guards`, which the debug overlay reads. Every import between the first eight modules is drawn; the imports of `guards` are in 4g.
**Purpose:** show where the player state comes from and how the HUD, the map and the debug overlay show it.

```mermaid
flowchart TB
    map[map<br/>parchment map]
    dbg[debug_overlay<br/>guard overlay on F3]
    hud[hud<br/>light gem, subtitles, status]
    text[text<br/>HUD-safe text]
    guards[guards<br/>bodies, senses, brain]
    vitals[vitals<br/>health, damage, death]
    stealth[stealth<br/>light field, noise]
    player[player<br/>controller, motor, pause]
    input[input<br/>bindings, action state]

    player -->|uses Action, ActionState, InputBindings and more of| input
    player -->|reads the PlayerBlock, which halves the walk and allows no sprint, of| vitals
    vitals -->|writes the clash of a blocked blow as Noise of| stealth
    vitals -->|uses PlayerState, LandedMessage, MoveIntent and more of| player
    stealth -->|uses FootstepMessage, LandedMessage, PlayerState and simulate_player of| player
    hud -->|uses PlayerState, Motion and Stance of| player
    hud -->|uses PlayerExposure of| stealth
    hud -->|uses PlayerHealth of| vitals
    hud -->|uses hud_safe and visible_len of| text
    map -->|uses BRASS, PARCHMENT and SOOT of| hud
    map -->|uses GameCommand, PlayerState and simulate_player of| player
    dbg -->|uses PARCHMENT, set_text and HudLayer of| hud
    dbg -->|uses GuardBrain and GuardInfo of| guards
    dbg -->|uses GameCommand of| player
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    class map,hud,guards,stealth,player module
    class dbg,text,vitals,input support
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4f Items and combat

**View level:** C4 level 3, components. **Scope:** `interact`, `chests`, `link_doors`, `equipment`, `arrows` and `viewmodel` of the group "Player and items", with `stealth`. Every import between these seven modules is drawn. Their uses of `input`, `level`, `player` and `vitals` are in the table.
**Purpose:** show how loot, chests, weapons and arrows share the inventory and make noise.

```mermaid
flowchart TB
    viewmodel[viewmodel<br/>weapons in hand]
    equipment[equipment<br/>bow, sword, blackjack]
    arrows[arrows<br/>arrows in flight and at rest]
    chests[chests<br/>treasure chests]
    linkdoors[link_doors<br/>doors a link crosses]
    interact[interact<br/>loot, doors, bodies, inventory]
    stealth[stealth<br/>light field, noise]

    equipment -->|uses Arrow and arrow_rotation of| arrows
    interact -->|runs before show_equipment of| equipment
    equipment -->|uses PlayerInventory, Mission, Dummy and more of| interact
    equipment -->|uses ArrowLook, Blow, BlowLine and more of| viewmodel
    viewmodel -->|uses Hands, arrow_on_string and melee of| equipment
    viewmodel -->|uses Arrow, Doused, segment_aabb and more of| arrows
    viewmodel -->|uses PlayerInventory, Door and Dummy of| interact
    arrows -->|uses Dummy, StrawTarget, ray_sphere and more of| interact
    chests -->|uses interact, Focus, PlayerInventory and more of| interact
    interact -->|uses ChestItem, TreasureChest, chest_label and item_label of| chests
    interact -->|uses Arrow, HeldBy, off_leaf, slip and more of| arrows
    chests -->|drops the arrows in a lid with off_leaf of| arrows
    linkdoors -->|drops the arrows in a leaf with off_leaf of| arrows
    interact -->|uses Noise and Occluders of| stealth
    chests -->|uses Noise of| stealth
    linkdoors -->|uses Candidate, Focus and update_focus of| interact
    interact -->|uses LinkDoor and link_door_candidates of| linkdoors
    linkdoors -->|uses Noise of| stealth
    arrows -->|uses Noise, BurningArrows and StealthUpdate of| stealth
    equipment -->|uses CarriedLight, Noise and StealthUpdate of| stealth
    viewmodel -->|uses PlayerExposure of| stealth
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    class viewmodel support
    class equipment,arrows,chests,linkdoors,interact,stealth module
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4g Guards, animals and falls

**View level:** C4 level 3, components. **Scope:** the four modules of the group "Guards, animals and falls" (with `flinch`, 0.9.0), with `nav`, `hud`, `stealth`, `player` and `vitals`. Every import of the four modules on each other and on these five is drawn. Their other imports (`arrows`, `bridge`, `collision`, `equipment`, `input`, `interact`, `level`, `mission_level`, `models`, `sfx` and `textures`) are in the table.
**Purpose:** show what guards and animals read of the player and the world, and that animals walk with the path code of `guards`.

```mermaid
flowchart TB
    animals[animals<br/>cats and dogs]
    falls[falls<br/>Impact]
    flinch[flinch<br/>a wounded guard jolts back]
    guards[guards<br/>bodies, senses, brain]
    navg[nav<br/>grid and A* paths]
    hud[hud<br/>light gem, subtitles, status]
    stealth[stealth<br/>light field, noise]
    player[player<br/>controller, motor, pause]
    vitals[vitals<br/>health, damage, death]

    animals -->|uses Impact and ImpactKind of| falls
    animals -->|uses Nav, follow_path, guard_think and more of| guards
    falls -->|uses GuardBrain of| guards
    guards -->|uses Flinch of| flinch
    guards -->|uses NavGrid, PathSearch and Cell of| navg
    guards -->|uses Subtitles, SubtitleLine, VoiceId and reading_time of| hud
    animals -->|uses Notify, Subtitles, VoiceId and more of| hud
    guards -->|uses Noise, PlayerExposure, Occluders and more of| stealth
    animals -->|uses Noise, PlayerExposure, Occluders and more of| stealth
    falls -->|uses Noise of| stealth
    guards -->|uses PlayerState, Phase and more of| player
    animals -->|uses PlayerState, GameCommand and more of| player
    guards -->|sends the contact of each blow as GuardBlow of| vitals
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    class animals,guards,hud,stealth,player module
    class falls,flinch,navg,vitals support
    linkStyle default stroke:#77736B,stroke-width:2px
```

### 4h Sound requests

**View level:** C4 level 3, components. **Scope:** `audio` and `sfx` of the group "Sound", the groups "Player and items" and "Guards, animals and falls" as boxes, `flow` and Bevy.
**Purpose:** show that gameplay only sends requests, and that only `audio` turns them into sound. [Section 4.1](#41-sound-and-noise-path) shows each message.

```mermaid
flowchart TB
    g_play[Player and items<br/>input, player, vitals, stealth, interact,<br/>chests, link_doors, equipment, arrows, viewmodel]
    g_npc[Guards, animals and falls<br/>guards, animals, falls, flinch]
    sfx[sfx<br/>Sfx requests]
    audio[audio<br/>synthesized sound and music]
    flow[flow<br/>screens]
    bevy[[Bevy 0.20.1 engine]]

    g_play -->|sends Sfx requests through| sfx
    g_npc -->|sends Sfx requests through| sfx
    audio -->|reads steps, landings and door swings of| g_play
    audio -->|reads impacts, guard walks, the fight events and the moods of guards and dogs of| g_npc
    audio -->|reads Screen of| flow
    audio -->|registers SynthSound with add_audio_source and plays AudioPlayer entities through| bevy
    audio -->|uses Sfx, SoundId, guard_grunt, guard_whoosh and player_thud of| sfx
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef engine fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class g_play,g_npc,audio,flow module
    class sfx support
    class bevy engine
    linkStyle default stroke:#77736B,stroke-width:2px
```

### Every import of `rr_game`

Every arrow of the diagrams 4a to 4h is in the table: the "Uses in `rr_game`" column lists, for each module, the modules of the
crate it imports (`use crate::…` or a `crate::` path, outside tests and comments). `GamePlugin` registers 31
plugins; `about`, `autoplay`, `bootstrap`, `bridge`, `cli`, `collision`, `nav`, `script`, `sfx`, `text` and
`version` add none through it (`bootstrap` adds the autoplay and script plugins itself).

| Component | Group | Responsibility | Uses in `rr_game` | Uses in `rr_core` |
|---|---|---|---|---|
| `main.rs` | Start-up | Parses the command line, prints usage on a bad argument (exit code 2), prints the version line first (and stops there for `--version`), prepares the `--record` folder, chooses the save folder (`savegame::startup_save_root` with the real environment and the build's system, WISH-081) and prints it to stderr, runs the app. Every stdout and stderr line goes through `cli::stdout_line` and `cli::stderr_line`, so a closed stdout or stderr does not stop the game. | bootstrap, cli, savegame, version | — |
| `build.rs` | Start-up | The build script: records the short commit id, whether the sources it builds from had uncommitted changes (`build/tree.rs`) and the build profile, or `unknown` without git (WISH-025). | — | — |
| `version` | Start-up | The version line, for example `Rust & Robbery 0.2.0 (7edf218, release)`, for the terminal, the log, the menu corner and the credits (WISH-025). | — | — |
| `cli` | Start-up | The command-line flags (`--screenshot`, `--frames`, `--spawn`, `--offscreen`, `--save-dir`, `--headless`, `--autoplay`, `--mission`, `--equip`, `--pose`, `--menu`, `--open-chests`, `--script`, `--record`, `--record-every`, `--no-music`, `--quality`, `--no-hud`, `--uncapped`, `--generated-textures`, `--version`), the frame-by-frame capture decision, which frames a recorded run saves, how a run paces its frames (the 60 FPS offscreen cap, or none and a wait for the GPU with `--offscreen --uncapped`; in a window `--uncapped` changes nothing), the `render:` frame-rate line, and the exit wait rule of BUG-003 (`quit_wait_step`, its stderr line, the exit code a held quit keeps, its cap and which pictures hold it, `picture_pending`, and what a held frame does before the next one, `held_frame_wait`: a pause in an uncapped offscreen run, a wake-up of the window loop when no window is left, or nothing). It carries the save folder chosen at start-up (`save_root`); without one, `resolved_save_root` keeps `--save-dir` or `saves` as given. `write_line` writes one line and ignores a failed write; `stderr_line` and `stdout_line` use it, so a closed stderr or stdout does not end the game with exit code 101 as `eprintln!` or `println!` would. | graphics, savegame, script | campaign, inventory |
| `bootstrap` | Start-up | The thin GPU layer: Bevy's default plugins (with Bevy's audio plugin) for a window or an offscreen target, or the headless engine; camera, fog, bloom, screenshot driver; with `--offscreen --uncapped`, no frame cap and a render-world system that waits for the GPU after each frame; prints the `render:` frame-rate line when an automated rendered run ends; every line it prints goes through `cli::stdout_line` or `cli::stderr_line`, so a closed stdout or stderr does not stop the game; adds `GamePlugin` after the engine plugins, and the autoplay and script plugins when asked. It holds every quit (the frame limit, a screenshot taken, the bot's verdict, a script `exit`, the menu's Quit, a closed window) until a render-world system reports that no shader pipeline is waiting and every requested picture is saved (BUG-003), at most 600 frames, a player's quit in a window included (BUG-004); a picture that can no longer arrive does not hold the quit; on the first held frame it lets go of every scripted key and stops the script and the bot, and Bevy's exit check for a closed window runs no more; after each held frame it pauses, wakes the window loop or does nothing, as `held_frame_wait` in `cli` decides; a headless app quits at once. Excluded from coverage (see `docs/coverage.md`). | about, audio, autoplay, chests, cli, debug_overlay, flow, guards, hud, input, level, mission_level, player, savegame, script, textures, version, viewmodel | — |
| `GamePlugin` in `lib.rs` | Start-up | Adds the 31 gameplay plugins, from input to the menu and the graphics presets. `add_headless_engine` gives tests and `--headless` runs the engine parts without window, renderer or audio output. | input, textures, level, sky, mist, models, mission_level, player, vitals, stealth, guards, falls, animals, interact, chests, link_doors, equipment, flinch, arrows, viewmodel, tutorial, journal, map, screens, savegame, audio, debug_overlay, hud, flow, menu, graphics (their plugins) | — |
| `script` | Start-up | Input scripts for end-to-end runs (`--script`): parses timed commands and plays them through the action layer and the menu keys; prints state reports with `cli::stdout_line`, with the graphics preset in use and the old-saves notice. | cli, flow, graphics, hud, input, journal, menu, mission_level, player, savegame | campaign, menu |
| `autoplay` | Start-up | The scripted player (`--autoplay`): the tutorial lessons and the mission routes (`autoplay::routes`), played through the action layer; its lines go to stdout through `cli::stdout_line`. It acts at a fixed place in each frame, `drive` in `PreUpdate` after `level::sync_static_world` and before `input::ReadInput`, so the tests and the built game, which adds the frame time diagnostics, play the same run. Tests set `AutoplayRoute` to play another route of the mission design: The Kitchen Door in the mansion (BUG-008). | arrows, bridge, cli, flow, guards, hud, input, interact, level, mission_level, nav, player, script, tutorial | ai, campaign, inventory, mission |
| `flow` | Flow | Which screen is up, the campaign profile (`profile.json` in the save folder) and the moves between menu, briefing, mission and debrief. `prepare_run` starts a run: the mission state, the tutorial and the starting kit from `rr_core::campaign::starting_inventory` (0.5.1, WISH-056); a new run also starts with no attack token held, the block down, a fresh attack button and the block button as it is held now (0.11.0). | animals, arrows, chests, cli, collision, equipment, graphics, guards, hud, input, interact, journal, level, map, mission_level, models, player, savegame, tutorial, viewmodel, vitals | campaign, inventory, menu, mission, settings |
| `menu` | Flow | The main menu, the job board and the briefing on screen (`art`, `fonts`, `view`); the two fonts are compiled into the binary from `crates/rr_game/assets/fonts`. Sends `MenuSound` for the tavern menu sounds. Shows the Graphics page (WISH-084) and the notice about an old save folder (WISH-085). | about, flow, input, journal, savegame, screens, text, textures, version | campaign, journal, menu, mission, settings |
| `screens` | Flow | Full-screen overlays in the level: the pause menu, the death screen and the mission summary with its debrief. | flow, hud, input, interact, menu, player, tutorial, vitals | menu, mission |
| `journal` | Flow | The journal on J (WISH-015): draws its parchment card while the single `Overlay` state (none, pause menu or journal; in `player`) is the journal, which pauses the game like the pause menu, and shows "Journal updated (J)" when an entry is ticked. | flow, hud, input, interact, menu, mission_level, player, screens, tutorial | campaign, journal, mission |
| `tutorial` | Flow | Old Benedikt's lessons in order, their checks, hints with the player's real keys, the objectives panel and mission statistics. The first time in a visit to the yard that Gerald begins a wind-up at the player (`GuardEvent::WindUp`), the mentor says how to block, with the player's keys, and names the sword's key when the sword is not in hand (`block_hint`, Q92; not saved). | bridge, collision, guards, hud, input, interact, level, mission_level, player | campaign, inventory, journal, mission |
| `savegame` | Flow | Quicksave (F5), quickload (F9) and restart: one `rr_core` `SaveGame` per mission (`quicksave-<mission>.json`), written atomically through a temporary file; reads the old `quicksave.json` too. A load gives each guard the round of the level data with his id and keeps the rest of his saved brain (`loaded_round`, BUG-006). The save folder rule of WISH-081: `platform_dir`, `has_saves`, `save_root` and `startup_save_root` choose the folder; `SaveRootState` and `save_dir_for_write` make the platform folder at the first write of a quicksave or a profile and fall back to `saves` when it cannot be made, with the reason on stderr (`cli::stderr_line`). Since 0.11.0 a save also holds the holders of the attack tokens (`guards::AttackTokens`), the player's block (`vitals::PlayerBlock`) and the alarm calls not yet heard; a load puts them back and takes a block button held across the load as held, not as a press. | animals, arrows, audio, bridge, chests, cli, equipment, falls, flinch, flow, guards, hud, input, interact, journal, level, link_doors, map, mission_level, player, screens, text, textures, tutorial, viewmodel, vitals | ai, animal, campaign, chest, light, math, save, stealth |
| `about` | Flow | The About page (WISH-028): what the game is built with, and opening the project page in the system browser (`xdg-open`, `open` on macOS, `cmd /C start` on Windows), in a normal windowed run only. | — | — |
| `level` | World | The practice yard blueprint (boxes, props, lights, ladders, surface zones), its meshes and lights; the flame flicker and the small dance of each flame light (each lamp is a steady `GameLight` entity that the rules read, with the rendered light as its child; only the child flickers and moves); the plants of every level and the `FoliageCover` of each bush and loose hedge. `sync_static_world` copies the collision boxes into the `StaticWorld` in `PreUpdate`; `interact` runs it again in each fixed tick after `swing_doors` and before `GuardUpdate`, so guards plan around a door that moved in the same tick (0.5.2). The yard's kerb stones are `graphics::FineDetail`, which `low` hides (WISH-083). Every `Collider` carries what it is made of (`blueprint::Stuff`), and `StaticWorld` holds the material of each box and the drawn coverings over the faces (wainscot, half-timber, rugs, tapestries); `level::stuff` reads the material at a hit and gives where a dropped arrow lies and whether it breaks (plan v0.10.0, D10); `arrows`, `arrows::lying` and `arrows::stay` ask it for every arrow that hits the level or drops. `arrows::segment_aabb` uses its slab test. | bridge, collision, graphics, mission_level, mist, models, player, textures | campaign, foliage, rng |
| `mission_level` | World | Mission levels built from the `rr_core::campaign` layouts: conversion, dressing, look, scene, the weathering of the walls (`mission_level::wear`, WISH-089) and the rolled seams of the lead roofs (`mission_level::roof`), both drawn only. | bridge, collision, graphics, level, mist, models, player, textures | campaign, foliage, light, math |
| `models` | World | Procedural models: mesh building blocks, props, pickups, furniture, fixtures, foliage and flames. | bridge, graphics, interact, level, stealth, textures | foliage, inventory, rng |
| `textures` | World | Procedural textures (`noise`, `patterns`, `craft`, the rust grades of `wear`, the wall stains of `stain` and the stone joints of the limestone scan in `stones`, WISH-088 and WISH-089), the CC0 photo scans (`scanned`, WISH-029 and WISH-038; `TextureSource` picks scans or `--generated-textures`) and the material set. | — | — |
| `sky` | World | The night sky: a dark dome, a seeded star field and the moon. | level, player, textures | rng |
| `mist` | World | Low ground mist: each mist patch of the layout becomes one fog volume. | level, player, textures | — |
| `graphics` | World | The graphics presets (`--quality low/medium/high/ultra`, WISH-033): ambient occlusion, anti-aliasing, shadow filtering and sizes, contact shadows, colour grading and vignette on the right one of the two cameras; the nearest torches and braziers get shadow maps, and only the moon gets the moon settings. Maps each preset to the profile's `GraphicsPreset` (WISH-084). See [the graphics design](design/graphics.md). | level, player, viewmodel | settings |
| `collision` | World | Axis-aligned boxes, the player capsule and sweep tests. | — | — |
| `nav` | World | Grid navigation and A* path finding for walking characters. A grid built for an upper floor blocks the cells over a lower floor that have no floor of their own (BUG-005); a cell counts as such a hole when any of its corners, 1 mm inside, lies over the lower floor (`CORNER_INSET`, BUG-006). `cells_within` and `same_part` give the cells near the player that a guard can walk to from his own cell, which `guards` asks for keep away (0.11.0). | collision | — |
| `bridge` | World | Conversions between engine types and the engine-free types of `rr_core`. | collision, level, player | light, math, stealth |
| `input` | Player | The 33 actions, their default keys (the arrow kinds on 4 to 8), and the per-frame action state. | — | inventory |
| `player` | Player | Mouse look, walking, crouching, jumping, mantling, ladders, pause and cursor capture; `player::motor` holds the movement rules, with the speed cap of a drawn bow (`SpeedCap`, applied by `scaled_params` after the speed factor and held by the motor through `MoveParams::speed_cap`); a hold on a ladder that ends without a jump keeps no upward speed, and a step down of at most 0.35 m from where it ended is no landing (BUG-007). Sends `FootstepMessage` and `LandedMessage`; turns pressed actions into `GameCommand`s, among them the arrow kind to nock. A raised block (`vitals::PlayerBlock`) halves the step (`rr_core::block::walk_factor`) and allows no sprint (0.11.0). | collision, flow, input, level, screens, vitals | block, inventory |
| `vitals` | Player | Player health: fall damage, damage from guards, eating and death, with `rr_core::health`. Damage of a guard's blow lands in the fixed step of its contact: the chain runs after `guards::GuardUpdate`. `PlayerBlock` holds the block of `rr_core::ai::Block`, saved from version 6. `vitals::block::meet_blows` runs after the guards' step and before the damage: it meets each `GuardBlow` with the block through `rr_core::block::run_step`, cut at the stamped presses and releases of `Cancel` (`equipment::BlockButton`) and the starts and ends of the player's sword blows, decides and pays each sword cut of the step (`equipment::SwordGate` holds the refused presses), clangs and makes a clash for a blow the block meets, and sends the damage that passes with `GuardEvent::Hit` (combat design 7, F5). | bridge, equipment, guards, interact, player, sfx, stealth, viewmodel | ai, block, health, inventory, stealth |
| `stealth` | Player | The stealth bridge: rebuilds the `rr_core` light field each tick, with the burning fire arrows that `arrows` hands over (`BurningArrows`), adds the light the player carries (`CarriedLight`, written by `equipment`), turns steps, board creaks, landings and rustles into `Noise`, and scales the player's visibility by the `FoliageCover` the feet are in. | bridge, level, player | foliage, light, stealth |
| `interact` | Player | The interact key: loot, food, the bow and quiver, candles, doors, unconscious bodies and shot arrows (a broadhead or blunt arrow at rest in the world or in a guard who is down, taken one at a time when the crosshair is on it; shouldering a body pulls its arrows into the quiver, and those that do not fit lie beside it); holds the player's inventory, which starts as the tutorial kit and is the one place that says which keys the player has (doors and chests ask it; a save from before that gets its keys from the collected items). Sets the `SpeedFactor` of the player from injury and a carried body. Tells the guards who watch a body lifted or put down where it went, so they keep it as the same body. Runs before `equipment::show_equipment`, so a pickup shows on the status line in the frame it is taken, and, like the chests and the link doors, before the save and load of that frame (`savegame::queue_save_ops`), so a save holds the whole press. | arrows, bridge, chests, collision, equipment, falls, guards, hud, input, level, link_doors, models, player, savegame, sfx, stealth, textures, vitals | campaign, chest, inventory, math, mission, stealth |
| `chests` | Player | Spawns the treasure chests of the level, turns F into chest presses, moves the lid, sends the `Noise` of a yanked lid and asks for creak, rattle and coin sounds. A lid that goes up drops the arrows in it beside the chest (`drop_lid_arrows`, with `arrows::stay::off_leaf`). | arrows, bridge, collision, hud, input, interact, level, mission_level, models, player, savegame, sfx, stealth, textures | campaign, chest, inventory |
| `link_doors` | Player | The doors that only a link crosses (BUG-008): the mansion's front gate, front door, kitchen door and garden doors. Tags each shut one, shows its prompt (open it, or barred or bolted from the inside), and on F from a side its link allows takes the leaf's box away, hides the leaf and drops the arrows stuck in it to the floor beside it (an arrow in a guard stays in him), shows a notice and sends the `Noise` of a door. Saves keep an opened one among the open doors; a load or a restart puts each back as the save says (`open_link_doors`, `restore_link_doors`). | arrows, bridge, collision, hud, interact, level, mission_level, player, savegame, sfx, stealth | campaign, stealth |
| `equipment` | Player | Equipment in hand: slots and arrows, the arrow keys, the bow's draw and release, blackjack and sword blows that land where their arc meets a body (`rr_core::arc`: one target, never through a wall, a body counts when any part of it lies in the arc; the line is the view step's `BlowLine`, which meets a door that is open or opening at its leaf), and eating. A sword wound sends `Wounded` to `flinch`. A drawn bow, and the nock after a shot, cap the player's speed: `cap_the_step` sets `player::SpeedCap` from `bow_cap`, and `may_draw` starts a draw only on the ground or on a ladder. Hands the light of a fire arrow on the string to `stealth` (`CarriedLight`). Since 0.11.0 the blows run on the fixed clock: `stamp_attack` and `stamp_block` stamp each press and release of `Primary` and `Cancel` (`AttackButton`, `BlockButton`), `melee` moves a blow piece by piece between the stamps and judges a cut on a guard at its own moment with `rr_core::ai::fight::openings`; a parried cut asks for `steel_clang` and writes a clash `Noise`. `melee` starts no cut on a press that the block's step refused (`SwordGate`). `Cancel` with the bow still eases the draw, and with the blackjack it only shows a line (`rr_core::block::cancel_use`). | arrows, bridge, flinch, guards, hud, input, interact, level, player, sfx, stealth, viewmodel, vitals | ai, arc, block, bow, health, inventory, math, rng, stealth |
| `arrows` | Player | Arrows in flight: gravity, a swept segment against the level, guards and targets, and what each arrow kind does on impact. A guard's body and head spheres sit at heights scaled to his own (`guard_spheres`); an arrow carries its draw power from the bow to the hit rule, and a wound that leaves the guard standing sends `Wounded` to `flinch`. At a hit on the level the material there (`level::stuff`) decides: a broadhead sticks where it keeps, else it drops at once onto the highest box below, silent, or is gone with nothing below; one in four that drop off a hard material (not off `Air`: a railing, the level's edge) breaks, seeded by the level's name (`mission_level::wear::seed_of`) and the count of impacts since the start or the load (`ShotCount`, reset by `flow::clear_loose`). A blunt arrow drops from every material and off a guard at his feet, as does a broadhead that glances off him; neither breaks there (WISH-073). A fire arrow never breaks; it burns in flight and for 8 s after it sticks or comes to lie, unless a water splash puts it out; while it burns its light goes to `stealth` (`BurningArrows`), and once it has burnt out or is put out it is gone; a poison arrow is gone at impact. A dropped arrow lies along the face it fell from, clear of the boxes (`lying`); a broken one snaps and throws a few short-lived splinters, seeded with `rng` (`splinters`, Q85). `arrows::stay`: an arrow at rest stays, at most 60 (`keep_the_newest` removes the oldest, `Rested`, `RestCount`); a broadhead that wounds or kills a guard stays in him (`HeldBy`: place and direction in the frame of his body at rest), seated with its tip on the axis of the drawn part nearest its flight and moved each frame with that part as the pose draws it (`follow_guards`, in `PostUpdate` after everything that poses or moves a guard); an arrow that lies flat is drawn on top of what it lies on, a rug or loose straw included (`lying::raise_lying_arrows`); one that a guard lying on it would draw below his floor slips out and lies beside him (`slip`, Q86); a leaf that moves or hides drops the arrows in it beside it (`off_leaf`, called by `flow`, `interact`, `link_doors` and `chests`); saves hold them as `rr_core::save::StuckArrow` records (`records`, `restore`, called by `savegame`). | bridge, collision, flinch, guards, interact, level, mission_level, player, sfx, stealth | ai, inventory, rng, save, stealth |
| `viewmodel` | Player | First-person models of the bow, blackjack and sword, their poses, and arrow meshes; `viewmodel::blow` times each blow (wind-up, contact, recovery) and `viewmodel::swing` poses it, with the sword's trail and the small kick of the view; the bow's limbs bend with the draw and ring after a shot; gloved hands and sleeves hold each weapon (`viewmodel::hands` holds the skeleton of each hand; `viewmodel::glove` builds each hand once at start-up as one closed leather skin from a distance field, meshed by `viewmodel::skin`), and `viewmodel::step` steps the view forward with a blow that has something to hit, judged by `rr_core::arc` with each guard's own eyes; its `BlowLine` is the line test of the blow and of the step. `viewmodel::block` (0.11.0) lifts the sword into the block in two eased moves, from the saved block (`vitals::PlayerBlock`); a caught blow jolts the raised blade (`rr_core::block::since_caught`) and a block held long trembles. | arrows, bridge, cli, collision, equipment, graphics, guards, interact, level, models, player, stealth, textures, vitals | ai, arc, block, body, inventory, light, math |
| `guards` | Guards and animals | Guards: bodies (`guards::model`), senses, the `rr_core::ai` brain, walking, the blow of a guard and the alarm horn. Each fixed step `guard_think` judges every guard as a contender, shares the attack tokens (`rr_core::ai::share_tokens`, held in `AttackTokens`, saved), then ticks each guard with his weapon (`Look.weapon`) and his grant; a wind-up and a strike become `GuardEvent`s, and a contact on the player a `vitals::block::GuardBlow`, which the block's step turns into the damage that passes (WISH-068). `guards::keep_away` asks the floor query in each fixed step for every armed guard who hunts or holds the give-up mark and finds the hiding place of a guard who keeps away (0.11.0, F6). Each guard's senses include the player's velocity and the bow in `equipment::Hands` (0.11.0, F1b), and `guard_move` turns a guard in his wind-up and strike at most `FIGHT_TURN_RATE`. Paths come from `nav::PathSearch`, one planning turn per tick in the order of the requests, on the walk grid of the guard's own floor (`Nav`, one grid per floor a conscious guard stands on, BUG-005); the cells are centred on the quarter-metre lattice, so a doorway 1.0 m wide keeps a free row (`nav_extent`, BUG-006), and `settle_posts` fits a guard's posts to the grid of his floor when he is placed; the grids are rebuilt only when the walkable cells change (0.5.2). Each step keeps the guard's body clear of the thief and of other guards with the `rr_core::body` rules: the bump, being held, stepping round and giving way in a narrow passage (WISH-057). An armed guard draws the weapon of his look while he hunts and sheathes it on his round (`guards::model::rig::draw`); `guards::model::body::weapon` builds the sword, the practice sword or the club, and the part worn on the belt while it is not in his hand (scabbard, frog or thong), `guards::model::pose::fight` reads the phase of his fight and the time since his last parry (`GuardWalk.parry`), and `guards::model::pose::arm` poses the sword arm and the blade from them; an unarmed guard never strikes and his arm hangs. `guard_think` writes what each guard saw of the thief on the last fixed tick into `LastSight`, which blows and arrows read and a save does not hold (WISH-072). A guard of the level's role `Sentry` carries the `Sentry` component, and `perceive` reports the loudest lure each guard hears in the open (`heard_lure`, BUG-009); for a sentry the floor under it comes from the level data (`lure_floor`). `keep_player_clear` cuts the thief's own step at a standing guard's body; in the air he counts at the height of his last ground contact, on a ladder where he hangs (`PlayerFooting`, also used for the guards' steps and the reach), and a landing inside a guard ends at the nearest free spot beside him. | arrows, bridge, collision, equipment, flinch, hud, level, mission_level, models, nav, player, sfx, stealth, textures, vitals | ai, animal, body, bow, campaign, light, math, stealth |
| `animals` | Guards and animals | Cats and dogs: spawns the animals of the level from `rr_core::campaign::animals`, builds each tick's perception, runs the `rr_core::animal` brain, walks the animals on the guards' nav grid, sends hiss, scream, growl and bark as `Noise`, throws meat on G, shows the first-encounter notes. `animals::model` builds the bodies. See [the animal design](design/animals.md#9-in-the-game). | bridge, collision, falls, guards, hud, input, interact, level, mission_level, models, player, sfx, stealth, textures | animal, campaign, inventory, journal, light, math, stealth |
| `falls` | Guards and animals | The `Impact` message for anything that falls, its `Noise` for guards, and the watcher that turns a guard going down into an impact. | bridge, guards, level, stealth | stealth |
| `flinch` | Guards and animals | The flinch of a wounded guard (WISH-067): a `Wounded` message from a sword or arrow wound that leaves him standing starts 0.25 s of jolting back and easing in, which `guards::model::pose` draws. A look only: held in `rr_game`, not saved, dropped by a load, held by a pause. | equipment | — |
| `audio` | Sound | Synthesized sound and the harp music: see [section 4.1](#41-sound-and-noise-path). `audio::fight` turns the guards' fight events into the grunt, the whoosh and the thud. | animals, bridge, falls, flow, guards, hud, interact, level, menu, player, sfx, stealth | ai, animal, rng, stealth |
| `sfx` | Sound | The `Sfx` request message and the `SoundId` list, so gameplay rules are tested without audio. Since 0.11.0 it also says where the sounds of a fight come from: `guard_grunt` (his mouth), `guard_whoosh` (where his blade passes), `player_thud` (in the player's head) and `steel_clang` (half-way between guard and player). | — | — |
| `hud` | Display | FPS label, crosshair, light gem, subtitles and the stance, health and equipment line. Sends `LineStarted` when a subtitle line starts. `HudLayer` marks each root node of an overlay of the playing game (this tree, the lesson line and objectives panel of `tutorial`, the journal note of `journal`, the text of `debug_overlay`); with `--no-hud` (`HudShown`) every layer is hidden, and menus and the pause, end, journal and map pages stay (WISH-082). | player, stealth, text, vitals | health |
| `map` | Display | The parchment map on M, revealed as the player explores. | collision, hud, level, player, textures | — |
| `debug_overlay` | Display | The guard debug overlay on F3: view cones, last known positions and states. | bridge, guards, hud, player | ai |
| `text` | Display | Text that the HUD font can show. | — | — |

### 4.1 Sound and noise path

**View level:** C4 level 3, components. **Scope:** the `rr_game` modules that make sounds and noise, and the `rr_core` rules they use; since 0.5.1 also the Bevy messages between them and the audio output down to the sound device.
**Purpose:** show that one event feeds both the guards' hearing and the speakers, so what the player hears matches what the guards hear.
**Arrows:** a solid arrow carries a Bevy message (a hexagon) from a module that writes it, or to a module that reads it, or carries the samples from Bevy to the sound device. A dotted arrow is a `use` import or a call, from the module that uses to the module it uses. This rule holds for all four diagrams 4.1a to 4.1d.
**How to read:** the path is drawn as four diagrams. 4.1a is the noise path: what guards and animals hear. 4.1b and 4.1c are the sound path: what reaches `audio`. 4.1d goes from `audio` to the sound device. The same messages feed both paths: `FootstepMessage and LandedMessage` go to the stealth bridge (4.1a) and to `audio` (4.1c); the modules that write `Noise` in 4.1a also write `Sfx` or `Impact` in 4.1b.

#### 4.1a Noise path

**View level:** C4 level 3, components. **Scope:** the modules that write `Noise`, the modules that hear it, and the `rr_core` rules for loudness and chest lids.
**Purpose:** show what guards and animals can hear, and where its loudness comes from.

```mermaid
flowchart TB
    player[player<br/>steps and landings]
    steps{{FootstepMessage and LandedMessage}}
    stealth[stealth bridge<br/>steps, creaks, landings, rustles]
    interact[interact<br/>loot, doors, bodies]
    arrows[arrows<br/>arrows in flight and at rest]
    chests[chests<br/>lids, lock rattle, coins]
    linkdoors[link_doors<br/>doors a link crosses]
    falls[falls<br/>Impact, collapse watcher]
    animals[animals<br/>hiss, scream, growl, bark, meat]
    equipment[equipment<br/>bow, blows, parry]
    vitals[vitals<br/>block of a guard's blow]
    noise{{Noise}}
    guards[guards<br/>hear Noise, walk cycle, alarm horn]
    rules[[rr_core::stealth<br/>loudness, creak roll, impact loudness]]
    chestrules[[rr_core::chest<br/>lid states, yanked lid noise]]

    player -->|writes| steps
    steps -->|read by| stealth
    stealth -->|writes| noise
    interact -->|writes| noise
    arrows -->|writes| noise
    chests -->|writes for a yanked lid| noise
    linkdoors -->|writes a door's noise when one opens| noise
    falls -->|writes| noise
    animals -->|writes hiss, scream, growl, bark| noise
    equipment -->|writes the clash of a parried cut| noise
    vitals -->|writes the clash of a blocked blow| noise
    noise -->|heard by| guards
    noise -->|heard by| animals
    stealth -.->|loudness, creak roll| rules
    falls -.->|impact loudness| rules
    chests -.->|takes lid events and the yanked lid noise from| chestrules
    falls -.->|watches the incapacitated state of| guards
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef message fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rule fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class player,interact,arrows,guards,equipment module
    class steps,noise message
    class stealth,chests,linkdoors,falls,animals,vitals support
    class rules,chestrules rule
    linkStyle default stroke:#77736B,stroke-width:2px
```

#### 4.1b Effect requests and impacts

**View level:** C4 level 3, components. **Scope:** the modules that write `Sfx` and `Impact`, the modules that write the guards' fight events (`GuardEvent`) that become sounds, and the modules that read them for sound or for a fall. `tutorial` also reads `GuardEvent`, for the block hint (see its row in the table of view 4).
**Purpose:** show which gameplay events ask for an effect sound, and that a fall is both heard by guards (through `falls`) and played by `audio`.

```mermaid
flowchart TB
    interact[interact<br/>loot, doors, bodies]
    equipment[equipment<br/>bow, blows]
    arrows[arrows<br/>arrows in flight and at rest]
    chests[chests<br/>lids, lock rattle, coins]
    linkdoors[link_doors<br/>doors a link crosses]
    animals[animals<br/>hiss, scream, growl, bark, meat]
    guards[guards<br/>hear Noise, walk cycle, alarm horn]
    falls[falls<br/>Impact, collapse watcher]
    vitals[vitals<br/>block of a guard's blow]
    sfxmsg{{Sfx}}
    guardev{{GuardEvent}}
    impact{{Impact}}
    audio[audio<br/>cues, bank, mix, variety]

    interact -->|writes| sfxmsg
    equipment -->|writes bow, blow and parry sounds| sfxmsg
    arrows -->|writes| sfxmsg
    chests -->|writes creak, rattle, coins| sfxmsg
    linkdoors -->|writes a door creak or a rattle| sfxmsg
    animals -->|writes animal sounds| sfxmsg
    guards -->|writes the alarm horn| sfxmsg
    guards -->|writes alarm, wind-up and strike| guardev
    vitals -->|writes the hit of a blow that gets through| guardev
    vitals -->|writes the clang of a blocked blow| sfxmsg
    guardev -->|read by| audio
    audio -->|audio::fight writes a grunt, a whoosh and a thud| sfxmsg
    sfxmsg -->|read by| audio
    interact -->|writes for a body put down| impact
    animals -->|writes for landed meat| impact
    falls -->|writes for a guard going down| impact
    impact -->|read by| falls
    impact -->|read by| audio
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef message fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    class interact,equipment,arrows,guards,audio module
    class chests,linkdoors,animals,falls,vitals support
    class sfxmsg,guardev,impact message
    linkStyle default stroke:#77736B,stroke-width:2px
```

#### 4.1c Steps, subtitles and menu sounds

**View level:** C4 level 3, components. **Scope:** the messages `FootstepMessage and LandedMessage`, `LineStarted` and `MenuSound` on their way to `audio`, and the modules and rules that `audio` reads directly.
**Purpose:** show that steps, voices and menu sounds reach `audio` as messages, and that step volume comes from the same rules as step noise.

```mermaid
flowchart TB
    player[player<br/>steps and landings]
    hud[hud<br/>subtitles]
    menu[menu<br/>tavern menu]
    steps{{FootstepMessage and LandedMessage}}
    line{{LineStarted}}
    menusound{{MenuSound}}
    audio[audio<br/>cues, bank, mix, variety]
    guards[guards<br/>hear Noise, walk cycle, alarm horn]
    interact[interact<br/>loot, doors, bodies]
    animals[animals<br/>cats and dogs]
    flow[flow<br/>screens]
    stealth[stealth bridge<br/>steps, creaks, landings, rustles]
    rules[[rr_core::stealth<br/>loudness, creak roll, impact loudness]]
    level[level<br/>floor kinds, foliage cover, walls]

    player -->|writes| steps
    steps -->|read by| audio
    hud -->|writes| line
    line -->|read by, mumbled in the voice of the speaker| audio
    menu -->|writes| menusound
    menusound -->|read by| audio
    audio -.->|reads the walk phase, stride and mood of| guards
    audio -.->|reads the mood of dogs, for the music, of| animals
    audio -.->|reads Screen, for the music, of| flow
    audio -.->|reads the door swings of| interact
    audio -.->|takes step volume from the noise functions of| stealth
    audio -.->|takes footstep loudness from| rules
    audio -.->|reads the floor, foliage cover and walls of| level
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef message fill:#CF9751,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rule fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    class player,audio,guards,interact,animals,flow module
    class hud,menu,stealth,level support
    class steps,line,menusound message
    class rules rule
    linkStyle default stroke:#77736B,stroke-width:2px
```

#### 4.1d From audio to the speakers

**View level:** C4 level 3, components. **Scope:** `audio`, its parts `audio::synth` and `audio::source`, Bevy audio, rodio and cpal, and the sound device.
**Purpose:** show how a synthesized take reaches the sound device.

```mermaid
flowchart TB
    audio[audio<br/>cues, bank, mix, variety]
    synth[audio::synth<br/>recipes]
    source[audio::source<br/>SynthSound asset]
    bevyaudio[[Bevy audio<br/>bevy_audio 0.20.1]]
    output[[rodio 0.22 and cpal 0.17]]
    device[(Sound device<br/>of the operating system)]

    audio -.->|renders takes with| synth
    audio -.->|stores each take as| source
    source -.->|implements Decodable of| bevyaudio
    audio -.->|registers SynthSound with add_audio_source, spawns AudioPlayer of| bevyaudio
    bevyaudio -->|plays the samples through| output
    output -->|sends the samples to| device
    classDef module fill:#4D392C,stroke:#CF9751,color:#F3EBDD,stroke-width:2px
    classDef support fill:#A19A87,stroke:#4D392C,color:#1E1A16,stroke-width:2px
    classDef rule fill:#40566A,stroke:#26333F,color:#F3EBDD,stroke-width:2px
    classDef external fill:#77736B,stroke:#4D392C,color:#FFFFFF,stroke-width:2px
    class audio module
    class synth,source support
    class bevyaudio,output rule
    class device external
    linkStyle default stroke:#77736B,stroke-width:2px
```

#### Sound modules

| Component | Responsibility |
|---|---|
| `falls` | The `Impact` message for anything that falls, its noise for guards, and the watcher that turns a guard going down into an impact. |
| `chests` | Spawns the treasure chests of the level, turns F into chest presses, moves the lid, sends the `Noise` of a yanked lid and asks for creak, rattle and coin sounds. |
| `stealth` | Turns steps, board creaks, landings and steps through foliage into `Noise`. The creak roll comes from the step position, so audio and noise agree. Scales the player's visibility by the `FoliageCover` (spawned by `level`) the feet are in. |
| `audio` | Builds the sound bank at start-up. Each frame it turns effect requests, menu sounds, the player's and the guards' steps, board creaks, landings, impacts and door slams into cues; plays one take per cue as an `AudioPlayer` of a `SynthSound`, with pitch and level variation, spatial with a world scale of 0.3 (`mix::WORLD_SCALE`); mumbles each new subtitle line in its speaker's voice. `expire_sounds` removes, in real time, each one-shot sound without a sink once its time is up, also while a menu pauses the game (0.5.2). Registers `SynthSound` with Bevy's `add_audio_source` when Bevy's audio plugin is present, and stops the start if that plugin comes after it. |
| `audio::source` | `SynthSound`: synthesized mono PCM in memory as a Bevy audio asset. Its `Decodable` implementation hands the samples to rodio as they are, so no file decoder is needed. |
| `audio::mix` | Bus levels for steps, effects, voices and menu sounds (gated RMS, not LUFS), the two harp levels (`MUSIC_DB`, `JOB_MUSIC_DB`), peak ceiling, distance gain, loudness-to-volume curves. |
| `audio::music` | The harp (WISH-071): renders its two loops on a thread of its own, starts and ends them with the screen, fades them out while a guard or a dog is alarmed (at most 0.1 s of fade per frame), and sets their volume under Bevy's `GlobalVolume`. It sends no `Noise`. `MusicLevel` holds the levels, so tests read them without a sound device. |
| `audio::variety` | Take picking without repeats, pitch and level jitter. |
| `audio::fight` | The sounds of a guard's blow (0.11.0, WISH-068): `request_fight_sounds` reads each `GuardEvent` once and writes its `Sfx` in the same frame: a grunt at the start of a wind-up, a whoosh at a strike, a thud for a hit, nothing for an alarm (it has its own horn). The clang of a parry comes from `equipment`, that of a block from `vitals::block`. |
| `audio::synth` | All recipes. `synth/steps.rs` holds the eight floor models, dropped things, board creak, peg-leg tock, meat slap and chest lid; `synth/chest.rs` the fast and slow lid creak and the lock rattle; `synth/bow.rs` the draw creaks, the shot and the dry fire of the bow; `synth/blade.rs` the hit of a sword on a guard; `synth/fight.rs` a guard's grunt, the whoosh of his blade, the thud of his blow on the player and the clang of steel on steel (0.11.0); `synth/menu.rs` the tavern menu sounds; `synth/leaves.rs` the leaf rustle; `synth/animals.rs` the hiss, scream, meow, purr, bark, growl, chew and whine, three takes each on the Effects bus; `synth/tune.rs` the score of the harp tune and `synth/harp.rs` the harp that plays it into a seamless loop. |
| `animals` (sound side) | Each animal emote becomes an `Sfx` at the animal and a caption subtitle; hiss, scream, growl and bark also become a `Noise` that guards hear in the same fixed tick. |
| Bevy audio, rodio and cpal | `add_audio_source` adds the asset store and the playback systems for `SynthSound` (`bevy_audio-0.20.1/src/lib.rs`). Bevy plays each `AudioPlayer` through rodio; rodio uses cpal to reach the sound device. |

## 5. Key design rules

- One source of truth: mission and guard state live in `rr_core` types. The HUD only reads them.
- Rules are tested without a window. The game crate keeps its window and render setup in a thin bootstrap module.
- Guards never read the player position directly. They only get what the perception step lets them see or hear.
- Level data for the missions lives in `rr_core::campaign`, so its layouts and routes are checked by plain tests before any geometry is built. So does the starting kit of each mission (`starting_inventory`), which `flow::prepare_run` applies.
- Sound is made in code. Gameplay sends requests and messages, and only `audio` turns them into sound, so every rule is tested without an audio device.
