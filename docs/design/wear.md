# Wear: rusty metal and old walls (WISH-088, WISH-089)

Study S6 for v0.9.0, 2026-12-25, with its second look pass of the same day. Source: the owner, 2026-12-25: "it is an
old medieval city"; some weapons slightly rusty, not brand new gear for every guard; rusty, broken-down walls; pretty
and appealing. The pictures of the first pass (1600 x 900, from 10 to 20 m) showed black rectangles for missing
stones, octagon medallions for fallen plaster, hard dark blobs for damp and moss, walls that still looked new from
10 m, no wear in the yard, and equal round dots on the blade. This record holds the numbers of both passes.

## What exists

- Metal: the game draws iron with the ambientCG scan `Metal052C`; the painted iron of `--generated-textures` has
  large rust patches. Every guard wears the same `Mat::Iron`. The player's blade used the painted silver of goblets
  and coins.
- Walls: boxes with the world-tiled limestone (1.5 m a repeat), stone trim (1.75 m) and plaster (2.0 m) scans; plinths
  and caps are separate boxes.

## What we do

1. **Rust mask** (`textures::wear`): a pure, tiling, seeded mask of small rust flecks that cluster in a few blooms
   and gather in the dark pits of the base map. Four grades: clean, light, worn and well worn cover at most 0 %,
   about 3 %, 8 % and 15 % of the surface, so no grade is a brown coat. It is painted at start-up over the iron and
   mail scans, at 256 px; over the painted iron only when a metal is drawn with it (a scan is missing, or
   `--generated-textures`). Rust is dull: roughness goes up and metalness to zero where it lies.
2. **The blade** has its own map (`wear::blade_rust`, 512 px, painted over the 256 px painted silver doubled
   with soft steps): the material of `Mat::Blade` stretches the blade's texture window (U 0 to 0.144 over its
   twelve facets, V 0.065 to 0.815 from below the guard to the point) over the whole map, so the rust is laid out
   in metres of steel. It mixes fine freckles of many sizes (a 7 mm
   grid, most dots under 1 mm, a few up to 3 mm), three blooms of 3 to 7 mm, each in a brown halo, and thin staining
   along the four edge facets and in the four fuller facets in the lowest third, near the guard. A pixel of the map
   is 0.2 mm round the blade and 1.5 mm along it, so a dot under 1 mm shows as one pixel along the blade. Share:
   1.20 % of the built 512 px map is rusted at least one half (the formula at 240 x 720 samples: 1.25 %), against
   1.47 % of the old light flecks over the same window. The iron and mail rust is pinned by a fingerprint test and
   did not change.
3. **Who gets which grade**: all iron is light (pots, locks, sword fittings, arrow heads); the blade is light;
   outdoor ironwork (door hinges and studs, torch brackets, braziers, bars and straps) is worn. Each guard carries a
   grade picked from his seed (hired guards) or his name (mission guards), the same in every run.
4. **Old walls** (`mission_level::wear`): a seeded pass over the finished boxes of a level builds a separate list.
   The missions keep it as `MissionScene::wear`; the yard plans it from its blueprint at spawn
   (`wear::blueprint_boxes`, `wear::blueprint_site`). One soft atlas (`textures::stain`, 1024 px at most, so
   512 px at the game's full texture size; painted in code, straight alpha, blended) holds every stain; each cell
   shows a fixed size of wall, so every stain has the scale of the stones around it. The vertex colour of each quad brings the tone of its wall (the mean of the scan
   times its tint) and the strength. All stains have one material; the stains of each face are cut into pieces of
   4 m along the face and 4 m up (`wear::stain_pieces`, each stain by its middle), one mesh each, drawn washes
   first and cracks last.

| Wear | Where | Size | Strength on the wall's tone |
| --- | --- | --- | --- |
| Wash | every face at least 1 m high, a roll per 3.2 m, three in five | 1.0 to 3.2 m wide | 0.84 (dark) or 1.15 (light), alpha 0.55 to 0.85 |
| Damp | along the foot of every wall on its floor, in overlapping pieces with quiet gaps (one piece in five a gap of 1 to 3 m) | 1.1 to 1.9 m wide, 0.6 to 1.4 m high, tide line uneven | 0.85 to 0.95 times a 0.7 to 0.8 cell, alpha 0.8 to 1 |
| Moss | the same, on stone under open sky | 1.1 to 1.9 m wide, 0.3 to 0.6 m high | its own green, seen in torch light |
| Rain | under the top (or the cap) of outdoor stone, a roll per 2.6 m, and under every sill | 0.5 to 1.0 m wide, 0.9 to 1.9 m long | 0.9, alpha 0.7 to 1 |
| Corner | the free ends of stone faces | 0.4 m wide, up to 2 m | 1.14, lighter |
| Streak | under every iron fitting on a face | 0.4 to 0.9 m | rust colour |
| Repair | 3 to 7 stones of limestone, one roll in ten per 1.6 m | whole stones of the scan | a greyer stone, alpha 0.9 over a 0.6 cell |
| Missing stone | limestone, high on the wall, one roll in five per 1.6 m, 1 to 3 together | whole stones of the scan plus a 25 mm broken rim | lit recess 0.5 to 0.6 of the tone with a shaded top, never black |
| Fallen plaster | plaster faces: under timber beams, at a free end, or free | 1.0 to 1.6 m wide, outline from a union of blobs with noise | stones at wall scale or laths behind, damp rim, thin plaster edge |
| Crack | limestone: down the joints from a stone; plaster: from the corners of door and window heads and from beam ends | at most 2 m long, 30 mm strip | dark core, lighter upper lip, broken |
| Crumbled top | outdoor colliding limestone walls at most 1 m thick under open sky, a roll per 4 m | 0.9 to 2.3 m stretches; each face loses the stones of its own top course along their joints (the texture runs the other way along the back face, so its joints lie elsewhere), each bite reaching to the middle of the wall, here and there the stone below, at most 0.2 m deep; a face in the middle of the wall, seen through a notch of the near half, shows the stones of the far half (its texture runs the far face's way), so the far half's steps also end on joints (`wear::pieces_mesh`) | the cap over the stretch is gone; rubble below |
| Chipped trim | caps and plinths (never colliding) | bites of 0.16 to 0.38 m | as before |
| Rubble | the foot of outdoor stone walls, one roll in six per 1.6 m, always under a crumbled top | 2 to 4 stones, at most 0.08 m high | stone and trim |

Missing stones, repairs and crumbled tops snap to the stones of the limestone scan, measured on its 1024 px colour
map (`textures::stones`): twelve courses, thin (about 0.085 m) and tall (about 0.164 m) in turn, each of six stones,
long (about 0.33 m) and short (about 0.17 m) in turn.

## Why

- The textures are generated in code and the existing CC0 scans are reused: no download, no new dependency, same
  seed gives the same look. A shader would be simpler to tune but cannot be proven without a GPU.
- Blended stains do not write depth. Bevy sorts each blended mesh by the middle of its bounds plus the material's
  depth bias, here none. A piece of one face and a few metres therefore sorts about where its stains lie, so a
  torch flame or a glint in front of the wall is sorted against the stains of its own few metres of wall, not
  against the middle of the whole face. It can still be drawn first and then dimmed by the stains behind it; how
  often is not measured (see Limits). Inside a piece the stains keep the order of the plan.
- The rules read only `StaticWorld` (built from `Collider` components), ladders, zones and `GameLight`; guard sight
  is `guards::can_see` over the collider boxes. The wear never spawns any of those, and the planner only borrows the
  boxes.

## Proof that the rules do not change

- By construction: `wear::plan` takes the boxes by shared reference and returns its own list, so the boxes,
  colliders, ladders, zones, doors, windows and lights are the same with or without it.
- In the spawned mission level every entity marked `MissionWear` has no `Collider`, `Ladder`, `SurfaceZone` or
  `GameLight`, and every collider of the scene is found in `StaticWorld`
  (`mission_level::tests::the_signs_of_age_only_draw`). The yard spawns its wear with the same function.
- A crumbled wall is drawn in pieces, but its collider is the whole box, spawned on its own entity. Its notches lie at
  least 2.2 m above every floor on both sides and are at most 0.2 m deep, so they are above every eye: what a player
  sees through a notch, the guards' sight (over the colliders) cannot differ from at eye height. Walls lower than
  2.4 m (the warehouse quay) therefore keep their tops.
- In the plan: only boxes that never collide are chipped; no stain overlaps any box or lies behind a prop or a door
  leaf, shut or open; no stain or crack covers a bite of a box drawn in pieces, anywhere on its rectangle (checked
  every 2 cm over every stain of the three levels, `no_stain_of_a_level_covers_a_bite`); every rubble stone rests
  on one floor, reaches at most 0.08 m above it, overlaps no box and keeps clear of door openings with their swing, ladders, items, the yard's item spots, targets and dummy, and props: their
  whole bounds grown by 0.25 m, and at least a 0.5 m square round each (`mission_level::wear::tests`).

## Cost

- Texture memory at `ultra` (every preset paints at the full texture size of 512 px), with mips, as the palette
  with the scans builds it: the weathering atlas of 512 px 1.40 MB; six tiling rust colour and roughness pairs of
  256 px (iron and mail scans) 4.19 MB; the blade's pair of 512 px 2.80 MB; together 8.0 MiB, under the budget of
  16 MiB (`textures::tests::the_wear_textures_fit_their_budget_at_ultra` measures the built images). The painted
  iron is rusted only when a metal is drawn with it: with `--generated-textures` its three pairs (2.10 MB) take
  the place of the scans' six. Headless runs paint at 8 px.
- Triangles: the mansion gains 5 868 of 292 638 (2.0 %), the warehouse 1 344 of 130 238 (1.0 %), the yard
  3 512 of 73 568 (4.8 %), each under the budget of 5 %
  (`mission_level::wear::tests::the_wear_adds_at_most_five_percent_triangles_to_every_level`;
  the level counts its boxes, models, cylinders and balls; the wear counts the meshes it builds). A stone of rubble
  has no bottom face; a box drawn in pieces keeps the box under its deepest bite whole, pieces that share a whole
  face are joined, and a face that another piece covers whole is left out (`wear::pieces_mesh`).
- Start-up: the atlas is painted once, in parallel, with the other textures. The weathering plan of a level takes
  9.7 ms in the mansion, 2.3 ms in the warehouse and 1.7 ms in the yard; reading its site, which builds each prop
  model once to learn its bounds, takes another 30.6, 25.0 and 16.8 ms (medians of five in the test profile, on a
  shared computer with a load of about 35, so these may be high). The search for a wall's neighbours goes through
  every box (1.6 ms of the mansion's plan), so a grid would save less than that and is left out. The bounds of the
  props are built once for both the stains' covers and the rubble's clearance.
- Draw calls: one mesh per look drawn in pieces, one for rubble per look and one for each piece of stains: mansion
  225, warehouse 49, yard 211, at most 256 a level
  (`mission_level::wear::tests::the_stains_are_drawn_in_pieces_of_one_face_and_a_few_metres`). For comparison the
  mansion draws 1 887 boxes and props, the warehouse 1 112, the yard 171 solids and props. Cells of 2, 3, 6 and 8 m
  would give 457, 306, 173 and 131 pieces in the mansion, 103, 65, 36 and 34 in the warehouse and 374, 269, 122 and
  90 in the yard.
- Low: stains and rubble are `FineDetail`, so `low` hides them; pieces show at every preset. Stains and rubble
  cast no shadow.
- Frame time: the median of three runs with and three without, on a quiet computer, is open (WISH-089 row).

## Limits

- Arrows meet a crumbled wall at its collider, the whole box (`arrows::fly_arrows`), not at the stones that are
  drawn: an arrow shot into a notch of a wall top stops at the old top and hangs in the air, up to 0.2 m above the
  stone below it (the deepest bite). This is accepted for 0.9.0 (final release review, #9): the notches lie at least
  2.2 m above every floor, so the arrow only looks wrong there; the light of a burning one sits at most 0.2 m
  higher than it would. A fix would give arrows the box under the deepest bite of each notch.
- With `--generated-textures` the painted limestone has another stone layout (2.0 m, four courses), so missing
  stones and repairs do not line up with its joints there.
- Rendered pictures were made by sheets that lay the atlas over the scans at world scale (`target/wear_sheets`,
  ignored tests `contact_sheet_of_the_atlas`, `elevations_of_the_weathered_walls`, `contact_sheet_of_the_blade`);
  the game itself was not looked at in this pass (no GPU). The sheets paint the atlas at 1024 px; the game paints it
  at 512 px, so the game's stains are softer than the sheets.
- Pieces of stains bound the error of the sort to about half a cell, they do not remove it: looking along a wall,
  a flame near the far end of a piece can still be drawn before the stains behind it, and two neighbouring pieces
  that overlap blend in an order that depends on the view. The single mesh before had no such pairs. Pairs of
  stains or cracks on one face whose rectangles overlap but lie in different pieces: mansion 229 (133 of them of
  different kinds), warehouse 34 (20), yard 245 (144). 18 of these pairs hold a missing stone, 12 a repair, 2 fallen
  plaster and 3 a crack; the rest are washes, damp, moss, rain marks and corners. The cells sit at fixed heights,
  every 4 m from y = 0, so the line at 4 m cuts through the walls of upper storeys. Cutting cells only at gaps
  that no stain spans is an option, not tried: it could leave cells much longer than 4 m. Not verified (no GPU).
