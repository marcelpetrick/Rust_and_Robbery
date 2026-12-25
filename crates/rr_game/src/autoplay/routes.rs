// SPDX-License-Identifier: GPL-3.0-or-later
//! Routes of the scripted player through the two campaign missions.
//!
//! Each route follows one documented route of `docs/design/missions.md`:
//! the walnut tree and the kitchen door in the mansion, the dirty skylight
//! in the warehouse. All three are no-kill, no-knockout routes, so the bot
//! never fights.
//! Climbs, boughs and sills are crossed with [`Task::Hold`] and
//! [`Task::Jump`]; guards are waited out with [`Cond::GuardGoing`].

use super::{Cond, EAST, FAR, Gait, NORTH, SOUTH, Task, WEST};
use crate::input::Action;
use crate::level::blueprint::LevelLayout;
use bevy::math::{Vec2, Vec3};
use rr_core::inventory::ArrowKind;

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

/// The kitchen door's leaf, to look at when lifting the latch.
const KITCHEN_DOOR: Vec3 = Vec3::new(11.75, 1.25, 3.5);
/// The torch over the kitchen door.
const KITCHEN_TORCH: Vec3 = Vec3::new(12.25, 2.4, 5.0);
/// The kitchen floor in the corner by the hall door, far from the north
/// wall, seen from the kitchen door past the hearth and the stair.
const SOUTH_WEST_CORNER: Vec3 = Vec3::new(3.9, 0.0, 7.0);
/// The kitchen's south wall west of the hearth, seen from the pantry door.
const HEARTH_WALL: Vec3 = Vec3::new(6.0, 1.5, 7.45);

/// The Kitchen Door route through the Merchant's Mansion: the key from
/// under the flowerpot, the service gate behind Konrad's back, the torch
/// over the kitchen door put out with a water arrow, the latch lifted.
/// Ottilie hears it and comes to look; the thief waits in the dark corner
/// of the yard until she gives up. Inside, everything is timed by her
/// round between the pantry post, where she looks north at the pantry
/// door, and the hearth post, where she looks west at the servants' stair:
/// past her along the north wall to the steward's room for the study key
/// while she stands at the hearth, through the hall while Bruno is in the
/// library, up the servants' stair while she stands at the pantry; through
/// the linen door into the study; then back the same way to the turnip
/// cart.
pub fn kitchen_door(layout: &LevelLayout) -> Vec<Task> {
    let konrad_north = Task::Until(Cond::GuardGoing {
        name: "Konrad",
        toward: Vec2::NEG_Y,
        past: -2.0,
    });
    // Bruno walks into the library, west through its door.
    let bruno_in_library = Task::Until(Cond::GuardGoing {
        name: "Bruno",
        toward: Vec2::NEG_X,
        past: 4.0,
    });
    // Ottilie comes to her pantry post and stands there looking north,
    // her back to the servants' stair: about 4 s of her 11 s round.
    let ottilie_at_pantry = Task::Until(Cond::GuardGoing {
        name: "Ottilie",
        toward: Vec2::new(0.22, -0.97),
        past: -1.5,
    });
    // Ottilie walks west to her hearth post and stands there looking west,
    // her back to the north wall: about 3 s of her round.
    let ottilie_at_hearth = Task::Until(Cond::GuardGoing {
        name: "Ottilie",
        toward: Vec2::new(-0.95, 0.32),
        past: -6.2,
    });
    let mut plan = vec![
        go(8.0, 0.0, 27.0, Gait::Walk),
        go(16.25, 0.0, 23.7, Gait::Walk),
    ];
    plan.extend(take(layout, "service_gate_key", "gate key"));
    plan.extend([
        // Behind the street wall, out of sight of the yard, until Konrad
        // walks north past the kitchen door.
        go(15.0, 0.0, 23.0, Gait::Walk),
        Task::Crouch(true),
        konrad_north,
        go(18.0, 0.0, 23.0, Gait::Sneak),
        go(18.0, 0.0, 19.5, Gait::Sneak),
        go(16.5, 0.0, 12.0, Gait::Sneak),
        // The torch over the kitchen door out: water makes no noise.
        Task::Press(Action::Slot3),
        Task::Arrow(ArrowKind::Water),
        Task::Shoot {
            at: KITCHEN_TORCH,
            until: Cond::LightOut(KITCHEN_TORCH),
        },
        go(12.75, 0.0, 3.4, Gait::Sneak),
        Task::Use {
            at: KITCHEN_DOOR,
            label: "kitchen door",
        },
        // Ottilie heard the latch: into the dark corner by the yard wall
        // until she has looked and gone back to her chores.
        go(12.9, 0.0, 7.3, Gait::Sneak),
        Task::Until(Cond::Calm("Ottilie")),
        // Back to the dark doorway while she looks north at the pantry.
        // A blunt arrow into the far corner by the hall door; while she
        // walks over to look, in along the north wall, well away from her:
        // on the stone floor she turned to a sneaking step 3.2 m away.
        ottilie_at_pantry,
        go(12.75, 0.0, 3.4, Gait::Sneak),
        go(12.3, 0.0, 3.35, Gait::Sneak),
        Task::Arrow(ArrowKind::Blunt),
        Task::Shoot {
            at: SOUTH_WEST_CORNER,
            until: Cond::Looking("Ottilie"),
        },
        Task::Until(Cond::GuardGoing {
            name: "Ottilie",
            toward: Vec2::new(-0.8, 0.6),
            past: -2.5,
        }),
        go(11.2, 0.0, 3.2, Gait::Sneak),
        go(10.6, 0.0, 1.0, Gait::Sneak),
        go(8.0, 0.0, 0.9, Gait::Sneak),
        go(7.5, 0.0, -0.6, Gait::Sneak),
        go(9.0, 0.0, -3.3, Gait::Sneak),
    ]);
    plan.extend(take(layout, "study_key", "study key"));
    plan.extend([
        // Through the hall behind Bruno's back to the kitchen's hall door.
        go(4.2, 0.0, -3.0, Gait::Sneak),
        bruno_in_library,
        go(2.5, 0.0, -3.0, Gait::Sneak),
        go(2.5, 0.0, 6.4, Gait::Sneak),
        go(2.6, 0.0, 6.5, Gait::Sneak),
        // Up the servants' stair while Ottilie stands by the pantry.
        ottilie_at_pantry,
        go(4.25, 0.0, 6.2, Gait::Sneak),
        Task::Hold {
            yaw: NORTH,
            keys: FORWARD,
            until: above(3.4),
        },
        go(4.6, 3.5, 0.9, Gait::Sneak),
        go(9.5, 3.5, 0.9, Gait::Sneak),
        go(9.5, 3.5, -2.0, Gait::Sneak),
        go(7.0, 3.5, -4.6, Gait::Sneak),
        Task::Use {
            at: Vec3::new(7.5, 4.4, -3.25),
            label: "pinch",
        },
    ]);
    plan.extend(take(layout, "silver_reliquary", "reliquary"));
    plan.extend(take(layout, "gilded_inkwell", "inkwell"));
    plan.push(go(9.5, 3.5, -4.0, Gait::Sneak));
    plan.extend(take(layout, "petty_cash", "petty cash"));
    plan.extend([
        // Back to the top of the servants' stair.
        go(9.5, 3.5, -2.0, Gait::Sneak),
        go(9.5, 3.5, 0.9, Gait::Sneak),
        go(4.25, 3.5, 0.9, Gait::Sneak),
        // Down the moment Ottilie comes to the pantry post, and into the
        // dark of the hall door before she turns.
        ottilie_at_hearth,
        ottilie_at_pantry,
        go(4.25, 0.0, 6.2, Gait::Sneak),
        go(2.6, 0.0, 6.5, Gait::Sneak),
        go(2.5, 0.0, 6.4, Gait::Sneak),
        // Through the hall while Bruno is in the library, to the pantry
        // door.
        bruno_in_library,
        go(2.5, 0.0, -3.0, Gait::Sneak),
        go(4.2, 0.0, -3.0, Gait::Sneak),
        go(7.5, 0.0, -0.6, Gait::Sneak),
        // When she stands at the hearth, a blunt arrow at the wall beside
        // it; while she looks there, across the kitchen behind her back.
        ottilie_at_hearth,
        Task::Shoot {
            at: HEARTH_WALL,
            until: Cond::Looking("Ottilie"),
        },
        go(8.0, 0.0, 0.9, Gait::Sneak),
        go(10.6, 0.0, 1.0, Gait::Sneak),
        go(11.2, 0.0, 3.2, Gait::Sneak),
        go(13.0, 0.0, 3.4, Gait::Sneak),
        // Out of the yard behind Konrad, back along the street.
        go(16.5, 0.0, 12.0, Gait::Sneak),
        go(18.0, 0.0, 19.5, Gait::Sneak),
        go(18.0, 0.0, 23.0, Gait::Sneak),
        Task::Crouch(false),
        go(8.0, 0.0, 27.0, Gait::Walk),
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
