// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use bevy::image::ImageAddressMode;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Every scan decoded once for all tests (decoding takes a moment).
fn loaded() -> &'static [(Scan, Result<ScanImages, String>)] {
    static ALL: OnceLock<Vec<(Scan, Result<ScanImages, String>)>> = OnceLock::new();
    ALL.get_or_init(load_all)
}

fn images_of(scan: Scan) -> &'static ScanImages {
    let (_, result) = loaded()
        .iter()
        .find(|(s, _)| *s == scan)
        .unwrap_or_else(|| panic!("{scan:?} was not loaded"));
    result.as_ref().unwrap_or_else(|e| panic!("{scan:?}: {e}"))
}

#[test]
fn every_scan_is_embedded_as_jpeg_files() {
    let names: HashSet<_> = Scan::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(names.len(), Scan::ALL.len(), "names are unique");
    assert_eq!(Scan::Limestone.name(), "limestone");
    assert_eq!(Scan::StoneTrim.name(), "stone_trim");
    assert_eq!(Scan::Plaster.name(), "plaster");
    assert_eq!(Scan::Oak.name(), "oak");
    assert_eq!(Scan::OakDark.name(), "oak_dark");
    assert_eq!(Scan::Cobble.name(), "cobble");
    assert_eq!(Scan::Ground.name(), "ground");
    assert_eq!(Scan::Straw.name(), "straw");
    assert_eq!(Scan::Leather.name(), "leather");
    assert_eq!(Scan::Quilt.name(), "quilt");
    let mut seen = HashSet::new();
    for scan in Scan::ALL {
        let files = scan.files();
        for bytes in [files.color, files.normal, files.rough] {
            // Every JPEG starts with the start-of-image marker.
            assert_eq!(&bytes[..2], &[0xFF, 0xD8], "{scan:?}");
            assert!(seen.insert(bytes.as_ptr()), "{scan:?} shares a file");
        }
    }
}

#[test]
fn every_map_decodes_at_its_size() {
    for scan in Scan::ALL {
        let files = scan.files();
        let color = decode(files.color).unwrap();
        assert_eq!(color.size, MAP_SIZE, "{scan:?}");
        assert_eq!(color.rgba.len(), (MAP_SIZE * MAP_SIZE * 4) as usize);
        let normal = decode(files.normal).unwrap();
        assert_eq!(normal.size, MAP_SIZE, "{scan:?}");
        let rough = decode(files.rough).unwrap();
        assert_eq!(rough.size, ROUGH_SIZE, "{scan:?}");
        // Grey: red, green and blue agree, so green carries the roughness.
        assert!(
            rough
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[0] == px[1] && px[1] == px[2] && px[3] == 255),
            "{scan:?} roughness is not grey"
        );
    }
}

#[test]
fn colour_is_srgb_and_data_maps_are_linear_with_mips_and_repeat() {
    for scan in Scan::ALL {
        let maps = images_of(scan);
        assert_eq!(
            maps.albedo.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb,
            "{scan:?}"
        );
        assert_eq!(
            maps.normal.texture_descriptor.format,
            TextureFormat::Rgba8Unorm
        );
        assert_eq!(
            maps.orm.texture_descriptor.format,
            TextureFormat::Rgba8Unorm
        );
        assert_eq!(maps.albedo.width(), MAP_SIZE);
        assert_eq!(maps.normal.width(), MAP_SIZE);
        assert_eq!(maps.orm.width(), ROUGH_SIZE);
        // 1024 px down to 1 px is 11 levels, 512 px is 10.
        assert_eq!(maps.albedo.texture_descriptor.mip_level_count, 11);
        assert_eq!(maps.normal.texture_descriptor.mip_level_count, 11);
        assert_eq!(maps.orm.texture_descriptor.mip_level_count, 10);
        for image in [&maps.albedo, &maps.normal, &maps.orm] {
            let ImageSampler::Descriptor(desc) = &image.sampler else {
                panic!("{scan:?}: expected an explicit sampler");
            };
            assert_eq!(desc.address_mode_u, ImageAddressMode::Repeat);
            assert_eq!(desc.address_mode_v, ImageAddressMode::Repeat);
            assert_eq!(desc.anisotropy_clamp, 8);
        }
    }
}

#[test]
fn normal_maps_point_out_of_the_surface() {
    for scan in Scan::ALL {
        let normal = decode(scan.files().normal).unwrap();
        let unit = |b: u8| f64::from(b) / 255.0 * 2.0 - 1.0;
        let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
        for px in normal.rgba.as_chunks::<4>().0 {
            x += unit(px[0]);
            y += unit(px[1]);
            z += unit(px[2]);
        }
        let n = f64::from(normal.size * normal.size);
        let (x, y, z) = (x / n, y / n, z / n);
        // Out of the surface: +Z dominates the mean normal. Deep thatch
        // tilts its fibres the most (mean z about 0.6).
        assert!(z > 0.5, "{scan:?}: mean z {z}");
        assert!(
            x.abs() < 0.1 && y.abs() < 0.1,
            "{scan:?}: mean x {x}, y {y}"
        );
    }
}

#[test]
fn the_mean_colour_averages_the_pixels() {
    assert_eq!(mean_srgb(&[]), [0.0; 3]);
    let two = [255, 0, 51, 9, 0, 0, 51, 200];
    assert_eq!(mean_srgb(&two), [0.5, 0.0, 0.2]);
    // Measured independently on the colour maps (box-filtered to 64 px).
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01);
    let leather = images_of(Scan::Leather).mean;
    assert!(near(leather, [0.389, 0.220, 0.159]), "{leather:?}");
    let quilt = images_of(Scan::Quilt).mean;
    assert!(near(quilt, [0.663, 0.666, 0.686]), "{quilt:?}");
    for scan in Scan::ALL {
        let maps = images_of(scan);
        let color = decode(scan.files().color).unwrap();
        assert_eq!(maps.mean, mean_srgb(&color.rgba), "{scan:?}");
    }
}

#[test]
fn roughness_goes_to_green_and_metalness_is_zero() {
    let grey = [10, 10, 10, 255, 200, 200, 200, 255];
    assert_eq!(
        roughness_to_orm(&grey),
        vec![255, 10, 0, 255, 255, 200, 0, 255]
    );
    let maps = images_of(Scan::Cobble);
    let data = maps.orm.data.as_ref().unwrap();
    let rough = decode(Scan::Cobble.files().rough).unwrap();
    assert_eq!(&data[..4], &[255, rough.rgba[1], 0, 255]);
    assert!(
        data[..(ROUGH_SIZE * ROUGH_SIZE * 4) as usize]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[0] == 255 && px[2] == 0 && px[3] == 255)
    );
}

#[test]
fn only_square_rgba_pixels_are_accepted() {
    let ok = square_rgba(2, 2, TextureFormat::Rgba8Unorm, Some(vec![7; 16])).unwrap();
    assert_eq!(
        ok,
        Decoded {
            size: 2,
            rgba: vec![7; 16]
        }
    );
    assert_eq!(
        square_rgba(2, 1, TextureFormat::Rgba8Unorm, Some(vec![0; 8])),
        Err("not square: 2×1".to_string())
    );
    assert_eq!(
        square_rgba(1, 1, TextureFormat::R8Unorm, Some(vec![0])),
        Err("unexpected pixel format R8Unorm".to_string())
    );
    assert_eq!(
        square_rgba(1, 1, TextureFormat::Rgba8Unorm, None),
        Err("no pixel data".to_string())
    );
    assert_eq!(
        square_rgba(2, 2, TextureFormat::Rgba8Unorm, Some(vec![0; 4])),
        Err("4 bytes for 2×2 pixels".to_string())
    );
}

#[test]
fn broken_files_fail_with_the_name_of_the_map() {
    let good = Scan::Leather.files();
    let junk: &'static [u8] = b"not a jpeg";
    assert!(decode(junk).is_err());
    let cases = [
        (
            ScanFiles {
                color: junk,
                ..good
            },
            "colour map: ",
        ),
        (
            ScanFiles {
                normal: junk,
                ..good
            },
            "normal map: ",
        ),
        (
            ScanFiles {
                rough: junk,
                ..good
            },
            "roughness map: ",
        ),
    ];
    for (files, prefix) in cases {
        let err = load_scan(&files).unwrap_err();
        assert!(err.starts_with(prefix), "{err}");
    }
}

#[test]
fn every_scan_loads() {
    let order: Vec<_> = loaded().iter().map(|(s, _)| *s).collect();
    let mut sorted = order.clone();
    sorted.sort_by_key(|s| Scan::ALL.iter().position(|a| a == s));
    sorted.dedup();
    assert_eq!(sorted, Scan::ALL.to_vec());
    for (scan, result) in loaded() {
        assert!(result.is_ok(), "{scan:?}: {result:?}");
    }
}

#[test]
fn scans_have_believable_real_world_sizes() {
    let near = |a: Option<f32>, want: f32, tol: f32| a.is_some_and(|a| (a - want).abs() <= tol);
    // An ashlar course about 0.15 m high (tall course 0.16 m).
    assert!(near(Scan::Limestone.feature_size(), 0.16, 0.02));
    assert!(near(Scan::StoneTrim.feature_size(), 0.25, 0.01));
    // Planks about 0.2 m wide.
    assert!(near(Scan::Oak.feature_size(), 0.2, 0.01));
    assert!(near(Scan::OakDark.feature_size(), 0.2, 0.01));
    // Cobbles about 0.12 m.
    assert!(near(Scan::Cobble.feature_size(), 0.12, 0.01));
    for scan in [
        Scan::Plaster,
        Scan::Ground,
        Scan::Straw,
        Scan::Leather,
        Scan::Quilt,
    ] {
        assert_eq!(scan.feature_size(), None, "{scan:?}");
    }
    let sizes: Vec<f32> = Scan::ALL.iter().map(|s| s.world_size()).collect();
    assert_eq!(
        sizes,
        vec![1.5, 1.75, 2.0, 1.6, 3.2, 3.6, 2.5, 1.5, 0.5, 0.5]
    );
}

#[test]
fn the_flag_switches_back_to_generated_textures() {
    assert_eq!(TextureSource::from_flag(true), TextureSource::Generated);
    assert_eq!(TextureSource::from_flag(false), TextureSource::Scanned);
    assert_eq!(TextureSource::default(), TextureSource::Generated);
}

#[test]
fn scanned_materials_use_every_map_at_world_scale() {
    let maps = SurfaceImages {
        albedo: Handle::default(),
        normal: Handle::default(),
        orm: Handle::default(),
    };
    let tint = Color::srgb(0.9, 0.8, 0.7);
    let m = scanned_material(tint, 2.0, 1.6, &maps);
    assert_eq!(m.base_color, tint);
    assert_eq!(m.base_color_texture, Some(maps.albedo.clone()));
    assert_eq!(m.normal_map_texture, Some(maps.normal.clone()));
    assert_eq!(m.metallic_roughness_texture, Some(maps.orm.clone()));
    assert_eq!(m.occlusion_texture, None);
    assert!((m.perceptual_roughness - 1.0).abs() < f32::EPSILON);
    assert!(m.metallic.abs() < f32::EPSILON);
    // A UV of 1 used to mean 2 m; now 2 m holds 1.25 repeats of the scan.
    assert_eq!(m.uv_transform, Affine2::from_scale(Vec2::splat(1.25)));
    assert_eq!(
        m.uv_transform.transform_point2(Vec2::ONE),
        Vec2::splat(1.25)
    );
}
