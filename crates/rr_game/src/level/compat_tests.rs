// SPDX-License-Identifier: GPL-3.0-or-later
//! Positions from 0.4.0 saves and routes in today's levels.
//!
//! A 0.4.0 save holds where the player and each guard stood when a job
//! began, and the guards walk the same routes as then. Trees, hedges and
//! fixtures added since must not trap anybody at one of those points. The
//! points below are copied as plain numbers from the `v0.4.0` tag, so a
//! later level edit cannot hide a clash:
//!
//! - the yard: `spawn`, `patrol` and `gate_patrol` of `practice_yard` in
//!   `crates/rr_game/src/level/blueprint.rs` (the training guard starts at
//!   `patrol[0]`);
//! - the missions: `spawn` and every point of each guard's `route` in
//!   `crates/rr_core/src/campaign/mansion.rs` and `warehouse.rs` (each
//!   guard starts at the first point of its route).

use super::blueprint::{Solid, practice_yard};
use crate::bridge;
use crate::collision::{Aabb, SKIN, capsule_box_contact};
use crate::mission_level::{convert, dress};
use crate::player::motor::{MoveParams, Stance};
use bevy::math::Vec3;
use rr_core::campaign::{self, MissionId, chests, plants};
use rr_core::foliage::Plant;

/// Who stood where in 0.4.0: level, person and point, feet position.
const V0_4_0_POINTS: &[(MissionId, &str, [f32; 3])] = &[
    (MissionId::Tutorial, "player spawn", [-16.4, 0.0, -12.0]),
    (MissionId::Tutorial, "patrol 0", [13.0, 0.0, -9.0]),
    (MissionId::Tutorial, "patrol 1", [1.5, 0.0, -9.5]),
    (MissionId::Tutorial, "gate_patrol 0", [-0.5, 0.0, 11.5]),
    (MissionId::Tutorial, "gate_patrol 1", [7.5, 0.0, 8.5]),
    (MissionId::Mansion, "player spawn", [-17.75, 0.0, 26.25]),
    (MissionId::Mansion, "Gustav 0", [-0.75, 0.0, 20.25]),
    (MissionId::Mansion, "Gustav 1", [1.25, 0.0, 20.25]),
    (MissionId::Mansion, "Henrike 0", [-20.25, 0.0, -20.25]),
    (MissionId::Mansion, "Henrike 1", [20.25, 0.0, -20.25]),
    (MissionId::Mansion, "Henrike 2", [20.25, 0.0, -15.25]),
    (MissionId::Mansion, "Henrike 3", [-20.25, 0.0, -15.25]),
    (MissionId::Mansion, "Konrad 0", [14.25, 0.0, -5.25]),
    (MissionId::Mansion, "Konrad 1", [22.25, 0.0, -5.25]),
    (MissionId::Mansion, "Konrad 2", [22.25, 0.0, 18.25]),
    (MissionId::Mansion, "Konrad 3", [14.25, 0.0, 18.25]),
    (MissionId::Mansion, "Bruno 0", [0.25, 0.0, 5.25]),
    (MissionId::Mansion, "Bruno 1", [0.25, 3.5, -6.25]),
    (MissionId::Mansion, "Bruno 2", [-7.25, 0.0, -3.25]),
    (MissionId::Mansion, "Ottilie 0", [7.25, 0.0, 5.75]),
    (MissionId::Mansion, "Ottilie 1", [10.25, 0.0, 1.75]),
    (MissionId::Mansion, "Ottilie 2", [-4.25, -3.0, 2.25]),
    (MissionId::Mansion, "Albrecht Fuchs 0", [-9.25, 3.5, -1.75]),
    (MissionId::Warehouse, "player spawn", [17.75, 0.0, 20.75]),
    (MissionId::Warehouse, "Ewald 0", [9.25, 0.0, 14.25]),
    (MissionId::Warehouse, "Sigrun 0", [-14.25, 0.0, 10.25]),
    (MissionId::Warehouse, "Sigrun 1", [16.25, 0.0, 10.25]),
    (MissionId::Warehouse, "Lorenz 0", [6.75, 0.0, 4.25]),
    (MissionId::Warehouse, "Lorenz 1", [-6.25, 0.0, 4.25]),
    (MissionId::Warehouse, "Lorenz 2", [-10.25, 0.0, 2.75]),
    (MissionId::Warehouse, "Lorenz 3", [-10.25, 4.0, -4.75]),
    (MissionId::Warehouse, "Lorenz 4", [2.75, 4.0, -6.25]),
    (MissionId::Warehouse, "Matthias 0", [-4.25, 8.0, -4.25]),
    (MissionId::Warehouse, "Matthias 1", [2.25, 8.0, -4.25]),
    (MissionId::Warehouse, "Pieter 0", [10.75, 4.0, -4.75]),
    (MissionId::Warehouse, "Pieter 1", [5.25, 4.0, -9.75]),
];

/// Every box that blocks a body when a job starts, named by its source:
/// the scenery, closed doors, tree trunks and chests.
fn colliders(id: MissionId) -> Vec<(&'static str, Aabb)> {
    let scenery = if id == MissionId::Tutorial {
        let bp = practice_yard();
        let solid = bp.solids.iter().filter(|s| s.collide).map(Solid::aabb);
        let doors = bp.doors.iter().map(|d| ("door", d.bounds(0.0)));
        solid
            .chain(bp.blockers.iter().map(|b| b.aabb))
            .map(|b| ("scenery", b))
            .chain(doors)
            .collect::<Vec<_>>()
    } else {
        let layout = campaign::layout(id).expect("a mission has a layout");
        let scene = convert::build_scene(dress::Theme::for_mission(id), &layout);
        scene
            .colliders()
            .into_iter()
            .map(|b| ("scenery", b))
            .collect()
    };
    let trunks = plants(id)
        .iter()
        .filter_map(Plant::trunk)
        .map(|t| {
            let b = Aabb {
                min: bridge::vec3(t.min),
                max: bridge::vec3(t.max),
            };
            ("tree trunk", b)
        })
        .collect::<Vec<_>>();
    let chests = chests(id).into_iter().map(|c| {
        let size = bridge::vec3(c.size());
        let center = bridge::vec3(c.base()) + Vec3::Y * (size.y * 0.5);
        ("chest", Aabb::from_center(center, size * 0.5))
    });
    scenery.into_iter().chain(trunks).chain(chests).collect()
}

#[test]
fn no_0_4_0_route_or_save_point_lies_inside_a_collider() {
    let body = MoveParams::default().capsule(Stance::Standing);
    let lift = Vec3::Y * (SKIN * 4.0);
    let inside = |feet: Vec3, b: &Aabb| {
        capsule_box_contact(feet + lift, body, b).is_some_and(|c| c.depth > SKIN * 2.0)
    };
    let levels = [
        MissionId::Tutorial,
        MissionId::Mansion,
        MissionId::Warehouse,
    ];
    let clashes: Vec<String> = levels
        .into_iter()
        .flat_map(|id| {
            let boxes = colliders(id);
            let points = V0_4_0_POINTS.iter().filter(move |p| p.0 == id);
            points.flat_map(move |&(_, who, [x, y, z])| {
                let feet = Vec3::new(x, y, z);
                let hits = boxes.iter().filter(|(_, b)| inside(feet, b));
                hits.map(|(what, b)| format!("{id}: {who} at {feet} is inside a {what} {b:?}"))
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    assert_eq!(
        clashes,
        Vec::<String>::new(),
        "0.4.0 points inside a 0.5.0 collider"
    );
}
