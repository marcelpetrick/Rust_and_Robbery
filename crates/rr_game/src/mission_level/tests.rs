// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the mission levels: the scene data, the player walking through
//! it, and the spawner in a headless app.

use super::convert::{Chute, Ctx, brazier_mount, leaf_yaw, open_leaf, rope_yaw};
use super::convert::{
    Face, build_scene, ends, light_kind, nearest_side, rests_on, runs, stair_direction, step_count,
    surface_kind, top_below,
};
use super::dress::{Facade, Theme, WallStyle};
use super::scene::{MissionScene, SceneProp, aabb, overlaps, v};
use super::*;
use crate::collision::Aabb;
use crate::collision::{CollisionWorld, SKIN};
use crate::level::blueprint::{LevelLayout, LightKind, SurfaceKind, surface_at};
use crate::level::{LevelPlugin, StaticWorld};
use crate::models::{PropKind, build, fixtures};
use crate::player::motor::{Body, LadderVolume, MoveInput, MoveParams, Stance, step};
use crate::textures::stain::Stain;
use crate::textures::{TexturePlugin, TextureSettings};
use bevy::math::Mat4;
use bevy::math::Vec2;
use rr_core::ai::GuardId;
use rr_core::campaign::layout::{
    AnimalDef, AnimalId, AnimalKind, DoorAccess, GuardDef, GuardRole, ItemDef, ItemRole, Layout,
    LightDef, Link, Piece, PieceKind, Surface,
};
use rr_core::light::{LightId, LightKind as CoreLight, LightSource};
use rr_core::math::V3;
use std::f32::consts::{FRAC_PI_2, PI};

const DT: f32 = 1.0 / 60.0;

#[test]
fn mission_ironwork_is_the_worn_iron() {
    use crate::textures::patterns::TextureKind;
    use crate::textures::{GameMaterials, Mat, Source, SurfaceImages, Wear};
    let h = |n: u128| Handle::<Image>::Uuid(bevy::asset::uuid::Uuid::from_u128(n), default());
    let surface = |n: u128| SurfaceImages {
        albedo: h(n),
        normal: h(n + 1),
        orm: h(n + 2),
    };
    let palette = GameMaterials {
        images: TextureKind::ALL
            .into_iter()
            .enumerate()
            .map(|(i, k)| (k, surface(10 * i as u128)))
            .collect(),
        worn: [(
            (Source::Painted(TextureKind::Iron), Wear::Worn),
            surface(900),
        )]
        .into_iter()
        .collect(),
        ..default()
    };
    // Bars, straps and brackets of the missions weather (WISH-088).
    let iron = look_material(Look::Iron, &palette);
    assert_eq!(iron.base_color_texture, Some(h(900)));
    assert_eq!(
        format!("{iron:?}"),
        format!("{:?}", palette.material(Mat::RustyIron))
    );
    assert!((Look::Iron.tile() - Mat::RustyIron.world_size()).abs() < 1e-6);
    // Every other look is as before, lead roofs included.
    for look in Look::ALL.into_iter().filter(|l| *l != Look::Iron) {
        assert_eq!(
            format!("{:?}", look_material(look, &palette)),
            format!("{:?}", look.material_with(&palette.images, &palette.scans)),
            "{look:?}"
        );
    }
}

fn scene(id: MissionId) -> MissionScene {
    build_scene(Theme::for_mission(id), &campaign::layout(id).unwrap())
}

fn world(s: &MissionScene) -> CollisionWorld {
    CollisionWorld::new(s.colliders())
}

fn ladders(s: &MissionScene) -> Vec<LadderVolume> {
    s.ladders
        .iter()
        .map(|l| LadderVolume { bounds: *l })
        .collect()
}

/// Yaw that faces from `from` towards `to`.
fn yaw_towards(from: Vec3, to: Vec3) -> f32 {
    let d = to - from;
    (-d.x).atan2(-d.z)
}

/// Drives the real player motor through a scene.
struct Walker {
    world: CollisionWorld,
    ladders: Vec<LadderVolume>,
    params: MoveParams,
    body: Body,
}

impl Walker {
    fn new(s: &MissionScene, start: Vec3) -> Self {
        let mut w = Self {
            world: world(s),
            ladders: ladders(s),
            params: MoveParams::default(),
            body: Body::at(start + Vec3::Y * 0.05),
        };
        w.idle(0.3);
        w
    }

    fn tick(&mut self, input: MoveInput) {
        step(
            &mut self.body,
            &input,
            &self.world,
            &self.ladders,
            &self.params,
            DT,
        );
    }

    fn idle(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            self.tick(MoveInput {
                crouch: self.body.stance == Stance::Crouching,
                ..MoveInput::default()
            });
        }
    }

    /// Holds one input until `done` or the time runs out.
    fn hold(&mut self, input: MoveInput, seconds: f32, done: impl Fn(&Body) -> bool) -> bool {
        for i in 0..(seconds / DT) as usize {
            let mut this = input;
            this.jump = input.jump && i == 2;
            self.tick(this);
            if done(&self.body) {
                return true;
            }
        }
        false
    }

    /// Walks (or sneaks) straight towards `target` on the ground plane.
    fn go_to(&mut self, x: f32, z: f32, crouch: bool) {
        let target = v(x, 0.0, z);
        for _ in 0..(40.0 / DT) as usize {
            let here = v(self.body.position.x, 0.0, self.body.position.z);
            if here.distance(target) < 0.08 {
                self.idle(0.3);
                return;
            }
            let slow = here.distance(target) < 0.5;
            self.tick(MoveInput {
                axis: Vec2::Y * if slow { 0.5 } else { 1.0 },
                yaw: yaw_towards(here, target),
                crouch,
                ..MoveInput::default()
            });
        }
        panic!(
            "could not reach ({x}, {z}), stuck at {}",
            self.body.position
        );
    }
}

fn forward(yaw: f32) -> MoveInput {
    MoveInput {
        axis: Vec2::Y,
        yaw,
        ..MoveInput::default()
    }
}

#[test]
fn both_missions_build_complete_scenes() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let layout = campaign::layout(id).unwrap();
        let s = scene(id);
        assert!(s.colliders().len() > 100, "{id}");
        assert_eq!(s.lights.len(), layout.lights.len());
        let flames = s
            .props
            .iter()
            .filter(|p| matches!(p, SceneProp::Flame { .. }))
            .count();
        assert_eq!(flames, s.lights.len());
        let doors = layout
            .pieces
            .iter()
            .filter(|p| matches!(p.kind, PieceKind::Door(_)))
            .count();
        assert_eq!(s.doors.len(), doors);
        for d in &s.doors {
            assert_eq!(
                d.blocker.is_none(),
                d.access == DoorAccess::Open,
                "{}",
                d.id
            );
            assert_eq!(d.open, d.access == DoorAccess::Open);
        }
        assert_eq!(s.layout.name, layout.name);
        assert_eq!(s.layout.spawn, to_v(layout.spawn));
        assert!((s.layout.spawn_yaw - layout.spawn_yaw).abs() < 1e-6);
        assert_eq!(s.layout.exit, s.extraction);
        assert_eq!(s.items.len(), layout.items.len());
        assert_eq!(s.guards.len(), layout.guards.len());
        assert_eq!(s.animals.len(), layout.animals.len());
        // Every item lies at a spot: keys and documents can be taken too.
        let ids: Vec<&str> = s.layout.spots.iter().map(|(id, _)| id.as_str()).collect();
        let expected: Vec<&str> = layout.items.iter().map(|i| i.id).collect();
        assert_eq!(ids, expected);
        assert!(layout.items.iter().any(|i| i.role == ItemRole::Key));
        assert!(s.layout.interior.contains(s.layout.spawn));
        // Colliders are never rotated and never degenerate.
        for b in s.boxes.iter().filter(|b| b.collide) {
            assert_eq!(b.rotation, Quat::IDENTITY);
            assert!(b.half.min_element() > 0.0, "{b:?}");
        }
        for b in &s.boxes {
            assert!(b.half.min_element() > 0.0, "{b:?}");
        }
    }
    let m = scene(MissionId::Mansion);
    assert_eq!(m.ladders.len(), 3, "ivy on both sides and the walnut tree");
    assert_eq!(m.windows.len(), 1);
    let w = scene(MissionId::Warehouse);
    assert_eq!(w.ladders.len(), 2, "drainpipe and skylight rope");
    assert_eq!(w.windows, Vec::<super::scene::SceneWindow>::new());
}

#[test]
fn wall_torches_sit_in_their_bracket_arms() {
    use super::look::Look;
    use crate::models::PropKind;
    use crate::models::props::{TORCH_FLAME_DROP, TORCH_SOCKET};
    let mut held = 0;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        for p in &s.props {
            let SceneProp::Model {
                kind: PropKind::Torch { .. },
                at,
                ..
            } = p
            else {
                continue;
            };
            let flame = at + v(0.0, TORCH_FLAME_DROP, 0.0);
            assert!(s.lights.iter().any(|l| l.position == flame), "{id}: {at}");
            // An iron arm reaches the handle and overlaps the socket, or a
            // pole carries the torch.
            let (low, high) = (at.y + TORCH_SOCKET[0], at.y + TORCH_SOCKET[1]);
            let arm = s.boxes.iter().any(|b| {
                let a = b.aabb();
                b.look == Some(Look::Iron)
                    && !b.collide
                    && a.min.x - 1e-4 <= at.x
                    && at.x <= a.max.x + 1e-4
                    && a.min.z - 1e-4 <= at.z
                    && at.z <= a.max.z + 1e-4
                    && a.min.y < high
                    && low < a.max.y
            });
            let pole = s.props.iter().any(|q| {
                matches!(q, SceneProp::Cylinder { center, look: Look::OakDark, .. }
                    if (center.x - at.x).abs() < 1e-4 && (center.z - at.z).abs() < 1e-4)
            });
            assert!(arm || pole, "{id}: the torch at {at} hangs in the air");
            held += usize::from(arm);
        }
    }
    assert!(held > 0, "some torches hang on walls");
}

#[test]
fn torch_brackets_and_poles_cast_no_shadow_and_the_rest_does() {
    use super::look::Look;
    use crate::collision::Aabb;
    use crate::models::PropKind;
    use crate::models::props::{TORCH_FLAME_DROP, TORCH_SOCKET};
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let torches: Vec<Vec3> = s
            .props
            .iter()
            .filter_map(|p| match p {
                SceneProp::Model {
                    kind: PropKind::Torch { .. },
                    at,
                    ..
                } => Some(*at),
                _ => None,
            })
            .collect();
        assert!(!torches.is_empty(), "{id}");
        let flames: Vec<Vec3> = torches
            .iter()
            .map(|at| *at + v(0.0, TORCH_FLAME_DROP, 0.0))
            .collect();
        // A bracket's wall plate may be 0.8 m from the torch (`nearest_side`).
        let near_a_flame = |a: Aabb| {
            flames
                .iter()
                .any(|f| f.clamp(a.min, a.max).distance(*f) < 1.0)
        };
        // Every arm that holds a torch casts no shadow.
        for at in &torches {
            let (low, high) = (at.y + TORCH_SOCKET[0], at.y + TORCH_SOCKET[1]);
            for b in &s.boxes {
                let a = b.aabb();
                let arm = b.look == Some(Look::Iron)
                    && !b.collide
                    && a.min.x - 1e-4 <= at.x
                    && at.x <= a.max.x + 1e-4
                    && a.min.z - 1e-4 <= at.z
                    && at.z <= a.max.z + 1e-4
                    && a.min.y < high
                    && low < a.max.y;
                if arm {
                    assert!(!b.casts_shadow, "{id}: {b:?}");
                }
            }
        }
        // Only iron fittings near a torch flame are without shadow.
        let mut fittings = 0;
        for b in &s.boxes {
            if !b.casts_shadow {
                assert_eq!(b.look, Some(Look::Iron), "{id}: {b:?}");
                assert!(!b.collide && near_a_flame(b.aabb()), "{id}: {b:?}");
                fittings += 1;
            }
        }
        assert!(fittings > 0, "{id}");
        // Only a pole right under a torch is a cylinder without shadow.
        for p in &s.props {
            if let SceneProp::Cylinder {
                center,
                look,
                casts_shadow,
                ..
            } = p
            {
                let under = torches
                    .iter()
                    .any(|at| (center.x - at.x).abs() < 1e-4 && (center.z - at.z).abs() < 1e-4);
                assert_eq!(
                    *casts_shadow,
                    !(under && *look == Look::OakDark),
                    "{id}: {p:?}"
                );
            }
        }
    }
}

#[test]
fn lamp_fittings_spawn_without_shadow() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let mut app = headless(id);
        let s = app.world().resource::<MissionLevel>().scene.clone();
        let boxes = s
            .boxes
            .iter()
            .filter(|b| b.look.is_some() && !b.casts_shadow)
            .count();
        let poles = s
            .props
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    SceneProp::Cylinder {
                        casts_shadow: false,
                        ..
                    }
                )
            })
            .count();
        let world = app.world_mut();
        let spawned = world
            .query_filtered::<(), (
                With<Mesh3d>,
                With<bevy::light::NotShadowCaster>,
                With<MissionGeometry>,
                Without<ChildOf>,
                // Stains and rubble are counted by the_signs_of_age_only_draw,
                // the rolls of the lead roof by the_rolls_of_the_lead_roof_only_draw.
                Without<MissionWear>,
                Without<LeadSeams>,
            )>()
            .iter(world)
            .count();
        assert!(boxes > 0, "{id}");
        assert_eq!(spawned, boxes + poles, "{id}");
    }
}

fn to_v(p: V3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

/// A point lies on walkable ground: something's top is right under it,
/// and a body of `radius` and `height` fits there.
fn assert_stands(
    w: &CollisionWorld,
    boxes: &[crate::collision::Aabb],
    p: Vec3,
    radius: f32,
    height: f32,
    what: &str,
) {
    assert!(rests_on(boxes, p), "{what} floats at {p}");
    let body = crate::collision::Capsule { radius, height };
    assert!(
        !w.overlaps(p + Vec3::Y * (SKIN * 4.0), body),
        "{what} is inside a collider at {p}"
    );
}

#[test]
fn every_marker_stands_on_a_floor_and_in_free_space() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let w = world(&s);
        let boxes = s.colliders();
        assert_stands(&w, &boxes, s.layout.spawn, 0.3, 1.75, "spawn");
        let exit = s.extraction.center();
        assert!(
            rests_on(&boxes, v(exit.x, 0.0, exit.z)),
            "{id}: extraction has no floor"
        );
        for item in &s.items {
            let p = to_v(item.pos);
            assert_stands(&w, &boxes, p, 0.03, 0.05, item.id);
        }
        for g in &s.guards {
            for p in &g.route {
                assert_stands(&w, &boxes, to_v(*p), 0.3, 1.75, g.name);
            }
        }
        for a in &s.animals {
            let (r, h) = match a.kind {
                AnimalKind::Cat => (0.15, 0.3),
                AnimalKind::Dog => (0.3, 0.7),
            };
            assert_stands(&w, &boxes, to_v(a.pos), r, h, a.name);
        }
    }
}

#[test]
fn plants_stand_clear_of_the_scenery() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        let boxes: Vec<crate::collision::Aabb> = s
            .colliders()
            .into_iter()
            .filter(|b| b.max.y > 0.05)
            .collect();
        let plants = rr_core::campaign::plants(id);
        assert_ne!(plants.len(), 0);
        for plant in plants {
            let f = plant.footprint();
            let (lo, hi) = (to_v(f.min), to_v(f.max));
            for b in &boxes {
                let hit = b.min.cmplt(hi).all() && b.max.cmpgt(lo).all();
                assert!(!hit, "{id}: {plant:?} runs into {b:?}");
            }
            assert!(
                rests_on(&s.colliders(), to_v(plant.pos)),
                "{id}: {plant:?} floats"
            );
        }
    }
}

#[test]
fn the_garden_wall_hedges_are_clipped_models_on_solid_blockers() {
    let s = scene(MissionId::Mansion);
    let hedges: Vec<(f32, Vec3, f32)> = s
        .props
        .iter()
        .filter_map(|p| match p {
            SceneProp::Model {
                kind: crate::models::PropKind::ClippedHedge { size },
                at,
                yaw,
            } => {
                // As high and as deep as the blocker under it.
                assert!((size.y - 1.3).abs() < 1e-4, "{size}");
                assert!((size.z - 0.7).abs() < 1e-4, "{size}");
                Some((size.x, *at, *yaw))
            }
            _ => None,
        })
        .collect();
    // The loose, walk-in hedge is a plant, never a scene model.
    assert!(!s.props.iter().any(|p| matches!(
        p,
        SceneProp::Model {
            kind: crate::models::PropKind::LooseHedge { .. },
            ..
        }
    )));
    // 49.8 m along the north wall and 15.25 m along the west wall.
    assert_eq!(hedges.len(), 10 + 4);
    let north: f32 = hedges.iter().filter(|h| h.2 == 0.0).map(|h| h.0).sum();
    let west: f32 = hedges.iter().filter(|h| h.2 != 0.0).map(|h| h.0).sum();
    assert!((north - 49.8).abs() < 1e-3, "{north}");
    assert!((west - 15.25).abs() < 1e-3, "{west}");
    assert!(
        hedges
            .iter()
            .all(|h| h.0 <= super::dress::HEDGE_SEGMENT + 1e-4)
    );
    let w = world(&s);
    let body = crate::collision::Capsule {
        radius: 0.3,
        height: 1.75,
    };
    for (_, at, _) in &hedges {
        assert!(
            w.overlaps(*at + Vec3::Y * 0.1, body),
            "hedge at {at} is soft"
        );
    }
}

#[test]
fn surfaces_follow_the_rooms() {
    let s = scene(MissionId::Mansion);
    let at = |x: f32, y: f32, z: f32| surface_at(&s.zones, v(x, y, z));
    assert_eq!(at(0.0, 0.0, 26.0), SurfaceKind::Cobble);
    assert_eq!(at(-20.0, 0.0, -10.0), SurfaceKind::Grass);
    assert_eq!(at(-7.0, 0.0, -12.0), SurfaceKind::Gravel);
    assert_eq!(at(20.0, 0.0, 0.0), SurfaceKind::Earth);
    assert_eq!(at(0.0, 0.0, 0.0), SurfaceKind::Stone);
    assert_eq!(at(-7.0, 0.0, -3.0), SurfaceKind::Wood);
    assert_eq!(at(-7.0, 0.0, 6.0), SurfaceKind::Carpet);
    assert_eq!(at(7.0, 3.5, -3.0), SurfaceKind::Carpet);
    assert_eq!(at(-2.0, 1.5, -1.0), SurfaceKind::Wood, "main stair");
    assert_eq!(at(2.25, -1.5, -5.5), SurfaceKind::Stone, "cellar stair");
    let w = scene(MissionId::Warehouse);
    assert_eq!(surface_at(&w.zones, v(0.0, 8.0, 0.0)), SurfaceKind::Stone);
    assert_eq!(surface_at(&w.zones, v(0.0, 0.0, 15.0)), SurfaceKind::Stone);
    assert_eq!(surface_at(&w.zones, v(0.0, 0.0, 0.0)), SurfaceKind::Wood);
}

#[test]
fn the_player_walks_from_the_street_up_the_mansion_stairs() {
    let s = scene(MissionId::Mansion);
    let mut w = Walker::new(&s, s.layout.spawn);
    assert!(w.body.grounded, "spawn is not on the ground");
    // Over the wall by the ivy.
    w.go_to(-20.0, 23.4, false);
    assert!(
        w.hold(forward(0.0), 8.0, |b| b.grounded && b.position.y > 3.4),
        "could not climb the ivy: {}",
        w.body.position
    );
    let back = MoveInput {
        axis: Vec2::NEG_Y,
        yaw: PI,
        ..MoveInput::default()
    };
    assert!(
        w.hold(back, 8.0, |b| b.grounded
            && b.position.y.abs() < 0.05
            && b.position.z < 21.0),
        "could not climb down into the lawn: {}",
        w.body.position
    );
    // Across the court and down the coal chute.
    w.go_to(-14.0, 12.0, false);
    w.go_to(6.5, 11.0, false);
    w.go_to(6.5, 9.0, true);
    assert!(
        w.hold(MoveInput::default(), 3.0, |b| b.grounded
            && b.position.y < -2.9),
        "did not drop down the chute: {}",
        w.body.position
    );
    w.idle(0.5);
    // Through the cellar and up the cellar stair.
    w.go_to(6.5, 6.8, false);
    w.go_to(2.25, -3.4, false);
    assert!(
        w.hold(forward(0.0), 8.0, |b| b.grounded
            && b.position.y > -0.05
            && b.position.z < -6.8),
        "stuck on the cellar stair: {}",
        w.body.position
    );
    // Across the hall and up the main stair to the gallery.
    w.go_to(0.0, -6.0, false);
    w.go_to(0.0, 3.4, false);
    w.go_to(-2.0, 3.4, false);
    assert!(
        w.hold(forward(0.0), 8.0, |b| b.grounded
            && b.position.y > 3.45
            && b.position.z < -4.8),
        "stuck on the main stair: {}",
        w.body.position
    );
    assert!((w.body.position.y - 3.5).abs() < 0.05);
    assert_eq!(surface_at(&s.zones, w.body.position), SurfaceKind::Wood);
}

#[test]
fn the_walnut_tree_and_the_window_lead_into_the_study() {
    let s = scene(MissionId::Mansion);
    let mut w = Walker::new(&s, v(6.5, 0.0, -14.2));
    let south = forward(PI);
    assert!(
        w.hold(south, 8.0, |b| b.grounded && b.position.y > 3.4),
        "could not climb the tree: {}",
        w.body.position
    );
    assert!(
        w.hold(south, 4.0, |b| b.grounded && b.position.z > -9.6),
        "could not walk the bough: {}",
        w.body.position
    );
    assert!((w.body.position.y - 3.5).abs() < 0.05);
    w.go_to(7.5, -8.4, false);
    let mantle = MoveInput {
        jump: true,
        crouch: true,
        ..south
    };
    assert!(
        w.hold(mantle, 2.0, |b| b.grounded && b.position.y > 4.2),
        "could not get onto the sill: {}",
        w.body.position
    );
    let sneak = MoveInput {
        crouch: true,
        ..south
    };
    assert!(
        w.hold(sneak, 4.0, |b| b.grounded
            && (b.position.y - 3.5).abs() < 0.05
            && b.position.z > -7.0),
        "could not get into the study: {}",
        w.body.position
    );
    assert_eq!(surface_at(&s.zones, w.body.position), SurfaceKind::Carpet);
}

#[test]
fn stairs_leave_the_foot_room_on_every_tread() {
    // Shallow stairs: risers of about 0.2 m.
    assert_eq!(step_count(3.5, 7.0), 18, "main stair");
    assert_eq!(step_count(4.0, 6.0), 20, "warehouse stair");
    // Steep stairs: risers taller than the foot's radius.
    assert_eq!(step_count(3.5, 4.0), 11, "servants' stair");
    assert_eq!(step_count(3.0, 3.0), 9, "cellar stair");
}

#[test]
fn every_stair_walks_up_and_down() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let layout = campaign::layout(id).unwrap();
        let s = scene(id);
        for stair in layout.pieces.iter().filter(|p| p.kind == PieceKind::Stair) {
            let (low, high) = ends(super::convert::link(&layout, stair.id).unwrap());
            for (from, to) in [(low, high), (high, low)] {
                for speed in [1.0, 0.5] {
                    let mut w = Walker::new(&s, from);
                    let mut input = forward(yaw_towards(from, to));
                    input.axis *= speed;
                    let flat = v(to.x - from.x, 0.0, to.z - from.z);
                    let arrived = w.hold(input, 8.0, |b| {
                        b.grounded
                            && (b.position.y - to.y).abs() < 0.05
                            && (b.position - from).dot(flat.normalize()) > flat.length() - 0.3
                    });
                    assert!(
                        arrived,
                        "{id} {}: stuck at {} on the way to {to}",
                        stair.id, w.body.position
                    );
                }
            }
        }
    }
}

#[test]
fn railings_and_closed_doors_hold_the_player() {
    let s = scene(MissionId::Mansion);
    // Walking off the gallery edge into the hall is stopped by the railing.
    let mut w = Walker::new(&s, v(1.0, 3.5, -6.0));
    w.hold(forward(PI), 3.0, |_| false);
    assert!(
        (w.body.position.y - 3.5).abs() < 0.05,
        "{}",
        w.body.position
    );
    // The barred front gate stops a walk from the street.
    let mut w = Walker::new(&s, v(0.0, 0.0, 24.0));
    w.hold(forward(0.0), 3.0, |_| false);
    assert!(w.body.position.z > 22.0, "{}", w.body.position);
    // An open door lets the player through.
    let mut w = Walker::new(&s, v(-1.5, 0.0, -6.0));
    w.hold(forward(FRAC_PI_2), 3.0, |b| b.position.x < -4.5);
    assert!(w.body.position.x < -4.5, "{}", w.body.position);
}

#[test]
fn the_warehouse_stair_drainpipe_and_rope_work() {
    let s = scene(MissionId::Warehouse);
    let mut w = Walker::new(&s, v(-10.0, 0.0, 3.0));
    assert!(
        w.hold(forward(0.0), 8.0, |b| b.grounded
            && b.position.y > 3.95
            && b.position.z < -4.3),
        "stuck on the stair: {}",
        w.body.position
    );
    // Up the drainpipe onto the roof.
    let mut w = Walker::new(&s, v(-13.0, 0.0, 0.25));
    assert!(
        w.hold(forward(-FRAC_PI_2), 10.0, |b| b.grounded
            && b.position.y > 7.9),
        "could not climb the drainpipe: {}",
        w.body.position
    );
    // From the office floor up the rope and out through the skylight.
    let mut w = Walker::new(&s, v(7.6, 4.0, -8.0));
    assert!(
        w.hold(forward(FRAC_PI_2), 10.0, |b| b.grounded
            && b.position.y > 7.9),
        "could not climb the rope: {}",
        w.body.position
    );
}

/// A tiny layout that uses every fallback of the converter.
fn odd_layout() -> Layout {
    let pieces = vec![
        Piece::new(
            "yard",
            PieceKind::Floor(Surface::Earth),
            [-10.0, -0.2, -10.0],
            [10.0, 0.0, 10.0],
        ),
        Piece::new(
            "loft",
            PieceKind::Floor(Surface::Wood),
            [0.0, 2.5, -10.0],
            [10.0, 3.0, -5.0],
        ),
        Piece::new(
            "roof",
            PieceKind::Floor(Surface::Lead),
            [-10.0, 5.5, 5.0],
            [-5.0, 6.0, 10.0],
        ),
        Piece::new(
            "wall",
            PieceKind::Wall,
            [-10.0, 0.0, -10.5],
            [10.0, 3.0, -10.0],
        ),
        Piece::new(
            "post_wall",
            PieceKind::Wall,
            [-6.0, 0.0, 0.0],
            [-5.5, 2.0, 4.0],
        ),
        Piece::new(
            "gap",
            PieceKind::Door(DoorAccess::Key("k")),
            [-2.0, 0.0, -10.5],
            [-1.0, 2.0, -10.0],
        ),
        Piece::new(
            "pane",
            PieceKind::Window,
            [3.0, 1.0, -10.5],
            [4.0, 2.0, -10.0],
        ),
        Piece::new(
            "ladderless",
            PieceKind::Stair,
            [0.0, 0.0, -5.0],
            [1.0, 3.0, -2.0],
        ),
        Piece::new("trap", PieceKind::Hatch, [2.0, 2.5, -8.0], [3.0, 3.0, -7.0]),
        Piece::new("pit", PieceKind::Hatch, [-3.0, -0.2, 3.0], [-2.0, 0.0, 4.0]),
        Piece::new("oak", PieceKind::Tree, [5.0, 0.0, 5.0], [6.0, 6.0, 6.0]),
        Piece::new(
            "vine",
            PieceKind::Climbable,
            [-5.5, 0.0, 1.0],
            [-5.0, 2.0, 1.5],
        ),
        Piece::new(
            "pole",
            PieceKind::Climbable,
            [8.0, 0.0, 8.0],
            [8.5, 4.0, 8.5],
        ),
        Piece::new("box", PieceKind::Solid, [7.0, 0.0, -2.0], [8.0, 1.0, -1.0]),
    ];
    let light = |id, kind, pos: [f32; 3]| LightDef {
        id: LightId(id),
        kind,
        pos: V3::new(pos[0], pos[1], pos[2]),
        radius: 3.0,
    };
    Layout {
        name: "Odd Yard",
        bounds: rr_core::light::Aabb::new(V3::new(-10.0, -1.0, -11.0), V3::new(10.0, 8.0, 10.0)),
        pieces,
        links: vec![Link::one_way("pit", [-2.5, 0.0, 6.0], [-2.5, -3.0, 9.0])],
        lights: vec![
            light(1, CoreLight::Moon, [0.0, 1.0, 0.0]),
            light(2, CoreLight::Torch, [0.0, 2.5, 0.0]),
            light(3, CoreLight::Candle, [2.0, 1.0, 2.0]),
        ],
        guards: vec![GuardDef {
            id: GuardId(1),
            name: "Odo",
            role: GuardRole::Sentry,
            route: vec![V3::new(-8.0, 0.0, 8.0)],
        }],
        animals: vec![AnimalDef {
            id: AnimalId(1),
            kind: AnimalKind::Cat,
            name: "Mog",
            pos: V3::new(-8.0, 0.0, 6.0),
        }],
        items: vec![ItemDef {
            id: "trinket",
            name: "Trinket",
            blurb: "Shiny.",
            value: 5,
            role: ItemRole::Loot,
            pos: V3::new(-8.0, 0.8, -6.0),
        }],
        spawn: V3::new(0.0, 0.0, 6.0),
        spawn_yaw: 0.0,
        extraction: rr_core::light::Aabb::new(V3::new(8.0, 0.0, 0.0), V3::new(9.0, 2.0, 1.0)),
        routes: Vec::new(),
    }
}

#[test]
fn odd_layouts_fall_back_gracefully() {
    let s = build_scene(Theme::Plain, &odd_layout());
    // No moon light; a pole for the torch, a stand for the candle.
    assert_eq!(s.lights.len(), 2);
    // Stairs without a link climb north; the hatch without a wall gets no
    // tunnel; the tree without a link has no bough.
    assert!(s.ladders.len() >= 3);
    let boxes = s.colliders();
    // The floating trinket got a plinth.
    assert!(rests_on(&boxes, v(-8.0, 0.8, -6.0)));
    assert_eq!(s.windows.len(), 1);
    assert_eq!(s.doors[0].id, "gap");
    assert!(s.doors[0].blocker.is_some());
    assert_eq!(s.layout.patrol, Vec::<bevy::math::Vec3>::new());
    assert_eq!(
        s.layout.spots.iter().map(|(_, p)| *p).collect::<Vec<_>>(),
        vec![v(-8.0, 0.8, -6.0)]
    );
}

/// A small layout that runs the converter's passes along the other axis and
/// towards the other side than the missions do.
fn turned_layout() -> Layout {
    let floor = |id, s, min, max| Piece::new(id, PieceKind::Floor(s), min, max);
    let wall = |id, min, max| Piece::new(id, PieceKind::Wall, min, max);
    let tree = |id, min, max| Piece::new(id, PieceKind::Tree, min, max);
    let hatch = |id, min, max| Piece::new(id, PieceKind::Hatch, min, max);
    Layout {
        name: "Turned Yard",
        bounds: rr_core::light::Aabb::new(V3::new(-13.0, -4.0, -13.0), V3::new(15.0, 8.0, 12.0)),
        pieces: vec![
            floor(
                "yard",
                Surface::Earth,
                [-12.0, -0.2, -12.0],
                [14.0, 0.0, 12.0],
            ),
            floor("loft", Surface::Wood, [-2.0, 2.5, 4.0], [4.0, 3.0, 10.0]),
            floor(
                "deck_a",
                Surface::Wood,
                [-5.0, 3.5, -5.0],
                [-2.0, 4.0, -2.0],
            ),
            floor("deck_b", Surface::Wood, [-5.0, 3.5, 0.0], [-2.0, 4.0, 2.0]),
            floor("deck_c", Surface::Wood, [7.0, 3.5, -2.0], [9.0, 4.0, 0.0]),
            floor("deck_d", Surface::Wood, [3.0, 3.5, -1.0], [6.0, 4.0, 1.0]),
            wall("house_east", [7.5, -3.2, 6.0], [8.0, 3.0, 11.0]),
            wall("cellar_wall", [4.0, -3.2, 9.0], [7.5, 3.0, 9.5]),
            wall("kerb", [12.0, 0.0, 4.0], [12.5, 1.0, 8.0]),
            hatch("chute", [8.5, -0.2, 7.0], [9.5, 0.0, 8.0]),
            hatch("drop_e", [-1.0, 2.5, 5.0], [0.0, 3.0, 6.0]),
            hatch("drop_n", [2.0, 2.5, 7.0], [3.0, 3.0, 8.0]),
            Piece::new(
                "steps",
                PieceKind::Stair,
                [0.0, 0.0, -8.0],
                [3.0, 3.0, -7.0],
            ),
            tree("elm", [-8.0, 0.0, -4.0], [-7.0, 6.0, -3.0]),
            tree("ash", [4.0, 0.0, -4.0], [5.0, 6.0, -3.0]),
            tree("yew", [-8.0, 0.0, 4.0], [-7.0, 6.0, 5.0]),
            Piece::new(
                "creeper",
                PieceKind::Climbable,
                [12.5, 1.0, 5.0],
                [13.0, 4.0, 6.0],
            ),
            Piece::new(
                "east_pane",
                PieceKind::Window,
                [11.5, 1.0, 0.0],
                [12.0, 2.0, 1.0],
            ),
        ],
        links: vec![
            Link::one_way("chute", [10.25, 0.0, 7.5], [6.75, -3.0, 7.5]),
            Link::both("drop_e", [-0.5, 0.0, 5.5], [1.5, 3.0, 5.5]),
            Link::both("drop_n", [2.5, 0.0, 7.5], [2.5, 3.0, 5.5]),
            Link::both("steps", [-0.5, 0.0, -7.5], [3.5, 3.0, -7.5]),
            Link::both("elm", [-9.5, 0.0, -3.5], [-5.0, 4.0, -3.5]),
            Link::both("ash", [6.5, 0.0, -3.5], [4.5, 4.0, -1.0]),
            Link::both("yew", [-7.5, 0.0, 7.0], [-7.5, 4.0, 2.0]),
        ],
        ..odd_layout()
    }
}

/// True when the scene has a box with these bounds that collides or not.
fn has_box(s: &MissionScene, expected: Aabb, collide: bool) -> bool {
    s.boxes.iter().any(|b| {
        let a = b.aabb();
        b.collide == collide
            && a.min.abs_diff_eq(expected.min, 1e-4)
            && a.max.abs_diff_eq(expected.max, 1e-4)
    })
}

/// True when the scene has this climbing volume.
fn has_ladder(s: &MissionScene, expected: Aabb) -> bool {
    s.ladders
        .iter()
        .any(|l| l.min.abs_diff_eq(expected.min, 1e-4) && l.max.abs_diff_eq(expected.max, 1e-4))
}

#[test]
fn a_chute_can_open_towards_the_west() {
    let layout = turned_layout();
    let ctx = Ctx::new(&layout);
    // The cellar wall does not span the hole, so the house wall is the one
    // the tunnel goes through.
    assert_eq!(
        ctx.chutes,
        vec![(
            "chute",
            Chute {
                interior: aabb(v(8.0, -3.0, 7.0), v(9.5, -0.2, 8.0)),
                tunnel: aabb(v(7.5, -3.0, 7.0), v(8.0, -1.0, 8.0)),
                along_x: true,
                sign: -1.0,
            }
        )]
    );
    // The shaft is open on the tunnel side and walled on the far side.
    let s = build_scene(Theme::Plain, &layout);
    assert!(has_box(
        &s,
        aabb(v(9.5, -3.2, 7.0), v(9.8, -0.2, 8.0)),
        true
    ));
    assert!(!has_box(
        &s,
        aabb(v(7.7, -3.2, 7.0), v(8.0, -0.2, 8.0)),
        true
    ));
}

#[test]
fn ropes_hang_on_the_rim_towards_the_high_end() {
    let s = build_scene(Theme::Plain, &turned_layout());
    let ropes: Vec<(Vec3, f32)> = models(&s)
        .into_iter()
        .filter(|(k, _, _)| matches!(k, PropKind::Rope { .. }))
        .map(|(_, at, yaw)| (at, yaw))
        .collect();
    assert_eq!(
        ropes,
        vec![
            (v(0.0, 3.12, 5.5), rope_yaw(true, 1.0)),
            (v(2.5, 3.12, 7.0), rope_yaw(false, -1.0)),
        ]
    );
    assert!(has_ladder(&s, aabb(v(-0.65, 0.0, 5.05), v(0.0, 4.0, 5.95))));
    assert!(has_ladder(&s, aabb(v(2.05, 0.0, 7.0), v(2.95, 4.0, 7.65))));
    // The glass lids lean open just beyond the far rim.
    let lid = |at: Vec3| s.boxes.iter().any(|b| b.center.abs_diff_eq(at, 1e-4));
    assert!(lid(v(-1.2, 3.5, 5.5)), "east rope's lid");
    assert!(lid(v(2.5, 3.5, 8.2)), "north rope's lid");
}

#[test]
fn trees_climb_on_the_low_side_and_reach_out_on_the_high_side() {
    let s = build_scene(Theme::Plain, &turned_layout());
    // Climbing sides: west, east and south of the trunk.
    assert!(has_ladder(
        &s,
        aabb(v(-8.65, 0.0, -4.0), v(-8.0, 5.0, -3.0))
    ));
    assert!(has_ladder(&s, aabb(v(5.0, 0.0, -4.0), v(5.65, 5.0, -3.0))));
    assert!(has_ladder(&s, aabb(v(-8.0, 0.0, 5.0), v(-7.0, 5.0, 5.65))));
    // The elm's bough reaches deck A in line with the trunk, not deck B.
    assert!(has_box(
        &s,
        aabb(v(-7.0, 3.7, -3.9), v(-5.0, 4.0, -3.1)),
        true
    ));
    // The ash's bough runs north to deck D; deck C lies beside its line.
    assert!(has_box(
        &s,
        aabb(v(4.1, 3.7, -3.0), v(4.9, 4.0, -1.0)),
        true
    ));
    // The yew finds no deck and grows a bough of the default length.
    assert!(has_box(
        &s,
        aabb(v(-7.9, 3.7, 2.5), v(-7.1, 4.0, 4.0)),
        true
    ));
}

#[test]
fn turned_stairs_windows_and_climbables_face_the_right_way() {
    let s = build_scene(Theme::Warehouse, &turned_layout());
    // The stair climbs east: its first step at the west end, its top step
    // at the east end.
    let n = step_count(3.0, 3.0);
    let tread = 3.0 / n as f32;
    assert!(has_box(
        &s,
        aabb(v(0.0, 0.0, -8.0), v(tread, 3.0 / n as f32, -7.0)),
        true
    ));
    assert!(has_box(
        &s,
        aabb(v(3.0 - tread, 0.0, -8.0), v(3.0, 3.0, -7.0)),
        true
    ));
    let plain = build_scene(Theme::Plain, &turned_layout());
    let foot = v(-1.0, 0.0, -7.5);
    let mut w = Walker::new(&plain, foot);
    let east = forward(yaw_towards(foot, v(3.0, 0.0, -7.5)));
    assert!(
        w.hold(east, 8.0, |b| b.grounded && b.position.y > 2.95),
        "stuck on the east stair: {}",
        w.body.position
    );
    // A window in an east wall of the hall: the sill runs along z and
    // stands proud of the outer face to the east.
    assert!(has_box(
        &s,
        aabb(v(11.42, 0.94, -0.1), v(12.12, 1.0, 1.1)),
        false
    ));
    // The kerb ends below the creeper, so it is climbed from the south.
    assert!(has_ladder(&s, aabb(v(12.5, 1.0, 6.0), v(13.0, 5.0, 6.65))));
}

#[test]
fn helpers_behave() {
    assert_eq!(
        runs(0.0, 2.0, 0.5, |l| l < 0.8 || l > 1.4),
        vec![(0.0, 1.0), (1.5, 2.0)]
    );
    assert_eq!(runs(0.0, 1.0, 0.5, |_| false), Vec::<(f32, f32)>::new());
    let boxes = [
        aabb(v(0.0, 0.0, 0.0), v(2.0, 1.0, 2.0)),
        aabb(v(0.0, 0.0, 0.0), v(1.0, 3.0, 1.0)),
    ];
    assert_eq!(top_below(&boxes, v(0.5, 5.0, 0.5)), Some(3.0));
    assert_eq!(top_below(&boxes, v(1.5, 5.0, 1.5)), Some(1.0));
    assert_eq!(top_below(&boxes, v(5.0, 5.0, 5.0)), None);
    let (c, n) = nearest_side(&boxes, v(2.5, 0.5, 1.5), 1.0).unwrap();
    assert_eq!(c, v(2.0, 0.5, 1.5));
    assert_eq!(n, Vec3::X);
    let (_, n) = nearest_side(&boxes, v(1.5, 0.5, 2.4), 1.0).unwrap();
    assert_eq!(n, Vec3::Z);
    assert!(nearest_side(&boxes, v(5.0, 0.5, 5.0), 1.0).is_none());
    assert!(
        nearest_side(&boxes, v(1.0, 0.5, 1.0), 1.0).is_none(),
        "inside"
    );
    let east = Link::both("s", [0.0, 0.0, 0.0], [4.0, 3.0, 0.0]);
    assert_eq!(stair_direction(Some(&east)), (true, 1.0));
    let down = Link::both("s", [0.0, 3.0, 0.0], [0.0, 0.0, -4.0]);
    assert_eq!(stair_direction(Some(&down)), (false, 1.0));
    assert_eq!(ends(&down).0, v(0.0, 0.0, -4.0));
    assert_eq!(stair_direction(None), (false, -1.0));
    for (s, k) in [
        (Surface::Earth, SurfaceKind::Earth),
        (Surface::Grass, SurfaceKind::Grass),
        (Surface::Cobble, SurfaceKind::Cobble),
        (Surface::Wood, SurfaceKind::Wood),
        (Surface::Stone, SurfaceKind::Stone),
        (Surface::Lead, SurfaceKind::Stone),
        (Surface::Carpet, SurfaceKind::Carpet),
    ] {
        assert_eq!(surface_kind(s), k);
    }
    assert_eq!(light_kind(CoreLight::Candle), Some(LightKind::Candle));
    assert_eq!(light_kind(CoreLight::Torch), Some(LightKind::Torch));
    assert_eq!(light_kind(CoreLight::Brazier), Some(LightKind::Brazier));
    assert_eq!(light_kind(CoreLight::Moon), None);
    let f = Face::of(&aabb(v(0.0, 0.0, 0.0), v(4.0, 3.0, 0.5)), true, -1.0);
    assert_eq!(f.at(1.0, 2.0, 0.1), v(1.0, 2.0, -0.1));
    assert_eq!(f.normal(), Vec3::NEG_Z);
    let g = Face::of(&aabb(v(0.0, 0.0, 0.0), v(0.5, 3.0, 4.0)), false, 1.0);
    assert_eq!(g.at(1.0, 2.0, 0.1), v(0.6, 2.0, 1.0));
    assert_eq!(g.normal(), Vec3::X);
}

#[test]
fn themes_pick_their_styles() {
    assert_eq!(Theme::for_mission(MissionId::Tutorial), Theme::Plain);
    assert_eq!(Theme::for_mission(MissionId::Mansion), Theme::Mansion);
    assert_eq!(Theme::for_mission(MissionId::Warehouse), Theme::Warehouse);
    assert!(Theme::Plain.building().is_none());
    assert_eq!(Theme::Plain.wall_style("house_north"), WallStyle::Perimeter);
    assert_eq!(Theme::Plain.storeys(), [0.0_f32; 0]);
    assert_eq!(Theme::Mansion.floor_look(Surface::Carpet), Look::Oak);
    assert_eq!(Theme::Warehouse.floor_look(Surface::Wood), Look::OakDark);
    assert_eq!(Theme::Plain.floor_look(Surface::Lead), Look::Lead);
    assert_eq!(Theme::Plain.stair_look("main_stair"), Look::OakDark);
    assert_eq!(Theme::Plain.stair_surface("cellar_stair"), Surface::Wood);
    assert_eq!(Facade::HalfTimber.look(), Look::Plaster);
    assert_eq!(Facade::Planked.look(), Look::OakDark);
    assert!(Facade::HalfTimber.panelled() && !Facade::Planked.panelled());
}

#[test]
fn gables_face_outwards() {
    for along_x in [true, false] {
        let d = gable_data(3.0, 2.0, 1.5, along_x, Vec3::ZERO, 1.0);
        assert_eq!(d.positions.len(), 14);
        assert_eq!(d.indices.len(), 3 * (1 + 1 + 2 + 2));
        for tri in d.indices.chunks(3) {
            let p = |i: u32| Vec3::from_array(d.positions[i as usize]);
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            let centre = (p(tri[0]) + p(tri[1]) + p(tri[2])) / 3.0;
            assert!(n.dot(centre - v(0.0, 0.45, 0.0)) > 0.0, "{tri:?}");
            let stored = Vec3::from_array(d.normals[tri[0] as usize]);
            assert!(stored.dot(n.normalize()) > 0.99);
        }
    }
}

#[test]
fn a_nearly_flat_roof_still_has_a_tangent_along_its_length() {
    // So low that Y x n all but vanishes on the two roof planes.
    let d = gable_data(3.0, 2.0, 0.01, true, Vec3::ZERO, 1.0);
    // The two gable ends come first (three corners each), then the roof.
    for i in 6..14 {
        assert!(Vec3::from_array(d.normals[i]).y.abs() > 0.99, "corner {i}");
        assert_eq!(d.tangents[i], [1.0, 0.0, 0.0, 1.0], "corner {i}");
    }
    assert!(d.tangents.iter().flatten().all(|t| t.is_finite()));
}

#[test]
fn the_themed_missions_name_their_main_building() {
    assert_eq!(Theme::Mansion.building(), Some(dress::MANSION_HOUSE));
    assert_eq!(Theme::Warehouse.building(), Some(dress::WAREHOUSE_HALL));
}

#[test]
fn a_narrow_half_timbered_wall_gets_a_brace_for_its_upper_window() {
    let dressed = |len: f32| {
        let part = aabb(v(0.0, 0.0, 0.0), v(len, 6.0, 0.4));
        let face = Face::of(&part, true, 1.0);
        let mut b = scene::Builder::default();
        dress::facade(&mut b, Facade::HalfTimber, &face, &part, 3.0, 6.0);
        let panes = b
            .boxes
            .iter()
            .filter(|x| matches!(x.look, Some(Look::WindowLit | Look::WindowDark)))
            .count();
        let braces = b
            .boxes
            .iter()
            .filter(|x| x.rotation != Quat::IDENTITY)
            .count();
        (panes, braces)
    };
    // 1.6 m: a window on the ground floor and one above.
    assert_eq!(dressed(1.6), (2, 0));
    // 1.0 m is too narrow for the upper window: a brace takes its place.
    assert_eq!(dressed(1.0), (1, 1));
}

fn headless(mission: MissionId) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(TextureSettings { max_size: 8 })
        .add_plugins((TexturePlugin, LevelPlugin, MissionLevelPlugin))
        .insert_resource(SelectedMission(mission));
    app.update();
    app.update();
    app
}

fn count<C: Component>(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query::<&C>().iter(world).count()
}

#[test]
fn the_plugin_spawns_each_mission() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let mut app = headless(id);
        let s = app.world().resource::<MissionLevel>().scene.clone();
        assert_eq!(app.world().resource::<MissionLevel>().mission, id);
        let plants = rr_core::campaign::plants(id);
        let trunks = plants.iter().filter(|p| p.trunk().is_some()).count();
        assert_eq!(count::<Collider>(&mut app), s.colliders().len() + trunks);
        assert_eq!(
            count::<crate::level::FoliageCover>(&mut app),
            plants.len() - trunks
        );
        assert_eq!(count::<GameLight>(&mut app), s.lights.len());
        assert_eq!(count::<Flame>(&mut app), s.lights.len());
        assert_eq!(count::<PointLight>(&mut app), s.lights.len());
        let world = app.world_mut();
        let shadowed = world
            .query::<&PointLight>()
            .iter(world)
            .filter(|p| p.shadow_maps_enabled)
            .count();
        assert_eq!(shadowed, 0, "the graphics preset picks the shadowed lamps");
        assert_eq!(count::<Ladder>(&mut app), s.ladders.len());
        assert_eq!(count::<SurfaceZone>(&mut app), s.zones.len());
        assert_eq!(count::<MissionDoor>(&mut app), s.doors.len());
        assert_eq!(count::<MissionWindow>(&mut app), s.windows.len());
        assert_eq!(count::<ExtractionZone>(&mut app), 1);
        assert!(count::<DoorLeaf>(&mut app) > 0);
        let layout = app.world().resource::<LevelLayout>().clone();
        assert_eq!(layout, s.layout);
        let snapshot = app.world().resource::<StaticWorld>();
        assert_eq!(snapshot.collision.boxes.len(), s.colliders().len() + trunks);
        assert_eq!(snapshot.ladders.len(), s.ladders.len());
        // The later of two overlapping zones is the floor: scene order.
        assert_eq!(snapshot.zones, s.zones);
        // Markers sit where the layout says.
        let world = app.world_mut();
        for (zone, t) in world.query::<(&ExtractionZone, &Transform)>().iter(world) {
            assert_eq!(zone.aabb, s.extraction);
            assert_eq!(t.translation, s.extraction.center());
        }
        for (door, t, c) in world
            .query::<(&MissionDoor, &Transform, Option<&Collider>)>()
            .iter(world)
        {
            assert_eq!(c.is_some(), !door.open, "{}", door.id);
            let def = s.doors.iter().find(|d| d.id == door.id).unwrap();
            assert!(def.opening.contains(t.translation));
        }
    }
}

#[test]
fn a_lying_stone_has_no_bottom_face() {
    let full = box_data(Vec3::new(0.1, 0.02, 0.05), Vec3::ZERO, 1.0);
    let stone = lying(full.clone());
    assert_eq!(stone.positions.len(), full.positions.len() - 4);
    assert_eq!(stone.indices.len(), full.indices.len() - 6);
    assert_eq!(
        (stone.normals.len(), stone.uvs.len(), stone.tangents.len()),
        (20, 20, 20)
    );
    assert!(
        stone.normals.iter().all(|n| n[1] > -0.5),
        "no face looks down"
    );
    assert!(
        stone
            .indices
            .iter()
            .all(|&i| (i as usize) < stone.positions.len())
    );
}

#[test]
fn a_worn_box_without_rubble_spawns_its_pieces_alone() {
    use super::look::Look;
    use crate::collision::Aabb;
    use crate::graphics::FineDetail;
    use bevy::ecs::world::CommandQueue;
    use bevy::light::NotShadowCaster;
    let boxes = vec![SceneBox {
        center: Vec3::ZERO,
        half: Vec3::new(1.0, 0.1, 0.2),
        rotation: Quat::IDENTITY,
        look: Some(Look::StoneTrim),
        collide: false,
        stuff: Look::StoneTrim.stuff(),
        casts_shadow: true,
    }];
    let w = wear::Weathering {
        chipped: vec![wear::Chipped {
            index: 0,
            pieces: vec![Aabb {
                min: Vec3::new(-1.0, -0.1, -0.2),
                max: Vec3::new(0.0, 0.1, 0.2),
            }],
        }],
        ..Default::default()
    };
    let mut world = World::new();
    let mut meshes = Assets::<Mesh>::default();
    let painted = crate::textures::GameMaterials::default();
    let paint = |_: Look| (Handle::<StandardMaterial>::default(), 1.0);
    let mut queue = CommandQueue::default();
    let mut commands = Commands::new(&mut queue, &world);
    spawn_weathering(
        &mut commands,
        &mut meshes,
        (&paint, &painted),
        (&boxes, &w),
        Name::new("wear"),
    );
    queue.apply(&mut world);
    let spawned: Vec<(bool, bool)> = world
        .query_filtered::<(Has<FineDetail>, Has<NotShadowCaster>), With<Mesh3d>>()
        .iter(&world)
        .collect();
    // One mesh of pieces that casts its shadow: no stones, no stains.
    assert_eq!(spawned, vec![(false, false)]);
    assert_eq!(meshes.len(), 1);
}

#[test]
fn the_rolls_of_the_lead_roof_only_draw() {
    use crate::graphics::FineDetail;
    use crate::mission_level::roof::SEAM_TRIANGLES;
    use bevy::light::NotShadowCaster;
    let mut app = headless(MissionId::Warehouse);
    let s = app.world().resource::<MissionLevel>().scene.clone();
    assert_ne!(s.seams, vec![]);
    let world = app.world_mut();
    let rolls: Vec<_> = world
        .query_filtered::<(
            (Has<Collider>, Has<Ladder>, Has<SurfaceZone>, Has<GameLight>),
            (Has<FineDetail>, Has<NotShadowCaster>, Has<MissionGeometry>),
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
        ), With<LeadSeams>>()
        .iter(world)
        .map(|(rules, look, mesh, mat)| (rules, look, mesh.0.clone(), mat.0.clone()))
        .collect();
    assert_eq!(rolls.len(), 1, "one mesh for every roll");
    let (rules, look, mesh, mat) = &rolls[0];
    assert_eq!(
        *rules,
        (false, false, false, false),
        "never collides, climbs, sounds or lights"
    );
    assert_eq!(
        *look,
        (false, true, true),
        "on every preset, without a shadow"
    );
    let tris = world
        .resource::<Assets<Mesh>>()
        .get(mesh)
        .and_then(|m| m.indices().map(|i| i.len() / 3))
        .unwrap();
    assert_eq!(tris, SEAM_TRIANGLES * s.seams.len());
    // In the lead of the roof they lie on.
    let roof = s
        .boxes
        .iter()
        .find(|b| b.look == Some(Look::Lead) && b.collide)
        .unwrap()
        .center;
    let sheets: Vec<_> = world
        .query_filtered::<(&Transform, &MeshMaterial3d<StandardMaterial>), With<Collider>>()
        .iter(world)
        .filter(|(t, _)| t.translation == roof)
        .map(|(_, m)| m.0.clone())
        .collect();
    assert_eq!(sheets, vec![mat.clone()]);
    // The mansion has no lead roof, so no rolls.
    let mut mansion = headless(MissionId::Mansion);
    assert_eq!(count::<LeadSeams>(&mut mansion), 0);
}

#[test]
fn the_signs_of_age_only_draw() {
    use crate::graphics::FineDetail;
    use bevy::light::NotShadowCaster;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let mut app = headless(id);
        let s = app.world().resource::<MissionLevel>().scene.clone();
        let world = app.world_mut();
        let wear: Vec<_> = world
            .query_filtered::<(
                Has<Collider>,
                Has<Ladder>,
                Has<SurfaceZone>,
                Has<GameLight>,
                Has<FineDetail>,
                Has<NotShadowCaster>,
            ), With<MissionWear>>()
            .iter(world)
            .collect();
        assert!(
            wear.iter().all(|w| !w.0 && !w.1 && !w.2 && !w.3),
            "{id}: wear never collides, climbs, lights or hides"
        );
        // Chips show at every preset; stains and rubble are fine detail
        // without shadows.
        let looks = |f: &dyn Fn(Look) -> bool| Look::ALL.into_iter().filter(|l| f(*l)).count();
        let chips = looks(&|l| {
            s.wear
                .drawn_in_pieces()
                .any(|c| s.boxes[c.index].look == Some(l))
        });
        let stones = looks(&|l| s.wear.rubble.iter().any(|r| r.look == l));
        let stains = Stain::ALL
            .into_iter()
            .filter(|st| s.wear.decals.iter().any(|d| d.stain == *st))
            .count();
        assert!(chips > 0 && stones > 0 && stains >= 7, "{id}");
        // The stains and cracks of one face and a few metres are one mesh
        // with one material, so they blend in the order the plan lays them.
        let pieces = crate::mission_level::wear::stain_pieces(&s.wear).len();
        assert_eq!(wear.iter().filter(|w| w.4 && w.5).count(), stones + pieces);
        assert_eq!(wear.iter().filter(|w| !w.4 && !w.5).count(), chips);
        assert_eq!(wear.len(), chips + stones + pieces);
        // The boxes drawn in pieces lose their own mesh: one fewer each. A
        // crumbled wall still blocks with its whole box.
        let drawn = world
            .query_filtered::<(), (With<Mesh3d>, With<MissionGeometry>, Without<MissionWear>)>()
            .iter(world)
            .count();
        let boxes = s.boxes.iter().filter(|b| b.look.is_some()).count();
        let in_pieces = s.wear.drawn_in_pieces().count();
        assert!(
            !s.wear.notched.is_empty() || id == MissionId::Warehouse,
            "{id}"
        );
        assert!(drawn <= boxes - in_pieces + s.props.len() + s.lights.len() * 4);
        // No box drawn in pieces is drawn whole as well (the two would
        // fight for the same pixels).
        let whole: Vec<Vec3> = world
            .query_filtered::<&Transform, (With<Mesh3d>, With<MissionGeometry>, Without<MissionWear>)>()
            .iter(world)
            .map(|t| t.translation)
            .collect();
        for c in s.wear.drawn_in_pieces() {
            let centre = s.boxes[c.index].center;
            assert!(
                !whole.iter().any(|t| t.abs_diff_eq(centre, 1e-5)),
                "{id}: box {} is drawn whole too",
                c.index
            );
        }
        // Collision stays exactly what the scene's boxes and doors say.
        let snapshot = &app.world().resource::<StaticWorld>().collision.boxes;
        for c in s.colliders() {
            assert!(
                snapshot
                    .iter()
                    .any(|b| b.min.abs_diff_eq(c.min, 1e-4) && b.max.abs_diff_eq(c.max, 1e-4)),
                "{id}: {c:?}"
            );
        }
    }
}

/// Trunks block a guard's path and sight; bushes block neither.
fn assert_trunks_block_and_bushes_do_not(
    id: MissionId,
    interior: crate::collision::Aabb,
    boxes: &[crate::collision::Aabb],
) {
    use rr_core::light::Occlusion;
    let nav = crate::guards::build_nav(interior, boxes);
    let sight = crate::bridge::occluders(boxes);
    for plant in rr_core::campaign::plants(id) {
        let solid = plant.trunk().is_some();
        let cell = nav.cell_of(to_v(plant.pos)).unwrap();
        assert_eq!(nav.is_walkable(cell), !solid, "{id}: {plant:?}");
        let across = |dx: f32| V3::new(plant.pos.x + dx, 1.0, plant.pos.z);
        assert_eq!(
            sight.blocked(across(-0.5), across(0.5)),
            solid,
            "{id}: {plant:?}"
        );
    }
}

#[test]
fn trunks_block_guards_and_sight_but_bushes_do_not() {
    let yard = crate::level::blueprint::practice_yard();
    assert_trunks_block_and_bushes_do_not(
        MissionId::Tutorial,
        yard.layout.interior,
        &yard.colliders(),
    );
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let app = headless(id);
        let boxes = &app.world().resource::<StaticWorld>().collision.boxes;
        let interior = app.world().resource::<LevelLayout>().interior;
        assert_trunks_block_and_bushes_do_not(id, interior, boxes);
    }
}

#[test]
fn the_tutorial_stays_the_default() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(TextureSettings { max_size: 8 })
        .add_plugins((TexturePlugin, LevelPlugin, MissionLevelPlugin));
    app.update();
    assert_eq!(
        *app.world().resource::<SelectedMission>(),
        SelectedMission::default()
    );
    assert!(app.world().get_resource::<MissionLevel>().is_none());
    assert_eq!(
        app.world().resource::<LevelLayout>().name,
        "Old Benedikt's Practice Yard"
    );
    assert_eq!(count::<MissionGeometry>(&mut app), 0);
    let tutorial = headless(MissionId::Tutorial);
    assert!(tutorial.world().get_resource::<MissionLevel>().is_none());
}

#[test]
fn missions_lay_mist_in_the_garden_and_by_the_water() {
    for (id, expected) in [(MissionId::Mansion, 4), (MissionId::Warehouse, 5)] {
        let layout = campaign::layout(id).unwrap();
        let s = scene(id);
        let patches = &s.layout.mist;
        assert_eq!(patches.len(), expected, "{id:?}");
        assert_eq!(*patches, convert::mission_mist(&layout));
        let boxes = s.colliders();
        for p in patches {
            // Each patch lies on an outdoor floor, inside the level.
            let floor = layout
                .pieces
                .iter()
                .find(|f| {
                    matches!(f.kind, PieceKind::Floor(_)) && f.covers_xz(p.center.x, p.center.z)
                })
                .unwrap();
            assert!((p.center.y - floor.max.y).abs() < 1e-6);
            assert!(s.layout.interior.contains_xz(p.center), "{:?}", p.center);
            assert!((2.0..=3.5).contains(&p.radius));
            assert!((0.6..=1.3).contains(&p.height));
            assert!((0.3..=0.7).contains(&p.density));
            // The middle of each patch is free ground.
            let probe =
                crate::collision::Aabb::from_center(p.center + Vec3::Y * 0.4, Vec3::splat(0.3));
            for b in &boxes {
                let overlap = probe.min.cmplt(b.max).all() && b.min.cmplt(probe.max).all();
                assert!(!overlap, "{id:?} {:?} overlaps {b:?}", p.center);
            }
        }
    }
    let garden = scene(MissionId::Mansion)
        .layout
        .mist
        .iter()
        .filter(|p| p.center.z < -8.0)
        .count();
    assert_eq!(garden, 3);
    // The quay patches reach out over the edge of the quay, above the river.
    let riverside = scene(MissionId::Warehouse)
        .layout
        .mist
        .iter()
        .filter(|p| p.center.z + p.radius >= 22.0)
        .count();
    assert_eq!(riverside, 3);
}

#[test]
fn layouts_without_those_floors_have_no_mist() {
    assert_eq!(
        build_scene(Theme::Plain, &odd_layout()).layout.mist,
        Vec::new()
    );
    // A floor of the right name but the wrong kind is no ground for mist.
    let mut layout = odd_layout();
    layout.pieces.push(Piece::new(
        "garden",
        PieceKind::Solid,
        [-1.0, 0.0, -1.0],
        [1.0, 1.0, 1.0],
    ));
    assert_eq!(convert::mission_mist(&layout), Vec::new());
}

/// World bounds of a model placed at `at`, turned by `yaw`.
fn placed(kind: PropKind, at: Vec3, yaw: f32) -> Aabb {
    let (lo, hi) = build(kind)
        .moved(Mat4::from_translation(at) * Mat4::from_rotation_y(yaw))
        .bounds();
    aabb(lo, hi)
}

fn models(s: &MissionScene) -> Vec<(PropKind, Vec3, f32)> {
    s.props
        .iter()
        .filter_map(|p| match *p {
            SceneProp::Model { kind, at, yaw } => Some((kind, at, yaw)),
            _ => None,
        })
        .collect()
}

/// Light `id` of a scene as the guards' light field sees it.
fn gameplay_light(s: &MissionScene, id: u32) -> LightSource {
    let l = s.lights.iter().find(|l| l.id == id).unwrap();
    LightSource {
        id: LightId(id),
        pos: V3::new(l.position.x, l.position.y, l.position.z),
        radius: l.radius,
        intensity: l.intensity,
        lit: true,
        kind: CoreLight::Brazier,
    }
}

#[test]
fn the_kitchen_fire_lights_the_kitchen_but_not_the_walnut_tree_route() {
    let s = scene(MissionId::Mansion);
    let fire = gameplay_light(&s, 5);
    let occ = crate::bridge::occluders(&s.colliders());
    let at = |x, y, z| fire.contribution_at(V3::new(x, y, z), &occ);
    // 1.4 m in front of the hearth: 1.0 * (1 - (1.4 / 6)^2)^2.
    assert!((at(9.0, 1.0, 5.0) - 0.894).abs() < 0.001);
    // The far corner by the servants' stair stays dim.
    let stair = at(4.25, 1.0, 5.75);
    assert!(stair < 0.15, "{stair}");
    // The dark route: lawn, garden, balcony, window and study.
    for (x, y, z) in [
        (-19.75, 1.0, 21.0),
        (-14.5, 1.0, -6.0),
        (6.25, 1.0, -13.75),
        (6.25, 4.5, -9.75),
        (7.25, 4.5, -7.25),
        (7.0, 4.5, -5.0),
        (9.5, 4.5, -4.0),
    ] {
        assert_eq!(at(x, y, z), 0.0, "{x}, {y}, {z}");
    }
    // The maid's room above: 4.2 m from the fire, so in its reach (0.25 in
    // the open), but the floor slab between them keeps it dark.
    assert_eq!(at(9.0, 4.5, 4.0), 0.0);
}

#[test]
fn the_kitchen_fire_burns_in_its_hearth_and_a_free_brazier_on_its_legs() {
    let flame = |s: &MissionScene, id| {
        s.props
            .iter()
            .find_map(|p| match p {
                SceneProp::Flame {
                    light_id, center, ..
                } if *light_id == id => Some(*center),
                _ => None,
            })
            .unwrap()
    };
    let braziers = |s: &MissionScene| {
        models(s)
            .iter()
            .filter(|(k, _, _)| matches!(k, PropKind::Brazier { .. }))
            .count()
    };
    let mansion = scene(MissionId::Mansion);
    assert_eq!(braziers(&mansion), 0);
    // The light stands at the mouth, the flame half a metre inside.
    let light = mansion.lights.iter().find(|l| l.id == 5).unwrap().position;
    assert!(light.abs_diff_eq(v(9.0, 1.0, 6.4), 1e-5), "{light}");
    let fire = flame(&mansion, 5);
    assert!(fire.abs_diff_eq(v(9.0, 1.0, 7.0), 1e-5), "{fire}");
    let warehouse = scene(MissionId::Warehouse);
    assert_eq!(braziers(&warehouse), 1);
    let free = warehouse.lights.iter().find(|l| l.id == 4).unwrap();
    assert_eq!(flame(&warehouse, 4), free.position);
}

#[test]
fn a_fire_by_a_thin_wall_burns_inside_the_wall() {
    // A light 0.1 m in front of a wall whose face lies at z = 1.0.
    let flame = |depth: f32| {
        let wall = aabb(v(-1.0, 0.0, 1.0 - depth), v(1.0, 2.0, 1.0));
        let mut b = scene::Builder::default();
        let flame = brazier_mount(&mut b, &[wall], v(0.25, 1.0, 1.1));
        assert!(wall.contains(flame), "{depth} m: {flame}");
        flame
    };
    // A 0.3 m wall: the middle of the wall, 0.15 m behind its face.
    let thin = flame(0.3);
    assert!(thin.abs_diff_eq(v(0.25, 1.0, 0.85), 1e-5), "{thin}");
    // A 3 m block: half a metre behind its face, as deep as a hearth.
    let deep = flame(3.0);
    assert!(deep.abs_diff_eq(v(0.25, 1.0, 0.5), 1e-5), "{deep}");
}

#[test]
fn leaves_and_ropes_turn_the_right_way() {
    // A leaf model is hinged on its local -X edge.
    let hinge = |yaw: f32| Quat::from_rotation_y(yaw) * Vec3::NEG_X;
    assert!(hinge(leaf_yaw(true, false)).abs_diff_eq(Vec3::NEG_X, 1e-6));
    assert!(hinge(leaf_yaw(true, true)).abs_diff_eq(Vec3::X, 1e-6));
    assert!(hinge(leaf_yaw(false, false)).abs_diff_eq(Vec3::Z, 1e-6));
    assert!(hinge(leaf_yaw(false, true)).abs_diff_eq(Vec3::NEG_Z, 1e-6));
    // A rope's local +X, where its tail hangs, turns to the rim's outside.
    let out = |yaw: f32| Quat::from_rotation_y(yaw) * Vec3::X;
    assert!(out(rope_yaw(true, 1.0)).abs_diff_eq(Vec3::X, 1e-6));
    assert!(out(rope_yaw(true, -1.0)).abs_diff_eq(Vec3::NEG_X, 1e-6));
    assert!(out(rope_yaw(false, 1.0)).abs_diff_eq(Vec3::Z, 1e-6));
    assert!(out(rope_yaw(false, -1.0)).abs_diff_eq(Vec3::NEG_Z, 1e-6));
}

#[test]
fn an_open_leaf_rests_its_own_thickness_off_the_wall() {
    // A wall face 0.1 m out from the opening's centre line, either way.
    for along_x in [true, false] {
        let o = if along_x {
            aabb(v(2.0, 0.0, -0.1), v(3.0, 2.1, 0.1))
        } else {
            aabb(v(-0.1, 0.0, 2.0), v(0.1, 2.1, 3.0))
        };
        let leaf = open_leaf(&[], &o, along_x, 3);
        let b = placed(leaf.kind, leaf.at, leaf.yaw);
        let (lo, hi) = if along_x {
            (b.min.z, b.max.z)
        } else {
            (b.min.x, b.max.x)
        };
        assert!((lo - 0.112).abs() < 1e-4, "{along_x} {b:?}");
        assert!((hi - 0.17).abs() < 1e-4, "{along_x} {b:?}");
    }
}

#[test]
fn door_leaves_fill_their_slabs_or_rest_beside_the_opening() {
    let mut open = 0;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let s = scene(id);
        for d in &s.doors {
            assert_eq!(
                d.leaves.len(),
                usize::from(!d.id.ends_with("arch")),
                "{}",
                d.id
            );
            for leaf in &d.leaves {
                let b = placed(leaf.kind, leaf.at, leaf.yaw);
                if let Some(slab) = d.blocker {
                    let grown = aabb(slab.min - Vec3::splat(2e-3), slab.max + Vec3::splat(2e-3));
                    assert!(
                        grown.contains(b.min) && grown.contains(b.max),
                        "{}: {b:?} {slab:?}",
                        d.id
                    );
                } else {
                    open += 1;
                    assert!(!overlaps(&b, &d.opening), "{}", d.id);
                    // Plank ends are a little uneven at the foot.
                    let lift = b.min.y - d.opening.min.y;
                    assert!((0.02..0.035).contains(&lift), "{} {lift}", d.id);
                }
            }
        }
    }
    assert!(open > 0);
}

#[test]
fn fixtures_dress_the_beds_the_kitchen_and_the_skylight() {
    let mansion = scene(MissionId::Mansion);
    let kinds: Vec<PropKind> = models(&mansion).into_iter().map(|(k, _, _)| k).collect();
    let count = |f: fn(&PropKind) -> bool| kinds.iter().filter(|k| f(k)).count();
    assert_eq!(count(|k| matches!(k, PropKind::Bed { .. })), 4);
    assert_eq!(count(|k| matches!(k, PropKind::Pan { .. })), 4);
    assert_eq!(count(|k| matches!(k, PropKind::Pot { .. })), 12);
    assert_eq!(count(|k| matches!(k, PropKind::Shelf { .. })), 1);
    let cloth = mansion
        .props
        .iter()
        .filter(|p| matches!(p, SceneProp::Fabric { .. }))
        .count();
    assert_eq!(cloth, 8);
    // Every bed stands on its own blocker's floor and inside its
    // footprint; the blocker reaches the mattress top and the frame the
    // tester. Only the canopy's cloth overhangs it.
    let colliders = mansion.colliders();
    for (kind, at, yaw) in models(&mansion) {
        let PropKind::Bed { size, .. } = kind else {
            continue;
        };
        // Beds lie lengthwise, their head against a wall at either end.
        assert!(size.z > size.x, "{size}");
        let own: Vec<&Aabb> = colliders
            .iter()
            .filter(|c| {
                let centre = c.center();
                (c.min.y - at.y).abs() < 1e-4
                    && (centre.x - at.x).abs() < 1e-4
                    && (centre.z - at.z).abs() < 1e-4
            })
            .collect();
        assert_eq!(own.len(), 1, "{at}");
        let c = own[0];
        assert!((c.max.y - c.min.y - size.y).abs() < 1e-4, "{c:?} {size}");
        let b = placed(kind, at, yaw);
        let e = Vec3::splat(1e-3);
        assert!(b.min.cmpge(c.min - e).all(), "{b:?} {c:?}");
        assert!(b.max.xz().cmple(c.max.xz() + e.xz()).all(), "{b:?} {c:?}");
        assert!(
            (b.max.y - (c.min.y + fixtures::TESTER + 0.08)).abs() < 1e-3,
            "{b:?}"
        );
        // A bed fills its box: a turned bed would leave a gap on one side.
        assert!(b.min.xz().abs_diff_eq(c.min.xz(), 0.01), "{b:?} {c:?}");
        assert!(b.max.xz().abs_diff_eq(c.max.xz(), 0.01), "{b:?} {c:?}");
    }
    let warehouse = scene(MissionId::Warehouse);
    let ropes: Vec<(PropKind, Vec3, f32)> = models(&warehouse)
        .into_iter()
        .filter(|(k, _, _)| matches!(k, PropKind::Rope { .. }))
        .collect();
    assert_eq!(ropes.len(), 1);
    let (kind, at, yaw) = ropes[0];
    let PropKind::Rope { length, .. } = kind else {
        unreachable!()
    };
    // Its foot hangs 0.3 m above the upper floor, inside the climb volume.
    assert!((at.y - length - 4.3).abs() < 1e-3, "{at} {length}");
    let foot = at + Quat::from_rotation_y(yaw) * v(-fixtures::ROPE_WRAP, -length, 0.0);
    assert!(warehouse.ladders.iter().any(|l| l.contains(foot)), "{foot}");
}

#[test]
fn every_climb_of_the_missions_ends_on_top_without_a_landing() {
    // BUG-007: up the ivy, the walnut tree, the drainpipe and the
    // skylight rope with forward held. Each hold ends with the feet a
    // little above the top; the thief steps on without being thrown up
    // and without a landing, so no guard hears a thump.
    let climbs = [
        (MissionId::Mansion, v(-20.0, 0.0, 23.4), 0.0, 3.5),
        (MissionId::Mansion, v(6.5, 0.0, -14.2), PI, 3.5),
        (MissionId::Warehouse, v(-13.0, 0.0, 0.25), -FRAC_PI_2, 8.0),
        (MissionId::Warehouse, v(7.6, 4.0, -8.0), FRAC_PI_2, 8.0),
    ];
    for (id, start, yaw, top) in climbs {
        let s = scene(id);
        let mut w = Walker::new(&s, start);
        let mut landings = Vec::new();
        let mut peak = f32::MIN;
        // Forward until he stands on top.
        let on_top = |b: &Body| b.grounded && (b.position.y - top).abs() < 0.05;
        for _ in 0..(10.0 / DT) as usize {
            let e = step(
                &mut w.body,
                &forward(yaw),
                &w.world,
                &w.ladders,
                &w.params,
                DT,
            );
            landings.extend(e.landed);
            peak = peak.max(w.body.position.y);
            if on_top(&w.body) {
                break;
            }
        }
        assert!(
            on_top(&w.body),
            "{id} {start}: ended at {}",
            w.body.position
        );
        // He stands there, on the top and not on the lip of the climb.
        w.idle(0.5);
        assert!(on_top(&w.body), "{id} {start}: slid to {}", w.body.position);
        assert!(
            !w.ladders
                .iter()
                .any(|l| l.bounds.contains(w.body.position + Vec3::Y)),
            "{id} {start}: still on the hold at {}",
            w.body.position
        );
        assert_eq!(landings, Vec::<f32>::new(), "{id} {start}");
        assert!(peak < top + 0.2, "{id} {start}: rose to {peak}");
    }
}

/// Walks the thief along `link` from `from` to `to` with the real player
/// motor, against the real colliders of the level. A link door's leaf is
/// taken away only when the game's rule lets him open it from `from`. The
/// input suits the piece: forward towards the far end for doors, stairs
/// and climbs, crouched for a hatch, and a crouched jump onto the sill for
/// a window.
/// Returns where he ended and whether he arrived: on the ground at the far
/// end's height, at most 0.3 m short of it along the link.
fn walk_link(s: &MissionScene, piece: &Piece, link: &Link, from: Vec3, to: Vec3) -> (bool, Vec3) {
    let door = s.doors.iter().find(|d| d.id == piece.id);
    let opened = door
        .and_then(|d| d.blocker)
        .filter(|_| crate::link_doors::may_open(piece, link, from));
    let colliders: Vec<Aabb> = s
        .colliders()
        .into_iter()
        .filter(|c| {
            opened
                .is_none_or(|o| !(c.min.abs_diff_eq(o.min, 1e-4) && c.max.abs_diff_eq(o.max, 1e-4)))
        })
        .collect();
    let mut w = Walker {
        world: CollisionWorld::new(colliders),
        ladders: ladders(s),
        params: MoveParams::default(),
        body: Body::at(from + Vec3::Y * 0.05),
    };
    w.idle(0.3);
    let flat = v(to.x - from.x, 0.0, to.z - from.z);
    let window = piece.kind == PieceKind::Window;
    // The coal chute is a crawl: its mouth is lower than a standing thief.
    let low = window || piece.kind == PieceKind::Hatch;
    // A hatch is dropped through from its middle: a thief whose body still
    // touches its rim does not fall.
    let drop = piece.kind == PieceKind::Hatch && to.y < from.y - 1.0;
    let mut via = drop.then(|| {
        v(
            f32::midpoint(piece.min.x, piece.max.x),
            from.y,
            f32::midpoint(piece.min.z, piece.max.z),
        )
    });
    for i in 0..(12.0 / DT) as usize {
        let here = w.body.position;
        if via.is_some_and(|m| here.xz().distance(m.xz()) < 0.1 || here.y < from.y - 1.0) {
            via = None;
        }
        let (axis, yaw) = match via {
            Some(m) => (Vec2::Y * 0.5, yaw_towards(here, m)),
            None if here.y < from.y - 1.0 || !drop => (Vec2::Y, yaw_towards(from, to)),
            // Over the middle of the hatch, waiting to drop.
            None => (Vec2::ZERO, 0.0),
        };
        w.tick(MoveInput {
            axis,
            yaw,
            crouch: low,
            jump: window && i % 45 == 2,
            ..MoveInput::default()
        });
        let b = &w.body;
        if b.grounded
            && (b.position.y - to.y).abs() < 0.1
            && (b.position - from).dot(flat.normalize()) > flat.length() - 0.3
        {
            return (true, b.position);
        }
    }
    (false, w.body.position)
}

#[test]
fn every_link_of_every_designed_route_walks_against_the_real_colliders() {
    // BUG-008: the route check of the level data (`rr_core::campaign::nav`)
    // counts a link as one step from end to end, even through a door that
    // the game keeps shut. Here the thief walks each link of each route with
    // the real player motor against the real colliders, both ways where the
    // link is two-way, and opens a link door only as the game lets him.
    let mut walked = Vec::new();
    let mut stuck = Vec::new();
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let layout = campaign::layout(id).unwrap();
        let s = scene(id);
        for route in &layout.routes {
            for link_id in &route.links {
                let link = layout.links.iter().find(|k| k.id == *link_id).unwrap();
                let piece = layout.piece(link_id).unwrap();
                let (a, b) = (to_v(link.from), to_v(link.to));
                let ways = if link.one_way {
                    vec![(a, b)]
                } else {
                    vec![(a, b), (b, a)]
                };
                for (from, to) in ways {
                    let (arrived, at) = walk_link(&s, piece, link, from, to);
                    let name = format!("{id} {} {link_id} {from} -> {to}", route.id);
                    if arrived {
                        walked.push(name);
                    } else {
                        stuck.push(format!("{name}: stuck at {at}"));
                    }
                }
            }
        }
    }
    assert_eq!(stuck, Vec::<String>::new(), "walked: {walked:#?}");
    // 3 mansion routes with 3, 2 and 5 links (two one-way) and 2 warehouse
    // routes with 2 and 1 links, all two-way.
    assert_eq!(walked.len(), 2 * 3 + 2 * 2 + 2 * 3 + 2 + 2 * 2 + 2);
}

#[test]
fn a_one_way_link_door_stays_shut_from_its_far_side() {
    // The front door and the garden doors are barred and bolted from
    // inside: from the court or the garden the thief cannot open them and
    // does not get through.
    let layout = campaign::layout(MissionId::Mansion).unwrap();
    let s = scene(MissionId::Mansion);
    for id in ["front_door", "garden_doors"] {
        let link = layout.links.iter().find(|k| k.id == id).unwrap();
        let piece = layout.piece(id).unwrap();
        let (from, to) = (to_v(link.to), to_v(link.from));
        let (arrived, at) = walk_link(&s, piece, link, from, to);
        assert!(!arrived, "{id}: got in to {at}");
        assert!(
            (at - from).dot((to - from).normalize()) < 0.3,
            "{id}: stopped at {at}, past the leaf"
        );
    }
}
