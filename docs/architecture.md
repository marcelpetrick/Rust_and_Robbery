# Architecture

This page describes how Rust & Robbery is built. It uses the C4 model:
context first, then containers, then components.
Each diagram is an editable Mermaid block. The pipeline renders every block (`./localPipeline.sh mermaid`).

## 1. System context

**View level:** C4 level 1, system context. **Scope:** the whole game and everything it talks to.
**Purpose:** show who uses the game and which outside systems it touches.

```mermaid
flowchart LR
    player([Player<br/>keyboard and mouse])
    game[Rust & Robbery<br/>native desktop game]
    os[(Operating system<br/>window, GPU, audio, files)]
    gh[GitHub<br/>source, CI, releases]
    dev([Developer])

    player -- "plays with input, sees and hears" --> game
    game -- "draws frames, plays sound, writes saves" --> os
    dev -- "pushes code and version tags" --> gh
    gh -- "builds, tests and publishes binaries" --> game
```

The game has no network features. It needs no account and no online service at runtime.

## 2. Containers

**View level:** C4 level 2, containers. **Scope:** the Cargo workspace and its files on disk.
**Purpose:** show the two crates, the save files and how they depend on each other.

```mermaid
flowchart TB
    subgraph workspace[Cargo workspace]
        game[rr_game<br/>Bevy application and binary rust_and_robbery]
        core[rr_core<br/>pure game rules, no engine]
    end
    bevy[[Bevy 0.20 engine]]
    saves[(Save files<br/>JSON in the save directory)]

    game -- "calls rules every fixed tick" --> core
    game -- "renders, reads input, plays audio through" --> bevy
    game -- "writes and reads via rr_core::save" --> saves
```

| Container | Responsibility |
|---|---|
| `rr_core` | Light field, visibility, hearing, guard brain, inventory, health and injuries, bow, mission and tutorial state, save format. Has no engine dependency, so all rules run in plain unit tests. |
| `rr_game` | Window, procedural textures and meshes, the tutorial yard, the first-person controller with box collision, HUD, audio, and the bridge that feeds world state into `rr_core` and applies its decisions. |
| Save files | Versioned JSON written atomically (temporary file, then rename). |

## 3. Components of `rr_core`

**View level:** C4 level 3, components. **Scope:** crate `rr_core`.
**Purpose:** show which rule modules feed the guard brain.

```mermaid
flowchart LR
    light[light<br/>light field and occlusion]
    stealth[stealth<br/>visibility and noise]
    ai[ai<br/>guard state machine]
    inv[inventory]
    health[health and injuries]
    bow[bow]
    mission[mission and tutorial]
    save[save]

    light -- "illumination at a point" --> stealth
    stealth -- "visibility and perceived noise" --> ai
    bow -- "shots hit guards and targets" --> ai
    ai -- "knockouts and alarms counted by" --> mission
    inv -- "loot total read by" --> mission
    save -- "serializes" --> ai
    save -- "serializes" --> inv
    save -- "serializes" --> health
    save -- "serializes" --> mission
```

## 4. Key design rules

- One source of truth: mission and guard state live in `rr_core` types. The HUD only reads them.
- Rules are tested without a window. The game crate keeps its window and render setup in a thin bootstrap module.
- Guards never read the player position directly. They only get what the perception step lets them see or hear.
