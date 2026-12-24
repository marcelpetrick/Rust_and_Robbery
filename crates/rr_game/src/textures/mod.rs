// SPDX-License-Identifier: GPL-3.0-or-later
//! Original procedural textures, generated at startup, and the material
//! palette built from them.
//!
//! [`TexturePlugin`] paints every [`TextureKind`] once (in parallel), uploads
//! albedo, normal and occlusion-roughness-metal maps with full mip chains and
//! repeat sampling, and publishes one [`StandardMaterial`] per [`Mat`] in the
//! [`GameMaterials`] resource. With [`TextureSource::Scanned`] the large
//! surfaces use the embedded photo-scanned maps of [`scanned`] instead; the
//! painted textures stay for everything else and as the fallback.

pub mod craft;
pub mod noise;
pub mod patterns;
pub mod scanned;

use bevy::asset::RenderAssetUsages;
use bevy::color::LinearRgba;
use bevy::image::{Image, ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{ComputeTaskPool, TaskPool};
use patterns::{AMBER, PixelMaps, TextureKind, paint_with};
pub use scanned::{Scan, TextureSource};
use scanned::{ScanImages, scanned_material};
use std::collections::HashMap;

/// Every material used to dress the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mat {
    /// Limestone ashlar for walls.
    Limestone,
    /// Darker limestone for caps, plinths and trims.
    StoneTrim,
    /// Lime plaster.
    Plaster,
    /// Smoked oak.
    Oak,
    /// Old, darker oak for beams and posts.
    OakDark,
    /// Cobbled paving.
    Cobble,
    /// Packed earth and grass.
    Ground,
    /// Straw.
    Straw,
    /// Dark iron.
    Iron,
    /// Linen-coloured target face.
    Linen,
    /// Ochre-red paint on targets.
    TargetPaint,
    /// Glowing candle or torch flame.
    Flame,
    /// Glowing coals in a brazier.
    Ember,
    /// Tallow candle wax.
    Wax,
    /// Bread crust.
    Crust,
    /// Silver plate.
    Silver,
    /// Brass fittings.
    Brass,
    /// Brown leather.
    Leather,
    /// Nearly black, oiled leather.
    LeatherDark,
    /// Quilted gambeson.
    Quilt,
    /// Natural wool cloth.
    Wool,
    /// Linen cloth for shirts and sacks.
    Cloth,
    /// Apple skin, red going to green.
    Apple,
    /// Pale yellow cheese.
    Cheese,
    /// Furrowed brown bark of oaks, pines and bushes.
    Bark,
    /// Pale, papery birch bark.
    BirchBark,
    /// Mid-green leaves.
    Leaves,
    /// Shaded, dark green leaves.
    LeavesDark,
    /// Light, yellowish birch leaves.
    LeavesLight,
    /// Dark, blue-green pine needles.
    Needles,
    /// Felted wool: the painted wool without the knitted scan, for hair,
    /// eyebrows and cloth-bound books.
    Felt,
    /// Linen bed sheets, mattresses and pillows.
    Bedding,
    /// Thin cord and thread (purse strings, bowstrings, stitches): the
    /// painted cloth, too fine for the woven scan.
    Cord,
    /// Laid hemp rope and the twine that lashes straw bales.
    Rope,
}

impl Mat {
    /// Every material, in a stable order.
    pub const ALL: [Self; 34] = [
        Self::Limestone,
        Self::StoneTrim,
        Self::Plaster,
        Self::Oak,
        Self::OakDark,
        Self::Cobble,
        Self::Ground,
        Self::Straw,
        Self::Iron,
        Self::Linen,
        Self::TargetPaint,
        Self::Flame,
        Self::Ember,
        Self::Wax,
        Self::Crust,
        Self::Silver,
        Self::Brass,
        Self::Leather,
        Self::LeatherDark,
        Self::Quilt,
        Self::Wool,
        Self::Cloth,
        Self::Apple,
        Self::Cheese,
        Self::Bark,
        Self::BirchBark,
        Self::Leaves,
        Self::LeavesDark,
        Self::LeavesLight,
        Self::Needles,
        Self::Felt,
        Self::Bedding,
        Self::Cord,
        Self::Rope,
    ];

    /// The painted texture this material uses, if any.
    pub fn texture(self) -> Option<TextureKind> {
        match self {
            Self::Limestone | Self::StoneTrim => Some(TextureKind::Limestone),
            Self::Plaster | Self::Linen | Self::TargetPaint | Self::BirchBark | Self::Bedding => {
                Some(TextureKind::Plaster)
            }
            Self::Oak | Self::OakDark | Self::Bark => Some(TextureKind::Oak),
            Self::Cobble => Some(TextureKind::Cobble),
            Self::Ground | Self::Leaves | Self::LeavesDark | Self::LeavesLight | Self::Needles => {
                Some(TextureKind::Ground)
            }
            Self::Straw => Some(TextureKind::Straw),
            Self::Iron => Some(TextureKind::Iron),
            Self::Wax | Self::Cheese => Some(TextureKind::Wax),
            Self::Crust => Some(TextureKind::Crust),
            Self::Silver => Some(TextureKind::Silver),
            Self::Brass => Some(TextureKind::Brass),
            Self::Leather | Self::LeatherDark => Some(TextureKind::Leather),
            Self::Quilt => Some(TextureKind::Quilt),
            Self::Wool | Self::Felt => Some(TextureKind::Wool),
            Self::Cloth | Self::Cord | Self::Rope => Some(TextureKind::Cloth),
            Self::Flame | Self::Ember | Self::Apple => None,
        }
    }

    /// The photo-scanned surface this material uses when scans are on.
    pub fn scan(self) -> Option<Scan> {
        match self {
            Self::Limestone => Some(Scan::Limestone),
            Self::StoneTrim => Some(Scan::StoneTrim),
            Self::Plaster => Some(Scan::Plaster),
            Self::Oak => Some(Scan::Oak),
            Self::OakDark => Some(Scan::OakDark),
            Self::Cobble => Some(Scan::Cobble),
            Self::Ground => Some(Scan::Ground),
            Self::Straw => Some(Scan::Straw),
            Self::Leather | Self::LeatherDark => Some(Scan::Leather),
            Self::Quilt => Some(Scan::Quilt),
            Self::Wool => Some(Scan::Wool),
            Self::Cloth | Self::Bedding => Some(Scan::Linen),
            Self::Iron => Some(Scan::Iron),
            Self::Rope => Some(Scan::Rope),
            // Target faces, sacks and loot bundles keep the painted linen;
            // felt (hair, book covers) and thin cord would show a weave or
            // knit they do not have.
            Self::Linen
            | Self::Felt
            | Self::Cord
            | Self::TargetPaint
            | Self::Flame
            | Self::Ember
            | Self::Wax
            | Self::Crust
            | Self::Silver
            | Self::Brass
            | Self::Apple
            | Self::Cheese
            // The plants keep their painted look (plan v0.7.0-look D45a).
            | Self::Bark
            | Self::BirchBark
            | Self::Leaves
            | Self::LeavesDark
            | Self::LeavesLight
            | Self::Needles => None,
        }
    }

    /// Colour multiplied with the scan (sRGB). Trims and old oak have
    /// their own darker scans, so they need no darkening tint; the grey
    /// quilting fabric is warmed to the linen of the vision palette, and
    /// the oiled leather darkens the brown leather scan to nearly black.
    /// The white wool and linen scans land on the painted colour of the
    /// undyed cloth they replace (dyed cloth aims at its own colour, see
    /// `Paint::material_in` in the guard models). The iron scan is bright
    /// raw metal: its tint darkens it to a dull grey of about 0.5, lighter
    /// than the painted iron (about 0.26), so that iron still catches torch
    /// light at night. Rope keeps the scan's own hemp brown.
    pub fn scan_tint(self) -> Color {
        match self {
            Self::Quilt => Color::srgb(1.0, 0.93, 0.8),
            // Lands on the painted oiled leather's average colour.
            Self::LeatherDark => Color::srgb(0.3, 0.35, 0.35),
            // The forest-floor scan is twice as light as grass at night
            // (albedo 0.28): darkened to 0.13, with less blue (WISH-083).
            Self::Ground => Color::srgb(0.7, 0.72, 0.62),
            // The plaster scan (albedo 0.51) outshone the torch pools:
            // darkened to about 0.33 (WISH-083).
            Self::Plaster => Color::srgb(0.86, 0.82, 0.74),
            Self::Wool => Color::srgb(0.37, 0.33, 0.29),
            Self::Cloth => Color::srgb(0.71, 0.67, 0.57),
            Self::Bedding => Color::srgb(0.67, 0.65, 0.54),
            Self::Iron => Color::srgb(0.67, 0.67, 0.67),
            _ => Color::WHITE,
        }
    }

    /// World size in metres of one texture repeat (1 m when untextured).
    pub fn world_size(self) -> f32 {
        self.texture().map_or(1.0, TextureKind::world_size)
    }

    /// One repeat of the material's scan in units of [`Self::world_size`]
    /// (the scan's world size over the painted tile), or one for a material
    /// without a scan: a seam that spans a whole number of these meets
    /// itself in the default look. Wool, iron, linen, leather and quilting
    /// give a quarter, an eighth or a half, so in their painted look
    /// (`--generated-textures`) such a seam can show.
    pub fn scan_repeat(self) -> f32 {
        self.scan()
            .map_or(1.0, |scan| scan.world_size() / self.world_size())
    }

    /// Colour multiplied with the texture (sRGB).
    pub fn tint(self) -> Color {
        match self {
            Self::StoneTrim => Color::srgb(0.78, 0.76, 0.74),
            Self::OakDark => Color::srgb(0.72, 0.7, 0.68),
            Self::Linen | Self::Bedding => Color::srgb(1.0, 0.98, 0.92),
            Self::TargetPaint => Color::srgb(0.75, 0.33, 0.24),
            Self::LeatherDark => Color::srgb(0.42, 0.4, 0.4),
            Self::Apple => Color::srgb(0.5, 0.17, 0.1),
            Self::Cheese => Color::srgb(1.0, 0.86, 0.52),
            Self::Bark => Color::srgb(0.5, 0.44, 0.38),
            Self::BirchBark => Color::srgb(0.9, 0.88, 0.82),
            Self::Leaves => Color::srgb(0.42, 0.58, 0.3),
            Self::LeavesDark => Color::srgb(0.3, 0.45, 0.24),
            Self::LeavesLight => Color::srgb(0.5, 0.6, 0.28),
            Self::Needles => Color::srgb(0.27, 0.42, 0.3),
            Self::Flame | Self::Ember => Color::BLACK,
            Self::Limestone
            | Self::Plaster
            | Self::Oak
            | Self::Cobble
            | Self::Ground
            | Self::Straw
            | Self::Iron
            | Self::Wax
            | Self::Crust
            | Self::Silver
            | Self::Brass
            | Self::Leather
            | Self::Quilt
            | Self::Wool
            | Self::Cloth
            | Self::Felt
            | Self::Cord
            | Self::Rope => Color::WHITE,
        }
    }

    /// Light emitted by the surface itself.
    pub fn emissive(self) -> LinearRgba {
        let amber = Color::srgb_u8(
            ((AMBER >> 16) & 0xFF) as u8,
            ((AMBER >> 8) & 0xFF) as u8,
            (AMBER & 0xFF) as u8,
        )
        .to_linear();
        match self {
            Self::Flame => LinearRgba::rgb(amber.red * 60.0, amber.green * 42.0, amber.blue * 18.0),
            Self::Ember => LinearRgba::rgb(amber.red * 14.0, amber.green * 4.0, amber.blue * 1.0),
            _ => LinearRgba::BLACK,
        }
    }
}

/// Generation settings; tests lower `max_size` to stay fast.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureSettings {
    /// Largest edge length in pixels of any generated texture. The
    /// photo-scanned maps keep their full size at [`Self::FULL_SIZE`] and
    /// above, and shrink in the same proportion below it (see
    /// [`scanned::scan_edge`]).
    pub max_size: u32,
}

impl TextureSettings {
    /// The default `max_size`: full quality for every texture.
    pub const FULL_SIZE: u32 = 512;
}

impl Default for TextureSettings {
    fn default() -> Self {
        Self {
            max_size: Self::FULL_SIZE,
        }
    }
}

/// Handles to the image maps of one painted surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceImages {
    /// sRGB colour.
    pub albedo: Handle<Image>,
    /// Tangent-space normal map.
    pub normal: Handle<Image>,
    /// Occlusion, roughness, metalness.
    pub orm: Handle<Image>,
}

/// The material palette, ready to put on meshes.
#[derive(Resource, Debug, Clone, Default)]
pub struct GameMaterials {
    /// One material per [`Mat`].
    pub materials: HashMap<Mat, Handle<StandardMaterial>>,
    /// Images per painted surface.
    pub images: HashMap<TextureKind, SurfaceImages>,
    /// Images per photo-scanned surface; empty with generated textures.
    pub scans: HashMap<Scan, SurfaceImages>,
    /// Average sRGB colour of each loaded scan's colour map.
    pub scan_means: HashMap<Scan, [f32; 3]>,
}

impl GameMaterials {
    /// Material handle for `mat`; a default handle if the palette is empty.
    pub fn get(&self, mat: Mat) -> Handle<StandardMaterial> {
        self.materials.get(&mat).cloned().unwrap_or_default()
    }

    /// Builds the material for `mat`: from its scan when the scan is
    /// loaded, otherwise from the painted textures. The scan's UV
    /// transform keeps meshes built for [`Mat::world_size`] working.
    pub fn material(&self, mat: Mat) -> StandardMaterial {
        match mat.scan().and_then(|s| self.scans.get(&s).map(|m| (s, m))) {
            Some((scan, maps)) => scanned_material(
                mat.scan_tint(),
                mat.world_size(),
                scan.world_size(),
                scan.finish().metallic_factor(),
                maps,
            ),
            None => material_for(mat, &self.images),
        }
    }

    /// Average sRGB colour of the scan `mat` is drawn with, before its
    /// tint; `None` when `mat` has no scan or its scan is not loaded.
    pub fn scan_mean(&self, mat: Mat) -> Option<[f32; 3]> {
        mat.scan().and_then(|s| self.scan_means.get(&s)).copied()
    }
}

/// Builds a full mip chain by 2×2 box filtering. Returns all levels
/// concatenated (largest first) and the number of levels.
pub fn mip_chain(level0: &[u8], size: u32) -> (Vec<u8>, u32) {
    let mut data = level0.to_vec();
    let mut current = level0.to_vec();
    let mut edge = size as usize;
    let mut count = 1;
    while edge > 1 {
        let next = halve(&current, edge);
        data.extend_from_slice(&next);
        current = next;
        edge /= 2;
        count += 1;
    }
    (data, count)
}

/// Halves square RGBA8 pixels of edge `edge` by 2×2 box filtering,
/// rounding each mean to the nearest value.
pub fn halve(pixels: &[u8], edge: usize) -> Vec<u8> {
    let next_edge = edge / 2;
    let mut next = Vec::with_capacity(next_edge * next_edge * 4);
    for y in 0..next_edge {
        for x in 0..next_edge {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| {
                    u32::from(pixels[((2 * y + dy) * edge + 2 * x + dx) * 4 + c])
                };
                let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                next.push(((sum + 2) / 4) as u8);
            }
        }
    }
    next
}

/// Wraps RGBA8 pixels (with mips) into a repeating, trilinear image.
pub fn make_image(level0: &[u8], size: u32, srgb: bool) -> Image {
    let format = if srgb {
        TextureFormat::Rgba8UnormSrgb
    } else {
        TextureFormat::Rgba8Unorm
    };
    let extent = Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new(
        extent,
        TextureDimension::D2,
        level0.to_vec(),
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    let (chain, mip_count) = mip_chain(level0, size);
    image.data = Some(chain);
    image.texture_descriptor.mip_level_count = mip_count;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Paints every surface, in parallel, at most `max_size` pixels wide.
pub fn paint_all(max_size: u32) -> Vec<(TextureKind, PixelMaps)> {
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    pool.scope(|scope| {
        for kind in TextureKind::ALL {
            scope.spawn(async move {
                let size = kind.size().min(max_size);
                (
                    kind,
                    paint_with(size, kind.bump(), |u, v| kind.sample(u, v)),
                )
            });
        }
    })
}

/// Builds the material for `mat` from the surface images.
pub fn material_for<S: std::hash::BuildHasher>(
    mat: Mat,
    images: &HashMap<TextureKind, SurfaceImages, S>,
) -> StandardMaterial {
    let maps = mat.texture().and_then(|k| images.get(&k));
    StandardMaterial {
        base_color: mat.tint(),
        base_color_texture: maps.map(|m| m.albedo.clone()),
        normal_map_texture: maps.map(|m| m.normal.clone()),
        metallic_roughness_texture: maps.map(|m| m.orm.clone()),
        occlusion_texture: maps.map(|m| m.orm.clone()),
        perceptual_roughness: if maps.is_some() { 1.0 } else { 0.9 },
        metallic: if maps.is_some() { 1.0 } else { 0.0 },
        emissive: mat.emissive(),
        ..default()
    }
}

/// The warning logged when `scan` failed to decode with `error`.
pub fn scan_fallback_warning(scan: Scan, error: &str) -> String {
    format!(
        "scanned texture {}: {error}; using the generated texture",
        scan.name()
    )
}

/// Uploads the decoded scans into `palette`. A scan that failed to
/// decode is left out with a warning, so its materials fall back to the
/// painted textures.
pub fn add_scans(
    palette: &mut GameMaterials,
    images: &mut Assets<Image>,
    loaded: Vec<(Scan, Result<ScanImages, String>)>,
) {
    for (scan, result) in loaded {
        match result {
            Ok(maps) => {
                let surface = SurfaceImages {
                    albedo: images.add(maps.albedo),
                    normal: images.add(maps.normal),
                    orm: images.add(maps.orm),
                };
                palette.scans.insert(scan, surface);
                palette.scan_means.insert(scan, maps.mean);
            }
            Err(e) => warn!("{}", scan_fallback_warning(scan, &e)),
        }
    }
}

/// Startup system: paints textures, decodes the scans when they are on
/// (shrunk to the texture setting), and fills [`GameMaterials`].
pub fn build_materials(
    mut commands: Commands,
    settings: Res<TextureSettings>,
    source: Res<TextureSource>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut palette = GameMaterials::default();
    for (kind, maps) in paint_all(settings.max_size) {
        let surface = SurfaceImages {
            albedo: images.add(make_image(&maps.albedo, maps.size, true)),
            normal: images.add(make_image(&maps.normal, maps.size, false)),
            orm: images.add(make_image(&maps.orm, maps.size, false)),
        };
        palette.images.insert(kind, surface);
    }
    if *source == TextureSource::Scanned {
        add_scans(
            &mut palette,
            &mut images,
            scanned::load_all(settings.max_size),
        );
    }
    for mat in Mat::ALL {
        let handle = materials.add(palette.material(mat));
        palette.materials.insert(mat, handle);
    }
    commands.insert_resource(palette);
}

/// System set that builds the material palette at startup.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct BuildMaterials;

/// Paints textures and builds the material palette at startup.
#[derive(Debug, Default)]
pub struct TexturePlugin;

impl Plugin for TexturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TextureSettings>()
            .init_resource::<TextureSource>()
            .add_systems(Startup, build_materials.in_set(BuildMaterials));
    }
}

/// Linear luminance of the colour a scan shows under `tint`: its mean
/// sRGB colour times the tint, in linear light (WISH-083 checks).
#[cfg(test)]
pub(crate) fn scan_albedo(scan: Scan, tint: Color) -> f32 {
    let map = scanned::decode(scan.files().color).unwrap();
    let [r, g, b] = scanned::mean_srgb(&map.rgba);
    let mean = Color::srgb(r, g, b).to_linear();
    let t = tint.to_linear();
    0.2126 * mean.red * t.red + 0.7152 * mean.green * t.green + 0.0722 * mean.blue * t.blue
}

/// Linear luminance of a colour (WISH-083 checks).
#[cfg(test)]
pub(crate) fn luminance(c: Color) -> f32 {
    let l = c.to_linear();
    0.2126 * l.red + 0.7152 * l.green + 0.0722 * l.blue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chain_halves_down_to_one_pixel() {
        // 4×4 image, every pixel red channel = x + 4y.
        let mut px = Vec::new();
        for i in 0..16u8 {
            px.extend_from_slice(&[i * 10, 0, 255, 255]);
        }
        let (data, levels) = mip_chain(&px, 4);
        assert_eq!(levels, 3);
        assert_eq!(data.len(), (16 + 4 + 1) * 4);
        // Level 1, pixel (0,0): mean of 0, 10, 40, 50 = 25.
        assert_eq!(&data[64..68], &[25, 0, 255, 255]);
        // Level 2: mean of the whole image red = 75.
        assert_eq!(data[80], 75);
        let (single, one) = mip_chain(&[1, 2, 3, 4], 1);
        assert_eq!(one, 1);
        assert_eq!(single, vec![1, 2, 3, 4]);
    }

    #[test]
    fn images_repeat_and_carry_mips() {
        let px = vec![128u8; 8 * 8 * 4];
        let img = make_image(&px, 8, true);
        assert_eq!(img.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb);
        assert_eq!(img.texture_descriptor.mip_level_count, 4);
        assert_eq!(img.data.as_ref().map(Vec::len), Some((64 + 16 + 4 + 1) * 4));
        let ImageSampler::Descriptor(desc) = &img.sampler else {
            panic!("expected an explicit sampler");
        };
        assert_eq!(desc.address_mode_u, ImageAddressMode::Repeat);
        assert_eq!(desc.address_mode_v, ImageAddressMode::Repeat);
        assert_eq!(desc.anisotropy_clamp, 8);
        let linear = make_image(&px, 8, false);
        assert_eq!(linear.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn material_table_is_complete_and_consistent() {
        assert_eq!(Mat::Limestone.texture(), Some(TextureKind::Limestone));
        assert_eq!(Mat::StoneTrim.texture(), Some(TextureKind::Limestone));
        assert_eq!(Mat::Linen.texture(), Some(TextureKind::Plaster));
        assert_eq!(Mat::TargetPaint.texture(), Some(TextureKind::Plaster));
        assert_eq!(Mat::OakDark.texture(), Some(TextureKind::Oak));
        assert_eq!(Mat::Cobble.texture(), Some(TextureKind::Cobble));
        assert_eq!(Mat::Ground.texture(), Some(TextureKind::Ground));
        assert_eq!(Mat::Straw.texture(), Some(TextureKind::Straw));
        assert_eq!(Mat::Iron.texture(), Some(TextureKind::Iron));
        assert_eq!(Mat::Flame.texture(), None);
        assert_eq!(Mat::Wax.texture(), Some(TextureKind::Wax));
        assert_eq!(Mat::Crust.texture(), Some(TextureKind::Crust));
        assert_eq!(Mat::Silver.texture(), Some(TextureKind::Silver));
        assert_eq!(Mat::Brass.texture(), Some(TextureKind::Brass));
        assert_eq!(Mat::Leather.texture(), Some(TextureKind::Leather));
        assert_eq!(Mat::LeatherDark.texture(), Some(TextureKind::Leather));
        assert_eq!(Mat::Quilt.texture(), Some(TextureKind::Quilt));
        assert_eq!(Mat::Wool.texture(), Some(TextureKind::Wool));
        assert_eq!(Mat::Cloth.texture(), Some(TextureKind::Cloth));
        assert_eq!(Mat::LeatherDark.tint(), Color::srgb(0.42, 0.4, 0.4));
        assert_eq!(Mat::Silver.tint(), Color::WHITE);
        assert_eq!(Mat::Apple.texture(), None);
        assert_eq!(Mat::Cheese.texture(), Some(TextureKind::Wax));
        assert_eq!(Mat::Apple.tint(), Color::srgb(0.5, 0.17, 0.1));
        assert_eq!(Mat::Cheese.tint(), Color::srgb(1.0, 0.86, 0.52));
        assert!((Mat::Flame.world_size() - 1.0).abs() < f32::EPSILON);
        assert!((Mat::Cobble.world_size() - 1.6).abs() < f32::EPSILON);
        assert_eq!(Mat::Limestone.tint(), Color::WHITE);
        assert_eq!(Mat::StoneTrim.tint(), Color::srgb(0.78, 0.76, 0.74));
        assert_eq!(Mat::OakDark.tint(), Color::srgb(0.72, 0.7, 0.68));
        assert_eq!(Mat::Linen.tint(), Color::srgb(1.0, 0.98, 0.92));
        assert_eq!(Mat::TargetPaint.tint(), Color::srgb(0.75, 0.33, 0.24));
        assert_eq!(Mat::Ember.tint(), Color::BLACK);
        assert_eq!(Mat::Oak.emissive(), LinearRgba::BLACK);
        assert_eq!(Mat::Bark.texture(), Some(TextureKind::Oak));
        assert_eq!(Mat::BirchBark.texture(), Some(TextureKind::Plaster));
        for leaf in [Mat::Leaves, Mat::LeavesDark, Mat::LeavesLight, Mat::Needles] {
            assert_eq!(leaf.texture(), Some(TextureKind::Ground), "{leaf:?}");
            let c = leaf.tint().to_srgba();
            assert!(c.green > c.red && c.green > c.blue, "{leaf:?} is green");
        }
        assert_eq!(Mat::Bark.tint(), Color::srgb(0.5, 0.44, 0.38));
        assert_eq!(Mat::BirchBark.tint(), Color::srgb(0.9, 0.88, 0.82));
        assert_eq!(Mat::Leaves.tint(), Color::srgb(0.42, 0.58, 0.3));
        assert_eq!(Mat::LeavesDark.tint(), Color::srgb(0.3, 0.45, 0.24));
        assert_eq!(Mat::LeavesLight.tint(), Color::srgb(0.5, 0.6, 0.28));
        assert_eq!(Mat::Needles.tint(), Color::srgb(0.27, 0.42, 0.3));
        // Birch bark is the palest wood, needles the darkest green.
        let lum = |m: Mat| {
            let c = m.tint().to_srgba();
            c.red + c.green + c.blue
        };
        assert!(lum(Mat::BirchBark) > lum(Mat::Bark));
        assert!(lum(Mat::Needles) < lum(Mat::Leaves));
        assert!(lum(Mat::LeavesLight) > lum(Mat::Leaves));
    }

    #[test]
    fn lawn_and_plaster_scans_land_on_believable_albedos() {
        let ground = scan_albedo(Scan::Ground, Mat::Ground.scan_tint());
        assert!((0.10..=0.16).contains(&ground), "ground {ground}");
        let plaster = scan_albedo(Scan::Plaster, Mat::Plaster.scan_tint());
        assert!((0.28..=0.38).contains(&plaster), "plaster {plaster}");
    }

    #[test]
    fn leaves_are_light_enough_to_show_their_shape() {
        for (leaf, least) in [
            (Mat::Leaves, 0.23),
            (Mat::LeavesDark, 0.12),
            (Mat::Needles, 0.10),
        ] {
            let l = luminance(leaf.tint());
            assert!(l >= least, "{leaf:?} {l}");
        }
        assert!(luminance(Mat::LeavesLight.tint()) > luminance(Mat::Leaves.tint()));
    }

    #[test]
    fn flames_glow_warmer_and_brighter_than_embers() {
        let flame = Mat::Flame.emissive();
        let ember = Mat::Ember.emissive();
        assert!(flame.red > 30.0);
        assert!(flame.red > flame.green && flame.green > flame.blue);
        assert!(ember.red < flame.red);
        assert!(ember.red > ember.green);
    }

    #[test]
    fn material_uses_maps_when_painted() {
        let surface = SurfaceImages {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
        };
        let images: HashMap<_, _> = [(TextureKind::Iron, surface)].into_iter().collect();
        let iron = material_for(Mat::Iron, &images);
        assert!(iron.base_color_texture.is_some());
        assert!(iron.normal_map_texture.is_some());
        assert!(iron.occlusion_texture.is_some());
        assert!((iron.metallic - 1.0).abs() < f32::EPSILON);
        assert!((iron.perceptual_roughness - 1.0).abs() < f32::EPSILON);
        let flame = material_for(Mat::Flame, &images);
        assert!(flame.base_color_texture.is_none());
        assert!(flame.metallic.abs() < f32::EPSILON);
        assert!((flame.perceptual_roughness - 0.9).abs() < f32::EPSILON);
        assert_eq!(flame.emissive, Mat::Flame.emissive());
    }

    #[test]
    fn plugin_builds_the_whole_palette_headless() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .insert_resource(TextureSettings { max_size: 16 })
            .add_plugins(TexturePlugin);
        app.update();
        let palette = app.world().resource::<GameMaterials>();
        assert_eq!(palette.materials.len(), Mat::ALL.len());
        assert_eq!(palette.images.len(), TextureKind::ALL.len());
        assert!(palette.scans.is_empty(), "generated textures by default");
        let handle = palette.get(Mat::Cobble);
        let images = app.world().resource::<Assets<Image>>();
        let albedo = &palette.images[&TextureKind::Cobble].albedo;
        assert_eq!(
            images.get(albedo).map(|i| i.texture_descriptor.size.width),
            Some(16)
        );
        let mats = app.world().resource::<Assets<StandardMaterial>>();
        assert!(mats.get(&handle).is_some());
        assert_eq!(GameMaterials::default().get(Mat::Oak), Handle::default());
    }

    #[test]
    fn every_listed_material_has_a_scan() {
        let listed = [
            (Mat::Limestone, Scan::Limestone),
            (Mat::StoneTrim, Scan::StoneTrim),
            (Mat::Plaster, Scan::Plaster),
            (Mat::Oak, Scan::Oak),
            (Mat::OakDark, Scan::OakDark),
            (Mat::Cobble, Scan::Cobble),
            (Mat::Ground, Scan::Ground),
            (Mat::Straw, Scan::Straw),
            (Mat::Leather, Scan::Leather),
            (Mat::LeatherDark, Scan::Leather),
            (Mat::Quilt, Scan::Quilt),
            (Mat::Wool, Scan::Wool),
            (Mat::Cloth, Scan::Linen),
            (Mat::Bedding, Scan::Linen),
            (Mat::Iron, Scan::Iron),
            (Mat::Rope, Scan::Rope),
        ];
        // Every other material, the plants included (D45a), has no scan.
        for mat in Mat::ALL {
            let want = listed.iter().find(|(m, _)| *m == mat).map(|(_, s)| *s);
            assert_eq!(mat.scan(), want, "{mat:?}");
        }
        assert_eq!(Mat::Quilt.scan_tint(), Color::srgb(1.0, 0.93, 0.8));
        assert_eq!(Mat::StoneTrim.scan_tint(), Color::WHITE);
        assert_eq!(Mat::Ground.scan_tint(), Color::srgb(0.7, 0.72, 0.62));
        assert_eq!(Mat::Plaster.scan_tint(), Color::srgb(0.86, 0.82, 0.74));
        assert_eq!(Mat::OakDark.scan_tint(), Color::WHITE);
        assert_eq!(Mat::LeatherDark.scan_tint(), Color::srgb(0.3, 0.35, 0.35));
        assert_eq!(Mat::Leather.scan_tint(), Color::WHITE);
    }

    #[test]
    fn scan_repeats_are_measured_in_painted_tiles() {
        // The new scans repeat four or eight times per painted tile (the
        // bedding's painted plaster tile is 2 m: sixteen), the leather and
        // quilting twice; without a scan a whole tile.
        let near = |mat: Mat, want: f32| (mat.scan_repeat() - want).abs() < 1e-6;
        assert!(near(Mat::Wool, 0.25));
        assert!(near(Mat::Iron, 0.25));
        assert!(near(Mat::Cloth, 0.125));
        assert!(near(Mat::Bedding, 0.0625));
        assert!(near(Mat::Leather, 0.5));
        assert!(near(Mat::Quilt, 0.5));
        assert!(near(Mat::Rope, 0.37));
        assert!(near(Mat::Oak, 1.6 / 1.5));
        for mat in [Mat::Wax, Mat::Felt, Mat::Cord, Mat::Brass, Mat::Linen] {
            assert!(near(mat, 1.0), "{mat:?}");
        }
    }

    #[test]
    fn split_materials_paint_exactly_like_the_ones_they_split_from() {
        // Hair, bedding, cord and rope were drawn with wool, linen and
        // cloth before the WISH-038 scans; with the generated textures they
        // still are, to the byte.
        let images: HashMap<_, _> = TextureKind::ALL
            .into_iter()
            .enumerate()
            .map(|(i, k)| {
                let h = |n: u128| Handle::Uuid(bevy::asset::uuid::Uuid::from_u128(n), default());
                let base = 3 * i as u128;
                (
                    k,
                    SurfaceImages {
                        albedo: h(base),
                        normal: h(base + 1),
                        orm: h(base + 2),
                    },
                )
            })
            .collect();
        for (new, old) in [
            (Mat::Felt, Mat::Wool),
            (Mat::Bedding, Mat::Linen),
            (Mat::Cord, Mat::Cloth),
            (Mat::Rope, Mat::Cloth),
        ] {
            assert_eq!(new.texture(), old.texture(), "{new:?}");
            assert_eq!(new.tint(), old.tint(), "{new:?}");
            assert_eq!(
                format!("{:?}", material_for(new, &images)),
                format!("{:?}", material_for(old, &images)),
                "{new:?}"
            );
        }
    }

    #[test]
    fn iron_and_cloth_scans_have_their_own_tints() {
        assert_eq!(Mat::Wool.scan_tint(), Color::srgb(0.37, 0.33, 0.29));
        assert_eq!(Mat::Cloth.scan_tint(), Color::srgb(0.71, 0.67, 0.57));
        assert_eq!(Mat::Bedding.scan_tint(), Color::srgb(0.67, 0.65, 0.54));
        assert_eq!(Mat::Iron.scan_tint(), Color::srgb(0.67, 0.67, 0.67));
        assert_eq!(Mat::Rope.scan_tint(), Color::WHITE);
        for mat in [Mat::Felt, Mat::Cord, Mat::Linen] {
            assert_eq!(mat.scan(), None, "{mat:?}");
        }
    }

    #[test]
    fn iron_still_catches_torch_light() {
        // Linear light terms of the average iron pixel: what a torch's
        // diffuse light and its highlight have to work with.
        let lin = |c: f32| Color::srgb(c, c, c).to_linear().red;
        let terms =
            |base: f32, metal: f32| (base * (1.0 - metal), 0.04 * (1.0 - metal) + base * metal);
        let mean = scanned::load_scan(&Scan::Iron.files(), Scan::Iron.finish(), 8)
            .unwrap()
            .mean;
        let tint = Mat::Iron.scan_tint().to_linear().red;
        let finish = Scan::Iron.finish();
        let metal = f32::from(finish.metalness) / 255.0;
        let (diffuse, f0) = terms(lin(mean[0]) * tint, metal);
        // The painted iron: about 0.26 sRGB at up to 0.85 metal.
        let (painted_diffuse, painted_f0) = terms(lin(0.26), 0.85);
        assert!(diffuse > 0.08, "diffuse {diffuse}");
        assert!(f0 > 0.12, "f0 {f0}");
        assert!(
            diffuse > 5.0 * painted_diffuse,
            "{diffuse} vs {painted_diffuse}"
        );
        assert!(f0 > 2.0 * painted_f0, "{f0} vs {painted_f0}");
        // A wide highlight: never smoother than the painted iron's 0.45.
        assert_eq!(finish.min_roughness, 115);
        assert!((f32::from(finish.min_roughness) / 255.0 - 0.45).abs() < 0.002);
    }

    fn palette_app(source: TextureSource) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .insert_resource(TextureSettings { max_size: 16 })
            .insert_resource(source)
            .add_plugins(TexturePlugin);
        app.update();
        app
    }

    #[test]
    fn scanned_source_dresses_the_listed_materials_with_scans() {
        let app = palette_app(TextureSource::Scanned);
        let palette = app.world().resource::<GameMaterials>();
        assert_eq!(palette.scans.len(), Scan::ALL.len());
        assert_eq!(palette.scan_means.len(), Scan::ALL.len());
        let leather = palette.scan_means[&Scan::Leather];
        assert_eq!(palette.scan_mean(Mat::LeatherDark), Some(leather));
        let wool = palette.scan_means[&Scan::Wool];
        assert_eq!(palette.scan_mean(Mat::Wool), Some(wool));
        assert_eq!(palette.scan_mean(Mat::Felt), None);
        let built = app.world().resource::<Assets<StandardMaterial>>();
        let images = app.world().resource::<Assets<Image>>();
        for mat in Mat::ALL {
            let m = built.get(&palette.get(mat)).unwrap();
            if let Some(scan) = mat.scan() {
                let maps = &palette.scans[&scan];
                assert_eq!(m.base_color_texture.as_ref(), Some(&maps.albedo), "{mat:?}");
                assert_eq!(m.normal_map_texture.as_ref(), Some(&maps.normal));
                assert_eq!(m.metallic_roughness_texture.as_ref(), Some(&maps.orm));
                assert_eq!(m.base_color, mat.scan_tint());
                assert!(
                    (m.metallic - scan.finish().metallic_factor()).abs() < f32::EPSILON,
                    "{mat:?}"
                );
                let scale = mat.world_size() / scan.world_size();
                assert_eq!(
                    m.uv_transform,
                    bevy::math::Affine2::from_scale(Vec2::splat(scale)),
                    "{mat:?}"
                );
                // 16 px of the full 512 px is a 32nd: 1024 px maps shrink
                // to 32 px, 512 px roughness maps to 16 px.
                assert_eq!(images.get(&maps.albedo).map(Image::width), Some(32));
                assert_eq!(images.get(&maps.normal).map(Image::width), Some(32));
                assert_eq!(images.get(&maps.orm).map(Image::width), Some(16));
            } else {
                assert_eq!(m.base_color, mat.tint(), "{mat:?}");
                let painted = mat.texture().map(|k| palette.images[&k].albedo.clone());
                assert_eq!(m.base_color_texture, painted, "{mat:?}");
            }
        }
    }

    #[test]
    fn generated_source_keeps_the_painted_textures() {
        let app = palette_app(TextureSource::Generated);
        let palette = app.world().resource::<GameMaterials>();
        assert!(palette.scans.is_empty());
        assert!(palette.scan_means.is_empty());
        assert_eq!(palette.scan_mean(Mat::Leather), None);
        let mats = app.world().resource::<Assets<StandardMaterial>>();
        let wall = mats.get(&palette.get(Mat::Limestone)).unwrap();
        assert_eq!(
            wall.base_color_texture.as_ref(),
            Some(&palette.images[&TextureKind::Limestone].albedo)
        );
        assert_eq!(wall.uv_transform, bevy::math::Affine2::IDENTITY);
    }

    #[test]
    fn a_scan_that_fails_to_decode_falls_back_to_the_painted_texture() {
        let mut images = Assets::<Image>::default();
        let ok = scanned::ScanImages {
            mean: [0.25, 0.5, 0.75],
            albedo: make_image(&[1; 4], 1, true),
            normal: make_image(&[2; 4], 1, false),
            orm: make_image(&[3; 4], 1, false),
        };
        let painted = SurfaceImages {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
        };
        let mut palette = GameMaterials {
            images: [(TextureKind::Cobble, painted.clone())]
                .into_iter()
                .collect(),
            ..default()
        };
        add_scans(
            &mut palette,
            &mut images,
            vec![
                (Scan::Oak, Ok(ok)),
                (Scan::Cobble, Err("broken".to_string())),
            ],
        );
        assert_eq!(palette.scans.len(), 1);
        assert_eq!(images.len(), 3);
        assert_eq!(palette.scan_mean(Mat::Oak), Some([0.25, 0.5, 0.75]));
        assert_eq!(palette.scan_mean(Mat::Cobble), None);
        assert_eq!(
            scan_fallback_warning(Scan::Cobble, "broken"),
            "scanned texture cobble: broken; using the generated texture"
        );
        let oak = palette.material(Mat::Oak);
        assert_eq!(
            oak.base_color_texture,
            Some(palette.scans[&Scan::Oak].albedo.clone())
        );
        let cobble = palette.material(Mat::Cobble);
        assert_eq!(cobble.base_color_texture, Some(painted.albedo));
        assert_eq!(cobble.uv_transform, bevy::math::Affine2::IDENTITY);
    }

    #[test]
    fn default_settings_allow_full_size() {
        assert_eq!(TextureSettings::default().max_size, 512);
    }
}
