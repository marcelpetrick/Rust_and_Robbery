// SPDX-License-Identifier: GPL-3.0-or-later
//! Gameplay light field.
//!
//! The renderer draws the lights; this module decides how lit a point is for
//! the stealth rules. Both read the same light metadata, so dousing a candle
//! changes what the player sees and what the guards see.

use serde::{Deserialize, Serialize};

use crate::math::{EPSILON, V3, clamp01};

/// Length of the ray cast towards the moon to test for a roof or wall.
pub const MOON_RAY_LENGTH: f32 = 200.0;

/// A segment must pass at least this far (metres) through a box to count as blocked.
/// This keeps points that merely touch a surface (a foot on the floor) visible.
pub const OCCLUSION_MIN_DEPTH: f32 = 0.01;

/// Stable identifier of a light in a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LightId(pub u32);

/// What kind of light this is. Each kind has default reach and brightness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind {
    /// A small flame. Easy to pinch out, easy to forget.
    Candle,
    /// A wall torch.
    Torch,
    /// A big open fire bowl.
    Brazier,
    /// Directional moonlight. `pos` holds the direction towards the moon.
    Moon,
}

impl LightKind {
    /// Default reach in metres (0 for the moon, which has no reach limit).
    pub fn default_radius(self) -> f32 {
        match self {
            Self::Candle => 3.5,
            Self::Torch => 7.0,
            Self::Brazier => 9.0,
            Self::Moon => 0.0,
        }
    }

    /// Default brightness at the source.
    pub fn default_intensity(self) -> f32 {
        match self {
            Self::Candle => 0.55,
            Self::Torch => 0.9,
            Self::Brazier => 1.0,
            Self::Moon => 0.25,
        }
    }

    /// Whether water can put this light out. The moon is famously waterproof.
    pub fn is_flame(self) -> bool {
        !matches!(self, Self::Moon)
    }
}

/// One light in the level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightSource {
    /// Stable identifier.
    pub id: LightId,
    /// World position, or for [`LightKind::Moon`] the direction towards the moon.
    pub pos: V3,
    /// Reach in metres. Ignored for the moon.
    pub radius: f32,
    /// Brightness at the source, `0.0..=1.0`.
    pub intensity: f32,
    /// Unlit sources contribute nothing.
    pub lit: bool,
    /// Kind of light.
    pub kind: LightKind,
}

impl LightSource {
    /// A lit source with the default radius and intensity of its kind.
    pub fn new(id: LightId, kind: LightKind, pos: V3) -> Self {
        Self {
            id,
            pos,
            radius: kind.default_radius(),
            intensity: kind.default_intensity(),
            lit: true,
            kind,
        }
    }

    /// Light this source adds at point `p`.
    pub fn contribution_at(&self, p: V3, occ: &dyn Occlusion) -> f32 {
        if !self.lit {
            return 0.0;
        }
        if self.kind == LightKind::Moon {
            let towards_moon = p + self.pos.normalize() * MOON_RAY_LENGTH;
            return if occ.blocked(p, towards_moon) {
                0.0
            } else {
                self.intensity
            };
        }
        let d = self.pos.distance(p);
        if d >= self.radius || occ.blocked(self.pos, p) {
            return 0.0;
        }
        self.intensity * falloff(d / self.radius)
    }
}

/// Smooth falloff: 1 at the source, 0 with zero slope at the edge of the radius.
pub fn falloff(x: f32) -> f32 {
    let k = 1.0 - clamp01(x) * clamp01(x);
    k * k
}

/// Something that can block light and sound between two points.
pub trait Occlusion {
    /// True when the straight segment `from -> to` is blocked.
    fn blocked(&self, from: V3, to: V3) -> bool;
}

/// Nothing blocks anything. Useful for open yards and for tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoOcclusion;

impl Occlusion for NoOcclusion {
    fn blocked(&self, _from: V3, _to: V3) -> bool {
        false
    }
}

/// Axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    /// Smallest corner.
    pub min: V3,
    /// Largest corner.
    pub max: V3,
}

impl Aabb {
    /// Box spanning two opposite corners, in any order.
    pub fn new(a: V3, b: V3) -> Self {
        Self {
            min: V3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            max: V3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
        }
    }

    /// Box from a centre and half extents.
    pub fn from_center(center: V3, half: V3) -> Self {
        Self::new(center - half, center + half)
    }

    /// Length in metres of the part of segment `from -> to` inside the box (slab test).
    pub fn segment_depth(&self, from: V3, to: V3) -> f32 {
        let d = to - from;
        let o = from.to_array();
        let dv = d.to_array();
        let mn = self.min.to_array();
        let mx = self.max.to_array();
        let mut t0 = 0.0_f32;
        let mut t1 = 1.0_f32;
        for i in 0..3 {
            if dv[i].abs() < EPSILON {
                // Parallel to this slab: only inside if strictly between its faces.
                if o[i] <= mn[i] || o[i] >= mx[i] {
                    return 0.0;
                }
            } else {
                let a = (mn[i] - o[i]) / dv[i];
                let b = (mx[i] - o[i]) / dv[i];
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
        }
        ((t1 - t0) * d.len()).max(0.0)
    }

    /// True when the segment passes through the box by more than [`OCCLUSION_MIN_DEPTH`].
    pub fn blocks_segment(&self, from: V3, to: V3) -> bool {
        self.segment_depth(from, to) > OCCLUSION_MIN_DEPTH
    }
}

/// A set of solid boxes (walls, floors, crates) that block light and sound.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AabbOccluders(pub Vec<Aabb>);

impl Occlusion for AabbOccluders {
    fn blocked(&self, from: V3, to: V3) -> bool {
        self.0.iter().any(|b| b.blocks_segment(from, to))
    }
}

/// All gameplay lights of a level plus a constant ambient level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LightField {
    /// Every light, lit or not.
    pub sources: Vec<LightSource>,
    /// Light present everywhere, `0.0..=1.0`.
    pub ambient: f32,
}

impl LightField {
    /// Empty field with the given ambient level.
    pub fn new(ambient: f32) -> Self {
        Self {
            sources: Vec::new(),
            ambient,
        }
    }

    /// Adds a source.
    pub fn add(&mut self, source: LightSource) {
        self.sources.push(source);
    }

    /// Looks up a source by id.
    pub fn get(&self, id: LightId) -> Option<&LightSource> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// Total illumination at `p`, `0.0..=1.0`.
    pub fn illumination_at(&self, p: V3, occ: &impl Occlusion) -> f32 {
        self.illumination_dyn(p, occ)
    }

    /// Same as [`LightField::illumination_at`] for a trait object.
    pub fn illumination_dyn(&self, p: V3, occ: &dyn Occlusion) -> f32 {
        let sum: f32 = self.sources.iter().map(|s| s.contribution_at(p, occ)).sum();
        clamp01(self.ambient + sum)
    }

    /// Sets whether a light burns. Returns false if no light has this id.
    pub fn set_lit(&mut self, id: LightId, lit: bool) -> bool {
        self.sources
            .iter_mut()
            .find(|s| s.id == id)
            .map(|s| s.lit = lit)
            .is_some()
    }

    /// Puts a light out. Returns false if no light has this id.
    pub fn extinguish(&mut self, id: LightId) -> bool {
        self.set_lit(id, false)
    }

    /// Puts out every burning flame within `radius` of `point` (a water arrow
    /// splash). Returns the ids that went out.
    pub fn douse_near(&mut self, point: V3, radius: f32) -> Vec<LightId> {
        let mut out = Vec::new();
        for s in &mut self.sources {
            if s.lit && s.kind.is_flame() && s.pos.distance(point) <= radius {
                s.lit = false;
                out.push(s.id);
            }
        }
        out
    }

    /// Current on/off state of every light, for saving.
    pub fn lit_states(&self) -> Vec<(LightId, bool)> {
        self.sources.iter().map(|s| (s.id, s.lit)).collect()
    }

    /// Restores on/off states from a save. Unknown ids are ignored.
    pub fn apply_lit_states(&mut self, states: &[(LightId, bool)]) {
        for &(id, lit) in states {
            self.set_lit(id, lit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::tests::close;

    fn wall() -> AabbOccluders {
        // A wall in the plane x = 5, thickness 0.2 m, 3 m high, 10 m wide.
        AabbOccluders(vec![Aabb::new(
            V3::new(4.9, 0.0, -5.0),
            V3::new(5.1, 3.0, 5.0),
        )])
    }

    fn torch_at_origin() -> LightField {
        let mut f = LightField::new(0.05);
        f.add(LightSource::new(LightId(1), LightKind::Torch, V3::ZERO));
        f
    }

    #[test]
    fn kind_defaults() {
        close(LightKind::Candle.default_radius(), 3.5);
        close(LightKind::Torch.default_radius(), 7.0);
        close(LightKind::Brazier.default_radius(), 9.0);
        close(LightKind::Moon.default_radius(), 0.0);
        close(LightKind::Candle.default_intensity(), 0.55);
        close(LightKind::Torch.default_intensity(), 0.9);
        close(LightKind::Brazier.default_intensity(), 1.0);
        close(LightKind::Moon.default_intensity(), 0.25);
        assert!(LightKind::Candle.is_flame());
        assert!(LightKind::Torch.is_flame());
        assert!(LightKind::Brazier.is_flame());
        assert!(!LightKind::Moon.is_flame());
    }

    #[test]
    fn falloff_is_smooth_and_bounded() {
        close(falloff(0.0), 1.0);
        close(falloff(0.5), 0.5625);
        close(falloff(1.0), 0.0);
        close(falloff(2.0), 0.0);
        close(falloff(-1.0), 1.0);
    }

    #[test]
    fn point_light_falls_off_with_distance() {
        let f = torch_at_origin();
        close(f.illumination_at(V3::ZERO, &NoOcclusion), 0.95);
        let half = f.illumination_at(V3::new(3.5, 0.0, 0.0), &NoOcclusion);
        close(half, 0.05 + 0.9 * 0.5625);
        // Exactly at and beyond the radius only ambient remains.
        close(
            f.illumination_at(V3::new(7.0, 0.0, 0.0), &NoOcclusion),
            0.05,
        );
        close(
            f.illumination_at(V3::new(9.0, 0.0, 0.0), &NoOcclusion),
            0.05,
        );
    }

    #[test]
    fn closer_is_brighter() {
        let f = torch_at_origin();
        let near = f.illumination_at(V3::new(1.0, 0.0, 0.0), &NoOcclusion);
        let far = f.illumination_at(V3::new(5.0, 0.0, 0.0), &NoOcclusion);
        assert!(near > far);
    }

    #[test]
    fn total_is_clamped_to_one() {
        let mut f = LightField::new(0.5);
        f.add(LightSource::new(LightId(1), LightKind::Brazier, V3::ZERO));
        f.add(LightSource::new(LightId(2), LightKind::Brazier, V3::ZERO));
        close(f.illumination_at(V3::ZERO, &NoOcclusion), 1.0);
        let dark = LightField::new(-0.3);
        close(dark.illumination_at(V3::ZERO, &NoOcclusion), 0.0);
    }

    #[test]
    fn unlit_sources_contribute_nothing() {
        let mut f = torch_at_origin();
        assert!(f.extinguish(LightId(1)));
        close(f.illumination_at(V3::ZERO, &NoOcclusion), 0.05);
        assert!(!f.get(LightId(1)).unwrap().lit);
        assert!(f.set_lit(LightId(1), true));
        close(f.illumination_at(V3::ZERO, &NoOcclusion), 0.95);
    }

    #[test]
    fn unknown_id_is_reported() {
        let mut f = torch_at_origin();
        assert!(!f.set_lit(LightId(9), false));
        assert!(!f.extinguish(LightId(9)));
        assert!(f.get(LightId(9)).is_none());
        assert_eq!(f.get(LightId(1)).unwrap().kind, LightKind::Torch);
    }

    #[test]
    fn wall_blocks_point_light() {
        let f = torch_at_origin();
        let behind = V3::new(6.0, 1.0, 0.0);
        let open = f.illumination_at(behind, &NoOcclusion);
        let walled = f.illumination_at(behind, &wall());
        assert!(open > 0.05);
        close(walled, 0.05);
    }

    #[test]
    fn moon_lights_open_ground_but_not_under_a_roof() {
        let mut f = LightField::new(0.0);
        f.add(LightSource::new(
            LightId(7),
            LightKind::Moon,
            V3::new(0.0, 1.0, 0.0),
        ));
        let roof = AabbOccluders(vec![Aabb::new(
            V3::new(-2.0, 3.0, -2.0),
            V3::new(2.0, 3.3, 2.0),
        )]);
        close(
            f.illumination_at(V3::new(0.0, 1.0, 0.0), &NoOcclusion),
            0.25,
        );
        close(f.illumination_at(V3::new(0.0, 1.0, 0.0), &roof), 0.0);
        close(f.illumination_at(V3::new(10.0, 1.0, 0.0), &roof), 0.25);
        // Far away from the moon "position" still counts: it has no radius.
        close(
            f.illumination_at(V3::new(500.0, 0.0, 500.0), &NoOcclusion),
            0.25,
        );
        f.extinguish(LightId(7));
        close(f.illumination_at(V3::ZERO, &NoOcclusion), 0.0);
    }

    #[test]
    fn aabb_new_sorts_corners_and_from_center() {
        let b = Aabb::new(V3::new(1.0, -1.0, 3.0), V3::new(-1.0, 2.0, 0.0));
        assert_eq!(b.min, V3::new(-1.0, -1.0, 0.0));
        assert_eq!(b.max, V3::new(1.0, 2.0, 3.0));
        let c = Aabb::from_center(V3::new(1.0, 1.0, 1.0), V3::new(0.5, 1.0, 2.0));
        assert_eq!(c.min, V3::new(0.5, 0.0, -1.0));
        assert_eq!(c.max, V3::new(1.5, 2.0, 3.0));
    }

    #[test]
    fn slab_depth_through_wall() {
        let b = wall().0[0];
        close(
            b.segment_depth(V3::new(0.0, 1.0, 0.0), V3::new(10.0, 1.0, 0.0)),
            0.2,
        );
        // Reversed direction gives the same depth.
        close(
            b.segment_depth(V3::new(10.0, 1.0, 0.0), V3::new(0.0, 1.0, 0.0)),
            0.2,
        );
        // Segment stopping before the wall.
        close(
            b.segment_depth(V3::new(0.0, 1.0, 0.0), V3::new(4.0, 1.0, 0.0)),
            0.0,
        );
        // Segment passing above the wall.
        close(
            b.segment_depth(V3::new(0.0, 4.0, 0.0), V3::new(10.0, 4.0, 0.0)),
            0.0,
        );
        // Diagonal segment crossing the wall.
        let depth = b.segment_depth(V3::new(0.0, 1.0, 0.0), V3::new(10.0, 1.0, 1.0));
        // 0.2 m wall crossed at a slight angle: 0.2 * sqrt(1.01).
        close(depth, 0.2 * 1.01_f32.sqrt());
    }

    #[test]
    fn slab_parallel_cases() {
        let b = Aabb::new(V3::new(0.0, 0.0, 0.0), V3::new(1.0, 1.0, 1.0));
        // Parallel to x, inside y/z slabs: full overlap 1 m.
        close(
            b.segment_depth(V3::new(-1.0, 0.5, 0.5), V3::new(2.0, 0.5, 0.5)),
            1.0,
        );
        // Parallel and below the box.
        close(
            b.segment_depth(V3::new(-1.0, -0.5, 0.5), V3::new(2.0, -0.5, 0.5)),
            0.0,
        );
        // Parallel and above the box.
        close(
            b.segment_depth(V3::new(-1.0, 1.5, 0.5), V3::new(2.0, 1.5, 0.5)),
            0.0,
        );
        // Lying exactly on the top or bottom face does not count as inside.
        close(
            b.segment_depth(V3::new(-1.0, 1.0, 0.5), V3::new(2.0, 1.0, 0.5)),
            0.0,
        );
        close(
            b.segment_depth(V3::new(-1.0, 0.0, 0.5), V3::new(2.0, 0.0, 0.5)),
            0.0,
        );
    }

    #[test]
    fn touching_surface_is_not_blocking() {
        // Floor slab with its top at y = 0; a point standing on it is still visible.
        let floor = Aabb::new(V3::new(-10.0, -0.5, -10.0), V3::new(10.0, 0.0, 10.0));
        assert!(!floor.blocks_segment(V3::new(0.0, 3.0, 0.0), V3::new(1.0, 0.0, 1.0)));
        assert!(floor.blocks_segment(V3::new(0.0, 3.0, 0.0), V3::new(1.0, -0.4, 1.0)));
    }

    #[test]
    fn occluder_set_checks_every_box() {
        let mut occ = wall();
        let from = V3::new(0.0, 1.0, 0.0);
        let to = V3::new(0.0, 1.0, 10.0);
        assert!(!occ.blocked(from, to));
        occ.0
            .push(Aabb::new(V3::new(-1.0, 0.0, 4.0), V3::new(1.0, 3.0, 4.5)));
        assert!(occ.blocked(from, to));
        assert!(!AabbOccluders::default().blocked(from, to));
        assert!(!NoOcclusion.blocked(from, to));
    }

    #[test]
    fn water_douses_only_nearby_burning_flames() {
        let mut f = LightField::new(0.0);
        f.add(LightSource::new(LightId(1), LightKind::Candle, V3::ZERO));
        f.add(LightSource::new(
            LightId(2),
            LightKind::Torch,
            V3::new(1.0, 0.0, 0.0),
        ));
        f.add(LightSource::new(
            LightId(3),
            LightKind::Torch,
            V3::new(5.0, 0.0, 0.0),
        ));
        f.add(LightSource::new(LightId(4), LightKind::Moon, V3::ZERO));
        let mut already_out = LightSource::new(LightId(5), LightKind::Candle, V3::ZERO);
        already_out.lit = false;
        f.add(already_out);
        assert_eq!(f.douse_near(V3::ZERO, 1.0), vec![LightId(1), LightId(2)]);
        assert!(f.get(LightId(3)).unwrap().lit);
        assert!(f.get(LightId(4)).unwrap().lit);
        assert_eq!(f.douse_near(V3::ZERO, 1.0), Vec::<LightId>::new());
    }

    #[test]
    fn lit_states_round_trip() {
        let mut f = torch_at_origin();
        f.add(LightSource::new(LightId(2), LightKind::Candle, V3::ZERO));
        f.extinguish(LightId(2));
        let states = f.lit_states();
        assert_eq!(states, vec![(LightId(1), true), (LightId(2), false)]);
        let mut fresh = torch_at_origin();
        fresh.add(LightSource::new(LightId(2), LightKind::Candle, V3::ZERO));
        fresh.apply_lit_states(&[(LightId(2), false), (LightId(99), false)]);
        assert_eq!(fresh, f);
    }
}
