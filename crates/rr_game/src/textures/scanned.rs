// SPDX-License-Identifier: GPL-3.0-or-later
//! Photo-scanned textures (CC0, from ambientCG), embedded in the binary.
//!
//! The large surfaces of the levels (walls, trims, plaster, planks, paving,
//! ground, straw, leather and quilting) and the cloth, iron, mail and rope
//! of guards and props use scanned colour, normal and roughness maps. The JPEG files live in `crates/rr_game/assets/textures`
//! (sources and license in `SOURCES.md` there) and are compiled into the
//! game with `include_bytes!`, so the game needs no asset folder at run
//! time. They are decoded once at startup, in parallel, and get the same
//! mip chain, repeat sampling and anisotropic filtering as the generated
//! textures of [`super::patterns`], which stay as the fallback and for every
//! surface without a scan. At the default [`TextureSettings`] they keep
//! their full size; a smaller `max_size` (headless runs use 8 px) shrinks
//! them after decoding, in the same proportion (see [`scan_edge`]). The
//! decoding itself still runs in full.

use super::{SurfaceImages, TextureSettings, halve, make_image};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};
use bevy::math::{Affine2, Vec2};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::tasks::{ComputeTaskPool, TaskPool};

/// Edge length in pixels of every colour and normal map.
pub const MAP_SIZE: u32 = 1024;

/// Edge length in pixels of every roughness map.
pub const ROUGH_SIZE: u32 = 512;

/// Which textures dress the level.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextureSource {
    /// Photo-scanned maps where a scan exists (what the game shows).
    Scanned,
    /// Only the generated textures. This is the default for apps that do
    /// not choose, such as tests and tools, because nobody sees their
    /// pictures and decoding the scans costs time. The game binary always
    /// chooses with [`TextureSource::from_flag`].
    #[default]
    Generated,
}

impl TextureSource {
    /// The source for a launch: `--generated-textures` switches back to
    /// the generated textures, otherwise the game uses the scans.
    pub fn from_flag(generated_textures: bool) -> Self {
        if generated_textures {
            Self::Generated
        } else {
            Self::Scanned
        }
    }
}

/// One photo-scanned surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scan {
    /// Sandstone ashlar in lime mortar, courses of tall and thin blocks.
    Limestone,
    /// Grey square blocks for caps, plinths and trims.
    StoneTrim,
    /// Weathered lime plaster.
    Plaster,
    /// Oak floor planks.
    Oak,
    /// Old, dark planks for beams, posts and rough boards.
    OakDark,
    /// Cobbled paving.
    Cobble,
    /// Forest ground with moss and twigs.
    Ground,
    /// Thatch straw.
    Straw,
    /// Smooth brown leather.
    Leather,
    /// Woven fabric for quilting.
    Quilt,
    /// White knitted wool, dyed by its tint.
    Wool,
    /// Plain-woven, unbleached linen.
    Linen,
    /// Wrought iron with specks of rust.
    Iron,
    /// Riveted mail rings.
    Chainmail,
    /// Laid hemp rope, its strands slanting across the map.
    Rope,
}

/// The three embedded JPEG files of one scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanFiles {
    /// sRGB colour map.
    pub color: &'static [u8],
    /// Tangent-space normal map, OpenGL convention (green points up the
    /// image), like the generated normal maps.
    pub normal: &'static [u8],
    /// Grey roughness map.
    pub rough: &'static [u8],
}

/// The files of the scan named `$name` in `assets/textures`.
macro_rules! scan_files {
    ($name:literal) => {
        ScanFiles {
            color: include_bytes!(concat!("../../assets/textures/", $name, "_color.jpg")),
            normal: include_bytes!(concat!("../../assets/textures/", $name, "_normal.jpg")),
            rough: include_bytes!(concat!("../../assets/textures/", $name, "_rough.jpg")),
        }
    };
}

impl Scan {
    /// Every scan, in a stable order.
    pub const ALL: [Self; 15] = [
        Self::Limestone,
        Self::StoneTrim,
        Self::Plaster,
        Self::Oak,
        Self::OakDark,
        Self::Cobble,
        Self::Ground,
        Self::Straw,
        Self::Leather,
        Self::Quilt,
        Self::Wool,
        Self::Linen,
        Self::Iron,
        Self::Chainmail,
        Self::Rope,
    ];

    /// File name stem in `assets/textures`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Limestone => "limestone",
            Self::StoneTrim => "stone_trim",
            Self::Plaster => "plaster",
            Self::Oak => "oak",
            Self::OakDark => "oak_dark",
            Self::Cobble => "cobble",
            Self::Ground => "ground",
            Self::Straw => "straw",
            Self::Leather => "leather",
            Self::Quilt => "quilt",
            Self::Wool => "wool",
            Self::Linen => "linen",
            Self::Iron => "iron",
            Self::Chainmail => "chainmail",
            Self::Rope => "rope",
        }
    }

    /// The embedded files.
    pub fn files(self) -> ScanFiles {
        match self {
            Self::Limestone => scan_files!("limestone"),
            Self::StoneTrim => scan_files!("stone_trim"),
            Self::Plaster => scan_files!("plaster"),
            Self::Oak => scan_files!("oak"),
            Self::OakDark => scan_files!("oak_dark"),
            Self::Cobble => scan_files!("cobble"),
            Self::Ground => scan_files!("ground"),
            Self::Straw => scan_files!("straw"),
            Self::Leather => scan_files!("leather"),
            Self::Quilt => scan_files!("quilt"),
            Self::Wool => scan_files!("wool"),
            Self::Linen => scan_files!("linen"),
            Self::Iron => scan_files!("iron"),
            Self::Chainmail => scan_files!("chainmail"),
            Self::Rope => scan_files!("rope"),
        }
    }

    /// Metres of world surface covered by one repeat of the scan.
    pub fn world_size(self) -> f32 {
        match self {
            Self::Limestone | Self::Straw => 1.5,
            Self::StoneTrim => 1.75,
            Self::Plaster => 2.0,
            Self::Oak => 1.6,
            Self::OakDark => 3.2,
            Self::Cobble => 3.6,
            Self::Ground => 2.5,
            Self::Leather | Self::Quilt => 0.5,
            // 64 ring columns of 8.3 mm: a 0.05 m mail tile holds six whole
            // columns, so mail meets itself round a coif or a skirt, which
            // wrap a whole number of mail tiles (see `Paint::seam` in the
            // guard models). Meeting holds column by column, not for the
            // whole scan.
            Self::Chainmail => 1.6 / 3.0,
            // Four and eight repeats per metre, the painted tile of wool,
            // cloth and iron, so seams on half repeats meet (see
            // `guards::model::shape::repeats_round`).
            Self::Wool | Self::Iron => 0.25,
            Self::Linen => 0.125,
            Self::Rope => 0.37,
        }
    }

    /// Size in pixels of the colour map of one repeating feature that
    /// gives the surface its scale, measured on the colour map: the height
    /// of a tall ashlar course, the edge of a trim block, the width of a
    /// plank, the width of a cobble. `None` for surfaces without one.
    pub fn feature_pixels(self) -> Option<u32> {
        match self {
            // Twelve courses, tall (about 110 px) and thin (about 50 px)
            // in turn.
            Self::Limestone => Some(110),
            // Seven blocks across.
            Self::StoneTrim => Some(MAP_SIZE / 7),
            // Eight planks; eight rope strands cross each edge of the map.
            Self::Oak | Self::Rope => Some(MAP_SIZE / 8),
            // Sixteen planks.
            Self::OakDark => Some(MAP_SIZE / 16),
            // About thirty stones across.
            Self::Cobble => Some(MAP_SIZE / 30),
            // Sixty-four columns of stitches, or of mail rings.
            Self::Wool | Self::Chainmail => Some(MAP_SIZE / 64),
            // About 136 threads.
            Self::Linen => Some(MAP_SIZE / 136),
            Self::Plaster
            | Self::Ground
            | Self::Straw
            | Self::Leather
            | Self::Quilt
            | Self::Iron => None,
        }
    }

    /// How the roughness map turns into the metallic-roughness map. The
    /// scans ship no metalness map, so iron and mail get a constant
    /// metalness in the blue channel, and a floor under their roughness.
    /// Wrought iron is not polished: at 0.6 metal and roughness of at
    /// least 0.45 (the smoothest spot of the painted iron) it keeps 40 % of
    /// its diffuse light and spreads its highlight wide, so a torch still
    /// shows it all over, not only in a pin-point gleam. Worn mail rings are
    /// a little brighter and smoother: 0.7 metal, roughness at least 0.4.
    pub fn finish(self) -> Finish {
        match self {
            Self::Iron => Finish {
                metalness: 153,
                min_roughness: 115,
            },
            Self::Chainmail => Finish {
                metalness: 179,
                min_roughness: 102,
            },
            Self::Limestone
            | Self::StoneTrim
            | Self::Plaster
            | Self::Oak
            | Self::OakDark
            | Self::Cobble
            | Self::Ground
            | Self::Straw
            | Self::Leather
            | Self::Quilt
            | Self::Wool
            | Self::Linen
            | Self::Rope => Finish::DULL,
        }
    }

    /// World size in metres of the feature of [`Self::feature_pixels`].
    pub fn feature_size(self) -> Option<f32> {
        self.feature_pixels()
            .map(|px| self.world_size() * px as f32 / MAP_SIZE as f32)
    }
}

/// How a scan's grey roughness map becomes the metallic-roughness map:
/// a constant metalness and a floor under the roughness, both in bytes
/// (`0..=255` for `0..=1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finish {
    /// Metalness written into the blue channel of every pixel.
    pub metalness: u8,
    /// Lowest roughness; smoother pixels are raised to it.
    pub min_roughness: u8,
}

impl Finish {
    /// Not metal, roughness as scanned.
    pub const DULL: Self = Self {
        metalness: 0,
        min_roughness: 0,
    };

    /// The material's metallic factor: Bevy multiplies it with the blue
    /// channel, so 1 lets the channel rule and 0 keeps a dull surface dull.
    pub fn metallic_factor(self) -> f32 {
        if self.metalness > 0 { 1.0 } else { 0.0 }
    }
}

/// Decoded pixels of one square map, four bytes (RGBA) per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// Edge length in pixels.
    pub size: u32,
    /// Row-major RGBA8 pixels.
    pub rgba: Vec<u8>,
}

/// Checks that a decoded image is square RGBA8 and keeps its pixels.
///
/// # Errors
///
/// A message when the image is not square, not four bytes per pixel, or
/// holds no pixel data.
pub fn square_rgba(
    width: u32,
    height: u32,
    format: TextureFormat,
    data: Option<Vec<u8>>,
) -> Result<Decoded, String> {
    if width != height {
        return Err(format!("not square: {width}×{height}"));
    }
    if format != TextureFormat::Rgba8Unorm {
        return Err(format!("unexpected pixel format {format:?}"));
    }
    let rgba = data.ok_or_else(|| "no pixel data".to_string())?;
    if rgba.len() != (width * height * 4) as usize {
        return Err(format!("{} bytes for {width}×{height} pixels", rgba.len()));
    }
    Ok(Decoded { size: width, rgba })
}

/// Decodes one JPEG file into RGBA8 pixels. Grey images come out with
/// the grey value in red, green and blue.
///
/// # Errors
///
/// A message when the bytes are not a readable JPEG or the picture is not
/// square.
pub fn decode(bytes: &[u8]) -> Result<Decoded, String> {
    let image = Image::from_buffer(
        bytes,
        ImageType::Extension("jpg"),
        CompressedImageFormats::NONE,
        false,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .map_err(|e| e.to_string())?;
    square_rgba(
        image.width(),
        image.height(),
        image.texture_descriptor.format,
        image.data,
    )
}

/// Edge length in pixels for a map of `native` pixels at the texture
/// setting `max_size`: the full size at [`TextureSettings::FULL_SIZE`] and
/// above; below it the map shrinks in the same proportion, halving until it
/// fits, and never below one pixel. For example a 1024 px map gives 1024 px
/// at 512, 512 px at 256 and 16 px at 8.
pub fn scan_edge(native: u32, max_size: u32) -> u32 {
    let full = u64::from(TextureSettings::FULL_SIZE);
    let wanted = u64::from(native) * u64::from(max_size).min(full) / full;
    let limit = wanted.max(1);
    let mut edge = native;
    while u64::from(edge) > limit {
        edge /= 2;
    }
    edge
}

/// Halves a decoded map with the mip box filter until its edge is at most
/// `edge` pixels (`edge` at least 1). A map already small enough comes back
/// unchanged.
pub fn shrink(mut map: Decoded, edge: u32) -> Decoded {
    while map.size > edge {
        map.rgba = halve(&map.rgba, map.size as usize);
        map.size /= 2;
    }
    map
}

/// Turns grey roughness pixels into the metallic-roughness layout the
/// renderer reads: roughness in green, raised to the finish's floor, and
/// the finish's constant metalness in blue (red, unused, is set to 1 and
/// alpha to opaque).
pub fn roughness_to_orm(grey_rgba: &[u8], finish: Finish) -> Vec<u8> {
    grey_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|px| [255, px[1].max(finish.min_roughness), finish.metalness, 255])
        .collect()
}

/// Average sRGB colour (`0..=1`) of RGBA8 pixels, ignoring alpha. Black
/// for no pixels.
pub fn mean_srgb(rgba: &[u8]) -> [f32; 3] {
    let pixels = rgba.as_chunks::<4>().0;
    let mut sum = [0u64; 3];
    for px in pixels {
        for (s, &c) in sum.iter_mut().zip(px) {
            *s += u64::from(c);
        }
    }
    let n = pixels.len().max(1) as f64 * 255.0;
    sum.map(|s| (s as f64 / n) as f32)
}

/// The three images of one scan, ready to upload.
#[derive(Debug)]
pub struct ScanImages {
    /// Average sRGB colour of the colour map, so dyed paints can aim at
    /// a colour on the scan (see [`super::GameMaterials::scan_mean`]).
    pub mean: [f32; 3],
    /// Colour, sRGB.
    pub albedo: Image,
    /// Normal map, linear.
    pub normal: Image,
    /// Metallic-roughness map, linear.
    pub orm: Image,
}

/// Decodes one scan, shrinks its maps to the texture setting `max_size`
/// (see [`scan_edge`]) and builds its images with mips and repeat sampling;
/// `finish` shapes the metallic-roughness map (see [`roughness_to_orm`]).
/// The mean colour comes from the full-size colour map, so it is the same
/// at every setting.
///
/// # Errors
///
/// The first decode error, naming the map.
pub fn load_scan(files: &ScanFiles, finish: Finish, max_size: u32) -> Result<ScanImages, String> {
    let color = decode(files.color).map_err(|e| format!("colour map: {e}"))?;
    let normal = decode(files.normal).map_err(|e| format!("normal map: {e}"))?;
    let rough = decode(files.rough).map_err(|e| format!("roughness map: {e}"))?;
    let mean = mean_srgb(&color.rgba);
    let fit = |map: Decoded| {
        let edge = scan_edge(map.size, max_size);
        shrink(map, edge)
    };
    let (color, normal, rough) = (fit(color), fit(normal), fit(rough));
    Ok(ScanImages {
        mean,
        albedo: make_image(&color.rgba, color.size, true),
        normal: make_image(&normal.rgba, normal.size, false),
        orm: make_image(&roughness_to_orm(&rough.rgba, finish), rough.size, false),
    })
}

/// Decodes every scan, in parallel, at the texture setting `max_size`.
pub fn load_all(max_size: u32) -> Vec<(Scan, Result<ScanImages, String>)> {
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    pool.scope(|scope| {
        for scan in Scan::ALL {
            scope.spawn(async move { (scan, load_scan(&scan.files(), scan.finish(), max_size)) });
        }
    })
}

/// The material of a scanned surface.
///
/// `mesh_tile` is the world size in metres that the mesh's texture
/// coordinates were built for (one unit of UV per `mesh_tile` metres);
/// `scan_tile` is the world size the scan should cover. The UV transform
/// rescales the mesh's coordinates, so meshes keep working with both
/// texture sources. The roughness map rules (factor 1), `metallic` is the
/// factor on the map's blue channel (see [`Finish::metallic_factor`]), and
/// scans carry no occlusion map.
pub fn scanned_material(
    tint: Color,
    mesh_tile: f32,
    scan_tile: f32,
    metallic: f32,
    maps: &SurfaceImages,
) -> StandardMaterial {
    StandardMaterial {
        base_color: tint,
        base_color_texture: Some(maps.albedo.clone()),
        normal_map_texture: Some(maps.normal.clone()),
        metallic_roughness_texture: Some(maps.orm.clone()),
        occlusion_texture: None,
        perceptual_roughness: 1.0,
        metallic,
        uv_transform: Affine2::from_scale(Vec2::splat(mesh_tile / scan_tile)),
        ..default()
    }
}

#[cfg(test)]
mod tests;
