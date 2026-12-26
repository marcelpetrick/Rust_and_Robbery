// SPDX-License-Identifier: GPL-3.0-or-later
//! Surface looks of the mission levels.
//!
//! A [`Look`] reuses one of the painted textures of [`crate::textures`] with
//! its own tint, texture scale and finish, so the missions get carpets,
//! lawns, roof tiles and lead without painting new textures. Walls, trims,
//! floors, plaster, timber, paving, earth and straw use the photo-scanned
//! maps instead when they are loaded ([`Look::scan_finish`]).

use crate::level::blueprint::Stuff;
use crate::textures::patterns::TextureKind;
use crate::textures::scanned::scanned_material;
use crate::textures::{Mat, Scan, SurfaceImages};
use bevy::color::LinearRgba;
use bevy::prelude::*;
use std::collections::HashMap;

/// Every surface used to dress a mission level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    /// Limestone ashlar walls.
    Stone,
    /// Darker limestone for plinths, caps and string courses.
    StoneTrim,
    /// Large stone floor flags.
    Flagstone,
    /// Warm lime plaster.
    Plaster,
    /// Oak planks.
    Oak,
    /// Older, darker oak.
    OakDark,
    /// Near-black oak beams of a timber frame.
    Timber,
    /// Cobbled paving.
    Cobble,
    /// Packed earth.
    Earth,
    /// Lawn.
    Grass,
    /// Raked gravel.
    Gravel,
    /// Deep red carpet.
    Carpet,
    /// Gold-coloured carpet border.
    CarpetBorder,
    /// Linen sheets.
    Linen,
    /// Wool blanket.
    Blanket,
    /// Terracotta roof tiles.
    RoofTile,
    /// Blue-grey slate of the neighbours' roofs.
    Slate,
    /// Lead sheet roofing.
    Lead,
    /// Dark iron.
    Iron,
    /// Polished brass.
    Brass,
    /// Leaves and ivy.
    Foliage,
    /// Tree bark.
    Bark,
    /// Fired clay.
    Terracotta,
    /// Red book spines.
    BookRed,
    /// Green book spines.
    BookGreen,
    /// Brown book spines.
    BookBrown,
    /// Sacking and canvas.
    Canvas,
    /// Straw.
    Straw,
    /// Harbour water at night.
    Water,
    /// A window with candlelight behind it.
    WindowLit,
    /// A dark window.
    WindowDark,
    /// Turnips, purple and white.
    Turnip,
    /// Glowing flame.
    Flame,
    /// Glowing coals.
    Ember,
}

impl Look {
    /// Every look, in a stable order.
    pub const ALL: [Self; 34] = [
        Self::Stone,
        Self::StoneTrim,
        Self::Flagstone,
        Self::Plaster,
        Self::Oak,
        Self::OakDark,
        Self::Timber,
        Self::Cobble,
        Self::Earth,
        Self::Grass,
        Self::Gravel,
        Self::Carpet,
        Self::CarpetBorder,
        Self::Linen,
        Self::Blanket,
        Self::RoofTile,
        Self::Slate,
        Self::Lead,
        Self::Iron,
        Self::Brass,
        Self::Foliage,
        Self::Bark,
        Self::Terracotta,
        Self::BookRed,
        Self::BookGreen,
        Self::BookBrown,
        Self::Canvas,
        Self::Straw,
        Self::Water,
        Self::WindowLit,
        Self::WindowDark,
        Self::Turnip,
        Self::Flame,
        Self::Ember,
    ];

    /// The painted texture, if any.
    pub fn texture(self) -> Option<TextureKind> {
        match self {
            Self::Stone | Self::StoneTrim | Self::Flagstone | Self::RoofTile | Self::Slate => {
                Some(TextureKind::Limestone)
            }
            Self::Plaster
            | Self::Carpet
            | Self::CarpetBorder
            | Self::Linen
            | Self::Blanket
            | Self::Terracotta
            | Self::BookRed
            | Self::BookGreen
            | Self::BookBrown
            | Self::Canvas
            | Self::Turnip
            | Self::Lead => Some(TextureKind::Plaster),
            Self::Oak | Self::OakDark | Self::Timber | Self::Bark => Some(TextureKind::Oak),
            Self::Cobble | Self::Gravel => Some(TextureKind::Cobble),
            Self::Earth | Self::Grass | Self::Foliage => Some(TextureKind::Ground),
            Self::Straw => Some(TextureKind::Straw),
            Self::Iron => Some(TextureKind::Iron),
            Self::Brass
            | Self::Water
            | Self::WindowLit
            | Self::WindowDark
            | Self::Flame
            | Self::Ember => None,
        }
    }

    /// Metres of surface covered by one texture repeat.
    pub fn tile(self) -> f32 {
        match self {
            Self::Gravel | Self::BookRed | Self::BookGreen | Self::BookBrown => 0.5,
            Self::RoofTile | Self::Slate | Self::Bark => 0.8,
            Self::Carpet | Self::CarpetBorder | Self::Turnip => 1.0,
            Self::Flagstone => 3.0,
            Self::Foliage => 1.5,
            other => other.texture().map_or(1.0, TextureKind::world_size),
        }
    }

    /// Colour multiplied with the texture (sRGB).
    pub fn tint(self) -> Color {
        match self {
            Self::StoneTrim => Color::srgb(0.78, 0.76, 0.74),
            Self::Flagstone => Color::srgb(0.66, 0.64, 0.62),
            Self::Plaster => Color::srgb(0.97, 0.93, 0.85),
            Self::OakDark => Color::srgb(0.72, 0.7, 0.68),
            Self::Timber => Color::srgb(0.36, 0.31, 0.28),
            Self::Grass => Color::srgb(0.5, 0.72, 0.4),
            Self::Gravel => Color::srgb(0.8, 0.78, 0.74),
            Self::Carpet => Color::srgb(0.58, 0.12, 0.1),
            Self::CarpetBorder => Color::srgb(0.78, 0.56, 0.2),
            Self::Linen => Color::srgb(1.0, 0.98, 0.92),
            Self::Blanket => Color::srgb(0.32, 0.12, 0.2),
            Self::RoofTile => Color::srgb(0.62, 0.34, 0.25),
            Self::Slate => Color::srgb(0.42, 0.45, 0.52),
            // Cools the warm painted plaster to a pale grey.
            Self::Lead => Color::srgb(0.82, 0.87, 1.0),
            Self::Brass => Color::srgb(0.82, 0.62, 0.28),
            Self::Foliage => Color::srgb(0.32, 0.5, 0.27),
            Self::Bark => Color::srgb(0.55, 0.5, 0.45),
            Self::Terracotta => Color::srgb(0.72, 0.4, 0.26),
            Self::BookRed => Color::srgb(0.55, 0.16, 0.12),
            Self::BookGreen => Color::srgb(0.2, 0.36, 0.22),
            Self::BookBrown => Color::srgb(0.5, 0.34, 0.2),
            Self::Canvas => Color::srgb(0.72, 0.64, 0.5),
            Self::Water => Color::srgb(0.02, 0.035, 0.05),
            Self::WindowDark => Color::srgb(0.03, 0.035, 0.05),
            Self::Turnip => Color::srgb(0.78, 0.58, 0.78),
            Self::WindowLit | Self::Flame | Self::Ember => Color::BLACK,
            Self::Stone | Self::Oak | Self::Cobble | Self::Earth | Self::Iron | Self::Straw => {
                Color::WHITE
            }
        }
    }

    /// Light given off by the surface itself.
    pub fn emissive(self) -> LinearRgba {
        match self {
            Self::Flame => Mat::Flame.emissive(),
            Self::Ember => Mat::Ember.emissive(),
            Self::WindowLit => LinearRgba::rgb(1.6, 0.85, 0.32),
            _ => LinearRgba::BLACK,
        }
    }

    /// True for a look drawn without the relief of its texture: lead lies
    /// in flat sheets, and the plaster's relief would ripple across a roof.
    fn flat(self) -> bool {
        self == Self::Lead
    }

    /// Perceptual roughness of an untextured look.
    fn plain_roughness(self) -> f32 {
        match self {
            Self::Water | Self::WindowDark => 0.12,
            Self::Brass => 0.35,
            _ => 0.9,
        }
    }

    /// The scan this look uses when scans are loaded: the scan, the tint
    /// multiplied with it (sRGB) and the metres one repeat covers. Looks
    /// that only borrow a painted texture for a different material
    /// (carpets, books, roofs, foliage) keep their painted texture.
    pub fn scan_finish(self) -> Option<(Scan, Color, f32)> {
        let scan = |s: Scan| Some((s, Color::WHITE, s.world_size()));
        match self {
            Self::Stone => scan(Scan::Limestone),
            Self::StoneTrim => scan(Scan::StoneTrim),
            // Large flags: the trim blocks at 0.57 m.
            Self::Flagstone => Some((Scan::StoneTrim, Color::srgb(0.9, 0.88, 0.86), 4.0)),
            // The scan is darkened as the yard's plaster; the painted
            // plaster keeps `tint()` (WISH-083).
            Self::Plaster => Some((
                Scan::Plaster,
                Mat::Plaster.scan_tint(),
                Scan::Plaster.world_size(),
            )),
            Self::Oak => scan(Scan::Oak),
            Self::OakDark => scan(Scan::OakDark),
            // The frame beams stay darker than the boards.
            Self::Timber => Some((
                Scan::OakDark,
                Color::srgb(0.6, 0.56, 0.54),
                Scan::OakDark.world_size(),
            )),
            Self::Cobble => scan(Scan::Cobble),
            // Packed earth: the forest floor with less moss green, as dark
            // as trodden earth at night (albedo about 0.10, WISH-083).
            Self::Earth => Some((
                Scan::Ground,
                Color::srgb(0.68, 0.62, 0.54),
                Scan::Ground.world_size(),
            )),
            // The same darkening as the yard's lawn (`Mat::Ground`).
            Self::Grass => Some((
                Scan::Ground,
                Mat::Ground.scan_tint(),
                Scan::Ground.world_size(),
            )),
            Self::Straw => scan(Scan::Straw),
            Self::Gravel
            | Self::Carpet
            | Self::CarpetBorder
            | Self::Linen
            | Self::Blanket
            | Self::RoofTile
            | Self::Slate
            | Self::Lead
            | Self::Iron
            | Self::Brass
            | Self::Foliage
            | Self::Bark
            | Self::Terracotta
            | Self::BookRed
            | Self::BookGreen
            | Self::BookBrown
            | Self::Canvas
            | Self::Water
            | Self::WindowLit
            | Self::WindowDark
            | Self::Turnip
            | Self::Flame
            | Self::Ember => None,
        }
    }

    /// The material for this look: from its scan when that scan is in
    /// `scans`, otherwise [`Self::material`] with the painted images.
    pub fn material_with<S: std::hash::BuildHasher, T: std::hash::BuildHasher>(
        self,
        images: &HashMap<TextureKind, SurfaceImages, S>,
        scans: &HashMap<Scan, SurfaceImages, T>,
    ) -> StandardMaterial {
        let scanned = self
            .scan_finish()
            .and_then(|(scan, tint, size)| scans.get(&scan).map(|m| (scan, tint, size, m)));
        match scanned {
            Some((scan, tint, size, maps)) => scanned_material(
                tint,
                self.tile(),
                size,
                scan.finish().metallic_factor(),
                maps,
            ),
            None => self.material(images),
        }
    }

    /// Metalness of an untextured look.
    fn plain_metallic(self) -> f32 {
        if self == Self::Brass { 1.0 } else { 0.0 }
    }

    /// The material for this look, using the painted surface images. A
    /// lit window shows the painted plaster as a curtain in its glow.
    pub fn material<S: std::hash::BuildHasher>(
        self,
        images: &HashMap<TextureKind, SurfaceImages, S>,
    ) -> StandardMaterial {
        let maps = self.texture().and_then(|k| images.get(&k));
        let curtain = if self == Self::WindowLit {
            images.get(&TextureKind::Plaster)
        } else {
            None
        };
        let glow = self.emissive();
        let gain = if curtain.is_some() {
            WINDOW_CURTAIN_GAIN
        } else {
            1.0
        };
        StandardMaterial {
            base_color: self.tint(),
            base_color_texture: maps.map(|m| m.albedo.clone()),
            normal_map_texture: maps.filter(|_| !self.flat()).map(|m| m.normal.clone()),
            metallic_roughness_texture: maps.map(|m| m.orm.clone()),
            occlusion_texture: maps.map(|m| m.orm.clone()),
            perceptual_roughness: if maps.is_some() {
                1.0
            } else {
                self.plain_roughness()
            },
            metallic: if maps.is_some() {
                1.0
            } else {
                self.plain_metallic()
            },
            emissive: LinearRgba::rgb(glow.red * gain, glow.green * gain, glow.blue * gain),
            emissive_texture: curtain.map(|m| m.albedo.clone()),
            ..default()
        }
    }
}

/// How much a lit window's glow is raised when it shows the painted plaster
/// as a curtain, so that on average it glows as brightly as the flat glow
/// it replaces (WISH-083).
pub const WINDOW_CURTAIN_GAIN: f32 = 3.28;

impl Look {
    /// What a box of this look is made of, as an arrow meets it (D10 of
    /// plan v0.10.0). A flame or the coals of a fire is nothing to hit.
    pub fn stuff(self) -> Stuff {
        match self {
            Self::Stone | Self::StoneTrim | Self::Flagstone => Stuff::Stone,
            Self::Plaster => Stuff::Plaster,
            Self::Oak
            | Self::OakDark
            | Self::Timber
            | Self::Bark
            | Self::BookRed
            | Self::BookGreen
            | Self::BookBrown => Stuff::Wood,
            Self::Cobble => Stuff::Cobble,
            Self::Earth => Stuff::Earth,
            Self::Grass => Stuff::Grass,
            Self::Gravel => Stuff::Gravel,
            Self::Carpet | Self::CarpetBorder => Stuff::Carpet,
            Self::Linen | Self::Blanket | Self::Canvas => Stuff::Cloth,
            Self::RoofTile | Self::Slate | Self::Terracotta => Stuff::Clay,
            Self::Lead => Stuff::Lead,
            Self::Iron | Self::Brass => Stuff::Metal,
            Self::Foliage | Self::Turnip => Stuff::Foliage,
            Self::Straw => Stuff::Straw,
            Self::Water => Stuff::Water,
            Self::WindowLit | Self::WindowDark => Stuff::Glass,
            Self::Flame | Self::Ember => Stuff::Air,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_has_a_sane_finish() {
        for look in Look::ALL {
            assert!(look.tile() > 0.0, "{look:?}");
            let m = look.material(&HashMap::<TextureKind, SurfaceImages>::new());
            assert!(m.base_color_texture.is_none());
            assert!((0.0..=1.0).contains(&m.perceptual_roughness));
        }
        assert!((Look::Brass.material(&HashMap::<_, _>::new()).metallic - 1.0).abs() < 1e-6);
        assert!(
            Look::Water
                .material(&HashMap::<_, _>::new())
                .perceptual_roughness
                < 0.2
        );
        assert!(Look::WindowLit.emissive().red > 1.0);
        assert_eq!(Look::Flame.emissive(), Mat::Flame.emissive());
        assert_eq!(Look::Ember.emissive(), Mat::Ember.emissive());
        assert_eq!(Look::Stone.emissive(), LinearRgba::BLACK);
        assert!((Look::Stone.tile() - 2.0).abs() < 1e-6);
        assert!((Look::Brass.tile() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn scanned_looks_use_their_scan_and_others_keep_the_paint() {
        let handle = |n: u128| Handle::Uuid(bevy::asset::uuid::Uuid::from_u128(n), default());
        let images: HashMap<_, _> = TextureKind::ALL
            .into_iter()
            .map(|k| {
                let surface = SurfaceImages {
                    albedo: handle(1),
                    normal: handle(2),
                    orm: handle(3),
                };
                (k, surface)
            })
            .collect();
        // Each scan has its own three handles, so a look that picks the
        // wrong scan fails.
        let scan_images = |i: usize| {
            let base = 10 + 3 * i as u128;
            SurfaceImages {
                albedo: handle(base),
                normal: handle(base + 1),
                orm: handle(base + 2),
            }
        };
        let scans: HashMap<_, _> = Scan::ALL
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, scan_images(i)))
            .collect();
        let none = HashMap::<Scan, SurfaceImages>::new();
        for look in Look::ALL {
            let with = look.material_with(&images, &scans);
            let without = look.material_with(&images, &none);
            assert_eq!(
                without.base_color_texture,
                look.material(&images).base_color_texture
            );
            if let Some((scan, tint, size)) = look.scan_finish() {
                let own = &scans[&scan];
                assert_eq!(
                    with.base_color_texture,
                    Some(own.albedo.clone()),
                    "{look:?}"
                );
                assert_eq!(with.normal_map_texture, Some(own.normal.clone()));
                assert_eq!(with.metallic_roughness_texture, Some(own.orm.clone()));
                assert_eq!(with.base_color, tint);
                assert!(with.metallic.abs() < 1e-6);
                let scale = look.tile() / size;
                assert_eq!(
                    with.uv_transform,
                    bevy::math::Affine2::from_scale(Vec2::splat(scale)),
                    "{look:?}"
                );
            } else {
                assert_eq!(
                    with.base_color_texture, without.base_color_texture,
                    "{look:?}"
                );
            }
        }
        let scanned: Vec<_> = Look::ALL
            .into_iter()
            .filter_map(|l| l.scan_finish().map(|(s, _, _)| (l, s)))
            .collect();
        assert_eq!(
            scanned,
            vec![
                (Look::Stone, Scan::Limestone),
                (Look::StoneTrim, Scan::StoneTrim),
                (Look::Flagstone, Scan::StoneTrim),
                (Look::Plaster, Scan::Plaster),
                (Look::Oak, Scan::Oak),
                (Look::OakDark, Scan::OakDark),
                (Look::Timber, Scan::OakDark),
                (Look::Cobble, Scan::Cobble),
                (Look::Earth, Scan::Ground),
                (Look::Grass, Scan::Ground),
                (Look::Straw, Scan::Straw),
            ]
        );
        assert_eq!(
            Look::Plaster.scan_finish().map(|f| f.1),
            Some(Color::srgb(0.86, 0.82, 0.74))
        );
        assert_eq!(
            Look::Flagstone.scan_finish(),
            Some((Scan::StoneTrim, Color::srgb(0.9, 0.88, 0.86), 4.0))
        );
        assert_eq!(
            Look::Timber.scan_finish().map(|f| f.1),
            Some(Color::srgb(0.6, 0.56, 0.54))
        );
        assert_eq!(
            Look::Earth.scan_finish().map(|f| f.1),
            Some(Color::srgb(0.68, 0.62, 0.54))
        );
        assert_eq!(
            Look::Grass.scan_finish().map(|f| f.1),
            Some(Color::srgb(0.7, 0.72, 0.62))
        );
    }

    #[test]
    fn scanned_lawn_earth_and_plaster_land_on_believable_albedos() {
        use crate::textures::scan_albedo;
        let of = |look: Look| {
            let (scan, tint, _) = look.scan_finish().unwrap();
            scan_albedo(scan, tint)
        };
        let grass = of(Look::Grass);
        assert!((0.10..=0.16).contains(&grass), "grass {grass}");
        let earth = of(Look::Earth);
        assert!((0.08..=0.13).contains(&earth), "earth {earth}");
        let plaster = of(Look::Plaster);
        assert!((0.28..=0.38).contains(&plaster), "plaster {plaster}");
    }

    #[test]
    fn lead_is_a_flat_pale_worn_grey() {
        // The painted plaster's mottling and stains, in a cool grey, read
        // as weathered lead at its own scale; without a normal map the
        // sheets lie flat, and the plaster has no metal in it.
        assert_eq!(Look::Lead.texture(), Some(TextureKind::Plaster));
        assert_eq!(Look::Lead.scan_finish(), None);
        assert!((Look::Lead.tile() - TextureKind::Plaster.world_size()).abs() < 1e-6);
        let surface = SurfaceImages {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
        };
        let images: HashMap<_, _> = TextureKind::ALL
            .into_iter()
            .map(|k| (k, surface.clone()))
            .collect();
        let lead = Look::Lead.material(&images);
        assert!(lead.base_color_texture.is_some());
        assert!(lead.metallic_roughness_texture.is_some());
        assert!(lead.normal_map_texture.is_none());
        for look in Look::ALL.into_iter().filter(|l| *l != Look::Lead) {
            assert_eq!(
                look.material(&images).normal_map_texture.is_some(),
                look.texture().is_some(),
                "{look:?}"
            );
        }
        let maps = crate::textures::patterns::paint(TextureKind::Plaster);
        assert!(maps.orm.as_chunks::<4>().0.iter().all(|p| p[2] == 0));
        // Pale, grey and a little cool.
        let mean = painted_plaster_mean();
        let t = Look::Lead.tint().to_linear();
        let c = [mean.red * t.red, mean.green * t.green, mean.blue * t.blue];
        let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        assert!((0.18..=0.26).contains(&lum), "{lum}");
        let spread =
            c.iter().copied().fold(f32::MIN, f32::max) - c.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread <= 0.12 * lum, "grey: {c:?}");
        assert!(c[2] >= c[0], "cool: {c:?}");
    }

    #[test]
    fn foliage_is_light_enough_to_show_its_shape() {
        let l = crate::textures::luminance(Look::Foliage.tint());
        assert!(l >= 0.15, "{l}");
        let c = Look::Foliage.tint().to_srgba();
        assert!(c.green > c.red && c.green > c.blue);
    }

    #[test]
    fn painted_plaster_keeps_its_albedo_and_only_the_scan_is_darkened() {
        // The painted path (`--generated-textures`) multiplies the painted
        // plaster with `tint()`: about 0.256, as before WISH-083. Only the
        // scan, which is twice as light, is darkened (by `scan_finish`).
        let mean = painted_plaster_mean();
        let tint = Look::Plaster.tint().to_linear();
        let painted = 0.2126 * mean.red * tint.red
            + 0.7152 * mean.green * tint.green
            + 0.0722 * mean.blue * tint.blue;
        assert!(
            (0.24..=0.28).contains(&painted),
            "painted plaster {painted}"
        );
        assert_eq!(Look::Plaster.tint(), Color::srgb(0.97, 0.93, 0.85));
        assert_eq!(
            Look::Plaster.scan_finish().map(|f| f.1),
            Some(Mat::Plaster.scan_tint())
        );
    }

    /// Mean linear colour of the painted plaster, as a lit window shows it.
    fn painted_plaster_mean() -> LinearRgba {
        let maps = crate::textures::patterns::paint(TextureKind::Plaster);
        let pixels = maps.albedo.as_chunks::<4>().0;
        let mut sum = [0.0_f64; 3];
        for px in pixels {
            let c = Color::srgb_u8(px[0], px[1], px[2]).to_linear();
            sum[0] += f64::from(c.red);
            sum[1] += f64::from(c.green);
            sum[2] += f64::from(c.blue);
        }
        let n = pixels.len() as f64;
        LinearRgba::rgb(
            (sum[0] / n) as f32,
            (sum[1] / n) as f32,
            (sum[2] / n) as f32,
        )
    }

    #[test]
    fn a_lit_window_glows_through_a_curtain_as_bright_as_before() {
        let surface = SurfaceImages {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
        };
        let images: HashMap<_, _> = [(TextureKind::Plaster, surface)].into_iter().collect();
        let window = Look::WindowLit.material(&images);
        assert_eq!(
            window.emissive_texture,
            Some(images[&TextureKind::Plaster].albedo.clone())
        );
        assert!(window.base_color_texture.is_none());
        // The curtain's mean keeps the old flat glow on average.
        let mean = painted_plaster_mean();
        let old = LinearRgba::rgb(1.6, 0.85, 0.32);
        let shown = window.emissive;
        let lum = |c: LinearRgba| 0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue;
        let glow = LinearRgba::rgb(
            shown.red * mean.red,
            shown.green * mean.green,
            shown.blue * mean.blue,
        );
        let ratio = lum(glow) / lum(old);
        assert!(
            (0.95..=1.05).contains(&ratio),
            "ratio {ratio}, mean {mean:?}"
        );
        // Without the painted plaster the window keeps its flat glow.
        let bare = Look::WindowLit.material(&HashMap::<TextureKind, SurfaceImages>::new());
        assert!(bare.emissive_texture.is_none());
        assert_eq!(bare.emissive, old);
        assert_eq!(Look::WindowLit.emissive(), old);
    }

    #[test]
    fn textured_looks_use_the_maps() {
        let surface = SurfaceImages {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
        };
        let images: HashMap<_, _> = TextureKind::ALL
            .into_iter()
            .map(|k| (k, surface.clone()))
            .collect();
        for look in Look::ALL {
            let m = look.material(&images);
            assert_eq!(m.base_color_texture.is_some(), look.texture().is_some());
        }
        let grass = Look::Grass.material(&images);
        assert!((grass.metallic - 1.0).abs() < 1e-6);
        assert!((grass.perceptual_roughness - 1.0).abs() < 1e-6);
    }
}
