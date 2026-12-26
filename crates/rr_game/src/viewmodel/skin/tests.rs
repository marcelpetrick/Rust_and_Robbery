// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the closed skin round a distance field.

use super::*;
use std::collections::BTreeMap;

/// `shell` thinned to each of `budgets`: one shell per budget.
fn decimate(shell: &Shell, budgets: &[usize], keep: &dyn Fn(Vec3) -> bool) -> Vec<Shell> {
    let mut out = Vec::new();
    decimate_each(shell, budgets, keep, |thin| out.push(thin));
    out
}

/// Spheres smoothly joined, and a ring, for the tests.
#[derive(Debug, Clone, PartialEq)]
struct Blobs {
    spheres: Vec<(Vec3, f32)>,
    ring: Option<(f32, f32)>,
}

impl Field for Blobs {
    fn distance(&self, p: Vec3) -> f32 {
        let blobs = self
            .spheres
            .iter()
            .fold(FAR, |d, (c, r)| smin(d, p.distance(*c) - r, 0.05));
        self.ring.map_or(blobs, |(big, small)| {
            let q = Vec2::new(Vec2::new(p.x, p.z).length() - big, p.y);
            blobs.min(q.length() - small)
        })
    }

    fn near(&self, centre: Vec3, reach: f32) -> Self {
        let spheres = self
            .spheres
            .iter()
            .copied()
            .filter(|(c, r)| centre.distance(*c) - r < reach + 0.5)
            .collect();
        Self {
            spheres,
            ring: self.ring,
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let ring = self
            .ring
            .map_or((Vec3::splat(FAR), Vec3::splat(-FAR)), |(b, s)| {
                (Vec3::splat(-b - s), Vec3::splat(b + s))
            });
        self.spheres.iter().fold(ring, |(lo, hi), (c, r)| {
            (lo.min(*c - Vec3::splat(*r)), hi.max(*c + Vec3::splat(*r)))
        })
    }
}

use bevy::math::Vec2;

/// How many triangles use each undirected edge, and how often each
/// directed edge occurs.
fn edge_counts(
    triangles: &[[u32; 3]],
) -> (BTreeMap<(u32, u32), usize>, BTreeMap<(u32, u32), usize>) {
    let mut undirected = BTreeMap::new();
    let mut directed = BTreeMap::new();
    for t in triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *undirected.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            *directed.entry((a, b)).or_insert(0) += 1;
        }
    }
    (undirected, directed)
}

/// Asserts that a mesh is closed and turned one way: every edge in exactly
/// two triangles, once each way round.
pub(in crate::viewmodel) fn assert_closed(triangles: &[[u32; 3]]) {
    let (undirected, directed) = edge_counts(triangles);
    assert!(
        undirected.values().all(|n| *n == 2),
        "an edge not in two triangles"
    );
    assert!(
        directed.values().all(|n| *n == 1),
        "a triangle turned the wrong way"
    );
}

/// The number of separate pieces of a mesh.
pub(in crate::viewmodel) fn pieces(corners: usize, triangles: &[[u32; 3]]) -> usize {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..corners).collect();
    for t in triangles {
        for k in 1..3 {
            let (a, b) = (
                root(&mut parent, t[0] as usize),
                root(&mut parent, t[k] as usize),
            );
            parent[a] = b;
        }
    }
    let used: std::collections::BTreeSet<usize> =
        triangles.iter().flatten().map(|i| *i as usize).collect();
    used.into_iter()
        .map(|i| root(&mut parent, i))
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// The volume a closed mesh holds (positive when it faces outwards).
pub(in crate::viewmodel) fn volume(positions: &[Vec3], triangles: &[[u32; 3]]) -> f32 {
    triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| positions[i as usize]);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

#[test]
fn the_smooth_minimum_blends_only_where_two_shapes_meet() {
    assert_eq!(smin(1.0, 2.0, 0.5), 1.0);
    assert_eq!(smin(2.0, 1.0, 0.0), 1.0);
    // Where they are equal it lies a quarter of the blend below.
    assert!((smin(1.0, 1.0, 0.4) - 0.9).abs() < 1e-6);
    assert!(smin(1.0, 1.2, 0.4) < 1.0);
}

#[test]
fn a_tapered_capsule_measures_its_distance_exactly() {
    let c = Cone::new(Vec3::ZERO, Vec3::Y, 0.2, 0.1);
    // Beyond each end, a sphere; beside the middle, the slanted side.
    assert!((c.distance(Vec3::new(0.0, -1.0, 0.0)) - 0.8).abs() < 1e-5);
    assert!((c.distance(Vec3::new(0.0, 2.0, 0.0)) - 0.9).abs() < 1e-5);
    assert!(c.distance(Vec3::ZERO) < 0.0);
    // The side leans in by the angle whose sine is the radii's difference
    // over the length.
    let side = c.distance(Vec3::new(1.0, 0.5, 0.0));
    let slope = 0.1_f32.asin();
    assert!(
        (side - (slope.cos() + 0.5 * slope.sin() - 0.2)).abs() < 1e-4,
        "{side}"
    );
    // Tapering the other way is the same cone seen from its other end.
    let back = Cone::new(Vec3::Y, Vec3::ZERO, 0.1, 0.2);
    for p in [
        Vec3::new(0.3, 0.4, 0.1),
        Vec3::new(-0.2, 1.3, 0.0),
        Vec3::new(0.0, -0.5, 0.2),
    ] {
        assert!((c.distance(p) - back.distance(p)).abs() < 1e-5, "{p}");
    }
    // One end swallowing the other is a sphere.
    let ball = Cone::new(Vec3::ZERO, Vec3::X * 0.05, 0.3, 0.1);
    assert!((ball.distance(Vec3::Y) - 0.7).abs() < 1e-5);
    let ball = Cone::new(Vec3::X * 0.05, Vec3::ZERO, 0.1, 0.3);
    assert!((ball.distance(Vec3::Y) - 0.7).abs() < 1e-5);
    assert_eq!(
        c.bounds(),
        (Vec3::new(-0.2, -0.2, -0.2), Vec3::new(0.2, 1.1, 0.2))
    );
}

#[test]
fn a_sphere_becomes_a_closed_skin_of_the_right_size() {
    let ball = Blobs {
        spheres: vec![(Vec3::new(0.1, 0.2, -0.3), 0.05)],
        ring: None,
    };
    let (shell, evaluations) = polygonise(&ball, 0.004, 0.0);
    assert_closed(&shell.triangles);
    assert_eq!(pieces(shell.positions.len(), &shell.triangles), 1);
    let v = volume(&shell.positions, &shell.triangles);
    let want = 4.0 / 3.0 * std::f32::consts::PI * 0.05_f32.powi(3);
    assert!((v / want - 1.0).abs() < 0.05, "{v} {want}");
    // Only the blocks near the surface are sampled: far fewer points than
    // the whole grid of about 35 points a side.
    assert!(evaluations < 20_000, "{evaluations}");
    // Thinned, it stays closed and round; settled, every corner lies on
    // the surface with the outward normal.
    let thin = decimate(&shell, &[400, 120], &|_| false);
    assert_eq!(thin.len(), 2);
    for (budget, s) in [400, 120].iter().zip(&thin) {
        assert!(
            s.triangles.len() <= *budget && s.triangles.len() > budget - 10,
            "{}",
            s.triangles.len()
        );
        assert_closed(&s.triangles);
        let skin = settle(&ball, s, 0.004);
        for (p, n) in skin.positions.iter().zip(&skin.normals) {
            assert!(ball.distance(*p).abs() < 1e-4, "{p}");
            let out = (*p - ball.spheres[0].0).normalize();
            assert!(n.dot(out) > 0.999, "{n} {out}");
        }
        assert!(volume(&skin.positions, &skin.triangles) > 0.8 * want);
    }
}

#[test]
fn a_ring_and_two_joined_blobs_stay_closed_and_keep_their_holes() {
    let shape = Blobs {
        spheres: vec![
            (Vec3::new(0.0, 0.0, 0.0), 0.03),
            (Vec3::new(0.05, 0.0, 0.0), 0.025),
        ],
        ring: Some((0.12, 0.015)),
    };
    let (shell, _) = polygonise(&shape, 0.004, 0.0);
    assert_closed(&shell.triangles);
    assert_eq!(pieces(shell.positions.len(), &shell.triangles), 2);
    let thin = decimate(&shell, &[600], &|_| false).remove(0);
    assert_closed(&thin.triangles);
    // The ring keeps its hole: corners minus edges plus faces is 2 for the
    // joined blobs and 0 for the ring.
    let (edges, _) = edge_counts(&thin.triangles);
    let euler = thin.positions.len() + thin.triangles.len() - edges.len();
    assert_eq!(euler, 2);
    // A budget that cannot be met stops where no edge may go.
    let tiny = decimate(&thin, &[1], &|_| false).remove(0);
    assert_closed(&tiny.triangles);
    assert!(tiny.triangles.len() >= 8, "{}", tiny.triangles.len());
}

#[test]
fn the_same_field_gives_the_same_skin_every_time() {
    let shape = Blobs {
        spheres: vec![(Vec3::ZERO, 0.03), (Vec3::new(0.04, 0.01, 0.0), 0.02)],
        ring: None,
    };
    let build = || {
        let (shell, _) = polygonise(&shape, 0.003, 0.0);
        let thin = decimate(&shell, &[300], &|_| false).remove(0);
        settle(&shape, &thin, 0.003)
    };
    assert_eq!(build(), build());
    // A degenerate triangle has no quadric.
    assert_eq!(plane_quadric(Vec3::ZERO, Vec3::X, Vec3::X * 2.0), [0.0; 10]);
}

#[test]
fn kept_corners_stay_where_they_were_sampled() {
    let ball = Blobs {
        spheres: vec![(Vec3::ZERO, 0.05)],
        ring: None,
    };
    let (shell, _) = polygonise(&ball, 0.004, 0.0);
    let keep = |p: Vec3| p.x > 0.03;
    let kept: Vec<Vec3> = shell
        .positions
        .iter()
        .copied()
        .filter(|p| keep(*p))
        .collect();
    assert_ne!(kept.len(), 0);
    let thin = decimate(&shell, &[200], &keep).remove(0);
    assert_closed(&thin.triangles);
    // Every kept corner is still there, unmoved; the rest is thinned.
    for p in &kept {
        assert!(thin.positions.contains(p), "{p} was moved");
    }
    let free = thin.positions.iter().filter(|p| !keep(**p)).count();
    let free_before = shell.positions.len() - kept.len();
    assert!(free * 4 < free_before, "{free} of {free_before}");
    // Two kept corners never merge: with everything kept nothing goes.
    let all = decimate(&shell, &[10], &|_| true).remove(0);
    assert_eq!(all.triangles.len(), shell.triangles.len());
}

#[test]
fn two_sheets_pinched_at_one_edge_are_split_apart() {
    // Two closed tetrahedra sharing the edge from corner 0 to corner 1:
    // that edge lies in four triangles.
    let positions = vec![
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(0.5, 1.0, 0.2),
        Vec3::new(0.5, 0.3, 1.0),
        Vec3::new(0.5, -1.0, 0.2),
        Vec3::new(0.5, -0.3, -1.0),
    ];
    let tet = |a: u32, b: u32, c: u32, d: u32| [[a, b, c], [a, c, d], [a, d, b], [b, d, c]];
    let mut shell = Shell {
        positions,
        triangles: tet(0, 1, 2, 3).into_iter().chain(tet(0, 1, 4, 5)).collect(),
    };
    split_pinches(&mut shell);
    assert_closed(&shell.triangles);
    assert_eq!(shell.positions.len(), 7);
    assert_eq!(shell.positions[6], Vec3::ZERO);
    assert_eq!(pieces(7, &shell.triangles), 1);
    // A closed shell is left alone.
    let before = shell.clone();
    split_pinches(&mut shell);
    assert_eq!(shell, before);
}

#[test]
fn each_face_knows_its_four_edges() {
    for (face, edges) in FACES.iter().zip(&FACE_EDGES) {
        for k in 0..4 {
            assert_eq!(edges[k], edge_of(face[k], face[(k + 1) % 4]));
        }
    }
}

#[test]
fn a_cube_wholly_inside_or_outside_holds_no_patch() {
    assert_eq!(patches(&[1.0; 8]), [None; 12]);
    assert_eq!(patches(&[-1.0; 8]), [None; 12]);
    // One corner inside: one patch on its three edges.
    let mut v = [1.0; 8];
    v[0] = -1.0;
    let p = patches(&v);
    assert_eq!(p.iter().flatten().count(), 3);
    assert_eq!([p[0], p[4], p[8]], [Some(0); 3]);
}

#[test]
fn the_skin_is_the_same_in_any_number_of_slabs() {
    let field = Blobs {
        spheres: vec![(Vec3::ZERO, 0.3), (Vec3::new(0.35, 0.1, 0.0), 0.2)],
        ring: None,
    };
    let (one, sampled) = polygonise_in(&field, 0.05, 0.0, 1);
    for slabs in [0, 2, 3, 7, 50] {
        assert_eq!(polygonise_in(&field, 0.05, 0.0, slabs).0, one, "{slabs}");
    }
    assert_eq!(polygonise(&field, 0.05, 0.0).0, one);
    assert!(sampled > 0);
}

#[test]
fn a_panic_in_a_scoped_run_goes_on_in_the_caller() {
    let caught = std::panic::catch_unwind(|| {
        std::thread::scope(|s| join(start(s, || -> u8 { panic!("inside") })))
    });
    assert!(caught.is_err());
    std::thread::scope(|s| {
        let run = start(s, || 7);
        assert!(matches!(run, Task::Thread(_)));
        assert_eq!(join(run), 7);
    });
}

#[test]
fn a_run_the_system_refuses_a_thread_for_is_done_in_the_caller() {
    // Review 3, #7: a machine with a low thread limit builds the gloves
    // on fewer threads, never not at all.
    let caller = std::thread::current().id();
    let refused = start_with(
        || (std::thread::current().id(), 6 * 7),
        |_| Err(std::io::Error::other("no thread left")),
    );
    assert!(matches!(refused, Task::Done(_)));
    assert_eq!(join(refused), (caller, 42));
    // A panic in the caller's run goes on as it is.
    let caught = std::panic::catch_unwind(|| {
        join(start_with(
            || -> u8 { panic!("inside") },
            |_| Err(std::io::Error::other("no thread left")),
        ))
    });
    assert!(caught.is_err());
}

#[test]
fn a_corner_pinched_along_two_edges_is_split_once() {
    // Two tetrahedra on either side of the triangle 0, 1, 2: each of its
    // three edges lies in four triangles. Splitting corner 0 along the
    // edge 0-1 also parts the edge 0-2, which is then left alone.
    let positions = vec![
        Vec3::ZERO,
        Vec3::X,
        Vec3::Y,
        Vec3::new(0.3, 0.3, 1.0),
        Vec3::new(0.3, 0.3, -1.0),
    ];
    let tet = |a: u32, b: u32, c: u32, d: u32| [[a, b, c], [a, c, d], [a, d, b], [b, d, c]];
    let mut shell = Shell {
        positions,
        triangles: tet(0, 2, 1, 3).into_iter().chain(tet(0, 1, 2, 4)).collect(),
    };
    assert_eq!(
        edge_counts(&shell.triangles)
            .0
            .values()
            .filter(|n| **n == 4)
            .count(),
        3
    );
    split_pinches(&mut shell);
    assert_closed(&shell.triangles);
    // Corners 0 and 1 are split, each once; corner 2 stays shared.
    assert_eq!(shell.positions.len(), 7);
    assert_eq!(shell.positions[5..], [Vec3::ZERO, Vec3::X]);
    assert_eq!(edge_counts(&shell.triangles).0.values().max(), Some(&2));
}

#[test]
fn a_crossing_without_its_four_cubes_gives_no_triangles() {
    let grid = Grid::round((Vec3::ZERO, Vec3::splat(0.1)), 0.05);
    let count = grid.points.iter().product();
    let mut cells: Vec<Option<Cell>> = vec![None; count];
    let positions = vec![Vec3::ZERO; 4];
    let mut triangles = Vec::new();
    // On the grid's first row a cube round the edge would lie outside it.
    quad(
        &grid,
        &cells,
        &positions,
        ([0, 0, 0], 0, true),
        &mut triangles,
    );
    // No cube sampled round the edge.
    quad(
        &grid,
        &cells,
        &positions,
        ([1, 2, 2], 0, true),
        &mut triangles,
    );
    // The cubes are there, but none has a patch on that edge.
    cells.fill(Some(Cell {
        first: 0,
        patch: [None; 12],
    }));
    quad(
        &grid,
        &cells,
        &positions,
        ([1, 2, 2], 0, true),
        &mut triangles,
    );
    assert_eq!(triangles, Vec::<[u32; 3]>::new());
}

#[test]
fn a_pinch_whose_triangles_never_close_into_a_ring_still_ends() {
    // Four loose triangles on one edge: the walk round corner 0 stops
    // after the first, which alone gets the new corner.
    let mut shell = Shell {
        positions: vec![Vec3::ZERO; 6],
        triangles: vec![[0, 1, 2], [0, 1, 3], [0, 1, 4], [0, 1, 5]],
    };
    split_pinches(&mut shell);
    assert_eq!(shell.positions.len(), 7);
    assert_eq!(shell.triangles[0], [6, 1, 2]);
    assert_eq!(shell.triangles[1..], [[0, 1, 3], [0, 1, 4], [0, 1, 5]]);
}
