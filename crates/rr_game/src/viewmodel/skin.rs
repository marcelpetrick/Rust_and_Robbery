// SPDX-License-Identifier: GPL-3.0-or-later
//! A closed skin round a distance field, built once at start-up: the
//! gloved hands of [`super::glove`] (WISH-058).
//!
//! A distance field gives, for any point, how far it lies outside a shape
//! (negative inside). [`polygonise`] samples it on a grid of cubes and
//! puts one corner in each cube the surface crosses, and two triangles
//! round each grid edge it crosses, joining the corners of the four cubes
//! round that edge ("surface nets"). Where the surface passes a cube
//! twice, the cube gets one corner per patch, and a face crossed on all
//! four edges is read by the sign at its centre, alike from both sides,
//! so the skin stays closed: every edge lies in exactly two triangles.
//! Only cubes near the surface are sampled: the grid is cut into blocks
//! of [`BLOCK`] cubes, and a block whose centre lies further from the
//! surface than the block reaches is skipped; coarse blocks of
//! [`COARSE`] blocks are asked first, so far space costs one sample per
//! coarse block. The grid is sampled in [`SLABS`] slabs side by side.
//! [`decimate_each`] then merges edges, the one whose loss bends the skin
//! least first (quadric error, after Garland and Heckbert, 1997), down to
//! each triangle budget, and keeps the skin closed. [`settle`] moves every
//! corner back onto the surface, in runs side by side, and takes its
//! normal from the field's gradient, so the shading is as smooth as the
//! field. Nothing here is random, no hash order is read and the work is
//! split so that each part gives what one pass would give, so the skin is
//! the same on every run and on any number of threads.

use bevy::math::Vec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Cubes along each side of a block that is sampled or skipped whole.
pub const BLOCK: usize = 2;
/// Blocks along each side of a coarse block: the sampler first asks the
/// field once at the middle of each coarse block and skips every block in
/// it when the surface lies further off than the coarse block reaches.
pub const COARSE: usize = 4;
/// How many slabs of the grid [`polygonise`] samples side by side.
pub const SLABS: usize = 4;
/// How many runs of corners [`settle`] settles side by side.
pub const SETTLE_THREADS: usize = 4;
/// A distance this large stands for "far from everything".
pub const FAR: f32 = 1.0e3;

/// A shape given by its signed distance.
pub trait Field {
    /// How far `p` lies outside the shape; negative inside.
    fn distance(&self, p: Vec3) -> f32;
    /// The same field within `reach` of `centre`, built from only the
    /// parts that can matter there, so it is cheaper to sample. Near the
    /// surface it must give the same distances there to the last bit, so
    /// that a grid point gets the same value whichever block (or slab)
    /// samples it.
    #[must_use]
    fn near(&self, centre: Vec3, reach: f32) -> Self
    where
        Self: Sized;
    /// A box that holds the whole shape: smallest and largest corner.
    fn bounds(&self) -> (Vec3, Vec3);
}

/// A smooth minimum of `a` and `b` that blends them over `k` (the
/// polynomial blend): the plain minimum where they differ by `k` or
/// more, and at most `k / 4` below it where they meet.
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// A capsule that tapers: the hull of a sphere of radius `ra` at `a` and
/// one of radius `rb` at `b` (a "round cone").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cone {
    /// Centre of the first end.
    pub a: Vec3,
    /// Centre of the second end.
    pub b: Vec3,
    /// Radius at `a`.
    pub ra: f32,
    /// Radius at `b`.
    pub rb: f32,
}

impl Cone {
    /// A tapered capsule from `a` (radius `ra`) to `b` (radius `rb`).
    pub fn new(a: Vec3, b: Vec3, ra: f32, rb: f32) -> Self {
        Self { a, b, ra, rb }
    }

    /// The exact signed distance from `p` (after Inigo Quilez's round
    /// cone). Ends whose spheres swallow each other count as the larger
    /// sphere.
    pub fn distance(&self, p: Vec3) -> f32 {
        let ba = self.b - self.a;
        let l2 = ba.length_squared();
        let rr = self.ra - self.rb;
        let a2 = l2 - rr * rr;
        if a2 <= 1e-12 {
            let (c, r) = if self.ra >= self.rb {
                (self.a, self.ra)
            } else {
                (self.b, self.rb)
            };
            return p.distance(c) - r;
        }
        let il2 = 1.0 / l2;
        let pa = p - self.a;
        let y = pa.dot(ba);
        let z = y - l2;
        let x2 = (pa * l2 - ba * y).length_squared();
        let y2 = y * y * l2;
        let z2 = z * z * l2;
        let k = rr.signum() * rr * rr * x2;
        if z.signum() * a2 * z2 > k {
            return (x2 + z2).sqrt() * il2 - self.rb;
        }
        if y.signum() * a2 * y2 < k {
            return (x2 + y2).sqrt() * il2 - self.ra;
        }
        ((x2 * a2 * il2).sqrt() + y * rr) * il2 - self.ra
    }

    /// Smallest and largest corner of a box round it.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (ra, rb) = (Vec3::splat(self.ra), Vec3::splat(self.rb));
        (
            (self.a - ra).min(self.b - rb),
            (self.a + ra).max(self.b + rb),
        )
    }
}

/// A triangle mesh with shared corners.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shell {
    /// Corner positions.
    pub positions: Vec<Vec3>,
    /// Corners of each triangle, counter-clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// A settled skin: corners on the surface with the field's normals.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skin {
    /// Corner positions, on the surface.
    pub positions: Vec<Vec3>,
    /// Unit normals from the field's gradient.
    pub normals: Vec<Vec3>,
    /// Corners of each triangle, counter-clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// The twelve edges of a cube as corner numbers (bit 0 is +X, bit 1
/// +Y, bit 2 +Z).
const EDGES: [[usize; 2]; 12] = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

/// The six faces of a cube, each as its four corners in order round it.
const FACES: [[usize; 4]; 6] = [
    [0, 2, 6, 4],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 3, 7, 6],
    [0, 1, 3, 2],
    [4, 5, 7, 6],
];

/// The four edges round each face of [`FACES`], in the same order: edge
/// `k` joins corners `k` and `k + 1` of the face.
const FACE_EDGES: [[usize; 4]; 6] = [
    [4, 10, 6, 8],
    [5, 11, 7, 9],
    [0, 9, 2, 8],
    [1, 11, 3, 10],
    [0, 5, 1, 4],
    [2, 7, 3, 6],
];

/// The edge between corners `a` and `b` of a cube.
fn edge_of(a: usize, b: usize) -> usize {
    let (a, b) = (a.min(b), a.max(b));
    EDGES.iter().position(|e| *e == [a, b]).unwrap_or(0)
}

/// Which of the twelve edges of a cube with corner values `v` the
/// surface crosses, and the patch of surface each crossed edge belongs
/// to (patches numbered from 0 in edge order). Two crossed edges of one
/// face belong together; a face crossed on all four edges is split by
/// the sign of its centre, so the two cubes that share it read it alike.
pub fn patches(v: &[f32; 8]) -> [Option<u8>; 12] {
    fn root(parent: &[usize; 12], mut e: usize) -> usize {
        while parent[e] != e {
            e = parent[e];
        }
        e
    }
    let inside = v.map(|x| x < 0.0);
    let mut out = [None; 12];
    if inside.iter().all(|s| *s == inside[0]) {
        return out;
    }
    let crossed = |e: usize| inside[EDGES[e][0]] != inside[EDGES[e][1]];
    let mut parent: [usize; 12] = std::array::from_fn(|e| e);
    let mut join = |a: usize, b: usize| {
        let (ra, rb) = (root(&parent, a), root(&parent, b));
        parent[ra.max(rb)] = ra.min(rb);
    };
    for (face, sides) in FACES.iter().zip(&FACE_EDGES) {
        let mut cut = [0; 4];
        let mut n = 0;
        for e in sides.iter().copied().filter(|e| crossed(*e)) {
            cut[n] = e;
            n += 1;
        }
        if n == 2 {
            join(cut[0], cut[1]);
        } else if n == 4 {
            let centre = face.iter().map(|c| v[*c]).sum::<f32>() < 0.0;
            for i in 0..4 {
                if inside[face[i]] != centre {
                    join(sides[(i + 3) % 4], sides[i]);
                }
            }
        }
    }
    let mut names = [0; 12];
    let mut count = 0;
    for e in (0..12).filter(|e| crossed(*e)) {
        let r = root(&parent, e);
        let k = names[..count]
            .iter()
            .position(|n| *n == r)
            .unwrap_or_else(|| {
                names[count] = r;
                count += 1;
                count - 1
            });
        out[e] = u8::try_from(k).ok();
    }
    out
}

/// The sampling grid: its first point, the cube size and the number of
/// points along each axis.
struct Grid {
    origin: Vec3,
    cell: f32,
    points: [usize; 3],
}

impl Grid {
    /// A grid of `cell` cubes round `bounds` with two cubes to spare, in
    /// whole blocks.
    fn round(bounds: (Vec3, Vec3), cell: f32) -> Self {
        let lo = bounds.0 - Vec3::splat(2.0 * cell);
        let span = bounds.1 - bounds.0 + Vec3::splat(4.0 * cell);
        let cubes = |s: f32| {
            let n = (s / cell).ceil().max(1.0) as usize;
            n.div_ceil(BLOCK) * BLOCK
        };
        Self {
            origin: lo,
            cell,
            points: [cubes(span.x) + 1, cubes(span.y) + 1, cubes(span.z) + 1],
        }
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.points[1] + y) * self.points[0] + x
    }

    fn at(&self, [x, y, z]: [usize; 3]) -> Vec3 {
        self.origin + Vec3::new(x as f32, y as f32, z as f32) * self.cell
    }

    fn blocks(&self) -> [usize; 3] {
        self.points.map(|n| (n - 1) / BLOCK)
    }
}

/// The corners a cube puts on the surface: one per patch.
#[derive(Clone, Copy)]
struct Cell {
    /// The first corner of the cube's patches.
    first: u32,
    /// The patch of each crossed edge.
    patch: [Option<u8>; 12],
}

/// Samples one slab of blocks of the grid: the corners of the surface
/// in its cubes and the grid edges the surface crosses there.
struct Polygoniser<'a, F: Field> {
    field: &'a F,
    grid: &'a Grid,
    values: Vec<f32>,
    slab: Slab,
}

/// What one slab of blocks gives: its corners in the order its cubes were
/// visited, the cubes that hold them, and its crossed grid edges.
#[derive(Default)]
struct Slab {
    positions: Vec<Vec3>,
    cells: Vec<(usize, Cell)>,
    crossed: Vec<Crossing>,
    evaluations: usize,
}

/// A grid edge the surface crosses: its first point, its axis, and
/// whether that first point lies inside.
type Crossing = ([usize; 3], usize, bool);

impl<F: Field> Polygoniser<'_, F> {
    /// The field at a grid point, sampled once with `local`.
    fn value(&mut self, local: &F, p: [usize; 3]) -> f32 {
        let i = self.grid.index(p);
        if self.values[i].is_nan() {
            self.values[i] = local.distance(self.grid.at(p));
            self.slab.evaluations += 1;
        }
        self.values[i]
    }

    /// Samples one block and puts a corner in each of its cubes that the
    /// surface crosses, unless the block lies further from the surface
    /// than it reaches (a distance field changes by at most the distance
    /// moved; `slack` covers the creases, which bend that rule a little).
    fn block(&mut self, [bx, by, bz]: [usize; 3], slack: f32) {
        let half = BLOCK as f32 * 0.5;
        let start = [bx, by, bz].map(|b| b * BLOCK);
        let centre = self.grid.at(start) + Vec3::splat(half * self.grid.cell);
        let reach = half * self.grid.cell * 3.0_f32.sqrt();
        let here = self.field.distance(centre);
        self.slab.evaluations += 1;
        if here.abs() > reach + slack {
            return;
        }
        let local = self.field.near(centre, reach);
        for z in start[2]..start[2] + BLOCK {
            for y in start[1]..start[1] + BLOCK {
                for x in start[0]..start[0] + BLOCK {
                    self.cube(&local, [x, y, z]);
                }
            }
        }
    }

    /// One corner per patch of surface in the cube at `[x, y, z]`, at
    /// the middle of the points where the patch crosses the cube's edges.
    #[allow(clippy::many_single_char_names)] // Grid coordinates and corner values read best as x, y, z, k, v.
    fn cube(&mut self, local: &F, [x, y, z]: [usize; 3]) {
        let at = |k: usize| [x + (k & 1), y + ((k >> 1) & 1), z + ((k >> 2) & 1)];
        let v: [f32; 8] = std::array::from_fn(|k| self.value(local, at(k)));
        // The three edges that start at the cube's first point belong to it.
        for (axis, k) in [1, 2, 4].into_iter().enumerate() {
            if (v[0] < 0.0) != (v[k] < 0.0) {
                self.slab.crossed.push(([x, y, z], axis, v[0] < 0.0));
            }
        }
        let patch = patches(&v);
        let count = patch.iter().flatten().map(|p| *p + 1).max().unwrap_or(0);
        if count == 0 {
            return;
        }
        let first = u32::try_from(self.slab.positions.len()).unwrap_or(u32::MAX);
        for k in 0..count {
            let (sum, n) = EDGES
                .iter()
                .zip(&patch)
                .filter(|(_, p)| **p == Some(k))
                .fold((Vec3::ZERO, 0.0), |(s, n), (e, _)| {
                    let [a, b] = e.map(|c| (self.grid.at(at(c)), v[c]));
                    let t = (a.1 / (a.1 - b.1)).clamp(0.0, 1.0);
                    (s + a.0.lerp(b.0, t), n + 1.0)
                });
            self.slab.positions.push(sum / n);
        }
        let i = self.grid.index([x, y, z]);
        self.slab.cells.push((i, Cell { first, patch }));
    }
}

/// The two triangles round one crossed grid edge, given by its first
/// point `p` and its axis: they join the corners (`positions`) of the
/// four cubes round it (`cells`), facing from the inside end of the edge
/// to the outside end, and go into `triangles`.
fn quad(
    grid: &Grid,
    cells: &[Option<Cell>],
    positions: &[Vec3],
    (p, axis, inside): Crossing,
    triangles: &mut Vec<[u32; 3]>,
) {
    let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut corners = [0_u32; 4];
    for (k, (du, dw)) in [(1, 1), (0, 1), (0, 0), (1, 0)].into_iter().enumerate() {
        let mut c = p;
        let (Some(cu), Some(cw)) = (p[u].checked_sub(du), p[w].checked_sub(dw)) else {
            return;
        };
        c[u] = cu;
        c[w] = cw;
        // The edge's first point, as a corner number of that cube.
        let base = du * (1 << u) + dw * (1 << w);
        let edge = edge_of(base, base + (1 << axis));
        let Some(cell) = cells[grid.index(c)] else {
            return;
        };
        let Some(patch) = cell.patch[edge] else {
            return;
        };
        corners[k] = cell.first + u32::from(patch);
    }
    let outward = if inside { 1.0 } else { -1.0 };
    let mut dir = Vec3::ZERO;
    dir[axis] = outward;
    let pos = corners.map(|i| positions[i as usize]);
    let facing = (pos[1] - pos[0]).cross(pos[2] - pos[0]).dot(dir)
        + (pos[2] - pos[0]).cross(pos[3] - pos[0]).dot(dir);
    if facing < 0.0 {
        corners.swap(1, 3);
    }
    let pos = corners.map(|i| positions[i as usize]);
    // Split along the shorter diagonal.
    if pos[0].distance_squared(pos[2]) <= pos[1].distance_squared(pos[3]) {
        triangles.push([corners[0], corners[1], corners[2]]);
        triangles.push([corners[0], corners[2], corners[3]]);
    } else {
        triangles.push([corners[0], corners[1], corners[3]]);
        triangles.push([corners[1], corners[2], corners[3]]);
    }
}

/// True unless the coarse block at `[cx, cy, cz]` of `grid` lies so far
/// from the surface of `field` that every block in it would be skipped
/// (`slack` twice: once for the coarse block, once for the block within
/// it).
fn coarse_near<F: Field>(field: &F, grid: &Grid, [cx, cy, cz]: [usize; 3], slack: f32) -> bool {
    let half = (COARSE * BLOCK) as f32 * 0.5;
    let start = [cx, cy, cz].map(|c| c * COARSE * BLOCK);
    let centre = grid.at(start) + Vec3::splat(half * grid.cell);
    let reach = half * grid.cell * 3.0_f32.sqrt();
    field.distance(centre).abs() <= reach + 2.0 * slack
}

/// The surface `field = 0` as a closed shell, sampled on cubes of size
/// `cell`, and how many times the field was sampled. `slack` is how far
/// the field may fall below a true distance field's bound (the depth of
/// creases cut into it). The grid is sampled in [`SLABS`] slabs of blocks
/// along Z side by side; the slabs' corners and crossed edges are joined
/// in the order of the slabs, which is the order one pass over the whole
/// grid would visit them, so the shell does not depend on the split.
pub fn polygonise<F: Field + Sync>(field: &F, cell: f32, slack: f32) -> (Shell, usize) {
    polygonise_in(field, cell, slack, SLABS)
}

/// [`polygonise`] in `slabs` slabs of blocks side by side.
pub fn polygonise_in<F: Field + Sync>(
    field: &F,
    cell: f32,
    slack: f32,
    slabs: usize,
) -> (Shell, usize) {
    let grid = Grid::round(field.bounds(), cell);
    let count = grid.points.iter().product();
    let blocks = grid.blocks();
    let coarse = blocks.map(|n| n.div_ceil(COARSE));
    let mut near = Vec::with_capacity(coarse.iter().product());
    for cz in 0..coarse[2] {
        for cy in 0..coarse[1] {
            for cx in 0..coarse[0] {
                near.push(coarse_near(field, &grid, [cx, cy, cz], slack));
            }
        }
    }
    let sample = |layers: std::ops::Range<usize>| {
        let mut work = Polygoniser {
            field,
            grid: &grid,
            values: vec![f32::NAN; count],
            slab: Slab::default(),
        };
        for bz in layers {
            for by in 0..blocks[1] {
                for bx in 0..blocks[0] {
                    let [cx, cy, cz] = [bx, by, bz].map(|b| b / COARSE);
                    if near[(cz * coarse[1] + cy) * coarse[0] + cx] {
                        work.block([bx, by, bz], slack);
                    }
                }
            }
        }
        work.slab
    };
    let layers = blocks[2].div_ceil(slabs.max(1)).max(1);
    let slabs: Vec<Slab> = std::thread::scope(|s| {
        let runs: Vec<_> = (0..blocks[2])
            .step_by(layers)
            .map(|z| start(s, move || sample(z..(z + layers).min(blocks[2]))))
            .collect();
        runs.into_iter().map(join).collect()
    });
    let mut cells = vec![None; count];
    let mut shell = Shell::default();
    let mut evaluations = near.len();
    for slab in &slabs {
        let offset = u32::try_from(shell.positions.len()).unwrap_or(u32::MAX);
        for (i, c) in &slab.cells {
            cells[*i] = Some(Cell {
                first: c.first + offset,
                patch: c.patch,
            });
        }
        shell.positions.extend_from_slice(&slab.positions);
        evaluations += slab.evaluations;
    }
    for crossing in slabs.iter().flat_map(|s| s.crossed.iter().copied()) {
        quad(
            &grid,
            &cells,
            &shell.positions,
            crossing,
            &mut shell.triangles,
        );
    }
    split_pinches(&mut shell);
    (shell, evaluations)
}

/// Splits every corner where two sheets of surface touch along one edge
/// (an edge in four triangles, from a cube that the surface passes twice
/// through one face) into one corner per sheet, so that every edge lies
/// in exactly two triangles. The corner's triangles form two rings that
/// meet at the far end of that edge; the first ring gets the new corner.
pub fn split_pinches(shell: &mut Shell) {
    let mut edges: Vec<(u32, u32)> = shell
        .triangles
        .iter()
        .flat_map(|t| (0..3).map(|k| (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))))
        .collect();
    edges.sort_unstable();
    let pinched: Vec<(u32, u32)> = edges
        .chunk_by(|a, b| a == b)
        .filter(|run| run.len() == 4)
        .map(|run| run[0])
        .collect();
    for (p, q) in pinched {
        let fan: Vec<usize> = (0..shell.triangles.len())
            .filter(|t| shell.triangles[*t].contains(&p))
            .collect();
        let shared = fan
            .iter()
            .filter(|t| shell.triangles[**t].contains(&q))
            .count();
        if shared != 4 {
            continue;
        }
        // Walk the ring of corners round `p` from `q` back to `q`.
        let other = |t: usize, from: u32| {
            shell.triangles[t]
                .iter()
                .copied()
                .find(|c| *c != p && *c != from)
                .unwrap_or(from)
        };
        let mut ring = Vec::new();
        let mut at = q;
        while let Some(&t) = fan
            .iter()
            .find(|t| !ring.contains(*t) && shell.triangles[**t].contains(&at))
        {
            ring.push(t);
            at = other(t, at);
            if at == q {
                break;
            }
        }
        let split = u32::try_from(shell.positions.len()).unwrap_or(u32::MAX);
        shell.positions.push(shell.positions[p as usize]);
        for t in ring {
            for c in &mut shell.triangles[t] {
                if *c == p {
                    *c = split;
                }
            }
        }
    }
}

/// The plane quadric of a triangle, weighted by its area: the squared
/// distance to its plane, as the ten numbers of a symmetric 4 × 4 matrix.
type Quadric = [f64; 10];

#[allow(clippy::many_single_char_names)] // A plane reads best as a, b, c, n, x, y, z, d.
fn plane_quadric(a: Vec3, b: Vec3, c: Vec3) -> Quadric {
    let n = (b - a).cross(c - a);
    let area = f64::from(n.length()) * 0.5;
    let Some(u) = n.try_normalize() else {
        return [0.0; 10];
    };
    let (x, y, z) = (f64::from(u.x), f64::from(u.y), f64::from(u.z));
    let d = -(x * f64::from(a.x) + y * f64::from(a.y) + z * f64::from(a.z));
    [
        x * x,
        x * y,
        x * z,
        x * d,
        y * y,
        y * z,
        y * d,
        z * z,
        z * d,
        d * d,
    ]
    .map(|v| v * area)
}

fn add(a: &Quadric, b: &Quadric) -> Quadric {
    std::array::from_fn(|i| a[i] + b[i])
}

/// The quadric's error at `p`.
#[allow(clippy::many_single_char_names)] // A point reads best as x, y, z.
fn error(q: &Quadric, p: Vec3) -> f64 {
    let (x, y, z) = (f64::from(p.x), f64::from(p.y), f64::from(p.z));
    q[0] * x * x
        + 2.0 * q[1] * x * y
        + 2.0 * q[2] * x * z
        + 2.0 * q[3] * x
        + q[4] * y * y
        + 2.0 * q[5] * y * z
        + 2.0 * q[6] * y
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9]
}

/// A shell being thinned edge by edge.
struct Thinning {
    positions: Vec<Vec3>,
    quadrics: Vec<Quadric>,
    triangles: Vec<[u32; 3]>,
    alive: Vec<bool>,
    around: Vec<Vec<u32>>,
    version: Vec<u32>,
    left: usize,
    fixed: Vec<bool>,
    scratch: [Vec<u32>; 2],
    heap: BinaryHeap<Reverse<(u64, u32, u32, u32, u32)>>,
}

impl Thinning {
    #[allow(clippy::many_single_char_names)] // A triangle reads best as a, b, c, q, n.
    fn new(shell: &Shell, keep: &dyn Fn(Vec3) -> bool) -> Self {
        let n = shell.positions.len();
        let mut quadrics = vec![[0.0; 10]; n];
        let mut around = vec![Vec::new(); n];
        for (t, tri) in shell.triangles.iter().enumerate() {
            let [a, b, c] = tri.map(|i| shell.positions[i as usize]);
            let q = plane_quadric(a, b, c);
            for i in tri {
                quadrics[*i as usize] = add(&quadrics[*i as usize], &q);
                around[*i as usize].push(u32::try_from(t).unwrap_or(u32::MAX));
            }
        }
        let mut thin = Self {
            positions: shell.positions.clone(),
            quadrics,
            triangles: shell.triangles.clone(),
            alive: vec![true; shell.triangles.len()],
            around,
            version: vec![0; n],
            left: shell.triangles.len(),
            fixed: shell.positions.iter().map(|p| keep(*p)).collect(),
            scratch: [Vec::new(), Vec::new()],
            heap: BinaryHeap::new(),
        };
        for tri in &shell.triangles {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                if a < b {
                    thin.push(a, b);
                }
            }
        }
        thin
    }

    /// Where an edge collapses to: the end or the middle with the least
    /// error; a kept corner stays where it is, and two kept corners never
    /// merge (infinite cost).
    fn target(&self, a: u32, b: u32) -> (f64, Vec3) {
        let q = add(&self.quadrics[a as usize], &self.quadrics[b as usize]);
        let (pa, pb) = (self.positions[a as usize], self.positions[b as usize]);
        let choices: &[Vec3] = match (self.fixed[a as usize], self.fixed[b as usize]) {
            (true, true) => return (f64::INFINITY, pa),
            (true, false) => &[pa],
            (false, true) => &[pb],
            (false, false) => &[pa.lerp(pb, 0.5), pa, pb],
        };
        choices
            .iter()
            .map(|p| (error(&q, *p).max(0.0), *p))
            .fold(
                (f64::MAX, pa),
                |best, c| if c.0 < best.0 { c } else { best },
            )
    }

    fn push(&mut self, a: u32, b: u32) {
        let (cost, _) = self.target(a, b);
        let key = (cost as f32).to_bits().into();
        let (va, vb) = (self.version[a as usize], self.version[b as usize]);
        self.heap.push(Reverse((key, a, b, va, vb)));
    }

    /// The corners joined to `v` by an edge, into `out`.
    fn neighbours(&self, v: u32, out: &mut Vec<u32>) {
        out.clear();
        for t in &self.around[v as usize] {
            if self.alive[*t as usize] {
                out.extend(self.triangles[*t as usize].iter().filter(|w| **w != v));
            }
        }
        out.sort_unstable();
        out.dedup();
    }

    /// True when merging `b` into `a` at `to` keeps the shell closed
    /// and turns no triangle over: the two share exactly the two corners
    /// of the triangles on their edge, and every other triangle round
    /// them keeps its facing.
    fn allowed(&mut self, a: u32, b: u32, to: Vec3) -> bool {
        let [mut na, mut nb] = std::mem::take(&mut self.scratch);
        self.neighbours(a, &mut na);
        self.neighbours(b, &mut nb);
        let shared = na.iter().filter(|v| nb.binary_search(v).is_ok()).count();
        let linked = shared == 2 && na.len().min(nb.len()) >= 3;
        self.scratch = [na, nb];
        linked && self.keeps_facing(a, b, to)
    }

    /// True when no triangle round `a` or `b` but those on their edge
    /// turns over (or nearly) when both move to `to`.
    fn keeps_facing(&self, a: u32, b: u32, to: Vec3) -> bool {
        for v in [a, b] {
            for &t in &self.around[v as usize] {
                if !self.alive[t as usize] {
                    continue;
                }
                let tri = self.triangles[t as usize];
                if tri.contains(&a) && tri.contains(&b) {
                    continue;
                }
                let before = tri.map(|i| self.positions[i as usize]);
                let after = tri.map(|i| {
                    if i == v {
                        to
                    } else {
                        self.positions[i as usize]
                    }
                });
                let n0 = (before[1] - before[0]).cross(before[2] - before[0]);
                let n1 = (after[1] - after[0]).cross(after[2] - after[0]);
                if n1.length_squared() <= 1e-18 || n0.normalize_or_zero().dot(n1.normalize()) < 0.2
                {
                    return false;
                }
            }
        }
        true
    }

    /// Merges `b` into `a` at `to`.
    fn collapse(&mut self, a: u32, b: u32, to: Vec3) {
        let ring = std::mem::take(&mut self.around[b as usize]);
        for t in ring {
            if !self.alive[t as usize] {
                continue;
            }
            let tri = &mut self.triangles[t as usize];
            if tri.contains(&a) {
                self.alive[t as usize] = false;
                self.left -= 1;
            } else {
                for i in tri.iter_mut() {
                    if *i == b {
                        *i = a;
                    }
                }
                self.around[a as usize].push(t);
            }
        }
        self.positions[a as usize] = to;
        self.quadrics[a as usize] = add(&self.quadrics[a as usize], &self.quadrics[b as usize]);
        self.fixed[a as usize] |= self.fixed[b as usize];
        self.version[a as usize] += 1;
        self.version[b as usize] += 1;
        let alive = &self.alive;
        self.around[a as usize].retain(|t| alive[*t as usize]);
        let mut near = std::mem::take(&mut self.scratch[0]);
        self.neighbours(a, &mut near);
        for &n in &near {
            self.push(a.min(n), a.max(n));
        }
        self.scratch[0] = near;
    }

    /// Thins until at most `budget` triangles are left, or no edge may go.
    fn thin_to(&mut self, budget: usize) {
        while self.left > budget {
            let Some(Reverse((_, a, b, va, vb))) = self.heap.pop() else {
                return;
            };
            if self.version[a as usize] != va || self.version[b as usize] != vb {
                continue;
            }
            let (cost, to) = self.target(a, b);
            if cost.is_finite() && self.allowed(a, b, to) {
                self.collapse(a, b, to);
            }
        }
    }

    /// The live triangles as a shell of only the corners they use.
    fn shell(&self) -> Shell {
        let mut map = vec![u32::MAX; self.positions.len()];
        let mut out = Shell::default();
        for (t, tri) in self.triangles.iter().enumerate() {
            if !self.alive[t] {
                continue;
            }
            let tri = tri.map(|i| {
                if map[i as usize] == u32::MAX {
                    map[i as usize] = u32::try_from(out.positions.len()).unwrap_or(u32::MAX);
                    out.positions.push(self.positions[i as usize]);
                }
                map[i as usize]
            });
            out.triangles.push(tri);
        }
        out
    }
}

/// `shell` thinned to each of `budgets` (in falling order) triangles,
/// keeping it closed: each thinned shell goes to `each` as soon as it is
/// ready, so the caller can go on with it while the thinning goes on to
/// the next budget. Corners where `keep` is true never move (other
/// corners may merge into them), so fine detail there stays as it was
/// sampled.
pub fn decimate_each(
    shell: &Shell,
    budgets: &[usize],
    keep: &dyn Fn(Vec3) -> bool,
    mut each: impl FnMut(Shell),
) {
    let mut thin = Thinning::new(shell, keep);
    for budget in budgets {
        thin.thin_to(*budget);
        each(thin.shell());
    }
}

/// A run of work started beside the caller: on a thread of its own, or,
/// when the system refuses one, already done in the caller.
#[derive(Debug)]
pub enum Task<'scope, T> {
    /// Running on a scoped thread.
    Thread(std::thread::ScopedJoinHandle<'scope, T>),
    /// Done in the caller.
    Done(T),
}

/// Starts `work` on a thread of `scope`. When the system refuses a
/// thread (a machine with a low limit), the work is done at once in the
/// caller: the gloves are then built more slowly, never not at all.
pub fn start<'scope, T, F>(
    scope: &'scope std::thread::Scope<'scope, '_>,
    work: F,
) -> Task<'scope, T>
where
    F: FnOnce() -> T + Send + 'scope,
    T: Send + 'scope,
{
    start_with(work, |job| {
        std::thread::Builder::new().spawn_scoped(scope, job)
    })
}

/// A job for a thread that yields a `T`.
type Job<'scope, T> = Box<dyn FnOnce() -> T + Send + 'scope>;

/// [`start`] with the way a thread is asked for given: `spawn` starts
/// the job on a thread or tells why it cannot. A refused job is dropped
/// unrun, so the work waits in a slot the job only takes it from.
///
/// # Panics
///
/// When no thread can be had, a panic of `work` happens here, in the
/// caller. The work is always there to take: a started job takes it once,
/// and a refused one never.
pub fn start_with<'scope, T, F>(
    work: F,
    spawn: impl FnOnce(Job<'scope, T>) -> std::io::Result<std::thread::ScopedJoinHandle<'scope, T>>,
) -> Task<'scope, T>
where
    F: FnOnce() -> T + Send + 'scope,
    T: Send + 'scope,
{
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(work)));
    let take = |slot: &std::sync::Mutex<Option<F>>| {
        slot.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    };
    let shared = std::sync::Arc::clone(&slot);
    let job: Job<'scope, T> = Box::new(move || take(&shared).map(|work| work()).expect("work"));
    match spawn(job) {
        Ok(handle) => Task::Thread(handle),
        Err(_) => Task::Done(take(&slot).map(|work| work()).expect("work")),
    }
}

/// The result of a run; a panic on its thread goes on in the caller.
pub fn join<T>(task: Task<'_, T>) -> T {
    match task {
        Task::Thread(handle) => handle
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e)),
        Task::Done(result) => result,
    }
}

/// The field's gradient at `p` by central differences `h` apart.
pub fn gradient<F: Field>(field: &F, p: Vec3, h: f32) -> Vec3 {
    let d = |o: Vec3| field.distance(p + o) - field.distance(p - o);
    Vec3::new(d(Vec3::X * h), d(Vec3::Y * h), d(Vec3::Z * h)) / (2.0 * h)
}

/// `shell` with every corner moved onto the surface (four Newton steps
/// along the gradient) and the unit gradient there as its normal.
/// `cell` is the cube size it was sampled at. The corners are settled
/// in [`SETTLE_THREADS`] runs side by side; each corner on its own, so
/// the result does not depend on the split.
pub fn settle<F: Field + Sync>(field: &F, shell: &Shell, cell: f32) -> Skin {
    let h = cell * 0.1;
    let one = |p: &Vec3| {
        let local = field.near(*p, cell);
        let mut at = *p;
        for _ in 0..4 {
            let g = gradient(&local, at, h);
            let step = local.distance(at) / g.length_squared().max(1e-6);
            at -= g * step.clamp(-cell, cell);
        }
        (at, gradient(&local, at, h).normalize_or(Vec3::Y))
    };
    let run = shell.positions.len().div_ceil(SETTLE_THREADS).max(1);
    let settled: Vec<(Vec3, Vec3)> = std::thread::scope(|s| {
        let runs: Vec<_> = shell
            .positions
            .chunks(run)
            .map(|c| start(s, move || c.iter().map(one).collect::<Vec<_>>()))
            .collect();
        runs.into_iter().flat_map(join).collect()
    });
    let (positions, normals) = settled.into_iter().unzip();
    Skin {
        positions,
        normals,
        triangles: shell.triangles.clone(),
    }
}

#[cfg(test)]
pub(in crate::viewmodel) mod tests;
