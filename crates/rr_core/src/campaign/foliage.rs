// SPDX-License-Identifier: GPL-3.0-or-later
//! Where trees and bushes stand in each level (requirement WISH-027).
//!
//! Plants are static level data, like the layouts. Bushes stand near guard
//! routes so hiding in them pays off; trunks keep clear of every route,
//! door, climb, item and animal.

use crate::foliage::{BushSize, Plant, Species};

use super::MissionId;

/// The trees, bushes and hedges of a level.
pub fn plants(id: MissionId) -> Vec<Plant> {
    match id {
        MissionId::Tutorial => yard(),
        MissionId::Mansion => mansion(),
        MissionId::Warehouse => warehouse(),
    }
}

/// Old Benedikt's yard: a tree on each side, bushes along the west and
/// south walls, where the gate guard turns.
fn yard() -> Vec<Plant> {
    vec![
        Plant::tree(Species::Oak, -15.5, 0.0, 1.5),
        Plant::tree(Species::Birch, 16.0, 0.0, 10.2),
        Plant::bush(BushSize::Large, -18.7, 0.0, -3.0),
        Plant::bush(BushSize::Small, -18.9, 0.0, 4.5),
        Plant::bush(BushSize::Large, 11.0, 0.0, 13.6),
        Plant::bush(BushSize::Small, 5.2, 0.0, 13.9),
        Plant::bush(BushSize::Large, 16.6, 0.0, 13.6),
    ]
}

/// The Fuchs garden: fruit trees, bushes along the clipped north hedge
/// behind Henrike's beat, a loose hedge inside it, and a bush on the west
/// lawn.
fn mansion() -> Vec<Plant> {
    vec![
        Plant::tree(Species::Oak, -19.0, 0.0, -11.5),
        Plant::tree(Species::Birch, 17.0, 0.0, -11.5),
        Plant::tree(Species::Pine, -19.5, 0.0, 4.0),
        Plant::bush(BushSize::Large, -12.0, 0.0, -22.6),
        Plant::bush(BushSize::Small, -4.5, 0.0, -22.8),
        Plant::bush(BushSize::Large, 3.0, 0.0, -22.6),
        Plant::bush(BushSize::Small, 11.5, 0.0, -22.8),
        Plant::hedge(4.0, 10.0, 0.0, -18.9, 0.0),
        Plant::bush(BushSize::Large, -23.6, 0.0, 9.0),
    ]
}

/// The Salt Quay: a scraggly pine and a bush by the alley, a bush where
/// Sigrun turns at the east end.
fn warehouse() -> Vec<Plant> {
    vec![
        Plant::tree(Species::Pine, -17.5, 0.0, 13.0),
        Plant::bush(BushSize::Large, -18.8, 0.0, 16.2),
        Plant::bush(BushSize::Small, 17.6, 0.0, 12.6),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::layout::{Layout, PieceKind};
    use crate::campaign::{chests, layout};
    use crate::foliage::PlantKind;
    use crate::light::Aabb;
    use crate::math::V3;

    /// Room every plant leaves around things people must reach.
    const CLEAR: f32 = 1.0;

    fn grown(b: &Aabb, by: f32) -> Aabb {
        Aabb::new(b.min - V3::new(by, 0.0, by), b.max + V3::new(by, 0.0, by))
    }

    fn overlaps(a: &Aabb, b: &Aabb) -> bool {
        a.min.x < b.max.x
            && b.min.x < a.max.x
            && a.min.y < b.max.y
            && b.min.y < a.max.y
            && a.min.z < b.max.z
            && b.min.z < a.max.z
    }

    fn holds_xz(b: &Aabb, p: V3) -> bool {
        b.min.x <= p.x && p.x <= b.max.x && b.min.z <= p.z && p.z <= b.max.z
    }

    /// Horizontal distance from `p` to the segment `a`..`b`.
    fn to_segment(p: V3, a: V3, b: V3) -> f32 {
        let (ab, ap) = ((b - a).horizontal(), (p - a).horizontal());
        let t = (ap.dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (ap - ab.scale(t)).len()
    }

    fn count(plants: &[Plant], tree: bool) -> usize {
        plants
            .iter()
            .filter(|p| matches!(p.kind, PlantKind::Tree(_)) == tree)
            .count()
    }

    #[test]
    fn every_level_has_trees_and_bushes() {
        let yard = plants(MissionId::Tutorial);
        assert_eq!((count(&yard, true), count(&yard, false)), (2, 5));
        let mansion = plants(MissionId::Mansion);
        assert_eq!((count(&mansion, true), count(&mansion, false)), (3, 6));
        let warehouse = plants(MissionId::Warehouse);
        assert_eq!((count(&warehouse, true), count(&warehouse, false)), (1, 2));
        assert!(
            mansion
                .iter()
                .any(|p| matches!(p.kind, PlantKind::Hedge { .. }))
        );
        for id in MissionId::ALL {
            let mut species: Vec<u32> = plants(id).iter().map(Plant::seed).collect();
            let n = species.len();
            species.sort_unstable();
            species.dedup();
            assert_eq!(species.len(), n, "{id}: two plants share a look");
        }
    }

    /// Plants stand on the ground floor and keep out of everything solid,
    /// every door and climb, items, chests, animals, the start and the exit.
    fn assert_clear(id: MissionId, layout: &Layout) {
        let ground: Vec<Aabb> = layout
            .pieces
            .iter()
            .filter(|p| matches!(p.kind, PieceKind::Floor(_)) && p.max.y.abs() < 1e-3)
            .map(|p| Aabb::new(p.min, p.max))
            .collect();
        let chests = chests(id);
        for plant in plants(id) {
            let foot = plant.footprint();
            assert!(plant.pos.y.abs() < 1e-6, "{plant:?} is off the ground");
            for corner in [foot.min, foot.max, V3::new(foot.min.x, 0.0, foot.max.z)] {
                assert!(
                    ground.iter().any(|g| holds_xz(g, corner)),
                    "{id}: {plant:?} hangs off the floor at {corner:?}"
                );
            }
            for piece in &layout.pieces {
                let solid = piece.kind.blocks() && !matches!(piece.kind, PieceKind::Floor(_));
                let opening = matches!(piece.kind, PieceKind::Door(_) | PieceKind::Window);
                let margin = if opening { CLEAR } else { 0.0 };
                let b = grown(&Aabb::new(piece.min, piece.max), margin);
                assert!(
                    !((solid || opening) && overlaps(&foot, &b)),
                    "{id}: {plant:?} runs into {}",
                    piece.id
                );
            }
            let near = grown(&foot, CLEAR);
            let points = layout
                .items
                .iter()
                .map(|i| (i.id, i.pos))
                .chain(layout.animals.iter().map(|a| (a.name, a.pos)))
                .chain(
                    layout
                        .links
                        .iter()
                        .flat_map(|l| [(l.id, l.from), (l.id, l.to)]),
                )
                .chain(chests.iter().map(|c| (c.id, c.base())))
                .chain([("spawn", layout.spawn)]);
            for (what, p) in points {
                assert!(
                    !holds_xz(&near, p),
                    "{id}: {plant:?} is in the way of {what}"
                );
            }
            assert!(
                !overlaps(&near, &layout.extraction),
                "{id}: {plant:?} blocks the exit"
            );
        }
    }

    #[test]
    fn mission_plants_keep_out_of_the_way() {
        for id in [MissionId::Mansion, MissionId::Warehouse] {
            assert_clear(id, &layout(id).unwrap());
        }
    }

    #[test]
    fn yard_trunks_keep_a_metre_from_the_yard_animals() {
        for plant in plants(MissionId::Tutorial) {
            if plant.trunk().is_none() {
                continue;
            }
            for animal in crate::campaign::animals(MissionId::Tutorial) {
                let d = (plant.pos.x - animal.pos.x).hypot(plant.pos.z - animal.pos.z);
                assert!(d > 1.0, "{plant:?} is {d:.2} m from {}", animal.name);
            }
        }
    }

    #[test]
    fn trunks_keep_clear_of_guard_routes_and_bushes_line_them() {
        for id in [MissionId::Mansion, MissionId::Warehouse] {
            let layout = layout(id).unwrap();
            let legs: Vec<(V3, V3)> = layout
                .guards
                .iter()
                .flat_map(|g| {
                    let n = g.route.len();
                    (0..n).map(move |i| (g.route[i], g.route[(i + 1) % n]))
                })
                .filter(|(a, b)| a.y.abs() < 1e-3 && b.y.abs() < 1e-3)
                .collect();
            let gap = |p: &Plant| {
                legs.iter()
                    .map(|(a, b)| to_segment(p.pos, *a, *b))
                    .fold(f32::INFINITY, f32::min)
            };
            for plant in plants(id) {
                if plant.trunk().is_some() {
                    assert!(gap(&plant) > 1.0 + 0.3, "{id}: {plant:?} on a beat");
                }
            }
            // Somewhere to hide within a few steps of a beat.
            let hides = plants(id)
                .iter()
                .filter(|p| p.cover().is_some() && gap(p) < 4.0)
                .count();
            assert!(hides >= 1, "{id}: no bush near a guard");
        }
        let mansion = plants(MissionId::Mansion);
        let henrike = mansion
            .iter()
            .filter(|p| p.cover().is_some() && p.pos.z < -18.0)
            .count();
        assert_eq!(henrike, 5);
    }

    #[test]
    fn the_segment_distance_helper_measures_on_the_ground() {
        let a = V3::new(0.0, 0.0, 0.0);
        let b = V3::new(4.0, 0.0, 0.0);
        assert!((to_segment(V3::new(2.0, 5.0, 3.0), a, b) - 3.0).abs() < 1e-6);
        assert!((to_segment(V3::new(-3.0, 0.0, 4.0), a, b) - 5.0).abs() < 1e-6);
        assert!((to_segment(V3::new(1.0, 0.0, 1.0), a, a) - 2.0_f32.sqrt()).abs() < 1e-6);
    }
}
