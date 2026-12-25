// SPDX-License-Identifier: GPL-3.0-or-later
//! Routes of the scripted player through the two campaign missions.
//!
//! Each route follows one documented route of `docs/design/missions.md`:
//! the walnut tree in the mansion, the dirty skylight in the warehouse.
//! Both are the no-kill, no-knockout routes, so the bot never fights.
//! Climbs, boughs and sills are crossed with [`Task::Hold`] and
//! [`Task::Jump`]; guards are waited out with [`Cond::GuardGoing`].

use super::{Cond, EAST, FAR, Gait, NORTH, SOUTH, Task, WEST};
use crate::input::Action;
use crate::level::blueprint::LevelLayout;
use bevy::math::{Vec2, Vec3};

const FORWARD: &[Action] = &[Action::Forward];
const BACK: &[Action] = &[Action::Back];

/// Grounded with the feet at least `y` high.
fn above(y: f32) -> Cond {
    Cond::Within {
        min: Vec3::new(-FAR, y, -FAR),
        max: Vec3::splat(FAR),
    }
}

/// Grounded with the feet within 5 cm of height `y` and inside the
/// ground rectangle `min`..`max` (x, z).
fn level_at(y: f32, min: (f32, f32), max: (f32, f32)) -> Cond {
    Cond::Within {
        min: Vec3::new(min.0, y - 0.05, min.1),
        max: Vec3::new(max.0, y + 0.05, max.1),
    }
}

fn go(x: f32, y: f32, z: f32, gait: Gait) -> Task {
    Task::Straight {
        to: Vec3::new(x, y, z),
        gait,
    }
}

fn path(x: f32, z: f32, gait: Gait) -> Task {
    Task::Go {
        to: Vec3::new(x, 0.0, z),
        gait,
    }
}

fn take(layout: &LevelLayout, id: &'static str, label: &'static str) -> [Task; 2] {
    [
        Task::Use {
            at: layout.spot(id).unwrap_or(Vec3::ZERO),
            label,
        },
        Task::Until(Cond::Has(id)),
    ]
}

/// The Walnut Tree route through the Merchant's Mansion: over the ivy,
/// across the dark garden behind Henrike, up the walnut tree to the
/// study balcony, through the window; the box, the inkwell and the petty
/// cash; then the same way back to the turnip cart.
pub fn mansion(layout: &LevelLayout) -> Vec<Task> {
    let henrike_west = Task::Until(Cond::GuardGoing {
        name: "Henrike",
        toward: Vec2::NEG_X,
        past: 16.0,
    });
    let henrike_east = Task::Until(Cond::GuardGoing {
        name: "Henrike",
        toward: Vec2::X,
        past: 8.0,
    });
    let sill = Vec3::new(7.5, 4.3, -7.75);
    let mut plan = vec![
        // Over the street wall by the ivy and down into the west lawn.
        go(-20.0, 0.0, 23.4, Gait::Walk),
        Task::Hold {
            yaw: NORTH,
            keys: FORWARD,
            until: above(3.4),
        },
        Task::Hold {
            yaw: SOUTH,
            keys: BACK,
            until: level_at(0.0, (-FAR, -FAR), (FAR, 21.0)),
        },
        // Wait at the garden's edge until Henrike walks off west.
        path(-14.5, -6.0, Gait::Walk),
        Task::Crouch(true),
        henrike_west,
        // Across the garden, up the walnut tree and along the bough.
        path(6.5, -14.2, Gait::Sneak),
        Task::Hold {
            yaw: SOUTH,
            keys: FORWARD,
            until: above(3.4),
        },
        Task::Hold {
            yaw: SOUTH,
            keys: FORWARD,
            until: level_at(3.5, (-FAR, -9.6), (FAR, FAR)),
        },
        // Onto the sill and down into the study.
        go(7.5, 3.5, -8.4, Gait::Sneak),
        Task::Jump { to: sill },
        Task::Hold {
            yaw: SOUTH,
            keys: FORWARD,
            until: level_at(3.5, (-FAR, -7.0), (FAR, FAR)),
        },
        // The desk candle first, then the loot.
        go(7.0, 3.5, -5.0, Gait::Sneak),
        Task::Use {
            at: Vec3::new(7.5, 4.4, -3.25),
            label: "pinch",
        },
    ];
    plan.extend(take(layout, "silver_reliquary", "reliquary"));
    plan.extend(take(layout, "gilded_inkwell", "inkwell"));
    plan.push(go(9.5, 3.5, -4.0, Gait::Sneak));
    plan.extend(take(layout, "petty_cash", "petty cash"));
    plan.extend([
        // Out of the window, back along the bough and down the tree.
        go(7.5, 3.5, -6.8, Gait::Sneak),
        Task::Jump { to: sill },
        Task::Hold {
            yaw: NORTH,
            keys: FORWARD,
            until: level_at(3.5, (-FAR, -FAR), (FAR, -8.2)),
        },
        go(6.5, 3.5, -9.2, Gait::Sneak),
        Task::Hold {
            yaw: SOUTH,
            keys: BACK,
            until: level_at(0.0, (-FAR, -FAR), (FAR, -13.3)),
        },
        // Back across the garden behind Henrike, over the ivy, to the cart.
        henrike_east,
        path(-20.0, 21.0, Gait::Sneak),
        Task::Crouch(false),
        Task::Hold {
            yaw: SOUTH,
            keys: FORWARD,
            until: above(3.4),
        },
        Task::Hold {
            yaw: NORTH,
            keys: BACK,
            until: level_at(0.0, (-FAR, 23.0), (FAR, FAR)),
        },
        path(-24.5, 27.0, Gait::Walk),
    ]);
    plan
}

/// The Dirty Skylight route through the Guild Warehouse: along the dark
/// south edge of the quay, up the drainpipe in the alley, across the roof
/// behind Matthias, down the skylight rope while Pieter walks away, the
/// seal and the astrolabe; then up and out the same way to the boat.
pub fn warehouse(layout: &LevelLayout) -> Vec<Task> {
    let sigrun_east = Task::Until(Cond::GuardGoing {
        name: "Sigrun",
        toward: Vec2::X,
        past: 5.0,
    });
    // Pieter walks the office diagonal between the desk end (south-east)
    // and the strongbox end (north-west).
    let to_desk = Vec2::new(1.0, 1.0).normalize();
    let pieter = |toward: Vec2, past: f32| {
        Task::Until(Cond::GuardGoing {
            name: "Pieter",
            toward,
            past,
        })
    };
    // Anchor guards the quay right by the start: the salt beef by the
    // boat buys his friendship before he smells the thief.
    let mut plan = take(layout, "salt_beef", "meat").to_vec();
    plan.push(Task::Throw {
        at: Vec3::new(12.75, 0.0, 16.25),
    });
    plan.extend([
        // West along the water's edge, out of the torchlight.
        Task::Crouch(true),
        go(17.75, 0.0, 21.5, Gait::Sneak),
        go(-13.0, 0.0, 21.0, Gait::Sneak),
        // Into the alley while Sigrun walks east, then up the drainpipe.
        sigrun_east,
        go(-13.0, 0.0, 0.25, Gait::Sneak),
        Task::Hold {
            yaw: EAST,
            keys: FORWARD,
            until: above(7.9),
        },
        // Across the roof well behind Matthias to the skylight.
        go(-11.0, 8.0, -10.5, Gait::Sneak),
        go(6.4, 8.0, -10.5, Gait::Sneak),
        go(6.4, 8.0, -8.0, Gait::Sneak),
        pieter(-to_desk, 1.5),
        // Down the rope and back off its foot to the east: walking forward
        // in the rope's reach would climb it again and drop him loudly.
        Task::Hold {
            yaw: WEST,
            keys: BACK,
            until: level_at(4.0, (8.2, -FAR), (FAR, FAR)),
        },
        // The desk: candle out, seal taken; the astrolabe on the shelf.
        go(8.6, 4.0, -6.4, Gait::Sneak),
        Task::Use {
            at: Vec3::new(8.75, 5.1, -5.5),
            label: "pinch",
        },
    ]);
    plan.extend(take(layout, "toll_seal", "seal"));
    plan.push(go(10.2, 4.0, -9.3, Gait::Sneak));
    plan.extend(take(layout, "brass_astrolabe", "astrolabe"));
    plan.extend([
        // Wait on the dark floor, not on the rope in Pieter's view: until
        // Pieter walks his round again (a guard who stands on guard after a
        // search would pass a single wait) and Matthias walks west on the
        // roof. Then up the rope behind Pieter's back without a stop and
        // over the edge behind Matthias.
        pieter(-to_desk, 1.5),
        Task::Until(Cond::GuardGoing {
            name: "Matthias",
            toward: Vec2::NEG_X,
            past: 0.0,
        }),
        pieter(to_desk, 0.5),
        go(7.4, 4.0, -8.0, Gait::Sneak),
        Task::Hold {
            yaw: WEST,
            keys: FORWARD,
            until: Cond::Higher(6.5),
        },
        Task::Jump {
            to: Vec3::new(6.6, 8.0, -8.1),
        },
        // Back across the roof and down the drainpipe.
        go(6.4, 8.0, -10.5, Gait::Sneak),
        go(-11.0, 8.0, -10.5, Gait::Sneak),
        go(-11.6, 8.0, 0.25, Gait::Sneak),
        Task::Hold {
            yaw: EAST,
            keys: BACK,
            until: level_at(0.0, (-FAR, -FAR), (-12.6, FAR)),
        },
        // Out of the alley while Sigrun walks east, to the boat.
        sigrun_east,
        go(-13.0, 0.0, 19.0, Gait::Sneak),
        go(-18.5, 0.0, 20.5, Gait::Sneak),
    ]);
    plan
}
