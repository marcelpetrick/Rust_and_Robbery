// SPDX-License-Identifier: GPL-3.0-or-later
//! Original procedural textures, generated at startup, and the material
//! palette built from them.
//!
//! [`TexturePlugin`] paints every [`TextureKind`] once (in parallel), uploads
//! albedo, normal and occlusion-roughness-metal maps with full mip chains and
//! repeat sampling, and publishes one [`StandardMaterial`] per [`Mat`] in the
//! [`GameMaterials`] resource.

pub mod craft;
pub mod noise;
pub mod patterns;

use bevy::asset::RenderAssetUsages;
use bevy::color::LinearRgba;
use bevy::image::{Image, ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{ComputeTaskPool, TaskPool};
use patterns::{AMBER, PixelMaps, TextureKind, paint_with};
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
}

impl Mat {
    /// Every material, in a stable order.
    pub const ALL: [Self; 30] = [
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
    ];

    /// The painted texture this material uses, if any.
    pub fn texture(self) -> Option<TextureKind> {
        match self {
            Self::Limestone | Self::StoneTrim => Some(TextureKind::Limestone),
            Self::Plaster | Self::Linen | Self::TargetPaint | Self::BirchBark => {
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
            Self::Wool => Some(TextureKind::Wool),
            Self::Cloth => Some(TextureKind::Cloth),
            Self::Flame | Self::Ember | Self::Apple => None,
        }
    }

    /// World size in metres of one texture repeat (1 m when untextured).
    pub fn world_size(self) -> f32 {
        self.texture().map_or(1.0, TextureKind::world_size)
    }

    /// Colour multiplied with the texture (sRGB).
    pub fn tint(self) -> Color {
        match self {
            Self::StoneTrim => Color::srgb(0.78, 0.76, 0.74),
            Self::OakDark => Color::srgb(0.72, 0.7, 0.68),
            Self::Linen => Color::srgb(1.0, 0.98, 0.92),
            Self::TargetPaint => Color::srgb(0.75, 0.33, 0.24),
            Self::LeatherDark => Color::srgb(0.42, 0.4, 0.4),
            Self::Apple => Color::srgb(0.5, 0.17, 0.1),
            Self::Cheese => Color::srgb(1.0, 0.86, 0.52),
            Self::Bark => Color::srgb(0.5, 0.44, 0.38),
            Self::BirchBark => Color::srgb(0.9, 0.88, 0.82),
            Self::Leaves => Color::srgb(0.34, 0.5, 0.24),
            Self::LeavesDark => Color::srgb(0.22, 0.36, 0.18),
            Self::LeavesLight => Color::srgb(0.5, 0.6, 0.28),
            Self::Needles => Color::srgb(0.2, 0.33, 0.24),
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
            | Self::Cloth => Color::WHITE,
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
    /// Largest edge length in pixels of any generated texture.
    pub max_size: u32,
}

impl Default for TextureSettings {
    fn default() -> Self {
        Self { max_size: 512 }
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
}

impl GameMaterials {
    /// Material handle for `mat`; a default handle if the palette is empty.
    pub fn get(&self, mat: Mat) -> Handle<StandardMaterial> {
        self.materials.get(&mat).cloned().unwrap_or_default()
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
        let next_edge = edge / 2;
        let mut next = Vec::with_capacity(next_edge * next_edge * 4);
        for y in 0..next_edge {
            for x in 0..next_edge {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        u32::from(current[((2 * y + dy) * edge + 2 * x + dx) * 4 + c])
                    };
                    let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                    next.push(((sum + 2) / 4) as u8);
                }
            }
        }
        data.extend_from_slice(&next);
        current = next;
        edge = next_edge;
        count += 1;
    }
    (data, count)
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

/// Startup system: paints textures and fills [`GameMaterials`].
pub fn build_materials(
    mut commands: Commands,
    settings: Res<TextureSettings>,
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
    for mat in Mat::ALL {
        let handle = materials.add(material_for(mat, &palette.images));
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
            .add_systems(Startup, build_materials.in_set(BuildMaterials));
    }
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
        assert_eq!(Mat::Leaves.tint(), Color::srgb(0.34, 0.5, 0.24));
        assert_eq!(Mat::LeavesDark.tint(), Color::srgb(0.22, 0.36, 0.18));
        assert_eq!(Mat::LeavesLight.tint(), Color::srgb(0.5, 0.6, 0.28));
        assert_eq!(Mat::Needles.tint(), Color::srgb(0.2, 0.33, 0.24));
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
    fn default_settings_allow_full_size() {
        assert_eq!(TextureSettings::default().max_size, 512);
    }
}
