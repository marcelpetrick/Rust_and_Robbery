// SPDX-License-Identifier: GPL-3.0-or-later
//! Turns an engine-free `rr_core` [`Layout`] into a [`MissionScene`].
//!
//! The rules follow `rr_core::campaign::layout`:
//! - floor slabs are walkable on top; stairs and hatches cut holes in the
//!   slabs whose top equals their own top;
//! - doors and windows cut openings in the walls they overlap;
//! - stairs become steps the player's step-up climbs without jumping
//!   (about [`STEP_RISE`], or a little over the foot's radius on steep
//!   stairs; see [`step_count`]), and open sides get a banister that holds
//!   the player wherever a fall of more than a metre lies beside a step;
//! - trees and climbables get ladder volumes, so the player can climb them.
//!
//! On top of that the converter adds what makes the boxes look like a
//! place: trims, facades, door leaves, railings at drops, light fittings
//! and small shelves under items that would otherwise float. The
//! mission-specific furniture and scenery come from [`super::dress`].

use super::dress::{self, Theme, WallStyle};
use super::look::Look;
use super::roof;
use super::scene::{
    Builder, EPS, MissionScene, SceneDoor, SceneLeaf, SceneLight, SceneWindow, aabb, overlaps,
    overlaps_xz, subtract_all, touches_xz, v,
};
use super::wear::{self, Weathering};
use crate::collision::Aabb;
use crate::level::blueprint::{LevelLayout, LightKind, Stuff, SurfaceKind};
use crate::mist::MistPatch;
use crate::models::PropKind;
use crate::models::furniture::seed_at;
use crate::models::props::{TORCH_FLAME_DROP, TORCH_HANDLE_DROP};
use crate::player::motor::MoveParams;
use bevy::math::{Quat, Vec3};
use rr_core::campaign::layout::{DoorAccess, Layout, Link, Piece, PieceKind, Surface};
use rr_core::light::LightKind as CoreLight;
use rr_core::math::V3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Rise of a stair step where the treads are deep enough for it.
///
/// The player's step-up reaches 0.35 m, but its round foot (radius 0.3 m)
/// meets a riser of 0.25 m almost level with its centre. Climbing such a
/// riser throws the body up into a small hop, and a hop that ends against
/// the next riser leaves it hanging on that edge, never grounded again.
/// With risers of about 0.2 m the body lands on the tread before the next
/// riser, as long as the tread leaves the foot room to stand; see
/// [`step_count`].
pub const STEP_RISE: f32 = 0.2;

/// How much taller than the foot's radius the risers of a steep stair are.
const TALL_MARGIN: f32 = 0.01;

/// Number of steps of a stair that climbs `rise` over `run`.
///
/// The foot stands flat on a tread only where the next riser's edge is out
/// of its reach, which needs a tread longer than `sqrt(2 r h - h²)` for a
/// riser `h` below the radius `r`. Steep stairs, whose treads are too
/// short for that, get risers a little taller than the radius instead: the
/// body then meets them with its straight side and steps up cleanly.
pub fn step_count(rise: f32, run: f32) -> usize {
    let radius = MoveParams::default().radius;
    let low = (rise / STEP_RISE).ceil().max(1.0);
    let (step, tread) = (rise / low, run / low);
    let n = if tread * tread > step * (2.0 * radius - step) {
        low
    } else {
        (rise / (radius + TALL_MARGIN)).floor().max(1.0)
    };
    n as usize
}

/// Height of railings along drops.
pub const RAIL_HEIGHT: f32 = 1.0;

/// Converts a core vector.
pub fn to_vec(p: V3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

/// The bounds of a piece.
pub fn piece_box(p: &Piece) -> Aabb {
    Aabb {
        min: to_vec(p.min),
        max: to_vec(p.max),
    }
}

/// The footstep surface of a floor material.
pub fn surface_kind(surface: Surface) -> SurfaceKind {
    match surface {
        Surface::Earth => SurfaceKind::Earth,
        Surface::Grass => SurfaceKind::Grass,
        Surface::Cobble => SurfaceKind::Cobble,
        Surface::Wood => SurfaceKind::Wood,
        Surface::Stone | Surface::Lead => SurfaceKind::Stone,
        Surface::Carpet => SurfaceKind::Carpet,
    }
}

/// The light kind used for rendering, or `None` for the moon (the sky
/// already has moonlight).
pub fn light_kind(kind: CoreLight) -> Option<LightKind> {
    match kind {
        CoreLight::Candle => Some(LightKind::Candle),
        CoreLight::Torch => Some(LightKind::Torch),
        CoreLight::Brazier => Some(LightKind::Brazier),
        CoreLight::Moon => None,
    }
}

/// One face of a wall-like box: a vertical plane with an outward side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// The face runs along X (its normal is ±Z).
    pub along_x: bool,
    /// Position of the plane on the normal axis.
    pub plane: f32,
    /// `1.0` when the face looks towards +normal axis, else `-1.0`.
    pub sign: f32,
    /// Start of the face along its length.
    pub l0: f32,
    /// End of the face along its length.
    pub l1: f32,
}

impl Face {
    /// The face of `part` on the `sign` side.
    pub fn of(part: &Aabb, along_x: bool, sign: f32) -> Self {
        let (lo, hi, l0, l1) = if along_x {
            (part.min.z, part.max.z, part.min.x, part.max.x)
        } else {
            (part.min.x, part.max.x, part.min.z, part.max.z)
        };
        Self {
            along_x,
            plane: if sign > 0.0 { hi } else { lo },
            sign,
            l0,
            l1,
        }
    }

    /// A point `out` metres in front of the face.
    pub fn at(&self, l: f32, y: f32, out: f32) -> Vec3 {
        let n = self.plane + self.sign * out;
        if self.along_x { v(l, y, n) } else { v(n, y, l) }
    }

    /// The outward normal.
    pub fn normal(&self) -> Vec3 {
        if self.along_x {
            v(0.0, 0.0, self.sign)
        } else {
            v(self.sign, 0.0, 0.0)
        }
    }

    /// A decorative box on the face.
    pub fn slab(&self, b: &mut Builder, l: [f32; 2], y: [f32; 2], out: [f32; 2], look: Look) {
        b.deco(
            self.at(l[0], y[0], out[0]),
            self.at(l[1], y[1], out[1]),
            look,
        );
    }
}

/// Splits `[l0, l1]` into cells of about `cell` metres and returns the
/// merged ranges whose cell centre passes `keep`.
pub fn runs(l0: f32, l1: f32, cell: f32, keep: impl Fn(f32) -> bool) -> Vec<(f32, f32)> {
    let n = ((l1 - l0) / cell).ceil().max(1.0) as usize;
    let step = (l1 - l0) / n as f32;
    let mut out: Vec<(f32, f32)> = Vec::new();
    for i in 0..n {
        let a = l0 + step * i as f32;
        if !keep(a + step * 0.5) {
            continue;
        }
        match out.last_mut() {
            Some(last) if (last.1 - a).abs() < EPS => last.1 = a + step,
            _ => out.push((a, a + step)),
        }
    }
    out
}

/// Highest top among `boxes` under `p` (footprint holds `p`) that lies at
/// most `EPS` above `p.y`.
pub fn top_below(boxes: &[Aabb], p: Vec3) -> Option<f32> {
    boxes
        .iter()
        .filter(|b| b.contains_xz(p) && b.max.y <= p.y + EPS)
        .map(|b| b.max.y)
        .reduce(f32::max)
}

/// The box nearest to `p` sideways (within `reach`) whose height range
/// holds `p.y`, with the closest point on it and the direction from it
/// towards `p`.
pub fn nearest_side(boxes: &[Aabb], p: Vec3, reach: f32) -> Option<(Vec3, Vec3)> {
    nearest_box(boxes, p, reach).map(|(_, c, n)| (c, n))
}

/// As [`nearest_side`], with the box itself.
fn nearest_box(boxes: &[Aabb], p: Vec3, reach: f32) -> Option<(&Aabb, Vec3, Vec3)> {
    boxes
        .iter()
        .filter(|b| b.min.y < p.y && p.y < b.max.y)
        .filter_map(|b| {
            let c = v(
                p.x.clamp(b.min.x, b.max.x),
                p.y,
                p.z.clamp(b.min.z, b.max.z),
            );
            let d = p - c;
            let dist = d.length();
            (dist > EPS && dist <= reach).then_some((dist, b, c, d))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, b, c, d)| {
            let n = if d.x.abs() >= d.z.abs() {
                v(d.x.signum(), 0.0, 0.0)
            } else {
                v(0.0, 0.0, d.z.signum())
            };
            (b, c, n)
        })
}

/// The link with this id.
pub fn link<'a>(layout: &'a Layout, id: &str) -> Option<&'a Link> {
    layout.links.iter().find(|l| l.id == id)
}

/// The lower and the higher end of a link.
pub fn ends(l: &Link) -> (Vec3, Vec3) {
    let (a, b) = (to_vec(l.from), to_vec(l.to));
    if a.y <= b.y { (a, b) } else { (b, a) }
}

/// A coal chute: a shaft under a hatch that opens sideways into a cellar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chute {
    /// Air inside the shaft.
    pub interior: Aabb,
    /// The hole through the wall at the bottom.
    pub tunnel: Aabb,
    /// Side of the interior that opens into the tunnel: axis X?
    pub along_x: bool,
    /// Direction towards the tunnel on that axis.
    pub sign: f32,
}

/// Facts about a layout that several passes need.
#[derive(Debug)]
pub struct Ctx<'a> {
    /// The layout.
    pub layout: &'a Layout,
    /// Floor pieces with their surface.
    pub floors: Vec<(&'a Piece, Surface)>,
    /// Walls.
    pub walls: Vec<&'a Piece>,
    /// Stairs and hatches.
    pub holes: Vec<&'a Piece>,
    /// Door and window openings, plus chute tunnels.
    pub openings: Vec<Aabb>,
    /// Coal chutes by hatch id.
    pub chutes: Vec<(&'static str, Chute)>,
}

impl<'a> Ctx<'a> {
    /// Collects the facts.
    pub fn new(layout: &'a Layout) -> Self {
        let floors = layout
            .pieces
            .iter()
            .filter_map(|p| match p.kind {
                PieceKind::Floor(s) => Some((p, s)),
                _ => None,
            })
            .collect();
        let walls: Vec<&Piece> = layout
            .pieces
            .iter()
            .filter(|p| p.kind == PieceKind::Wall)
            .collect();
        let holes = layout
            .pieces
            .iter()
            .filter(|p| matches!(p.kind, PieceKind::Stair | PieceKind::Hatch))
            .collect();
        let mut ctx = Self {
            layout,
            floors,
            walls,
            holes,
            openings: layout
                .pieces
                .iter()
                .filter(|p| matches!(p.kind, PieceKind::Door(_) | PieceKind::Window))
                .map(piece_box)
                .collect(),
            chutes: Vec::new(),
        };
        let chutes: Vec<_> = layout
            .pieces
            .iter()
            .filter(|p| p.kind == PieceKind::Hatch)
            .filter_map(|p| ctx.chute(p).map(|c| (p.id, c)))
            .collect();
        ctx.openings.extend(chutes.iter().map(|(_, c)| c.tunnel));
        ctx.chutes = chutes;
        ctx
    }

    /// True when a floor lies under the middle of `hole`, below its top.
    fn floor_under(&self, hole: &Aabb) -> bool {
        let c = hole.center();
        self.floors.iter().any(|(f, _)| {
            let fb = piece_box(f);
            fb.max.y < hole.max.y - 1.0 && fb.contains_xz(c)
        })
    }

    /// The chute under a hatch, if its link drops into a wall-side space
    /// with no floor under the hole.
    fn chute(&self, hatch: &Piece) -> Option<Chute> {
        let hole = piece_box(hatch);
        let l = link(self.layout, hatch.id)?;
        if self.floor_under(&hole) {
            return None;
        }
        let (low, _) = ends(l);
        let c = hole.center();
        let along_x = (low.x - c.x).abs() > (low.z - c.z).abs();
        let sign = if along_x { low.x - c.x } else { low.z - c.z }.signum();
        let tunnel_y = (low.y, low.y + 2.0);
        // The nearest wall between the hole and the low end.
        let wall = self
            .walls
            .iter()
            .map(|w| piece_box(w))
            .filter(|w| w.min.y <= tunnel_y.0 && w.max.y >= tunnel_y.1)
            .filter(|w| {
                if along_x {
                    w.min.z <= hole.min.z && w.max.z >= hole.max.z
                } else {
                    w.min.x <= hole.min.x && w.max.x >= hole.max.x
                }
            })
            .filter_map(|w| {
                let (near, far) = axis_range(&w, along_x, sign);
                let gap = (near - edge(&hole, along_x, sign)) * sign;
                (gap >= -EPS).then_some((gap, near, far))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let (_, near, far) = wall;
        let floor_bottom = self
            .floors
            .iter()
            .map(|(f, _)| piece_box(f))
            .filter(|f| touches_xz(f, &hole) && (f.max.y - hole.max.y).abs() < EPS)
            .map(|f| f.min.y)
            .fold(hole.min.y, f32::min);
        let back = edge(&hole, along_x, -sign);
        let (i0, i1) = (back.min(near), back.max(near));
        let (t0, t1) = (near.min(far), near.max(far));
        let (interior, tunnel) = if along_x {
            (
                aabb(v(i0, low.y, hole.min.z), v(i1, floor_bottom, hole.max.z)),
                aabb(v(t0, tunnel_y.0, hole.min.z), v(t1, tunnel_y.1, hole.max.z)),
            )
        } else {
            (
                aabb(v(hole.min.x, low.y, i0), v(hole.max.x, floor_bottom, i1)),
                aabb(v(hole.min.x, tunnel_y.0, t0), v(hole.max.x, tunnel_y.1, t1)),
            )
        };
        Some(Chute {
            interior,
            tunnel,
            along_x,
            sign,
        })
    }
}

/// Near and far face of `b` seen from the `-sign` side on an axis.
fn axis_range(b: &Aabb, along_x: bool, sign: f32) -> (f32, f32) {
    let (lo, hi) = if along_x {
        (b.min.x, b.max.x)
    } else {
        (b.min.z, b.max.z)
    };
    if sign > 0.0 { (lo, hi) } else { (hi, lo) }
}

/// The face of `b` towards `sign` on an axis.
fn edge(b: &Aabb, along_x: bool, sign: f32) -> f32 {
    axis_range(b, along_x, -sign).0
}

/// Builds the whole scene for a layout.
pub fn build_scene(theme: Theme, layout: &Layout) -> MissionScene {
    let ctx = Ctx::new(layout);
    let mut b = Builder::default();
    let parts = floors(&mut b, theme, &ctx);
    walls(&mut b, theme, &ctx);
    stairs(&mut b, theme, &ctx);
    hatches(&mut b, &ctx);
    for p in layout.pieces.iter().filter(|p| p.kind == PieceKind::Solid) {
        dress::solid(&mut b, theme, p);
    }
    trees(&mut b, &ctx);
    climbables(&mut b, &ctx);
    dress::extras(&mut b, theme, &ctx);
    doors(&mut b, theme, &ctx);
    windows(&mut b, theme, &ctx);
    railings(&mut b, &ctx, &parts);
    lights(&mut b, layout);
    item_supports(&mut b, layout);
    boundary(&mut b, layout);
    let extraction = aabb(to_vec(layout.extraction.min), to_vec(layout.extraction.max));
    let level = LevelLayout {
        name: layout.name.to_string(),
        spawn: to_vec(layout.spawn),
        spawn_yaw: layout.spawn_yaw,
        patrol: Vec::new(),
        gate_patrol: Vec::new(),
        targets: Vec::new(),
        dummy: Vec3::ZERO,
        // Every item can be taken: targets, loot, documents and keys.
        spots: layout
            .items
            .iter()
            .map(|i| (i.id.to_string(), to_vec(i.pos)))
            .collect(),
        exit: extraction,
        interior: aabb(to_vec(layout.bounds.min), to_vec(layout.bounds.max)),
        mist: mission_mist(layout),
    };
    let mut scene = MissionScene {
        boxes: b.boxes,
        props: b.props,
        lights: b.lights,
        ladders: b.ladders,
        zones: b.zones,
        doors: b.doors,
        windows: b.windows,
        items: layout.items.clone(),
        guards: layout.guards.clone(),
        animals: layout.animals.clone(),
        extraction,
        layout: level,
        wear: Weathering::default(),
        seams: Vec::new(),
    };
    let (worn, seams) = {
        let site = wear::Site::of(&scene);
        let items: Vec<Vec3> = scene.items.iter().map(|i| to_vec(i.pos)).collect();
        (
            wear::plan(&site, wear::seed_of(&scene.layout.name)),
            roof::plan(&scene.boxes, &site.covers, &items),
        )
    };
    scene.wear = worn;
    scene.seams = seams;
    scene
}

/// Ground mist of the missions: the floor it lies on, then the middle
/// (x, z), radius, height and density of the patch.
const MISSION_MIST: [(&str, f32, f32, f32, f32, f32); 9] = [
    // The mansion's garden and lawn: one patch in the torchlight by the
    // garden doors, the rest in the dark corners.
    ("garden", -3.0, -11.5, 2.8, 1.0, 0.5),
    ("garden", -19.0, -19.5, 3.2, 1.1, 0.5),
    ("garden", 17.0, -19.0, 3.0, 0.9, 0.45),
    ("west_lawn", -19.0, 3.0, 3.0, 1.0, 0.45),
    // The warehouse's quay along the water and the alley behind it.
    ("quay", -6.0, 19.5, 3.0, 1.0, 0.55),
    ("quay", 4.0, 20.0, 3.2, 1.1, 0.5),
    ("quay", -14.5, 19.5, 2.6, 0.9, 0.45),
    ("alley", -16.0, -6.0, 2.4, 0.9, 0.45),
    ("alley", -15.5, 4.5, 2.2, 0.8, 0.4),
];

/// The mist patches whose floor the layout has, on top of that floor.
pub fn mission_mist(layout: &Layout) -> Vec<MistPatch> {
    MISSION_MIST
        .iter()
        .filter_map(|&(floor, x, z, radius, height, density)| {
            let piece = layout
                .pieces
                .iter()
                .find(|p| p.id == floor && matches!(p.kind, PieceKind::Floor(_)))?;
            Some(MistPatch {
                center: v(x, piece.max.y, z),
                radius,
                height,
                density,
            })
        })
        .collect()
}

/// Floor slabs with their holes, zones and rugs. Returns the slab parts.
fn floors(b: &mut Builder, theme: Theme, ctx: &Ctx) -> Vec<(Aabb, Surface)> {
    let mut parts = Vec::new();
    for (p, surface) in &ctx.floors {
        let bx = piece_box(p);
        let top = bx.max.y;
        let cuts: Vec<Aabb> = ctx
            .holes
            .iter()
            .map(|h| piece_box(h))
            .filter(|h| (h.max.y - top).abs() < EPS && overlaps_xz(h, &bx))
            .map(|h| {
                aabb(
                    v(h.min.x, bx.min.y - 1.0, h.min.z),
                    v(h.max.x, top + 1.0, h.max.z),
                )
            })
            .collect();
        for part in subtract_all(bx, &cuts) {
            b.solid(part.min, part.max, theme.floor_look(*surface));
            parts.push((part, *surface));
        }
        b.zone(
            surface_kind(*surface),
            v(bx.min.x, top - 0.15, bx.min.z),
            v(bx.max.x, top + 0.45, bx.max.z),
        );
        if *surface == Surface::Carpet {
            rug(b, &bx);
        }
    }
    parts
}

/// A bordered rug on a carpeted room, clear of the walls.
fn rug(b: &mut Builder, room: &Aabb) {
    let top = room.max.y;
    let inset = v(0.6, 0.0, 0.6);
    b.deco(
        v(room.min.x, top, room.min.z) + inset,
        v(room.max.x, top + 0.012, room.max.z) - inset,
        Look::CarpetBorder,
    );
    let inner = inset + v(0.14, 0.0, 0.14);
    b.deco(
        v(room.min.x, top, room.min.z) + inner,
        v(room.max.x, top + 0.016, room.max.z) - inner,
        Look::Carpet,
    );
}

/// Walls, cut by openings, styled by the theme.
fn walls(b: &mut Builder, theme: Theme, ctx: &Ctx) {
    for w in &ctx.walls {
        let mut bx = piece_box(w);
        // Reach down through the floor slabs the wall stands beside, so no
        // slot shows under it.
        for (f, _) in &ctx.floors {
            let fb = piece_box(f);
            if (fb.max.y - bx.min.y).abs() < EPS && touches_xz(&fb, &bx) {
                bx.min.y = bx.min.y.min(fb.min.y);
            }
        }
        let along_x = (bx.max.x - bx.min.x) >= (bx.max.z - bx.min.z);
        let style = theme.wall_style(w.id);
        for part in subtract_all(bx, &ctx.openings) {
            wall_part(b, theme, ctx, style, &part, along_x, w.max.y);
        }
    }
}

/// One uncut piece of a wall.
fn wall_part(
    b: &mut Builder,
    theme: Theme,
    ctx: &Ctx,
    style: WallStyle,
    part: &Aabb,
    along_x: bool,
    wall_top: f32,
) {
    let tall = part.max.y - part.min.y > 1.0;
    // Trims of walls along X sit a little higher than those along Z, so
    // crossing trims never share a face.
    let lift = if along_x { 0.0 } else { 0.012 };
    match style {
        WallStyle::Perimeter => {
            b.solid(part.min, part.max, Look::Stone);
            for sign in [-1.0, 1.0] {
                let face = Face::of(part, along_x, sign);
                if tall {
                    face.slab(
                        b,
                        [face.l0, face.l1],
                        [part.min.y, part.min.y + 0.6 + lift],
                        [-0.01, 0.07],
                        Look::StoneTrim,
                    );
                }
            }
            if (part.max.y - wall_top).abs() < EPS {
                let grow = if along_x {
                    v(0.0, 0.0, 0.08)
                } else {
                    v(0.08, 0.0, 0.0)
                };
                b.deco(
                    v(part.min.x, wall_top - 0.14, part.min.z) - grow,
                    v(part.max.x, wall_top + 0.06 + lift, part.max.z) + grow,
                    Look::StoneTrim,
                );
            }
        }
        WallStyle::Shell {
            split,
            facade,
            building,
        } => {
            if part.min.y < split - EPS {
                b.solid(
                    part.min,
                    v(part.max.x, part.max.y.min(split), part.max.z),
                    Look::Stone,
                );
            }
            if part.max.y > split + EPS {
                b.solid(
                    v(part.min.x, part.min.y.max(split), part.min.z),
                    part.max,
                    facade.look(),
                );
            }
            let c = building.center();
            let outward = if along_x {
                part.center().z - c.z
            } else {
                part.center().x - c.x
            }
            .signum();
            let out = Face::of(part, along_x, outward);
            dress::facade(b, facade, &out, part, split, wall_top);
            if facade.panelled() {
                wainscot(b, ctx, theme, &Face::of(part, along_x, -outward), part);
            }
        }
        WallStyle::Inner => {
            b.solid(part.min, part.max, Look::Plaster);
            for sign in [-1.0, 1.0] {
                wainscot(b, ctx, theme, &Face::of(part, along_x, sign), part);
            }
        }
        WallStyle::Clad => b.solid(part.min, part.max, Look::OakDark),
    }
}

/// Oak panelling on the lower metre of a wall face, wherever a floor of
/// the theme's storeys lies in front of it.
fn wainscot(b: &mut Builder, ctx: &Ctx, theme: Theme, face: &Face, part: &Aabb) {
    for &base in theme.storeys() {
        if part.min.y > base + EPS || part.max.y < base + RAIL_HEIGHT {
            continue;
        }
        let has_floor = |l: f32| {
            let probe = face.at(l, base, 0.3);
            ctx.floors.iter().any(|(f, _)| {
                let fb = piece_box(f);
                (fb.max.y - base).abs() < EPS && fb.contains_xz(probe)
            })
        };
        for (a, c) in runs(face.l0, face.l1, 0.5, has_floor) {
            face.slab(
                b,
                [a, c],
                [base, base + 0.95],
                [-0.01, 0.025],
                Look::OakDark,
            );
            face.slab(
                b,
                [a, c],
                [base + 0.95, base + 1.02],
                [-0.01, 0.045],
                Look::Timber,
            );
        }
    }
}

/// Which way a stair climbs: along X? and the sign of the climb.
pub fn stair_direction(link: Option<&Link>) -> (bool, f32) {
    match link {
        Some(l) => {
            let (lo, hi) = ends(l);
            let d = hi - lo;
            if d.x.abs() > d.z.abs() {
                (true, d.x.signum())
            } else {
                (false, d.z.signum())
            }
        }
        None => (false, -1.0),
    }
}

/// Steps, zones and banisters.
fn stairs(b: &mut Builder, theme: Theme, ctx: &Ctx) {
    let walls: Vec<Aabb> = ctx.walls.iter().map(|w| piece_box(w)).collect();
    let colliders = b.colliders();
    let body = MoveParams::default();
    for s in ctx
        .layout
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Stair)
    {
        let bx = piece_box(s);
        let (along_x, sign) = stair_direction(link(ctx.layout, s.id));
        let rise = bx.max.y - bx.min.y;
        let (l0, l1, c0, c1) = if along_x {
            (bx.min.x, bx.max.x, bx.min.z, bx.max.z)
        } else {
            (bx.min.z, bx.max.z, bx.min.x, bx.max.x)
        };
        let n = step_count(rise, l1 - l0);
        let tread = (l1 - l0) / n as f32;
        // Position along the run of the low edge of step `i`.
        let at = |i: f32| {
            if sign > 0.0 {
                l0 + tread * i
            } else {
                l1 - tread * i
            }
        };
        let point = |l: f32, y: f32, c: f32| if along_x { v(l, y, c) } else { v(c, y, l) };
        let look = theme.stair_look(s.id);
        for i in 0..n {
            let top = bx.min.y + rise * (i + 1) as f32 / n as f32;
            let (a, c) = (at(i as f32), at((i + 1) as f32));
            b.solid(point(a, bx.min.y, c0), point(c, top, c1), look);
            // A darker nosing on the front edge of each tread.
            let nose = a + (c - a).signum() * 0.05;
            b.deco(
                point(a - (c - a).signum() * 0.02, top - 0.05, c0 + 0.02),
                point(nose, top + 0.008, c1 - 0.02),
                Look::Timber,
            );
        }
        b.zone(
            surface_kind(theme.stair_surface(s.id)),
            bx.min - v(0.0, 0.15, 0.0),
            bx.max + v(0.0, 0.45, 0.0),
        );
        // Banisters on sides that no wall closes.
        for (side, into) in [(c0, 1.0), (c1, -1.0)] {
            let inward = 0.06 * into;
            let high_probe = point(f32::midpoint(l0, l1), bx.max.y - 0.1, side - inward);
            let low_probe = point(f32::midpoint(l0, l1), bx.min.y + 0.5, side - inward);
            let walled = walls
                .iter()
                .any(|w| w.contains(high_probe) || w.contains(low_probe));
            if walled {
                continue;
            }
            let rail_c = side + inward;
            let low = point(at(0.0), bx.min.y + rise / n as f32 + 0.9, rail_c);
            let high = point(at(n as f32), bx.max.y + 0.9, rail_c);
            b.beam(low, high, 0.07, Look::Timber);
            for i in (0..n).step_by(2) {
                let mid = at(i as f32 + 0.5);
                let step_top = bx.min.y + rise * (i + 1) as f32 / n as f32;
                let rail_y = low.y + (high.y - low.y) * ((i as f32 + 0.5) / n as f32);
                b.deco(
                    point(mid - 0.025, step_top, rail_c - 0.025),
                    point(mid + 0.025, rail_y, rail_c + 0.025),
                    Look::OakDark,
                );
            }
            // Like a railing, the banister stops the player on every step
            // with a drop of more than a metre beside it, unless something
            // beside already stands in the body's way. A floor within a
            // step's height beside the step is no drop: it can be walked onto.
            for i in 0..n {
                let step_top = bx.min.y + rise * (i + 1) as f32 / n as f32;
                let beside = point(at(i as f32 + 0.5), step_top, side - into * 0.3);
                let held = colliders.iter().any(|c| {
                    c.contains_xz(beside)
                        && c.max.y > step_top + body.step_height
                        && c.min.y < step_top + body.stand_height
                });
                let drop = top_below(&colliders, beside + Vec3::Y * body.step_height)
                    .is_some_and(|h| step_top - h > 1.0);
                if drop && !held {
                    // Air: the rail and the posts are mostly open space,
                    // so an arrow drops onto the step.
                    b.blocker(
                        point(at(i as f32), step_top, side + into * 0.01),
                        point(
                            at((i + 1) as f32),
                            step_top + RAIL_HEIGHT,
                            side + into * 0.09,
                        ),
                        Stuff::Air,
                    );
                }
            }
        }
    }
}

/// Frames around hatches, coal chute shafts and skylight ropes.
fn hatches(b: &mut Builder, ctx: &Ctx) {
    for h in ctx
        .layout
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Hatch)
    {
        let hole = piece_box(h);
        let top = hole.max.y;
        let w = 0.12;
        for (a, c) in [
            (
                v(hole.min.x - w, top, hole.min.z - w),
                v(hole.max.x + w, top + 0.05, hole.min.z),
            ),
            (
                v(hole.min.x - w, top, hole.max.z),
                v(hole.max.x + w, top + 0.05, hole.max.z + w),
            ),
            (
                v(hole.min.x - w, top, hole.min.z),
                v(hole.min.x, top + 0.05, hole.max.z),
            ),
            (
                v(hole.max.x, top, hole.min.z),
                v(hole.max.x + w, top + 0.05, hole.max.z),
            ),
        ] {
            b.deco(a, c, Look::Timber);
        }
        if let Some((_, chute)) = ctx.chutes.iter().find(|(id, _)| *id == h.id) {
            shaft(b, chute);
        } else if let Some(l) = link(ctx.layout, h.id) {
            rope(b, &hole, l);
        }
    }
}

/// Stone walls and floor around a chute's interior, open to its tunnel.
fn shaft(b: &mut Builder, c: &Chute) {
    let i = c.interior;
    let t = 0.3;
    let (y0, y1) = (i.min.y - 0.2, i.max.y);
    b.solid(
        v(i.min.x - t, y0, i.min.z - t),
        v(i.max.x + t, i.min.y, i.max.z + t),
        Look::Stone,
    );
    let sides = [
        (
            true,
            -1.0,
            aabb(v(i.min.x - t, y0, i.min.z - t), v(i.max.x + t, y1, i.min.z)),
        ),
        (
            true,
            1.0,
            aabb(v(i.min.x - t, y0, i.max.z), v(i.max.x + t, y1, i.max.z + t)),
        ),
        (
            false,
            -1.0,
            aabb(v(i.min.x - t, y0, i.min.z), v(i.min.x, y1, i.max.z)),
        ),
        (
            false,
            1.0,
            aabb(v(i.max.x, y0, i.min.z), v(i.max.x + t, y1, i.max.z)),
        ),
    ];
    for (normal_z, sign, side) in sides {
        // The side facing the tunnel stays open.
        if normal_z != c.along_x && (sign - c.sign).abs() < EPS {
            continue;
        }
        b.solid(side.min, side.max, Look::Stone);
    }
    // A heap of coal at the bottom of the drop.
    let floor = v(i.center().x, i.min.y, i.center().z);
    b.ball(floor, 0.4, v(1.0, 0.35, 1.0), Look::Iron);
}

/// A knotted rope hanging into a hatch on the side of the link's high end.
fn rope(b: &mut Builder, hole: &Aabb, l: &Link) {
    let (low, high) = ends(l);
    let centre = hole.center();
    let to_high = high - centre;
    let along_x = to_high.x.abs() >= to_high.z.abs();
    let sign = if along_x { to_high.x } else { to_high.z }.signum();
    let (rim, mid) = if along_x {
        (if sign < 0.0 { hole.min.x } else { hole.max.x }, centre.z)
    } else {
        (if sign < 0.0 { hole.min.z } else { hole.max.z }, centre.x)
    };
    let point = |a: f32, y: f32, m: f32| if along_x { v(a, y, m) } else { v(m, y, a) };
    let top = hole.max.y;
    let bar = point(rim, top + 0.12, mid);
    b.model(
        PropKind::Rope {
            length: bar.y - (low.y + 0.3),
            seed: seed_at(bar),
        },
        bar,
        rope_yaw(along_x, sign),
    );
    b.rod(
        point(rim, top + 0.12, mid - 0.7),
        point(rim, top + 0.12, mid + 0.7),
        0.06,
        Look::Timber,
    );
    let volume = aabb(
        point(rim, low.y, mid - 0.45),
        point(rim - sign * 0.65, top + 1.0, mid + 0.45),
    );
    b.ladders.push(volume);
    // Climbing leans towards the rim; this blocker, above head height so
    // people walk under it, keeps the climber on the rope like the wall
    // behind ivy or a drainpipe.
    b.blocker(
        point(rim, low.y + 2.0, mid - 0.45),
        point(rim + sign * 0.1, hole.min.y, mid + 0.45),
        Stuff::Air,
    );
    // The glass lid, propped open on the far side.
    let far = if along_x {
        if sign < 0.0 { hole.max.x } else { hole.min.x }
    } else if sign < 0.0 {
        hole.max.z
    } else {
        hole.min.z
    };
    let tilt = if along_x {
        Quat::from_rotation_z(sign * 1.1)
    } else {
        Quat::from_rotation_x(-sign * 1.1)
    };
    let half_span = if along_x {
        hole.max.z - hole.min.z
    } else {
        hole.max.x - hole.min.x
    } * 0.5;
    let half = if along_x {
        v(0.5, 0.03, half_span)
    } else {
        v(half_span, 0.03, 0.5)
    };
    b.deco_rotated(
        point(far - sign * 0.2, top + 0.5, mid),
        half,
        tilt,
        Look::WindowDark,
    );
}

/// Tree trunks: a climbable bole, a bough to the link's high end, a crown.
fn trees(b: &mut Builder, ctx: &Ctx) {
    for t in ctx
        .layout
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Tree)
    {
        let bx = piece_box(t);
        let centre = bx.center();
        let radius = (bx.max.x - bx.min.x).min(bx.max.z - bx.min.z) * 0.5;
        let found = link(ctx.layout, t.id);
        let (fork, low, high) = match found {
            Some(found) => {
                let (lo, hi) = ends(found);
                (hi.y.min(bx.max.y), lo, hi)
            }
            None => (bx.max.y, centre - v(0.0, 0.0, radius + 0.75), centre),
        };
        b.blocker(bx.min, v(bx.max.x, fork, bx.max.z), Stuff::Wood);
        b.post(
            v(centre.x, bx.min.y, centre.z),
            radius,
            fork - bx.min.y + 0.3,
            Look::Bark,
        );
        b.ball(
            v(centre.x, bx.min.y + 0.1, centre.z),
            radius * 1.5,
            v(1.0, 0.3, 1.0),
            Look::Bark,
        );
        // Climb on the side of the low end.
        let to_low = low - centre;
        let side = if to_low.x.abs() > to_low.z.abs() {
            let x = if to_low.x < 0.0 { bx.min.x } else { bx.max.x };
            aabb(
                v(x, bx.min.y, bx.min.z),
                v(x + to_low.x.signum() * 0.65, fork + 1.0, bx.max.z),
            )
        } else {
            let z = if to_low.z < 0.0 { bx.min.z } else { bx.max.z };
            aabb(
                v(bx.min.x, bx.min.y, z),
                v(bx.max.x, fork + 1.0, z + to_low.z.signum() * 0.65),
            )
        };
        b.ladders.push(side);
        // Knots and stubs to climb by, on the climbing side.
        let mut y = bx.min.y + 0.6;
        while y < fork {
            let face = v(side.center().x, y, side.center().z);
            b.ball(face.lerp(centre, 0.55), 0.09, v(1.6, 0.7, 1.6), Look::Bark);
            y += 0.45;
        }
        bough(b, ctx, &bx, fork, high);
        crown(b, &bx, fork);
    }
}

/// A walkable bough from the trunk to the floor at the fork's height in the
/// direction of `high`.
fn bough(b: &mut Builder, ctx: &Ctx, trunk: &Aabb, fork: f32, high: Vec3) {
    let centre = trunk.center();
    let d = high - centre;
    if d.x.abs() < EPS && d.z.abs() < EPS {
        return;
    }
    let along_x = d.x.abs() > d.z.abs();
    let sign = if along_x { d.x } else { d.z }.signum();
    let start = edge(trunk, along_x, sign);
    // Reach the nearest floor at the fork's height on that side.
    let reach = ctx
        .floors
        .iter()
        .map(|(f, _)| piece_box(f))
        .filter(|f| (f.max.y - fork).abs() < EPS)
        .filter(|f| {
            if along_x {
                f.min.z <= centre.z && centre.z <= f.max.z
            } else {
                f.min.x <= centre.x && centre.x <= f.max.x
            }
        })
        .map(|f| (edge(&f, along_x, -sign) - start) * sign)
        .filter(|gap| *gap >= -EPS)
        .reduce(f32::min)
        .unwrap_or(1.5);
    let end = start + sign * reach;
    let half = 0.4;
    let (lo, hi) = if along_x {
        (
            v(start, fork - 0.3, centre.z - half),
            v(end, fork, centre.z + half),
        )
    } else {
        (
            v(centre.x - half, fork - 0.3, start),
            v(centre.x + half, fork, end),
        )
    };
    b.blocker(lo, hi, Stuff::Wood);
    let mid_low = (lo + hi) * 0.5 - v(0.0, 0.12, 0.0);
    let dir = if along_x { Vec3::X } else { Vec3::Z };
    b.rod(
        mid_low - dir * (reach * 0.5 + 0.3),
        mid_low + dir * (reach * 0.5 + 0.2),
        0.3,
        Look::Bark,
    );
}

/// Upper trunk, branches and leaves; none of it collides.
fn crown(b: &mut Builder, trunk: &Aabb, fork: f32) {
    let c = trunk.center();
    let top = trunk.max.y.max(fork + 3.0);
    let base = v(trunk.max.x - 0.15, fork, c.z - 0.2);
    let head = v(c.x + 1.2, top - 1.0, c.z - 1.6);
    b.rod(base, head, 0.32, Look::Bark);
    for (dx, dy, dz) in [
        (-2.2, -1.2, -0.8),
        (2.0, -0.6, 0.6),
        (0.4, 0.6, -2.2),
        (-1.0, 0.2, 1.6),
    ] {
        b.rod(
            head - v(0.0, 1.2, 0.0),
            head + v(dx, dy, dz),
            0.12,
            Look::Bark,
        );
    }
    for (dx, dy, dz, r) in [
        (0.0, 0.8, 0.0, 2.4),
        (-2.0, 0.0, -0.8, 1.8),
        (2.0, 0.3, 0.6, 1.9),
        (0.4, 1.4, -2.0, 1.7),
        (-0.9, 0.9, 1.7, 1.6),
        (1.2, 1.8, 1.0, 1.4),
    ] {
        b.ball(head + v(dx, dy, dz), r, v(1.0, 0.78, 1.0), Look::Foliage);
    }
}

/// Ivy and drainpipes: a collider, a ladder volume and, when the climb goes
/// over a wall top, a second volume on the far side.
fn climbables(b: &mut Builder, ctx: &Ctx) {
    for p in ctx
        .layout
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Climbable)
    {
        let bx = piece_box(p);
        let wall = ctx
            .walls
            .iter()
            .map(|w| piece_box(w))
            .find(|w| touches_xz(w, &bx) && w.max.y > bx.min.y && w.min.y < bx.max.y);
        // Climb from the side away from the wall.
        let (along_x, sign) = match wall {
            Some(w) if bx.max.x <= w.min.x + EPS || bx.min.x >= w.max.x - EPS => {
                (false, (bx.center().x - w.center().x).signum())
            }
            Some(w) => (true, (bx.center().z - w.center().z).signum()),
            None => (true, 1.0),
        };
        let top = bx.max.y + 1.0;
        let face = Face::of(&bx, along_x, sign);
        b.ladders.push(aabb(
            face.at(face.l0, bx.min.y, 0.0),
            face.at(face.l1, top, 0.65),
        ));
        let wide = (face.l1 - face.l0) >= 1.0;
        if wide {
            b.solid(bx.min, bx.max, Look::Foliage);
            let mut l = face.l0 + 0.25;
            while l < face.l1 {
                let mut y = bx.min.y + 0.4;
                while y < bx.max.y {
                    b.ball(face.at(l, y, 0.02), 0.32, v(1.0, 0.8, 0.5), Look::Foliage);
                    y += 0.7;
                }
                l += 0.55;
            }
        } else {
            b.blocker(bx.min, bx.max, Stuff::Lead);
            let pipe = face.at(f32::midpoint(face.l0, face.l1), 0.0, -0.1);
            let (px, pz) = (pipe.x, pipe.z);
            b.rod(v(px, bx.min.y, pz), v(px, bx.max.y, pz), 0.07, Look::Lead);
            b.post(v(px, bx.max.y - 0.3, pz), 0.16, 0.3, Look::Lead);
            let mut y = bx.min.y + 1.0;
            while y < bx.max.y {
                b.post(v(px, y, pz), 0.09, 0.06, Look::Iron);
                y += 1.5;
            }
        }
        // Over the wall: climb down (or up) the other side too.
        if let Some(w) = wall.filter(|w| (w.max.y - bx.max.y).abs() < EPS) {
            let far = Face::of(&w, along_x, -sign);
            let l0 = face.l0.max(far.l0);
            let l1 = face.l1.min(far.l1);
            b.ladders
                .push(aabb(far.at(l0, bx.min.y, 0.0), far.at(l1, top, 0.65)));
            if wide {
                far.slab(
                    b,
                    [l0, l1],
                    [bx.min.y + 0.8, bx.max.y],
                    [0.0, 0.12],
                    Look::Foliage,
                );
            }
        }
    }
}

/// Door leaves and frames. Unlocked doors stand open against the wall;
/// locked and barred doors are closed and block.
fn doors(b: &mut Builder, theme: Theme, ctx: &Ctx) {
    for d in &ctx.layout.pieces {
        let PieceKind::Door(access) = d.kind else {
            continue;
        };
        let o = piece_box(d);
        let along_x = (o.max.x - o.min.x) >= (o.max.z - o.min.z);
        let stone = ctx
            .walls
            .iter()
            .any(|w| overlaps(&piece_box(w), &o) && theme.wall_style(w.id) == WallStyle::Perimeter);
        let frame = if stone { Look::StoneTrim } else { Look::Timber };
        let arch = d.id.ends_with("arch");
        for sign in [-1.0, 1.0] {
            let face = Face::of(&o, along_x, sign);
            let (l0, l1) = (face.l0, face.l1);
            face.slab(
                b,
                [l0 - 0.14, l0],
                [o.min.y, o.max.y + 0.14],
                [-0.01, 0.05],
                frame,
            );
            face.slab(
                b,
                [l1, l1 + 0.14],
                [o.min.y, o.max.y + 0.14],
                [-0.01, 0.05],
                frame,
            );
            face.slab(
                b,
                [l0 - 0.14, l1 + 0.14],
                [o.max.y, o.max.y + 0.16],
                [-0.01, 0.06],
                frame,
            );
        }
        let open = access == DoorAccess::Open;
        let mut door = SceneDoor {
            id: d.id,
            access,
            open,
            opening: o,
            blocker: None,
            leaves: Vec::new(),
        };
        if arch {
            b.doors.push(door);
            continue;
        }
        let seed = seed_at(o.min);
        if open {
            door.leaves
                .push(open_leaf(&b.colliders(), &o, along_x, seed));
        } else {
            let mid = Face::of(&o, along_x, 1.0);
            let half_t = 0.05;
            let thick = (mid.plane - Face::of(&o, along_x, -1.0).plane) * 0.5;
            let (l0, l1) = (mid.l0, mid.l1);
            let a = mid.at(l0, o.min.y, -thick - half_t);
            let z = mid.at(l1, o.max.y, -thick + half_t);
            let slab = aabb(a, z);
            door.blocker = Some(slab);
            door.leaves.push(SceneLeaf {
                kind: PropKind::DoorLeaf {
                    size: v(l1 - l0, o.max.y - o.min.y, 2.0 * half_t),
                    double: l1 - l0 >= 1.9,
                    seed,
                },
                at: v(slab.center().x, o.min.y, slab.center().z),
                yaw: leaf_yaw(along_x, false),
            });
        }
        b.doors.push(door);
    }
}

/// Turn of a door leaf model (hinged on its local -X edge) whose width
/// runs along X (`along_x`) or Z; `flip` turns it round so the hinge
/// sits on the other end.
pub fn leaf_yaw(along_x: bool, flip: bool) -> f32 {
    f32::from(u8::from(!along_x)) * FRAC_PI_2 + f32::from(u8::from(flip)) * PI
}

/// Turn of a rope model (see [`crate::models::fixtures::rope`]) so it
/// hangs on the inside of a hatch rim whose outward side is `sign` along X
/// (`along_x`) or Z.
pub fn rope_yaw(along_x: bool, sign: f32) -> f32 {
    if along_x {
        FRAC_PI_2 * (1.0 - sign)
    } else {
        -sign * FRAC_PI_2
    }
}

/// Gap between a wall and an open door leaf resting flat against it.
const LEAF_OFF_WALL: f32 = 0.012;
/// Thickness of an open door leaf; its slab reaches this far beyond
/// [`LEAF_OFF_WALL`].
const OPEN_LEAF: f32 = 0.058;

/// An open leaf resting flat against the wall beside the opening, on the
/// first side where it does not run into anything, hinged at the opening.
pub fn open_leaf(colliders: &[Aabb], o: &Aabb, along_x: bool, seed: u32) -> SceneLeaf {
    let width = if along_x {
        o.max.x - o.min.x
    } else {
        o.max.z - o.min.z
    };
    let candidates: Vec<(Aabb, bool)> = [(1.0, true), (1.0, false), (-1.0, true), (-1.0, false)]
        .into_iter()
        .map(|(sign, before)| {
            let face = Face::of(o, along_x, sign);
            let (a, c) = if before {
                (face.l0 - width, face.l0)
            } else {
                (face.l1, face.l1 + width)
            };
            let slab = aabb(
                face.at(a, o.min.y + 0.02, LEAF_OFF_WALL),
                face.at(c, o.max.y - 0.04, LEAF_OFF_WALL + OPEN_LEAF),
            );
            (slab, before)
        })
        .collect();
    let (free, before) = candidates
        .iter()
        .find(|(c, _)| !colliders.iter().any(|k| overlaps(k, c)))
        .copied()
        .unwrap_or(candidates[0]);
    let centre = free.center();
    SceneLeaf {
        kind: PropKind::DoorLeaf {
            size: v(width, free.max.y - free.min.y, OPEN_LEAF),
            double: false,
            seed,
        },
        at: v(centre.x, free.min.y, centre.z),
        yaw: leaf_yaw(along_x, before == along_x),
    }
}

/// Windows: a sill and open shutters on the outside.
fn windows(b: &mut Builder, theme: Theme, ctx: &Ctx) {
    for w in ctx
        .layout
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Window)
    {
        let o = piece_box(w);
        let along_x = (o.max.x - o.min.x) >= (o.max.z - o.min.z);
        let outward = theme.building().map_or(1.0, |bld| {
            if along_x {
                o.center().z - bld.center().z
            } else {
                o.center().x - bld.center().x
            }
            .signum()
        });
        let out = Face::of(&o, along_x, outward);
        let inn = Face::of(&o, along_x, -outward);
        let (l0, l1) = (out.l0, out.l1);
        let width = l1 - l0;
        // Sill through the wall, proud on both sides.
        b.deco(
            out.at(l0 - 0.1, o.min.y - 0.06, 0.12),
            inn.at(l1 + 0.1, o.min.y, 0.08),
            Look::StoneTrim,
        );
        for (a, c) in [(l0 - width * 0.5, l0 - 0.02), (l1 + 0.02, l1 + width * 0.5)] {
            out.slab(
                b,
                [a, c],
                [o.min.y + 0.03, o.max.y - 0.03],
                [0.01, 0.05],
                Look::OakDark,
            );
            out.slab(
                b,
                [a + 0.04, c - 0.04],
                [o.min.y + 0.4, o.min.y + 0.48],
                [0.05, 0.07],
                Look::Iron,
            );
        }
        b.windows.push(SceneWindow {
            id: w.id,
            opening: o,
        });
    }
}

/// Railings along floor edges with a drop of more than a metre behind them.
fn railings(b: &mut Builder, ctx: &Ctx, parts: &[(Aabb, Surface)]) {
    let colliders = b.colliders();
    let hatches: Vec<Aabb> = ctx
        .layout
        .pieces
        .iter()
        .filter(|p| p.kind == PieceKind::Hatch)
        .map(piece_box)
        .collect();
    for (part, surface) in parts {
        if *surface == Surface::Lead {
            continue;
        }
        let top = part.max.y;
        for (along_x, sign) in [(true, -1.0), (true, 1.0), (false, -1.0), (false, 1.0)] {
            let face = Face::of(part, along_x, sign);
            let drop = |l: f32| {
                let probe = face.at(l, top, 0.3);
                let blocked = colliders
                    .iter()
                    .any(|c| c.contains(probe + v(0.0, 0.5, 0.0)));
                let hatch = hatches.iter().any(|h| h.contains_xz(probe));
                !blocked && !hatch && top_below(&colliders, probe).is_some_and(|h| top - h > 1.0)
            };
            for (a, c) in runs(face.l0, face.l1, 0.5, drop) {
                face.slab(b, [a, c], [top, top + 0.06], [-0.1, 0.0], Look::Timber);
                face.slab(
                    b,
                    [a, c],
                    [top + RAIL_HEIGHT - 0.08, top + RAIL_HEIGHT],
                    [-0.1, 0.0],
                    Look::Timber,
                );
                let blocker_a = face.at(a, top, -0.09);
                let blocker_c = face.at(c, top + RAIL_HEIGHT, -0.01);
                // Air: between the balusters is open space, so an arrow
                // drops onto the floor on the shooter's side.
                b.blocker(blocker_a, blocker_c, Stuff::Air);
                let n = ((c - a) / 0.3).round().max(1.0) as usize;
                for i in 0..=n {
                    let l = (a + (c - a) * i as f32 / n as f32).clamp(a + 0.03, c - 0.03);
                    face.slab(
                        b,
                        [l - 0.025, l + 0.025],
                        [top + 0.06, top + RAIL_HEIGHT - 0.08],
                        [-0.075, -0.025],
                        Look::OakDark,
                    );
                }
            }
        }
    }
}

/// Light fittings, the lights and their flames.
fn lights(b: &mut Builder, layout: &Layout) {
    for l in &layout.lights {
        let Some(kind) = light_kind(l.kind) else {
            continue;
        };
        let p = to_vec(l.pos);
        let colliders = b.colliders();
        let mut flame = p;
        match kind {
            LightKind::Torch => torch_mount(b, &colliders, p),
            LightKind::Candle => candle_mount(b, &colliders, p),
            LightKind::Brazier => flame = brazier_mount(b, &colliders, p),
        }
        let light = SceneLight {
            id: l.id.0,
            kind,
            position: p,
            radius: l.radius,
            intensity: l.kind.default_intensity(),
        };
        b.light_with_flame(light, flame);
    }
}

/// A torch in an iron bracket on the nearest wall, or on a pole.
fn torch_mount(b: &mut Builder, colliders: &[Aabb], flame: Vec3) {
    let handle = flame - v(0.0, TORCH_HANDLE_DROP, 0.0);
    b.model(
        PropKind::Torch {
            seed: seed_at(flame),
        },
        flame - v(0.0, TORCH_FLAME_DROP, 0.0),
        0.0,
    );
    b.fittings(|b| {
        if let Some((wall, n)) = nearest_side(colliders, handle, 0.8) {
            let side = v(n.z.abs(), 0.0, n.x.abs()) * 0.04;
            b.deco(
                wall - side + v(0.0, -0.12, 0.0),
                handle + side + v(0.0, -0.08, 0.0),
                Look::Iron,
            );
            b.deco(
                wall - side * 2.0 - v(0.0, 0.3, 0.0),
                wall + side * 2.0 + n * 0.02 + v(0.0, 0.05, 0.0),
                Look::Iron,
            );
        } else {
            let floor = top_below(colliders, handle).unwrap_or(handle.y - 2.0);
            b.post(
                v(handle.x, floor, handle.z),
                0.06,
                handle.y - 0.2 - floor,
                Look::OakDark,
            );
        }
    });
}

/// A candle on the surface below, or on an iron stand from the floor.
fn candle_mount(b: &mut Builder, colliders: &[Aabb], flame: Vec3) {
    let base = if let Some(t) = top_below(colliders, flame).filter(|t| flame.y - t <= 0.5) {
        t
    } else {
        let floor = top_below(colliders, flame).unwrap_or(flame.y - 1.0);
        let dish = flame.y - 0.22;
        b.model(
            PropKind::CandleStand {
                height: dish - floor,
            },
            v(flame.x, floor, flame.z),
            0.0,
        );
        dish
    };
    let seed = seed_at(flame);
    b.model(
        PropKind::Candle {
            height: flame.y - 0.02 - base,
            seed,
        },
        v(flame.x, base, flame.z),
        seed as f32,
    );
}

/// A fire this close (m) to the side of a solid piece burns inside it.
const HEARTH_MOUTH: f32 = 0.2;
/// How far (m) behind the mouth of a hearth its fire burns, at most: in a
/// thinner piece it burns in the middle.
const HEARTH_DEPTH: f32 = 0.5;

/// A fire inside the hearth at whose mouth the light stands, or a brazier
/// on three legs. Returns where the flame shows.
pub(super) fn brazier_mount(b: &mut Builder, colliders: &[Aabb], light: Vec3) -> Vec3 {
    if let Some((piece, mouth, out)) = nearest_box(colliders, light, HEARTH_MOUTH) {
        let middle = (piece.max - piece.min).dot(out.abs()) / 2.0;
        let flame = mouth - out * middle.min(HEARTH_DEPTH);
        b.post(flame - v(0.0, 0.32, 0.0), 0.36, 0.06, Look::Ember);
        for (dx, dz) in [(-0.2, 0.0), (0.2, 0.05)] {
            b.rod(
                flame + v(dx - 0.25, -0.24, dz),
                flame + v(dx + 0.25, -0.2, dz - 0.1),
                0.06,
                Look::OakDark,
            );
        }
        return flame;
    }
    let flame = light;
    let floor = top_below(colliders, flame).unwrap_or(flame.y - 1.0);
    let bowl = flame.y - 0.2;
    b.model(
        PropKind::Brazier {
            height: flame.y - 0.24 - floor,
            seed: seed_at(flame),
        },
        v(flame.x, floor, flame.z),
        0.0,
    );
    b.blocker(
        v(flame.x - 0.42, floor, flame.z - 0.42),
        v(flame.x + 0.42, bowl + 0.1, flame.z + 0.42),
        Stuff::Metal,
    );
    flame
}

/// True when something's top lies at `p`.
pub fn rests_on(colliders: &[Aabb], p: Vec3) -> bool {
    colliders
        .iter()
        .any(|c| (c.max.y - p.y).abs() < 0.02 && c.contains_xz(p))
}

/// A small shelf (or a plinth) under every item that would float.
fn item_supports(b: &mut Builder, layout: &Layout) {
    let colliders = b.colliders();
    for item in &layout.items {
        let p = to_vec(item.pos);
        if rests_on(&colliders, p) {
            continue;
        }
        if let Some((wall, n)) = nearest_side(&colliders, p, 0.8) {
            let cross = v(n.z.abs(), 0.0, n.x.abs()) * 0.25;
            let lo = v(wall.x, p.y - 0.04, wall.z) - cross;
            let hi = v(p.x, p.y, p.z) + n * 0.15 + cross;
            b.solid(lo, hi, Look::Oak);
        } else {
            let floor = top_below(&colliders, p).unwrap_or(p.y - 1.0);
            b.solid(
                v(p.x - 0.2, floor, p.z - 0.2),
                v(p.x + 0.2, p.y, p.z + 0.2),
                Look::StoneTrim,
            );
        }
    }
}

/// Invisible walls around the level bounds.
fn boundary(b: &mut Builder, layout: &Layout) {
    let lo = to_vec(layout.bounds.min);
    let hi = to_vec(layout.bounds.max) + v(0.0, 6.0, 0.0);
    let t = 1.0;
    let edge = [
        (v(lo.x - t, lo.y, lo.z - t), v(lo.x, hi.y, hi.z + t)),
        (v(hi.x, lo.y, lo.z - t), v(hi.x + t, hi.y, hi.z + t)),
        (v(lo.x, lo.y, lo.z - t), v(hi.x, hi.y, lo.z)),
        (v(lo.x, lo.y, hi.z), v(hi.x, hi.y, hi.z + t)),
    ];
    for (a, c) in edge {
        b.blocker(a, c, Stuff::Air);
    }
}
