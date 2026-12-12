# Trees and bushes

Purpose: describe the trees, bushes and hedges, how they hide the thief, how they sound and where they grow.
Owner wish: WISH-027, 2026-12-11, see [owner wishes](../decisions/0002-owner-wishes.md):
"also start to model trees and bushes. so we have something to hide as thief. not just those simple boxes and stuff,
you know?"
Rules: `rr_core::foliage`. Placement: `rr_core::campaign::plants`. Models: `rr_game::models::foliage`.
Game side: `rr_game::stealth` (cover and rustle), `rr_game::level` (spawning), `rr_game::audio` (the rustle sound).

## 1. What the player does

1. Walk into a bush or a hedge. Nothing stops you: plants have no collider, only tree trunks do.
2. Crouch. While your feet are inside the leaves, guards see a quarter of you.
3. Stand still. Each step inside the leaves rustles; standing still is silent.
4. Hide behind a tree trunk. It blocks movement and sight like a pillar. Its canopy blocks nothing.

You can see that it works: the light gem turns greyer the moment you crouch inside a bush, and every step in it plays a
soft leaf rustle.

## 2. Rules

| Rule | Value | Where |
|---|---|---|
| Visibility inside foliage, crouched | × 0.25 | `foliage::CROUCHED_COVER` |
| Visibility inside foliage, standing | × 0.6 | `foliage::STANDING_COVER` |
| Visibility outside foliage | × 1.0 | `foliage::concealment` |
| Rustle of a walking or sneaking step | 0.375 (a crouched step on gravel) | `foliage::RUSTLE_LOUDNESS` |
| Rustle of a running step | 0.675 (× 1.8) | `foliage::rustle_loudness` |
| Rustle while standing still | none | `foliage::rustle_loudness` |
| Trunk collider | trunk radius each side, 3 m high | `Plant::trunk` |
| Bush cover (small, large) | radius 0.75 m, 1.0 m high; radius 1.1 m, 1.4 m high | `BushSize` |
| Hedge cover | its length × 0.9 m, 1.3 m high, turned by its yaw | `Plant::cover` |

The foliage factor multiplies the visibility after light, stance, motion and clothing. The light gem shows the
result. Guards use the same visibility, so their line of sight through a bush is not blocked, only weakened.
The rustle is an extra noise event of kind `NoiseKind::Rustle`, sent with the footstep. Guards and dogs hear it through
the normal hearing rules.

## 3. Models

All plants are built in code from `models::geom` (lathe, tube, Bézier paths, smooth normals). No files are loaded.

- **Trees.** A tapered, gently bent trunk with a root flare and four roots; two to four branches.
  - Oak: short trunk, wide crown of about ten lumpy leaf clumps, two shades of green.
  - Birch: tall pale trunk, narrow crown of light leaves.
  - Pine: six to eight ragged, drooping tiers of dark needles, on a bare lower trunk.
- **Bushes.** Three short stems and five (small) or seven (large) lumpy clumps, all inside the cover.
- **Hedges.** A row of clumps along the hedge with a ragged row of smaller clumps on top.

No leaf of any tree hangs lower than 2.1 m, so a thief who walks up to a trunk does not get needles in the eyes.

A leaf clump is a sphere whose surface is pushed in and out by smooth seeded noise. Leaf colour varies between two leaf
materials per plant. The seed comes from the plant's position on a centimetre grid, so no two plants look alike and a
level always looks the same.

Budgets, checked by `models::foliage::tests`: a tree has at most 6000 triangles, a bush at most 2500.

## 4. Where plants grow

| Level | Trees | Bushes and hedges |
|---|---|---|
| Practice yard | Oak west of the tunnel, birch in the south-east corner | Two bushes along the west wall, three along the south wall east of the gate, near Gerald's gate beat |
| Fuchs mansion | Oak and birch in the garden, pine on the west lawn (where the fruit trees stood) | Four bushes along the north hedge behind Henrike's beat, a hedge inside her beat, one bush on the west lawn |
| Guild warehouse | A scraggly pine by the alley | A bush by the pine, a bush where Sigrun turns at the east end |

Plants keep out of every route, door, climb, item, chest, animal, spawn and exit. The placement tests check that
(`campaign::foliage::tests`, `level::blueprint::tests::the_yard_grows_trees_and_bushes_out_of_the_way`,
`mission_level::tests::plants_stand_clear_of_the_scenery`,
`autoplay::tests::no_bush_or_trunk_lies_on_a_scripted_route`). The scripted autoplay routes stay unchanged.

The solid hedges along the mansion's north and west walls keep their collider. They now draw with hedge models instead
of a green box.

## 5. Assumptions

- A1: plants are procedural meshes only; colour variation comes from a few leaf materials, because the mesh data has no
  vertex colours.
- A2: the foliage factor stacks on top of the crouch factor (a crouched thief in a bush: 0.6 × 0.25 of the open-ground
  visibility). It applies when the player's feet are inside the cover, not per guard ray for a player behind a bush.
- A3: the rustle is an extra noise next to the footstep, not a replacement. The sound is synthesized
  (`audio::synth::leaves`), three takes, on the Effects bus.
- A4: bushes and hedges have no collider; tree trunks do. The guards' navigation grid and line of sight are built from
  the colliders, so trunks are obstacles and bushes are not
  (`mission_level::tests::trunks_block_guards_and_sight_but_bushes_do_not`). Animals have rules only so far
  (`rr_core::animal`); when they walk in the game they use the same colliders.
- A5: plants stand in the practice yard, the mansion garden and on the quay, clear of every scripted route, door,
  climb, item, chest and animal (section 4). The walnut tree of the mansion keeps its climbable trunk, bough and
  crown; it is route geometry, not a plant.
- A6: plants are static level data. The save format does not change.

## 6. Screenshots

Build the release binary first: `cargo build --release -p rr_game`. Then run each command from the repository root
on a machine with a GPU. Each one is done when the PNG exists and the game has exited with code 0.

| Picture | Options after `./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-shots --screenshot docs/screenshots/<name>.png` |
|---|---|
| `foliage-yard.png` | `--spawn 5,0,7,-119,4` |
| `foliage-yard-oak.png` | `--spawn -9,0,2,79,10` |
| `foliage-mansion.png` | `--mission mansion --spawn -4,0,-16,-75,4` |
| `foliage-mansion-lawn.png` | `--mission mansion --spawn -15,0,12,50,10` |
| `foliage-warehouse.png` | `--mission warehouse --spawn -10,0,18,62,6` |
