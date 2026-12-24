// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::textures::TextureSettings;
use bevy::image::ImageAddressMode;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Every scan decoded once for all tests (decoding takes a moment), at
/// the game's default texture setting.
fn loaded() -> &'static [(Scan, Result<ScanImages, String>)] {
    static ALL: OnceLock<Vec<(Scan, Result<ScanImages, String>)>> = OnceLock::new();
    ALL.get_or_init(|| load_all(TextureSettings::default().max_size))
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
    assert_eq!(Scan::Wool.name(), "wool");
    assert_eq!(Scan::Linen.name(), "linen");
    assert_eq!(Scan::Iron.name(), "iron");
    assert_eq!(Scan::Chainmail.name(), "chainmail");
    assert_eq!(Scan::Rope.name(), "rope");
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
fn every_scan_embeds_its_own_files() {
    // Byte lengths of the colour, normal and roughness files in
    // assets/textures, so a scan that names another scan's files fails.
    let lengths = [
        (Scan::Limestone, [226_852, 390_363, 43_711]),
        (Scan::StoneTrim, [199_795, 387_587, 45_178]),
        (Scan::Plaster, [216_295, 479_627, 56_855]),
        (Scan::Oak, [199_401, 97_161, 28_328]),
        (Scan::OakDark, [215_463, 172_138, 37_271]),
        (Scan::Cobble, [245_740, 449_773, 54_015]),
        (Scan::Ground, [645_000, 1_132_616, 49_532]),
        (Scan::Straw, [254_175, 742_575, 37_057]),
        (Scan::Leather, [28_088, 502_888, 67_225]),
        (Scan::Quilt, [188_501, 505_793, 52_763]),
        (Scan::Wool, [232_375, 884_678, 40_925]),
        (Scan::Linen, [299_396, 1_202_117, 92_900]),
        (Scan::Iron, [181_258, 104_910, 73_513]),
        (Scan::Chainmail, [528_256, 1_315_991, 87_059]),
        (Scan::Rope, [247_707, 452_071, 59_986]),
    ];
    let listed: Vec<Scan> = lengths.iter().map(|(s, _)| *s).collect();
    assert_eq!(listed, Scan::ALL.to_vec());
    let mut total = 0;
    for (scan, [color, normal, rough]) in lengths {
        let files = scan.files();
        assert_eq!(files.color.len(), color, "{scan:?} colour map");
        assert_eq!(files.normal.len(), normal, "{scan:?} normal map");
        assert_eq!(files.rough.len(), rough, "{scan:?} roughness map");
        total += color + normal + rough;
    }
    // The figures that docs/decisions/0002-owner-wishes.md gives: the ten
    // sets of WISH-029 and the five of WISH-038 (study S2 of plan
    // v0.7.0-look), each file at most 1,500,000 bytes (D28).
    assert_eq!(total, 7_751_766 + 5_803_142);
    assert!(Scan::ALL.iter().all(|s| {
        let f = s.files();
        [f.color, f.normal, f.rough]
            .iter()
            .all(|b| b.len() <= 1_500_000)
    }));
}

#[test]
fn every_file_in_the_folder_belongs_to_a_scan() {
    // The texture folder holds the three maps of each scan and SOURCES.md,
    // nothing else, so a set added without a scan (or the other way round)
    // fails here.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/textures");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    on_disk.sort();
    let mut wanted: Vec<String> = Scan::ALL
        .iter()
        .flat_map(|s| ["color", "normal", "rough"].map(|m| format!("{}_{m}.jpg", s.name())))
        .chain(["SOURCES.md".to_string()])
        .collect();
    wanted.sort();
    assert_eq!(on_disk, wanted);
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
        roughness_to_orm(&grey, Finish::DULL),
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
        let err = load_scan(&files, Finish::DULL, TextureSettings::FULL_SIZE).unwrap_err();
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
    // Knitted stitches about 4 mm wide, linen threads about 1 mm apart,
    // mail rings on an 8.3 mm pitch: six columns to a 0.05 m mail tile.
    assert!(near(Scan::Wool.feature_size(), 0.004, 0.0005));
    assert!(near(Scan::Linen.feature_size(), 0.0009, 0.0002));
    assert!(near(Scan::Chainmail.feature_size(), 0.05 / 6.0, 1e-6));
    // One of the three strands of a rope 44 mm thick: a third of its
    // circumference.
    let strand = std::f32::consts::TAU * 0.022 / 3.0;
    assert!(near(Scan::Rope.feature_size(), strand, 0.002));
    for scan in [
        Scan::Plaster,
        Scan::Ground,
        Scan::Straw,
        Scan::Leather,
        Scan::Quilt,
        Scan::Iron,
    ] {
        assert_eq!(scan.feature_size(), None, "{scan:?}");
    }
    let sizes: Vec<f32> = Scan::ALL.iter().map(|s| s.world_size()).collect();
    assert_eq!(
        sizes,
        vec![
            1.5,
            1.75,
            2.0,
            1.6,
            3.2,
            3.6,
            2.5,
            1.5,
            0.5,
            0.5,
            0.25,
            0.125,
            0.25,
            1.6 / 3.0,
            0.37
        ]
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
    let m = scanned_material(tint, 2.0, 1.6, 0.0, &maps);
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

#[test]
fn scans_keep_their_size_at_full_settings_and_shrink_in_proportion_below() {
    let full = TextureSettings::FULL_SIZE;
    assert_eq!(full, 512);
    assert_eq!(scan_edge(MAP_SIZE, full), MAP_SIZE);
    assert_eq!(scan_edge(ROUGH_SIZE, full), ROUGH_SIZE);
    assert_eq!(scan_edge(MAP_SIZE, 4096), MAP_SIZE);
    assert_eq!(scan_edge(MAP_SIZE, full - 1), 512);
    assert_eq!(scan_edge(MAP_SIZE, 256), 512);
    // 300 of 512 asks for at most 600 px: the next halving is 512.
    assert_eq!(scan_edge(MAP_SIZE, 300), 512);
    assert_eq!(scan_edge(MAP_SIZE, 16), 32);
    assert_eq!(scan_edge(MAP_SIZE, 8), 16);
    assert_eq!(scan_edge(ROUGH_SIZE, 8), 8);
    assert_eq!(scan_edge(MAP_SIZE, 1), 2);
    // Never below one pixel.
    assert_eq!(scan_edge(MAP_SIZE, 0), 1);
    assert_eq!(scan_edge(1, 8), 1);
}

#[test]
fn shrinking_halves_with_the_mip_box_filter() {
    // 4×4 image, red channel = 10 × (x + 4y).
    let mut rgba = Vec::new();
    for i in 0..16u8 {
        rgba.extend_from_slice(&[i * 10, 0, 255, 255]);
    }
    let image = Decoded { size: 4, rgba };
    let half = shrink(image.clone(), 2);
    assert_eq!(half.size, 2);
    // Each pixel is the rounded mean of its 2×2 block, like the mip chain.
    assert_eq!(
        half.rgba,
        vec![
            25, 0, 255, 255, 45, 0, 255, 255, 105, 0, 255, 255, 125, 0, 255, 255
        ]
    );
    assert_eq!(
        shrink(image.clone(), 1),
        Decoded {
            size: 1,
            rgba: vec![75, 0, 255, 255]
        }
    );
    // Between two halvings the larger size that fits wins.
    assert_eq!(shrink(image.clone(), 3).size, 2);
    // Already small enough: unchanged.
    assert_eq!(shrink(image.clone(), 4), image);
    assert_eq!(shrink(image.clone(), 64), image);
}

#[test]
fn small_settings_shrink_the_maps_but_keep_the_mean_colour() {
    let small = load_scan(&Scan::Leather.files(), Scan::Leather.finish(), 8).unwrap();
    assert_eq!(small.albedo.width(), 16);
    assert_eq!(small.normal.width(), 16);
    assert_eq!(small.orm.width(), 8);
    // 16 px down to 1 px is 5 levels, 8 px is 4.
    assert_eq!(small.albedo.texture_descriptor.mip_level_count, 5);
    assert_eq!(small.normal.texture_descriptor.mip_level_count, 5);
    assert_eq!(small.orm.texture_descriptor.mip_level_count, 4);
    assert_eq!(
        small.albedo.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb
    );
    // The mean comes from the full-size colour map, so dyed guard
    // clothing has the same colour at every texture setting.
    assert_eq!(small.mean, images_of(Scan::Leather).mean);
    // The roughness still goes to green with metalness 0.
    let data = small.orm.data.as_ref().unwrap();
    assert!(
        data[..8 * 8 * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[0] == 255 && px[2] == 0 && px[3] == 255)
    );
    let rough = shrink(decode(Scan::Leather.files().rough).unwrap(), 8);
    assert_eq!(&data[..4], &[255, rough.rgba[1], 0, 255]);
}

#[test]
fn iron_and_mail_carry_their_metalness_in_the_blue_channel() {
    // Bevy multiplies the material's metallic factor with the blue channel
    // (bevy_pbr 0.20.1, pbr_fragment.wesl), so the constant goes there.
    let iron = Scan::Iron.finish();
    assert_eq!(
        iron,
        Finish {
            metalness: 153,
            min_roughness: 115
        }
    );
    let mail = Scan::Chainmail.finish();
    assert_eq!(
        mail,
        Finish {
            metalness: 179,
            min_roughness: 102
        }
    );
    assert!((iron.metallic_factor() - 1.0).abs() < f32::EPSILON);
    assert!((mail.metallic_factor() - 1.0).abs() < f32::EPSILON);
    assert!(Finish::DULL.metallic_factor().abs() < f32::EPSILON);
    // Smooth pixels rise to the floor, rough ones stay; blue is the metal.
    let grey = [40, 40, 40, 255, 200, 200, 200, 255];
    assert_eq!(
        roughness_to_orm(&grey, iron),
        vec![255, 115, 153, 255, 255, 200, 153, 255]
    );
    for scan in Scan::ALL {
        let maps = images_of(scan);
        let finish = scan.finish();
        let metal = matches!(scan, Scan::Iron | Scan::Chainmail);
        assert_eq!(finish == Finish::DULL, !metal, "{scan:?}");
        let data = maps.orm.data.as_ref().unwrap();
        let level0 = &data[..(ROUGH_SIZE * ROUGH_SIZE * 4) as usize];
        assert!(
            level0
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[2] == finish.metalness
                    && px[1] >= finish.min_roughness
                    && px[0] == 255
                    && px[3] == 255),
            "{scan:?}"
        );
    }
    // Scanned roughness below the floor exists, so the floor does work.
    let rough = decode(Scan::Iron.files().rough).unwrap();
    assert!(rough.rgba.as_chunks::<4>().0.iter().any(|px| px[1] < 115));
}

#[test]
fn the_new_sets_have_their_measured_mean_colours() {
    // Measured independently on the colour maps with Pillow.
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01);
    let means = [
        (Scan::Wool, [0.943, 0.943, 0.943]),
        (Scan::Linen, [0.898, 0.873, 0.869]),
        (Scan::Iron, [0.744, 0.752, 0.752]),
        (Scan::Chainmail, [0.332, 0.335, 0.344]),
        (Scan::Rope, [0.476, 0.415, 0.304]),
    ];
    for (scan, want) in means {
        let got = images_of(scan).mean;
        assert!(near(got, want), "{scan:?}: {got:?}");
    }
}
