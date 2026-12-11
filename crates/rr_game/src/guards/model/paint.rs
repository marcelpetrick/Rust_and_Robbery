// SPDX-License-Identifier: GPL-3.0-or-later
//! What guard meshes are painted with, and the materials for it.
//!
//! A [`Paint`] is a palette material, a palette texture dyed to a colour
//! (hose, gambesons, skin, hair), mail, eyes or a lantern's glowing horn
//! panes. Every paint has one shared material under a fixed id, so all
//! guards share it. At spawn the material is a plain colour (the spawn
//! code has no texture palette); [`refine_paints`] swaps in the textured
//! material as soon as the palette exists.

use crate::textures::patterns::{TextureKind, to_byte};
use crate::textures::{GameMaterials, Mat, SurfaceImages, material_for};
use bevy::asset::uuid::Uuid;
use bevy::color::LinearRgba;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

/// What a guard part is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    /// A palette material as it is.
    Plain(Mat),
    /// The texture of a palette material, dyed to this sRGB colour on
    /// average.
    Dyed(Mat, [u8; 3]),
    /// Riveted mail: iron with a fine ring relief.
    Mail,
    /// Eyes and the line of the mouth.
    Eye,
    /// Lantern panes of scraped horn, lit from inside.
    Horn,
}

/// sRGB colour of the lantern light and its panes.
pub const LANTERN_GLOW: [f32; 3] = [0.92, 0.66, 0.36];

impl Paint {
    /// A texture dyed to `rgb` (sRGB, `0..=1`).
    pub fn dyed(mat: Mat, rgb: [f32; 3]) -> Self {
        Self::Dyed(mat, rgb.map(to_byte))
    }

    /// World size in metres of one texture repeat.
    pub fn tile(self) -> f32 {
        match self {
            Self::Plain(m) | Self::Dyed(m, _) => m.world_size(),
            Self::Mail => 0.05,
            Self::Eye | Self::Horn => 1.0,
        }
    }

    /// Average sRGB colour, for the plain material used before the
    /// textures exist.
    pub fn swatch(self) -> [f32; 3] {
        match self {
            Self::Plain(m) => {
                let t = m.tint().to_srgba();
                let base = mean_albedo(m);
                [base[0] * t.red, base[1] * t.green, base[2] * t.blue]
            }
            Self::Dyed(_, rgb) => rgb.map(|b| f32::from(b) / 255.0),
            Self::Mail => mean_albedo(Mat::Iron).map(|c| c * 0.8),
            Self::Eye => [0.05, 0.045, 0.04],
            Self::Horn => LANTERN_GLOW,
        }
    }

    /// Shared material handle of this paint (a fixed id derived from it).
    pub fn handle(self) -> Handle<StandardMaterial> {
        Handle::Uuid(uuid_for(&format!("guard paint {self:?}")), default())
    }

    /// The textured material, from the palette's images.
    pub fn material<S: std::hash::BuildHasher>(
        self,
        images: &HashMap<TextureKind, SurfaceImages, S>,
    ) -> StandardMaterial {
        match self {
            Self::Plain(m) => material_for(m, images),
            Self::Dyed(m, _) => StandardMaterial {
                base_color: dye(m, self.swatch()),
                ..material_for(m, images)
            },
            Self::Mail => StandardMaterial {
                base_color: Color::srgb(0.8, 0.8, 0.82),
                normal_map_texture: images.get(&TextureKind::Quilt).map(|q| q.normal.clone()),
                ..material_for(Mat::Iron, images)
            },
            Self::Eye => StandardMaterial {
                base_color: Color::srgb(0.05, 0.045, 0.04),
                perceptual_roughness: 0.3,
                ..default()
            },
            Self::Horn => {
                let [r, g, b] = LANTERN_GLOW;
                let glow = Color::srgb(r, g, b).to_linear();
                StandardMaterial {
                    base_color: dye(Mat::Wax, LANTERN_GLOW),
                    emissive: LinearRgba::rgb(glow.red * 6.0, glow.green * 6.0, glow.blue * 6.0),
                    ..material_for(Mat::Wax, images)
                }
            }
        }
    }

    /// The untextured material used until the palette exists.
    pub fn fallback(self) -> StandardMaterial {
        let [r, g, b] = self.swatch();
        StandardMaterial {
            base_color: Color::srgb(r, g, b),
            ..self.material(&HashMap::<TextureKind, SurfaceImages>::new())
        }
    }
}

/// Average sRGB colour of a material's texture (white when untextured).
pub fn mean_albedo(mat: Mat) -> [f32; 3] {
    let Some(kind) = mat.texture() else {
        return [1.0; 3];
    };
    let n = 8;
    let mut sum = [0.0; 3];
    for i in 0..n * n {
        let c = kind
            .sample((i % n) as f32 / n as f32, (i / n) as f32 / n as f32)
            .color;
        for k in 0..3 {
            sum[k] += c[k];
        }
    }
    sum.map(|s| s / (n * n) as f32)
}

/// Tint that makes the texture of `mat` average out at `rgb` (sRGB).
pub fn dye(mat: Mat, rgb: [f32; 3]) -> Color {
    let [r, g, b] = rgb;
    let [mr, mg, mb] = mean_albedo(mat);
    let want = Color::srgb(r, g, b).to_linear();
    let have = Color::srgb(mr, mg, mb).to_linear();
    let ratio = |w: f32, h: f32| (w / h.max(1e-3)).min(3.0);
    Color::LinearRgba(LinearRgba::rgb(
        ratio(want.red, have.red),
        ratio(want.green, have.green),
        ratio(want.blue, have.blue),
    ))
}

/// A stable id for a shared asset, from FNV-1a over `key`.
pub fn uuid_for(key: &str) -> Uuid {
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013B;
    let mut hash: u128 = 0x6C62_272E_07BB_0142_62B8_2175_6295_C58D;
    for byte in key.bytes() {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    Uuid::from_u128(hash)
}

/// The paint of a guard mesh, so its material can be refined later.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GuardPaint(pub Paint);

/// Paints whose textured material is already in place.
#[derive(Debug, Default)]
pub struct Refined(HashSet<Paint>);

/// Swaps the plain spawn-time materials for textured ones once the
/// palette exists (once per paint).
pub fn refine_paints(
    palette: Option<Res<GameMaterials>>,
    paints: Query<&GuardPaint>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut done: Local<Refined>,
) {
    let Some(palette) = palette else {
        return;
    };
    for paint in &paints {
        if done.0.insert(paint.0) {
            let _ = materials.insert(paint.0.handle().id(), paint.0.material(&palette.images));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3], tol: f32) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
    }

    fn images() -> HashMap<TextureKind, SurfaceImages> {
        let surface = |n: u128| SurfaceImages {
            albedo: Handle::Uuid(Uuid::from_u128(n), default()),
            normal: Handle::Uuid(Uuid::from_u128(n + 1), default()),
            orm: Handle::Uuid(Uuid::from_u128(n + 2), default()),
        };
        TextureKind::ALL
            .into_iter()
            .enumerate()
            .map(|(i, k)| (k, surface(i as u128 * 10)))
            .collect()
    }

    #[test]
    fn dyed_paints_keep_their_colour_in_bytes() {
        let p = Paint::dyed(Mat::Wool, [0.42, 0.19, 0.15]);
        assert_eq!(p, Paint::Dyed(Mat::Wool, [107, 48, 38]));
        assert!(close(
            p.swatch(),
            [107.0 / 255.0, 48.0 / 255.0, 38.0 / 255.0],
            1e-6
        ));
        assert!((p.tile() - Mat::Wool.world_size()).abs() < 1e-6);
        assert!((Paint::Plain(Mat::Leather).tile() - Mat::Leather.world_size()).abs() < 1e-6);
        assert!((Paint::Mail.tile() - 0.05).abs() < 1e-6);
        assert!((Paint::Eye.tile() - 1.0).abs() < 1e-6);
        assert!((Paint::Horn.tile() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn mean_albedo_averages_the_painted_texture() {
        let wool = mean_albedo(Mat::Wool);
        // Natural dark wool, #5A5046, give or take the twill and blotches.
        assert!(close(wool, [0.35, 0.315, 0.276], 0.02), "{wool:?}");
        assert_eq!(mean_albedo(Mat::Flame), [1.0; 3]);
        let dark = Paint::Plain(Mat::LeatherDark).swatch();
        let leather = mean_albedo(Mat::Leather);
        assert!(close(
            dark,
            [leather[0] * 0.42, leather[1] * 0.4, leather[2] * 0.4],
            1e-3
        ));
        let mail = Paint::Mail.swatch();
        let iron = mean_albedo(Mat::Iron);
        assert!(close(mail, iron.map(|c| c * 0.8), 1e-6));
        assert_eq!(Paint::Eye.swatch(), [0.05, 0.045, 0.04]);
        assert_eq!(Paint::Horn.swatch(), LANTERN_GLOW);
    }

    #[test]
    fn dye_scales_the_texture_to_the_wanted_average() {
        let want = [0.42, 0.19, 0.15];
        let tint = dye(Mat::Wool, want).to_linear();
        let [mr, mg, mb] = mean_albedo(Mat::Wool);
        let have = Color::srgb(mr, mg, mb).to_linear();
        let got = Color::linear_rgb(
            tint.red * have.red,
            tint.green * have.green,
            tint.blue * have.blue,
        )
        .to_srgba();
        assert!(close([got.red, got.green, got.blue], want, 1e-3), "{got:?}");
        // Untextured materials take the colour as it is; tints are capped.
        let flat = dye(Mat::Flame, [0.5, 0.5, 0.5]).to_srgba();
        assert!(close([flat.red, flat.green, flat.blue], [0.5; 3], 1e-4));
        let capped = dye(Mat::Leather, [1.0, 1.0, 1.0]).to_linear();
        assert!((capped.red - 3.0).abs() < 1e-6, "{capped:?}");
    }

    #[test]
    fn materials_use_the_palette_images() {
        let imgs = images();
        let quilt = &imgs[&TextureKind::Quilt];
        let iron = &imgs[&TextureKind::Iron];
        let plain = Paint::Plain(Mat::Leather).material(&imgs);
        assert_eq!(
            plain.base_color_texture,
            Some(imgs[&TextureKind::Leather].albedo.clone())
        );
        let dyed = Paint::dyed(Mat::Quilt, [0.5, 0.45, 0.35]).material(&imgs);
        assert_eq!(dyed.base_color_texture, Some(quilt.albedo.clone()));
        assert_eq!(
            dyed.base_color,
            dye(
                Mat::Quilt,
                Paint::dyed(Mat::Quilt, [0.5, 0.45, 0.35]).swatch()
            )
        );
        let mail = Paint::Mail.material(&imgs);
        assert_eq!(mail.base_color_texture, Some(iron.albedo.clone()));
        assert_eq!(mail.normal_map_texture, Some(quilt.normal.clone()));
        assert_eq!(mail.base_color, Color::srgb(0.8, 0.8, 0.82));
        let eye = Paint::Eye.material(&imgs);
        assert!(eye.base_color_texture.is_none());
        assert!((eye.perceptual_roughness - 0.3).abs() < 1e-6);
        let horn = Paint::Horn.material(&imgs);
        assert_eq!(
            horn.base_color_texture,
            Some(imgs[&TextureKind::Wax].albedo.clone())
        );
        assert!(
            horn.emissive.red > horn.emissive.green && horn.emissive.green > horn.emissive.blue
        );
        assert!(horn.emissive.red > 3.0);
        let fallback = Paint::dyed(Mat::Wool, [0.2, 0.3, 0.4]).fallback();
        assert!(fallback.base_color_texture.is_none());
        let c = fallback.base_color.to_srgba();
        assert!(close(
            [c.red, c.green, c.blue],
            [51.0 / 255.0, 77.0 / 255.0, 102.0 / 255.0],
            1e-4
        ));
    }

    #[test]
    fn handles_are_stable_and_distinct() {
        assert_eq!(
            uuid_for(""),
            Uuid::from_u128(0x6C62_272E_07BB_0142_62B8_2175_6295_C58D)
        );
        assert_eq!(uuid_for("a"), uuid_for("a"));
        assert_ne!(uuid_for("a"), uuid_for("b"));
        assert_eq!(Paint::Eye.handle(), Paint::Eye.handle());
        assert_ne!(Paint::Eye.handle(), Paint::Mail.handle());
        assert_ne!(
            Paint::dyed(Mat::Wool, [0.1; 3]).handle(),
            Paint::dyed(Mat::Wool, [0.2; 3]).handle()
        );
    }

    #[test]
    fn paints_are_refined_once_the_palette_exists() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, refine_paints);
        let paint = Paint::dyed(Mat::Wool, [0.3, 0.3, 0.3]);
        let id = paint.handle().id();
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .insert(id, paint.fallback())
            .unwrap();
        app.world_mut().spawn(GuardPaint(paint));
        app.update();
        let untextured = |app: &App| {
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(id)
                .unwrap()
                .base_color_texture
                .is_none()
        };
        assert!(untextured(&app), "no palette yet");
        app.insert_resource(GameMaterials {
            images: images(),
            ..default()
        });
        app.update();
        assert!(!untextured(&app), "textured now");
        // Only once: a later edit is left alone.
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .insert(id, paint.fallback())
            .unwrap();
        app.update();
        assert!(untextured(&app));
    }
}
