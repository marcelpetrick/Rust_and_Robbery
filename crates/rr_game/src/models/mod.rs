// SPDX-License-Identifier: GPL-3.0-or-later
//! Procedural models: mesh building blocks, props, flames and their engine
//! glue.
//!
//! A [`Model`] is plain data: one mesh per [`Mat`]. [`PropKind`] names
//! every prop the levels place; [`build`] makes its model. The
//! [`ModelLibrary`] resource turns each distinct prop into engine meshes
//! once and hands out shared handles, so a room full of candles costs a
//! few meshes, not hundreds.

pub mod fixtures;
pub mod flame;
pub mod foliage;
pub mod furniture;
pub mod geom;
pub mod pickups;
pub mod props;

use crate::level::mesh::{MeshData, to_mesh};
use crate::textures::{GameMaterials, Mat};
use bevy::light::NotShadowCaster;
use bevy::math::Mat4;
use bevy::prelude::*;
use rr_core::foliage::{BushSize, Species};
use std::collections::HashMap;

#[cfg(test)]
thread_local! {
    /// Every mesh given to [`Model::add`] on this thread, before it is
    /// merged, while a test records them (see `tests::added_parts`).
    pub(crate) static ADDED: std::cell::RefCell<Option<Vec<(Mat, MeshData)>>> =
        const { std::cell::RefCell::new(None) };
}

/// A finished model: one mesh per material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    /// Mesh of each material, in the order first used.
    pub pieces: Vec<(Mat, MeshData)>,
}

impl Model {
    /// Adds a mesh, merging it into the piece of the same material.
    pub fn add(&mut self, mat: Mat, mesh: &MeshData) {
        #[cfg(test)]
        ADDED.with_borrow_mut(|parts| {
            if let Some(parts) = parts {
                parts.push((mat, mesh.clone()));
            }
        });
        self.merge(mat, mesh);
    }

    /// Merges a mesh into the piece of the same material.
    fn merge(&mut self, mat: Mat, mesh: &MeshData) {
        match self.pieces.iter_mut().find(|(m, _)| *m == mat) {
            Some((_, data)) => geom::append(data, mesh),
            None => self.pieces.push((mat, mesh.clone())),
        }
    }

    /// Adds a mesh whose texture coordinates span `0..=1` whatever its
    /// size (a lathe, tube or ellipsoid), after rescaling them to `mat`'s
    /// texture size (see [`geom::fit_uvs`]), so a scan shows at its real
    /// scale. Round the part, U is then stretched to a whole number of
    /// scan repeats (see [`Mat::scan_repeat`] and [`geom::whole_repeats`]),
    /// so the texture meets itself at the seam.
    pub fn add_fitted(&mut self, mat: Mat, mesh: &MeshData) {
        self.add(mat, &fitted(mat, mesh));
    }

    /// Like [`Self::add_fitted`], for a ring that also closes along its
    /// length (a [`geom::tube_loop`] or a torus): V too is stretched to a
    /// whole number of scan repeats.
    pub fn add_fitted_loop(&mut self, mat: Mat, mesh: &MeshData) {
        let mut ring = fitted(mat, mesh);
        geom::whole_repeats(&mut ring, 1, mat.scan_repeat());
        self.add(mat, &ring);
    }

    /// Adds every piece of `other`, merging by material.
    pub fn add_all(&mut self, other: &Self) {
        for (mat, data) in &other.pieces {
            self.merge(*mat, data);
        }
    }

    /// The model moved by an affine transform.
    #[must_use]
    pub fn moved(&self, m: Mat4) -> Self {
        Self {
            pieces: self
                .pieces
                .iter()
                .map(|(mat, data)| (*mat, geom::transformed(data, m)))
                .collect(),
        }
    }

    /// Smallest and largest corner of all vertices (zero for an empty
    /// model).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut points = self
            .pieces
            .iter()
            .flat_map(|(_, d)| d.positions.iter().map(|p| Vec3::from_array(*p)))
            .peekable();
        if points.peek().is_none() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        points.fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }

    /// Number of triangles over all pieces.
    pub fn triangles(&self) -> usize {
        self.pieces.iter().map(|(_, d)| d.indices.len() / 3).sum()
    }

    /// True when this model uses `mat`.
    pub fn uses(&self, mat: Mat) -> bool {
        self.pieces.iter().any(|(m, _)| *m == mat)
    }
}

/// `mesh` with its texture coordinates rescaled to `mat`'s texture size
/// and U stretched to whole scan repeats (see [`Model::add_fitted`]).
fn fitted(mat: Mat, mesh: &MeshData) -> MeshData {
    let mut fitted = mesh.clone();
    geom::fit_uvs(&mut fitted, mat.world_size());
    geom::whole_repeats(&mut fitted, 0, mat.scan_repeat());
    fitted
}

/// Every prop a level can place. Sizes are in metres; seeds pick one of a
/// few variants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropKind {
    /// A candle in its dish; `height` is the wick top above the base.
    Candle {
        /// Wick top above the base.
        height: f32,
        /// Variant.
        seed: u32,
    },
    /// An iron floor stand for a candle, its pan at `height`.
    CandleStand {
        /// Top of the drip pan.
        height: f32,
    },
    /// A torch whose origin is the base of its flame.
    Torch {
        /// Variant.
        seed: u32,
    },
    /// A brazier on legs, its rim at `height`.
    Brazier {
        /// Rim height.
        height: f32,
        /// Variant.
        seed: u32,
    },
    /// A loaf of bread.
    Bread {
        /// Variant.
        seed: u32,
    },
    /// An apple.
    Apple {
        /// Variant.
        seed: u32,
    },
    /// A wedge of cheese.
    Cheese {
        /// Variant.
        seed: u32,
    },
    /// A smoked ham hock for a dog.
    Meat,
    /// A silver goblet.
    Goblet {
        /// Variant.
        seed: u32,
    },
    /// A silver lidded jar.
    Jar {
        /// Variant.
        seed: u32,
    },
    /// A leather coin purse.
    CoinPurse {
        /// Variant.
        seed: u32,
    },
    /// The lucky spoon.
    Spoon {
        /// Variant.
        seed: u32,
    },
    /// A bow lying flat.
    Bow {
        /// Variant.
        seed: u32,
    },
    /// A quiver lying on its side.
    Quiver {
        /// Variant.
        seed: u32,
    },
    /// A table filling `size` (length along X), its top at `size.y`.
    Table {
        /// Width, height and depth.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// A trestle bench filling `size`, with a back rail `back` metres
    /// above the seat on its -Z side (none at zero).
    Bench {
        /// Width, seat height and depth.
        size: Vec3,
        /// Height of the back above the seat.
        back: f32,
        /// Variant.
        seed: u32,
    },
    /// A chair facing +Z (a stool when `back` is not above the seat).
    Chair {
        /// Seat width, seat height and seat depth.
        size: Vec3,
        /// Top of the back above the floor.
        back: f32,
        /// Variant.
        seed: u32,
    },
    /// An iron-bound chest filling `size`, its lock on +Z.
    Chest {
        /// Width, height and depth.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// The fixed body of an openable chest filling `size`, its lock on +Z;
    /// with a padlock hanging on the hasp when `padlock` is set.
    ChestBody {
        /// Width, height and depth.
        size: Vec3,
        /// Variant.
        seed: u32,
        /// A padlock hangs on the hasp.
        padlock: bool,
    },
    /// The lid of an openable chest, relative to its hinge (see
    /// [`furniture::ChestParts`]).
    ChestLid {
        /// Width, height and depth of the whole chest.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// A small heap of silver and brass coins on the ground.
    Coins {
        /// Variant.
        seed: u32,
    },
    /// A slatted crate filling `size`, flat on top.
    Crate {
        /// Width, height and depth.
        size: Vec3,
        /// Dark oak instead of light.
        dark: bool,
        /// Variant.
        seed: u32,
    },
    /// A standing barrel, `radius` at its belly.
    Barrel {
        /// Radius at the belly.
        radius: f32,
        /// Height.
        height: f32,
        /// Variant.
        seed: u32,
    },
    /// A bookcase filling `size`, open to +Z, full of books.
    Bookcase {
        /// Width, height and depth.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// A pedestal desk filling `size`, its top at `size.y`.
    Desk {
        /// Width, height and depth.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// A four-poster bed filling `size`, its head at -Z (see
    /// [`fixtures::bed`]).
    Bed {
        /// Width, mattress top (at most [`fixtures::BED_TOP_MAX`]) and
        /// length.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// A straw pallet with a blanket filling `size`, its head at -Z.
    StrawPallet {
        /// Width, height and length.
        size: Vec3,
        /// Variant.
        seed: u32,
    },
    /// A ladder `height` tall with its rails `width` apart across X.
    Ladder {
        /// Rail length.
        height: f32,
        /// Distance between the rail axes.
        width: f32,
        /// Variant.
        seed: u32,
    },
    /// A plank door leaf filling `size`, hinged on -X (see
    /// [`fixtures::door_leaf`]); a pair of leaves when `double`.
    DoorLeaf {
        /// Width, height and thickness.
        size: Vec3,
        /// Two leaves meeting in the middle.
        double: bool,
        /// Variant.
        seed: u32,
    },
    /// A knotted rope hanging `length` metres below a bar along Z through
    /// the origin (see [`fixtures::rope`]).
    Rope {
        /// Drop from the bar to the rope's foot.
        length: f32,
        /// Variant.
        seed: u32,
    },
    /// A pan hanging by the loop of its handle from the origin.
    Pan {
        /// Variant.
        seed: u32,
    },
    /// A kitchen pot, cauldron or jug.
    Pot {
        /// Variant.
        seed: u32,
    },
    /// An open shelf rack filling `size`, open to +Z.
    Shelf {
        /// Width, height and depth.
        size: Vec3,
        /// Number of shelf boards.
        boards: u32,
        /// Variant.
        seed: u32,
    },
    /// A straw archery butt with a painted face (see
    /// [`fixtures::archery_butt`]).
    ArcheryButt {
        /// Variant.
        seed: u32,
    },
    /// A tree standing on its foot at the origin.
    Tree {
        /// Oak, birch or pine.
        species: Species,
        /// Look of this one tree (not folded into a few variants).
        seed: u32,
    },
    /// A bush standing on its foot at the origin.
    Bush {
        /// Small or large.
        size: BushSize,
        /// Look of this one bush.
        seed: u32,
    },
    /// A clipped box hedge filling `size`, centred on the origin along X
    /// with its foot at y = 0. A wall: levels put it on a blocker.
    ClippedHedge {
        /// Length, height and depth.
        size: Vec3,
    },
    /// A loose, shaggy hedge centred on the origin, running along X and
    /// notched from the top. Cover you can walk into.
    LooseHedge {
        /// Length along X.
        length: f32,
        /// Look of this one hedge.
        seed: u32,
    },
}

/// Number of distinct variants per seeded prop; seeds wrap to it so the
/// library stays small.
pub const VARIANTS: u32 = 4;

/// A length rounded to whole millimetres, so sizes that look the same
/// share meshes.
fn round_mm(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

impl PropKind {
    /// False for the fittings of a lamp with a shadow map (a torch, a
    /// brazier): a lamp must not shadow the ground with its own bracket or
    /// bowl (WISH-083). The fitting then casts no shadow from any light. A
    /// candle has no shadow map, so a candle stand keeps its shadows.
    pub fn casts_shadow(self) -> bool {
        !matches!(self, Self::Torch { .. } | Self::Brazier { .. })
    }

    /// The same prop with its seed wrapped to one of [`VARIANTS`] and
    /// sizes rounded to millimetres, so equal-looking props share meshes.
    #[must_use]
    pub fn canonical(self) -> Self {
        let mm = round_mm;
        let s = |seed: u32| seed % VARIANTS;
        match self {
            Self::Candle { height, seed } => Self::Candle {
                height: mm(height),
                seed: s(seed),
            },
            Self::CandleStand { height } => Self::CandleStand { height: mm(height) },
            Self::Torch { seed } => Self::Torch { seed: s(seed) },
            Self::Brazier { height, seed } => Self::Brazier {
                height: mm(height),
                seed: s(seed),
            },
            Self::Bread { seed } => Self::Bread { seed: s(seed) },
            Self::Apple { seed } => Self::Apple { seed: s(seed) },
            Self::Cheese { seed } => Self::Cheese { seed: s(seed) },
            Self::Meat => Self::Meat,
            Self::Goblet { seed } => Self::Goblet { seed: s(seed) },
            Self::Jar { seed } => Self::Jar { seed: s(seed) },
            Self::CoinPurse { seed } => Self::CoinPurse { seed: s(seed) },
            Self::Spoon { seed } => Self::Spoon { seed: s(seed) },
            Self::Bow { seed } => Self::Bow { seed: s(seed) },
            Self::Quiver { seed } => Self::Quiver { seed: s(seed) },
            Self::Table { size, seed } => Self::Table {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::Bench { size, back, seed } => Self::Bench {
                size: size.map(mm),
                back: mm(back),
                seed: s(seed),
            },
            Self::Chair { size, back, seed } => Self::Chair {
                size: size.map(mm),
                back: mm(back),
                seed: s(seed),
            },
            Self::Chest { size, seed } => Self::Chest {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::ChestBody {
                size,
                seed,
                padlock,
            } => Self::ChestBody {
                size: size.map(mm),
                seed: s(seed),
                padlock,
            },
            Self::ChestLid { size, seed } => Self::ChestLid {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::Coins { seed } => Self::Coins { seed: s(seed) },
            Self::Crate { size, dark, seed } => Self::Crate {
                size: size.map(mm),
                dark,
                seed: s(seed),
            },
            Self::Barrel {
                radius,
                height,
                seed,
            } => Self::Barrel {
                radius: mm(radius),
                height: mm(height),
                seed: s(seed),
            },
            Self::Bookcase { size, seed } => Self::Bookcase {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::Desk { size, seed } => Self::Desk {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::Bed { size, seed } => Self::Bed {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::StrawPallet { size, seed } => Self::StrawPallet {
                size: size.map(mm),
                seed: s(seed),
            },
            Self::Ladder {
                height,
                width,
                seed,
            } => Self::Ladder {
                height: mm(height),
                width: mm(width),
                seed: s(seed),
            },
            Self::DoorLeaf { size, double, seed } => Self::DoorLeaf {
                size: size.map(mm),
                double,
                seed: s(seed),
            },
            Self::Rope { length, seed } => Self::Rope {
                length: mm(length),
                seed: s(seed),
            },
            Self::Pan { seed } => Self::Pan { seed: s(seed) },
            Self::Pot { seed } => Self::Pot { seed: s(seed) },
            Self::Shelf { size, boards, seed } => Self::Shelf {
                size: size.map(mm),
                boards,
                seed: s(seed),
            },
            Self::ArcheryButt { seed } => Self::ArcheryButt { seed: s(seed) },
            // Plants keep their whole seed: no two may look the same.
            Self::Tree { .. } | Self::Bush { .. } => self,
            Self::ClippedHedge { size } => Self::ClippedHedge { size: size.map(mm) },
            Self::LooseHedge { length, seed } => Self::LooseHedge {
                length: mm(length),
                seed,
            },
        }
    }
}

/// Builds the model of a prop.
pub fn build(kind: PropKind) -> Model {
    match kind {
        PropKind::Candle { height, seed } => props::candle(height, seed),
        PropKind::CandleStand { height } => props::candle_stand(height),
        PropKind::Torch { seed } => props::torch(seed),
        PropKind::Brazier { height, seed } => props::brazier(height, seed),
        PropKind::Bread { seed } => props::bread(seed),
        PropKind::Apple { seed } => props::apple(seed),
        PropKind::Cheese { seed } => props::cheese(seed),
        PropKind::Meat => props::meat(),
        PropKind::Goblet { seed } => props::goblet(seed),
        PropKind::Jar { seed } => props::jar(seed),
        PropKind::CoinPurse { seed } => props::coin_purse(seed),
        PropKind::Spoon { seed } => props::spoon(seed),
        PropKind::Bow { seed } => props::bow(seed),
        PropKind::Quiver { seed } => props::quiver(seed),
        PropKind::Table { size, seed } => furniture::table(size, seed),
        PropKind::Bench { size, back, seed } => furniture::bench(size, back, seed),
        PropKind::Chair { size, back, seed } => furniture::chair(size, back, seed),
        PropKind::Chest { size, seed } => furniture::chest(size, seed),
        PropKind::ChestBody {
            size,
            seed,
            padlock,
        } => furniture::chest_parts(size, seed, padlock).body,
        PropKind::ChestLid { size, seed } => furniture::chest_parts(size, seed, false).lid,
        PropKind::Coins { seed } => props::coins(seed),
        PropKind::Crate { size, dark, seed } => furniture::wooden_crate(size, dark, seed),
        PropKind::Barrel {
            radius,
            height,
            seed,
        } => furniture::barrel(radius, height, seed),
        PropKind::Bookcase { size, seed } => furniture::bookcase(size, seed),
        PropKind::Desk { size, seed } => furniture::desk(size, seed),
        PropKind::Bed { size, seed } => fixtures::bed(size, seed),
        PropKind::StrawPallet { size, seed } => fixtures::straw_pallet(size, seed),
        PropKind::Ladder {
            height,
            width,
            seed,
        } => fixtures::ladder(height, width, seed),
        PropKind::DoorLeaf { size, double, seed } => fixtures::door_leaf(size, double, seed),
        PropKind::Rope { length, seed } => fixtures::rope(length, seed),
        PropKind::Pan { seed } => fixtures::pan(seed),
        PropKind::Pot { seed } => fixtures::pot(seed),
        PropKind::Shelf { size, boards, seed } => fixtures::shelf(size, boards, seed),
        PropKind::ArcheryButt { seed } => fixtures::archery_butt(seed),
        PropKind::Tree { species, seed } => foliage::tree(species, seed),
        PropKind::Bush { size, seed } => foliage::bush(size, seed),
        PropKind::ClippedHedge { size } => foliage::clipped_hedge(size),
        PropKind::LooseHedge { length, seed } => foliage::loose_hedge(length, seed),
    }
}

/// Engine meshes of every prop built so far, shared between all copies.
#[derive(Resource, Debug, Clone, Default)]
pub struct ModelLibrary {
    built: HashMap<String, Built>,
    cloth: HashMap<String, Handle<Mesh>>,
}

/// One built prop: its mesh handles and its bounds.
#[derive(Debug, Clone)]
struct Built {
    parts: Vec<(Handle<Mesh>, Mat)>,
    bounds: (Vec3, Vec3),
}

impl ModelLibrary {
    /// Mesh handles and materials of `kind`, building them on first use.
    pub fn parts(&mut self, kind: PropKind, meshes: &mut Assets<Mesh>) -> Vec<(Handle<Mesh>, Mat)> {
        self.entry(kind, meshes).parts.clone()
    }

    /// Bounds of the model of `kind` (see [`Model::bounds`]).
    pub fn bounds(&mut self, kind: PropKind, meshes: &mut Assets<Mesh>) -> (Vec3, Vec3) {
        self.entry(kind, meshes).bounds
    }

    fn entry(&mut self, kind: PropKind, meshes: &mut Assets<Mesh>) -> &Built {
        let kind = kind.canonical();
        self.built.entry(format!("{kind:?}")).or_insert_with(|| {
            let model = build(kind);
            let bounds = model.bounds();
            Built {
                parts: model
                    .pieces
                    .into_iter()
                    .map(|(mat, data)| (meshes.add(to_mesh(data)), mat))
                    .collect(),
                bounds,
            }
        })
    }

    /// Mesh of a piece of cloth whose texture repeats every `tile` metres,
    /// built on first use and shared like a prop's (see
    /// [`fixtures::Fabric::canonical`]).
    pub fn fabric(
        &mut self,
        fabric: fixtures::Fabric,
        tile: f32,
        meshes: &mut Assets<Mesh>,
    ) -> Handle<Mesh> {
        let fabric = fabric.canonical();
        self.cloth
            .entry(format!("{fabric:?} {tile}"))
            .or_insert_with(|| meshes.add(to_mesh(fixtures::fabric(fabric, tile))))
            .clone()
    }

    /// Number of distinct props built.
    pub fn len(&self) -> usize {
        self.built.len()
    }

    /// True before any prop was built.
    pub fn is_empty(&self) -> bool {
        self.built.is_empty()
    }
}

/// Spawns the parts of `kind` as children of `parent`.
pub fn attach_model(
    commands: &mut Commands,
    library: &mut ModelLibrary,
    meshes: &mut Assets<Mesh>,
    palette: &GameMaterials,
    parent: Entity,
    kind: PropKind,
    local: Transform,
) {
    for (mesh, mat) in library.parts(kind, meshes) {
        let mut part = commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(palette.get(mat)),
            local,
            ChildOf(parent),
        ));
        if !kind.casts_shadow() {
            part.insert(NotShadowCaster);
        }
    }
}

/// Spawns a prop at `at`, turned by `yaw` about +Y, with `tag` on the
/// root. Returns the root entity.
pub fn spawn_prop(
    commands: &mut Commands,
    library: &mut ModelLibrary,
    meshes: &mut Assets<Mesh>,
    palette: &GameMaterials,
    kind: PropKind,
    at: Vec3,
    yaw: f32,
    tag: impl Bundle,
) -> Entity {
    let root = commands
        .spawn((
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            tag,
        ))
        .id();
    attach_model(
        commands,
        library,
        meshes,
        palette,
        root,
        kind,
        Transform::IDENTITY,
    );
    root
}

/// Shared model meshes for levels and pickups.
#[derive(Debug, Default)]
pub struct ModelsPlugin;

impl Plugin for ModelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModelLibrary>()
            .init_resource::<pickups::GlintLook>()
            .add_plugins(flame::FlamePlugin)
            // After every Update command is applied, so a pickup spawned
            // and removed in the same frame (a quickload) is never dressed.
            .add_systems(
                PostUpdate,
                (
                    pickups::dress_pickups,
                    pickups::show_glint,
                    pickups::show_sparkles,
                )
                    .chain()
                    .before(TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
pub(crate) mod tests;
