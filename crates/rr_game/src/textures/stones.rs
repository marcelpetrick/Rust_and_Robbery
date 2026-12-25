// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the stones of the limestone scan lie (WISH-089), so a missing
//! stone, a repair or a crumbled wall top follows the real joints of the
//! wall it is drawn on.
//!
//! The scan repeats every [`Scan::world_size`] metres. Walls map it by
//! world position (see [`crate::level::mesh::box_data`]): along a face the
//! texture's U runs along the face's U axis, and V runs down, so V = -y.
//! The joints were measured on the 1024 px colour map: twelve courses, thin
//! and tall in turn, each of six stones, long and short in turn.

use super::scanned::Scan;

/// Pixels of the colour map the joints were measured on.
pub const MAP: f32 = 1024.0;

/// Every course of the scan: top and bottom joint (pixels down the map)
/// and the six vertical joints (pixels across), each at the joint's middle.
pub const COURSES: [(u32, u32, [u32; 6]); 12] = [
    (0, 59, [3, 228, 345, 572, 686, 912]),
    (59, 171, [85, 315, 420, 656, 770, 1000]),
    (171, 228, [58, 172, 403, 515, 742, 858]),
    (228, 341, [146, 258, 487, 600, 828, 942]),
    (341, 400, [8, 233, 347, 573, 690, 915]),
    (400, 513, [85, 315, 425, 655, 770, 1000]),
    (513, 571, [66, 182, 405, 523, 746, 862]),
    (571, 681, [148, 263, 492, 606, 835, 945]),
    (681, 741, [10, 237, 348, 577, 693, 920]),
    (741, 855, [95, 325, 437, 665, 778, 1005]),
    (855, 911, [58, 172, 402, 515, 742, 858]),
    (911, 1024, [148, 262, 490, 602, 830, 945]),
];

/// One stone of a wall, from joint middle to joint middle: along the
/// texture's U axis (metres of world position along it) and up (world y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stone {
    /// Left joint along U.
    pub u0: f32,
    /// Right joint along U.
    pub u1: f32,
    /// Bottom joint (world y).
    pub y0: f32,
    /// Top joint (world y).
    pub y1: f32,
}

impl Stone {
    /// Width and height in metres.
    pub fn size(&self) -> (f32, f32) {
        (self.u1 - self.u0, self.y1 - self.y0)
    }
}

/// Metres of wall one repeat of the scan covers.
pub fn repeat() -> f32 {
    Scan::Limestone.world_size()
}

/// The stone at \`u\` along the texture's U axis and height \`y\`, both
/// in metres of world position.
#[allow(clippy::many_single_char_names)] // Map maths reads best as u, v, y, k.
pub fn stone_at(u: f32, y: f32) -> Stone {
    let size = repeat();
    let px = size / MAP;
    // Down the map: V = -y.
    let v = -y;
    let tile_v = (v / size).floor();
    let in_v = (v - tile_v * size) / px;
    let (top, bottom, joints) = COURSES
        .iter()
        .copied()
        .find(|c| in_v < c.1 as f32)
        .unwrap_or(COURSES[11]);
    let tile_u = (u / size).floor();
    let in_u = (u - tile_u * size) / px;
    // The joints wrap round the tile: the last stone runs on into the next.
    let k = joints.iter().rposition(|&j| j as f32 <= in_u);
    let (left, right) = match k {
        Some(5) => (joints[5] as f32, joints[0] as f32 + MAP),
        Some(i) => (joints[i] as f32, joints[i + 1] as f32),
        None => (joints[5] as f32 - MAP, joints[0] as f32),
    };
    Stone {
        u0: (tile_u * MAP + left) * px,
        u1: (tile_u * MAP + right) * px,
        y0: -(tile_v * MAP + bottom as f32) * px,
        y1: -(tile_v * MAP + top as f32) * px,
    }
}

/// The stone beside \`s\`: the next one along U (\`dir\` = 1) or the one
/// before (-1).
pub fn beside(s: &Stone, dir: f32) -> Stone {
    let mid = f32::midpoint(s.y0, s.y1);
    if dir > 0.0 {
        stone_at(s.u1 + 0.002, mid)
    } else {
        stone_at(s.u0 - 0.002, mid)
    }
}

/// The stone above \`s\` (\`dir\` = 1) or below it (-1), over the middle of \`s\`.
pub fn over(s: &Stone, dir: f32) -> Stone {
    let mid = f32::midpoint(s.u0, s.u1);
    if dir > 0.0 {
        stone_at(mid, s.y1 + 0.002)
    } else {
        stone_at(mid, s.y0 - 0.002)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX: f32 = 1.5 / 1024.0;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn courses_cover_the_map_and_alternate_thin_and_tall() {
        let mut top = 0;
        for (i, (t, b, joints)) in COURSES.iter().enumerate() {
            assert_eq!(*t, top, "course {i} follows the last");
            top = *b;
            let tall = b - t > 90;
            assert_eq!(tall, i % 2 == 1, "course {i}");
            assert!(joints.windows(2).all(|w| w[0] < w[1]));
            // Long and short stones in turn: 230 and 115 px or so.
            for (k, w) in joints.windows(2).enumerate() {
                let len = w[1] - w[0];
                assert!(len > 100 && len < 240, "course {i} stone {k}: {len}");
            }
        }
        assert_eq!(top, 1024);
    }

    #[test]
    #[allow(clippy::many_single_char_names)] // Places read best as u, y, s.
    fn a_stone_is_found_by_its_place_and_repeats_with_the_scan() {
        // Course 1 runs from 59 to 171 px down, its second stone from 85
        // to 315 px across.
        let y = -100.0 * PX;
        let s = stone_at(200.0 * PX, y);
        assert!(near(s.u0, 85.0 * PX) && near(s.u1, 315.0 * PX), "{s:?}");
        assert!(near(s.y1, -59.0 * PX) && near(s.y0, -171.0 * PX), "{s:?}");
        let (w, h) = s.size();
        assert!(near(w, 230.0 * PX) && near(h, 112.0 * PX));
        // One repeat right and one down: the same stone, moved.
        let t = stone_at(200.0 * PX + 1.5, y - 1.5);
        assert!(near(t.u0, s.u0 + 1.5) && near(t.y0, s.y0 - 1.5), "{t:?}");
        // Negative U, and the stone across the tile's edge.
        let e = stone_at(1020.0 * PX, y);
        assert!(near(e.u0, 1000.0 * PX) && near(e.u1, 1109.0 * PX), "{e:?}");
        let f = stone_at(10.0 * PX, y);
        assert!(near(f.u0, -24.0 * PX) && near(f.u1, 85.0 * PX), "{f:?}");
        let g = stone_at(-10.0 * PX, y);
        assert!(near(g.u0, -24.0 * PX), "{g:?}");
        assert_eq!(repeat(), 1.5);
    }

    #[test]
    fn the_head_joints_of_two_courses_never_line_up() {
        // A crack down the joints turns along every bed joint: the nearest
        // head joint of the course below is 17 px (25 mm) away or more.
        let mut nearest = u64::MAX;
        for (k, (_, _, above)) in COURSES.iter().enumerate() {
            let below = COURSES[(k + 1) % COURSES.len()].2;
            for &a in above {
                for b in below {
                    for wrap in [-1024, 0, 1024] {
                        nearest =
                            nearest.min((i64::from(a) - (i64::from(b) + wrap)).unsigned_abs());
                    }
                }
            }
        }
        assert_eq!(nearest, 17);
    }

    #[test]
    fn neighbours_share_a_joint() {
        let s = stone_at(0.4, 0.3);
        let r = beside(&s, 1.0);
        let l = beside(&s, -1.0);
        assert!(near(r.u0, s.u1) && near(l.u1, s.u0));
        assert!(near(r.y0, s.y0) && near(l.y1, s.y1));
        let up = over(&s, 1.0);
        let down = over(&s, -1.0);
        assert!(near(up.y0, s.y1) && near(down.y1, s.y0));
        assert!(up.u0 <= f32::midpoint(s.u0, s.u1) && up.u1 >= f32::midpoint(s.u0, s.u1));
    }
}
