# Vision — A grounded medieval stealth game

**Status:** Game vision and implementation brief for the Agentic Software Engineering Framework (ASEF)  
**Revision date:** 2026-12-10 (consolidated requirements baseline; Rust engineering policy expanded)  
**Working title:** *The Quiet Hand* (provisional)  
**Target:** A polished, independently playable, original first-person 3D stealth game written in Rust.

**Development framing:** A playable exploratory prototype to demonstrate what agentic software engineering can achieve. The tutorial is the first quality gate; the complete campaign is a longer-term vision, not a claim of existing implementation.

## 1. Product vision

Build a single-player immersive stealth adventure inspired by the freedom, atmosphere and systemic gameplay of *Thief II: The Metal Age* (2000) and *Thief: Deadly Shadows* (2004), without copying their characters, assets, levels, story, branding or code.

The player is a thief operating in a believable medieval city. The central experience is observing, planning, infiltrating, stealing and escaping. Minimizing harm is a voluntary tactical choice; there is no morality or kill-based reward system. Combat is an option, but stealth is usually safest. A well-executed robbery should feel like a personal achievement, not a shooting-gallery victory.

This is a full 3D game, not a technology demonstration. Invest substantial engineering and content-development effort in rendering, controls, animation, sound, enemy intelligence, level design, testing, performance and polish. The game should recall the immersive PC games of the 2000s while benefiting from smooth modern controls and lighting.

### Non-negotiable requirements

- Native Rust implementation of game code and a reusable game-specific engine layer. Use current stable Rust, modern compatible dependencies, idiomatic Rust practices, and mandatory automated linting and quality gates (section 22.16).
- First-person 3D gameplay, freely explorable handcrafted levels and meaningful vertical movement.
- Grounded medieval setting: no magic, undead, fantasy powers, supernatural enemies or implausible gadgets.
- Original, textured geometry and assets; a mature, muted, coherent visual style rather than colorful cartoon graphics or bare polygon primitives.
- Believable guards with vision, hearing, memory, investigation and coordinated reactions.
- Meaningful injuries, finite equipment, loot collection, non-lethal options and the ability to move incapacitated characters.
- A playable tutorial followed by a rich person's mansion robbery.
- Narrative briefing before each mission and a player map showing explored locations.
- Unit, integration and end-to-end tests, continuous profiling and performance regression prevention.
- Playable releases, not just technical subsystems or an attractive static scene.

## 2. Design pillars

1. **Stealth over violence:** Prefer observation, timing, distraction, concealment and evasion. Proposed level-design target: every main mission has at least one viable no-kill solution; aim for a route without any knockouts as well. These are route-design goals, not player restrictions.
2. **Physical plausibility:** Movement, tools, sound, lighting, architecture and character reactions have understandable rules. Use selective abstraction where exact simulation would make the game less enjoyable.
3. **Player agency:** Multiple entrances, routes and escape options. Avoid mandatory combat, arbitrary invisible walls and a single scripted solution.
4. **Consequences:** Injuries, consumed equipment, witnesses, missing loot, moved bodies and altered environmental conditions have systemic effects.
5. **Atmosphere and readability:** Darkness is important but never an excuse for unreadable scenes. A player must be able to interpret the environment and the feedback that explains discovery.
6. **Technical excellence:** Smooth frame pacing, reliable controls, robust systems, reproducible builds and automated tests are product features.

## 3. World, story and campaign

The fictional city contains wealthy merchants, nobles, servants, craftsmen, traders, city watchmen and criminal contacts. Build architectural and social contrasts between wealthy estates, working districts, markets, warehouses and narrow alleys. The narrative is about theft, survival, wealth, power and personal choices; no supernatural plot twist is required.

Each mission begins with an original narrative briefing: who commissioned the job, the target, the player's goal, known risks and optional objectives. Information may be incomplete from the protagonist's perspective. Provide a concise text briefing with optional voice narration, a mission loading screen and a clear objective journal. The player should learn additional story information by reading letters, ledgers and overhearing conversations.

### Confirmed campaign structure and proposed content

Use handcrafted missions in a fixed narrative sequence, not a branching campaign or open city. Within each mission, players may choose routes and tactics freely. Between missions, an interactive equipment shop allows spending earned money on weapons, tools and clothing; a mirror shows the actual equipped character. Skill progression is included; its exact economy and tree remain open. A persistent hideout is a possible presentation choice, not mandatory.

Proposed later missions include a guarded merchant warehouse, a wealthy collector's estate, a fortified archive, and a noble residence during a social event. These are original fictional locations, each with a distinctive navigation and stealth problem. Mission count and final campaign length remain open.

## 4. Core gameplay loop

```mermaid
flowchart TD
    A[Read briefing and prepare equipment] --> B[Observe the location]
    B --> C[Choose an entry and infiltrate]
    C --> D[Explore and gather information]
    D --> E[Steal valuables and complete objectives]
    E --> F[Escape to extraction point]
    F --> G[Mission debrief and rewards]
    G --> A
    C --> H[React to suspicion or discovery]
    D --> H
    E --> H
    H --> D
```

A typical mission should alternate quiet observation, tense movement, exploration and moments of improvisation. Let the player abandon a route, recover after being noticed and finish even when a plan fails, provided the mission's actual constraints are still met.

### Mission outcomes

Mission rewards depend on collected loot and completed objectives. Killing, sparing or knocking out guards, servants or other NPCs must neither award nor deduct money, points or progression. Optional neutral statistics may describe actions without moral ranking; their presentation remains open. Physical consequences (noise, blood, witnesses and guard response) still apply.

## 5. Player movement and interaction

Mouse look and keyboard controls are required. Provide both arrow-key movement and WASD by default, with fully remappable controls.

| Action | Proposed default |
|---|---|
| Move | WASD or arrow keys |
| Look / aim | Mouse |
| Jump / mantle when available | Space |
| Crouch | Ctrl or C (configurable hold/toggle) |
| Sprint | Shift |
| Lean left / right | Q / E |
| Interact / pick up / use door | F |
| Primary weapon action | Left mouse button |
| Secondary action / aim / block where supported | Right mouse button |
| Cancel drawn bow / alternate use | R |
| Select equipment | Number keys / mouse wheel |
| Carry or drop incapacitated character | Contextual interaction |
| Map | M |
| Inventory / objectives | Tab / J |
| Pause | Esc |

WASD, arrow-key movement, number-key equipment selection and an attack control are confirmed. Other bindings are proposed and must be usability-tested. Provide a switchable touchscreen scheme with simultaneous movement, camera control and action input; share logical actions across input modes. See requirements CTRL and UI. Provide sensitivity, inverted look, FOV, crouch toggle, sprint toggle and reduced camera motion options. Do not force head bob or motion blur.

Movement features:

- Walk, run, crouch, sneak, jump, fall, climb ladders and climb usable ropes.
- Vault low obstacles, mantle reachable ledges, and navigate suitable trees, walls, roofs and balconies. Only climb surfaces that physically support the action and are authored or validated as traversable.
- Use collision sweeps, step handling, slope limits, grounded checks and controlled acceleration. Avoid snagging, floor clipping, unintended flying and frame-rate-dependent motion.
- Crouch changes body height, visibility and movement sound. Standing up under an obstruction must be rejected safely.
- Running and jumping generally create more noise. Landing noise and injury depend on the simulated impact and surface.
- Carrying a body reduces movement speed and limits actions; place or drop the body in a valid location with coherent physics and animation.
- Interact with doors, drawers, chests, keys, readable documents, food, candles and collectible items through a consistent interaction system.

## 6. Stealth simulation

Implement stealth as an explicit, testable simulation shared by guards and the player's feedback systems. Do not make guard awareness depend solely on screen pixels or GPU post-processing.

**Visibility:** Consider distance, guard view direction, line-of-sight occlusion, player stance, motion, environmental illumination and exposure duration. Define a gameplay light field using authored light metadata plus dynamic changes, with occlusion where practical. Validate it against the rendered scene. Opening a door, extinguishing a candle or changing a light state must affect relevant perception. An accessible light indicator communicates approximate exposure without revealing hidden guards. Include clothing contrast, face covering/paint and movement in visibility; the sun and moon move, shadows change, and extinguished candles, torches and fireplaces stop contributing their light. Weather is static per mission in the initial scope.

**Hearing:** Movement, landings, doors, dropped items, weapon impacts, footsteps and environmental interactions emit gameplay sound events. Surface material, sound intensity, distance, walls, doors and room connectivity influence perceived loudness. Ambient sound may mask quieter events. Separate perceived sound from exact emitter coordinates; guards react to what they could plausibly hear.

**Distraction and concealment:** Support environmental noise events, dark hiding places, visual cover and moving unconscious characters. Guards can notice a missing colleague, unusual sound, open door, visible body or blood decal when those cues are observable. Avoid supernatural knowledge of the player's position.

**Fairness:** Suspicion must build over time for uncertain stimuli, with clear audio and animation feedback. Direct, close-range sightings can escalate quickly. Every search has finite information and an understandable termination policy. Difficulty changes sensitivity and reaction timing rather than granting omniscience.

## 7. Weapons, tools and combat

All mechanics below refer to the fictional game simulation. No magical effects or real-world procedural instructions are required.

| Equipment | Gameplay behavior |
|---|---|
| Blackjack | Short-range non-lethal takedown when the target is vulnerable. An alert or protected target may resist. Unconsciousness is distinct from death. |
| Bow | Hold to draw, aim, release to fire. Allow cancellation; use simulated flight, impacts, limited ammunition and contextual audio. |
| Ordinary arrow | Lethal or injuring projectile depending on the simulated hit; can leave evidence and provoke a guard response. |
| Water arrow | Extinguishes supported game-world flames and updates visual and gameplay illumination. |
| Fire arrow | Non-magical, limited utility for designated combustible game objects; visible, risky and capable of raising alarms. No explosive magical effect. |
| Poison arrow | Abstract fictional damage/status effect with a delay. An affected guard can react, seek help or flee before incapacitation or death. Balance as a costly, harmful option. |
| Blunt arrow | Limited non-lethal ranged impact or distraction; quieter than some alternatives, but never guaranteed silent or harmless. |
| Sword | Melee attack, defense and recovery animations; stamina and timing matter. Fighting multiple guards is dangerous. |
| Throwable rope / grappling tool | Traversal aid for level-authored compatible anchors. Show clear valid/invalid attachment feedback; retrieve where feasible. |
| Keys and lock tools | Access game-world locks through an abstract interaction mechanic; keys and routes offer alternatives. |
| Food / medical supplies | Recover only a limited amount of health; do not erase serious injuries automatically. |

Combat is real-time, deliberate, avoidable and highly lethal for both player and NPCs. One or two meaningful unprotected hits should normally incapacitate or kill; armor and impact circumstances can change outcomes. Exact damage values require playtesting. A held bow produces audible string tension and causes fatigue and declining aim after several seconds. Use hit detection, readable animation windups, recovery times and consistent feedback. Do not turn the game into an action-oriented power fantasy. Keep violence non-gratuitous: visible blood pools or decals after lethal injuries provide persistent game-world evidence; detailed dismemberment is not required. Offer a reduced-blood visual setting that preserves equivalent gameplay evidence and guard behavior.

## 8. Health, injuries and resources

The user explicitly wants injuries to matter. Use a health pool plus discrete injury states, not just a bar that automatically refills. Proposed states include bruised, wounded and severely wounded, with effects on stamina, speed, climbing or aiming according to severity. Avoid making minor damage permanently ruin a mission. Balance and accessibility options should prevent excessive frustration.

- Food provides modest recovery and cannot instantly repair major wounds. No automatic complete regeneration.
- Every new mission starts at full health and without prior mission injuries. Healing is found within missions; no paid recovery between missions. Other healing items beyond food remain a design option.
- Falls, combat and hazardous environmental interactions can cause injuries; provide clear feedback.
- Death fails the current attempt; save/load behavior is defined below.
- Inventory has explicit stack limits and consumed arrows/tools are not magically replaced during missions.
- Distinguish gold/value, quest items, keys, food, consumables and equipment. Loot totals update consistently.
- Do not require a complex hunger/survival system unless later approved; food's primary role is partial recovery.

## 9. Enemy and civilian intelligence

This is a central engineering workstream. Use deterministic or seed-controlled local game AI, not a remote LLM. The player must encounter credible simulated agents rather than actors that merely follow fixed patrol scripts.

### Behavior architecture

Use a perception layer, per-agent memory/blackboard, hierarchical state machine (or a behavior tree if the prototype demonstrates a clear advantage), navigation, action execution and animation. Separate decision logic from the renderer and physics interfaces wherever practical.

```mermaid
stateDiagram-v2
    [*] --> Routine
    Routine --> Suspicious: ambiguous stimulus
    Suspicious --> Investigating: stimulus warrants checking
    Suspicious --> Routine: confidence decays
    Investigating --> Alerted: confirmed threat or evidence
    Investigating --> Routine: search exhausted
    Routine --> Alerted: confirmed threat
    Alerted --> Pursuit: target visible
    Pursuit --> Searching: line of sight lost
    Searching --> Pursuit: target reacquired
    Searching --> Guarded: search exhausted
    Alerted --> Guarded: no target available
    Guarded --> Routine: timeout or stand-down
```

Unconscious, incapacitated and dead states interrupt ordinary behavior; civilian flee/help behaviors and guard combat behaviors use their own action branches. The diagram is a simplified view, not a complete transition table.

### Required capabilities

- Patrol routes, waits, conversations, routine activities and shift-like variations.
- Vision tests and acoustic perception; confidence accumulation, reaction delay, decay and memory of last observed information.
- Investigate suspicious sounds and changes in the environment; search nearby plausible areas and communicate locally.
- Pursue only with valid perception or remembered clues; do not track an unseen player through walls.
- Alert others, request help, raise an alarm and guard selected locations after disturbances. Alerts propagate in stages through actual audible calls or other modeled communication, not an instant mansion-wide broadcast. Suspicion can decay; search can end; detection is recoverable.
- React to other characters' incapacitation, observable blood/evidence, weapon impacts and abnormal environmental states.
- Civilian avoidance, panic, hiding or help-seeking; guard behavior differs according to role, training and morale.
- Reliable navigation around obstacles, through suitable doors, up stairs and across connected floors; recover from blocked paths and avoid agent deadlocks.
- Navigation mesh with explicit traversal links for doors, stairs and other special transitions; respect agent-specific movement capabilities.
- Persistent awareness during the active mission. Save and restore important memories, alerts, patrol progress and states consistently.

### AI implementation requirements

Model sensing, confidence, memory, state transitions and routing separately so each can be tested. Use a fixed simulation step and bounded updates; stagger perception queries and expensive replans. Budget pathfinding, cache appropriate queries, and use spatial partitioning. Provide developer overlays for view cones, light exposure, audible events, navigation, current state, confidence and last known position. Log reproducible event traces and expose test fixtures for edge cases. Design for believable behavior rather than maximizing computational complexity.

## 10. Map, UI and accessibility

- Provide a stylized parchment-like player map, with unexplored spaces hidden or marked unknown. Reveal rooms and traversed areas as the player explores; map floors separately and mark the current floor clearly.
- A map acquired from a briefing may provide a rough outline, but visited detail is recorded independently. It must not reveal live guard positions or unexplored secret rooms.
- Show current objectives, optional objectives, inventory, loot value, health/injuries, selected equipment and a subtle visibility indicator. Exact UI layout is a design proposal.
- Provide readable menus, scalable text, captions/subtitles, adjustable audio channels, contrast and brightness calibration, reduced camera movement, remappable controls, and visual alternatives for important audible cues.
- Include pause, settings, mission restart, save/load, and mission results. Display an FPS counter in the upper-left by default; allow optional hiding (proposed). Keep HUD minimal during exploration while making critical state readily available.

## 11. Tutorial — The Apprentice

On a fresh first launch, enter the playable tutorial directly, without requiring menu navigation. Create an atmospheric training mission within a plausible hideout and enclosed practice yard. A voiced mentor and concise contextual instructions teach by doing. This is the first complete playable production milestone, before mansion development.

1. Look around, move, interact and collect an item.
2. Walk versus sprint; crouch through a low opening.
3. Jump and mantle an obstacle; climb a ladder or rope.
4. Observe light and shadow, extinguish a designated light and compare visibility.
5. Observe a training NPC's detection and hear material-dependent footsteps.
6. Collect the bow into inventory, select it using its numbered slot, draw and hold it with audible string tension and fatigue, then release and hit a straw target. Teach sword, blackjack and distractions in controlled practice; no required lethal action.
7. Move a training dummy/body surrogate, collect the training target and leave unseen.

The tutorial should be replayable and skippable after completion (proposed default). Controls should be displayed using the player's actual bindings. Every tutorial step must have a success condition and recovery behavior.

## 12. First real mission — The Merchant's Mansion

### Premise

A wealthy merchant keeps a valuable item and documents inside a private mansion. A contact commissions the theft. The player receives a briefing, a rough map and a limited loadout. The mission begins outside the property at night.

### Level composition

- Exterior arrival area, high perimeter wall, garden, trees, paths, service yard and outbuildings.
- Multi-storey mansion with entrance hall, kitchens, servants' rooms, corridors, library, private study, bedrooms, storage and cellar.
- Interior and exterior patrols, sleeping or working civilians, locked doors, keys, furniture, windows, climbable surfaces and multiple escape points.
- Candles, wall sconces, lanterns and fireplaces create alternating illuminated and dark areas. Footstep materials include stone, wood, carpet and outdoor ground.

### Design goals and route diversity

Author at least three distinct game routes: a vertical route involving the garden and an appropriate climbing surface, a service-area route, and an alternate interior/exterior route that rewards investigation. These are fictional level-design requirements; no route is mandatory. Ensure routes connect coherently, remain playable under dynamic light and patrol states, and are not simply cosmetic variations of a corridor.

### Objectives

- Infiltrate the mansion and steal the commissioned item.
- Reach the designated loot threshold and exit safely.
- Optional: discover a hidden collectible, acquire additional documents, complete without alarms, complete without knockouts or deaths.

### Acceptance criteria

- The complete mission can be finished from briefing to debrief without developer tools.
- Multiple routes work; at least one is verified no-kill and one is verified no-knockout.
- Navigation, audio, stealth, climbing, inventory, combat, injuries, evidence, map discovery and saves operate together.
- The final scene is fully dressed with original materials and props, not a greybox presented as a release.
- Repeated automated scenario runs and manual playthroughs cover alternate approaches, detection, recovery and mission completion.

## 13. Art direction and asset production

### Visual target

A believable, dark late-medieval environment with the atmosphere of early-to-mid-2000s 3D immersive games and the presentation polish of modern rendering. Use rich materials, deliberate lighting, natural proportions and restrained color. Avoid neon UI, cartoon palettes, plastic-looking materials, naked colored primitives and excessively stylized low-poly geometry.

- Palette: weathered gray stone, aged brown timber, dark iron, worn fabric, parchment, desaturated greenery, and warm amber candlelight.
- Geometry: authored architectural silhouettes, bevels, trim, believable scale, furniture and environmental clutter that tell a story.
- Materials: original seamless and atlas textures with physically based albedo, roughness, normal and metallic maps as appropriate; ambient occlusion where useful. Avoid baked-in lighting that conflicts with dynamic light.
- Lighting: dynamic shadows for relevant lights, candle flicker, physically plausible attenuation, controlled exposure, ambient/baked support as needed, subtle fog and atmospheric effects. Preserve stealth readability and performance.
- Animation: coherent first-person hands/weapons, guard locomotion, turns, search gestures, melee reactions, door interaction, climbing and body carrying. Avoid sliding feet and snapping between states.
- Audio: material footsteps, spatialized NPC voices, doors, weather, cloth, weapon sounds and restrained original music. Use silence intentionally.

### Art direction reference — Bistro-quality medieval realism

The user approved the visual quality of the [Bevy Bistro scene](https://github.com/DGriffin91/bevy_bistro_scene) as a fitting rendering reference. Use its material fidelity, textured geometry, architectural richness, natural surface variation and coherent lighting as the quality benchmark, not its contemporary architecture or assets. Create an original medieval environment. Bistro is a rendering demonstration, not proof that the full game meets its performance budget. Do not copy its assets into the shipped game.

**Setting and architecture.** Proposed reference period: a fictional Central European trading city around 1400–1500, with regional architectural influences rather than an exact reconstruction. Use irregular cobbled streets, half-timbered and plastered houses, slate or clay roofs, heavy oak doors, wrought-iron fittings, stone arches, Gothic windows, enclosed courtyards, wells, cellars and narrow stairs. Design spaces at believable human scale. The mansion should feel wealthy through craftsmanship, finer textiles, carved furniture and room proportions rather than excessive gold or fantasy ornament. Servants' quarters, kitchens, stables and cellars should contrast with the master's rooms. No modern objects or conspicuous steampunk technology.

**Color discipline.** The visual direction deliberately follows the restrained, familiar European conception of the medieval period. Use predominantly muted earth tones, worn fabric and dark natural materials. Reserve richer hues for small accents such as a merchant's finely dyed cloak, a tapestry border, a heraldic banner or a painted chest. Clothing must not resemble bright team uniforms. Historically, natural dyes such as woad and madder could produce vivid colors, including relatively common blue and red; muted clothing is an intentional art-direction choice rather than a claim that medieval people universally lacked colorful clothes. See [Germanisches Nationalmuseum: City & Country](https://alltagimmittelalter.gnm.de/en/city-and-country).

The following illustrative sRGB swatches are starting points for material art review, not fixed lighting or shader parameters:

| Material / accent | Hex | Intended use |
|---|---|---|
| Weathered limestone | `#77736B` | Masonry, arches, floors |
| Lime plaster | `#A19A87` | Worn walls and timber infill |
| Smoked oak | `#4D392C` | Beams, doors, furniture |
| Unbleached linen | `#B0A28A` | Shirts, sacks, household textiles |
| Natural wool | `#6D6256` | Everyday clothing and blankets |
| Moss green | `#555D43` | Vegetation, weathering, restrained fabric |
| Dark iron | `#414548` | Hinges, weapons, armor |
| Woad blue | `#40566A` | Muted clothing and heraldic accents |
| Madder red | `#713C36` | Expensive-looking textiles, tapestry details |
| Aged ochre | `#8A7346` | Small painted or decorative details |
| Candle amber | `#CF9751` | Warm light and flame accents, not surface tint |

As a composition guideline, aim for roughly 80% natural neutrals, 15% subdued secondary colors and no more than 5% rich chromatic accents in a representative scene. This is a proposed visual heuristic, not a mandatory pixel-count test. Avoid pure black materials, blanket brown/gray post-processing, artificial neon, strong bloom and crushed shadow detail. Preserve natural material differences under neutral light; use lighting and weathering to set the mood. Flames and other believable light sources may be luminous, even though the general palette is restrained.

**Lighting as gameplay and art.** Use cool, soft moonlight outdoors and warm candlelight, fireplace light and torches indoors. Light pools should illuminate the actual textured geometry, with believable shadow casting, soft transitions and readable doorways. Provide exposure/gamma calibration and an accessibility brightness option; these must not change the simulation's detection thresholds. Avoid global screen tint or vignette effects that hide hazards or interactable objects. Validate that guard visibility matches the depicted lighting across all quality presets.

**Asset implementation in Bevy.** Author reusable modular architecture, furniture, props and character clothing in Blender; export glTF/GLB with consistent PBR materials, UVs and scale. Produce original tileable stone, plaster, oak, iron, linen, wool and leather textures, plus trim sheets and decals for localized dirt, soot, dampness and wear. Use normal/roughness maps to retain believable surface relief without excessive geometry. Use separate reusable material variants rather than baking arbitrary colors or lighting into textures. Add LODs, shared material instances, compressed textures where supported, and visibility culling. Use baked or precomputed ambient lighting where appropriate, while retaining dynamic lights and gameplay-consistent shadows for relevant sources. Scale shadow resolution, light count, internal resolution and texture quality by hardware profile. Benchmark on representative hardware before claiming embedded compatibility.

**Visual approval gate before bulk asset production.** Build four original, interactive reference spaces: (1) a narrow moonlit cobblestone alley with half-timbered facades; (2) a candlelit mansion hall with carved oak, stone arches and subdued textiles; (3) a servant's kitchen or cellar with rough materials and a guard wearing period-inspired clothing; (4) a daylight courtyard with moving sun and shadows, reviewed at morning, noon and dusk. Capture reproducible in-engine screenshots at a fixed camera and exposure, plus gameplay footage with movement, shadows and a moving guard. Include a neutral-light material test scene to check texture scale, roughness and color. Review against Bistro's material fidelity and the selected medieval style, not against a concept painting alone. Require no missing textures, placeholder primitives, obvious seams, scale mismatches, excessive saturation, unreadable shadows, or frame-pacing regressions. Use the approved spaces as the visual regression baseline for subsequent levels.

### Character art and costume

Create ordinary human proportions and varied heights, ages, faces and builds. Guards employed by wealthier landowners generally have better armor, weapons and clothing than poorer household guards; peasant-like NPCs wear plausible simple medieval clothing. Use subdued colors even for richer outfits, with restrained accents. Garments, equipment and appearance must be visibly represented on the character, including in the shop mirror.

### Included character and atmosphere concept images

The following four generated concept images are bundled with this document. They are art-direction references, **not actual Bevy screenshots, finished game assets, or evidence of achieved rendering performance**. Reproduce the visual intent with original optimized 3D assets, not by using the images as static gameplay scenery. Their cinematic detail is aspirational; the playable target remains the textured 2000s-inspired look with modern lighting.

**Guard lineup — wealth, age, height and equipment variation**  
![Guard lineup showing a peasant watchman, young guard, older guard, professional guard and wealthy landlord](concept-art/01-guard-lineup.png)

**First-person manor corridor — stealth readability and patrols**  
![First-person view from cover into a candlelit manor corridor with two different guards](concept-art/02-manor-corridor.png)

**Wealthy landlord — restrained status accents and interior craftsmanship**  
![Wealthy landlord at his desk with a professional guard](concept-art/03-landlord-study.png)

**Gatehouse — ordinary workers and guards in outdoor night lighting**  
![Moonlit service courtyard and gatehouse with varied guards and workers](concept-art/04-gatehouse.png)

All four references depict night/interior lighting; they do not establish the daylight benchmark. Create a separate in-engine daytime courtyard reference with moving shadows before approving the lighting system. The images are original AI-generated concept references from the design discussion. Their specific armor silhouettes and details are illustrative, not strict historical reconstruction requirements.

### Original asset pipeline

Create original textures, meshes, rigs, props, levels, UI, audio and story content. Blender and reproducible procedural scripts are recommended authoring tools; the shipped game runtime remains Rust. Use glTF/GLB where suitable, compressed textures where supported, consistent naming, units, collision metadata, LODs, material conventions and import validation.

Generate initial textures procedurally and/or through an approved art workflow, then manually or programmatically check tiling, scale, seams, contrast, normal maps and consistency. Do not treat texture generation as a substitute for coherent art direction. Maintain a source/provenance and license manifest for every asset. No ripped game assets, copyrighted soundtracks or unlicensed downloads. Use original visual reference scenes and maintain before/after screenshots for review.

Asset validation should reject missing textures, broken materials, invalid geometry, incorrect collision metadata, oversized resources and missing provenance. Keep source and export formats reproducible. For every release, inspect screenshots of indoor candlelight, outdoor architecture, characters and gameplay HUD, not just compile logs.

## 14. Technology research and engine selection

Research snapshot: 2026-12-09. This is an engineering recommendation, not a benchmark result. Verify released patch versions, MSRV, licenses, dependency compatibility and platform support at implementation time.

| Option | Strengths for this game | Trade-offs | Decision |
|---|---|---|---|
| Bevy | Native Rust, ECS, modular systems, 3D PBR, glTF, lighting, shadows, animation, programmable assets and profiling integration | Less integrated level-authoring workflow; pre-1.0 API changes and third-party compatibility risks | Preferred baseline |
| Fyrox | Native Rust; stable 1.0 release; integrated scene editor, PBR, animation, physics, audio and navigation | More integrated architecture, different composition/testing workflow; validate automation and headless simulation | Native-Rust fallback |
| Godot 4 with gdext | Mature editor, rendering, navigation and physics, Rust game logic via GDExtension | Engine itself is not Rust; FFI and binding lifecycle add complexity | Consider only if native-Rust preference is relaxed |
| Raw wgpu or custom renderer | Full low-level control | Requires rebuilding rendering, assets, editor, physics integration and other commodity systems | Reject as default |

### Selected baseline: Bevy

Treat Bevy 0.20 as the historical researched release family, not a version constraint. At project initialization and during controlled maintenance, select the newest stable release compatible with the validated engine/plugin stack; record exact resolved versions and exceptions (section 22.16). Bevy 0.20 was announced on 2026-10-08. Start with conventional PBR rendering rather than requiring expensive experimental ray-traced lighting. Avian 3D 0.8 was the investigated physics integration for Bevy 0.20; revalidate against the selected Bevy release. Rerecast / bevy_rerecast 0.6 is a candidate for navigation mesh generation; evaluate Vleue Navigator or a suitable Rust pathfinding implementation for queries and explicitly test stacked floors, bridges, doors and off-mesh traversal. Do not assume that mesh generation alone provides complete multi-agent navigation. Validate the chosen pathfinding integration, collision behavior and dependency graph in a working prototype.

| Concern | Proposed technology |
|---|---|
| Game runtime | Stable Rust, Cargo workspace, Bevy |
| Rendering and animation | Bevy 3D PBR, standard shadows, glTF/GLB, custom shaders only where justified |
| Physics | Avian 3D; capsule controller with sweeps and explicit movement states |
| Navigation | Rerecast candidate plus validated path queries, traversal graph and dynamic obstacle handling |
| AI decisions | Game-specific Rust modules with testable state and events |
| Audio | Bevy audio baseline; investigate spatial sound and occlusion integration; evaluate alternatives only if needed |
| Asset authoring | Blender, original procedural textures, deterministic import/export tools |
| Data | serde-compatible versioned data files; select formats after validation |
| Tests | cargo test, headless ECS simulation, scripted input and graphical E2E scenarios |
| Profiling | Bevy tracing, Tracy, CPU/GPU capture tools where supported |
| Release packaging | Native desktop binaries, bundled assets and license notices |

Default to a code-first level pipeline with declarative level metadata, Blender-authored scenes and a development-only inspector. Build additional authoring tools only when required by demonstrated workflow bottlenecks. Avoid building a general-purpose editor before making the first playable mission.

### Technical selection gate

Before committing to full production, create a small but polished representative tutorial room and adjacent exterior with actual assets, several dynamic lights, a stairway, a door, a guard, climbing, a bow and a save/load round trip. Show that:

- The same workspace compiles and tests reproducibly on the selected desktop platforms.
- Physics, player movement and navigation cooperate on stairs, walls and stacked floors.
- Guard perception follows the same light and sound rules as the player sees and hears.
- The scene has the required visual quality and profiling instrumentation.
- Headless tests and deterministic scripted play are practical.
- The asset authoring/import pipeline is reproducible and manageable.

Record results in an architecture decision record (ADR), including benchmark captures, limitations, alternatives and reasoning. If Bevy fails the gate for a fundamental reason, evaluate Fyrox using the same scenario; do not switch merely because implementation takes effort. No performance or integration results are claimed in this vision.

### Primary sources

- Bevy official engine overview: <https://bevy.org/>
- Bevy 0.20 release: <https://bevy.org/news/bevy-0-20/>
- Bevy profiling guide: <https://github.com/bevyengine/bevy/blob/main/docs/profiling.md>
- Avian physics and compatibility table: <https://github.com/avianphysics/avian>
- Rerecast and Bevy integration: <https://github.com/janhohenheim/rerecast> and <https://docs.rs/crate/rerecast/1.0.0>
- Vleue Navigator: <https://github.com/vleue/vleue_navigator>
- Fyrox engine features: <https://fyrox.rs/features.html>
- Fyrox 1.0 release: <https://fyrox.rs/blog/post/fyrox-game-engine-1-0-0/>
- Godot Rust bindings: <https://godot-rust.github.io/>

## 15. Architecture and engine layer

Build reusable game infrastructure on the selected engine; do not reimplement commodity graphics, windowing, physics or audio without evidence of a real limitation. Keep engine-independent domain logic free of graphics dependencies where practical. Proposed workspace (refine after the spike):

```text
Cargo.toml
Cargo.lock
rust-toolchain.toml
crates/
  game_app/          # Composition, plugins, runtime entry point
  game_core/         # IDs, events, rules, fixed-tick model
  game_character/    # Movement, interaction, combat and carrying
  game_stealth/      # Illumination and acoustic perception rules
  game_ai/           # Memory, decisions, navigation adapters
  game_inventory/    # Items, loot, health and injuries
  game_missions/     # Objectives, progress and briefing data
  game_world/        # Level loading, doors, lights, environment
  game_ui/           # Menus, HUD, map and accessibility
  game_persistence/ # Versioned save and restore
  game_tools/       # Asset validation, level checks, debug tools
assets/
  source/            # Original editable assets and generation recipes
  runtime/           # Validated exports
  provenance/        # Asset licenses and sources
levels/
  tutorial/
  mansion/
tests/
  scenarios/
  fixtures/
  golden/
benches/
docs/
  adr/
  architecture/
  gameplay/
  profiling/
```

Use fewer crates if separate packages offer no practical benefit. Domain events and clear interfaces should enforce boundaries rather than forcing premature abstractions. Use fixed-step simulation, interpolation for visual motion, stable entity identifiers, reproducible RNG seeds, structured tracing and consistent units. Ensure a single authoritative mission state; avoid duplicating gameplay truth in UI components. Provide typed content schemas, stable item/mission IDs and validation of references before loading.

### Persistence and replay

Confirmed save model: unrestricted manual saving and loading at any moment of gameplay, including combat, pursuit and interactions. No compulsory checkpoint system and no danger-based restrictions. Multiple save slots and quicksave/quickload are proposed defaults (F5/F9). Optional autosave may supplement but never replace manual saves. Use versioned saves, migration policy, atomic replacement, validation and graceful handling of corrupt files. Store player position and state, inventory, objective status, explored map, NPC state and memory, doors, lights, evidence and relevant RNG state. Never serialize raw engine entity IDs as permanent identifiers. Test save/load equivalence and migration. Development replay should reproduce scripted actions and log simulation events; identical GPU output or perfect bitwise determinism across machines is not required.

## 16. Performance and profiling

Proposed initial release target: stable 60 FPS at 1920×1080 on a representative mid-range desktop PC, with an optional 120 FPS target for stronger systems. Hardware is not yet specified; select and publish an actual benchmark machine before claiming this target is met. Desktop PC is the initial target; Windows and Linux are proposed primary platforms. Embedded ARM/Yocto support is explicitly deferred; do not let embedded constraints drive the initial renderer. macOS remains optional.

- At 60 FPS the frame budget is 16.67 ms. Measure CPU/GPU separately and report median, p95 and p99 frame times, 1% lows, memory, load times and NPC update costs; average FPS alone is insufficient.
- Establish an initial gate of p95 frame time <= 16.67 ms and p99 <= 25 ms on the designated baseline scene/hardware, excluding documented startup/loading. Refine with real playtests and report actual measurements.
- Profile release builds with fixed scenario seeds, stable quality settings, warm-up and repeated captures. Keep raw traces and benchmark metadata; compare like-for-like.
- Test empty rooms, crowded areas, many candles, combat, body physics, simultaneous guard searches and rapid traversal. Use realistic worst-case content from shipped levels.
- Use frustum/occlusion culling where supported, instancing, material reuse, LOD, light/shadow budgets, texture compression, appropriate draw distances, efficient collision shapes and bounded AI updates. Tune based on captures, not speculative optimization.
- Keep a measurable CPU/GPU budget per subsystem and a regression threshold. Do not silently lower visual quality to meet a number; document quality modes and compare each fairly.
- Detect memory growth, frame pacing spikes, shader compilation stalls and asset streaming stalls. Profile on target machines, not only on a developer workstation.

## 17. Quality engineering and test strategy

Follow test-driven development for game rules and behavior. Use explicit acceptance criteria and maintain requirements-to-tests traceability. The objective is high confidence and meaningful coverage, not maximizing a vanity metric.

| Test layer | Examples |
|---|---|
| Unit | Health and damage rules, partial food healing, inventory bounds, suspicion accumulation/decay, hearing falloff, mission predicates, save schema |
| Integration | Doors affecting sound and navigation, lights affecting perception, projectile collision, incapacitation/carrying, map reveal, save/load restoration |
| Simulation | Seeded patrol, investigation, search, coordination and pursuit scenarios; inaccessible targets, stale clues, conflicting events, crowded routes |
| End-to-end | Launch game, complete tutorial, finish mansion via multiple routes, no-harm completion, detection and escape, reload and complete mission |
| Visual | Reference screenshots of lighting, textures, character presentation and menus with tolerances appropriate to GPU/platform |
| Performance | Repeatable CPU/GPU traces, frame-time and memory gates, large-scene AI and pathfinding benchmarks |
| Content | Level connectivity, valid spawn/exit points, reachable mandatory objectives, material imports, missing assets, licenses and map consistency |

- Prefer pure domain tests for broad edge coverage; run fixed-step ECS tests without real-time sleeps. Use actual production gameplay code in headless and graphical scenarios; do not introduce a separate toy simulation just to pass tests.
- Exercise invalid interactions, collision edges, changing input bindings, missing assets, resource exhaustion and corrupted saves. Use property tests for invariants and mutation testing where practical for critical domain logic.
- Measure line and branch coverage where the tooling supports them. Report unreachable platform-specific paths and justified exclusions; no blanket numerical target was specified by the user for this game. Propose a strict target for core rules in the implementation plan and enforce regression gates.
- Separate deterministic functional tests from platform-dependent visual captures. Use tolerances and document nondeterministic limitations rather than introducing brittle exact screenshot tests.
- Run formatting, Clippy, build, tests, asset validation, dependency/license/security checks and packaging checks in CI. Pin the toolchain and dependencies reproducibly and update them deliberately with regression tests.
- Require manual playtest reports for level quality, input feel, guard believability, audio, atmosphere and accessibility. Passing automation is necessary but not sufficient.

## 18. Agentic software engineering execution

Use the existing Agentic Software Engineering Framework to orchestrate implementation. This document is the source of product intent; follow the actual repository's agent instructions, engineering policies, and development workflow after inspecting them. Do not invent framework-specific command names or assume an existing codebase structure.

The user intends to provide a substantial agent budget. Prioritize quality and sustained iteration over a quick prototype, while monitoring actual resource limits and avoiding waste. Divide work into independently verifiable slices with clear contracts, tests and integration points. Suggested workstreams: gameplay architecture, movement/physics, stealth/AI, combat/inventory, graphics/art, level design, audio/UI, persistence, testing and performance. Coordinate shared APIs and asset formats centrally. Delegate only compatible work in parallel; merge continuously and resolve conflicts deliberately.

For each iteration:

1. Inspect the current repository, instructions, dependencies and baseline tests. Identify the correct integration branch and respect the repository's actual workflow.
2. Translate the next slice into a testable specification and acceptance criteria.
3. Implement tests and minimal production changes, integrate with existing systems, and add original assets where required.
4. Run relevant tests, full regression checks, graphical review and profiling; fix failures and document material limitations.
5. Commit coherent changes with meaningful conventional commit messages where repository policy permits. Update architecture documentation, controls, asset provenance and changelog.
6. Review the integrated playable build rather than relying on isolated agent claims. Advance only when the milestone criteria are satisfied or a documented exception is approved.

Never describe a feature as complete merely because scaffolding compiles. Do not leave fake implementations, ignored failing tests or critical TODOs in a release. If a dependency or design is unsuitable, investigate an alternative and preserve behavior. Maintain a working baseline throughout development.

## 19. Roadmap and release gates

| Milestone | Deliverable and gate |
|---|---|
| M0 — Technical validation (tutorial-oriented) | Workspace, native Rust engine spike, original materials, input, collision, guard navigation, tracing and CI; record engine ADR |
| M1 — First playable tutorial slice | Reliable first-person movement, climbing, inventory, bow pickup and firing at straw targets, camera, controller and asset pipeline; automated scenarios |
| M2 — Stealth foundation | Light and acoustic simulation, guard sensing, memory, navigation and search with debug overlays and reproducible tests |
| M3 — Equipment and consequences | Bow, arrows, sword, blackjack, rope, carrying, health/injuries, food, loot and evidence |
| M4 — Playable tutorial (first complete milestone) | Complete instruction sequence, UI, briefing, map, save/load and mission progression |
| M5 — Mansion vertical slice | Entire mansion mission, multiple approaches, complete objectives, non-lethal and no-knockout routes, original art/audio, coherent NPC behavior |
| M6 — Quality release | Final content dressing, accessibility, balancing, full E2E suite, profiling and regression reports, native packages and documentation |
| M7 — Campaign expansion | Further sequential original missions and optional persistent hub, only after core loop proves enjoyable and scope is agreed |

Milestones are dependency-aware, not time estimates. Implement features incrementally as vertical slices, with a runnable game as soon as practical. The initial release is not done until M6 passes. Later campaign expansion should build on validated systems, not delay the first polished deliverable.

## 20. Decision management

The numbered requirements in section 22 consolidate the owner's decisions through 2026-12-10. Confirmed requirements are binding; proposed defaults are revisable, and open or deferred items are not acceptance gates. Where earlier design discussion conflicts, the later explicit owner decision wins. See section 23 for the remaining decision register.

## 21. Definition of done

The first release must be a standalone, polished 3D game in which the player can launch directly into the tutorial on first start, complete it, read the mansion briefing, equip tools, enter the mansion through alternative routes, use stealth and combat systems, collect loot, explore a persistent map, escape, and receive a meaningful result. Verify the proposed no-kill and no-knockout routes if adopted; neither is mandatory for the player. Original textured environments, coherent lighting, spatial sound, animation and responsive controls are mandatory, not future placeholders.

Supply the executable and assets, reproducible Rust source/build instructions, controls, architecture documentation, asset provenance, automated test results, benchmark and profiling reports, known limitations and release notes. Actual validation results must substantiate release claims. A compelling playable experience is the ultimate acceptance criterion, alongside functional correctness and performance.

---

## 22. Software and game requirements specification (SRS)

**Normative baseline:** Owner conversation through 2026-12-10; earlier vision retained as explanatory design context. All IDs are stable.

**Status:** C = confirmed owner requirement; P = proposed implementation/default (not an owner commitment); O = open; D = deferred. Only C requirements are binding product scope. P items can be implemented as reversible defaults if they do not contradict C. A test listed for P is a candidate, not a release gate until adopted. C requirements can have proposed quantitative thresholds; label those thresholds separately.

**Verification:** T = automated unit/integration test; E = executable end-to-end scenario; V = visual/audio inspection or playtest; B = benchmark; I = inspection of build, source, documentation or provenance. Require actual recorded evidence, not checkboxes alone.

### 22.1 Product and campaign

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| PRD-001 | C | Original single-player, first-person, real-time 3D stealth game in Rust, inspired by the early-2000s Thief games without copying protected content. | E/I: launch and play a native Rust build; inspect original content. |
| PRD-002 | C | Grounded medieval European-inspired setting; no magic, undead or supernatural mechanics. | I/V: content audit and representative playthrough. |
| PRD-003 | C | Fixed linear narrative mission order, no branching plot or open-city requirement. | E: tutorial then mission 1 then next configured mission in fixed order, while the setting "Free choice of jobs" is off. Owner decision 2026-12-12 (WISH-036): the setting is on by default, so every mission can be started from the job board; the order rule stays in the code behind it and is tested both ways. |
| PRD-004 | C | Mission briefing tells the player the story, goal and target before each substantive mission. | E/V: briefing and objectives display and agree with mission state. |
| PRD-005 | C | Within each mission, allow exploration and alternative routes; stealing and escape are the main activities. | E: mansion completed via different routes. |
| PRD-006 | C | Mission loot earns money usable between missions to buy better equipment. | E/T: credited loot funds purchases; balances correct and persist. |
| PRD-007 | C | No morality system and no reward or penalty for killing, sparing or incapacitating NPCs. | T/E: same loot/objectives, different kill counts, identical rewards/progression. |
| PRD-008 | C | Consequences of actions arise from simulation, not moral judgment. | E: guards discover observable evidence and react appropriately. |
| PRD-009 | P | Working title The Quiet Hand; final title, characters and story remain unapproved. | I: decision register and originality checks. |
| PRD-010 | P | Optional neutral mission statistics, with no morality ranking or effect on rewards. | T/V: statistics do not alter rewards. |

### 22.2 First playable milestone: tutorial

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| TUT-001 | C | Fresh first launch enters the tutorial directly without mandatory menu or long introduction. | E: clean profile launches into playable tutorial. |
| TUT-002 | C | Prioritize a functioning tutorial before production of the mansion mission. | I: roadmap gate; tutorial build accepted before mansion production. |
| TUT-003 | C | Teach movement, running, crouching, jumping, climbing and interaction by doing. | E: all training steps can be completed with actual production mechanics. |
| TUT-004 | C | Player collects the bow into inventory, selects it using a number key, draws, aims and fires at straw targets. | E: pickup, selection, draw/release, target collision and success feedback. |
| TUT-005 | C | Teach bow tension audio and fatigue when holding the bow drawn. | E/V: audible draw and measurable aim/stamina effect in practice. |
| TUT-006 | C | Tutorial has voiced guidance; dialogue audio is part of the asset pipeline. | V/I: voice plays, subtitle and provenance present. |
| TUT-007 | P | Teach sword and blackjack, carrying, light and sound, loot and escape in safe controlled practice. | E: no compulsory lethal attack; steps have success and retry paths. |
| TUT-008 | P | Allow replay and skipping after first completion; context hints reflect actual bindings. | E: replay, remap and resume. |

### 22.3 Controls and movement

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| CTRL-001 | C | Support WASD and arrow keys for movement and mouse look/aim on PC. | E: both movement sets and mouse aim work in native build. |
| CTRL-002 | C | Provide attack action and direct numbered weapon selection. | E: equipped items respond to action and numbers; unowned slot is handled. |
| CTRL-003 | C | Provide switchable touchscreen controls for movement, aiming, attack and core actions. | E/V: multitouch move/look/attack, switch input mode without stuck state. |
| CTRL-004 | C | Walk, run, crouch, jump, climb and mantle suitable terrain and obstacles. | E: tutorial traversal course, valid and invalid surfaces. |
| CTRL-005 | C | Support climbing with throwable rope at compatible game-world anchors. | E: attach, climb, dismount; invalid anchor handled. |
| CTRL-006 | C | Running, jumping and landing may produce more sound than sneaking. | T/E: identical environment produces appropriate relative stimulus. |
| CTRL-007 | C | Carry and relocate unconscious NPCs. | E: pickup, transport, place; collision and state persist. |
| CTRL-008 | P | Use shared action mapping, full rebinding, sensitivity and FOV settings, hold/toggle options. | E/V: equivalent actions from touch and keyboard; bindings save. |
| CTRL-009 | P | Collision, stairs, slopes, head clearance and frame-rate independent movement are regression tested. | T/E: no penetration, stuck movement or invalid standing. |

### 22.4 Weapons and combat

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| WPN-001 | C | Blackjack supports non-lethal incapacitation, distinct from death. | E/T: valid takedown produces unconscious state, not death. |
| WPN-002 | C | Bow supports ordinary, fire, poison, blunt and water arrows with distinct game behavior. | E: each ammo type selectable, consumed and has its own intended effect. |
| WPN-003 | C | Ordinary arrows may injure or kill and leave visible blood evidence when lethal. | E: lethal hit, persistent blood and AI discovery. |
| WPN-004 | C | Poison arrow has delayed fictional effect; NPC can react or flee before incapacitation. | T/E: delay and state transitions tested without real toxin modeling. |
| WPN-005 | C | Blunt arrows can incapacitate or distract with comparatively low noise, subject to impact and balance. | E: nonlethal outcome and audible stimulus validated. |
| WPN-006 | C | Fire arrows have plausible non-magical game effects. | E/V: defined combustible game objects react; no magical blast. |
| WPN-007 | C | Water arrows extinguish supported flames. | E: target flame goes out and gameplay illumination changes. |
| WPN-008 | C | Bow draws while held, releases to fire, has draw sound and fatigue after several seconds. | T/E/V: held duration affects stamina/aim; release and sound align. |
| WPN-009 | C | Sword is usable in real-time melee. | E: sword equipped, attack connects and reacts to defense/armor. |
| WPN-010 | C | Combat is highly lethal for both player and NPCs; normally one or two meaningful hits cause incapacitation/death, not long hit exchanges. | T/E/V: representative unarmored hits satisfy intended lethality; armor exception tested. |
| WPN-011 | P | Defense, cancellation, arrow trajectories, finite ammo and readable recovery animations. | T/E/V: projectile, cancel and defense scenarios; tune values. |

### 22.5 Health and injuries

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| HLT-001 | C | Injuries materially affect gameplay; no large sponge-like health pool. | T/E: serious wounds impair relevant actions and create immediate danger. |
| HLT-002 | C | Food found inside missions heals only partially. | T/E: healing cannot exceed defined limits or erase serious injury automatically. |
| HLT-003 | C | Every new mission starts with full health; no injury persistence or paid healing between missions. | T/E: complete injured then begin next at full health; no charge. |
| HLT-004 | C | Death ends the current attempt and player can restore a manual save. | E: death, load and resume. |
| HLT-005 | P | Model injury effects on movement, climbing, stamina or aim; exact states and numbers require balancing. | T/V: injury-specific effects are comprehensible. |

### 22.6 NPC behavior and stealth

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| AI-001 | C | Guards detect the player through plausible vision, sound, illumination and movement. | T/E: visible/noisy stimuli cause responses; occlusion and quietness reduce them. |
| AI-002 | C | Small nearby noise produces local suspicion and investigation, not automatic full alarm. | E: one nearby guard investigates; remote uninformed guards remain routine. |
| AI-003 | C | Suspicion can decay and guards can return to routine after unsuccessful investigation. | T/E: confidence decays, search ends and routines resume. |
| AI-004 | C | Confirmed danger or shouting can escalate to nearby guards, in stages, not globally. | E: call within modeled range alerts neighbors; isolated guard stays unaware. |
| AI-005 | C | Detection is recoverable; breaking sight and hiding can end pursuit. | E: spotted player escapes and later completes mission. |
| AI-006 | C | Guards react to observable evidence including bodies, blood, broken windows and unusual sounds. | E: evidence seen/heard triggers local behavior; hidden evidence does not. |
| AI-007 | C | NPCs have human-like differences in age, height and appearance; guard armor relates to employer wealth. | V/I: inspect diverse NPC lineup and clothing data. |
| AI-008 | P | Guard patrol, memory, local communications, pathfinding, searches, pursuit and civilian flight/help behavior use testable state machines or equivalent. | T/E: multi-agent scenarios and stale-clue tests. |
| AI-009 | P | NPC ambient conversations, situational comments and search dialogue are candidates; exact coverage is open. | V: representative dialogue scenario if adopted. |
| AI-010 | P | AI debug overlays for perception, path, confidence and memory plus event traces. | I/E: reproduce guard decisions using debug data. |

### 22.7 Environment, physics and interaction

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| ENV-001 | C | Move furniture, shelves, crates or ladders to create plausible climbing routes, potentially one-way passages. | E: move object, climb using changed geometry, verify collision and route. |
| ENV-002 | C | Break windows quickly and noisily; alternatively remove supported windows carefully over a longer period with less noise. | E: both fictional interactions change passage state and emit distinct sound/time effects. |
| ENV-003 | C | Broken or removed windows permit climbing through where geometry supports it. | E: collision changes and player can pass; state saved. |
| ENV-004 | C | Extinguish candles, torches and supported fireplaces; lighting and stealth respond. | E: flame state, rendered lighting and guard detection change coherently. |
| ENV-005 | C | Provide doors, cupboards/drawers and collectible objects as meaningful environment interactions. | E: open/close and collect contents; persist state. |
| ENV-006 | P | Throwable distraction objects, persistent movable geometry and AI path updates are integrated using common interaction/sound systems. | E: noise draws nearby guard; blocked route causes replan. |
| ENV-007 | C | Lockpicking is interactive player action, not a passive timer; use an abstract in-world mechanical puzzle when implemented. | E/V: player completes puzzle; game continues during it. See open scope LCK. |
| ENV-008 | D | Detailed lock puzzle design and implementation can follow initial tutorial foundations. | I: do not block first movement/bow slice on this. |

### 22.8 Lighting and time of day

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| LGT-001 | C | Static weather per mission in initial scope; no dynamic weather simulation requirement. | I/E: weather remains configured during mission. |
| LGT-002 | C | Configurable time of day, with sun and moon moving and shadows changing. | E/V: time advances, sun/moon direction changes and shadows follow. |
| LGT-003 | C | Support daylight and night environments, including shadowed areas in sunshine. | V/E: daytime shadow and night test scenes both permit illumination-based stealth. |
| LGT-004 | C | Direct and indirect illumination from sun, moon, candles and fireplaces affect visibility. | T/E: dark and lit configurations cause corresponding detection changes. |
| LGT-005 | C | Extinguished sources cease contributing relevant light, including indirect approximations. | E: switch source off and compare rendering and gameplay exposure. |
| LGT-006 | P | Use a CPU-testable gameplay light field with occlusion and local contribution estimates; validate against rendered scene rather than requiring exact ray tracing. | T/V/B: paired rendered and gameplay exposure tests plus profiling. |
| LGT-007 | P | Time speed and initial mission lighting are authored parameters. | E: configuration and save/load time round trip. |
| LGT-008 | D | Dynamic rain, fog and thunderstorms as simulation features. | I: excluded from initial acceptance. |

### 22.9 Equipment, shop and skills

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| ECO-001 | C | Loot-derived money buys better weapons/equipment between missions. | E: buy item and start next mission equipped; insufficient funds handled. |
| ECO-002 | C | Include skill tree progression, e.g. higher/farther jumps and better bow aiming/holding. | T/E: acquired skill measurably alters intended ability. |
| ECO-003 | C | Clothing options trade protection against stealth, including visibility/color; plain dark clothing and face darkening are options. | E/V: compare equipped outfits, armor effect and visibility under same conditions. |
| ECO-004 | C | Between missions an interactive shop includes a mirror showing the actual character and equipped clothing/weapons. | E/V: equip item; mirror updates matching character appearance. |
| ECO-005 | P | Heavier equipment may increase movement noise or reduce agility; validate balance. | T/E: equivalent actions under different equipment. |
| ECO-006 | P | Shop and skill-tree economy, upgrade prices and progression currency require tuning; no kill rewards. | T/I: purchases and progression independent of kill statistics. |

### 22.10 User interface, map and save/load

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| UI-001 | C | Player map records explored areas; unexplored areas are distinguishable. | E: visit room, reveal map, save/load and check reveal state. |
| UI-002 | C | FPS counter appears in upper-left during gameplay by default. | E/V: counter displayed and uses measured frame timing. |
| UI-003 | C | Player can save and load at any point during a mission, including active combat or pursuit. | E: save during combat, reload, restore consistent world state; no danger restriction. |
| UI-004 | C | No compulsory checkpoint-only or arcade save system. | E/I: manual save remains available in gameplay regardless of checkpoint. |
| UI-005 | C | Restore relevant mission state, not only player position, including NPCs, items, injuries, objects, lights and time. | E/T: world-state comparison before and after save/load, including evidence and AI memory. |
| UI-006 | P | Multiple slots, F5 quicksave and F9 quickload, versioning and atomic writes. | E/T: independent slots and corrupt-save handling; migration policy. |
| UI-007 | P | Minimal HUD, visibility indicator, inventory, objectives, captions, accessibility and optional FPS hide setting. | E/V: readability and settings round trip. |
| UI-008 | P | Separate map floors, show rough briefing map if authored, avoid revealing live guard positions. | E: multilevel reveal and no unintended information. |

### 22.11 Visual quality and original assets

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| ART-001 | C | Use Bevy Bistro as a visual quality reference; original medieval architecture, not the Bistro scene itself. | V/I: reference comparison and original asset inventory. |
| ART-002 | C | Realistic textured 3D surfaces and early-2000s PC-game atmosphere with smooth modern presentation; no untextured placeholder look. | V: representative gameplay captures reviewed against reference. |
| ART-003 | C | Muted, natural colors and restrained accents; no bright cartoon/funky palette. | V: representative scene and NPC review. |
| ART-004 | C | Original medieval clothing, human proportions, age and height variation, and wealth-dependent armor. | V/I: character lineup and source asset data. |
| ART-005 | C | Visible physical lighting, shadows, candles and moon/sun; avoid darkness that makes basic gameplay unreadable. | V/E: day/night and interior reference scenes. |
| ART-006 | C | Create original graphics, textures, models, sounds, voices and other required game assets; document generation and origin. | I: inventory links every distributed asset to source/provenance. |
| ART-007 | P | Late-medieval Central Europe circa 1400–1500, natural PBR materials and modular Blender/glTF assets. | V/I: period references and coherent material/architecture review. |
| ART-008 | P | Three reference scenes and varied NPC lineup provide visual approval targets. | V: compare in-engine captures; concept art alone does not pass. |

### 22.12 Audio and asset provenance

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| AUD-001 | C | Voiced dialogue is required, beginning with tutorial guidance. | V: audible voiced tutorial, contextual playback. |
| AUD-002 | C | Generate or author audio alongside graphics; include weapon sounds, movement and environmental feedback needed by gameplay. | V/E: audible context for bow draw, footsteps, collisions and alerts. |
| AUD-003 | C | Document how assets were generated and where they originate; maintain evidence and traceability. | I: per-asset provenance manifest complete. |
| AUD-004 | C | Publish generation scripts and documentation enabling others to understand/rebuild assets where possible. | I: clean checkout reproduces representative assets or records non-reproducibility and source files. |
| AUD-005 | C | Public release under free licensing so others can build and play the game. | I/E: published source/build instructions and license/redistribution audit. |
| AUD-006 | P | Pre-generate dialogue with vetted TTS (Kokoro candidate), ship audio, no runtime AI requirement. | I/E: verify model/voice/output terms and offline playback. |
| AUD-007 | P | Record prompts, seeds when available, model versions, tool versions, sources, hashes, transformations, license and attribution. | I/T: schema validation and missing metadata fails CI. |
| AUD-008 | P | GPLv3 code and CC BY-SA 4.0 copyrightable original art are candidates only; final licenses unselected. | I: approved licensing ADR and dependency compatibility before release. |

### 22.13 Technology and platform

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| TEC-001 | C | Native Rust game implementation is mandatory; use an appropriate 3D framework. Bevy is the preferred working baseline, subject to the existing technical gate. | I/E: Cargo build and engine integration prototype; ADR before production. |
| TEC-002 | C | Desktop PC gameplay is the initial priority; embedded ARM is not an initial acceptance target. | I: milestones and performance targets focus on desktop. |
| TEC-003 | C | Provide a playable game, not just engine infrastructure or static screenshots. | E/V: actual integrated tutorial and later mansion completion. |
| TEC-004 | P | Bevy, compatible Avian and navigation candidates as documented in section 14; verify versions before pinning. | I/E: dependency compatibility and representative prototype. |
| TEC-005 | P | Windows and Linux desktop packages; actual platform matrix to validate. | E: native clean-system smoke tests on adopted platforms. |
| TEC-006 | P | Modular reusable game-specific engine layer, fixed-step rules and data-driven content. | I/T: architecture review and headless simulation tests. |
| TEC-007 | D | ARM/Yocto and i.MX embedded deployment, GLES fallback, cross-toolchain and board benchmarking. | I: explicitly outside initial release criteria. |

### 22.14 Performance and quality

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| PERF-001 | C | Smooth responsive gameplay; profile actual builds and improve bottlenecks. | B/V: collect CPU/GPU frame traces on representative scenes and playtest. |
| PERF-002 | C | Automated unit and end-to-end tests, with integration coverage of systems. | I/E/T: CI reports include actual gameplay scenarios. |
| PERF-003 | C | Agentic engineering must produce a complete working game with sustained quality and polish. | I/E/V: integrated review, not isolated agent completion claims. |
| PERF-004 | P | Provisional 60 FPS at 1080p on reference desktop, with hardware and thresholds documented before gating. | B: p95/p99, average FPS, memory and scene settings recorded. |
| PERF-005 | C | Mandatory automated formatting, linting, regression and build quality gates; use the detailed engineering policy in section 22.16 for dependency/security/license and asset validation. | I/T: CI runs on clean checkout and catches invalid fixture. |
| PERF-006 | P | Trace requirements to tests and milestone evidence; maintain ADRs and stable IDs. | I: coverage map contains no orphan mandatory requirements. |
| PERF-007 | P | Profile AI query budgets, lighting/shadows, physics, save latency and asset streaming. | B: repeatable traces and no unexplained regression. |

### 22.15 First mansion mission

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| MSN-001 | C | First actual mission after tutorial is a wealthy person's mansion robbery. | E: tutorial completion unlocks mansion briefing and playable mission. |
| MSN-002 | C | Approach mansion from outside and find entry, including plausible vertical paths using walls/trees. | E/V: exterior and at least one viable vertical route. |
| MSN-003 | C | Collect valuables and objective items; escape to finish the mission. | E: full mission flow and reward credit. |
| MSN-004 | P | At least three substantially different handcrafted routes; include no-kill and no-knockout solutions. | E: scripted and human playtests for each intended route. |
| MSN-005 | P | Multi-floor mansion, garden, servant areas, study, cellar and coherent lighting/guard schedules. | V/E: level connectivity and objective reachability checked. |
| MSN-006 | P | Exact mansion layout, item placement, plot and later mission count remain open until tutorial gate passes. | I: design decisions captured separately from confirmed requirements. |

### 22.16 Rust technology, engineering and maintainability requirements

**Owner decision:** Rust is the definitive language for the game and its game-specific runtime. Use modern stable tooling and actively maintained dependencies, idiomatic language practices and automated quality tooling from the beginning. Do not treat these as optional polish or postpone them until release. Bevy remains the preferred engine pending the existing technical validation gate. The exact tooling configuration and thresholds below are engineering defaults proposed to operationalize the confirmed requirements; they may be refined without weakening the quality objective.

| ID | Status | Requirement | Verification / acceptance |
|---|---|---|---|
| ENG-001 | C | Implement all first-party game/runtime logic in idiomatic Rust; no substitution with another runtime language. External asset authoring tools and documented build-time scripts may use their appropriate languages. | I/E: review workspace sources, boundaries and native executable. |
| ENG-002 | C | Use the latest suitable stable Rust compiler and current stable Rust edition; prefer modern language features where they improve clarity and correctness. | I: compare selected toolchain and edition with upstream stable releases; document temporary blockers. |
| ENG-003 | C | Select the newest maintained, stable, mutually compatible releases of direct dependencies; do not rely on outdated tutorials or stale version suggestions. | I/T: record upstream releases, compatibility constraints, license, rationale and successful integration tests. |
| ENG-004 | C | Maintain modern dependencies throughout development without destabilizing the game; review updates regularly, test migrations and retain the working baseline. | I/T/E: update report, reviewed lockfile diff, complete applicable CI and gameplay regression evidence. |
| ENG-005 | C | Follow idiomatic Rust practices, automated formatting and linting; enforce checks for first-party code across the workspace from the first milestone. | I/T: formatting and lint jobs run and reject violations. |
| ENG-006 | C | Establish automated build, test and quality gates before adding substantial gameplay; no release on failing required checks. | I/E: clean checkout CI produces runnable build and test evidence. |
| ENG-007 | P | Use Cargo workspace, Rust 2024 edition or newer stable edition, version-pinned `rust-toolchain.toml`, committed `Cargo.lock`, locked CI builds, declared supported Rust version, and pinned CI tools. | I/E: independent clean builds resolve the same dependency graph; tool versions recorded. |
| ENG-008 | P | Use rustfmt and Clippy; deny warnings for first-party code on the pinned toolchain. Enable additional curated lints and require narrow, justified suppressions. | T/I: CI fails on formatting or lint violation; suppression has rationale. |
| ENG-009 | P | Prefer safe Rust, explicit ownership and borrowing, typed errors, and appropriately scoped modules. Avoid unnecessary clones, shared locks, heap allocations, panics on recoverable input and unchecked indexing in hot paths. Any required unsafe code must be isolated, justified, documented with safety invariants and tested. | I/T/B: review code and safety invariants; profile measured bottlenecks. |
| ENG-010 | P | Use test-driven development for domain rules, unit/integration tests, headless ECS scenarios, documentation tests and actual graphical E2E tests. Maintain repeatable scenario seeds, fixtures and requirements traceability. | T/E/I: CI evidence covers movement, bow, guard perception, save/load and other applicable tutorial requirements. |
| ENG-011 | P | Measure coverage using cargo-llvm-cov (or equivalent); set a meaningful core-rule coverage target after baseline review and prevent unexplained regression. Coverage is not a substitute for behavioral assertions. | I/T: line and relevant branch coverage report, exclusions and agreed thresholds. |
| ENG-012 | P | Scan dependencies using RustSec tooling (cargo-audit and/or cargo-deny), enforce approved licenses/sources, review build scripts and proc macros, and generate a release SBOM including native/runtime dependencies as applicable. | I/T: audit results, exception register, license notices and SBOM artifacts. |
| ENG-013 | P | Generate rustdoc/API documentation and maintain architecture decisions, C4/Mermaid views, build instructions, developer setup and gameplay-system documentation alongside code. | I/T: documentation build succeeds; design and interfaces match implementation. |
| ENG-014 | P | Integrate repeatable CPU/GPU profiling, frame-time benchmarks and memory/asset regression tests. Use release builds, fixed scenarios and representative hardware; no arbitrary performance claims. | B/I: raw measurements, comparison baseline and reviewed regression thresholds. |
| ENG-015 | P | Provide one documented local verification entry point (e.g. a Cargo xtask) used by CI and agents. Use atomic conventional commits where repository policy permits, review integration changes and preserve a runnable baseline. | I/E: clean local verification matches CI; commit and traceability review. |
| ENG-016 | P | Evaluate property tests, fuzzing for untrusted saves/assets, Miri for applicable unsafe or low-level code, and mutation testing for critical rules; adopt where useful rather than indiscriminately enabling every tool. | I/T: risk-based tooling decision and applicable test results. |
| ENG-017 | P | Run dependency maintenance as a dedicated workflow: inspect available releases, resolve a coherent Bevy/plugin stack, check advisories and changelogs, apply focused upgrades, migrate APIs, run CI and representative playtests, document exceptions or revert regressions. | I/E: maintenance log demonstrates no unsupported upgrade or broken baseline. |
| ENG-018 | P | Keep release builds and asset processing reproducible in documented environments; pin inputs and tool versions, use checksums where applicable, and distinguish reproducible dependency resolution from bit-identical binaries. | I/E: clean build/package and provenance verification on supported platforms. |

#### Initial CI command baseline (proposed)

Run on the selected pinned Rust toolchain. Use the actual supported feature combinations, not indiscriminate `--all-features` if features conflict. Native OS dependencies, graphics runners, asset generation and external tooling need explicit setup. Do not silently skip tests that cannot run on a headless CI worker; allocate a graphical runner for graphical acceptance tests.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --release --locked
cargo audit
cargo deny check
```

Also run the supported feature/platform matrix, release packaging, asset provenance validation, coverage, E2E and performance jobs. Pin and install third-party Cargo subcommands before use; cargo-nextest is an optional fast runner, with documentation tests retained separately if adopted. Security/license exceptions must be narrowly scoped, justified and tracked, with expiry or review dates. Make checks mandatory in the actual integration branch workflow. Keep the fastest checks on every change and schedule expensive fuzzing and performance scenarios separately without omitting required release evidence.

#### Version policy

Latest means latest **compatible stable** release, not blindly updating every crate to its newest independent version or using nightly/master by default. A dependency may be held below its latest release only with a recorded reason (e.g., Bevy ecosystem compatibility, regression, license, or supported platform), a review date and a plan to reassess. Do not silently add forks, duplicate libraries or unmaintained crates. A dependency update is not complete until the applicable checks and gameplay scenarios pass; revert or isolate an unsuccessful update. Historical version examples in section 14 are research leads rather than prescribed versions.

Tool references (verify exact versions and options during initialization): [Cargo Book](https://doc.rust-lang.org/cargo/), [Rust Edition Guide](https://doc.rust-lang.org/edition-guide/), [Clippy](https://doc.rust-lang.org/clippy/), [rustfmt](https://github.com/rust-lang/rustfmt), [RustSec cargo-audit](https://github.com/rustsec/rustsec/tree/main/cargo-audit), [cargo-deny](https://embarkstudios.github.io/cargo-deny/), [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), [cargo-nextest](https://nexte.st/).

## 23. Open decisions and deferred scope

These are intentionally not frozen. Agents may prototype alternatives without representing them as approved product requirements.

| ID | Status | Decision to refine | Current constraint / next evidence |
|---|---|---|---|
| DEC-001 | O | Final title, city, protagonist, plot and mission count | Grounded linear campaign; propose after tutorial. |
| DEC-002 | O | Precise historical period and palette | Muted medieval European visual style confirmed; exact circa 1400–1500 proposal not binding. |
| DEC-003 | O | NPC dialogue breadth, languages, voice identities, guard conversations | Voiced tutorial confirmed. The owner has not yet answered the ambient conversation question. Prototype local generated voice assets and verify licenses. |
| DEC-004 | O | Skill tree structure, points, upgrade limits and prices | Skill tree and loot-based equipment purchases confirmed; no kill-related rewards. |
| DEC-005 | O | Lockpicking puzzle details, camera and difficulty | Interactive in-world mechanical puzzle intended; detailed implementation deferred until foundations. Use fictional abstract mechanics. |
| DEC-006 | O | Injury model, armor, damage and fatigue numbers | One or two meaningful hits normally incapacitate; full health each mission. Tune via tutorial. |
| DEC-007 | O | Guard AI ranges, suspicion timeouts, sound propagation and difficulty | Local staged escalation and recovery confirmed; measure and playtest. |
| DEC-008 | O | Sun/moon time scale, first mission time, daylight mission content | Moving celestial light and static weather confirmed; exact values open. |
| DEC-009 | O | Save slot count, key bindings and optional autosave | Save/load at any moment mandatory; no checkpoint-only model. |
| DEC-010 | O | Final code and asset licenses; output/model rights | Free licensing and traceable asset creation mandatory. GPLv3 / CC BY-SA proposed only. |
| DEC-011 | O | Desktop OS matrix, reference GPU/CPU, performance thresholds | PC first, smooth performance mandatory; 60 FPS target proposed. |
| DEC-012 | O | Exact shop interface, mirror technique and inventory constraints | Interactive shop and actual character appearance confirmed. |
| DEC-013 | D | Embedded ARM/Yocto, i.MX platforms | Defer to later validation; no current hardware gate. |
| DEC-014 | D | Dynamic weather | Static weather initially, sun/moon movement remains required. |
| DEC-015 | O | Final Bevy dependencies and engine acceptance | Bevy preferred; tutorial-oriented prototype and ADR must establish suitability. |
| DEC-016 | O | Exact mansion geometry and mission objectives beyond robbery/escape | Design after complete tutorial gate; no branching narrative. |

## 24. Traceability and implementation gates

- At M0 establish the Rust toolchain and dependency policy, workspace-wide formatting/linting, CI quality gates and test execution described in section 22.16. Record versions, compatibility evidence and selected tooling. Every later milestone retains the gates; add feature-specific tests and release evidence incrementally.

- Keep a machine-readable requirements-to-tests mapping (e.g. `requirements/traceability.toml`) keyed by the IDs in section 22. Each mandatory requirement needs owner, milestone, implementation status, test/evidence reference and exceptions. Do not mark a requirement verified from documentation alone.
- Milestone M0 / T0: validated Rust/Bevy technical spike using tutorial assets; capture reference material/lighting, input, sound, collision and frame timing. Engine ADR and source provenance required.
- Milestone M1 / T1: directly playable training yard with movement, inventory and bow pickup/aim/draw/release, stamina and straw target. Use actual game systems; no fake tutorial-only implementation.
- Milestones M2–M4 / T2: complete tutorial including stealth, guard response, combat, injuries, save/load, voice, touch controls, visible FPS and environmental interaction as applicable. Validate all tutorial requirements and report gaps explicitly.
- Milestone M5: only after tutorial quality gate, develop mansion vertical slice; validate alternate routes, loot, fixed mission progression, shop, skills and save restoration.
- Milestone M6 / R1: public playable release; package code/assets, licenses, generation evidence, CI results, benchmarks and native executable. No embedded release gate or dynamic weather gate.
- Use original concept images as art references, not runtime screenshots or proof of implementation. If previous images are not available, recover original assets before repackaging; never silently replace them with invented files.
- Changes to confirmed requirements require explicit owner decision. Changes to proposed values require reason, validation and updated traceability. Open decisions must not block unrelated slices.

**Revision source:** Original `vision-medieval.md` recovered from the file library and consolidated with the owner conversation through 2026-12-10. Previously researched versions/links in section 14 are preserved as historical research, not newly verified dependency compatibility. No game implementation or benchmark is claimed.

**Engineering revision:** Owner explicitly confirmed Rust, modern dependencies and language-native best practices/linters on 2026-12-10. Added ENG-001–018, promoted PERF-005, and clarified that historical dependency versions are not fixed. Tool choices, exact versions, coverage thresholds and platform matrix remain implementation decisions; no code has been built or tested.
