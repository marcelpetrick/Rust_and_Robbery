// SPDX-License-Identifier: GPL-3.0-or-later
//! Lightweight static collision: an upright capsule against axis-aligned boxes.
//!
//! The level is a list of boxes. The player is an upright capsule described by
//! the point under its feet, a radius and a total height. Because the capsule
//! never tilts, its core is a vertical segment and the closest point to a box
//! has a simple exact form. Movement is swept in small sub-steps; after each
//! sub-step the capsule is pushed out of every box it touches and the velocity
//! loses the part that points into the surface, which makes it slide.

use bevy::math::Vec3;

/// Extra gap kept after pushing out of a surface, so resting contact stays
/// stable and does not count as penetration on the next query.
pub const SKIN: f32 = 0.001;

/// An axis-aligned box given by its two corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Corner with the smallest coordinates.
    pub min: Vec3,
    /// Corner with the largest coordinates.
    pub max: Vec3,
}

impl Aabb {
    /// Builds a box from its centre and half extents.
    pub fn from_center(center: Vec3, half_extents: Vec3) -> Self {
        Self {
            min: center - half_extents,
            max: center + half_extents,
        }
    }

    /// Centre point.
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// True if `p` lies inside or on the boundary.
    pub fn contains(&self, p: Vec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    /// True if the point's x/z lies inside the footprint, ignoring height.
    pub fn contains_xz(&self, p: Vec3) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.z >= self.min.z && p.z <= self.max.z
    }
}

/// Dimensions of an upright capsule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capsule {
    /// Radius of the round ends and the body.
    pub radius: f32,
    /// Total height from the bottom of the feet to the top of the head.
    pub height: f32,
}

impl Capsule {
    /// Lowest and highest point of the core segment for a capsule standing on
    /// `feet`.
    pub fn segment(&self, feet: Vec3) -> (f32, f32) {
        (feet.y + self.radius, feet.y + self.height - self.radius)
    }
}

/// A touching or overlapping surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Unit direction that pushes the capsule out of the box.
    pub normal: Vec3,
    /// How far the capsule has to move along `normal` to just touch.
    pub depth: f32,
}

/// Exact penetration of a capsule standing on `feet` into a box, if any.
pub fn capsule_box_contact(feet: Vec3, capsule: Capsule, b: &Aabb) -> Option<Contact> {
    let r = capsule.radius;
    let (lo, hi) = capsule.segment(feet);
    let bx = feet.x.clamp(b.min.x, b.max.x);
    let bz = feet.z.clamp(b.min.z, b.max.z);
    let (seg_y, box_y) = if hi < b.min.y {
        (hi, b.min.y)
    } else if lo > b.max.y {
        (lo, b.max.y)
    } else {
        (0.0, 0.0)
    };
    let d = Vec3::new(feet.x - bx, seg_y - box_y, feet.z - bz);
    let dist = d.length();
    if dist > 1e-6 {
        return (dist < r).then(|| Contact {
            normal: d / dist,
            depth: r - dist,
        });
    }
    // The core segment touches or enters the box: leave along the shortest way.
    let options = [
        (Vec3::X, b.max.x - feet.x + r),
        (Vec3::NEG_X, feet.x - b.min.x + r),
        (Vec3::Z, b.max.z - feet.z + r),
        (Vec3::NEG_Z, feet.z - b.min.z + r),
        (Vec3::Y, b.max.y - lo + r),
        (Vec3::NEG_Y, hi - b.min.y + r),
    ];
    let (normal, depth) =
        options.into_iter().fold(
            (Vec3::Y, f32::MAX),
            |best, o| if o.1 < best.1 { o } else { best },
        );
    Some(Contact { normal, depth })
}

/// The static boxes of a level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollisionWorld {
    /// Every solid box.
    pub boxes: Vec<Aabb>,
}

/// Outcome of [`CollisionWorld::move_and_slide`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlideResult {
    /// Final feet position.
    pub position: Vec3,
    /// Velocity after removing the parts that pushed into surfaces.
    pub velocity: Vec3,
    /// A floor-like surface (normal pointing mostly up) was touched.
    pub hit_floor: bool,
    /// A ceiling-like surface was touched.
    pub hit_ceiling: bool,
    /// Normal of the last wall-like surface touched, if any.
    pub wall_normal: Option<Vec3>,
}

/// Minimum `normal.y` for a surface to count as walkable floor.
pub const FLOOR_NORMAL_Y: f32 = 0.7;

impl CollisionWorld {
    /// Creates a world from boxes.
    pub fn new(boxes: Vec<Aabb>) -> Self {
        Self { boxes }
    }

    /// True if the capsule at `feet` overlaps any box by more than `SKIN`.
    pub fn overlaps(&self, feet: Vec3, capsule: Capsule) -> bool {
        self.boxes
            .iter()
            .filter_map(|b| capsule_box_contact(feet, capsule, b))
            .any(|c| c.depth > SKIN * 2.0)
    }

    /// Pushes the capsule out of all boxes. Returns the new feet position and
    /// the contacts that were resolved, in order.
    pub fn depenetrate(&self, feet: Vec3, capsule: Capsule) -> (Vec3, Vec<Contact>) {
        let mut p = feet;
        let mut contacts = Vec::new();
        for _ in 0..4 {
            let mut moved = false;
            for b in &self.boxes {
                if let Some(c) = capsule_box_contact(p, capsule, b) {
                    p += c.normal * (c.depth + SKIN);
                    contacts.push(c);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        (p, contacts)
    }

    /// Moves the capsule by `velocity * dt`, sliding along surfaces.
    pub fn move_and_slide(
        &self,
        feet: Vec3,
        capsule: Capsule,
        velocity: Vec3,
        dt: f32,
    ) -> SlideResult {
        let travel = velocity.length() * dt;
        let max_step = capsule.radius * 0.4;
        let steps = ((travel / max_step).ceil() as u32).clamp(1, 64);
        let sub_dt = dt / steps as f32;
        let mut p = feet;
        let mut v = velocity;
        let mut result = SlideResult {
            position: p,
            velocity: v,
            hit_floor: false,
            hit_ceiling: false,
            wall_normal: None,
        };
        for _ in 0..steps {
            p += v * sub_dt;
            let (resolved, contacts) = self.depenetrate(p, capsule);
            p = resolved;
            for c in contacts {
                let into = v.dot(c.normal);
                if into < 0.0 {
                    v -= c.normal * into;
                }
                if c.normal.y >= FLOOR_NORMAL_Y {
                    result.hit_floor = true;
                } else if c.normal.y <= -FLOOR_NORMAL_Y {
                    result.hit_ceiling = true;
                } else {
                    result.wall_normal = Some(c.normal);
                }
            }
        }
        result.position = p;
        result.velocity = v;
        result
    }

    /// Vertical gap between the capsule's bottom and the closest floor below
    /// it, if a floor is within `max_drop`. Negative values mean the capsule
    /// already rests slightly inside the floor.
    pub fn ground_gap(&self, feet: Vec3, capsule: Capsule, max_drop: f32) -> Option<f32> {
        let r = capsule.radius;
        let center_y = feet.y + r;
        self.boxes
            .iter()
            .filter_map(|b| {
                let dx = feet.x - feet.x.clamp(b.min.x, b.max.x);
                let dz = feet.z - feet.z.clamp(b.min.z, b.max.z);
                let horizontal = dx.hypot(dz);
                if horizontal >= r || b.max.y > center_y {
                    return None;
                }
                let lift = (r * r - horizontal * horizontal).sqrt();
                let gap = center_y - b.max.y - lift;
                (gap <= max_drop).then_some(gap)
            })
            .reduce(f32::min)
    }

    /// Tries to climb a small step while moving horizontally by `delta`.
    ///
    /// Lifts the capsule by up to `step_height`, moves, then lowers it back
    /// onto the step. Returns the new feet position if the step succeeded and
    /// gained more horizontal distance than `plain_progress`.
    pub fn try_step_up(
        &self,
        feet: Vec3,
        capsule: Capsule,
        delta: Vec3,
        step_height: f32,
        plain_progress: f32,
    ) -> Option<Vec3> {
        let lifted = feet + Vec3::Y * step_height;
        if self.overlaps(lifted, capsule) {
            return None;
        }
        let flat = Vec3::new(delta.x, 0.0, delta.z);
        let moved = self.move_and_slide(lifted, capsule, flat, 1.0).position;
        let gap = self.ground_gap(moved, capsule, step_height + SKIN * 4.0)?;
        let landed = moved - Vec3::Y * (gap - SKIN);
        let progress = Vec3::new(landed.x - feet.x, 0.0, landed.z - feet.z).length();
        // The round bottom can ride over an edge while lifted, so the final
        // rise is checked as well: anything above `step_height` is a ledge.
        let rise = landed.y - feet.y;
        (progress > plain_progress + 1e-4
            && rise > 0.01
            && rise <= step_height + SKIN * 4.0
            && !self.overlaps(landed, capsule))
        .then_some(landed)
    }

    /// Finds a ledge in front of the capsule that it could mantle onto.
    ///
    /// `forward` is a horizontal unit direction. A ledge is the top of a box
    /// just ahead whose height above the feet lies in `(min_rise, max_rise]`,
    /// with room for the capsule both above the current spot and on top.
    pub fn find_ledge(
        &self,
        feet: Vec3,
        capsule: Capsule,
        forward: Vec3,
        min_rise: f32,
        max_rise: f32,
    ) -> Option<Vec3> {
        let probe = feet + forward * (capsule.radius + 0.35);
        let top = self
            .boxes
            .iter()
            .filter(|b| b.contains_xz(probe))
            .map(|b| b.max.y)
            .filter(|&y| y > feet.y + min_rise && y <= feet.y + max_rise)
            .reduce(f32::max)?;
        let raised = Vec3::new(feet.x, top + SKIN * 4.0, feet.z);
        let target = Vec3::new(probe.x, top + SKIN * 4.0, probe.z);
        (!self.overlaps(raised, capsule) && !self.overlaps(target, capsule)).then_some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP: Capsule = Capsule {
        radius: 0.3,
        height: 1.8,
    };

    fn floor() -> Aabb {
        Aabb::from_center(Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 0.5, 20.0))
    }

    fn wall_at_x(x: f32) -> Aabb {
        Aabb::from_center(Vec3::new(x + 0.5, 2.0, 0.0), Vec3::new(0.5, 2.0, 10.0))
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn aabb_helpers() {
        let b = Aabb::from_center(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 0.5, 2.0));
        assert_eq!(b.min, Vec3::new(0.0, 1.5, 1.0));
        assert_eq!(b.max, Vec3::new(2.0, 2.5, 5.0));
        assert_eq!(b.center(), Vec3::new(1.0, 2.0, 3.0));
        assert!(b.contains(Vec3::new(1.0, 2.0, 3.0)));
        assert!(b.contains(b.max));
        assert!(!b.contains(Vec3::new(1.0, 2.6, 3.0)));
        assert!(b.contains_xz(Vec3::new(2.0, 99.0, 1.0)));
        assert!(!b.contains_xz(Vec3::new(2.1, 0.0, 1.0)));
        assert!(!b.contains_xz(Vec3::new(1.0, 0.0, 5.1)));
        assert!(!b.contains_xz(Vec3::new(-0.1, 0.0, 3.0)));
        assert!(!b.contains_xz(Vec3::new(1.0, 0.0, 0.9)));
    }

    #[test]
    fn segment_spans_between_the_end_spheres() {
        assert_eq!(CAP.segment(Vec3::new(0.0, 1.0, 0.0)), (1.3, 2.5));
    }

    #[test]
    fn no_contact_when_apart() {
        let wall = wall_at_x(1.0);
        assert_eq!(
            capsule_box_contact(Vec3::new(0.5, 0.0, 0.0), CAP, &wall),
            None
        );
        // Exactly touching is not penetration.
        assert_eq!(
            capsule_box_contact(Vec3::new(0.7, 0.0, 0.0), CAP, &wall),
            None
        );
    }

    #[test]
    fn side_contact_pushes_horizontally() {
        let c = capsule_box_contact(Vec3::new(0.8, 1.0, 0.0), CAP, &wall_at_x(1.0)).unwrap();
        assert!(c.normal.abs_diff_eq(Vec3::NEG_X, 1e-6));
        assert!(near(c.depth, 0.1));
    }

    #[test]
    fn floor_contact_pushes_up_and_ceiling_down() {
        let c = capsule_box_contact(Vec3::new(0.0, -0.05, 0.0), CAP, &floor()).unwrap();
        assert!(c.normal.abs_diff_eq(Vec3::Y, 1e-6));
        assert!(near(c.depth, 0.05));
        let ceiling = Aabb::from_center(Vec3::new(0.0, 2.25, 0.0), Vec3::new(2.0, 0.5, 2.0));
        let c = capsule_box_contact(Vec3::new(0.0, 0.0, 0.0), CAP, &ceiling).unwrap();
        assert!(c.normal.abs_diff_eq(Vec3::NEG_Y, 1e-6));
        assert!(near(c.depth, 0.05));
    }

    #[test]
    fn edge_contact_has_a_diagonal_normal() {
        let ledge = Aabb::from_center(Vec3::new(1.0, 0.5, 0.0), Vec3::new(0.5, 0.5, 1.0));
        // Bottom sphere centre at (0.4, 1.1): nearest box point (0.5, 1.0).
        let c = capsule_box_contact(Vec3::new(0.4, 0.8, 0.0), CAP, &ledge).unwrap();
        let expected = Vec3::new(-0.1, 0.1, 0.0).normalize();
        assert!(c.normal.abs_diff_eq(expected, 1e-5));
        assert!(near(c.depth, 0.3 - 0.1_f32.hypot(0.1)));
    }

    #[test]
    fn deep_overlap_uses_the_shortest_exit() {
        let b = Aabb::from_center(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        // Axis inside the box, near the +x face.
        let c = capsule_box_contact(Vec3::new(0.9, 0.5, 0.0), CAP, &b).unwrap();
        assert_eq!(c.normal, Vec3::X);
        assert!(near(c.depth, 0.4));
        let c = capsule_box_contact(Vec3::new(-0.9, 0.5, 0.0), CAP, &b).unwrap();
        assert_eq!(c.normal, Vec3::NEG_X);
        let c = capsule_box_contact(Vec3::new(0.0, 0.5, 0.95), CAP, &b).unwrap();
        assert_eq!(c.normal, Vec3::Z);
        let c = capsule_box_contact(Vec3::new(0.0, 0.5, -0.95), CAP, &b).unwrap();
        assert_eq!(c.normal, Vec3::NEG_Z);
        // Feet just under the top: leave upwards.
        let c = capsule_box_contact(Vec3::new(0.0, 1.9, 0.0), CAP, &b).unwrap();
        assert_eq!(c.normal, Vec3::Y);
        assert!(near(c.depth, 0.1));
        // Head just above the bottom: leave downwards.
        let c = capsule_box_contact(Vec3::new(0.0, -1.7, 0.0), CAP, &b).unwrap();
        assert_eq!(c.normal, Vec3::NEG_Y);
        assert!(near(c.depth, 0.1));
    }

    #[test]
    fn overlap_ignores_resting_contact() {
        let world = CollisionWorld::new(vec![floor()]);
        assert!(!world.overlaps(Vec3::new(0.0, 0.0, 0.0), CAP));
        assert!(!world.overlaps(Vec3::new(0.0, -SKIN, 0.0), CAP));
        assert!(world.overlaps(Vec3::new(0.0, -0.01, 0.0), CAP));
    }

    #[test]
    fn depenetrate_resolves_and_reports() {
        let world = CollisionWorld::new(vec![floor(), wall_at_x(1.0)]);
        let (p, contacts) = world.depenetrate(Vec3::new(0.8, -0.1, 0.0), CAP);
        assert_eq!(contacts.len(), 2);
        assert!(near(p.x, 0.7 - SKIN));
        assert!(near(p.y, SKIN));
        let (same, none) = world.depenetrate(Vec3::new(0.0, 0.5, 0.0), CAP);
        assert_eq!(same, Vec3::new(0.0, 0.5, 0.0));
        assert_eq!(none, Vec::<Contact>::new());
    }

    #[test]
    fn sliding_along_a_wall_keeps_the_parallel_motion() {
        let world = CollisionWorld::new(vec![floor(), wall_at_x(1.0)]);
        let start = Vec3::new(0.69, 0.0, 0.0);
        let r = world.move_and_slide(start, CAP, Vec3::new(3.0, 0.0, 2.0), 0.5);
        assert!(r.position.x <= 0.7 + 1e-4, "{}", r.position.x);
        assert!(near(r.position.z, 1.0));
        assert!(near(r.velocity.x, 0.0));
        assert!(near(r.velocity.z, 2.0));
        let n = r.wall_normal.unwrap();
        assert!(n.abs_diff_eq(Vec3::NEG_X, 1e-5));
        assert!(!r.hit_ceiling);
    }

    #[test]
    fn fast_motion_does_not_tunnel_through_a_thin_wall() {
        let thin = Aabb::from_center(Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.05, 1.0, 5.0));
        let world = CollisionWorld::new(vec![thin]);
        let r = world.move_and_slide(
            Vec3::new(0.0, 0.2, 0.0),
            CAP,
            Vec3::new(40.0, 0.0, 0.0),
            0.1,
        );
        assert!(r.position.x < 1.95 - 0.29, "{}", r.position.x);
    }

    #[test]
    fn falling_lands_on_the_floor() {
        let world = CollisionWorld::new(vec![floor()]);
        let r = world.move_and_slide(
            Vec3::new(0.0, 0.05, 0.0),
            CAP,
            Vec3::new(0.0, -2.0, 0.0),
            0.1,
        );
        assert!(r.hit_floor);
        assert!(near(r.position.y, SKIN));
        assert!(near(r.velocity.y, 0.0));
        assert_eq!(r.wall_normal, None);
    }

    #[test]
    fn jumping_into_a_ceiling_stops_upward_motion() {
        let ceiling = Aabb::from_center(Vec3::new(0.0, 2.5, 0.0), Vec3::new(2.0, 0.5, 2.0));
        let world = CollisionWorld::new(vec![ceiling]);
        let r = world.move_and_slide(Vec3::new(0.0, 0.1, 0.0), CAP, Vec3::new(0.0, 4.0, 0.0), 0.1);
        assert!(r.hit_ceiling);
        assert!(!r.hit_floor);
        assert!(near(r.velocity.y, 0.0));
        assert!(r.position.y + CAP.height <= 2.0 + 1e-4);
    }

    #[test]
    fn velocity_moving_away_from_a_contact_is_kept() {
        let world = CollisionWorld::new(vec![floor()]);
        // Starts slightly inside the floor but already moving up.
        let r = world.move_and_slide(
            Vec3::new(0.0, -0.01, 0.0),
            CAP,
            Vec3::new(0.0, 1.0, 0.0),
            0.01,
        );
        assert!(near(r.velocity.y, 1.0));
    }

    #[test]
    fn zero_motion_is_one_substep() {
        let world = CollisionWorld::default();
        let r = world.move_and_slide(Vec3::ONE, CAP, Vec3::ZERO, 0.016);
        assert_eq!(r.position, Vec3::ONE);
        assert_eq!(r.velocity, Vec3::ZERO);
    }

    #[test]
    fn ground_gap_measures_flat_floor_and_edges() {
        let world = CollisionWorld::new(vec![floor()]);
        let g = world
            .ground_gap(Vec3::new(0.0, 0.25, 0.0), CAP, 1.0)
            .unwrap();
        assert!(near(g, 0.25));
        assert_eq!(world.ground_gap(Vec3::new(0.0, 2.0, 0.0), CAP, 1.0), None);
        // Above the floor's top but overlapping: a negative gap.
        let g = world
            .ground_gap(Vec3::new(0.0, -0.1, 0.0), CAP, 1.0)
            .unwrap();
        assert!(near(g, -0.1));
        // A box beside the capsule (beyond the radius) does not count.
        let side = Aabb::from_center(Vec3::new(5.0, 0.5, 0.0), Vec3::splat(0.5));
        let w2 = CollisionWorld::new(vec![side]);
        assert_eq!(w2.ground_gap(Vec3::new(4.0, 1.0, 0.0), CAP, 1.0), None);
        // Over the box edge: the round bottom rests lower than the flat top.
        let g = w2.ground_gap(Vec3::new(4.4, 1.0, 0.0), CAP, 1.0).unwrap();
        let lift = (0.09_f32 - 0.01).sqrt();
        assert!(near(g, 1.3 - 1.0 - lift));
        // A box above the bottom sphere centre is not a floor.
        let high = Aabb::from_center(Vec3::new(0.0, 1.0, 0.0), Vec3::splat(0.5));
        let w3 = CollisionWorld::new(vec![high]);
        assert_eq!(w3.ground_gap(Vec3::new(0.0, 1.0, 0.0), CAP, 1.0), None);
    }

    #[test]
    fn ground_gap_picks_the_closest_floor() {
        let low = floor();
        let step = Aabb::from_center(Vec3::new(0.0, 0.1, 0.0), Vec3::new(1.0, 0.1, 1.0));
        let world = CollisionWorld::new(vec![low, step]);
        let g = world
            .ground_gap(Vec3::new(0.0, 0.5, 0.0), CAP, 2.0)
            .unwrap();
        assert!(near(g, 0.3));
    }

    fn step_world(step_top: f32) -> CollisionWorld {
        let step = Aabb::from_center(
            Vec3::new(1.5, step_top * 0.5, 0.0),
            Vec3::new(1.0, step_top * 0.5, 2.0),
        );
        CollisionWorld::new(vec![floor(), step])
    }

    #[test]
    fn step_up_climbs_a_small_step() {
        let world = step_world(0.25);
        let start = Vec3::new(0.2, SKIN, 0.0);
        let p = world
            .try_step_up(start, CAP, Vec3::new(0.3, 0.0, 0.0), 0.35, 0.0)
            .unwrap();
        assert!(near(p.x, 0.5));
        assert!(near(p.y, 0.25), "{}", p.y);
    }

    #[test]
    fn step_up_refuses_a_tall_step_or_no_gain() {
        let world = step_world(0.6);
        let start = Vec3::new(0.2, SKIN, 0.0);
        assert_eq!(
            world.try_step_up(start, CAP, Vec3::new(0.3, 0.0, 0.0), 0.35, 0.0),
            None
        );
        let low = step_world(0.25);
        // Plain movement already got as far: no step needed.
        assert_eq!(
            low.try_step_up(start, CAP, Vec3::new(0.3, 0.0, 0.0), 0.35, 0.3),
            None
        );
        // Flat ground ahead: lifting and lowering returns to the same height.
        let flat = CollisionWorld::new(vec![floor()]);
        assert_eq!(
            flat.try_step_up(start, CAP, Vec3::new(0.3, 0.0, 0.0), 0.35, 0.0),
            None
        );
    }

    #[test]
    fn step_up_blocked_by_low_ceiling_or_with_no_floor() {
        let mut world = step_world(0.25);
        world.boxes.push(Aabb::from_center(
            Vec3::new(0.0, 2.05, 0.0),
            Vec3::new(3.0, 0.2, 3.0),
        ));
        let start = Vec3::new(0.2, SKIN, 0.0);
        assert_eq!(
            world.try_step_up(start, CAP, Vec3::new(0.3, 0.0, 0.0), 0.35, 0.0),
            None
        );
        let void = CollisionWorld::default();
        assert_eq!(
            void.try_step_up(start, CAP, Vec3::new(0.3, 0.0, 0.0), 0.35, 0.0),
            None
        );
    }

    #[test]
    fn ledge_found_within_reach_and_height() {
        let crate_box = Aabb::from_center(Vec3::new(1.0, 0.75, 0.0), Vec3::new(0.5, 0.75, 0.5));
        let world = CollisionWorld::new(vec![floor(), crate_box]);
        let feet = Vec3::new(0.2, 0.0, 0.0);
        let target = world.find_ledge(feet, CAP, Vec3::X, 0.35, 1.6).unwrap();
        assert!(near(target.x, 0.85));
        assert!(near(target.y, 1.5 + SKIN * 4.0));
        assert!(near(target.z, 0.0));
    }

    #[test]
    fn ledge_rejected_when_too_high_too_low_or_absent() {
        let tall = Aabb::from_center(Vec3::new(1.0, 1.0, 0.0), Vec3::new(0.5, 1.0, 0.5));
        let world = CollisionWorld::new(vec![floor(), tall]);
        let feet = Vec3::new(0.2, 0.0, 0.0);
        assert_eq!(world.find_ledge(feet, CAP, Vec3::X, 0.35, 1.6), None);
        let low = Aabb::from_center(Vec3::new(1.0, 0.1, 0.0), Vec3::new(0.5, 0.1, 0.5));
        let world = CollisionWorld::new(vec![floor(), low]);
        assert_eq!(world.find_ledge(feet, CAP, Vec3::X, 0.35, 1.6), None);
        assert_eq!(world.find_ledge(feet, CAP, Vec3::NEG_X, 0.35, 1.6), None);
    }

    #[test]
    fn ledge_rejected_without_headroom() {
        let crate_box = Aabb::from_center(Vec3::new(1.0, 0.75, 0.0), Vec3::new(0.5, 0.75, 0.5));
        // A beam right above the ledge leaves no room on top.
        let beam = Aabb::from_center(Vec3::new(1.0, 2.6, 0.0), Vec3::new(0.5, 0.2, 0.5));
        let world = CollisionWorld::new(vec![floor(), crate_box, beam]);
        assert_eq!(
            world.find_ledge(Vec3::new(0.2, 0.0, 0.0), CAP, Vec3::X, 0.35, 1.6),
            None
        );
        // A ceiling over the player blocks the lift.
        let roof = Aabb::from_center(Vec3::new(0.0, 2.6, 0.0), Vec3::new(0.4, 0.2, 0.4));
        let world = CollisionWorld::new(vec![floor(), crate_box, roof]);
        assert_eq!(
            world.find_ledge(Vec3::new(0.2, 0.0, 0.0), CAP, Vec3::X, 0.35, 1.6),
            None
        );
    }
}
