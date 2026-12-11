// SPDX-License-Identifier: GPL-3.0-or-later
//! Conversions between engine types and the engine-free rules in `rr_core`.
//!
//! The rules crate has its own small vector, box, stance and surface types so
//! it never depends on the engine. Every crossing between the two worlds goes
//! through the functions here, so the mapping is decided (and tested) once.

use crate::collision;
use crate::level::blueprint::{LightKind, SurfaceKind};
use crate::player::motor::{Motion, Stance};
use bevy::math::Vec3;
use rr_core::light::{self, AabbOccluders, LightId, LightSource};
use rr_core::math::V3;
use rr_core::stealth::{self, MotionState, Surface};

/// Engine vector to rules vector.
pub fn v3(v: Vec3) -> V3 {
    V3::new(v.x, v.y, v.z)
}

/// Rules vector to engine vector.
pub fn vec3(v: V3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// Engine collision box to rules box.
pub fn core_aabb(b: &collision::Aabb) -> light::Aabb {
    light::Aabb::new(v3(b.min), v3(b.max))
}

/// Solid level boxes as light and sound occluders.
pub fn occluders(boxes: &[collision::Aabb]) -> AabbOccluders {
    AabbOccluders(boxes.iter().map(core_aabb).collect())
}

/// Player stance in the rules' terms.
pub fn stance(s: Stance) -> stealth::Stance {
    match s {
        Stance::Standing => stealth::Stance::Standing,
        Stance::Crouching => stealth::Stance::Crouched,
    }
}

/// Player motion in the rules' terms. Climbing and mantling count as
/// walking (the body moves, but not quickly); airborne counts as still
/// because the feet make no sound in the air.
pub fn motion_state(m: Motion) -> MotionState {
    match m {
        Motion::Idle | Motion::Airborne => MotionState::Still,
        Motion::Sneaking | Motion::Walking | Motion::Climbing | Motion::Mantling => {
            MotionState::Walking
        }
        Motion::Running => MotionState::Running,
    }
}

/// Footstep surface of a level floor. Every floor keeps its own loudness;
/// only cobbles share a rule with stone slabs, because both are stone.
pub fn surface(s: SurfaceKind) -> Surface {
    match s {
        SurfaceKind::Earth => Surface::Earth,
        SurfaceKind::Cobble | SurfaceKind::Stone => Surface::Stone,
        SurfaceKind::Wood => Surface::Wood,
        SurfaceKind::Straw => Surface::Straw,
        SurfaceKind::Carpet => Surface::Carpet,
        SurfaceKind::Grass => Surface::Grass,
        SurfaceKind::Gravel => Surface::Gravel,
    }
}

/// Rules light kind of a level light.
pub fn light_kind(k: LightKind) -> light::LightKind {
    match k {
        LightKind::Candle => light::LightKind::Candle,
        LightKind::Torch => light::LightKind::Torch,
        LightKind::Brazier => light::LightKind::Brazier,
    }
}

/// A gameplay light for the rules. Reach and brightness come from the level
/// data (not the rules' defaults), so the renderer and the guards agree.
pub fn light_source(
    id: u32,
    kind: LightKind,
    position: Vec3,
    radius: f32,
    intensity: f32,
    lit: bool,
) -> LightSource {
    LightSource {
        id: LightId(id),
        pos: v3(position),
        radius,
        intensity,
        lit,
        kind: light_kind(kind),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_core::light::Occlusion;

    #[test]
    fn vectors_round_trip() {
        let v = Vec3::new(1.5, -2.0, 0.25);
        assert_eq!(v3(v), V3::new(1.5, -2.0, 0.25));
        assert_eq!(vec3(v3(v)), v);
    }

    #[test]
    fn boxes_become_occluders() {
        let b = collision::Aabb::from_center(Vec3::new(5.0, 1.5, 0.0), Vec3::new(0.1, 1.5, 5.0));
        let c = core_aabb(&b);
        assert_eq!(c.min, V3::new(4.9, 0.0, -5.0));
        assert_eq!(c.max, V3::new(5.1, 3.0, 5.0));
        let occ = occluders(&[b]);
        assert_eq!(occ.0.len(), 1);
        assert!(occ.blocked(V3::new(0.0, 1.0, 0.0), V3::new(10.0, 1.0, 0.0)));
        assert!(!occ.blocked(V3::new(0.0, 1.0, 0.0), V3::new(4.0, 1.0, 0.0)));
    }

    #[test]
    fn stance_and_motion_map_onto_the_rules() {
        assert_eq!(stance(Stance::Standing), stealth::Stance::Standing);
        assert_eq!(stance(Stance::Crouching), stealth::Stance::Crouched);
        let cases = [
            (Motion::Idle, MotionState::Still),
            (Motion::Airborne, MotionState::Still),
            (Motion::Sneaking, MotionState::Walking),
            (Motion::Walking, MotionState::Walking),
            (Motion::Climbing, MotionState::Walking),
            (Motion::Mantling, MotionState::Walking),
            (Motion::Running, MotionState::Running),
        ];
        for (m, expected) in cases {
            assert_eq!(motion_state(m), expected, "{m:?}");
        }
    }

    #[test]
    fn surfaces_map_onto_the_rules() {
        let cases = [
            (SurfaceKind::Earth, Surface::Earth),
            (SurfaceKind::Cobble, Surface::Stone),
            (SurfaceKind::Stone, Surface::Stone),
            (SurfaceKind::Wood, Surface::Wood),
            (SurfaceKind::Straw, Surface::Straw),
            (SurfaceKind::Grass, Surface::Grass),
            (SurfaceKind::Carpet, Surface::Carpet),
            (SurfaceKind::Gravel, Surface::Gravel),
        ];
        for (kind, expected) in cases {
            assert_eq!(surface(kind), expected, "{kind:?}");
        }
    }

    #[test]
    fn level_floors_keep_the_owners_loudness_order() {
        // Carpet < grass/earth < straw < wood < stone (and cobbles) < gravel.
        let order = [
            SurfaceKind::Carpet,
            SurfaceKind::Grass,
            SurfaceKind::Earth,
            SurfaceKind::Straw,
            SurfaceKind::Wood,
            SurfaceKind::Stone,
            SurfaceKind::Gravel,
        ];
        for pair in order.windows(2) {
            let quiet = surface(pair[0]).base_loudness();
            let loud = surface(pair[1]).base_loudness();
            assert!(quiet < loud, "{pair:?}");
        }
        let cobble = surface(SurfaceKind::Cobble).base_loudness();
        assert!((cobble - surface(SurfaceKind::Stone).base_loudness()).abs() < f32::EPSILON);
    }

    #[test]
    fn lights_keep_the_level_values() {
        assert_eq!(light_kind(LightKind::Candle), light::LightKind::Candle);
        assert_eq!(light_kind(LightKind::Torch), light::LightKind::Torch);
        assert_eq!(light_kind(LightKind::Brazier), light::LightKind::Brazier);
        let s = light_source(
            7,
            LightKind::Torch,
            Vec3::new(1.0, 2.0, 3.0),
            6.5,
            0.8,
            false,
        );
        assert_eq!(s.id, LightId(7));
        assert_eq!(s.pos, V3::new(1.0, 2.0, 3.0));
        assert!((s.radius - 6.5).abs() < f32::EPSILON);
        assert!((s.intensity - 0.8).abs() < f32::EPSILON);
        assert!(!s.lit);
        assert_eq!(s.kind, light::LightKind::Torch);
    }
}
