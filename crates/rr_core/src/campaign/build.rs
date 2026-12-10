// SPDX-License-Identifier: GPL-3.0-or-later
//! Small constructors shared by the mission layouts.

use crate::ai::GuardId;
use crate::light::{LightId, LightKind};

use super::layout::{
    DoorAccess, GuardDef, GuardRole, ItemDef, ItemRole, LightDef, Piece, PieceKind, Surface, p,
};

/// A 0.2 m thick floor with its top at `h`.
pub(super) fn floor(id: &'static str, surface: Surface, h: f32, x: [f32; 2], z: [f32; 2]) -> Piece {
    Piece::new(
        id,
        PieceKind::Floor(surface),
        [x[0], h - 0.2, z[0]],
        [x[1], h, z[1]],
    )
}

/// A 0.5 m thick slab with its top at `h`: an upper floor or a roof. It is
/// thick enough to hold the ceiling of the storey below.
pub(super) fn slab(id: &'static str, surface: Surface, h: f32, x: [f32; 2], z: [f32; 2]) -> Piece {
    Piece::new(
        id,
        PieceKind::Floor(surface),
        [x[0], h - 0.5, z[0]],
        [x[1], h, z[1]],
    )
}

/// A wall.
pub(super) fn wall(id: &'static str, min: [f32; 3], max: [f32; 3]) -> Piece {
    Piece::new(id, PieceKind::Wall, min, max)
}

/// Furniture or another solid prop.
pub(super) fn solid(id: &'static str, min: [f32; 3], max: [f32; 3]) -> Piece {
    Piece::new(id, PieceKind::Solid, min, max)
}

/// A door opening.
pub(super) fn door(id: &'static str, access: DoorAccess, min: [f32; 3], max: [f32; 3]) -> Piece {
    Piece::new(id, PieceKind::Door(access), min, max)
}

/// A light with its kind's default radius.
pub(super) fn light(id: u32, kind: LightKind, pos: [f32; 3]) -> LightDef {
    LightDef {
        id: LightId(id),
        kind,
        pos: p(pos[0], pos[1], pos[2]),
        radius: kind.default_radius(),
    }
}

/// An item.
pub(super) fn item(
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    value: u32,
    role: ItemRole,
    pos: [f32; 3],
) -> ItemDef {
    ItemDef {
        id,
        name,
        blurb,
        value,
        role,
        pos: p(pos[0], pos[1], pos[2]),
    }
}

/// A person with a looping route.
pub(super) fn guard(id: u32, name: &'static str, role: GuardRole, route: &[[f32; 3]]) -> GuardDef {
    GuardDef {
        id: GuardId(id),
        name,
        role,
        route: route.iter().map(|w| p(w[0], w[1], w[2])).collect(),
    }
}
