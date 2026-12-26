// SPDX-License-Identifier: GPL-3.0-or-later
//! Doors that only a link crosses (BUG-008, owner question Q73).
//!
//! A door with the access [`DoorAccess::Link`] is shut in the level, and
//! the thief opens it with the use key from a side its [`Link`] allows:
//! either side for a two-way link, the side of the link's start for a
//! one-way link (a bar or a bolt lifted from inside). Once open it stays
//! open, like a door opened with a key. This module holds the rule and the
//! words the game shows; the game crate does the rest.
//!
//! [`DoorAccess::Link`]: super::layout::DoorAccess::Link

use super::layout::{Link, Piece};
use crate::math::V3;

/// What a use of a link door does from where the thief stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkDoorUse {
    /// The door opens.
    Opens,
    /// The door is barred or bolted on the other side.
    Barred,
}

/// True when `p` lies on the positive side of the door's leaf, measured
/// along its thin axis from the middle of the opening.
fn positive_side(door: &Piece, p: V3) -> bool {
    let along_x = (door.max.x - door.min.x) >= (door.max.z - door.min.z);
    if along_x {
        p.z >= f32::midpoint(door.min.z, door.max.z)
    } else {
        p.x >= f32::midpoint(door.min.x, door.max.x)
    }
}

/// What using `door`, crossed by `link`, does for a thief whose feet are
/// at `feet`: a two-way link opens from both sides, a one-way link only
/// from the side its start lies on.
pub fn link_door_use(door: &Piece, link: &Link, feet: V3) -> LinkDoorUse {
    if !link.one_way || positive_side(door, feet) == positive_side(door, link.from) {
        LinkDoorUse::Opens
    } else {
        LinkDoorUse::Barred
    }
}

/// What the game says about a link door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkDoorWords {
    /// The prompt on the side that opens it.
    pub open: &'static str,
    /// The prompt on the barred side (unused for a two-way door).
    pub barred: &'static str,
    /// The notice once it opens.
    pub opened: &'static str,
    /// The notice when it is used from the barred side.
    pub refused: &'static str,
}

/// The words of the link door with this piece id; a door without words of
/// its own gets plain ones.
pub fn link_door_words(id: &str) -> LinkDoorWords {
    match id {
        "kitchen_door" => LinkDoorWords {
            open: "Open the kitchen door (on the latch)",
            barred: "Open the kitchen door (on the latch)",
            opened: "Left on the latch for the cat. The cat will get the blame.",
            refused: "Left on the latch for the cat. The cat will get the blame.",
        },
        "front_gate" => LinkDoorWords {
            open: "Open the front gate (it groans)",
            barred: "Open the front gate (it groans)",
            opened: "The gate groans open. Gustav keeps it, and he has ears.",
            refused: "The gate groans open. Gustav keeps it, and he has ears.",
        },
        "front_door" => LinkDoorWords {
            open: "Open the front door (lift the bar)",
            barred: "Open the front door (barred from the inside)",
            opened: "Up comes the bar. It was only ever meant for people outside.",
            refused: "Barred from the inside. You are on the wrong side of it, as intended.",
        },
        "garden_doors" => LinkDoorWords {
            open: "Open the garden doors (draw the bolts)",
            barred: "Open the garden doors (bolted from the inside)",
            opened: "The bolts slide back. The garden doors open, quieter than the gardener.",
            refused: "Bolted from the inside. The bolts are in the library; you are not.",
        },
        _ => LinkDoorWords {
            open: "Open the door",
            barred: "Open the door (barred from the inside)",
            opened: "The door gives.",
            refused: "Barred from the inside.",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::layout::{DoorAccess, PieceKind};
    use crate::campaign::{MissionId, layout};

    fn real(id: &str) -> (Piece, Link) {
        let l = layout(MissionId::Mansion).unwrap();
        (
            *l.piece(id).unwrap(),
            *l.links.iter().find(|k| k.id == id).unwrap(),
        )
    }

    #[test]
    fn a_two_way_link_door_opens_from_both_sides() {
        for id in ["kitchen_door", "front_gate"] {
            let (door, link) = real(id);
            assert!(!link.one_way, "{id}");
            assert_eq!(
                link_door_use(&door, &link, link.from),
                LinkDoorUse::Opens,
                "{id}"
            );
            assert_eq!(
                link_door_use(&door, &link, link.to),
                LinkDoorUse::Opens,
                "{id}"
            );
        }
    }

    #[test]
    fn a_one_way_link_door_opens_only_from_the_start_of_its_link() {
        for id in ["front_door", "garden_doors"] {
            let (door, link) = real(id);
            assert!(link.one_way, "{id}");
            assert_eq!(
                link_door_use(&door, &link, link.from),
                LinkDoorUse::Opens,
                "{id}"
            );
            assert_eq!(
                link_door_use(&door, &link, link.to),
                LinkDoorUse::Barred,
                "{id}"
            );
        }
    }

    #[test]
    fn the_side_is_measured_across_the_leaf_whichever_way_the_door_runs() {
        // A door in a wall along x (thin in z) and one along z (thin in x).
        let across_z = Piece::new(
            "a",
            PieceKind::Door(DoorAccess::Link),
            [0.0, 0.0, 0.0],
            [2.0, 2.5, 0.5],
        );
        let across_x = Piece::new(
            "b",
            PieceKind::Door(DoorAccess::Link),
            [0.0, 0.0, 0.0],
            [0.5, 2.5, 2.0],
        );
        let north = Link::one_way("a", [1.0, 0.0, -0.25], [1.0, 0.0, 0.75]);
        let west = Link::one_way("b", [-0.25, 0.0, 1.0], [0.75, 0.0, 1.0]);
        let at = |x, z| V3::new(x, 0.0, z);
        // Far along the leaf does not change the side; across it does.
        assert_eq!(
            link_door_use(&across_z, &north, at(9.0, 0.2)),
            LinkDoorUse::Opens
        );
        assert_eq!(
            link_door_use(&across_z, &north, at(-9.0, 0.3)),
            LinkDoorUse::Barred
        );
        assert_eq!(
            link_door_use(&across_x, &west, at(0.2, 9.0)),
            LinkDoorUse::Opens
        );
        assert_eq!(
            link_door_use(&across_x, &west, at(0.3, -9.0)),
            LinkDoorUse::Barred
        );
        // The middle of the leaf counts as the positive side.
        assert_eq!(
            link_door_use(&across_z, &north, at(1.0, 0.25)),
            LinkDoorUse::Barred
        );
        assert_eq!(
            link_door_use(&across_x, &west, at(0.25, 1.0)),
            LinkDoorUse::Barred
        );
    }

    #[test]
    fn every_link_door_of_the_campaign_has_words_of_its_own() {
        let plain = link_door_words("no such door");
        assert_eq!(plain.open, "Open the door");
        assert_eq!(plain.barred, "Open the door (barred from the inside)");
        assert_eq!(plain.opened, "The door gives.");
        assert_eq!(plain.refused, "Barred from the inside.");
        let mut seen = 0;
        for id in MissionId::ALL {
            let Some(l) = layout(id) else { continue };
            for p in l
                .pieces
                .iter()
                .filter(|p| p.kind == PieceKind::Door(DoorAccess::Link))
            {
                let w = link_door_words(p.id);
                assert_ne!(w, plain, "{}", p.id);
                let one_way = l.links.iter().any(|k| k.id == p.id && k.one_way);
                // A barred side says so; a door that opens from both sides
                // says the same on both.
                assert_eq!(w.barred.contains("from the inside"), one_way, "{}", p.id);
                assert_eq!(w.open == w.barred, !one_way, "{}", p.id);
                assert!(w.open.starts_with("Open the "), "{}", p.id);
                assert!(
                    w.barred.starts_with(w.open.split(" (").next().unwrap()),
                    "{}",
                    p.id
                );
                assert!(w.opened.is_ascii() && w.refused.is_ascii(), "{}", p.id);
                seen += 1;
            }
        }
        assert_eq!(
            seen, 4,
            "the front gate, the front door, the kitchen door and the garden doors"
        );
    }
}
