// SPDX-License-Identifier: GPL-3.0-or-later
//! Mission 2, "The Guild Warehouse": the Harbour Guild's store on the quay.
//!
//! The quay runs along the south, the alley along the west. The warehouse
//! has a double-height hall (floor 0.0 m), a loft and the guild office on
//! the upper floor (4.0 m) and a lead roof (8.0 m) with a skylight over the
//! office. See `docs/design/missions.md` for the plan.

use crate::light::LightKind;

use super::build::{door, floor, guard, item, light, slab, solid, wall};
use super::layout::{
    AnimalDef, AnimalId, AnimalKind, DoorAccess, GuardDef, GuardRole, ItemDef, ItemRole, Layout,
    LightDef, Link, Piece, PieceKind, RouteDef, Surface, aabb, p,
};

const GROUND: f32 = 0.0;
const UPPER: f32 = 4.0;
const ROOF: f32 = 8.0;
/// Top of the outer walls, where the roof slab starts.
const EAVES: f32 = ROOF - 0.5;

fn pieces() -> Vec<Piece> {
    use DoorAccess::Key;
    vec![
        // Outdoors.
        floor("quay", Surface::Stone, GROUND, [-20.0, 20.0], [8.0, 22.0]),
        floor(
            "alley",
            Surface::Earth,
            GROUND,
            [-20.0, -12.0],
            [-14.0, 8.0],
        ),
        wall("alley_end", [-20.0, 0.0, -14.5], [-12.0, 4.0, -14.0]),
        solid("chandlery", [12.0, 0.0, -14.0], [20.0, 9.0, 8.0]),
        solid("ewalds_hut", [10.0, 0.0, 12.0], [14.0, 2.6, 15.0]),
        Piece::new(
            "drainpipe",
            PieceKind::Climbable,
            [-12.5, 0.0, 0.0],
            [-12.0, ROOF, 0.5],
        ),
        // Warehouse shell, floor to eaves.
        wall("north_wall", [-12.0, 0.0, -12.0], [12.0, EAVES, -11.5]),
        wall("south_wall", [-12.0, 0.0, 7.5], [12.0, EAVES, 8.0]),
        wall("west_wall", [-12.0, 0.0, -11.5], [-11.5, EAVES, 7.5]),
        wall("east_wall", [11.5, 0.0, -11.5], [12.0, EAVES, 7.5]),
        door(
            "loading_door",
            Key("loading_door_key"),
            [-2.0, GROUND, 7.5],
            [2.0, 3.5, 8.0],
        ),
        // Hall.
        floor("hall", Surface::Wood, GROUND, [-11.5, 11.5], [-11.5, 7.5]),
        Piece::new(
            "warehouse_stair",
            PieceKind::Stair,
            [-11.0, GROUND, -4.0],
            [-9.0, UPPER, 2.0],
        ),
        solid("tea_chests", [-8.0, GROUND, -2.0], [-5.0, 1.5, 1.0]),
        solid("dye_crates", [2.0, GROUND, -8.0], [4.0, 1.2, -6.0]),
        solid("foremans_desk", [6.0, GROUND, 2.0], [8.0, 0.8, 3.0]),
        // Upper floor: the loft and the office. South of z = -4 the hall
        // is open to the rafters.
        slab("loft", Surface::Wood, UPPER, [-11.5, 4.0], [-11.5, -4.0]),
        slab("office", Surface::Wood, UPPER, [4.5, 11.5], [-11.5, -4.0]),
        wall("office_west_wall", [4.0, UPPER, -11.5], [4.5, EAVES, -4.0]),
        wall("office_south_wall", [4.0, UPPER, -4.0], [11.5, EAVES, -3.5]),
        door(
            "office_door",
            Key("office_key"),
            [4.0, UPPER, -8.0],
            [4.5, 6.2, -7.0],
        ),
        solid("loft_crate", [-6.0, UPPER, -11.0], [-4.0, 5.0, -9.0]),
        solid("office_desk", [8.0, UPPER, -6.0], [10.5, 4.8, -5.0]),
        solid("strongbox", [5.0, UPPER, -11.05], [6.0, 4.7, -10.05]),
        solid("chart_shelf", [11.0, UPPER, -11.0], [11.5, 6.0, -8.0]),
        // Roof.
        slab("roof", Surface::Lead, ROOF, [-12.0, 12.0], [-12.0, 8.0]),
        Piece::new(
            "skylight",
            PieceKind::Hatch,
            [7.0, EAVES, -9.0],
            [9.0, ROOF, -7.0],
        ),
    ]
}

fn links() -> Vec<Link> {
    vec![
        Link::both("drainpipe", [-12.75, GROUND, 0.25], [-11.25, ROOF, 0.25]),
        Link::both("skylight", [6.75, ROOF, -7.75], [7.75, UPPER, -7.75]),
        Link::both(
            "warehouse_stair",
            [-10.25, GROUND, 2.75],
            [-10.25, UPPER, -4.75],
        ),
    ]
}

fn lights() -> Vec<LightDef> {
    use LightKind::{Brazier, Candle, Torch};
    vec![
        light(1, Torch, [2.75, 2.6, 8.25]),
        light(2, Torch, [9.75, 2.2, 12.25]),
        light(3, Candle, [-18.25, 0.6, 21.25]),
        light(4, Brazier, [0.25, 1.0, -2.25]),
        light(5, Candle, [7.25, 1.1, 2.25]),
        light(6, Candle, [8.75, 5.1, -5.5]),
        light(7, Candle, [-8.25, 5.0, -10.75]),
        light(8, Torch, [-15.75, 2.5, 8.25]),
    ]
}

fn items() -> Vec<ItemDef> {
    use crate::inventory::ArrowKind::Fire;
    use ItemRole::{Bait, Key, Loot, Optional, Target};
    vec![
        item(
            "salt_beef",
            "Ship's Salt Beef",
            "Cured hard enough to anchor a boat. To a dog it reads like a love letter.",
            0,
            Bait,
            [16.75, GROUND, 20.25],
        ),
        item(
            "toll_seal",
            "Harbour Toll Seal",
            "Brass, heavy and smug. Turns any scrap of paper into a legal fact.",
            150,
            Target,
            [9.0, 4.8, -5.5],
        ),
        item(
            "customs_bribes",
            "Box of Bribes",
            "Labelled 'Harbour Maintenance'. The harbour has not been maintained.",
            90,
            Loot,
            [10.0, 4.8, -5.5],
        ),
        item(
            "brass_astrolabe",
            "Brass Astrolabe",
            "Finds the stars. Has never once found the foreman's lunch.",
            80,
            Loot,
            [10.9, 5.2, -9.5],
        ),
        item(
            "smuggling_ledger",
            "The Other Ledger",
            "Same cargo as the official ledger, but with honest numbers. Scandalous.",
            0,
            Optional,
            [-2.25, UPPER, -11.0],
        ),
        item(
            "amber_beads",
            "String of Amber Beads",
            "From the far north, where the sea coughs up jewellery.",
            55,
            Loot,
            [-4.5, 5.0, -10.0],
        ),
        item(
            "pepper_sack",
            "Sack of Pepper",
            "Worth its weight in silver, and it makes guards sneeze.",
            60,
            Loot,
            [-5.25, 1.5, -0.5],
        ),
        item(
            "indigo_bricks",
            "Indigo Bricks",
            "Dye for the rich. Leaves the thief blue to the elbows.",
            70,
            Loot,
            [3.5, 1.2, -7.0],
        ),
        item(
            "foremans_purse",
            "Foreman's Purse",
            "Lorenz's dice winnings. He cheats, so this is practically justice.",
            35,
            Loot,
            [6.5, 0.8, 2.5],
        ),
        item(
            "office_key",
            "Office Key",
            "On a ring with eleven other keys. This is the one with teeth marks.",
            0,
            Key,
            [7.5, 0.8, 2.5],
        ),
        item(
            "loading_door_key",
            "Loading Door Key",
            "Hung on a nail by the hut, at exactly thief height.",
            0,
            Key,
            [9.9, 1.5, 13.25],
        ),
        item(
            "ewalds_flask",
            "Ewald's Flask",
            "Plum brandy. Explains the snoring.",
            10,
            Loot,
            [14.25, GROUND, 15.25],
        ),
        // Fire arrows (Q65, study S4 of plan v0.9.0): one bundle in the
        // first view of the job to teach the glow, one off the roof route.
        item(
            "signal_arrows",
            "Signal Arrows",
            "Pitch-wrapped, for the guild's lookout. The chandler's boy left them against the wall with the match still smouldering and the bill tucked under it.",
            0,
            ItemRole::Arrows {
                kind: Fire,
                count: 3,
            },
            [19.25, GROUND, 8.5],
        ),
        item(
            "lookouts_arrows",
            "Matthias's Fire Arrows",
            "For warning the quay of fire. Matthias has never seen a fire. He has seen a great many gulls.",
            0,
            ItemRole::Arrows {
                kind: Fire,
                count: 4,
            },
            [10.25, ROOF, 6.25],
        ),
    ]
}

fn guards() -> Vec<GuardDef> {
    use GuardRole::{Patrol, Sentry, Servant, Sleeper};
    vec![
        guard(1, "Ewald", Sleeper, &[[9.25, GROUND, 14.25]]),
        guard(
            2,
            "Sigrun",
            Patrol,
            &[[-14.25, GROUND, 10.25], [16.25, GROUND, 10.25]],
        ),
        guard(
            3,
            "Lorenz",
            Patrol,
            &[
                [6.75, GROUND, 4.25],
                [-6.25, GROUND, 4.25],
                [-10.25, GROUND, 2.75],
                [-10.25, UPPER, -4.75],
                [2.75, UPPER, -6.25],
            ],
        ),
        guard(
            4,
            "Matthias",
            Sentry,
            &[[-4.25, ROOF, -4.25], [2.25, ROOF, -4.25]],
        ),
        guard(
            5,
            "Pieter",
            Servant,
            &[[10.75, UPPER, -6.75], [5.25, UPPER, -9.75]],
        ),
    ]
}

fn routes() -> Vec<RouteDef> {
    vec![
        RouteDef {
            id: "roof_skylight",
            name: "The Dirty Skylight",
            links: vec!["drainpipe", "skylight"],
            keys: vec![],
            no_kill: true,
            no_knockout: true,
        },
        RouteDef {
            id: "loading_door",
            name: "Ewald's Nail",
            links: vec!["warehouse_stair"],
            keys: vec!["loading_door_key", "office_key"],
            no_kill: true,
            no_knockout: false,
        },
    ]
}

/// The warehouse level.
pub(super) fn layout() -> Layout {
    Layout {
        name: "The Harbour Guild Warehouse, Salt Quay",
        bounds: aabb([-20.0, -1.0, -16.0], [20.0, 14.0, 24.0]),
        pieces: pieces(),
        links: links(),
        lights: lights(),
        guards: guards(),
        animals: vec![AnimalDef {
            id: AnimalId(1),
            kind: AnimalKind::Dog,
            name: "Anchor",
            pos: p(12.75, GROUND, 16.25),
        }],
        items: items(),
        spawn: p(17.75, GROUND, 20.75),
        spawn_yaw: 0.0,
        extraction: aabb([-20.0, -0.5, 19.0], [-17.0, 2.0, 22.0]),
        routes: routes(),
    }
}
