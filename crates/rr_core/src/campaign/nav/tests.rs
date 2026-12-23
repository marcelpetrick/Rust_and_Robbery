// SPDX-License-Identifier: GPL-3.0-or-later
//! Navigation tests on a tiny hand-made level.
//!
//! The "barn" fixture: a west room and an east room split by a wall with a
//! locked door, and a loft above the east room reached by a ladder.
//!
//! ```text
//!   z=0 +---------+--+-------------+
//!       | spawn   |  |   loft above |
//!       | key     |gate (k1)  gem   |
//!       |         |  |       ladder |
//!   z=6 | exit    |  |              |
//!       +---------+--+-------------+
//!      x=0       4  4.5            10
//! ```

use super::*;
use crate::ai::GuardId;
use crate::animal::AnimalId;
use crate::campaign::layout::{
    AnimalDef, AnimalKind, GuardDef, GuardRole, ItemDef, LightDef, Piece, RouteDef, Surface, aabb,
    p,
};
use crate::light::{LightId, LightKind};

fn floor(id: &'static str, min: [f32; 3], max: [f32; 3]) -> Piece {
    Piece::new(id, PieceKind::Floor(Surface::Wood), min, max)
}

fn item(id: &'static str, role: ItemRole, value: u32, pos: V3) -> ItemDef {
    ItemDef {
        id,
        name: id,
        blurb: "A test item.",
        value,
        role,
        pos,
    }
}

fn route(links: &[&'static str], keys: &[&'static str]) -> RouteDef {
    RouteDef {
        id: "r",
        name: "Test route",
        links: links.to_vec(),
        keys: keys.to_vec(),
        no_kill: true,
        no_knockout: true,
    }
}

fn barn() -> Layout {
    Layout {
        name: "Barn",
        bounds: aabb([0.0, -1.0, 0.0], [10.0, 8.0, 6.0]),
        pieces: vec![
            floor("west", [0.0, -0.2, 0.0], [4.0, 0.0, 6.0]),
            floor("east", [4.5, -0.2, 0.0], [10.0, 0.0, 6.0]),
            floor("loft", [6.0, 2.8, 0.0], [10.0, 3.0, 3.0]),
            Piece::new("mid", PieceKind::Wall, [4.0, 0.0, 0.0], [4.5, 3.0, 6.0]),
            Piece::new(
                "gate",
                PieceKind::Door(DoorAccess::Key("k1")),
                [4.0, 0.0, 2.0],
                [4.5, 2.5, 3.0],
            ),
            Piece::new(
                "ladder",
                PieceKind::Climbable,
                [9.5, 0.0, 4.0],
                [10.0, 3.0, 4.5],
            ),
        ],
        links: vec![Link::both("ladder", [9.25, 0.0, 4.25], [9.25, 3.0, 2.75])],
        lights: vec![LightDef {
            id: LightId(1),
            kind: LightKind::Candle,
            pos: p(1.0, 1.0, 1.0),
            radius: 3.5,
        }],
        guards: vec![GuardDef {
            id: GuardId(1),
            name: "Ulf",
            role: GuardRole::Patrol,
            route: vec![p(1.25, 0.0, 4.25), p(8.25, 3.0, 0.75)],
        }],
        animals: vec![AnimalDef {
            id: AnimalId(1),
            kind: AnimalKind::Cat,
            name: "Mog",
            pos: p(2.25, 0.0, 2.25),
        }],
        items: vec![
            item("k1", ItemRole::Key, 0, p(1.25, 0.0, 1.25)),
            item("gem", ItemRole::Target, 120, p(8.25, 3.0, 1.25)),
            item("cup", ItemRole::Loot, 30, p(7.25, 0.9, 5.25)),
        ],
        spawn: p(0.75, 0.0, 0.75),
        spawn_yaw: 0.0,
        extraction: aabb([0.0, -0.5, 5.0], [1.0, 1.0, 6.0]),
        routes: vec![route(&["ladder"], &["k1"])],
    }
}

fn problems(layout: &Layout) -> Vec<(String, Problem)> {
    check_layout(layout)
        .into_iter()
        .map(|i| (i.subject, i.problem))
        .collect()
}

fn one(subject: &str, problem: Problem) -> Vec<(String, Problem)> {
    vec![(subject.to_owned(), problem)]
}

#[test]
fn grid_samples_floors_walls_doors_and_holes() {
    let barn = barn();
    let g = NavGrid::new(&barn);
    assert_eq!(g.floors(), &[0.0, 3.0]);
    let west = g.node_at(p(0.75, 0.0, 0.75)).unwrap();
    assert_eq!(g.cell(west), Cell::Open);
    assert_eq!(g.center(west), p(0.75, 0.0, 0.75));
    let loft = g.node_at(p(9.75, 3.0, 2.75)).unwrap();
    assert_eq!(g.center(loft), p(9.75, 3.0, 2.75));
    // Wall, door, ladder and a cell without a floor are not free.
    assert_eq!(g.node_at(p(4.25, 0.0, 0.75)), None);
    assert_eq!(g.node_at(p(4.25, 0.0, 2.25)), None);
    assert_eq!(g.node_at(p(9.75, 0.0, 4.25)), None);
    assert_eq!(g.node_at(p(1.25, 3.0, 1.25)), None);
    // Height must match a floor; points outside the grid have no node.
    assert_eq!(g.node_at(p(0.75, 1.0, 0.75)), None);
    assert_eq!(g.node_at(p(-0.25, 0.0, 0.75)), None);
    assert_eq!(g.node_at(p(0.75, 0.0, -0.25)), None);
    assert_eq!(g.node_at(p(10.25, 0.0, 0.75)), None);
    assert_eq!(g.node_at(p(0.75, 0.0, 6.25)), None);
    // The far grid edge itself is outside, like any point past it.
    assert_eq!(g.node_at(p(10.0, 0.0, 0.75)), None);
    // Feet may be up to (but not exactly) 5 cm off the floor.
    assert_eq!(g.node_at(p(0.75, 0.049, 0.75)), Some(west));
    assert_eq!(g.node_at(p(0.75, 0.05, 0.75)), None);
    // A point exactly on a cell edge belongs to the cell above it.
    assert_eq!(g.node_at(p(1.0, 0.0, 1.0)), g.node_at(p(1.25, 0.0, 1.25)));
}

#[test]
fn door_cells_carry_their_access() {
    let barn = barn();
    let g = NavGrid::new(&barn);
    let west = g.node_at(p(3.75, 0.0, 2.25)).unwrap();
    assert_eq!(g.cell(west + 1), Cell::Door(DoorAccess::Key("k1")));
    assert_eq!(g.cell(west + 2), Cell::Open);
}

#[test]
fn stairs_and_hatches_cut_holes_at_their_top() {
    let mut barn = barn();
    barn.pieces.push(Piece::new(
        "trapdoor",
        PieceKind::Hatch,
        [7.0, 2.8, 1.0],
        [7.5, 3.0, 1.5],
    ));
    barn.pieces.push(Piece::new(
        "steps",
        PieceKind::Stair,
        [8.0, 0.0, 1.0],
        [8.5, 3.0, 1.5],
    ));
    let g = NavGrid::new(&barn);
    assert_eq!(g.node_at(p(7.25, 3.0, 1.25)), None);
    assert_eq!(g.node_at(p(8.25, 3.0, 1.25)), None);
    assert!(
        g.node_at(p(7.25, 0.0, 1.25)).is_some(),
        "hatch does not block below"
    );
    assert_eq!(g.node_at(p(8.25, 0.0, 1.25)), None, "stair blocks below");
    assert!(g.node_at(p(7.75, 3.0, 1.25)).is_some());
}

#[test]
fn low_and_high_pieces_do_not_block() {
    let mut barn = barn();
    barn.pieces.push(Piece::new(
        "kerb",
        PieceKind::Solid,
        [1.0, 0.0, 3.0],
        [1.5, 0.4, 3.5],
    ));
    barn.pieces.push(Piece::new(
        "beam",
        PieceKind::Solid,
        [2.0, 1.7, 3.0],
        [2.5, 2.0, 3.5],
    ));
    barn.pieces.push(Piece::new(
        "crate",
        PieceKind::Solid,
        [3.0, 0.39, 3.0],
        [3.5, 0.41, 3.5],
    ));
    barn.pieces.push(Piece::new(
        "lintel",
        PieceKind::Solid,
        [0.0, 1.69, 3.0],
        [0.5, 1.71, 3.5],
    ));
    let g = NavGrid::new(&barn);
    assert!(g.node_at(p(1.25, 0.0, 3.25)).is_some());
    assert!(g.node_at(p(2.25, 0.0, 3.25)).is_some());
    assert_eq!(g.node_at(p(3.25, 0.0, 3.25)), None);
    assert_eq!(g.node_at(p(0.25, 0.0, 3.25)), None);
}

#[test]
fn flood_respects_keys_and_links() {
    let barn = barn();
    let g = NavGrid::new(&barn);
    let start = [g.node_at(barn.spawn).unwrap()];
    let west_only = g.flood(&barn.links, &start, Links::All, &[]);
    assert_eq!(west_only.count(), 8 * 12);
    let with_key = g.flood(&barn.links, &start, Links::Only(&[]), &["k1"]);
    assert_eq!(with_key.count(), 8 * 12 + 2 + (11 * 12 - 1));
    let everything = g.flood(&barn.links, &start, Links::All, &["k1"]);
    assert_eq!(everything.count(), 8 * 12 + 2 + (11 * 12 - 1) + 8 * 6);
    let only_ladder = g.flood(&barn.links, &start, Links::Only(&["ladder"]), &["k1"]);
    assert_eq!(only_ladder, everything);
    let wrong_link = g.flood(&barn.links, &start, Links::Only(&["rope"]), &["k1"]);
    assert_eq!(wrong_link, with_key);
    let loft = g.node_at(p(9.75, 3.0, 2.75)).unwrap();
    assert!(everything.contains(loft));
    assert!(!with_key.contains(loft));
    assert!(everything.any(&[0, loft]));
    assert!(!with_key.any(&[loft]));
    assert_eq!(everything.filter(&[loft, start[0]]), vec![loft, start[0]]);
    assert_eq!(with_key.filter(&[loft, start[0]]), vec![start[0]]);
    // Duplicate starts are fine.
    let twice = g.flood(&barn.links, &[start[0], start[0]], Links::All, &[]);
    assert_eq!(twice, west_only);
}

#[test]
fn link_doors_open_only_through_their_link() {
    let mut barn = barn();
    barn.pieces[4].kind = PieceKind::Door(DoorAccess::Link);
    barn.links
        .push(Link::one_way("gate", [3.75, 0.0, 2.25], [4.75, 0.0, 2.25]));
    let g = NavGrid::new(&barn);
    let start = [g.node_at(barn.spawn).unwrap()];
    let east = g.node_at(p(4.75, 0.0, 2.25)).unwrap();
    assert!(g.flood(&barn.links, &start, Links::All, &[]).contains(east));
    assert!(
        !g.flood(&barn.links, &start, Links::Only(&[]), &["k1"])
            .contains(east)
    );
    // One-way: east cannot get back west.
    assert!(
        !g.flood(&barn.links, &[east], Links::All, &[])
            .contains(start[0])
    );
}

#[test]
fn links_with_a_blocked_end_are_ignored() {
    let mut barn = barn();
    barn.links[0].to = p(1.25, 3.0, 1.25);
    let g = NavGrid::new(&barn);
    let start = [g.node_at(barn.spawn).unwrap()];
    let reach = g.flood(&barn.links, &start, Links::All, &["k1"]);
    assert_eq!(reach.count(), 8 * 12 + 2 + (11 * 12 - 1));
    barn.links[0].to = p(9.25, 3.0, 2.75);
    barn.links[0].from = p(4.25, 0.0, 0.25);
    let g = NavGrid::new(&barn);
    let reach = g.flood(&barn.links, &start, Links::All, &["k1"]);
    assert_eq!(reach.count(), 8 * 12 + 2 + (11 * 12 - 1));
}

#[test]
fn grab_and_zone_nodes() {
    let barn = barn();
    let g = NavGrid::new(&barn);
    // Item on the floor in a corner: cells within 1.2 m.
    let corner = g.grab_nodes(p(0.0, 0.0, 0.0));
    assert_eq!(corner.len(), 4);
    // Item high on a shelf is out of reach; just below the limit is fine.
    let none: Vec<usize> = Vec::new();
    assert_eq!(g.grab_nodes(p(1.25, 2.01, 1.25)), none);
    assert_eq!(g.grab_nodes(p(1.25, 2.0, 1.25)).len(), 21);
    // Below the floor and outside the grid: nothing.
    assert_eq!(g.grab_nodes(p(1.25, -0.5, 1.25)), none);
    assert_eq!(g.grab_nodes(p(-5.0, 0.0, 1.25)), none);
    // Far corner of the grid stays inside the arrays.
    let far = g.grab_nodes(p(9.9, 3.0, 2.9));
    assert!(far.iter().all(|&n| g.center(n).y > 2.0));
    assert_eq!(far.len(), 6);
    // The last cell of the top floor: the search window stays in the grid.
    assert_eq!(g.grab_nodes(p(9.9, 3.0, 5.9)), none);
    let zone = g.zone_nodes(&barn.extraction);
    assert_eq!(zone.len(), 4);
    let high_zone = g.zone_nodes(&aabb([0.0, 1.0, 0.0], [10.0, 2.0, 6.0]));
    assert_eq!(high_zone, none);
    let edge_zone = g.zone_nodes(&aabb([0.5, 0.0, 0.5], [1.0, 0.0, 1.0]));
    assert_eq!(edge_zone, vec![g.node_at(p(0.75, 0.0, 0.75)).unwrap()]);
    let squeezed = [
        aabb([0.75, 0.0, 0.5], [1.0, 0.0, 1.0]),
        aabb([0.5, 0.0, 0.5], [0.75, 0.0, 1.0]),
        aabb([0.5, 0.0, 0.75], [1.0, 0.0, 1.0]),
        aabb([0.5, 0.0, 0.5], [1.0, 0.0, 0.75]),
        aabb([0.5, 0.01, 0.5], [1.0, 1.0, 1.0]),
        aabb([0.5, -1.0, 0.5], [1.0, -0.01, 1.0]),
    ];
    for z in squeezed {
        assert!(g.zone_nodes(&z).is_empty(), "{z:?}");
    }
}

#[test]
fn grab_does_not_reach_through_walls() {
    let mut barn = barn();
    let g = NavGrid::new(&barn);
    let west = g.node_at(p(3.75, 0.0, 5.25)).unwrap();
    let east = g.node_at(p(4.75, 0.0, 5.25)).unwrap();
    // The item lies east of the wall "mid", 1.0 m from the west cell.
    let nodes = g.grab_nodes(p(4.75, 0.9, 5.25));
    assert!(!nodes.contains(&west), "through the wall");
    assert!(nodes.contains(&east));
    // A table is no wall: a hand reaches over it to the item on top.
    barn.pieces.push(Piece::new(
        "table",
        PieceKind::Solid,
        [2.0, 0.0, 2.0],
        [3.0, 0.9, 3.0],
    ));
    let g = NavGrid::new(&barn);
    let beside = g.node_at(p(1.75, 0.0, 2.25)).unwrap();
    assert!(g.grab_nodes(p(2.75, 0.9, 2.25)).contains(&beside));
}

#[test]
fn route_report_follows_keys_and_links() {
    let barn = barn();
    let g = NavGrid::new(&barn);
    let full = check_route(&barn, &g, &barn.routes[0]);
    assert_eq!(
        full,
        RouteReport {
            target: true,
            extraction: true,
            loot: 150,
            keys: vec!["k1"],
        }
    );
    let no_key = check_route(&barn, &g, &route(&["ladder"], &[]));
    assert_eq!(
        no_key,
        RouteReport {
            target: false,
            extraction: false,
            loot: 0,
            keys: vec![],
        }
    );
    let no_ladder = check_route(&barn, &g, &route(&[], &["k1"]));
    assert_eq!(
        no_ladder,
        RouteReport {
            target: false,
            extraction: false,
            loot: 30,
            keys: vec!["k1"],
        }
    );
    let unknown_key = check_route(&barn, &g, &route(&["ladder"], &["k1", "nope"]));
    assert_eq!(unknown_key, full);
}

#[test]
fn route_keys_need_reaching_first() {
    let mut barn = barn();
    // A second key behind the first door opens a cupboard with the cup in it.
    barn.items
        .push(item("k2", ItemRole::Key, 0, p(5.25, 0.0, 0.75)));
    barn.pieces.push(Piece::new(
        "cupboard",
        PieceKind::Door(DoorAccess::Key("k2")),
        [7.0, 0.0, 4.5],
        [7.5, 2.0, 5.0],
    ));
    barn.pieces.push(Piece::new(
        "cupboard_wall",
        PieceKind::Wall,
        [4.5, 0.0, 4.5],
        [9.5, 3.0, 5.0],
    ));
    // Behind the wall, out of reach from the north side.
    barn.items[2].pos = p(7.25, 0.9, 5.75);
    let g = NavGrid::new(&barn);
    let r = check_route(&barn, &g, &route(&["ladder"], &["k2", "k1"]));
    assert_eq!(r.keys, vec!["k1", "k2"]);
    assert_eq!(r.loot, 150);
    let r = check_route(&barn, &g, &route(&["ladder"], &["k1"]));
    assert_eq!(r.loot, 120, "cup stays locked away");
}

#[test]
fn one_way_out_means_no_way_back() {
    let mut barn = barn();
    barn.links[0].one_way = true;
    let g = NavGrid::new(&barn);
    let r = check_route(&barn, &g, &barn.routes[0]);
    assert!(r.target);
    assert!(!r.extraction);
    // Ulf, who patrols up to the loft, cannot get back down either.
    assert_eq!(
        problems(&barn),
        vec![
            ("extraction from gem".to_owned(), Problem::Unreachable),
            ("guard Ulf patrol".to_owned(), Problem::Unreachable),
        ]
    );
}

#[test]
fn spawn_off_the_floor_reaches_nothing() {
    let mut barn = barn();
    barn.spawn = p(4.25, 0.0, 0.75);
    let g = NavGrid::new(&barn);
    let r = check_route(&barn, &g, &barn.routes[0]);
    assert_eq!(
        r,
        RouteReport {
            target: false,
            extraction: false,
            loot: 0,
            keys: vec![],
        }
    );
}

#[test]
fn consistent_fixture_has_no_issues() {
    assert_eq!(problems(&barn()), vec![]);
}

#[test]
fn duplicate_ids_are_reported() {
    let mut barn = barn();
    barn.pieces.push(barn.pieces[0]);
    barn.links.push(barn.links[0]);
    barn.items.push(barn.items[2]);
    barn.lights.push(barn.lights[0]);
    barn.guards.push(barn.guards[0].clone());
    barn.animals.push(barn.animals[0]);
    barn.routes.push(barn.routes[0].clone());
    let found = problems(&barn);
    for subject in [
        "piece west",
        "link ladder",
        "item cup",
        "light 1",
        "guard 1",
        "animal 1",
        "route r",
    ] {
        assert!(
            found.contains(&(subject.to_owned(), Problem::DuplicateId)),
            "{subject}: {found:?}"
        );
    }
    assert_eq!(found.len(), 7, "{found:?}");
}

#[test]
fn points_out_of_bounds_inside_solids_or_off_the_floor() {
    let mut barn = barn();
    barn.spawn = p(0.75, 0.0, -1.0);
    barn.items[2].pos = p(4.25, 1.0, 5.25);
    barn.lights[0].pos = p(1.0, 9.0, 1.0);
    barn.animals[0].pos = p(4.25, 0.0, 0.75);
    barn.guards[0].route[0] = p(20.0, 0.0, 0.0);
    let found = problems(&barn);
    assert!(found.contains(&("spawn".to_owned(), Problem::OutOfBounds)));
    assert!(found.contains(&("item cup".to_owned(), Problem::InsideSolid)));
    assert!(found.contains(&("light 1".to_owned(), Problem::OutOfBounds)));
    assert!(found.contains(&("animal Mog".to_owned(), Problem::NotWalkable)));
    assert!(found.contains(&("guard Ulf waypoint 0".to_owned(), Problem::OutOfBounds)));
    let mut barn = self::barn();
    barn.items[2].pos = p(7.25, 9.0, 5.25);
    barn.spawn = p(0.75, 8.0, 0.75);
    barn.lights[0].pos = p(-1.0, 1.0, 1.0);
    let found = problems(&barn);
    assert!(found.contains(&("item cup".to_owned(), Problem::OutOfBounds)));
    assert!(found.contains(&("spawn".to_owned(), Problem::NotWalkable)));
    assert!(found.contains(&("light 1".to_owned(), Problem::OutOfBounds)));
    // A light inside a wall lights nothing.
    let mut barn = self::barn();
    barn.lights[0].pos = p(4.25, 1.0, 5.25);
    assert_eq!(problems(&barn), one("light 1", Problem::InsideSolid));
    let mut barn = self::barn();
    barn.lights[0].pos = p(1.0, 1.0, 7.0);
    barn.items[2].pos = p(7.25, 0.9, 7.0);
    let found = problems(&barn);
    assert!(found.contains(&("light 1".to_owned(), Problem::OutOfBounds)));
    assert!(found.contains(&("item cup".to_owned(), Problem::OutOfBounds)));
}

#[test]
fn links_must_use_a_linkable_piece_nearby() {
    let mut barn = barn();
    barn.links
        .push(Link::both("rope", [1.25, 0.0, 1.25], [2.25, 0.0, 1.25]));
    barn.links
        .push(Link::both("mid", [3.75, 0.0, 1.25], [4.75, 0.0, 1.25]));
    barn.links[0].from = p(5.25, 0.0, 0.25);
    let found = problems(&barn);
    assert_eq!(
        found,
        vec![
            ("link ladder from".to_owned(), Problem::TooFarFromPiece),
            ("link rope".to_owned(), Problem::UnknownPiece),
            ("link mid".to_owned(), Problem::UnknownPiece),
        ]
    );
    // Exactly 3 m away is still within reach.
    let mut barn = self::barn();
    barn.links[0].from = p(6.5, 0.0, 4.25);
    assert_eq!(problems(&barn), vec![]);
    let mut barn = self::barn();
    barn.links[0].to = p(5.25, 3.0, 0.25);
    barn.pieces[2].min.x = 5.0;
    assert_eq!(
        problems(&barn),
        one("link ladder to", Problem::TooFarFromPiece)
    );
}

#[test]
fn doors_must_join_two_rooms() {
    // A doorway in the middle of one room joins it to itself.
    let mut barn = barn();
    barn.pieces.push(Piece::new(
        "arch",
        PieceKind::Door(DoorAccess::Open),
        [1.0, 0.0, 3.0],
        [2.0, 2.5, 3.5],
    ));
    assert_eq!(
        problems(&barn),
        one("door arch", Problem::DoorNotBetweenRooms)
    );
    // A doorway into a wall leads nowhere.
    let mut barn = self::barn();
    barn.pieces.push(Piece::new(
        "fake",
        PieceKind::Door(DoorAccess::Open),
        [3.5, 0.0, 4.0],
        [4.0, 2.5, 5.0],
    ));
    assert_eq!(
        problems(&barn),
        one("door fake", Problem::DoorNotBetweenRooms)
    );
    // A doorway with only one side on a floor.
    let mut barn = self::barn();
    barn.pieces.push(Piece::new(
        "hatchdoor",
        PieceKind::Door(DoorAccess::Open),
        [7.0, 3.0, 3.0],
        [8.0, 5.0, 3.5],
    ));
    assert_eq!(
        problems(&barn),
        one("door hatchdoor", Problem::DoorNotBetweenRooms)
    );
}

#[test]
fn locked_and_linked_doors_need_keys_and_links() {
    let mut barn = barn();
    barn.pieces[4].kind = PieceKind::Door(DoorAccess::Key("k9"));
    let found = problems(&barn);
    assert!(found.contains(&("door gate".to_owned(), Problem::KeyWithoutItem)));
    let mut barn = self::barn();
    barn.items[0].role = ItemRole::Loot;
    let found = problems(&barn);
    assert!(found.contains(&("door gate".to_owned(), Problem::KeyWithoutItem)));
    let mut barn = self::barn();
    barn.pieces[4].kind = PieceKind::Door(DoorAccess::Link);
    let found = problems(&barn);
    assert!(found.contains(&("door gate".to_owned(), Problem::DoorWithoutLink)));
}

#[test]
fn exactly_one_target() {
    let mut barn = barn();
    barn.items[1].role = ItemRole::Loot;
    assert_eq!(problems(&barn), one("0 targets", Problem::TargetCount));
    let mut barn = self::barn();
    barn.items[2].role = ItemRole::Target;
    assert_eq!(problems(&barn), one("2 targets", Problem::TargetCount));
}

#[test]
fn unreachable_items_exit_and_patrols() {
    let mut barn = barn();
    // A sealed cell in the west room.
    barn.pieces.push(Piece::new(
        "cell",
        PieceKind::Wall,
        [2.0, 0.0, 4.0],
        [4.0, 3.0, 4.5],
    ));
    barn.pieces.push(Piece::new(
        "cell_side",
        PieceKind::Wall,
        [2.0, 0.0, 4.5],
        [2.5, 3.0, 6.0],
    ));
    barn.items[2].pos = p(3.25, 0.0, 5.75);
    barn.extraction = aabb([3.0, -0.5, 5.0], [4.0, 1.0, 6.0]);
    barn.guards[0].route = vec![p(0.75, 0.0, 0.75), p(3.25, 0.0, 5.25)];
    assert_eq!(
        problems(&barn),
        vec![
            ("item cup".to_owned(), Problem::Unreachable),
            ("extraction".to_owned(), Problem::Unreachable),
            ("extraction from gem".to_owned(), Problem::Unreachable),
            ("guard Ulf patrol".to_owned(), Problem::Unreachable),
        ]
    );
}

#[test]
fn a_patrol_must_get_back_to_its_first_point() {
    // The gate lets people east only: a patrol from west to east cannot
    // walk its closing leg home.
    let mut barn = barn();
    barn.pieces[4].kind = PieceKind::Door(DoorAccess::Link);
    barn.links
        .push(Link::one_way("gate", [3.75, 0.0, 2.25], [4.75, 0.0, 2.25]));
    barn.guards[0].route = vec![p(1.25, 0.0, 4.25), p(7.25, 0.0, 4.25)];
    let patrol = ("guard Ulf patrol".to_owned(), Problem::Unreachable);
    assert!(problems(&barn).contains(&patrol), "{:?}", problems(&barn));
    // Once is enough, whichever leg fails.
    barn.guards[0].route.reverse();
    let found = problems(&barn);
    assert_eq!(
        found.iter().filter(|p| **p == patrol).count(),
        1,
        "{found:?}"
    );
    // A single point has no leg to walk.
    barn.guards[0].route.truncate(1);
    assert!(!problems(&barn).contains(&patrol));
}

#[test]
fn patrol_waypoints_off_the_floor_are_reported_once() {
    let mut barn = barn();
    barn.guards[0].route = vec![p(4.25, 0.0, 0.75), p(0.75, 0.0, 0.75)];
    assert_eq!(
        problems(&barn),
        one("guard Ulf waypoint 0", Problem::NotWalkable)
    );
}

#[test]
fn issues_display_subject_and_problem() {
    let issue = Issue {
        subject: "item Brötchen 🥨".to_owned(),
        problem: Problem::Unreachable,
    };
    assert_eq!(issue.to_string(), "item Brötchen 🥨: Unreachable");
}
