# Wear: rusty metal and old walls (WISH-088, WISH-089)

Study for v0.9.0, 2026-12-25. Source: the owner, 2026-12-25: "it is an old medieval city"; some weapons slightly
rusty, not brand new gear for every guard; rusty, broken-down walls; pretty and appealing.

## What exists

- Metal: the game draws iron with the ambientCG scan `Metal052C` (a few specks of rust); the painted iron of
  `--generated-textures` has large rust patches. Every guard wears the same `Mat::Iron`; all armed mission guards share
  one body (`OTTOKAR`). The player's blade uses the painted silver that goblets and coins use too.
- Walls: boxes with the world-tiled limestone and plaster scans, plinths and caps as separate boxes. Nothing marks a
  wall as old: no chipped edges, no stains under iron, no rubble.

## What we do

1. **Rust mask** (`textures::wear`): a pure, tiling, seeded mask of small rust flecks that cluster in a few blooms
   and gather in the dark pits of the base map. Four grades: clean, light, worn and well worn cover at most 0 %,
   about 3 %, 8 % and 15 % of the surface, so no grade is a brown coat. At start-up it is painted over the decoded
   pixels of the iron and mail scans and of the painted iron and silver (both texture paths), at 256 px, inside the
   parallel loading. Rust is dull: roughness goes up and metalness to zero where it lies. Normal maps are shared.
2. **Who gets which grade**: all iron is `light` by default (pots, locks, the player's sword fittings and arrow
   heads); the player's blade gets its own `light` steel (`Mat::Blade`), so goblets stay clean; outdoor ironwork
   (door hinges and studs, torch brackets, braziers, bars and straps of the missions) is `worn`. Each guard carries
   a grade in his look, picked from his seed with a new salt (hired guards) or from a hash of his name (mission
   guards), so it never changes between runs, saves and pictures. Helmets, plates, sword hilt, lantern and mail
   follow it.
3. **Old walls** (`mission_level::wear`): a seeded pass over the finished mission scene builds a separate list,
   `MissionScene::wear`. Caps and plinths, which never collide, are drawn in pieces with bites out of their top
   edges; a cap sometimes loses a whole stone. Stains (`textures::stain`, painted in code, four variants each) are
   quads 3 to 8 mm in front of a bare wall face: missing stones near the top, cracks, damp at the foot, moss at the
   foot of stone walls under the open sky, rust streaks under iron fittings, and fallen plaster with stones behind on
   plaster walls. Loose stones lie in front of stone walls under the open sky. Colliding wall boxes are never cut. A
   stain on a chipped plinth keeps every corner on a piece, never over a bite.

## Why

- The textures are generated in code and the existing CC0 scans are reused: no download, no new dependency, same
  seed gives the same look. A shader would be simpler to tune but cannot be proven without a GPU.
- A texture of its own per grade keeps the material count small: one shared material per grade.
- The rules read only `StaticWorld` (built from `Collider` components), ladders, zones and `GameLight`; guard
  sight is `guards::can_see` over the collider boxes (`bridge::occluders`). The wear list never spawns any of those,
  and the planner only borrows the scene's boxes.

## Proof that the rules do not change

- By construction: `wear::plan` takes the boxes by shared reference and returns its own list, so the boxes,
  colliders, ladders, zones, doors, windows and lights of the scene are the same with or without it.
- In the spawned level every entity marked `MissionWear` has no `Collider`, `Ladder`, `SurfaceZone` or
  `GameLight`, and every collider of the scene is found in `StaticWorld`
  (`mission_level::tests::the_signs_of_age_only_draw`).
- In the plan: only boxes that never collide are chipped; no stain overlaps any box; every rubble stone rests on one
  floor (all four corners), reaches at most 0.08 m above it, overlaps no box and keeps clear of door openings with
  their swing, ladders, items and props (`mission_level::wear::tests`).
- The mission autoplay journeys run unchanged.

## Cost

- Texture memory: up to ten extra colour and roughness pairs of 256 px with mips, about 7 MB, and six stain
  atlases (two of 512 px, four of 256 px) with mips, about 4.2 MB; all shrink with the preset's texture size.
- Start-up: the six atlases are painted once, in parallel, with the other textures (`textures::paint_stains`),
  not at each level spawn. Measured one by one on the development machine (2026-12-25): 253 ms in all in a release build, the largest
  (512 px) 83 ms, so about 83 ms of wall time when the threads are free; about 0.6 s in all in a test build.
- The weathering plan of a level takes about 10 ms in a test build (one scene build and two extra plans in 0.05 s).
- Draw calls: the wear of a level is merged into one mesh per look or stain, at most about ten entities per level.
- Low: stains and rubble are `FineDetail`, so `low` hides them; the chipped caps and plinths replace the whole
  boxes at every preset and cost no more than they did. Stains and rubble cast no shadow.
- The yard (`Blueprint` path) keeps its walls in this step; it is open in the WISH-089 row of
  [decision record 0002](../decisions/0002-owner-wishes.md).
