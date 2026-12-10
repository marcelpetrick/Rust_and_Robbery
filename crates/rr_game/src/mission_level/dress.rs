// SPDX-License-Identifier: GPL-3.0-or-later
//! Mission themes: wall styles, facades, furniture and scenery.
//!
//! The converter in [`super::convert`] handles every layout piece by kind.
//! This module decides how each piece looks for a mission, by piece id, and
//! adds the scenery the layout does not describe: the mansion's roof,
//! garden and furnished rooms, the warehouse's quay, water and neighbours.
//! Extra pieces that block the player stay clear of every patrol route,
//! spawn and item; the scene tests check that.

use super::convert::{Ctx, Face, piece_box};
use super::look::Look;
use super::scene::{Builder, EPS, SceneProp, aabb, subtract_all, v};
use crate::collision::Aabb;
use bevy::math::{Quat, Vec3};
use rr_core::campaign::MissionId;
use rr_core::campaign::layout::{Piece, Surface};

/// Footprint of the merchant's house.
pub const MANSION_HOUSE: Aabb = Aabb {
    min: Vec3::new(-12.0, -3.2, -8.0),
    max: Vec3::new(12.0, 7.0, 8.0),
};

/// Footprint of the guild warehouse.
pub const WAREHOUSE_HALL: Aabb = Aabb {
    min: Vec3::new(-12.0, 0.0, -12.0),
    max: Vec3::new(12.0, 7.5, 8.0),
};

/// How a mission level is dressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    /// Bare boxes with stone walls; for layouts without a theme.
    Plain,
    /// A wealthy merchant's house: stone below, plaster and timber above.
    Mansion,
    /// A harbour warehouse: stone below, planks above, a lead roof.
    Warehouse,
}

/// The visible style of the upper storey of a shell wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facade {
    /// Plaster between oak posts, braces and windows.
    HalfTimber,
    /// Dark oak boards with shuttered windows.
    Planked,
}

impl Facade {
    /// Look of the upper storey.
    pub fn look(self) -> Look {
        match self {
            Self::HalfTimber => Look::Plaster,
            Self::Planked => Look::OakDark,
        }
    }

    /// Rooms behind this facade have oak panelling.
    pub fn panelled(self) -> bool {
        self == Self::HalfTimber
    }
}

/// How a wall is built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WallStyle {
    /// A free-standing stone wall with plinth and cap.
    Perimeter,
    /// An outer wall of a building: stone up to `split`, then the facade.
    Shell {
        /// Height where the stone ends.
        split: f32,
        /// Upper storey style.
        facade: Facade,
        /// The building, to tell outside from inside.
        building: Aabb,
    },
    /// A plastered inner wall with panelling.
    Inner,
    /// An inner wall of oak boards.
    Clad,
}

impl Theme {
    /// The theme of a mission.
    pub fn for_mission(id: MissionId) -> Self {
        match id {
            MissionId::Tutorial => Self::Plain,
            MissionId::Mansion => Self::Mansion,
            MissionId::Warehouse => Self::Warehouse,
        }
    }

    /// The main building, if the theme has one.
    pub fn building(self) -> Option<Aabb> {
        match self {
            Self::Plain => None,
            Self::Mansion => Some(MANSION_HOUSE),
            Self::Warehouse => Some(WAREHOUSE_HALL),
        }
    }

    /// Look of a floor slab.
    pub fn floor_look(self, surface: Surface) -> Look {
        match (self, surface) {
            (_, Surface::Cobble) => Look::Cobble,
            (_, Surface::Grass) => Look::Grass,
            (_, Surface::Earth) => Look::Earth,
            (_, Surface::Stone) => Look::Flagstone,
            (Self::Warehouse, Surface::Wood) => Look::OakDark,
            (_, Surface::Wood | Surface::Carpet) => Look::Oak,
            (_, Surface::Lead) => Look::Lead,
        }
    }

    /// Style of a wall, by id.
    pub fn wall_style(self, id: &str) -> WallStyle {
        match (self, id) {
            (Self::Mansion, "house_north" | "house_south" | "house_west" | "house_east") => {
                WallStyle::Shell {
                    split: 3.5,
                    facade: Facade::HalfTimber,
                    building: MANSION_HOUSE,
                }
            }
            (
                Self::Mansion,
                "hall_wall_west" | "hall_wall_east" | "west_wing_wall" | "east_wing_wall",
            ) => WallStyle::Inner,
            (Self::Warehouse, "north_wall" | "south_wall" | "west_wall" | "east_wall") => {
                WallStyle::Shell {
                    split: 4.0,
                    facade: Facade::Planked,
                    building: WAREHOUSE_HALL,
                }
            }
            (Self::Warehouse, "office_west_wall" | "office_south_wall") => WallStyle::Clad,
            _ => WallStyle::Perimeter,
        }
    }

    /// Floor heights of rooms that get oak panelling.
    pub fn storeys(self) -> &'static [f32] {
        match self {
            Self::Mansion => &[0.0, 3.5],
            Self::Plain | Self::Warehouse => &[],
        }
    }

    /// Look of a staircase.
    pub fn stair_look(self, id: &str) -> Look {
        match (self, id) {
            (Self::Mansion, "cellar_stair") => Look::Stone,
            (Self::Mansion, "main_stair") => Look::Oak,
            _ => Look::OakDark,
        }
    }

    /// Footstep surface of a staircase.
    pub fn stair_surface(self, id: &str) -> Surface {
        if self == Self::Mansion && id == "cellar_stair" {
            Surface::Stone
        } else {
            Surface::Wood
        }
    }

    /// Lights that cast shadow maps (a few per level, for speed).
    pub fn shadowed(self, id: u32) -> bool {
        matches!(
            (self, id),
            (Self::Mansion, 1 | 3 | 6 | 10) | (Self::Warehouse, 1 | 2 | 4)
        )
    }
}

/// Deterministic pseudo-random choice from a position.
fn pick(a: f32, b: f32, n: u32) -> u32 {
    let h = ((a * 12.9898 + b * 78.233).sin() * 43_758.547)
        .fract()
        .abs();
    (h * n as f32) as u32 % n
}

/// A window on a face, centred at `c` along it.
pub fn window(b: &mut Builder, face: &Face, c: f32, y: [f32; 2], width: f32, frame: Look) {
    let (y0, y1) = (y[0], y[1]);
    let (l0, l1) = (c - width * 0.5, c + width * 0.5);
    let glass = if pick(c, y0, 3) == 0 {
        Look::WindowLit
    } else {
        Look::WindowDark
    };
    face.slab(b, [l0, l1], [y0, y1], [0.0, 0.03], glass);
    face.slab(b, [l0 - 0.1, l0], [y0, y1], [-0.01, 0.07], frame);
    face.slab(b, [l1, l1 + 0.1], [y0, y1], [-0.01, 0.07], frame);
    face.slab(
        b,
        [l0 - 0.14, l1 + 0.14],
        [y0 - 0.12, y0],
        [-0.01, 0.1],
        frame,
    );
    face.slab(
        b,
        [l0 - 0.12, l1 + 0.12],
        [y1, y1 + 0.1],
        [-0.01, 0.08],
        frame,
    );
    face.slab(
        b,
        [c - 0.025, c + 0.025],
        [y0, y1],
        [0.0, 0.05],
        Look::Timber,
    );
    let t = y0 + (y1 - y0) * 0.62;
    face.slab(
        b,
        [l0, l1],
        [t - 0.025, t + 0.025],
        [0.0, 0.05],
        Look::Timber,
    );
}

/// A pair of closed shutters.
fn shutters(b: &mut Builder, face: &Face, c: f32, y: [f32; 2], width: f32) {
    let (l0, l1) = (c - width * 0.5, c + width * 0.5);
    face.slab(b, [l0, l1], y, [0.0, 0.04], Look::Timber);
    face.slab(
        b,
        [l0 + 0.03, c - 0.01],
        [y[0] + 0.03, y[1] - 0.03],
        [0.04, 0.06],
        Look::OakDark,
    );
    face.slab(
        b,
        [c + 0.01, l1 - 0.03],
        [y[0] + 0.03, y[1] - 0.03],
        [0.04, 0.06],
        Look::OakDark,
    );
    for yy in [y[0] + 0.2, y[1] - 0.28] {
        face.slab(
            b,
            [l0 + 0.05, l1 - 0.05],
            [yy, yy + 0.06],
            [0.06, 0.07],
            Look::Iron,
        );
    }
}

/// Splits `[l0, l1]` into panels of about `size` metres.
fn panels(l0: f32, l1: f32, size: f32) -> (usize, f32) {
    let n = ((l1 - l0) / size).round().max(1.0) as usize;
    (n, (l1 - l0) / n as f32)
}

/// Decorates the outside face of a shell wall part.
pub fn facade(b: &mut Builder, style: Facade, face: &Face, part: &Aabb, split: f32, top: f32) {
    let covers = |y0: f32, y1: f32| part.min.y <= y0 + EPS && part.max.y >= y1 - EPS;
    if part.min.y < split - 0.2 && part.max.y > split + 0.2 {
        face.slab(
            b,
            [face.l0, face.l1],
            [split - 0.18, split + 0.02],
            [-0.01, 0.08],
            Look::StoneTrim,
        );
    }
    match style {
        Facade::HalfTimber => {
            if covers(0.9, 2.5) {
                let (n, step) = panels(face.l0, face.l1, 1.6);
                for i in (0..n).step_by(2) {
                    let c = face.l0 + step * (i as f32 + 0.5);
                    window(b, face, c, [1.0, 2.4], 0.8, Look::StoneTrim);
                }
            }
            half_timber(b, face, part, split, top);
        }
        Facade::Planked => {
            if covers(split, top) {
                let (n, step) = panels(face.l0, face.l1, 3.0);
                for i in 0..=n {
                    let l = (face.l0 + step * i as f32).clamp(face.l0 + 0.1, face.l1 - 0.1);
                    face.slab(
                        b,
                        [l - 0.1, l + 0.1],
                        [split, top],
                        [-0.01, 0.06],
                        Look::Timber,
                    );
                }
                for i in (0..n).step_by(2) {
                    let c = face.l0 + step * (i as f32 + 0.5);
                    shutters(b, face, c, [split + 1.1, split + 2.3], 0.9);
                }
            }
            if (part.max.y - top).abs() < EPS {
                face.slab(
                    b,
                    [face.l0, face.l1],
                    [top - 0.25, top],
                    [-0.01, 0.12],
                    Look::Timber,
                );
            }
        }
    }
}

/// Oak posts, rails, braces and windows over a plastered storey.
fn half_timber(b: &mut Builder, face: &Face, part: &Aabb, y0: f32, y1: f32) {
    for (ra, rb) in [(y0, y0 + 0.2), (y0 + 0.75, y0 + 0.9), (y1 - 0.2, y1)] {
        if part.min.y <= ra + EPS && part.max.y >= rb - EPS {
            face.slab(b, [face.l0, face.l1], [ra, rb], [-0.01, 0.05], Look::Timber);
        }
    }
    if part.min.y > y0 + EPS || part.max.y < y1 - EPS {
        return;
    }
    let (n, step) = panels(face.l0, face.l1, 1.6);
    for i in 0..=n {
        let l = (face.l0 + step * i as f32).clamp(face.l0 + 0.09, face.l1 - 0.09);
        face.slab(
            b,
            [l - 0.09, l + 0.09],
            [y0, y1],
            [-0.01, 0.055],
            Look::Timber,
        );
    }
    for i in 0..n {
        let a = face.l0 + step * i as f32;
        if i % 2 == 0 && step > 1.1 {
            window(
                b,
                face,
                a + step * 0.5,
                [y0 + 0.95, y0 + 2.45],
                0.7,
                Look::Timber,
            );
        } else {
            let (lo, hi) = (y0 + 0.9, y1 - 0.2);
            let (from, to) = if i % 4 == 1 {
                (
                    face.at(a + 0.15, lo, 0.03),
                    face.at(a + step - 0.15, hi, 0.03),
                )
            } else {
                (
                    face.at(a + 0.15, hi, 0.03),
                    face.at(a + step - 0.15, lo, 0.03),
                )
            };
            b.beam(from, to, 0.14, Look::Timber);
        }
    }
}

/// Dresses a solid piece by id; unknown pieces become crates.
pub fn solid(b: &mut Builder, theme: Theme, p: &Piece) {
    let bx = piece_box(p);
    match (theme, p.id) {
        (Theme::Mansion, "garden_bench") => bench(b, &bx),
        (Theme::Mansion, "kennel") => kennel(b, &bx),
        (Theme::Mansion, "flowerpot") => flowerpot(b, &bx),
        (Theme::Mansion, "wine_racks") => wine_rack(b, &bx),
        (Theme::Mansion, "barrels") => barrels(b, &bx),
        (Theme::Mansion, "library_shelves" | "study_shelf") | (Theme::Warehouse, "chart_shelf") => {
            bookcase(b, &bx);
        }
        (Theme::Mansion, "dining_table" | "kitchen_table") => table(b, &bx),
        (Theme::Mansion, "steward_desk" | "study_desk")
        | (Theme::Warehouse, "foremans_desk" | "office_desk") => {
            desk(b, &bx);
        }
        (Theme::Mansion, "hearth") => hearth(b, &bx),
        (Theme::Mansion, "bed") => bed(b, &bx, true),
        (Theme::Warehouse, "chandlery") => chandlery(b, &bx),
        (Theme::Warehouse, "ewalds_hut") => hut(b, &bx),
        (Theme::Warehouse, "tea_chests" | "dye_crates" | "loft_crate") => crate_stack(b, &bx),
        (Theme::Warehouse, "strongbox") => chest(b, &bx),
        _ => wooden_crate(b, &bx),
    }
}

/// A crate with iron bands.
pub fn wooden_crate(b: &mut Builder, bx: &Aabb) {
    b.solid(bx.min, bx.max, Look::Oak);
    let h = (bx.max.y - bx.min.y) * 0.08;
    for y in [bx.min.y + h, bx.max.y - h * 2.0] {
        b.deco(
            v(bx.min.x - 0.01, y, bx.min.z - 0.01),
            v(bx.max.x + 0.01, y + h, bx.max.z + 0.01),
            Look::Iron,
        );
    }
}

/// A stack of crates filling a box, flat on top.
fn crate_stack(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let size = bx.max - bx.min;
    let nx = (size.x / 1.0).round().max(1.0) as usize;
    let nz = (size.z / 1.0).round().max(1.0) as usize;
    let (sx, sz) = (size.x / nx as f32, size.z / nz as f32);
    for i in 0..nx {
        for k in 0..nz {
            let lo = v(bx.min.x + sx * i as f32, bx.min.y, bx.min.z + sz * k as f32);
            let hi = lo + v(sx, size.y, sz);
            let gap = v(0.02, 0.0, 0.02);
            let look = if (i + k) % 2 == 0 {
                Look::Oak
            } else {
                Look::OakDark
            };
            b.deco(lo + gap, hi - gap, look);
            for y in [lo.y + 0.08, hi.y - 0.16] {
                b.deco(
                    v(lo.x + 0.01, y, lo.z + 0.01),
                    v(hi.x - 0.01, y + 0.06, hi.z - 0.01),
                    Look::Iron,
                );
            }
        }
    }
}

/// An iron-bound chest.
fn chest(b: &mut Builder, bx: &Aabb) {
    b.solid(bx.min, bx.max, Look::OakDark);
    let c = bx.center();
    let s = (bx.max - bx.min) * 0.5;
    for dx in [-0.6, 0.6] {
        b.deco(
            v(c.x + s.x * dx - 0.03, bx.min.y - 0.0, bx.min.z - 0.012),
            v(c.x + s.x * dx + 0.03, bx.max.y + 0.012, bx.max.z + 0.012),
            Look::Iron,
        );
    }
    b.deco(
        v(c.x - 0.06, bx.max.y - 0.22, bx.max.z),
        v(c.x + 0.06, bx.max.y - 0.06, bx.max.z + 0.025),
        Look::Brass,
    );
}

/// A garden bench: seat, legs and a back.
fn bench(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let top = bx.max.y;
    b.deco(v(bx.min.x, top - 0.06, bx.min.z), bx.max, Look::Oak);
    for x in [bx.min.x + 0.1, bx.max.x - 0.18] {
        b.deco(
            v(x, bx.min.y, bx.min.z + 0.05),
            v(x + 0.08, top - 0.06, bx.max.z - 0.05),
            Look::StoneTrim,
        );
    }
    b.deco(
        v(bx.min.x, top, bx.min.z),
        v(bx.max.x, top + 0.45, bx.min.z + 0.06),
        Look::OakDark,
    );
}

/// The dog's kennel with a pitched roof.
fn kennel(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let eaves = bx.min.y + (bx.max.y - bx.min.y) * 0.7;
    b.deco(bx.min, v(bx.max.x, eaves, bx.max.z), Look::OakDark);
    let c = bx.center();
    b.deco(
        v(c.x - 0.3, bx.min.y, bx.max.z),
        v(c.x + 0.3, bx.min.y + 0.6, bx.max.z + 0.01),
        Look::WindowDark,
    );
    b.props.push(SceneProp::Gable {
        base: v(c.x, eaves, c.z),
        along_x: true,
        half_length: (bx.max.x - bx.min.x) * 0.5 + 0.1,
        half_width: (bx.max.z - bx.min.z) * 0.5 + 0.1,
        height: bx.max.y - eaves,
        look: Look::Straw,
    });
}

/// A clay pot with a shrub.
fn flowerpot(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let c = bx.center();
    let r = (bx.max.x - bx.min.x) * 0.5;
    let h = bx.max.y - bx.min.y;
    b.post(v(c.x, bx.min.y, c.z), r, h * 0.7, Look::Terracotta);
    b.ball(
        v(c.x, bx.min.y + h * 0.85, c.z),
        r * 1.1,
        v(1.0, 0.8, 1.0),
        Look::Foliage,
    );
}

/// Wine racks: a frame with bottle ends.
fn wine_rack(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    b.deco(bx.min, v(bx.max.x, bx.max.y, bx.min.z + 0.1), Look::OakDark);
    let rows = ((bx.max.y - bx.min.y) / 0.4).floor() as usize;
    for r in 0..=rows {
        let y = bx.min.y + 0.4 * r as f32;
        b.deco(
            v(bx.min.x, y.min(bx.max.y - 0.04), bx.min.z),
            v(bx.max.x, (y + 0.04).min(bx.max.y), bx.max.z),
            Look::OakDark,
        );
    }
    let mut x = bx.min.x + 0.2;
    while x < bx.max.x - 0.1 {
        b.deco(
            v(x - 0.03, bx.min.y, bx.max.z - 0.06),
            v(x + 0.03, bx.max.y, bx.max.z),
            Look::OakDark,
        );
        for r in 0..rows {
            let y = bx.min.y + 0.4 * r as f32 + 0.2;
            for dx in [-0.11, 0.11] {
                b.ball(
                    v(x + 0.2 + dx, y, bx.max.z - 0.05),
                    0.045,
                    Vec3::ONE,
                    Look::WindowDark,
                );
            }
        }
        x += 0.5;
    }
}

/// Barrels standing in a box.
fn barrels(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let size = bx.max - bx.min;
    let nx = (size.x / 1.0).round().max(1.0) as usize;
    let nz = (size.z / 1.0).round().max(1.0) as usize;
    let r = (size.x / nx as f32).min(size.z / nz as f32) * 0.47;
    for i in 0..nx {
        for k in 0..nz {
            let c = v(
                bx.min.x + size.x * (i as f32 + 0.5) / nx as f32,
                bx.min.y,
                bx.min.z + size.z * (k as f32 + 0.5) / nz as f32,
            );
            barrel(b, c, r, size.y);
        }
    }
}

/// One barrel standing on `ground`.
fn barrel(b: &mut Builder, ground: Vec3, r: f32, h: f32) {
    b.post(ground, r, h, Look::Oak);
    for f in [0.15, 0.82] {
        b.post(ground + v(0.0, h * f, 0.0), r + 0.015, 0.05, Look::Iron);
    }
    b.post(
        ground + v(0.0, h - 0.01, 0.0),
        r * 0.92,
        0.012,
        Look::OakDark,
    );
}

/// A bookcase against the wall nearest its back, open towards the room.
fn bookcase(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let along_x = (bx.max.x - bx.min.x) >= (bx.max.z - bx.min.z);
    let centre = bx.center();
    let sign = if along_x {
        -centre.z.signum()
    } else {
        -centre.x.signum()
    };
    let front = Face::of(bx, along_x, sign);
    let depth = if along_x {
        bx.max.z - bx.min.z
    } else {
        bx.max.x - bx.min.x
    };
    // Back panel, sides and shelves.
    front.slab(
        b,
        [front.l0, front.l1],
        [bx.min.y, bx.max.y],
        [-depth, -depth + 0.05],
        Look::OakDark,
    );
    for (from, to) in [(front.l0, front.l0 + 0.05), (front.l1 - 0.05, front.l1)] {
        front.slab(
            b,
            [from, to],
            [bx.min.y, bx.max.y],
            [-depth, 0.0],
            Look::OakDark,
        );
    }
    let mut y = bx.min.y;
    while y < bx.max.y - 0.1 {
        front.slab(
            b,
            [front.l0 + 0.05, front.l1 - 0.05],
            [y, y + 0.03],
            [-depth + 0.05, 0.0],
            Look::OakDark,
        );
        // Books in blocks of varied height and colour.
        let mut l = front.l0 + 0.07;
        while l < front.l1 - 0.2 {
            let width = 0.18 + 0.08 * pick(l, y, 4) as f32;
            let end = (l + width).min(front.l1 - 0.07);
            let height = 0.24 + 0.03 * pick(y, l, 4) as f32;
            let look =
                [Look::BookRed, Look::BookGreen, Look::BookBrown][pick(l, y + 1.0, 3) as usize];
            front.slab(
                b,
                [l, end],
                [y + 0.03, y + 0.03 + height],
                [-depth + 0.07, -0.04],
                look,
            );
            l = end + 0.02;
        }
        y += 0.4;
    }
    front.slab(
        b,
        [front.l0, front.l1],
        [bx.max.y - 0.06, bx.max.y],
        [-depth, 0.03],
        Look::Timber,
    );
}

/// A table: a board on four legs.
fn table(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let top = bx.max.y;
    b.deco(v(bx.min.x, top - 0.07, bx.min.z), bx.max, Look::Oak);
    for (x, z) in [
        (bx.min.x + 0.12, bx.min.z + 0.12),
        (bx.max.x - 0.12, bx.min.z + 0.12),
        (bx.min.x + 0.12, bx.max.z - 0.12),
        (bx.max.x - 0.12, bx.max.z - 0.12),
    ] {
        b.deco(
            v(x - 0.05, bx.min.y, z - 0.05),
            v(x + 0.05, top - 0.07, z + 0.05),
            Look::OakDark,
        );
    }
    b.deco(
        v(bx.min.x + 0.15, bx.min.y + 0.15, bx.center().z - 0.03),
        v(bx.max.x - 0.15, bx.min.y + 0.22, bx.center().z + 0.03),
        Look::OakDark,
    );
}

/// A writing desk with drawers and a leather top.
fn desk(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let top = bx.max.y;
    b.deco(v(bx.min.x, top - 0.06, bx.min.z), bx.max, Look::OakDark);
    b.deco(
        v(bx.min.x + 0.15, top, bx.min.z + 0.12),
        v(bx.max.x - 0.15, top + 0.004, bx.max.z - 0.12),
        Look::BookGreen,
    );
    let w = ((bx.max.x - bx.min.x) * 0.3).min(0.5);
    for (a, z) in [(bx.min.x, bx.min.x + w), (bx.max.x - w, bx.max.x)] {
        b.deco(
            v(a, bx.min.y, bx.min.z + 0.03),
            v(z, top - 0.06, bx.max.z - 0.03),
            Look::Oak,
        );
        let mut y = bx.min.y + 0.12;
        while y < top - 0.2 {
            for (z0, z1) in [(bx.min.z, bx.min.z + 0.03), (bx.max.z - 0.03, bx.max.z)] {
                b.deco(
                    v(a + 0.04, y, z0 - 0.004),
                    v(z - 0.04, y + 0.18, z1 + 0.004),
                    Look::OakDark,
                );
            }
            y += 0.24;
        }
    }
}

/// A raised kitchen hearth under a plastered hood.
fn hearth(b: &mut Builder, bx: &Aabb) {
    b.blocker(bx.min, bx.max);
    let c = bx.center();
    let stone = bx.min.y + 0.65;
    b.deco(bx.min, v(bx.max.x, stone, bx.max.z), Look::StoneTrim);
    b.deco(
        v(bx.min.x, stone, bx.max.z - 0.2),
        bx.max + v(0.0, 1.8, 0.0),
        Look::Stone,
    );
    for (a, z) in [(bx.min.x, bx.min.x + 0.25), (bx.max.x - 0.25, bx.max.x)] {
        b.deco(
            v(a, stone, bx.min.z),
            v(z, bx.max.y + 0.4, bx.max.z),
            Look::Stone,
        );
    }
    b.deco(
        v(bx.min.x - 0.1, bx.max.y + 0.4, bx.min.z - 0.1),
        v(bx.max.x + 0.1, bx.max.y + 0.6, bx.max.z),
        Look::StoneTrim,
    );
    b.deco(
        v(bx.min.x + 0.1, bx.max.y + 0.6, bx.min.z + 0.1),
        v(bx.max.x - 0.1, bx.max.y + 1.8, bx.max.z),
        Look::Plaster,
    );
    // A pot hanging over the fire.
    b.rod(
        v(c.x, bx.max.y + 0.4, c.z),
        v(c.x, bx.max.y - 0.05, c.z),
        0.01,
        Look::Iron,
    );
    b.ball(
        v(c.x, bx.max.y - 0.18, c.z),
        0.17,
        v(1.0, 0.8, 1.0),
        Look::Iron,
    );
}

/// A four-poster bed with its head on the low-Z side (`head_min`) or the
/// high-Z side.
fn bed(b: &mut Builder, bx: &Aabb, head_min: bool) {
    b.blocker(bx.min, bx.max);
    let top = bx.max.y;
    let (head, foot) = if head_min {
        (bx.min.z, bx.max.z)
    } else {
        (bx.max.z, bx.min.z)
    };
    let dir = (foot - head).signum();
    b.deco(bx.min, v(bx.max.x, top - 0.25, bx.max.z), Look::OakDark);
    b.deco(
        v(bx.min.x + 0.05, top - 0.25, bx.min.z + 0.05),
        v(bx.max.x - 0.05, top - 0.06, bx.max.z - 0.05),
        Look::Linen,
    );
    let fold = head + dir * (bx.max.z - bx.min.z) * 0.3;
    b.deco(
        v(bx.min.x + 0.02, top - 0.12, fold.min(foot)),
        v(bx.max.x - 0.02, top, fold.max(foot)),
        Look::Blanket,
    );
    b.ball(
        v(bx.center().x, top - 0.02, head + dir * 0.35),
        0.3,
        v(2.0, 0.45, 1.0),
        Look::Linen,
    );
    for x in [bx.min.x + 0.05, bx.max.x - 0.05] {
        for z in [bx.min.z + 0.05, bx.max.z - 0.05] {
            b.post(v(x, bx.min.y, z), 0.05, 2.1, Look::OakDark);
        }
    }
    b.deco(
        v(bx.min.x, head - 0.03, bx.min.z.min(head)),
        v(bx.max.x, top + 0.9, head + 0.03),
        Look::OakDark,
    );
    b.deco(
        v(bx.min.x - 0.05, bx.min.y + 2.0, bx.min.z - 0.05),
        v(bx.max.x + 0.05, bx.min.y + 2.12, bx.max.z + 0.05),
        Look::Carpet,
    );
}

/// A chair facing `towards` (a horizontal unit axis).
fn chair(b: &mut Builder, seat_center: Vec3, towards: Vec3) {
    let s = 0.22;
    let lo = v(seat_center.x - s, seat_center.y, seat_center.z - s);
    let hi = v(seat_center.x + s, seat_center.y + 0.46, seat_center.z + s);
    b.blocker(lo, hi);
    b.deco(v(lo.x, hi.y - 0.05, lo.z), hi, Look::Oak);
    for (x, z) in [
        (lo.x, lo.z),
        (hi.x - 0.05, lo.z),
        (lo.x, hi.z - 0.05),
        (hi.x - 0.05, hi.z - 0.05),
    ] {
        b.deco(
            v(x, lo.y, z),
            v(x + 0.05, hi.y - 0.05, z + 0.05),
            Look::OakDark,
        );
    }
    let back = seat_center - towards * (s - 0.03);
    let side = v(towards.z.abs(), 0.0, towards.x.abs()) * s;
    b.deco(
        back - side - towards * 0.03 + v(0.0, 0.41, 0.0),
        back + side + towards * 0.03 + v(0.0, 1.0, 0.0),
        Look::OakDark,
    );
}

/// The chandler's house next door: a half-timbered block with a roof.
fn chandlery(b: &mut Builder, bx: &Aabb) {
    building(b, bx, 3.0, &[(true, 1.0), (false, -1.0)], false);
}

/// A tall building block: stone ground floor, half-timbered above, a
/// roof along its long side. `faces` lists the faces to decorate.
fn building(b: &mut Builder, bx: &Aabb, split: f32, faces: &[(bool, f32)], slate: bool) {
    b.solid(bx.min, v(bx.max.x, split, bx.max.z), Look::Stone);
    b.solid(v(bx.min.x, split, bx.min.z), bx.max, Look::Plaster);
    for &(along_x, sign) in faces {
        let face = Face::of(bx, along_x, sign);
        facade(b, Facade::HalfTimber, &face, bx, split, bx.max.y);
    }
    let size = bx.max - bx.min;
    let along_x = size.x >= size.z;
    let (len, wid) = if along_x {
        (size.x, size.z)
    } else {
        (size.z, size.x)
    };
    b.props.push(SceneProp::Gable {
        base: v(bx.center().x, bx.max.y, bx.center().z),
        along_x,
        half_length: len * 0.5 + 0.3,
        half_width: wid * 0.5 + 0.4,
        height: (wid * 0.45).min(5.0),
        look: if slate { Look::Slate } else { Look::RoofTile },
    });
}

/// Ewald's hut: oak boards, a door, a window and a straw roof.
fn hut(b: &mut Builder, bx: &Aabb) {
    b.solid(bx.min, bx.max, Look::OakDark);
    let west = Face::of(bx, false, -1.0);
    let c = bx.center();
    west.slab(
        b,
        [c.z - 1.3, c.z - 0.5],
        [bx.min.y, bx.min.y + 2.0],
        [0.0, 0.04],
        Look::Oak,
    );
    shutters(b, &west, c.z + 1.0, [1.0, 1.7], 0.6);
    let south = Face::of(bx, true, 1.0);
    window(b, &south, c.x, [1.0, 1.8], 0.7, Look::Timber);
    b.props.push(SceneProp::Gable {
        base: v(c.x, bx.max.y, c.z),
        along_x: true,
        half_length: (bx.max.x - bx.min.x) * 0.5 + 0.3,
        half_width: (bx.max.z - bx.min.z) * 0.5 + 0.35,
        height: 1.3,
        look: Look::Straw,
    });
}

/// A gabled roof over a box: plastered gable ends inside tiled slopes,
/// ridge along X.
fn roof(b: &mut Builder, base: Vec3, half_x: f32, half_z: f32, height: f32, look: Look) {
    b.props.push(SceneProp::Gable {
        base,
        along_x: true,
        half_length: half_x,
        half_width: half_z,
        height,
        look: Look::Plaster,
    });
    let angle = (height / half_z).atan();
    let overhang = 0.7;
    let len = half_z.hypot(height) + overhang;
    let t = 0.18;
    let apex = base + v(0.0, height, 0.0);
    for side in [-1.0_f32, 1.0] {
        let down = v(0.0, -angle.sin(), side * angle.cos());
        let up = v(0.0, angle.cos(), side * angle.sin());
        let rotation = Quat::from_rotation_arc(Vec3::Z, down);
        b.deco_rotated(
            apex + down * (len * 0.5 - 0.1) + up * (t * 0.5 + 0.02),
            v(half_x + 0.5, t * 0.5, len * 0.5),
            rotation,
            look,
        );
        // Rake boards along the gable edges.
        for end in [-1.0, 1.0] {
            let x = end * (half_x + 0.04);
            b.beam(
                v(x, apex.y, apex.z),
                v(x, base.y, apex.z + side * half_z),
                0.12,
                Look::Timber,
            );
        }
    }
    b.deco(
        v(-half_x - 0.55, apex.y + 0.05, apex.z - 0.16),
        v(half_x + 0.55, apex.y + 0.3, apex.z + 0.16),
        Look::Timber,
    );
}

/// Scenery the layout does not describe.
pub fn extras(b: &mut Builder, theme: Theme, ctx: &Ctx) {
    match theme {
        Theme::Plain => {}
        Theme::Mansion => mansion(b, ctx),
        Theme::Warehouse => warehouse(b),
    }
}

/// Roof, garden, street and furnished rooms of the mansion.
fn mansion(b: &mut Builder, ctx: &Ctx) {
    let h = MANSION_HOUSE;
    // Ceiling over the upper floor, with beams, and the roof above.
    b.solid(
        v(h.min.x, 7.0, h.min.z),
        v(h.max.x, 7.25, h.max.z),
        Look::Plaster,
    );
    let mut x = h.min.x + 1.2;
    while x < h.max.x {
        b.deco(
            v(x - 0.11, 6.78, h.min.z + 0.5),
            v(x + 0.11, 7.0, h.max.z - 0.5),
            Look::Timber,
        );
        x += 2.4;
    }
    roof(b, v(0.0, 7.25, 0.0), h.max.x, h.max.z, 5.0, Look::RoofTile);
    for (lo, hi) in [
        (v(8.4, 7.0, 6.6), v(9.6, 10.2, 7.4)),
        (v(-8.6, 7.0, -1.0), v(-7.4, 13.0, -0.2)),
    ] {
        b.deco(lo, hi, Look::Stone);
        b.deco(
            lo + v(-0.1, hi.y - lo.y - 0.25, -0.1),
            hi + v(0.1, 0.0, 0.1),
            Look::StoneTrim,
        );
    }
    // Gable windows.
    for sign in [-1.0, 1.0] {
        let face = Face {
            along_x: false,
            plane: sign * h.max.x,
            sign,
            l0: h.min.z,
            l1: h.max.z,
        };
        window(b, &face, 0.0, [8.3, 9.5], 0.7, Look::Timber);
    }
    ground_floor_beams(b, ctx);
    // Balcony brackets.
    for x in [4.4, 7.8, 10.6] {
        b.beam(v(x, 1.9, -8.0), v(x, 2.98, -9.6), 0.16, Look::Timber);
    }
    garden(b);
    street(b);
    rooms(b);
}

/// Ceiling beams under the upper floor slabs inside the house.
fn ground_floor_beams(b: &mut Builder, ctx: &Ctx) {
    let holes: Vec<Aabb> = ctx
        .holes
        .iter()
        .map(|h| piece_box(h))
        .map(|h| aabb(h.min - v(0.0, 9.0, 0.0), h.max + v(0.0, 9.0, 0.0)))
        .collect();
    for (f, _) in &ctx.floors {
        let fb = piece_box(f);
        if (fb.max.y - 3.5).abs() > EPS || !MANSION_HOUSE.contains(fb.center()) {
            continue;
        }
        let mut x = fb.min.x + 0.8;
        while x < fb.max.x - 0.2 {
            let beam = aabb(
                v(x - 0.1, fb.min.y - 0.22, fb.min.z),
                v(x + 0.1, fb.min.y, fb.max.z),
            );
            for part in subtract_all(beam, &holes) {
                b.deco(part.min, part.max, Look::Timber);
            }
            x += 1.6;
        }
    }
}

/// Paths, hedges, flower beds and small trees.
fn garden(b: &mut Builder) {
    use crate::level::blueprint::SurfaceKind;
    for (lo, hi, lift) in [
        (v(-7.6, 0.0, -24.6), v(-6.4, 0.0, -8.0), 0.012),
        (v(-24.6, 0.0, -17.6), v(24.6, 0.0, -16.4), 0.016),
        (v(-12.0, 0.0, 9.6), v(-1.0, 0.0, 10.8), 0.012),
    ] {
        b.deco(lo, hi + v(0.0, lift, 0.0), Look::Gravel);
        b.zone(
            SurfaceKind::Gravel,
            lo - v(0.0, 0.15, 0.0),
            hi + v(0.0, 0.45, 0.0),
        );
    }
    // Hedges along the north and west walls.
    for (lo, hi) in [
        (v(-24.9, 0.0, -24.95), v(24.9, 1.3, -24.25)),
        (v(-24.95, 0.0, -24.25), v(-24.25, 1.3, -9.0)),
    ] {
        b.solid(lo, hi, Look::Foliage);
        let size = hi - lo;
        let along_x = size.x > size.z;
        let n = ((if along_x { size.x } else { size.z }) / 1.2) as usize;
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let c = if along_x {
                v(lo.x + size.x * t, hi.y, f32::midpoint(lo.z, hi.z))
            } else {
                v(f32::midpoint(lo.x, hi.x), hi.y, lo.z + size.z * t)
            };
            b.ball(c, 0.5, v(1.0, 0.45, 1.0), Look::Foliage);
        }
    }
    // Flower beds along the north front, clear of the garden doors.
    for (x0, x1) in [(-11.6, -8.4), (-5.6, -0.6), (0.6, 3.6)] {
        b.deco(v(x0, 0.0, -9.4), v(x1, 0.12, -8.15), Look::Earth);
        let mut x = x0 + 0.3;
        while x < x1 - 0.2 {
            let look = [Look::Carpet, Look::CarpetBorder, Look::Foliage][pick(x, 1.0, 3) as usize];
            b.ball(
                v(x, 0.2, -8.8 + 0.2 * pick(x, 2.0, 3) as f32 - 0.2),
                0.16,
                v(1.0, 0.8, 1.0),
                look,
            );
            x += 0.45;
        }
    }
    // Small fruit trees.
    for (x, z) in [(-19.0, -11.5), (17.0, -11.5), (-19.5, 4.0)] {
        b.blocker(v(x - 0.2, 0.0, z - 0.2), v(x + 0.2, 2.4, z + 0.2));
        b.post(v(x, 0.0, z), 0.17, 2.6, Look::Bark);
        for (dx, dy, dz, r) in [
            (0.0, 3.2, 0.0, 1.4),
            (0.8, 2.8, 0.4, 0.9),
            (-0.7, 2.9, -0.5, 1.0),
        ] {
            b.ball(v(x + dx, dy, z + dz), r, v(1.0, 0.8, 1.0), Look::Foliage);
        }
    }
    // Planters with bay trees beside the front door, and its step.
    for x in [-2.8, 2.8] {
        b.solid(
            v(x - 0.4, 0.0, 8.15),
            v(x + 0.4, 0.7, 8.95),
            Look::StoneTrim,
        );
        b.ball(v(x, 1.25, 8.55), 0.55, v(1.0, 1.2, 1.0), Look::Foliage);
    }
    b.solid(v(-1.4, 0.0, 8.0), v(1.4, 0.15, 8.6), Look::StoneTrim);
    // Woodpile in the service yard.
    b.blocker(v(24.0, 0.0, 0.0), v(25.0, 1.2, 4.0));
    for (i, y) in [0.2, 0.2, 0.2, 0.55, 0.55, 0.9].into_iter().enumerate() {
        let x = 24.2 + 0.3 * (i % 3) as f32 + if y > 0.5 { 0.15 } else { 0.0 };
        b.rod(v(x, y, 0.1), v(x, y, 3.9), 0.17, Look::OakDark);
    }
}

/// The street: houses opposite, the turnip cart.
fn street(b: &mut Builder) {
    let mut x = -26.0;
    let widths = [6.5, 7.0, 6.0, 7.5, 6.5, 6.0, 6.5, 6.0];
    for (i, w) in widths.into_iter().enumerate() {
        let hi = 7.0 + 0.5 * pick(i as f32, 3.0, 4) as f32;
        let bx = aabb(v(x, 0.0, 30.0), v((x + w).min(26.0), hi, 36.0));
        building(b, &bx, 3.0, &[(true, -1.0)], i % 3 == 0);
        x += w;
    }
    for sign in [-1.0, 1.0] {
        let bx = aabb(v(sign * 26.0, 0.0, 22.0), v(sign * 32.0, 7.5, 30.0));
        building(b, &bx, 3.0, &[(false, -sign)], true);
    }
    // Mother Wrenna's turnip cart.
    let (lo, hi) = (v(-25.4, 0.0, 25.2), v(-23.7, 1.1, 27.8));
    b.blocker(lo, hi);
    b.deco(v(lo.x, 0.5, lo.z), v(hi.x, 0.62, hi.z), Look::OakDark);
    for (x0, x1) in [(lo.x, lo.x + 0.06), (hi.x - 0.06, hi.x)] {
        b.deco(v(x0, 0.62, lo.z), v(x1, 0.95, hi.z), Look::Oak);
    }
    for z in [lo.z, hi.z - 0.06] {
        b.deco(v(lo.x, 0.62, z), v(hi.x, 0.95, z + 0.06), Look::Oak);
    }
    let along_x = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    for x in [lo.x - 0.05, hi.x + 0.05] {
        b.props.push(SceneProp::Cylinder {
            center: v(x, 0.45, 26.5),
            radius: 0.45,
            height: 0.08,
            rotation: along_x,
            look: Look::OakDark,
        });
    }
    for z in [27.9, 28.4] {
        b.beam(v(-24.9, 0.55, z), v(-24.2, 0.55, z), 0.06, Look::OakDark);
    }
    b.beam(
        v(-24.9, 0.5, 27.8),
        v(-24.9, 0.35, 29.6),
        0.07,
        Look::OakDark,
    );
    b.beam(
        v(-24.2, 0.5, 27.8),
        v(-24.2, 0.35, 29.6),
        0.07,
        Look::OakDark,
    );
    let mut z = lo.z + 0.25;
    while z < hi.z - 0.1 {
        let mut x = lo.x + 0.25;
        while x < hi.x - 0.1 {
            b.ball(
                v(x, 0.78 + 0.08 * pick(x, z, 3) as f32, z),
                0.13,
                v(1.0, 0.9, 1.0),
                Look::Turnip,
            );
            x += 0.28;
        }
        z += 0.28;
    }
}

/// Furniture of the mansion rooms that the layout leaves out.
fn rooms(b: &mut Builder) {
    // Cellar: casks along the west wall.
    b.blocker(v(-11.5, -3.0, -4.6), v(-10.3, -2.1, 2.6));
    let along_x = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    for z in [-4.0, -2.8, -1.6, -0.4, 0.8, 2.0] {
        b.props.push(SceneProp::Cylinder {
            center: v(-10.85, -2.55, z),
            radius: 0.44,
            height: 1.1,
            rotation: along_x,
            look: Look::Oak,
        });
    }
    // Dining room: chairs, sideboard and a tapestry.
    for x in [-8.5, -7.5, -6.5] {
        chair(b, v(x, 0.0, 2.55), Vec3::Z);
        chair(b, v(x, 0.0, 5.45), Vec3::NEG_Z);
    }
    wooden_crate(b, &aabb(v(-11.5, 0.0, 2.2), v(-11.0, 0.9, 5.8)));
    b.deco(v(-11.5, 1.3, 2.4), v(-11.488, 2.9, 5.6), Look::CarpetBorder);
    b.deco(v(-11.5, 1.4, 2.5), v(-11.47, 2.8, 5.5), Look::Carpet);
    // Library: a second bookcase on the north wall.
    bookcase(b, &aabb(v(-11.4, 0.0, -7.5), v(-8.4, 2.4, -7.05)));
    // Hall: banners high on the east wall.
    for z in [-2.5, 2.0] {
        b.deco(v(2.97, 3.8, z - 0.6), v(3.0, 6.4, z + 0.6), Look::Carpet);
        b.deco(
            v(2.955, 4.6, z - 0.25),
            v(2.97, 5.6, z + 0.25),
            Look::CarpetBorder,
        );
        b.rod(
            v(2.9, 6.45, z - 0.75),
            v(2.9, 6.45, z + 0.75),
            0.03,
            Look::Brass,
        );
    }
    // Steward's room: ledger shelves, a chest, a chair.
    bookcase(b, &aabb(v(11.0, 0.0, -7.0), v(11.5, 2.0, -1.2)));
    chest(b, &aabb(v(4.0, 0.0, -7.4), v(5.0, 0.6, -6.8)));
    chair(b, v(9.0, 0.0, -3.65), Vec3::NEG_Z);
    // Kitchen: a shelf of pots and herbs drying over the table.
    b.blocker(v(11.1, 0.0, 4.6), v(11.5, 1.9, 6.4));
    for y in [0.0, 0.6, 1.2, 1.85] {
        b.deco(v(11.1, y, 4.6), v(11.5, y + 0.05, 6.4), Look::OakDark);
    }
    for (i, y) in [0.05, 0.65, 1.25].into_iter().enumerate() {
        let mut z = 4.85;
        while z < 6.3 {
            let look = if (i + (z * 2.0) as usize).is_multiple_of(2) {
                Look::Iron
            } else {
                Look::Terracotta
            };
            b.ball(v(11.3, y + 0.15, z), 0.15, v(1.0, 0.9, 1.0), look);
            z += 0.42;
        }
    }
    for x in [6.4, 7.2, 8.0, 8.8] {
        b.rod(v(x, 3.0, 3.75), v(x, 2.6, 3.75), 0.008, Look::Canvas);
        b.ball(v(x, 2.5, 3.75), 0.12, v(0.8, 1.4, 0.8), Look::Foliage);
    }
    // Bedroom: chest, wardrobe.
    chest(b, &aabb(v(-9.6, 3.5, -2.95), v(-8.4, 4.05, -2.5)));
    b.solid(v(-6.2, 3.5, -7.5), v(-4.8, 5.6, -6.9), Look::OakDark);
    b.deco(v(-5.52, 3.6, -6.9), v(-5.48, 5.5, -6.88), Look::Timber);
    // Guest room: a bed and a chest.
    bed(b, &aabb(v(-11.4, 3.5, 5.4), v(-9.6, 4.05, 7.4)), false);
    chest(b, &aabb(v(-9.4, 3.5, 6.9), v(-8.4, 4.0, 7.4)));
    // Study: a chair, a chest and a globe.
    chair(b, v(7.0, 3.5, -2.65), Vec3::NEG_Z);
    chest(b, &aabb(v(9.6, 3.5, -7.4), v(10.8, 4.05, -6.9)));
    b.post(v(4.6, 3.5, -1.0), 0.03, 0.9, Look::OakDark);
    b.ball(v(4.6, 4.55, -1.0), 0.25, Vec3::ONE, Look::BookBrown);
    // Maids' room: two cots and a chest.
    bed(b, &aabb(v(10.2, 3.5, 1.0), v(11.4, 4.0, 2.8)), true);
    bed(b, &aabb(v(10.2, 3.5, 5.4), v(11.4, 4.0, 7.2)), false);
    chest(b, &aabb(v(7.0, 3.5, 7.0), v(8.0, 4.0, 7.45)));
}

/// Quay, water, neighbours and the warehouse's clutter.
fn warehouse(b: &mut Builder) {
    // Harbour water, the quay wall and its kerb.
    b.deco(v(-80.0, -1.4, 22.0), v(80.0, -1.0, 90.0), Look::Water);
    b.deco(v(-20.0, -1.4, 22.0), v(20.0, 0.0, 22.08), Look::Stone);
    b.solid(v(-17.0, 0.0, 21.75), v(20.0, 0.16, 22.08), Look::StoneTrim);
    b.blocker(v(-20.0, -1.0, 22.08), v(20.0, 3.0, 22.4));
    // Steps down to the boat and the boat itself.
    for i in 0..4 {
        let y = -0.25 * (i + 1) as f32;
        let z = 22.08 + 0.3 * i as f32;
        b.deco(v(-20.0, y - 0.1, z), v(-17.0, y, z + 0.3), Look::StoneTrim);
    }
    b.deco(v(-19.6, -1.05, 23.5), v(-17.4, -0.75, 27.0), Look::Oak);
    b.deco(v(-19.7, -0.75, 23.4), v(-17.3, -0.55, 27.1), Look::OakDark);
    b.deco(v(-19.6, -0.66, 23.5), v(-17.4, -0.62, 27.0), Look::Water);
    b.beam(v(-19.5, -0.6, 25.0), v(-17.5, -0.6, 25.0), 0.1, Look::Oak);
    // Bollards.
    for x in [-12.0, -4.0, 6.0, 14.0] {
        b.blocker(v(x - 0.2, 0.0, 21.2), v(x + 0.2, 0.75, 21.6));
        b.post(v(x, 0.0, 21.4), 0.18, 0.7, Look::Iron);
        b.ball(v(x, 0.72, 21.4), 0.2, v(1.0, 0.5, 1.0), Look::Iron);
    }
    // Cargo on the quay.
    crate_stack(b, &aabb(v(-9.5, 0.0, 8.2), v(-6.5, 1.2, 9.4)));
    for x in [5.0, 5.8] {
        b.blocker(v(x - 0.35, 0.0, 8.25), v(x + 0.35, 0.9, 8.95));
        barrel(b, v(x, 0.0, 8.6), 0.34, 0.9);
    }
    // Neighbours: closing the level on the north, west and east.
    building(
        b,
        &aabb(v(-21.0, 0.0, -17.0), v(21.0, 9.0, -14.5)),
        3.0,
        &[(true, 1.0)],
        true,
    );
    b.solid(v(-12.0, 0.0, -14.5), v(12.0, 5.5, -12.0), Look::Stone);
    building(
        b,
        &aabb(v(-23.0, 0.0, -14.5), v(-20.0, 8.0, 22.0)),
        3.0,
        &[(false, 1.0)],
        false,
    );
    building(
        b,
        &aabb(v(20.0, 0.0, 8.0), v(23.0, 8.0, 22.0)),
        3.0,
        &[(false, -1.0)],
        true,
    );
    // Hall: crates, sacks and barrels along the walls.
    crate_stack(b, &aabb(v(9.5, 0.0, -10.5), v(11.4, 2.0, -7.5)));
    crate_stack(b, &aabb(v(10.0, 0.0, -2.5), v(11.4, 1.5, 0.0)));
    crate_stack(b, &aabb(v(-8.5, 0.0, -11.4), v(-5.5, 1.8, -10.2)));
    b.blocker(v(-4.0, 0.0, -11.4), v(-1.5, 0.9, -10.5));
    for (i, x) in [-3.7, -3.1, -2.5, -1.9].into_iter().enumerate() {
        b.ball(v(x, 0.3, -11.0), 0.35, v(0.9, 0.85, 1.2), Look::Canvas);
        if i % 2 == 0 {
            b.ball(v(x + 0.3, 0.75, -11.0), 0.3, v(0.9, 0.8, 1.2), Look::Canvas);
        }
    }
    for (x, z) in [(8.6, 5.8), (9.4, 6.5)] {
        b.blocker(v(x - 0.35, 0.0, z - 0.35), v(x + 0.35, 1.0, z + 0.35));
        barrel(b, v(x, 0.0, z), 0.34, 1.0);
    }
    // Loft: sacks of grain.
    b.blocker(v(-11.4, 4.0, -11.4), v(-9.2, 4.7, -10.4));
    for x in [-11.0, -10.3, -9.6] {
        b.ball(v(x, 4.35, -10.9), 0.38, v(0.9, 0.9, 1.3), Look::Canvas);
    }
    // Office rug.
    b.deco(v(6.0, 4.0, -10.6), v(10.6, 4.012, -6.4), Look::CarpetBorder);
    b.deco(v(6.15, 4.0, -10.45), v(10.45, 4.016, -6.55), Look::Carpet);
    // Hoist over the loading door, and the loading hatch above it.
    b.beam(v(0.0, 6.9, 7.6), v(0.0, 6.9, 9.6), 0.25, Look::Timber);
    b.ball(v(0.0, 6.65, 9.3), 0.16, v(0.6, 1.0, 1.0), Look::Iron);
    b.rod(v(0.0, 6.6, 9.3), v(0.0, 4.2, 9.3), 0.02, Look::Canvas);
    b.post(v(0.0, 4.0, 9.3), 0.06, 0.2, Look::Iron);
    let south = Face {
        along_x: true,
        plane: 8.0,
        sign: 1.0,
        l0: -12.0,
        l1: 12.0,
    };
    shutters(b, &south, 0.0, [4.4, 6.3], 1.8);
    // Roof: a chimney stack.
    b.deco(v(-6.4, 8.0, 1.6), v(-5.6, 9.3, 2.4), Look::Stone);
    b.deco(v(-6.5, 9.3, 1.5), v(-5.5, 9.45, 2.5), Look::StoneTrim);
    // Alley: a couple of barrels at the dead end.
    for (x, z) in [(-19.4, -13.4), (-18.6, -13.4)] {
        b.blocker(v(x - 0.35, 0.0, z - 0.35), v(x + 0.35, 0.95, z + 0.35));
        barrel(b, v(x, 0.0, z), 0.34, 0.95);
    }
}
