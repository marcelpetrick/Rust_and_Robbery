// SPDX-License-Identifier: GPL-3.0-or-later
//! Reachability checks for [`Layout`]s.
//!
//! The level is sampled on a grid of [`CELL`]-sized squares, one grid per
//! floor height. A cell is walkable when a floor slab lies under it and no
//! blocking piece fills the body space above it. Neighbours connect in four
//! directions only, so a flood fill cannot slip through the corner of a wall.
//! Stairs, climbs, windows, hatches and one-sided doors are explicit
//! [`Link`]s between two walkable points.

use std::collections::HashMap;
use std::fmt;

use crate::light::{Aabb, AabbOccluders, Occlusion};
use crate::math::V3;

use super::layout::{DoorAccess, ItemRole, Layout, Link, Piece, PieceKind, RouteDef};

/// Grid cell size in metres.
pub const CELL: f32 = 0.5;
/// Pieces must reach above this height over the floor to block a person.
pub const BODY_LOW: f32 = 0.4;
/// Pieces must start below this height over the floor to block a person.
pub const BODY_HIGH: f32 = 1.7;
/// How far (horizontally) a person reaches to take an item.
pub const GRAB_REACH: f32 = 1.2;
/// Eye height over the floor of a person who reaches for an item (m).
pub const GRAB_EYE: f32 = 1.6;
/// Items up to this height over the floor can be taken.
pub const GRAB_HEIGHT: f32 = 2.0;
/// Link ends must lie within this horizontal distance of the link's piece.
pub const LINK_REACH: f32 = 3.0;
/// Heights closer than this count as equal.
const HEIGHT_EPS: f32 = 0.01;
/// A feet position may be this far above or below its floor.
const FEET_TOL: f32 = 0.05;

/// What a grid cell is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// Nothing to stand on, or something in the way.
    Blocked,
    /// Free floor.
    Open,
    /// A doorway.
    Door(DoorAccess),
}

/// Which links a flood fill may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links<'a> {
    /// Every link of the layout.
    All,
    /// Only links with these ids.
    Only(&'a [&'static str]),
}

impl Links<'_> {
    fn allows(self, id: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(ids) => ids.contains(&id),
        }
    }
}

/// The walkable grid of a layout, one layer per floor height.
#[derive(Debug, Clone, PartialEq)]
pub struct NavGrid {
    min_x: f32,
    min_z: f32,
    nx: usize,
    nz: usize,
    floors: Vec<f32>,
    cells: Vec<Cell>,
    /// The boxes of the blocking pieces, walls without their doorways cut.
    solids: AabbOccluders,
}

impl NavGrid {
    /// Samples the layout.
    pub fn new(layout: &Layout) -> Self {
        let min_x = layout.bounds.min.x;
        let min_z = layout.bounds.min.z;
        let nx = ((layout.bounds.max.x - min_x) / CELL).ceil() as usize;
        let nz = ((layout.bounds.max.z - min_z) / CELL).ceil() as usize;
        let mut floors: Vec<f32> = Vec::new();
        for piece in &layout.pieces {
            if matches!(piece.kind, PieceKind::Floor(_))
                && !floors.iter().any(|h| (h - piece.max.y).abs() < HEIGHT_EPS)
            {
                floors.push(piece.max.y);
            }
        }
        floors.sort_by(f32::total_cmp);
        let mut cells = Vec::with_capacity(floors.len() * nx * nz);
        for &h in &floors {
            for k in 0..nz {
                for i in 0..nx {
                    let x = min_x + (i as f32 + 0.5) * CELL;
                    let z = min_z + (k as f32 + 0.5) * CELL;
                    cells.push(classify(layout, x, z, h));
                }
            }
        }
        let blocking = layout.pieces.iter().filter(|p| p.kind.blocks());
        Self {
            min_x,
            min_z,
            nx,
            nz,
            floors,
            cells,
            solids: AabbOccluders(blocking.map(|p| Aabb::new(p.min, p.max)).collect()),
        }
    }

    /// Distinct floor heights, lowest first.
    pub fn floors(&self) -> &[f32] {
        &self.floors
    }

    /// The cell with this node index.
    pub fn cell(&self, node: usize) -> Cell {
        self.cells[node]
    }

    /// Centre of a node's cell at its floor height.
    pub fn center(&self, node: usize) -> V3 {
        let layer = self.nx * self.nz;
        let f = node / layer;
        let rest = node % layer;
        let (k, i) = (rest / self.nx, rest % self.nx);
        V3::new(
            self.min_x + (i as f32 + 0.5) * CELL,
            self.floors[f],
            self.min_z + (k as f32 + 0.5) * CELL,
        )
    }

    fn column(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let fi = ((x - self.min_x) / CELL).floor();
        let fk = ((z - self.min_z) / CELL).floor();
        let inside = fi >= 0.0 && fk >= 0.0 && fi < self.nx as f32 && fk < self.nz as f32;
        inside.then_some((fi as usize, fk as usize))
    }

    fn node(&self, f: usize, i: usize, k: usize) -> usize {
        (f * self.nz + k) * self.nx + i
    }

    /// The free floor node under a feet position, if any.
    pub fn node_at(&self, feet: V3) -> Option<usize> {
        let layer = self
            .floors
            .iter()
            .position(|h| (h - feet.y).abs() < FEET_TOL)?;
        let (i, k) = self.column(feet.x, feet.z)?;
        let node = self.node(layer, i, k);
        (self.cells[node] == Cell::Open).then_some(node)
    }

    /// Free floor nodes from which a person can take an item at `p`: within
    /// reach, and with no blocking piece between the eyes and the item. A
    /// wall counts as a whole here, so nobody reaches through a doorway.
    pub fn grab_nodes(&self, p: V3) -> Vec<usize> {
        let mut out = Vec::new();
        let Some((ci, ck)) = self.column(p.x, p.z) else {
            return out;
        };
        // Cells whose centre can lie within reach: the item may sit anywhere
        // in its own cell, so this is a little generous; the exact distance
        // test below decides.
        let r = (GRAB_REACH / CELL).ceil() as usize;
        for (f, h) in self.floors.iter().enumerate() {
            let above = p.y - h;
            if !(-HEIGHT_EPS..=GRAB_HEIGHT).contains(&above) {
                continue;
            }
            for k in ck.saturating_sub(r)..=(ck + r).min(self.nz - 1) {
                for i in ci.saturating_sub(r)..=(ci + r).min(self.nx - 1) {
                    let n = self.node(f, i, k);
                    let c = self.center(n);
                    if self.cells[n] == Cell::Open
                        && (c.x - p.x).hypot(c.z - p.z) <= GRAB_REACH
                        && !self.solids.blocked(c + V3::new(0.0, GRAB_EYE, 0.0), p)
                    {
                        out.push(n);
                    }
                }
            }
        }
        out
    }

    /// Free floor nodes inside a zone.
    pub fn zone_nodes(&self, zone: &Aabb) -> Vec<usize> {
        (0..self.cells.len())
            .filter(|&n| {
                let c = self.center(n);
                self.cells[n] == Cell::Open
                    && zone.min.x < c.x
                    && c.x < zone.max.x
                    && zone.min.z < c.z
                    && c.z < zone.max.z
                    && zone.min.y <= c.y
                    && c.y <= zone.max.y
            })
            .collect()
    }

    fn passable(cell: Cell, keys: &[&str]) -> bool {
        match cell {
            Cell::Blocked | Cell::Door(DoorAccess::Link) => false,
            Cell::Open | Cell::Door(DoorAccess::Open) => true,
            Cell::Door(DoorAccess::Key(k)) => keys.contains(&k),
        }
    }

    /// Every node reachable from `starts` using the allowed links and keys.
    pub fn flood(
        &self,
        links: &[Link],
        starts: &[usize],
        allowed: Links<'_>,
        keys: &[&str],
    ) -> Reach {
        let mut jumps: HashMap<usize, Vec<usize>> = HashMap::new();
        for link in links.iter().filter(|l| allowed.allows(l.id)) {
            if let (Some(a), Some(b)) = (self.node_at(link.from), self.node_at(link.to)) {
                jumps.entry(a).or_default().push(b);
                if !link.one_way {
                    jumps.entry(b).or_default().push(a);
                }
            }
        }
        let mut seen = vec![false; self.cells.len()];
        let mut queue: Vec<usize> = Vec::new();
        for &s in starts {
            if !seen[s] {
                seen[s] = true;
                queue.push(s);
            }
        }
        while let Some(n) = queue.pop() {
            let layer = self.nx * self.nz;
            let rest = n % layer;
            let (k, i) = (rest / self.nx, rest % self.nx);
            let mut next: Vec<usize> = jumps.get(&n).cloned().unwrap_or_default();
            if i > 0 {
                next.push(n - 1);
            }
            if i + 1 < self.nx {
                next.push(n + 1);
            }
            if k > 0 {
                next.push(n - self.nx);
            }
            if k + 1 < self.nz {
                next.push(n + self.nx);
            }
            for m in next {
                if !seen[m] && Self::passable(self.cells[m], keys) {
                    seen[m] = true;
                    queue.push(m);
                }
            }
        }
        Reach { seen }
    }
}

/// Classifies the cell centred at `(x, z)` on the floor at height `h`.
fn classify(layout: &Layout, x: f32, z: f32, h: f32) -> Cell {
    let mut floor = false;
    let mut hole = false;
    let mut blocked = false;
    for p in layout.pieces.iter().filter(|p| p.covers_xz(x, z)) {
        let top_here = (p.max.y - h).abs() < HEIGHT_EPS;
        match p.kind {
            PieceKind::Door(access) if (p.min.y - h).abs() < HEIGHT_EPS => {
                return Cell::Door(access);
            }
            PieceKind::Floor(_) if top_here => floor = true,
            PieceKind::Stair | PieceKind::Hatch if top_here => hole = true,
            _ => {}
        }
        if p.kind.blocks() && p.min.y < h + BODY_HIGH && p.max.y > h + BODY_LOW {
            blocked = true;
        }
    }
    if floor && !hole && !blocked {
        Cell::Open
    } else {
        Cell::Blocked
    }
}

/// The result of a flood fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    seen: Vec<bool>,
}

impl Reach {
    /// True when the node was reached.
    pub fn contains(&self, node: usize) -> bool {
        self.seen[node]
    }

    /// True when any of the nodes was reached.
    pub fn any(&self, nodes: &[usize]) -> bool {
        nodes.iter().any(|&n| self.seen[n])
    }

    /// The reached nodes among `nodes`.
    pub fn filter(&self, nodes: &[usize]) -> Vec<usize> {
        nodes.iter().copied().filter(|&n| self.seen[n]).collect()
    }

    /// Number of reached nodes.
    pub fn count(&self) -> usize {
        self.seen.iter().filter(|&&s| s).count()
    }
}

/// What a route achieves when only its own links and keys are used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteReport {
    /// The target item can be taken.
    pub target: bool,
    /// The extraction zone is reachable from the target.
    pub extraction: bool,
    /// Value of the loot and target items within reach.
    pub loot: u32,
    /// Keys picked up, in pickup order.
    pub keys: Vec<&'static str>,
}

/// Walks a documented route: from the spawn, using only the route's links
/// and the keys it can actually pick up on the way.
pub fn check_route(layout: &Layout, grid: &NavGrid, route: &RouteDef) -> RouteReport {
    let allowed = Links::Only(&route.links);
    let starts: Vec<usize> = grid.node_at(layout.spawn).into_iter().collect();
    let mut keys: Vec<&'static str> = Vec::new();
    let reach = loop {
        let reach = grid.flood(&layout.links, &starts, allowed, &keys);
        let found: Vec<&'static str> = route
            .keys
            .iter()
            .copied()
            .filter(|k| !keys.contains(k))
            .filter(|k| {
                layout
                    .item(k)
                    .is_some_and(|item| reach.any(&grid.grab_nodes(item.pos)))
            })
            .collect();
        if found.is_empty() {
            break reach;
        }
        keys.extend(found);
    };
    let loot = layout
        .items
        .iter()
        .filter(|i| matches!(i.role, ItemRole::Target | ItemRole::Loot))
        .filter(|i| reach.any(&grid.grab_nodes(i.pos)))
        .map(|i| i.value)
        .sum();
    let target_nodes: Vec<usize> = layout
        .items_with(ItemRole::Target)
        .flat_map(|t| reach.filter(&grid.grab_nodes(t.pos)))
        .collect();
    let target = !target_nodes.is_empty();
    let extraction = target && {
        let back = grid.flood(&layout.links, &target_nodes, allowed, &keys);
        back.any(&grid.zone_nodes(&layout.extraction))
    };
    RouteReport {
        target,
        extraction,
        loot,
        keys,
    }
}

/// A defect found by [`check_layout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Problem {
    /// Another thing of the same kind has this id.
    DuplicateId,
    /// A point lies outside the level bounds.
    OutOfBounds,
    /// A point lies inside a blocking piece.
    InsideSolid,
    /// A feet position is not on free floor.
    NotWalkable,
    /// A link names no piece, or a piece that cannot be linked.
    UnknownPiece,
    /// A link end is too far from its piece.
    TooFarFromPiece,
    /// A door does not lead from one floor piece to another.
    DoorNotBetweenRooms,
    /// A door that needs a link has none.
    DoorWithoutLink,
    /// A locked door's key is not an item of the level.
    KeyWithoutItem,
    /// The level does not have exactly one target item.
    TargetCount,
    /// Cannot be reached from the spawn even with every link and key.
    Unreachable,
}

/// One defect and what it concerns.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Issue {
    /// What is wrong, for example `"item reliquary"`.
    pub subject: String,
    /// The kind of defect.
    pub problem: Problem,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.subject, self.problem)
    }
}

/// Collects issues.
#[derive(Debug, Default)]
struct Issues(Vec<Issue>);

impl Issues {
    fn add(&mut self, subject: String, problem: Problem) {
        self.0.push(Issue { subject, problem });
    }

    fn duplicates<T: PartialEq + fmt::Display>(&mut self, what: &str, ids: &[T]) {
        for (n, id) in ids.iter().enumerate() {
            if ids[..n].contains(id) {
                self.add(format!("{what} {id}"), Problem::DuplicateId);
            }
        }
    }
}

fn inside(bounds: &Aabb, p: V3) -> bool {
    (bounds.min.x..=bounds.max.x).contains(&p.x)
        && (bounds.min.y..=bounds.max.y).contains(&p.y)
        && (bounds.min.z..=bounds.max.z).contains(&p.z)
}

/// The floor piece whose top is at `h` and which covers `(x, z)`.
fn floor_id(layout: &Layout, x: f32, z: f32, h: f32) -> Option<&'static str> {
    layout
        .pieces
        .iter()
        .find(|p| {
            matches!(p.kind, PieceKind::Floor(_))
                && p.covers_xz(x, z)
                && (p.max.y - h).abs() < HEIGHT_EPS
        })
        .map(|p| p.id)
}

/// The floor pieces on both sides of a door, probed half a cell beyond its
/// faces across its thin axis. `None` for a side without free floor.
fn door_sides(
    layout: &Layout,
    grid: &NavGrid,
    door: &Piece,
) -> (Option<&'static str>, Option<&'static str>) {
    let mid = (door.min + door.max).scale(0.5);
    let size_x = door.max.x - door.min.x;
    let size_z = door.max.z - door.min.z;
    let (step_x, step_z) = if size_x < size_z {
        (f32::midpoint(size_x, CELL), 0.0)
    } else {
        (0.0, f32::midpoint(size_z, CELL))
    };
    let side = |sign: f32| {
        let probe = V3::new(mid.x + sign * step_x, door.min.y, mid.z + sign * step_z);
        grid.node_at(probe)
            .and_then(|_| floor_id(layout, probe.x, probe.z, door.min.y))
    };
    (side(-1.0), side(1.0))
}

/// Checks a layout for defects. An empty list means it is consistent.
///
/// Checked: unique ids; every point inside the bounds; feet positions on
/// free floor; items and lights not inside solid pieces; links attached to a
/// linkable piece; doors between two different floor pieces; keys and links
/// for every locked or linked door; exactly one target; and every item, the
/// extraction zone from the spawn and the extraction zone from the target
/// reachable with all links and keys.
pub fn check_layout(layout: &Layout) -> Vec<Issue> {
    let grid = NavGrid::new(layout);
    let mut out = Issues::default();
    let piece_ids: Vec<&str> = layout.pieces.iter().map(|p| p.id).collect();
    out.duplicates("piece", &piece_ids);
    let link_ids: Vec<&str> = layout.links.iter().map(|l| l.id).collect();
    out.duplicates("link", &link_ids);
    let item_ids: Vec<&str> = layout.items.iter().map(|i| i.id).collect();
    out.duplicates("item", &item_ids);
    let light_ids: Vec<u32> = layout.lights.iter().map(|l| l.id.0).collect();
    out.duplicates("light", &light_ids);
    let guard_ids: Vec<u32> = layout.guards.iter().map(|g| g.id.0).collect();
    out.duplicates("guard", &guard_ids);
    let animal_ids: Vec<u32> = layout.animals.iter().map(|a| a.id.0).collect();
    out.duplicates("animal", &animal_ids);
    let route_ids: Vec<&str> = layout.routes.iter().map(|r| r.id).collect();
    out.duplicates("route", &route_ids);

    let mut feet: Vec<(String, V3)> = vec![("spawn".to_owned(), layout.spawn)];
    for g in &layout.guards {
        for (n, w) in g.route.iter().enumerate() {
            feet.push((format!("guard {} waypoint {n}", g.name), *w));
        }
    }
    for a in &layout.animals {
        feet.push((format!("animal {}", a.name), a.pos));
    }
    for l in &layout.links {
        feet.push((format!("link {} from", l.id), l.from));
        feet.push((format!("link {} to", l.id), l.to));
    }
    let solid = |p: V3| {
        layout
            .pieces
            .iter()
            .any(|b| b.kind.blocks() && b.contains(p))
    };
    for (what, pos) in &feet {
        if !inside(&layout.bounds, *pos) {
            out.add(what.clone(), Problem::OutOfBounds);
        } else if grid.node_at(*pos).is_none() {
            out.add(what.clone(), Problem::NotWalkable);
        }
    }
    for item in &layout.items {
        let what = format!("item {}", item.id);
        if !inside(&layout.bounds, item.pos) {
            out.add(what, Problem::OutOfBounds);
        } else if solid(item.pos) {
            out.add(what, Problem::InsideSolid);
        }
    }
    for light in &layout.lights {
        let what = format!("light {}", light.id.0);
        if !inside(&layout.bounds, light.pos) {
            out.add(what, Problem::OutOfBounds);
        } else if solid(light.pos) {
            out.add(what, Problem::InsideSolid);
        }
    }

    for link in &layout.links {
        match layout.piece(link.id) {
            Some(piece) if piece.kind.is_linkable() => {
                for (end, pos) in [("from", link.from), ("to", link.to)] {
                    if piece.xz_distance(pos) > LINK_REACH {
                        out.add(format!("link {} {end}", link.id), Problem::TooFarFromPiece);
                    }
                }
            }
            _ => out.add(format!("link {}", link.id), Problem::UnknownPiece),
        }
    }
    for door in &layout.pieces {
        let PieceKind::Door(access) = door.kind else {
            continue;
        };
        let what = format!("door {}", door.id);
        match door_sides(layout, &grid, door) {
            (Some(x), Some(y)) if x != y => {}
            _ => out.add(what.clone(), Problem::DoorNotBetweenRooms),
        }
        match access {
            DoorAccess::Open => {}
            DoorAccess::Key(k) => {
                if !layout.items_with(ItemRole::Key).any(|i| i.id == k) {
                    out.add(what, Problem::KeyWithoutItem);
                }
            }
            DoorAccess::Link => {
                if !layout.links.iter().any(|l| l.id == door.id) {
                    out.add(what, Problem::DoorWithoutLink);
                }
            }
        }
    }

    let targets = layout.items_with(ItemRole::Target).count();
    if targets != 1 {
        out.add(format!("{targets} targets"), Problem::TargetCount);
    }

    let all_keys: Vec<&str> = layout.items_with(ItemRole::Key).map(|i| i.id).collect();
    let starts: Vec<usize> = grid.node_at(layout.spawn).into_iter().collect();
    let reach = grid.flood(&layout.links, &starts, Links::All, &all_keys);
    for item in &layout.items {
        if !reach.any(&grid.grab_nodes(item.pos)) {
            out.add(format!("item {}", item.id), Problem::Unreachable);
        }
    }
    let exit_nodes = grid.zone_nodes(&layout.extraction);
    if !reach.any(&exit_nodes) {
        out.add("extraction".to_owned(), Problem::Unreachable);
    }
    for target in layout.items_with(ItemRole::Target) {
        let near = reach.filter(&grid.grab_nodes(target.pos));
        let back = grid.flood(&layout.links, &near, Links::All, &all_keys);
        if !back.any(&exit_nodes) {
            out.add(
                format!("extraction from {}", target.id),
                Problem::Unreachable,
            );
        }
    }
    for g in &layout.guards {
        // Routes loop: the leg from the last point back to the first counts.
        let closing = (g.route.len() > 1).then(|| (g.route[g.route.len() - 1], g.route[0]));
        let mut legs = g.route.windows(2).map(|w| (w[0], w[1])).chain(closing);
        let stuck = legs.any(|(from, to)| {
            let (Some(a), Some(b)) = (grid.node_at(from), grid.node_at(to)) else {
                return false;
            };
            !grid
                .flood(&layout.links, &[a], Links::All, &all_keys)
                .contains(b)
        });
        if stuck {
            out.add(format!("guard {} patrol", g.name), Problem::Unreachable);
        }
    }
    out.0
}

#[cfg(test)]
mod tests;
