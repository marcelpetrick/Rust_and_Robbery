// SPDX-License-Identifier: GPL-3.0-or-later
//! Mission 1, "The Merchant's Mansion": Albrecht Fuchs's house on Linden Row.
//!
//! The street runs along the south. Behind the perimeter wall lie the front
//! court, the west lawn, the garden (north) and the service yard (east).
//! The house has a cellar (floor -3.0 m), a ground floor (0.0 m) and an
//! upper floor (3.5 m). See `docs/design/missions.md` for the plan.

use crate::light::LightKind;

use super::build::{door, floor, guard, item, light, slab, solid, wall};
use super::layout::{
    AnimalDef, AnimalId, AnimalKind, DoorAccess, GuardDef, GuardRole, ItemDef, ItemRole, Layout,
    LightDef, Link, Piece, PieceKind, RouteDef, Surface, aabb, p,
};

const GROUND: f32 = 0.0;
const UPPER: f32 = 3.5;
const CELLAR: f32 = -3.0;

fn pieces() -> Vec<Piece> {
    use DoorAccess::{Key, Link as Linked, Open};
    vec![
        // Outdoors.
        floor(
            "street",
            Surface::Cobble,
            GROUND,
            [-26.0, 26.0],
            [22.0, 30.0],
        ),
        floor(
            "front_court",
            Surface::Cobble,
            GROUND,
            [-12.0, 12.0],
            [8.0, 21.5],
        ),
        floor(
            "west_lawn",
            Surface::Grass,
            GROUND,
            [-25.0, -12.0],
            [-8.0, 21.5],
        ),
        floor(
            "garden",
            Surface::Grass,
            GROUND,
            [-25.0, 25.0],
            [-25.0, -8.0],
        ),
        floor(
            "service_yard",
            Surface::Earth,
            GROUND,
            [12.0, 25.0],
            [-8.0, 21.5],
        ),
        // Perimeter wall: 3.5 m, too high to mantle.
        wall("wall_south", [-25.5, 0.0, 21.5], [25.5, 3.5, 22.0]),
        wall("wall_north", [-25.5, 0.0, -25.5], [25.5, 3.5, -25.0]),
        wall("wall_west", [-25.5, 0.0, -25.0], [-25.0, 3.5, 21.5]),
        wall("wall_east", [25.0, 0.0, -25.0], [25.5, 3.5, 21.5]),
        wall("yard_wall", [12.0, 0.0, 8.0], [12.5, 2.5, 21.5]),
        door("front_gate", Linked, [-1.5, 0.0, 21.5], [1.5, 3.0, 22.0]),
        door(
            "service_gate",
            Key("service_gate_key"),
            [17.0, 0.0, 21.5],
            [19.0, 2.5, 22.0],
        ),
        door("yard_arch", Open, [12.0, 0.0, 15.0], [12.5, 2.5, 17.0]),
        Piece::new(
            "ivy",
            PieceKind::Climbable,
            [-21.0, 0.0, 22.0],
            [-19.0, 3.5, 22.5],
        ),
        Piece::new(
            "walnut_tree",
            PieceKind::Tree,
            [6.0, 0.0, -13.0],
            [7.0, 9.0, -12.0],
        ),
        Piece::new(
            "coal_chute",
            PieceKind::Hatch,
            [6.0, -0.2, 8.5],
            [7.0, 0.0, 9.5],
        ),
        solid("garden_bench", [-15.0, 0.0, -15.0], [-13.0, 0.45, -14.5]),
        solid("kennel", [22.0, 0.0, 10.0], [24.0, 1.2, 11.5]),
        solid("flowerpot", [15.5, 0.0, 22.5], [16.0, 0.6, 23.0]),
        // House shell, cellar to eaves.
        wall("house_north", [-12.0, -3.2, -8.0], [12.0, 7.0, -7.5]),
        wall("house_south", [-12.0, -3.2, 7.5], [12.0, 7.0, 8.0]),
        wall("house_west", [-12.0, -3.2, -7.5], [-11.5, 7.0, 7.5]),
        wall("house_east", [11.5, -3.2, -7.5], [12.0, 7.0, 7.5]),
        wall("hall_wall_west", [-3.5, 0.0, -7.5], [-3.0, 7.0, 7.5]),
        wall("hall_wall_east", [3.0, 0.0, -7.5], [3.5, 7.0, 7.5]),
        wall("west_wing_wall", [-11.5, 0.0, 0.0], [-3.5, 7.0, 0.5]),
        wall("east_wing_wall", [3.5, 0.0, 0.0], [11.5, 7.0, 0.5]),
        // Cellar.
        floor("cellar", Surface::Stone, CELLAR, [-11.5, 11.5], [-7.5, 7.5]),
        solid("wine_racks", [-11.0, -3.0, -7.0], [-6.0, -1.0, -6.0]),
        solid("barrels", [-2.0, -3.0, 4.0], [0.0, -2.0, 6.0]),
        Piece::new(
            "cellar_stair",
            PieceKind::Stair,
            [1.5, -3.0, -7.0],
            [3.0, 0.0, -4.0],
        ),
        // Ground floor.
        floor("library", Surface::Wood, GROUND, [-11.5, -3.5], [-7.5, 0.0]),
        floor(
            "dining_room",
            Surface::Carpet,
            GROUND,
            [-11.5, -3.5],
            [0.5, 7.5],
        ),
        floor("hall", Surface::Stone, GROUND, [-3.0, 3.0], [-7.5, 7.5]),
        floor(
            "stewards_room",
            Surface::Wood,
            GROUND,
            [3.5, 11.5],
            [-7.5, 0.0],
        ),
        floor("kitchen", Surface::Stone, GROUND, [3.5, 11.5], [0.5, 7.5]),
        door("library_door", Open, [-3.5, 0.0, -6.5], [-3.0, 2.5, -5.5]),
        door("dining_door", Open, [-3.5, 0.0, 4.0], [-3.0, 2.5, 5.0]),
        door("steward_door", Open, [3.0, 0.0, -3.5], [3.5, 2.5, -2.5]),
        door("kitchen_hall_door", Open, [3.0, 0.0, 6.0], [3.5, 2.5, 7.0]),
        door("pantry_door", Open, [7.0, 0.0, 0.0], [8.0, 2.5, 0.5]),
        door("front_door", Linked, [-1.0, 0.0, 7.5], [1.0, 2.5, 8.0]),
        door("kitchen_door", Linked, [11.5, 0.0, 3.0], [12.0, 2.5, 4.0]),
        door("garden_doors", Linked, [-8.0, 0.0, -8.0], [-6.0, 2.5, -7.5]),
        Piece::new(
            "main_stair",
            PieceKind::Stair,
            [-3.0, 0.0, -4.5],
            [-1.0, 3.5, 2.5],
        ),
        Piece::new(
            "servants_stair",
            PieceKind::Stair,
            [3.5, 0.0, 1.5],
            [5.5, 3.5, 5.5],
        ),
        solid("library_shelves", [-11.5, 0.0, -6.0], [-11.0, 2.4, -1.0]),
        solid("dining_table", [-9.0, 0.0, 3.0], [-6.0, 0.8, 5.0]),
        solid("steward_desk", [8.0, 0.0, -5.0], [10.0, 0.8, -4.0]),
        solid("kitchen_table", [6.0, 0.0, 3.0], [9.0, 0.9, 4.5]),
        solid("hearth", [8.0, 0.0, 6.5], [10.0, 1.2, 7.5]),
        // Upper floor. Over the hall only the north gallery has a floor.
        slab(
            "bedroom",
            Surface::Carpet,
            UPPER,
            [-11.5, -3.5],
            [-7.5, 0.0],
        ),
        slab(
            "guest_room",
            Surface::Wood,
            UPPER,
            [-11.5, -3.5],
            [0.5, 7.5],
        ),
        slab("gallery", Surface::Wood, UPPER, [-3.0, 3.0], [-7.5, -4.5]),
        slab("study", Surface::Carpet, UPPER, [3.5, 11.5], [-7.5, 0.0]),
        slab("maids_room", Surface::Wood, UPPER, [3.5, 11.5], [0.5, 7.5]),
        slab("balcony", Surface::Stone, UPPER, [4.0, 11.0], [-10.0, -8.0]),
        door("bedroom_door", Open, [-3.5, UPPER, -6.5], [-3.0, 5.6, -5.5]),
        door("guest_door", Open, [-8.0, UPPER, 0.0], [-7.0, 5.6, 0.5]),
        door(
            "study_door",
            Key("study_key"),
            [3.0, UPPER, -6.5],
            [3.5, 5.6, -5.5],
        ),
        door(
            "linen_door",
            Key("study_key"),
            [9.0, UPPER, 0.0],
            [10.0, 5.6, 0.5],
        ),
        Piece::new(
            "study_window",
            PieceKind::Window,
            [7.0, 4.3, -8.0],
            [8.0, 5.5, -7.5],
        ),
        solid("study_desk", [6.0, UPPER, -4.0], [8.0, 4.3, -3.0]),
        solid("study_shelf", [11.0, UPPER, -6.0], [11.5, 5.9, -1.0]),
        solid("bed", [-10.0, UPPER, -6.0], [-8.0, 4.1, -3.0]),
    ]
}

fn links() -> Vec<Link> {
    vec![
        Link::both("front_gate", [0.25, 0.0, 22.25], [0.25, 0.0, 21.25]),
        Link::both("ivy", [-19.75, 0.0, 22.75], [-19.75, 0.0, 21.25]),
        Link::both("walnut_tree", [6.25, 0.0, -13.75], [6.25, UPPER, -9.75]),
        Link::both("study_window", [7.25, UPPER, -8.25], [7.25, UPPER, -7.25]),
        Link::both("kitchen_door", [11.25, 0.0, 3.25], [12.25, 0.0, 3.25]),
        Link::one_way("front_door", [0.25, 0.0, 7.25], [0.25, 0.0, 8.25]),
        Link::one_way("garden_doors", [-7.25, 0.0, -7.25], [-7.25, 0.0, -8.25]),
        Link::one_way("coal_chute", [6.75, 0.0, 10.25], [6.75, CELLAR, 6.75]),
        Link::both("cellar_stair", [2.25, CELLAR, -3.75], [2.25, 0.0, -7.25]),
        Link::both("main_stair", [-2.25, 0.0, 3.25], [-2.25, UPPER, -4.75]),
        Link::both("servants_stair", [4.25, 0.0, 5.75], [4.25, UPPER, 1.25]),
    ]
}

fn lights() -> Vec<LightDef> {
    use LightKind::{Brazier, Candle, Torch};
    // At the mouth of the hearth: inside its solid box the fire would light
    // nothing for the guards.
    let mut hearth = light(5, Brazier, [9.0, 1.0, 6.4]);
    hearth.radius = 6.0;
    vec![
        light(1, Torch, [-2.25, 2.5, 21.25]),
        light(2, Torch, [2.25, 2.5, 21.25]),
        light(3, Torch, [2.0, 2.4, 8.25]),
        light(4, Torch, [12.25, 2.4, 5.0]),
        hearth,
        light(6, Torch, [0.0, 2.4, -7.25]),
        light(7, Candle, [7.5, 4.4, -3.25]),
        light(8, Candle, [-7.75, 4.2, -6.75]),
        light(9, Candle, [-6.0, 1.0, -3.5]),
        light(10, Torch, [0.0, -1.0, -7.25]),
        light(11, Torch, [8.0, 2.8, 22.75]),
        light(12, Candle, [-7.5, 1.2, 4.5]),
        light(13, Torch, [0.0, 5.9, -7.25]),
    ]
}

fn items() -> Vec<ItemDef> {
    use ItemRole::{Bait, Key, Loot, Optional, Target};
    vec![
        item(
            "ham_hock",
            "The Gardener's Ham Hock",
            "Wrapped in a cabbage leaf and labelled 'NOT FOR BRUTUS'. Brutus cannot read.",
            0,
            Bait,
            [-14.6, 0.45, -14.75],
        ),
        item(
            "silver_reliquary",
            "Silver Reliquary Box",
            "Contains one saint's toe, allegedly. Do not open it near food.",
            200,
            Target,
            [7.0, 4.3, -3.5],
        ),
        item(
            "gilded_inkwell",
            "Gilded Inkwell",
            "Gold on the outside, unpaid invoices on the inside.",
            60,
            Loot,
            [6.5, 4.3, -3.25],
        ),
        item(
            "petty_cash",
            "Petty Cash Purse",
            "Labelled 'For Emergencies'. This is one.",
            45,
            Loot,
            [10.9, 4.5, -3.0],
        ),
        item(
            "love_letters",
            "Embarrassing Love Letters",
            "Tied with a pink ribbon. Every page rhymes 'Albrecht' with 'heartache'. Badly.",
            0,
            Optional,
            [-10.9, 1.6, -3.5],
        ),
        item(
            "silver_candlesticks",
            "Silver Candlesticks",
            "A matched pair. Fuchs counts them every Sunday. Next Sunday will be upsetting.",
            70,
            Loot,
            [-7.5, 0.8, 3.25],
        ),
        item(
            "pearl_earring",
            "Single Pearl Earring",
            "Its twin vanished last spring. Frau Fuchs still blames the cat.",
            90,
            Loot,
            [-8.2, 4.1, -4.5],
        ),
        item(
            "saffron_box",
            "Box of Saffron",
            "Worth more than the cook, as the cook is regularly reminded.",
            80,
            Loot,
            [7.5, 0.9, 3.75],
        ),
        item(
            "silver_spoons",
            "Silver Spoons",
            "Six spoons. The seventh is in the soup.",
            35,
            Loot,
            [6.5, 0.9, 4.25],
        ),
        item(
            "rhenish_wine",
            "Bottle of Old Rhenish",
            "Vintage. Possibly vinegar. Either way, expensive.",
            40,
            Loot,
            [-0.2, -2.0, 4.2],
        ),
        item(
            "pewter_tankard",
            "Pewter Tankard",
            "The gardener's. He will assume he drank it.",
            15,
            Loot,
            [-14.0, 0.45, -14.75],
        ),
        item(
            "service_gate_key",
            "Service Gate Key",
            "Found under the flowerpot. It is always under the flowerpot.",
            0,
            Key,
            [16.25, 0.0, 22.75],
        ),
        item(
            "strongbox_key",
            "Strongbox Key",
            "Small, brass and hidden in a slipper. Fuchs trusts nobody, least of all his slippers.",
            0,
            Key,
            [-8.25, 4.1, -5.75],
        ),
        item(
            "study_key",
            "Study Key",
            "Tagged 'STUDY - DO NOT STEAL'. Helpful.",
            0,
            Key,
            [9.0, 0.8, -4.5],
        ),
    ]
}

fn guards() -> Vec<GuardDef> {
    use GuardRole::{Patrol, Sentry, Servant, Sleeper};
    vec![
        guard(
            1,
            "Gustav",
            Sentry,
            &[[-0.75, 0.0, 20.25], [1.25, 0.0, 20.25]],
        ),
        guard(
            2,
            "Henrike",
            Patrol,
            &[
                [-20.25, 0.0, -20.25],
                [20.25, 0.0, -20.25],
                [20.25, 0.0, -15.25],
                [-20.25, 0.0, -15.25],
            ],
        ),
        guard(
            3,
            "Konrad",
            Patrol,
            &[
                [14.25, 0.0, -5.25],
                [22.25, 0.0, -5.25],
                [22.25, 0.0, 18.25],
                [14.25, 0.0, 18.25],
            ],
        ),
        guard(
            4,
            "Bruno",
            Patrol,
            &[[0.25, 0.0, 5.25], [0.25, UPPER, -6.25], [-7.25, 0.0, -3.25]],
        ),
        guard(
            5,
            "Ottilie",
            Servant,
            &[[7.25, 0.0, 5.75], [10.25, 0.0, 1.75], [-4.25, CELLAR, 2.25]],
        ),
        guard(6, "Albrecht Fuchs", Sleeper, &[[-9.25, UPPER, -1.75]]),
    ]
}

fn routes() -> Vec<RouteDef> {
    vec![
        RouteDef {
            id: "garden_tree",
            name: "The Walnut Tree",
            links: vec!["ivy", "walnut_tree", "study_window"],
            keys: vec![],
            no_kill: true,
            no_knockout: true,
        },
        RouteDef {
            id: "service_kitchen",
            name: "The Kitchen Door",
            links: vec!["kitchen_door", "servants_stair"],
            keys: vec!["service_gate_key", "study_key"],
            no_kill: true,
            no_knockout: true,
        },
        RouteDef {
            id: "front_gate",
            name: "Gustav's Gate",
            links: vec![
                "front_gate",
                "coal_chute",
                "cellar_stair",
                "main_stair",
                "front_door",
            ],
            keys: vec!["study_key"],
            no_kill: true,
            no_knockout: false,
        },
    ]
}

/// The mansion level.
pub(super) fn layout() -> Layout {
    Layout {
        name: "The Fuchs Mansion, Linden Row",
        bounds: aabb([-26.0, -4.0, -26.0], [26.0, 12.0, 30.0]),
        pieces: pieces(),
        links: links(),
        lights: lights(),
        guards: guards(),
        animals: vec![
            AnimalDef {
                id: AnimalId(1),
                kind: AnimalKind::Cat,
                name: "Duchess",
                pos: p(-10.25, 0.0, -18.25),
            },
            AnimalDef {
                id: AnimalId(2),
                kind: AnimalKind::Dog,
                name: "Brutus",
                pos: p(21.75, 0.0, -22.25),
            },
        ],
        items: items(),
        spawn: p(-17.75, 0.0, 26.25),
        spawn_yaw: 0.0,
        extraction: aabb([-26.0, -0.5, 24.0], [-23.0, 2.0, 30.0]),
        routes: routes(),
    }
}
