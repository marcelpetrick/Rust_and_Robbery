# Texture sources

All textures in this folder come from ambientCG (<https://ambientcg.com>) and are licensed CC0 1.0 Universal (public domain).
The first ten sets were downloaded on 2026-12-11, the last five (wool to rope, WISH-038) on 2026-12-14, all as 1K-JPG
sets. Colour and normal (OpenGL) maps were resized to 1024×1024, roughness to 512×512 grey, with ImageMagick.

Each scan covers a fixed size in the world (`Scan::world_size` in `crates/rr_game/src/textures/scanned.rs`). The
`chainmail` set covers 1.6 / 3 m, about 0.533 m, so its 64 ring columns are 8.3 mm apart: a 0.05 m mail tile then
holds six whole columns, and the mail meets itself at its seam round a coif or a skirt (WISH-038).

| Name | ambientCG asset | Page | License |
| --- | --- | --- | --- |
| `limestone` | Bricks109A | <https://ambientcg.com/view?id=Bricks109A> | CC0 1.0 |
| `stone_trim` | Bricks108A | <https://ambientcg.com/view?id=Bricks108A> | CC0 1.0 |
| `plaster` | Plaster007 | <https://ambientcg.com/view?id=Plaster007> | CC0 1.0 |
| `oak` | WoodFloor043 | <https://ambientcg.com/view?id=WoodFloor043> | CC0 1.0 |
| `oak_dark` | Planks037A | <https://ambientcg.com/view?id=Planks037A> | CC0 1.0 |
| `cobble` | PavingStones150 | <https://ambientcg.com/view?id=PavingStones150> | CC0 1.0 |
| `ground` | Ground037 | <https://ambientcg.com/view?id=Ground037> | CC0 1.0 |
| `straw` | ThatchedRoof001A | <https://ambientcg.com/view?id=ThatchedRoof001A> | CC0 1.0 |
| `leather` | Leather037 | <https://ambientcg.com/view?id=Leather037> | CC0 1.0 |
| `quilt` | Fabric086 | <https://ambientcg.com/view?id=Fabric086> | CC0 1.0 |
| `wool` | Fabric019 | <https://ambientcg.com/view?id=Fabric019> | CC0 1.0 |
| `linen` | Fabric032 | <https://ambientcg.com/view?id=Fabric032> | CC0 1.0 |
| `iron` | Metal052C | <https://ambientcg.com/view?id=Metal052C> | CC0 1.0 |
| `chainmail` | Chainmail001 | <https://ambientcg.com/view?id=Chainmail001> | CC0 1.0 |
| `rope` | Rope001 | <https://ambientcg.com/view?id=Rope001> | CC0 1.0 |
