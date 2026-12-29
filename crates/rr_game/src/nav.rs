// SPDX-License-Identifier: GPL-3.0-or-later
//! Grid navigation mesh and A* path finding for walking characters.
//!
//! The ground plane is cut into square cells. A cell is blocked when a solid
//! box, grown by the walker's radius, overlaps it at walking height, so a
//! walker standing on the centre of any free cell never touches a wall. Paths
//! are found with A* over the eight neighbours of each cell (no cutting
//! corners past blocked neighbours) and then smoothed by string pulling, which
//! drops every waypoint that a straight walkable line can skip.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f32::consts::SQRT_2;

use bevy::math::{Vec2, Vec3};

use crate::collision::Aabb;

#[cfg(test)]
pub(crate) mod search_probe {
    use std::{cell::Cell, time::Duration};

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) struct Work {
        pub started: usize,
        pub runs: usize,
        pub expanded: usize,
        pub unreachable: usize,
        pub planning_time: Duration,
    }

    thread_local! {
        pub(crate) static SEARCH: Cell<Option<Work>> = const { Cell::new(None) };
    }

    pub(crate) fn record(update: impl FnOnce(&mut Work)) {
        SEARCH.with(|search| {
            if let Some(mut work) = search.get() {
                update(&mut work);
                search.set(Some(work));
            }
        });
    }
}

/// A cell index (column along x, row along z).
pub type Cell = (usize, usize);

/// The eight neighbour offsets as (column, row) steps.
const DIRECTIONS: [(isize, isize); 8] = [
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
    (1, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
];

/// A box whose top lies this close to a grid's floor height holds that
/// floor up (see [`NavGrid::build_floor`]).
pub const FLOOR_TOLERANCE: f32 = 0.05;

/// How far inside a cell its corners are looked at for a hole in the floor
/// (see [`NavGrid::build_floor`]): a box edge on a cell edge counts for
/// the cell on its own side only.
pub const CORNER_INSET: f32 = 0.001;

/// A guard searches at most this many cells for a disconnected goal.
pub const UNREACHABLE_EXPANSIONS: usize = 1_024;

/// Converts a small count to `f32`.
#[allow(
    clippy::cast_precision_loss,
    reason = "grid sizes are far below the 2^24 limit of exact f32 integers"
)]
fn to_f32(n: usize) -> f32 {
    n as f32
}

/// Rounds down to a cell index; negative values give 0.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the saturating float cast is the intended clamp to zero"
)]
fn floor_to_index(v: f32) -> usize {
    v.floor() as usize
}

/// Octile distance (in cells) between two cells: the cost of the cheapest
/// path on an empty 8-connected grid.
fn octile(a: Cell, b: Cell) -> f32 {
    let dx = to_f32(a.0.abs_diff(b.0));
    let dz = to_f32(a.1.abs_diff(b.1));
    (dx + dz) + (SQRT_2 - 2.0) * dx.min(dz)
}

/// An open-list entry ordered so that the smallest cost pops first and equal
/// costs pop in index order.
#[derive(Debug, Clone, Copy)]
struct Node {
    /// Cost so far plus the heuristic.
    f: f32,
    /// Flat cell index.
    index: usize,
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Node {}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.index.cmp(&self.index))
    }
}

/// A grid of walkable and blocked cells on the ground plane.
#[derive(Debug, Clone, PartialEq)]
pub struct NavGrid {
    /// Smallest x and z of the grid.
    origin: Vec2,
    /// Side length of a cell in metres.
    cell: f32,
    /// Number of columns.
    width: usize,
    /// Number of rows.
    height: usize,
    /// Walker radius used to grow the boxes.
    radius: f32,
    /// Boxes entirely below this height do not block.
    low_y: f32,
    /// Boxes entirely above this height do not block.
    high_y: f32,
    /// Height of the floor the walker stands on, when the grid knows it:
    /// then a cell over a hole in that floor is blocked as well (see
    /// [`NavGrid::build_floor`]).
    floor: Option<f32>,
    /// Blocked flags, row by row.
    blocked: Vec<bool>,
    /// Flags of the cells with a corner over a hole in the floor, indexed
    /// like `blocked` (all false without a floor).
    holes: Vec<bool>,
    /// Connected region for each free cell, indexed like `blocked`.
    regions: Vec<usize>,
}

impl NavGrid {
    /// Builds a grid covering `min..max` (x, z) with square cells of `cell` metres.
    ///
    /// A cell is blocked when any box, grown by `radius` in x and z, overlaps the
    /// cell's square and the box's vertical span overlaps `(low_y, high_y)`.
    /// Boxes entirely below `low_y` (the ground slab, floor decals) or entirely
    /// above `high_y` (a roof) do not block. The grid has at least one cell.
    pub fn build(
        min: Vec2,
        max: Vec2,
        cell: f32,
        boxes: &[Aabb],
        radius: f32,
        low_y: f32,
        high_y: f32,
    ) -> Self {
        Self::with_floor(min, max, cell, boxes, radius, (low_y, high_y), None)
    }

    /// Builds a grid for walkers on the floor at height `floor`, like
    /// [`NavGrid::build`] with boxes counted from `floor + step` up to
    /// `floor + headroom`. A cell is also blocked over a hole in that floor:
    /// one of its corners ([`CORNER_INSET`] inside it) lies over a box whose
    /// top is lower than the floor (by more than [`FLOOR_TOLERANCE`]) and
    /// over no box whose top is level with it. So wherever in a free cell a
    /// walker stands, there is floor under him. Open ground with nothing
    /// below it is walkable, as in [`NavGrid::build`].
    #[allow(clippy::too_many_arguments)] // The grid, the walker and his floor.
    pub fn build_floor(
        min: Vec2,
        max: Vec2,
        cell: f32,
        boxes: &[Aabb],
        radius: f32,
        floor: f32,
        step: f32,
        headroom: f32,
    ) -> Self {
        let band = (floor + step, floor + headroom);
        Self::with_floor(min, max, cell, boxes, radius, band, Some(floor))
    }

    fn with_floor(
        min: Vec2,
        max: Vec2,
        cell: f32,
        boxes: &[Aabb],
        radius: f32,
        (low_y, high_y): (f32, f32),
        floor: Option<f32>,
    ) -> Self {
        let width = floor_to_index(((max.x - min.x) / cell).ceil()).max(1);
        let height = floor_to_index(((max.y - min.y) / cell).ceil()).max(1);
        let mut grid = Self {
            origin: min,
            cell,
            width,
            height,
            radius,
            low_y,
            high_y,
            floor,
            blocked: vec![false; width * height],
            holes: vec![false; width * height],
            regions: vec![0; width * height],
        };
        grid.rebuild(boxes);
        grid.label_regions();
        grid
    }

    /// Number of columns.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Number of rows.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Side length of a cell in metres.
    pub fn cell_size(&self) -> f32 {
        self.cell
    }

    /// Cell containing the point's x/z, or `None` outside the grid.
    pub fn cell_of(&self, p: Vec3) -> Option<Cell> {
        let fx = (p.x - self.origin.x) / self.cell;
        let fz = (p.z - self.origin.y) / self.cell;
        if fx < 0.0 || fz < 0.0 {
            return None;
        }
        let cell = (floor_to_index(fx), floor_to_index(fz));
        (cell.0 < self.width && cell.1 < self.height).then_some(cell)
    }

    /// Centre of a cell at y = 0.
    pub fn center_of(&self, c: Cell) -> Vec3 {
        Vec3::new(
            self.origin.x + (to_f32(c.0) + 0.5) * self.cell,
            0.0,
            self.origin.y + (to_f32(c.1) + 0.5) * self.cell,
        )
    }

    /// True when the cell is in range and not blocked.
    pub fn is_walkable(&self, c: Cell) -> bool {
        c.0 < self.width && c.1 < self.height && !self.blocked[c.1 * self.width + c.0]
    }

    /// Recomputes every blocked flag from `boxes` with the original build
    /// parameters (used when a door opens or closes). Returns whether any
    /// cell changed.
    pub fn rebuild(&mut self, boxes: &[Aabb]) -> bool {
        let before = self.blocked.clone();
        let (low, high, radius) = (self.low_y, self.high_y, self.radius);
        let solid: Vec<&Aabb> = boxes
            .iter()
            .filter(|b| b.max.y > low && b.min.y < high)
            .collect();
        for row in 0..self.height {
            let z0 = self.origin.y + to_f32(row) * self.cell;
            let z1 = z0 + self.cell;
            for col in 0..self.width {
                let x0 = self.origin.x + to_f32(col) * self.cell;
                let x1 = x0 + self.cell;
                self.blocked[row * self.width + col] = solid.iter().any(|b| {
                    b.min.x - radius < x1
                        && b.max.x + radius > x0
                        && b.min.z - radius < z1
                        && b.max.z + radius > z0
                });
            }
        }
        if let Some(floor) = self.floor {
            self.holes = self.holes(boxes, floor);
            for (blocked, hole) in self.blocked.iter_mut().zip(&self.holes) {
                *blocked |= hole;
            }
        }
        let changed = before != self.blocked;
        if changed {
            self.label_regions();
        }
        changed
    }

    /// For each cell, whether one of its corners ([`CORNER_INSET`] inside
    /// it) lies over a hole in the floor at `floor`: over a box whose top is
    /// lower and over none whose top is level with it (see
    /// [`NavGrid::build_floor`]).
    fn holes(&self, boxes: &[Aabb], floor: f32) -> Vec<bool> {
        let (near, far) = (CORNER_INSET, self.cell - CORNER_INSET);
        let mut holes = vec![false; self.blocked.len()];
        for (x, z) in [(near, near), (far, near), (near, far), (far, far)] {
            let mut below = vec![false; self.blocked.len()];
            let mut level = vec![false; self.blocked.len()];
            for b in boxes {
                let marks = if (b.max.y - floor).abs() <= FLOOR_TOLERANCE {
                    &mut level
                } else if b.max.y < floor {
                    &mut below
                } else {
                    continue;
                };
                let (cols, rows) = self.points_within(b, Vec2::new(x, z));
                for row in rows {
                    for col in cols.clone() {
                        marks[row * self.width + col] = true;
                    }
                }
            }
            for ((hole, b), l) in holes.iter_mut().zip(below).zip(level) {
                *hole |= b && !l;
            }
        }
        holes
    }

    /// Columns and rows of the cells whose point `at` (x and z from the
    /// cell's smallest corner) lies inside `b` (x and z).
    fn points_within(
        &self,
        b: &Aabb,
        at: Vec2,
    ) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let span = |lo: f32, hi: f32, origin: f32, count: usize| {
            // The points sit at origin + i * cell.
            let first = ((lo - origin) / self.cell).ceil().max(0.0);
            let last = ((hi - origin) / self.cell).floor() + 1.0;
            floor_to_index(first).min(count)..floor_to_index(last.max(0.0)).min(count)
        };
        (
            span(b.min.x - at.x, b.max.x - at.x, self.origin.x, self.width),
            span(b.min.z - at.y, b.max.z - at.y, self.origin.y, self.height),
        )
    }

    /// Height of the floor this grid is for, if it was built for one.
    pub fn floor(&self) -> Option<f32> {
        self.floor
    }

    /// True when the cell under `p` is inside the grid and walkable.
    pub fn walkable_at(&self, p: Vec3) -> bool {
        self.cell_of(p).is_some_and(|c| self.is_walkable(c))
    }

    /// True when the cell under `p` has a corner over a hole in the floor of
    /// this grid (see [`NavGrid::build_floor`]); false outside the grid.
    pub fn over_hole(&self, p: Vec3) -> bool {
        self.cell_of(p)
            .is_some_and(|(col, row)| self.holes[row * self.width + col])
    }

    /// Labels connected free cells. Legal diagonal steps have both side
    /// cells free, so cardinal connectivity answers the same question.
    fn label_regions(&mut self) {
        let width = self.width;
        self.regions.fill(0);
        let mut visit = Vec::new();
        for start in 0..self.blocked.len() {
            if self.blocked[start] || self.regions[start] != 0 {
                continue;
            }
            let region = start + 1;
            self.regions[start] = region;
            visit.push(start);
            while let Some(index) = visit.pop() {
                let cell = (index % width, index / width);
                for (dx, dz) in DIRECTIONS.into_iter().take(4) {
                    if let Some((x, z)) = self.step(cell, dx, dz) {
                        let next = z * width + x;
                        if self.regions[next] == 0 {
                            self.regions[next] = region;
                            visit.push(next);
                        }
                    }
                }
            }
        }
    }

    /// Walkable cell nearest to `p` (by x/z distance between cell centres and
    /// `p`), searching outward ring by ring; `None` if the grid has no
    /// walkable cell. Points outside the grid are clamped first.
    pub fn nearest_walkable(&self, p: Vec3) -> Option<Cell> {
        self.nearest_where(p, |c| self.is_walkable(c))
    }

    /// Like [`NavGrid::nearest_walkable`], but only among the cells a
    /// walker at `from` can reach: the connected part of the grid that
    /// holds the walkable cell nearest to `from`.
    pub fn nearest_reachable(&self, from: Vec3, p: Vec3) -> Option<Cell> {
        let region = |(x, z): Cell| self.regions[z * self.width + x];
        let home = region(self.nearest_walkable(from)?);
        self.nearest_where(p, |c| self.is_walkable(c) && region(c) == home)
    }

    /// True when `a` and `b` are both walkable and joined, so a walker
    /// in one can walk to the other.
    pub fn same_part(&self, a: Cell, b: Cell) -> bool {
        self.is_walkable(a)
            && self.is_walkable(b)
            && self.regions[a.1 * self.width + a.0] == self.regions[b.1 * self.width + b.0]
    }

    /// The cells whose centres lie within `radius` of `p` on the ground,
    /// row by row; only the square of cells round `p` is looked at.
    pub fn cells_within(&self, p: Vec3, radius: f32) -> impl Iterator<Item = Cell> + '_ {
        let index = |v: f32, origin: f32, count: usize| {
            floor_to_index((v - origin) / self.cell).min(count - 1)
        };
        let cols = index(p.x - radius, self.origin.x, self.width)
            ..=index(p.x + radius, self.origin.x, self.width);
        let rows = index(p.z - radius, self.origin.y, self.height)
            ..=index(p.z + radius, self.origin.y, self.height);
        let target = Vec2::new(p.x, p.z);
        rows.flat_map(move |row| cols.clone().map(move |col| (col, row)))
            .filter(move |&c| {
                let centre = self.center_of(c);
                Vec2::new(centre.x, centre.z).distance(target) <= radius
            })
    }

    /// The cell nearest to `p` among those that are `ok` (see
    /// [`NavGrid::nearest_walkable`]).
    fn nearest_where(&self, p: Vec3, ok: impl Fn(Cell) -> bool) -> Option<Cell> {
        let start_col = floor_to_index((p.x - self.origin.x) / self.cell).min(self.width - 1);
        let start_row = floor_to_index((p.z - self.origin.y) / self.cell).min(self.height - 1);
        let target = Vec2::new(p.x, p.z);
        let mut best: Option<(f32, Cell)> = None;
        for ring in 0..=self.width.max(self.height) {
            // No cell of this ring is closer than this to `p`.
            let lower = (to_f32(ring) - 1.0).max(0.0) * self.cell;
            if best.is_some_and(|(d2, _)| lower * lower > d2) {
                break;
            }
            for row in start_row.saturating_sub(ring)..=(start_row + ring).min(self.height - 1) {
                for col in start_col.saturating_sub(ring)..=(start_col + ring).min(self.width - 1) {
                    let on_ring = start_col.abs_diff(col).max(start_row.abs_diff(row)) == ring;
                    if !on_ring || !ok((col, row)) {
                        continue;
                    }
                    let c = self.center_of((col, row));
                    let d2 = Vec2::new(c.x, c.z).distance_squared(target);
                    if best.is_none_or(|(b, _)| d2 < b) {
                        best = Some((d2, (col, row)));
                    }
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// True when every cell touched by the straight x/z segment `a` to `b` is
    /// walkable (samples at most a quarter cell apart, both ends included).
    pub fn line_walkable(&self, a: Vec3, b: Vec3) -> bool {
        let length = Vec2::new(b.x - a.x, b.z - a.z).length();
        let steps = floor_to_index((length / (self.cell * 0.25)).ceil()).max(1);
        (0..=steps).all(|s| {
            let p = a.lerp(b, to_f32(s) / to_f32(steps));
            self.cell_of(p).is_some_and(|c| self.is_walkable(c))
        })
    }

    /// Finds a path with A* (8-connected, diagonal cost `sqrt(2)`, no corner
    /// cutting past blocked orthogonal neighbours, octile heuristic) from the
    /// nearest walkable cell of `from` to the nearest walkable cell of `to`.
    ///
    /// The waypoints lie at y = 0 and are smoothed by string pulling. The
    /// first waypoint is not the start. The last waypoint is `to` if its own
    /// cell is walkable, otherwise the centre of the snapped goal cell. When
    /// start and goal snap to the same cell the result is that last waypoint
    /// alone. Returns `None` when no path exists.
    pub fn find_path(&self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        let (start, origin) = self.snap(from)?;
        let (goal, target) = self.snap(to)?;
        let (cells, reached) = self.astar(start, goal, usize::MAX);
        reached.then(|| self.smooth(&cells, origin, target))
    }

    /// Starts the search of [`NavGrid::find_path_toward`] without expanding
    /// a cell; [`NavGrid::advance`] runs it and [`NavGrid::search_result`]
    /// reads it. A goal outside the walker's connected part of the grid is
    /// searched for at most [`UNREACHABLE_EXPANSIONS`] cells. Returns
    /// `None` only when the grid has no walkable cell.
    pub fn start_search(&self, from: Vec3, to: Vec3) -> Option<PathSearch> {
        let (start, origin) = self.snap(from)?;
        let (goal, target) = self.snap(to)?;
        let region = |(x, z)| self.regions[z * self.width + x];
        let limit = if region(start) == region(goal) {
            usize::MAX
        } else {
            UNREACHABLE_EXPANSIONS
        };
        Some(self.begin(start, goal, limit, (origin, target)))
    }

    /// Expands at most `budget` more cells of `search`; returns how many
    /// it expanded. A finished search expands none.
    pub fn advance(&self, search: &mut PathSearch, budget: usize) -> usize {
        let width = self.width;
        let flat = |c: Cell| c.1 * width + c.0;
        let goal = search.goal;
        let mut used = 0;
        while !search.done && used < budget {
            let Some(Node { index, f }) = search.open.pop() else {
                search.done = true;
                break;
            };
            let cell = (index % width, index / width);
            let left = octile(cell, goal);
            // A cheaper route pushed a replacement for this heap entry.
            if f > search.cost[index] + left {
                continue;
            }
            if (left, search.cost[index]) < (search.nearest.0, search.nearest.1) {
                search.nearest = (left, search.cost[index], index);
            }
            if cell == goal {
                search.done = true;
                break;
            }
            used += 1;
            search.expanded += 1;
            if search.expanded == search.limit {
                search.done = true;
            }
            for (dx, dz) in DIRECTIONS {
                let Some(next) = self.step(cell, dx, dz) else {
                    continue;
                };
                let diagonal = dx != 0 && dz != 0;
                if diagonal
                    && (self.step(cell, dx, 0).is_none() || self.step(cell, 0, dz).is_none())
                {
                    continue;
                }
                let total = search.cost[index] + if diagonal { SQRT_2 } else { 1.0 };
                let n = flat(next);
                if total < search.cost[n] {
                    search.cost[n] = total;
                    search.parent[n] = Some(index);
                    search.open.push(Node {
                        f: total + octile(next, goal),
                        index: n,
                    });
                }
            }
        }
        #[cfg(test)]
        search_probe::record(|work| work.expanded += used);
        used
    }

    /// The path of a finished search, as [`NavGrid::find_path_toward`]
    /// gives it; `None` while the search still has cells to expand.
    pub fn search_result(&self, search: &PathSearch) -> Option<(Vec<Vec3>, bool)> {
        if !search.done {
            return None;
        }
        let (cells, reached) = self.cells_of(search);
        let (origin, target) = search.ends;
        let end = if reached {
            target
        } else if cells.len() == 1 {
            origin
        } else {
            self.center_of(cells[cells.len() - 1])
        };
        Some((self.smooth(&cells, origin, end), reached))
    }

    /// Like [`NavGrid::find_path`], but when the goal cannot be reached the
    /// path ends at the centre of the best cell found within the search limit
    /// (by octile distance), or at the start when none is nearer.
    /// A walker so never leaves the walkable part of the grid it stands in.
    /// The flag tells whether the path reaches the goal. Returns `None` only
    /// when the grid has no walkable cell.
    pub fn find_path_toward(&self, from: Vec3, to: Vec3) -> Option<(Vec<Vec3>, bool)> {
        let mut search = self.start_search(from, to)?;
        self.advance(&mut search, usize::MAX);
        self.search_result(&search)
    }

    /// The smoothed waypoints along `cells`: from `origin` (not included)
    /// through the inner cell centres to `end`, with every waypoint dropped
    /// that a straight walkable line can skip.
    fn smooth(&self, cells: &[Cell], origin: Vec3, end: Vec3) -> Vec<Vec3> {
        if cells.len() < 2 {
            return vec![end];
        }
        let mut points = vec![origin];
        points.extend(cells[1..cells.len() - 1].iter().map(|&c| self.center_of(c)));
        points.push(end);
        let last = points.len() - 1;
        let mut path = Vec::new();
        let mut anchor = 0;
        while anchor < last {
            let mut reach = anchor + 1;
            while reach < last && self.line_walkable(points[anchor], points[reach + 1]) {
                reach += 1;
            }
            path.push(points[reach]);
            anchor = reach;
        }
        path
    }

    /// Nearest walkable cell to `p` and the point to use there: `p` itself
    /// (flattened to y = 0) if it lies in that cell, else the cell centre.
    fn snap(&self, p: Vec3) -> Option<(Cell, Vec3)> {
        let cell = self.nearest_walkable(p)?;
        let point = if self.cell_of(p) == Some(cell) {
            Vec3::new(p.x, 0.0, p.z)
        } else {
            self.center_of(cell)
        };
        Some((cell, point))
    }

    /// The walkable neighbour of `c` at the given offset, if any.
    fn step(&self, c: Cell, dx: isize, dz: isize) -> Option<Cell> {
        let next = (c.0.checked_add_signed(dx)?, c.1.checked_add_signed(dz)?);
        self.is_walkable(next).then_some(next)
    }

    /// A* over cells. Returns the cells from `start` to `goal` inclusive and
    /// `true`; when `goal` cannot be reached, the cells from `start` to the
    /// reached cell nearest to `goal` within `limit` expansions (by octile
    /// distance, the cheaper one on a tie) and `false`.
    fn astar(&self, start: Cell, goal: Cell, limit: usize) -> (Vec<Cell>, bool) {
        let ends = (self.center_of(start), self.center_of(goal));
        let mut search = self.begin(start, goal, limit, ends);
        self.advance(&mut search, usize::MAX);
        self.cells_of(&search)
    }

    /// A search from `start` to `goal` that may expand `limit` cells.
    fn begin(&self, start: Cell, goal: Cell, limit: usize, ends: (Vec3, Vec3)) -> PathSearch {
        let flat = start.1 * self.width + start.0;
        let mut cost = vec![f32::INFINITY; self.blocked.len()];
        cost[flat] = 0.0;
        #[cfg(test)]
        search_probe::record(|work| work.started += 1);
        PathSearch {
            goal,
            ends,
            limit,
            expanded: 0,
            cost,
            parent: vec![None; self.blocked.len()],
            open: BinaryHeap::from([Node {
                f: octile(start, goal),
                index: flat,
            }]),
            nearest: (octile(start, goal), 0.0, flat),
            done: limit == 0,
        }
    }

    /// The cells from the start to the goal, or to the reached cell nearest
    /// to it, and whether the goal was reached.
    fn cells_of(&self, search: &PathSearch) -> (Vec<Cell>, bool) {
        let width = self.width;
        let end = search.nearest.2;
        let reached = end == search.goal.1 * width + search.goal.0;
        #[cfg(test)]
        search_probe::record(|work| {
            work.runs += 1;
            work.unreachable += usize::from(!reached);
        });
        let mut cells: Vec<Cell> = std::iter::successors(Some(end), |&i| search.parent[i])
            .map(|i| (i % width, i / width))
            .collect();
        cells.reverse();
        (cells, reached)
    }
}

/// An A* search that can stop after any number of expanded cells and go on
/// later on the same grid ([`NavGrid::start_search`]).
#[derive(Debug, Clone)]
pub struct PathSearch {
    /// The goal cell.
    goal: Cell,
    /// The snapped start and goal points.
    ends: (Vec3, Vec3),
    /// Cells the search may expand in all.
    limit: usize,
    /// Cells expanded so far.
    expanded: usize,
    /// Cost so far per cell.
    cost: Vec<f32>,
    /// The cell each cell was reached from.
    parent: Vec<Option<usize>>,
    /// Open cells.
    open: BinaryHeap<Node>,
    /// Octile distance left, cost and index of the cell nearest the goal.
    nearest: (f32, f32, usize),
    /// No cell is left to expand.
    done: bool,
}

impl PathSearch {
    /// Cells expanded so far.
    pub fn expanded(&self) -> usize {
        self.expanded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::blueprint::practice_yard;

    /// Builds a 1 m grid from rows of text: `#` is a wall, anything else is
    /// free. Row 0 is z in 0..1 and column 0 is x in 0..1.
    fn grid_from(rows: &[&str]) -> NavGrid {
        let mut boxes = Vec::new();
        for (z, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if ch == '#' {
                    boxes.push(Aabb::from_center(
                        Vec3::new(to_f32(x) + 0.5, 1.0, to_f32(z) + 0.5),
                        Vec3::new(0.5, 1.0, 0.5),
                    ));
                }
            }
        }
        NavGrid::build(
            Vec2::ZERO,
            Vec2::new(to_f32(rows[0].chars().count()), to_f32(rows.len())),
            1.0,
            &boxes,
            0.0,
            0.3,
            1.8,
        )
    }

    /// The A* cells from `a` to `b`, or `None` when `b` cannot be reached.
    fn route(grid: &NavGrid, a: Cell, b: Cell) -> Option<Vec<Cell>> {
        let (cells, reached) = grid.astar(a, b, usize::MAX);
        reached.then_some(cells)
    }

    fn at(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 0.0, z)
    }

    fn wall_box(min: Vec3, max: Vec3) -> Aabb {
        Aabb { min, max }
    }

    fn length(from: Vec3, path: &[Vec3]) -> f32 {
        let mut total = 0.0;
        let mut prev = from;
        for p in path {
            total += prev.distance(*p);
            prev = *p;
        }
        total
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn build_blocks_only_cells_under_a_wall() {
        let grid = NavGrid::build(
            Vec2::ZERO,
            Vec2::new(5.0, 5.0),
            1.0,
            &[wall_box(Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 2.0, 4.0))],
            0.0,
            0.3,
            1.8,
        );
        assert_eq!((grid.width(), grid.height()), (5, 5));
        for col in 0..5 {
            for row in 0..5 {
                assert_eq!(
                    grid.is_walkable((col, row)),
                    !(col == 2 && row < 4),
                    "cell {col},{row}"
                );
            }
        }
    }

    #[test]
    fn build_rounds_the_size_up_and_keeps_one_cell() {
        let grid = NavGrid::build(Vec2::ZERO, Vec2::new(2.5, 0.2), 1.0, &[], 0.0, 0.3, 1.8);
        assert_eq!((grid.width(), grid.height()), (3, 1));
        let tiny = NavGrid::build(Vec2::ZERO, Vec2::ZERO, 1.0, &[], 0.0, 0.3, 1.8);
        assert_eq!((tiny.width(), tiny.height()), (1, 1));
        assert!(near(tiny.cell_size(), 1.0));
    }

    #[test]
    fn radius_grows_the_blocked_area() {
        let grid = NavGrid::build(
            Vec2::ZERO,
            Vec2::new(5.0, 5.0),
            1.0,
            &[wall_box(Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 2.0, 4.0))],
            0.5,
            0.3,
            1.8,
        );
        for col in 0..5 {
            for row in 0..5 {
                assert_eq!(
                    grid.is_walkable((col, row)),
                    !(1..=3).contains(&col),
                    "cell {col},{row}"
                );
            }
        }
    }

    #[test]
    fn boxes_outside_the_walking_height_are_ignored() {
        let build = |lo: f32, hi: f32| {
            NavGrid::build(
                Vec2::ZERO,
                Vec2::new(1.0, 1.0),
                1.0,
                &[wall_box(Vec3::new(0.0, lo, 0.0), Vec3::new(1.0, hi, 1.0))],
                0.0,
                0.3,
                1.8,
            )
        };
        assert!(build(-1.0, 0.0).is_walkable((0, 0)), "ground slab");
        assert!(build(0.0, 0.3).is_walkable((0, 0)), "decal up to low_y");
        assert!(build(1.8, 3.0).is_walkable((0, 0)), "roof from high_y");
        assert!(!build(0.0, 0.5).is_walkable((0, 0)), "low crate");
        assert!(!build(1.0, 1.8).is_walkable((0, 0)), "hanging beam");
        assert!(!build(-1.0, 3.0).is_walkable((0, 0)), "full pillar");
    }

    #[test]
    fn cell_of_and_center_of_round_trip() {
        let grid = NavGrid::build(
            Vec2::new(-2.0, -3.0),
            Vec2::new(2.0, 3.0),
            1.0,
            &[],
            0.0,
            0.3,
            1.8,
        );
        assert_eq!((grid.width(), grid.height()), (4, 6));
        assert_eq!(grid.cell_of(Vec3::new(-2.0, 5.0, -3.0)), Some((0, 0)));
        assert_eq!(grid.cell_of(at(1.9, 2.9)), Some((3, 5)));
        assert_eq!(grid.center_of((0, 0)), at(-1.5, -2.5));
        assert_eq!(grid.center_of((3, 5)), at(1.5, 2.5));
        for col in 0..4 {
            for row in 0..6 {
                assert_eq!(grid.cell_of(grid.center_of((col, row))), Some((col, row)));
            }
        }
    }

    #[test]
    fn cell_of_is_none_outside_the_grid() {
        let grid = NavGrid::build(
            Vec2::new(-2.0, -3.0),
            Vec2::new(2.0, 3.0),
            1.0,
            &[],
            0.0,
            0.3,
            1.8,
        );
        assert_eq!(grid.cell_of(at(-2.1, 0.0)), None);
        assert_eq!(grid.cell_of(at(0.0, -3.1)), None);
        assert_eq!(grid.cell_of(at(2.0, 0.0)), None);
        assert_eq!(grid.cell_of(at(0.0, 3.0)), None);
        assert_eq!(grid.cell_of(at(0.0, 2.99)), Some((2, 5)));
    }

    #[test]
    fn is_walkable_is_false_out_of_range() {
        let grid = grid_from(&["...", "..."]);
        assert!(grid.is_walkable((2, 1)));
        assert!(!grid.is_walkable((3, 0)));
        assert!(!grid.is_walkable((0, 2)));
    }

    #[test]
    fn nearest_walkable_returns_a_free_cell_itself() {
        let grid = grid_from(&["...", "..."]);
        assert_eq!(grid.nearest_walkable(at(1.5, 1.5)), Some((1, 1)));
    }

    #[test]
    fn nearest_walkable_leaves_a_blocked_cell() {
        let grid = grid_from(&[".#.", ".#.", "..."]);
        // Cell (1,0) is blocked; (0,0) and (2,0) tie, the first in scan order wins.
        assert_eq!(grid.nearest_walkable(at(1.5, 0.5)), Some((0, 0)));
        assert_eq!(grid.nearest_walkable(at(1.9, 0.5)), Some((2, 0)));
    }

    #[test]
    fn nearest_walkable_prefers_a_closer_cell_in_a_later_ring() {
        let grid = grid_from(&["#####", "#####", "#####", "#####", "#####"]);
        assert_eq!(grid.nearest_walkable(at(2.5, 2.5)), None);
        let grid = grid_from(&["#####", "#####", ".####", "###.#", "#####"]);
        // The diagonal cell (3,3) is in ring 1 but farther than (0,2) in ring 2.
        assert_eq!(grid.nearest_walkable(at(2.05, 2.05)), Some((0, 2)));
    }

    #[test]
    fn nearest_walkable_clamps_points_outside_the_grid() {
        let grid = grid_from(&["..#..", "..#..", "..#.."]);
        assert_eq!(grid.nearest_walkable(at(-10.0, 10.0)), Some((0, 2)));
        assert_eq!(grid.nearest_walkable(at(10.0, -10.0)), Some((4, 0)));
    }

    #[test]
    fn nearest_reachable_stays_in_the_walkers_part_of_the_grid() {
        let grid = grid_from(&["..#..", "..#..", "..#.."]);
        // Across the wall lies the nearer cell; from the west it is not his.
        let p = at(2.6, 1.5);
        assert_eq!(grid.nearest_walkable(p), Some((3, 1)));
        assert_eq!(grid.nearest_reachable(at(0.5, 0.5), p), Some((1, 1)));
        assert_eq!(grid.nearest_reachable(at(4.5, 2.5), p), Some((3, 1)));
        // A walker on the wall belongs to the part nearest to him.
        assert_eq!(
            grid.nearest_reachable(at(2.4, 0.5), at(4.9, 0.5)),
            Some((1, 0))
        );
        let walled = grid_from(&["##", "##"]);
        assert_eq!(walled.nearest_reachable(at(0.5, 0.5), at(1.5, 1.5)), None);
    }

    #[test]
    fn nearest_walkable_is_none_when_everything_is_blocked() {
        let grid = grid_from(&["##", "##"]);
        assert_eq!(grid.nearest_walkable(at(0.5, 0.5)), None);
        assert_eq!(grid.find_path(at(0.5, 0.5), at(1.5, 1.5)), None);
    }

    #[test]
    fn line_walkable_accepts_a_free_line() {
        let grid = grid_from(&["....", "....", "...."]);
        assert!(grid.line_walkable(at(0.5, 0.5), at(3.5, 2.5)));
        assert!(grid.line_walkable(at(1.5, 1.5), at(1.5, 1.5)));
    }

    #[test]
    fn line_walkable_rejects_walls_and_the_outside() {
        let grid = grid_from(&["..#..", ".....", "....."]);
        assert!(!grid.line_walkable(at(0.5, 0.5), at(4.5, 0.5)));
        assert!(!grid.line_walkable(at(0.5, 1.5), at(5.5, 1.5)));
        assert!(!grid.line_walkable(at(-0.5, 1.5), at(2.5, 1.5)));
        assert!(!grid.line_walkable(at(0.5, 1.5), at(0.5, 3.5)));
    }

    #[test]
    fn find_path_on_an_open_grid_is_a_single_waypoint() {
        let grid = grid_from(&[".....", ".....", ".....", ".....", "....."]);
        let goal = Vec3::new(4.5, 3.0, 4.5);
        assert_eq!(grid.find_path(at(0.5, 0.5), goal), Some(vec![at(4.5, 4.5)]));
    }

    #[test]
    fn find_path_toward_an_unreachable_goal_ends_at_the_nearest_reachable_cell() {
        // A closed room in the east: its inside cannot be reached.
        let grid = grid_from(&["....###", "....#.#", "....###"]);
        let from = at(0.5, 1.5);
        let inside = at(5.5, 1.5);
        assert_eq!(grid.find_path(from, inside), None);
        assert_eq!(
            grid.find_path_toward(from, inside),
            Some((vec![at(3.5, 1.5)], false))
        );
        // A reachable goal gives the same path as `find_path`.
        let open = at(3.5, 0.5);
        assert_eq!(
            grid.find_path_toward(from, open).map(|(p, _)| p),
            grid.find_path(from, open)
        );
        assert_eq!(grid.find_path_toward(from, open), Some((vec![open], true)));
        // Already as near as it gets: the walker stays where it stands.
        let corner = at(3.2, 1.4);
        assert_eq!(
            grid.find_path_toward(corner, inside),
            Some((vec![corner], false))
        );
        // No walkable cell at all: no path.
        let solid = grid_from(&["#"]);
        assert_eq!(solid.find_path_toward(from, inside), None);
    }

    #[test]
    fn a_search_resumed_in_slices_finds_the_same_path() {
        let grid = grid_from(&[
            "......#...",
            ".####.#.#.",
            ".#....#.#.",
            ".#.####.#.",
            "...#.....#",
        ]);
        let from = at(0.5, 0.5);
        for goal in [at(9.5, 0.5), at(4.5, 4.5), at(7.5, 0.5)] {
            let whole = grid.find_path_toward(from, goal);
            for slice in [1, 3, 7] {
                let mut search = grid.start_search(from, goal).unwrap();
                let mut used = 0;
                let mut slices = 0;
                let found = loop {
                    if let Some(found) = grid.search_result(&search) {
                        break found;
                    }
                    let step = grid.advance(&mut search, slice);
                    assert!(step <= slice);
                    used += step;
                    slices += 1;
                };
                assert_eq!(Some(found), whole, "goal {goal}, slice {slice}");
                assert_eq!(used, search.expanded());
                assert!(slices >= used.div_ceil(slice));
                // A finished search expands nothing more.
                assert_eq!(grid.advance(&mut search, slice), 0);
            }
        }
        // A grid without a walkable cell has no search.
        assert!(grid_from(&["#"]).start_search(from, from).is_none());
    }

    #[test]
    fn rebuild_tells_whether_a_cell_changed() {
        let mut grid = grid_from(&["....", "...."]);
        assert!(grid.walkable_at(at(1.5, 0.5)));
        assert!(!grid.walkable_at(at(9.5, 0.5)), "outside the grid");
        let door = [wall_box(Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 2.0))];
        assert!(grid.rebuild(&door));
        assert!(!grid.walkable_at(at(1.5, 0.5)));
        assert!(!grid.rebuild(&door), "the same boxes change nothing");
        // The regions follow: the two halves are cut apart.
        assert!(!grid.find_path_toward(at(0.5, 0.5), at(3.5, 0.5)).unwrap().1);
        assert!(grid.rebuild(&[]));
        assert!(grid.find_path_toward(at(0.5, 0.5), at(3.5, 0.5)).unwrap().1);
    }

    #[test]
    fn a_search_for_a_disconnected_goal_expands_at_most_1024_cells() {
        let grid = grid_from(&[&format!("{}#.", ".".repeat(1_200))]);
        let from = at(0.5, 0.5);
        let reachable = at(1_199.5, 0.5);
        let disconnected = at(1_201.5, 0.5);
        for (goal, end, reached, expanded) in [
            (reachable, reachable, true, 1_199),
            (disconnected, at(1_023.5, 0.5), false, 1_024),
        ] {
            search_probe::SEARCH.set(Some(search_probe::Work::default()));
            let result = grid.find_path_toward(from, goal);
            let work = search_probe::SEARCH.take().unwrap();
            assert_eq!(work.expanded, expanded, "goal {goal}");
            assert_eq!(work.runs, 1);
            assert_eq!(work.unreachable, usize::from(!reached));
            assert_eq!(result, Some((vec![end], reached)));
        }
    }

    #[test]
    fn find_path_goes_around_a_wall() {
        let grid = grid_from(&["...#...", "...#...", "...#...", "...#...", "......."]);
        let from = at(0.5, 0.5);
        let to = at(6.5, 0.5);
        let path = grid.find_path(from, to).expect("path");
        assert_eq!(path, vec![at(2.5, 4.5), at(4.5, 4.5), at(6.5, 0.5)]);
        assert_eq!(path.last(), Some(&to));
        let mut prev = from;
        for p in &path {
            assert!(grid.line_walkable(prev, *p), "{prev} to {p}");
            prev = *p;
        }
        // Shorter than the unsmoothed walk along the cell centres.
        assert!(length(from, &path) < 12.0);
    }

    #[test]
    fn astar_does_not_cut_a_corner_between_two_walls() {
        let grid = grid_from(&[".#", "#."]);
        assert_eq!(route(&grid, (0, 0), (1, 1)), None);
        assert_eq!(grid.find_path(at(0.5, 0.5), at(1.5, 1.5)), None);
        let grid = grid_from(&["#.", ".#"]);
        assert_eq!(route(&grid, (1, 0), (0, 1)), None);
    }

    #[test]
    fn astar_does_not_cut_a_corner_past_one_wall() {
        let blocked_below = grid_from(&["..", "#."]);
        assert_eq!(
            route(&blocked_below, (0, 0), (1, 1)),
            Some(vec![(0, 0), (1, 0), (1, 1)])
        );
        let blocked_right = grid_from(&["#.", ".."]);
        assert_eq!(
            route(&blocked_right, (1, 0), (0, 1)),
            Some(vec![(1, 0), (1, 1), (0, 1)])
        );
        let free_right = grid_from(&[".#", ".."]);
        assert_eq!(
            route(&free_right, (0, 0), (1, 1)),
            Some(vec![(0, 0), (0, 1), (1, 1)])
        );
    }

    #[test]
    fn astar_takes_diagonals_on_open_ground() {
        let grid = grid_from(&["...", "...", "..."]);
        assert_eq!(
            route(&grid, (0, 0), (2, 2)),
            Some(vec![(0, 0), (1, 1), (2, 2)])
        );
        assert_eq!(
            route(&grid, (2, 0), (0, 0)),
            Some(vec![(2, 0), (1, 0), (0, 0)])
        );
        assert_eq!(route(&grid, (1, 1), (1, 1)), Some(vec![(1, 1)]));
    }

    #[test]
    fn astar_walks_around_a_block() {
        // Only the top row is open; the diagonals next to the block are cut off.
        let grid = grid_from(&["....", ".##.", "####"]);
        assert_eq!(
            route(&grid, (0, 1), (3, 1)),
            Some(vec![(0, 1), (0, 0), (1, 0), (2, 0), (3, 0), (3, 1)])
        );
    }

    #[test]
    fn find_path_is_none_when_a_wall_splits_the_grid() {
        let grid = grid_from(&["..#..", "..#..", "..#.."]);
        assert_eq!(grid.find_path(at(0.5, 0.5), at(4.5, 2.5)), None);
    }

    #[test]
    fn find_path_is_none_for_a_walled_in_goal() {
        let grid = grid_from(&[".....", ".###.", ".#.#.", ".###.", "....."]);
        assert_eq!(grid.find_path(at(0.5, 0.5), at(2.5, 2.5)), None);
    }

    #[test]
    fn find_path_snaps_a_goal_inside_a_wall() {
        let grid = grid_from(&[".....", "..#..", "....."]);
        let path = grid.find_path(at(0.5, 0.5), at(2.5, 1.5)).expect("path");
        assert_eq!(path, vec![at(2.5, 0.5)]);
    }

    #[test]
    fn find_path_snaps_a_start_inside_a_wall() {
        let grid = grid_from(&[".....", "..#..", "....."]);
        let path = grid.find_path(at(2.5, 1.5), at(4.5, 0.5)).expect("path");
        assert_eq!(path, vec![at(4.5, 0.5)]);
    }

    #[test]
    fn find_path_in_the_same_cell_returns_only_the_goal() {
        let grid = grid_from(&["...", "..."]);
        assert_eq!(
            grid.find_path(at(0.2, 0.2), Vec3::new(0.8, 5.0, 0.7)),
            Some(vec![at(0.8, 0.7)])
        );
        let walled = grid_from(&[".#.", "..."]);
        assert_eq!(
            walled.find_path(at(0.2, 0.2), at(1.5, 0.5)),
            Some(vec![at(0.5, 0.5)])
        );
    }

    #[test]
    fn rebuild_opens_a_path_when_a_door_box_is_removed() {
        let wall_a = wall_box(Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 2.0, 1.0));
        let door = wall_box(Vec3::new(2.0, 0.0, 1.0), Vec3::new(3.0, 2.0, 2.0));
        let wall_b = wall_box(Vec3::new(2.0, 0.0, 2.0), Vec3::new(3.0, 2.0, 3.0));
        let mut grid = NavGrid::build(
            Vec2::ZERO,
            Vec2::new(5.0, 3.0),
            1.0,
            &[wall_a, door, wall_b],
            0.0,
            0.3,
            1.8,
        );
        let (from, to) = (at(0.5, 1.5), at(4.5, 1.5));
        assert_eq!(grid.find_path(from, to), None);
        assert!(!grid.is_walkable((2, 1)));
        grid.rebuild(&[wall_a, wall_b]);
        assert!(grid.is_walkable((2, 1)));
        assert_eq!(grid.find_path(from, to), Some(vec![to]));
        grid.rebuild(&[wall_a, door, wall_b]);
        assert!(!grid.is_walkable((2, 1)));
        assert_eq!(grid.find_path(from, to), None);
    }

    #[test]
    fn find_path_is_deterministic() {
        let grid = grid_from(&["......", ".####.", "......", ".####.", "......"]);
        let first = grid.find_path(at(0.5, 0.5), at(5.5, 4.5));
        assert!(first.is_some());
        for _ in 0..3 {
            assert_eq!(grid.find_path(at(0.5, 0.5), at(5.5, 4.5)), first);
        }
        assert_eq!(grid.clone(), grid);
    }

    #[test]
    fn node_orders_by_cost_then_index() {
        let cheap = Node { f: 1.0, index: 5 };
        let dear = Node { f: 2.0, index: 1 };
        let same = Node { f: 1.0, index: 6 };
        assert!(cheap > dear, "smaller cost pops first");
        assert!(cheap > same, "smaller index pops first on a tie");
        assert_eq!(cheap, Node { f: 1.0, index: 5 });
        assert_eq!(cheap.partial_cmp(&dear), Some(Ordering::Greater));
    }

    #[test]
    fn octile_counts_diagonal_steps_once() {
        assert!(near(octile((0, 0), (3, 3)), 3.0 * SQRT_2));
        assert!(near(octile((0, 0), (4, 1)), 3.0 + SQRT_2));
        assert!(near(octile((2, 2), (2, 2)), 0.0));
    }

    fn yard_grid(cell: f32) -> NavGrid {
        NavGrid::build(
            Vec2::new(-20.0, -15.0),
            Vec2::new(20.0, 15.0),
            cell,
            &practice_yard().colliders(),
            0.3,
            0.3,
            1.8,
        )
    }

    fn assert_walkable_path(grid: &NavGrid, from: Vec3, to: Vec3) {
        let path = grid.find_path(from, to).expect("path");
        assert_eq!(path.last(), Some(&to));
        let mut prev = from;
        for p in &path {
            let cell = grid.cell_of(*p).expect("inside the grid");
            assert!(grid.is_walkable(cell), "waypoint {p}");
            assert!(grid.line_walkable(prev, *p), "{prev} to {p}");
            prev = *p;
        }
    }

    #[test]
    fn practice_yard_path_crosses_the_open_yard() {
        let grid = yard_grid(0.5);
        assert_eq!((grid.width(), grid.height()), (80, 60));
        assert_walkable_path(&grid, at(-9.5, 4.0), at(14.5, -3.0));
    }

    #[test]
    fn practice_yard_path_enters_the_hut_through_its_door() {
        // The door is 1.2 m wide; with a 0.3 m radius only 0.6 m stay free,
        // which a 0.5 m grid cannot represent, so this needs finer cells.
        let grid = yard_grid(0.25);
        assert_walkable_path(&grid, at(0.0, 12.0), at(-16.0, -12.0));
        assert!(
            !yard_grid(0.5).is_walkable(yard_grid(0.5).cell_of(at(-16.25, -9.1)).expect("cell"))
        );
    }

    #[test]
    fn a_floor_grid_blocks_holes_over_a_lower_floor_and_keeps_open_ground() {
        // 0.5 m cells over x 0..10, z 0..2. The ground floor (top 0) runs
        // from x 0 to 8; the upper floor (top 4) only from x 0 to 4, so it
        // has a hole over x 4..8. Beyond x 8 nothing lies below: open ground.
        let ground = wall_box(Vec3::new(0.0, -0.2, 0.0), Vec3::new(8.0, 0.0, 2.0));
        let upper = wall_box(Vec3::new(0.0, 3.5, 0.0), Vec3::new(4.0, 4.0, 2.0));
        // A desk on the upper floor, and a crate on the ground floor under it.
        let desk = wall_box(Vec3::new(1.0, 4.0, 0.0), Vec3::new(1.5, 4.8, 2.0));
        let crate_box = wall_box(Vec3::new(2.5, 0.0, 0.0), Vec3::new(3.0, 1.5, 2.0));
        let boxes = [ground, upper, desk, crate_box];
        let build = |floor: f32, boxes: &[Aabb]| {
            NavGrid::build_floor(
                Vec2::ZERO,
                Vec2::new(10.0, 2.0),
                0.5,
                boxes,
                0.0,
                floor,
                0.3,
                1.8,
            )
        };
        let up = build(4.0, &boxes);
        assert_eq!(up.floor(), Some(4.0));
        let free = |g: &NavGrid, x: f32| g.walkable_at(Vec3::new(x, 0.0, 1.0));
        assert!(free(&up, 0.75), "on the upper floor");
        assert!(!free(&up, 1.25), "his own desk");
        assert!(free(&up, 2.75), "over the crate below");
        assert!(!free(&up, 4.25), "over the hole");
        assert!(!free(&up, 7.75), "over the hole");
        assert!(free(&up, 8.25), "open ground with nothing below");
        // Only the hole counts as one: not the desk, not the open ground,
        // not a point beside the grid.
        let hole = |g: &NavGrid, x: f32| g.over_hole(Vec3::new(x, 0.0, 1.0));
        assert!(hole(&up, 4.25));
        assert!(hole(&up, 7.75));
        assert!(!hole(&up, 1.25));
        assert!(!hole(&up, 0.75));
        assert!(!hole(&up, 8.25));
        assert!(!hole(&up, 10.5));
        // The ground floor: the crate blocks, the desk above does not.
        let down = build(0.0, &boxes);
        assert!(free(&down, 1.25), "under the desk");
        assert!(!free(&down, 2.75), "the crate");
        assert!(free(&down, 6.0), "the floor under the hole");
        // A plain grid knows no floor and no holes.
        let plain = NavGrid::build(Vec2::ZERO, Vec2::new(10.0, 2.0), 0.5, &boxes, 0.0, 4.3, 5.8);
        assert_eq!(plain.floor(), None);
        assert!(free(&plain, 6.0));
        assert!(!hole(&plain, 6.0));
        assert!(!hole(&down, 6.0));
        // Taking the upper floor away makes the whole span a hole there.
        let mut changing = up.clone();
        assert!(changing.rebuild(&[ground, desk, crate_box]));
        assert!(!free(&changing, 0.75));
        assert!(hole(&changing, 0.75));
        assert!(!changing.rebuild(&[ground, desk, crate_box]), "no change");
    }

    #[test]
    fn a_cell_with_one_corner_over_a_hole_is_blocked() {
        // Quarter-metre cells centred on the quarter-metre lattice (x from
        // -0.125). West of x 0.25 a well down to a cellar; east of it the
        // floor; south of z 1 the floor runs over the well as well.
        let cellar = wall_box(Vec3::new(-2.0, -3.2, 0.0), Vec3::new(2.0, -3.0, 2.0));
        let floor = wall_box(Vec3::new(0.25, -0.2, 0.0), Vec3::new(2.0, 0.0, 2.0));
        let bridge = wall_box(Vec3::new(-2.0, -0.2, 1.0), Vec3::new(0.25, 0.0, 2.0));
        let grid = NavGrid::build_floor(
            Vec2::new(-0.125, -0.125),
            Vec2::new(1.875, 1.875),
            0.25,
            &[cellar, floor, bridge],
            0.0,
            0.0,
            0.3,
            1.8,
        );
        let hole = |x: f32, z: f32| grid.over_hole(Vec3::new(x, 0.0, z));
        // The cell centred on the edge (x 0.125 to 0.375): two corners lie
        // over the well, so the whole cell counts as the hole.
        assert!(hole(0.25, 0.5) && !grid.walkable_at(Vec3::new(0.25, 0.0, 0.5)));
        assert!(hole(0.0, 0.5), "wholly over the well");
        // Every corner on the floor: free, though the cellar lies below.
        assert!(!hole(0.5, 0.5) && grid.walkable_at(Vec3::new(0.5, 0.0, 0.5)));
        // The row centred on z 1 (z 0.875 to 1.125): its north corners lie
        // over the well, its south ones over the floor that bridges it.
        assert!(hole(0.0, 1.0));
        // Wholly on the bridge: free.
        assert!(!hole(0.0, 1.25));
    }

    #[test]
    fn a_box_counts_for_the_cells_whose_centres_it_covers() {
        let grid = NavGrid::build(Vec2::ZERO, Vec2::new(4.0, 4.0), 1.0, &[], 0.0, 0.3, 1.8);
        let cells =
            |min: Vec3, max: Vec3| grid.points_within(&wall_box(min, max), Vec2::splat(0.5));
        // Centres at 0.5, 1.5, 2.5 and 3.5.
        assert_eq!(cells(at(0.4, 0.4), at(1.6, 1.4)), (0..2, 0..1));
        assert_eq!(cells(at(0.6, 0.6), at(1.4, 1.4)), (1..1, 1..1), "none");
        // Partly or wholly outside the grid: clamped to it.
        assert_eq!(cells(at(-5.0, 3.0), at(0.5, 9.0)), (0..1, 3..4));
        assert_eq!(cells(at(9.0, -9.0), at(12.0, -5.0)), (4..4, 0..0));
        // The far corner of each cell, a millimetre inside it: a box up to
        // x 2 holds that corner of the first two columns only.
        let far = Vec2::splat(1.0 - CORNER_INSET);
        let corners = grid.points_within(&wall_box(at(0.0, 0.0), at(2.0, 1.0)), far);
        assert_eq!(corners, (0..2, 0..1));
    }
}
