// SPDX-License-Identifier: GPL-3.0-or-later
//! What guard meshes are painted with, and the materials for it.
//!
//! A [`Paint`] is a palette material, a palette texture dyed to a colour
//! (hose, gambesons, skin, hair), mail, eyes or a lantern's glowing horn
//! panes. Every paint has one shared material under a fixed id, so all
//! guards share it. At spawn the material is a plain colour (the spawn
//! code has no texture palette); [`refine_paints`] swaps in the textured
//! material as soon as the palette exists.

use super::shape::Tile;
use crate::textures::patterns::{TextureKind, to_byte};
use crate::textures::scanned::scanned_material;
use crate::textures::{GameMaterials, Mat, Metal, Scan, SurfaceImages, Wear, material_for};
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
    /// A guard's iron (helmet, plates, hilt, lantern), rusted to his
    /// grade (WISH-088).
    Iron(Wear),
    /// Riveted mail: iron with a fine ring relief, rusted to the guard's
    /// grade (WISH-088).
    Mail(Wear),
    /// Eyes and the line of the mouth.
    Eye,
    /// Lantern panes of scraped horn, lit from inside.
    Horn,
}

/// Metres of mail per texture repeat of the painted mail.
const MAIL_TILE: f32 = 0.05;

/// sRGB colour of the lantern light and its panes.
pub const LANTERN_GLOW: [f32; 3] = [0.92, 0.66, 0.36];

impl Paint {
    /// A texture dyed to `rgb` (sRGB, `0..=1`).
    pub fn dyed(mat: Mat, rgb: [f32; 3]) -> Self {
        Self::Dyed(mat, rgb.map(to_byte))
    }

    /// World size in metres of one texture repeat, and the step of the
    /// repeats round a part (see [`super::shape::repeats_round`]): half a
    /// repeat for a material whose scan repeats a whole number of times in
    /// half a tile (leather, quilting, wool, linen, iron), whole repeats
    /// for every other paint, whose texture meets itself only there.
    pub fn tile(self) -> Tile {
        match self {
            Self::Iron(_) => Self::Plain(Mat::Iron).tile(),
            Self::Plain(m) | Self::Dyed(m, _) => {
                let halves = 0.5 / m.scan_repeat();
                let step = if (halves - halves.round()).abs() < 1e-4 {
                    0.5
                } else {
                    1.0
                };
                Tile {
                    size: m.world_size(),
                    step,
                }
            }
            Self::Mail(_) => Tile::from(MAIL_TILE),
            Self::Eye | Self::Horn => Tile::from(1.0),
        }
    }

    /// Tile units after which the paint's texture meets itself across a
    /// seam in the default look: the material's scan repeat (see
    /// [`Mat::scan_repeat`]), one ring column of the chainmail scan for
    /// mail, a whole tile for eyes and horn.
    pub fn seam(self) -> f32 {
        match self {
            Self::Plain(m) | Self::Dyed(m, _) => m.scan_repeat(),
            Self::Iron(_) => Mat::Iron.scan_repeat(),
            Self::Mail(_) => Scan::Chainmail
                .feature_size()
                .map_or(1.0, |ring| ring / MAIL_TILE),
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
            Self::Iron(_) => Self::Plain(Mat::Iron).swatch(),
            Self::Mail(_) => mean_albedo(Mat::Iron).map(|c| c * 0.8),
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
            Self::Iron(_) => material_for(Mat::Iron, images),
            Self::Dyed(m, _) => StandardMaterial {
                base_color: dye(m, self.swatch()),
                ..material_for(m, images)
            },
            Self::Mail(_) => StandardMaterial {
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

    /// The textured material from the whole palette. Like
    /// [`Self::material`], but a material with a loaded scan (leather,
    /// oiled leather, quilting, oak, wool, linen, iron) uses the scan, and a
    /// dyed scan is dyed against the scan's own average colour. Mail wears
    /// the chainmail scan when it is loaded, untinted and metallic; a
    /// guard's iron and mail show the rust of his grade (WISH-088); eyes
    /// and horn keep their own look.
    pub fn material_in(self, palette: &GameMaterials) -> StandardMaterial {
        match self {
            Self::Plain(m) => palette.material(m),
            Self::Iron(wear) => {
                palette.rusted(palette.unworn(Mat::Iron), palette.source(Metal::Iron), wear)
            }
            Self::Dyed(m, _) => match palette.scan_mean(m) {
                Some(mean) => StandardMaterial {
                    base_color: dye_over(mean, self.swatch()),
                    ..palette.material(m)
                },
                None => self.material(&palette.images),
            },
            Self::Mail(wear) => {
                let base = match palette.scans.get(&Scan::Chainmail) {
                    Some(maps) => scanned_material(
                        Color::WHITE,
                        self.tile().size,
                        Scan::Chainmail.world_size(),
                        Scan::Chainmail.finish().metallic_factor(),
                        maps,
                    ),
                    None => self.material(&palette.images),
                };
                palette.rusted(base, palette.source(Metal::Mail), wear)
            }
            Self::Eye | Self::Horn => self.material(&palette.images),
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
    dye_over(mean_albedo(mat), rgb)
}

/// Tint that makes a texture of average colour `have` average out at
/// `rgb` (both sRGB). Each channel's factor is capped at 3.
pub fn dye_over(have: [f32; 3], rgb: [f32; 3]) -> Color {
    let [r, g, b] = rgb;
    let [mr, mg, mb] = have;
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
            let _ = materials.insert(paint.0.handle().id(), paint.0.material_in(&palette));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::scanned::{decode, mean_srgb};
    use crate::textures::{Scan, Source};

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
        // Half steps round a part where the scan repeats a whole number of
        // times in half a tile, whole steps for every painted texture.
        let tile = |size: f32, step: f32| Tile { size, step };
        assert_eq!(p.tile(), tile(Mat::Wool.world_size(), 0.5));
        for mat in [
            Mat::Leather,
            Mat::LeatherDark,
            Mat::Quilt,
            Mat::Cloth,
            Mat::Iron,
        ] {
            assert_eq!(
                Paint::Plain(mat).tile(),
                tile(mat.world_size(), 0.5),
                "{mat:?}"
            );
        }
        // Skin, hair, brass and cord have no scan; the rope and oak scans
        // do not fit half a tile a whole number of times.
        for mat in [
            Mat::Wax,
            Mat::Felt,
            Mat::Brass,
            Mat::Cord,
            Mat::Rope,
            Mat::Oak,
        ] {
            assert_eq!(
                Paint::Plain(mat).tile(),
                tile(mat.world_size(), 1.0),
                "{mat:?}"
            );
        }
        assert_eq!(Paint::Mail(Wear::Clean).tile(), tile(0.05, 1.0));
        assert_eq!(Paint::Eye.tile(), tile(1.0, 1.0));
        assert_eq!(Paint::Horn.tile(), tile(1.0, 1.0));
    }

    #[test]
    fn seams_meet_after_a_scan_repeat_or_a_ring_column() {
        assert!((Paint::dyed(Mat::Wool, [0.5; 3]).seam() - 0.25).abs() < 1e-6);
        assert!((Paint::Plain(Mat::Cloth).seam() - 0.125).abs() < 1e-6);
        assert!((Paint::Plain(Mat::Leather).seam() - 0.5).abs() < 1e-6);
        assert!((Paint::Plain(Mat::Wax).seam() - 1.0).abs() < 1e-6);
        // One ring column of the chainmail scan: six to a mail tile.
        assert!((Paint::Mail(Wear::Clean).seam() - 1.0 / 6.0).abs() < 1e-5);
        assert!((Paint::Eye.seam() - 1.0).abs() < 1e-6);
        assert!((Paint::Horn.seam() - 1.0).abs() < 1e-6);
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
        let mail = Paint::Mail(Wear::Clean).swatch();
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
        let mail = Paint::Mail(Wear::Clean).material(&imgs);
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

    /// A palette with painted images and the given scans loaded, each
    /// with its own handles and the given mean colour.
    fn scanned_palette(scans: &[(Scan, [f32; 3])]) -> GameMaterials {
        let surface = |n: u128| SurfaceImages {
            albedo: Handle::Uuid(Uuid::from_u128(n), default()),
            normal: Handle::Uuid(Uuid::from_u128(n + 1), default()),
            orm: Handle::Uuid(Uuid::from_u128(n + 2), default()),
        };
        GameMaterials {
            images: images(),
            scans: scans
                .iter()
                .enumerate()
                .map(|(i, (s, _))| (*s, surface(1000 + i as u128 * 10)))
                .collect(),
            scan_means: scans.iter().copied().collect(),
            ..default()
        }
    }

    #[test]
    fn guards_wear_the_scans_when_they_are_loaded() {
        let leather_mean = [0.4, 0.2, 0.15];
        let quilt_mean = [0.6, 0.6, 0.65];
        let palette = scanned_palette(&[(Scan::Leather, leather_mean), (Scan::Quilt, quilt_mean)]);
        let leather = &palette.scans[&Scan::Leather];
        let quilt = &palette.scans[&Scan::Quilt];
        // Plain paints are the palette's (scanned) material.
        for mat in [Mat::Leather, Mat::LeatherDark] {
            let m = Paint::Plain(mat).material_in(&palette);
            assert_eq!(
                m.base_color_texture,
                Some(leather.albedo.clone()),
                "{mat:?}"
            );
            assert_eq!(m.normal_map_texture, Some(leather.normal.clone()));
            assert_eq!(m.base_color, mat.scan_tint());
            assert_eq!(m.uv_transform, palette.material(mat).uv_transform);
        }
        // A dyed gambeson aims at its colour on the scan, not on the paint.
        let gambeson = Paint::dyed(Mat::Quilt, [0.5, 0.45, 0.35]);
        let m = gambeson.material_in(&palette);
        assert_eq!(m.base_color_texture, Some(quilt.albedo.clone()));
        assert_eq!(m.metallic_roughness_texture, Some(quilt.orm.clone()));
        assert_eq!(m.base_color, dye_over(quilt_mean, gambeson.swatch()));
        assert_ne!(m.base_color, dye(Mat::Quilt, gambeson.swatch()));
        // Without a scan everything stays painted.
        let painted = scanned_palette(&[]);
        let hose = Paint::dyed(Mat::Wool, [0.3, 0.2, 0.1]);
        for paint in [
            hose,
            Paint::Plain(Mat::Iron),
            Paint::Mail(Wear::Clean),
            Paint::Eye,
            Paint::Horn,
            gambeson,
        ] {
            assert_eq!(
                format!("{:?}", paint.material_in(&painted)),
                format!("{:?}", paint.material(&painted.images)),
                "{paint:?}"
            );
        }
        // With only the leather and quilt scans loaded, the wool hose and
        // the mail stay painted; eyes and horn never wear a scan.
        for paint in [hose, Paint::Mail(Wear::Clean), Paint::Eye, Paint::Horn] {
            assert_eq!(
                format!("{:?}", paint.material_in(&palette)),
                format!("{:?}", paint.material(&palette.images)),
                "{paint:?}"
            );
        }
    }

    #[test]
    fn dye_over_matches_dye_on_the_painted_mean() {
        let want = [0.42, 0.19, 0.15];
        assert_eq!(dye_over(mean_albedo(Mat::Wool), want), dye(Mat::Wool, want));
        let tint = dye_over([0.5, 0.5, 0.5], [0.25, 0.5, 2.0]).to_linear();
        let half = Color::srgb(0.5, 0.5, 0.5).to_linear().red;
        let quarter = Color::srgb(0.25, 0.25, 0.25).to_linear().red;
        assert!((tint.red - quarter / half).abs() < 1e-6, "{tint:?}");
        assert!((tint.green - 1.0).abs() < 1e-6);
        assert!((tint.blue - 3.0).abs() < 1e-6, "capped");
    }

    #[test]
    fn oiled_leather_on_the_scan_stays_nearly_black() {
        let scan = decode(Scan::Leather.files().color).unwrap();
        let mean = mean_srgb(&scan.rgba);
        let tint = Mat::LeatherDark.scan_tint().to_srgba();
        let on_scan = [
            mean[0] * tint.red,
            mean[1] * tint.green,
            mean[2] * tint.blue,
        ];
        let painted = Paint::Plain(Mat::LeatherDark).swatch();
        assert!(close(on_scan, painted, 0.01), "{on_scan:?} vs {painted:?}");
        assert!(on_scan.iter().all(|c| *c < 0.2), "{on_scan:?}");
    }

    #[test]
    fn refined_paints_use_the_loaded_scans() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .insert_resource(scanned_palette(&[(Scan::Leather, [0.4, 0.2, 0.15])]))
            .add_systems(Update, refine_paints);
        let paint = Paint::Plain(Mat::Leather);
        app.world_mut().spawn(GuardPaint(paint));
        app.update();
        let palette = app.world().resource::<GameMaterials>();
        let want = palette.scans[&Scan::Leather].albedo.clone();
        let got = app
            .world()
            .resource::<Assets<StandardMaterial>>()
            .get(paint.handle().id())
            .and_then(|m| m.base_color_texture.clone());
        assert_eq!(got, Some(want));
    }

    #[test]
    fn undyed_cloth_on_the_scans_keeps_its_painted_colour() {
        // Like the oiled leather: the tint lands the scan's average on the
        // painted average, so blankets, bolsters and sheets keep their
        // colour when the scans are on.
        for (mat, scan) in [
            (Mat::Wool, Scan::Wool),
            (Mat::Cloth, Scan::Linen),
            (Mat::Bedding, Scan::Linen),
        ] {
            let mean = mean_srgb(&decode(scan.files().color).unwrap().rgba);
            let tint = mat.scan_tint().to_srgba();
            let on_scan = [
                mean[0] * tint.red,
                mean[1] * tint.green,
                mean[2] * tint.blue,
            ];
            let painted = Paint::Plain(mat).swatch();
            assert!(
                close(on_scan, painted, 0.01),
                "{mat:?}: {on_scan:?} vs {painted:?}"
            );
        }
        // Iron goes to a dull grey of about 0.5, lighter than the painted
        // iron, so it does not turn black by night.
        let mean = mean_srgb(&decode(Scan::Iron.files().color).unwrap().rgba);
        let tint = Mat::Iron.scan_tint().to_srgba();
        let on_scan = [
            mean[0] * tint.red,
            mean[1] * tint.green,
            mean[2] * tint.blue,
        ];
        assert!(close(on_scan, [0.5; 3], 0.01), "{on_scan:?}");
        assert!(on_scan[0] > Paint::Plain(Mat::Iron).swatch()[0] + 0.2);
    }

    #[test]
    fn mail_wears_the_chainmail_scan_when_it_is_loaded() {
        let palette = scanned_palette(&[(Scan::Chainmail, [0.33, 0.33, 0.34])]);
        let maps = &palette.scans[&Scan::Chainmail];
        let m = Paint::Mail(Wear::Clean).material_in(&palette);
        assert_eq!(m.base_color_texture, Some(maps.albedo.clone()));
        assert_eq!(m.normal_map_texture, Some(maps.normal.clone()));
        assert_eq!(m.metallic_roughness_texture, Some(maps.orm.clone()));
        assert_eq!(m.base_color, Color::WHITE);
        // Metal through the blue channel; opaque.
        assert!((m.metallic - 1.0).abs() < f32::EPSILON);
        assert_eq!(m.alpha_mode, AlphaMode::Opaque);
        // Mail meshes are built for 0.05 m per UV unit; the scan covers
        // 1.6 / 3 m, so one unit holds six of its 64 ring columns.
        assert_eq!(
            m.uv_transform,
            bevy::math::Affine2::from_scale(bevy::math::Vec2::splat(0.05 / (1.6 / 3.0)))
        );
        // Hair never wears the wool scan, the tunic does, dyed to its colour.
        let palette = scanned_palette(&[(Scan::Wool, [0.94, 0.94, 0.94])]);
        let hair = Paint::dyed(Mat::Felt, [0.3, 0.2, 0.1]);
        assert_eq!(
            format!("{:?}", hair.material_in(&palette)),
            format!("{:?}", hair.material(&palette.images))
        );
        let tunic = Paint::dyed(Mat::Wool, [0.42, 0.19, 0.15]);
        let m = tunic.material_in(&palette);
        assert_eq!(
            m.base_color_texture,
            Some(palette.scans[&Scan::Wool].albedo.clone())
        );
        assert_eq!(m.base_color, dye_over([0.94, 0.94, 0.94], tunic.swatch()));
    }

    #[test]
    fn a_guards_iron_and_mail_show_his_rust() {
        let mut palette = scanned_palette(&[(Scan::Iron, [0.5; 3]), (Scan::Chainmail, [0.33; 3])]);
        let worn = |n: u128, normal: &Handle<Image>| SurfaceImages {
            albedo: Handle::Uuid(Uuid::from_u128(n), default()),
            normal: normal.clone(),
            orm: Handle::Uuid(Uuid::from_u128(n + 1), default()),
        };
        let iron_normal = palette.scans[&Scan::Iron].normal.clone();
        let mail_normal = palette.scans[&Scan::Chainmail].normal.clone();
        for (k, wear) in Wear::RUSTY.into_iter().enumerate() {
            let n = 5000 + 10 * k as u128;
            palette
                .worn
                .insert((Source::Scanned(Scan::Iron), wear), worn(n, &iron_normal));
            palette.worn.insert(
                (Source::Scanned(Scan::Chainmail), wear),
                worn(n + 5, &mail_normal),
            );
        }
        for wear in Wear::RUSTY {
            let iron = Paint::Iron(wear).material_in(&palette);
            let maps = &palette.worn[&(Source::Scanned(Scan::Iron), wear)];
            assert_eq!(
                iron.base_color_texture,
                Some(maps.albedo.clone()),
                "{wear:?}"
            );
            assert_eq!(iron.metallic_roughness_texture, Some(maps.orm.clone()));
            assert_eq!(iron.normal_map_texture, Some(iron_normal.clone()));
            assert_eq!(iron.base_color, Mat::Iron.scan_tint());
            let mail = Paint::Mail(wear).material_in(&palette);
            let maps = &palette.worn[&(Source::Scanned(Scan::Chainmail), wear)];
            assert_eq!(mail.base_color_texture, Some(maps.albedo.clone()));
            assert_eq!(
                mail.uv_transform,
                Paint::Mail(Wear::Clean).material_in(&palette).uv_transform
            );
        }
        // A clean guard shows the bare scans.
        let clean = Paint::Iron(Wear::Clean).material_in(&palette);
        assert_eq!(
            clean.base_color_texture,
            Some(palette.scans[&Scan::Iron].albedo.clone())
        );
        let clean_mail = Paint::Mail(Wear::Clean).material_in(&palette);
        assert_eq!(
            clean_mail.base_color_texture,
            Some(palette.scans[&Scan::Chainmail].albedo.clone())
        );
        // Shape and size follow the iron; one shared material per grade.
        for wear in Wear::ALL {
            assert_eq!(Paint::Iron(wear).tile(), Paint::Plain(Mat::Iron).tile());
            assert!((Paint::Iron(wear).seam() - Mat::Iron.scan_repeat()).abs() < 1e-6);
            assert_eq!(Paint::Iron(wear).swatch(), Paint::Plain(Mat::Iron).swatch());
            assert_eq!(Paint::Mail(wear).tile(), Paint::Mail(Wear::Clean).tile());
            assert_eq!(
                format!("{:?}", Paint::Iron(wear).material(&palette.images)),
                format!("{:?}", Paint::Plain(Mat::Iron).material(&palette.images))
            );
        }
        let handles: HashSet<_> = Wear::ALL
            .into_iter()
            .flat_map(|w| [Paint::Iron(w).handle(), Paint::Mail(w).handle()])
            .collect();
        assert_eq!(handles.len(), 8);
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
        assert_ne!(Paint::Eye.handle(), Paint::Mail(Wear::Clean).handle());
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
