// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the night sky.

use super::*;
use crate::level::LevelPlugin;
use crate::textures::{TexturePlugin, TextureSettings};
use bevy::mesh::VertexAttributeValues;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn headless() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .add_plugins(SkyPlugin);
    app
}

fn moon_translation(app: &mut App) -> Vec3 {
    let world = app.world_mut();
    let mut q = world.query_filtered::<&Transform, With<Moon>>();
    q.single(world).unwrap().translation
}

fn anchor_translation(app: &mut App) -> Vec3 {
    let world = app.world_mut();
    let mut q = world.query_filtered::<&Transform, With<SkyAnchor>>();
    q.single(world).unwrap().translation
}

#[test]
fn star_field_is_seeded_and_deterministic() {
    let a = generate_stars(42, 500);
    let b = generate_stars(42, 500);
    let c = generate_stars(43, 500);
    assert_eq!(a.len(), 500);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(generate_stars(42, 0), Vec::new());
}

#[test]
fn star_field_matches_its_reference_values() {
    let stars = generate_stars(STAR_SEED, STAR_COUNT);
    assert_eq!(stars.len(), STAR_COUNT);
    let first = stars[0];
    let expected = Vec3::new(GOLDEN_DIR[0], GOLDEN_DIR[1], GOLDEN_DIR[2]);
    assert!(
        first.direction.abs_diff_eq(expected, 1e-5),
        "{:?} {} {:?} {}",
        first.direction,
        first.brightness,
        first.color,
        first.group
    );
    assert!(
        close(first.brightness, GOLDEN_BRIGHTNESS),
        "{}",
        first.brightness
    );
    assert!(close(first.color[2], GOLDEN_BLUE), "{:?}", first.color);
    assert!(close(first.color[0], 0.862_854_5), "{:?}", first.color);
    assert_eq!(first.group, GOLDEN_GROUP);
}

// Reference values of the first star of the shipped sky.
const GOLDEN_DIR: [f32; 3] = [0.812_646_7, -0.061_120_75, -0.579_542_6];
const GOLDEN_BRIGHTNESS: f32 = 0.050_078_55;
const GOLDEN_GROUP: u32 = 5;
const GOLDEN_BLUE: f32 = 1.0;

#[test]
fn stars_stay_above_the_horizon_with_sane_values() {
    let stars = generate_stars(STAR_SEED, STAR_COUNT);
    let mut groups = [0usize; TWINKLE_GROUPS as usize];
    for s in &stars {
        assert!(close(s.direction.length(), 1.0));
        assert!(s.direction.y >= HORIZON_CUTOFF);
        assert!((0.05..=2.25).contains(&s.brightness));
        assert!(close(s.size, star_size(s.brightness)));
        assert_eq!(s.color, s.color.map(|c| c.clamp(0.6, 1.0)));
        groups[s.group as usize] += 1;
    }
    // Every group gets a fair share of the stars.
    for count in groups {
        assert!(count > STAR_COUNT / 12, "{count}");
    }
    // Faint stars far outnumber bright ones.
    let bright = stars.iter().filter(|s| s.brightness > 1.0).count();
    let faint = stars.iter().filter(|s| s.brightness < 0.2).count();
    assert!(bright > 10 && bright < STAR_COUNT / 10, "{bright}");
    assert!(faint > STAR_COUNT / 2, "{faint}");
}

#[test]
fn the_milky_band_is_crowded() {
    let stars = generate_stars(STAR_SEED, STAR_COUNT);
    let axis = milky_way_axis();
    // A strip of ±0.15 rad covers about 15% of the sphere; the band share
    // pushes the stars inside it well above that.
    let inside = stars
        .iter()
        .filter(|s| s.direction.dot(axis).abs() < 0.15)
        .count();
    let share = inside as f32 / stars.len() as f32;
    assert!(share > 0.35, "{share}");
}

#[test]
fn brightness_size_and_tint_follow_their_formulas() {
    assert!(close(star_brightness(0.0), 0.05));
    assert!(close(star_brightness(1.0), 2.25));
    assert!(close(star_brightness(0.5), 0.05 + 2.2 / 65536.0));
    assert!(close(star_size(0.0), 2.4));
    assert!(close(star_size(0.5), 3.7));
    assert!(close(star_size(2.0), 5.0));
    assert_eq!(temperature_tint(0.0), [0.72, 0.82, 1.0]);
    assert_eq!(temperature_tint(0.5), [1.0, 1.0, 1.0]);
    assert_eq!(temperature_tint(1.0), [1.0, 0.8, 0.6]);
    let quarter = temperature_tint(0.25);
    assert!(close(quarter[0], 0.86) && close(quarter[1], 0.91) && close(quarter[2], 1.0));
    let three_quarter = temperature_tint(0.75);
    assert!(close(three_quarter[1], 0.9) && close(three_quarter[2], 0.8));
}

#[test]
fn twinkle_is_gentle_and_differs_per_group() {
    assert!(close(twinkle(0.0, 0), 1.0));
    let expected = 1.0 + 0.12 * 2.399_f32.sin() + 0.06 * 1.1_f32.sin();
    assert!(close(twinkle(0.0, 1), expected));
    let at = |t: f32, g: u32| {
        1.0 + 0.12 * (t * (0.7 + 0.23 * g as f32) + g as f32 * 2.399).sin()
            + 0.06 * (t * (2.9 + 0.61 * g as f32) + g as f32 * 1.1).sin()
    };
    assert!(close(twinkle(3.7, 5), at(3.7, 5)));
    for i in 0..2000 {
        let t = i as f32 * 0.071;
        for g in 0..TWINKLE_GROUPS {
            let k = twinkle(t, g);
            assert!((0.82..=1.18).contains(&k), "{k}");
        }
    }
    assert!((twinkle(2.0, 0) - twinkle(2.0, 3)).abs() > 1e-3);
}

#[test]
fn the_low_sky_glows_enough_for_roofs_and_trees_to_stand_out() {
    // Ten degrees above the horizon, all round: the band only adds to it.
    // Each channel's least value sits between its value before WISH-083
    // (red 0.0023, green 0.0029, blue 0.0050) and its value now (0.0048,
    // 0.0058, 0.0092), so the horizon keeps its colour, not only its green.
    let up = 10.0_f32.to_radians();
    let colours: Vec<LinearRgba> = (0..36)
        .map(|i| {
            let around = (i as f32 * 10.0).to_radians();
            sky_color(Vec3::new(
                up.cos() * around.cos(),
                up.sin(),
                up.cos() * around.sin(),
            ))
        })
        .collect();
    let darkest =
        |channel: fn(&LinearRgba) -> f32| colours.iter().map(channel).fold(f32::INFINITY, f32::min);
    let (red, green, blue) = (
        darkest(|c| c.red),
        darkest(|c| c.green),
        darkest(|c| c.blue),
    );
    assert!(red >= 0.0045, "red {red}");
    assert!(green >= 0.0055, "green {green}");
    assert!(blue >= 0.0087, "blue {blue}");
}

#[test]
fn sky_is_darkest_at_the_zenith_and_glows_in_the_band() {
    let zenith = sky_color(Vec3::Y);
    let horizon = sky_color(Vec3::new(1.0, 0.0, 0.3));
    assert!(horizon.blue > zenith.blue * 2.0);
    assert!(horizon.red > zenith.red);
    // Below the horizon the colour is the horizon colour.
    let below = sky_color(Vec3::new(1.0, -0.5, 0.3));
    assert!(close(below.red, horizon.red) && close(below.blue, horizon.blue));
    // A direction in the band (perpendicular to its axis) is brighter than
    // one at the same height far from it.
    let axis = milky_way_axis();
    let in_band = Vec3::Y.reject_from(axis).normalize();
    let height = in_band.y;
    let off_band = Vec3::new(
        axis.x.signum() * (1.0 - height * height).sqrt(),
        height,
        0.0,
    );
    assert!(off_band.dot(axis).abs() > 0.3);
    assert!(sky_color(in_band).green > sky_color(off_band).green);
    // Length of the input does not matter; the zenith value is pinned.
    assert_eq!(sky_color(Vec3::Y * 5.0), zenith);
    assert!(zenith.red < 0.002 && zenith.blue < 0.004 && zenith.blue > 0.002);
    assert!(close(zenith.alpha, 1.0));
}

#[test]
fn moon_sits_opposite_the_light_and_faces_the_viewer() {
    let forward = Vec3::new(0.45, -0.62, 0.64);
    let t = moon_transform(forward);
    let to_moon = -forward.normalize();
    assert!(t.translation.abs_diff_eq(to_moon * MOON_DISTANCE, 1e-3));
    // The disc's front (+Z) looks back at the viewer.
    assert!(t.back().as_vec3().abs_diff_eq(-to_moon, 1e-5));
    // Unnormalised input gives the same placement.
    let same = moon_transform(forward * 3.0);
    assert!(same.translation.abs_diff_eq(t.translation, 1e-3));
}

#[test]
fn star_mesh_has_one_sprite_per_star() {
    let stars = [
        Star {
            direction: Vec3::Y,
            brightness: 0.5,
            color: [1.0, 0.8, 0.6],
            size: 4.0,
            group: 0,
        },
        Star {
            direction: Vec3::X,
            brightness: 2.0,
            color: [0.72, 0.82, 1.0],
            size: 5.0,
            group: 1,
        },
    ];
    let mesh = star_mesh(&stars);
    assert_eq!(mesh.count_vertices(), 8);
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("expected u32 indices");
    };
    assert_eq!(indices, &vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("expected vertex colours");
    };
    assert_eq!(colors[0], [0.5, 0.4, 0.3, 1.0]);
    assert_eq!(colors[7], [1.44, 1.64, 2.0, 1.0]);
    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(VertexAttributeValues::as_float3)
        .unwrap();
    // Corners lie on the sprite plane around the star centre.
    let centre: Vec3 = positions[..4]
        .iter()
        .map(|p| Vec3::from_array(*p))
        .sum::<Vec3>()
        / 4.0;
    assert!(centre.abs_diff_eq(Vec3::Y * STAR_RADIUS, 1e-3));
    let corner = Vec3::from_array(positions[0]);
    assert!(close(corner.y, STAR_RADIUS));
    assert!(close((corner - centre).length(), 2.0 * 2.0_f32.sqrt()));
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!("expected normals");
    };
    assert_eq!(normals[5], [-1.0, 0.0, 0.0]);
    let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
        panic!("expected uvs");
    };
    assert_eq!(&uvs[..4], &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
}

#[test]
fn dome_bakes_the_sky_colour_into_its_vertices() {
    let mesh = dome_mesh();
    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(VertexAttributeValues::as_float3)
        .unwrap()
        .to_vec();
    let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("expected vertex colours");
    };
    assert_eq!(colors.len(), positions.len());
    for (p, c) in positions.iter().zip(colors) {
        assert!((Vec3::from_array(*p).length() - DOME_RADIUS).abs() < 1e-3);
        assert_eq!(*c, sky_color(Vec3::from_array(*p)).to_f32_array());
    }
}

#[test]
fn soft_spot_fades_from_centre_to_edge() {
    let px = soft_spot(16, 9.0);
    assert_eq!(px.len(), 16 * 16 * 4);
    let alpha = |x: usize, y: usize| px[(y * 16 + x) * 4 + 3];
    assert_eq!(&px[..3], &[255, 255, 255]);
    assert_eq!(alpha(0, 0), 0);
    assert_eq!(alpha(0, 8), 0);
    assert!(alpha(8, 8) > 230, "{}", alpha(8, 8));
    assert!(alpha(8, 8) > alpha(10, 8) && alpha(10, 8) > alpha(12, 8));
    // A softer spot keeps more alpha at the same radius.
    let soft = soft_spot(16, 3.0);
    assert!(soft[(8 * 16 + 11) * 4 + 3] > alpha(11, 8));
}

#[test]
fn moon_face_has_limb_darkening_and_maria() {
    let size = 64;
    let px = moon_face(size);
    assert_eq!(px.len(), (size * size * 4) as usize);
    let at = |x: u32, y: u32| &px[((y * size + x) * 4) as usize..((y * size + x) * 4 + 4) as usize];
    assert!(
        px.chunks(4)
            .all(|p| p[3] == 255 && p[2] >= p[0] && p[0] == p[1])
    );
    // Mean brightness of the centre beats the mean near the rim.
    let mean = |pts: &[(u32, u32)]| {
        pts.iter()
            .map(|&(x, y)| f32::from(at(x, y)[2]))
            .sum::<f32>()
            / pts.len() as f32
    };
    let centre = mean(&[(31, 31), (32, 32), (30, 33), (33, 30)]);
    let rim = mean(&[(1, 32), (62, 32), (32, 1), (32, 62)]);
    assert!(centre > rim, "{centre} vs {rim}");
    // The maria make the face uneven.
    let blues: Vec<u8> = px.chunks(4).map(|p| p[2]).collect();
    let (lo, hi) = (blues.iter().min().unwrap(), blues.iter().max().unwrap());
    assert!(hi - lo > 40, "{lo}..{hi}");
}

#[test]
fn plugin_spawns_dome_stars_and_moon() {
    let mut app = headless();
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&SkyAnchor>().iter(world).count(), 1);
    assert_eq!(world.query::<&SkyDome>().iter(world).count(), 1);
    assert_eq!(world.query::<&Moon>().iter(world).count(), 1);
    let mut groups: Vec<u32> = world
        .query::<&StarGroup>()
        .iter(world)
        .map(|g| g.group)
        .collect();
    groups.sort_unstable();
    assert_eq!(groups, (0..TWINKLE_GROUPS).collect::<Vec<_>>());
    // All stars are in the meshes, four corners each.
    let handles: Vec<Handle<Mesh>> = world
        .query_filtered::<&Mesh3d, With<StarGroup>>()
        .iter(world)
        .map(|m| m.0.clone())
        .collect();
    let meshes = world.resource::<Assets<Mesh>>();
    let vertices: usize = handles
        .iter()
        .map(|h| meshes.get(h).unwrap().count_vertices())
        .sum();
    assert_eq!(vertices, STAR_COUNT * 4);
    // Dome, eight star groups, moon and halo: none casts a shadow, all are
    // unlit and ignore the distance fog.
    let sky_meshes: Vec<Handle<StandardMaterial>> = world
        .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<NotShadowCaster>>()
        .iter(world)
        .map(|m| m.0.clone())
        .collect();
    assert_eq!(sky_meshes.len(), 1 + TWINKLE_GROUPS as usize + 2);
    let materials = world.resource::<Assets<StandardMaterial>>();
    for handle in &sky_meshes {
        let m = materials.get(handle).unwrap();
        assert!(m.unlit && !m.fog_enabled);
        assert_eq!(m.cull_mode, None);
    }
    let all = world.query::<&Mesh3d>().iter(world).count();
    assert_eq!(all, sky_meshes.len());
    // The moon is a disc of the right apparent size with a textured face.
    let mut moon =
        world.query_filtered::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>), With<Moon>>();
    let (mesh, material) = moon.single(world).unwrap();
    let (mesh, material) = (mesh.0.clone(), material.0.clone());
    let face = world
        .resource::<Assets<StandardMaterial>>()
        .get(&material)
        .unwrap();
    assert!(face.base_color_texture.is_some());
    assert_eq!(face.base_color, Color::from(MOON_GLOW));
    assert_eq!(face.alpha_mode, AlphaMode::Opaque);
    let disc = world.resource::<Assets<Mesh>>().get(&mesh).unwrap();
    let rim = disc
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(VertexAttributeValues::as_float3)
        .unwrap()
        .iter()
        .map(|p| Vec3::from_array(*p).length())
        .fold(0.0, f32::max);
    assert!(close(rim, MOON_DISTANCE * MOON_ANGULAR_RADIUS));
}

#[test]
fn sky_follows_the_camera() {
    let mut app = headless();
    app.update();
    // No camera yet: the sky stays where it is.
    assert_eq!(anchor_translation(&mut app), Vec3::ZERO);
    app.world_mut()
        .spawn((PlayerCamera, Transform::from_xyz(3.0, 1.6, -4.0)));
    app.update();
    assert_eq!(anchor_translation(&mut app), Vec3::new(3.0, 1.6, -4.0));
    // The moon is a child, so its world position moves with the anchor.
    let world = app.world_mut();
    let mut q = world.query_filtered::<&GlobalTransform, With<Moon>>();
    let global = q.single(world).unwrap().translation();
    let local = moon_translation(&mut app);
    assert!(global.abs_diff_eq(local + Vec3::new(3.0, 1.6, -4.0), 1e-3));
}

#[test]
fn moon_stays_put_without_a_light_and_follows_one() {
    let mut app = headless();
    app.update();
    let initial = moon_transform(moon_direction()).translation;
    assert!(moon_translation(&mut app).abs_diff_eq(initial, 1e-3));
    let light = Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::new(-0.3, -0.8, 0.2), Vec3::Y);
    app.world_mut().spawn((DirectionalLight::default(), light));
    app.update();
    let expected = -light.forward().as_vec3() * MOON_DISTANCE;
    assert!(moon_translation(&mut app).abs_diff_eq(expected, 1e-3));
}

#[test]
fn moon_lines_up_with_the_yard_moonlight() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(TextureSettings { max_size: 8 })
        .add_plugins((TexturePlugin, LevelPlugin, SkyPlugin));
    app.update();
    app.update();
    let world = app.world_mut();
    let mut lights = world.query_filtered::<&GlobalTransform, With<DirectionalLight>>();
    let light_forward = lights.single(world).unwrap().forward().as_vec3();
    let moon = moon_translation(&mut app);
    // The moon is exactly where the light comes from, at sky distance.
    assert!((moon.length() - MOON_DISTANCE).abs() < 1e-3);
    assert!(close(moon.normalize().dot(-light_forward), 1.0));
    assert!(moon.y > 0.0);
}

#[test]
fn star_groups_twinkle_over_time() {
    let mut app = headless();
    app.update();
    std::thread::sleep(std::time::Duration::from_millis(20));
    app.update();
    let t = app.world().resource::<Time>().elapsed_secs();
    assert!(t > 0.0);
    let world = app.world_mut();
    let groups: Vec<(u32, Handle<StandardMaterial>)> = world
        .query::<(&StarGroup, &MeshMaterial3d<StandardMaterial>)>()
        .iter(world)
        .map(|(g, m)| (g.group, m.0.clone()))
        .collect();
    let materials = world.resource::<Assets<StandardMaterial>>();
    for (group, handle) in groups {
        let k = twinkle(t, group);
        let m = materials.get(&handle).unwrap();
        assert_eq!(m.base_color, Color::from(LinearRgba::rgb(k, k, k)));
        assert_eq!(m.alpha_mode, AlphaMode::Add);
        assert!(m.base_color_texture.is_some());
    }
}

#[test]
fn stars_stand_still_while_time_does() {
    #[derive(Resource, Default)]
    struct Modified(usize);
    let mut app = headless();
    app.init_resource::<Modified>().add_systems(
        Last,
        |mut events: MessageReader<AssetEvent<StandardMaterial>>, mut m: ResMut<Modified>| {
            m.0 += events
                .read()
                .filter(|e| matches!(e, AssetEvent::Modified { .. }))
                .count();
        },
    );
    app.update();
    app.update();
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.update();
    app.world_mut().resource_mut::<Modified>().0 = 0;
    for _ in 0..5 {
        app.update();
    }
    // Paused (in a menu): no material is touched, so none is sent to the
    // graphics card again.
    assert_eq!(app.world().resource::<Modified>().0, 0);
}

#[test]
fn twinkle_skips_a_group_without_material() {
    let mut app = headless();
    app.update();
    app.world_mut().spawn((
        StarGroup { group: 3 },
        MeshMaterial3d::<StandardMaterial>(Handle::default()),
    ));
    app.update();
    let world = app.world_mut();
    let count = world.query::<&StarGroup>().iter(world).count();
    assert_eq!(count, TWINKLE_GROUPS as usize + 1);
}

#[test]
fn the_milky_band_is_faint_but_visible() {
    // Walk along the band's great circle above the horizon and compare each
    // point with one 0.6 rad off the band towards its axis.
    let axis = milky_way_axis();
    let (u, v) = axis.any_orthonormal_pair();
    let mut gains = Vec::new();
    let mut brightest = 0.0_f32;
    for step in 0..360 {
        let along = (step as f32).to_radians();
        let on = u * along.cos() + v * along.sin();
        let off = (on * 0.6_f32.cos() + axis * 0.6_f32.sin()).normalize();
        if on.y < 0.3 || off.y < 0.3 {
            continue;
        }
        let (a, b) = (sky_color(on), sky_color(off));
        gains.push(a.green - b.green);
        brightest = brightest.max(a.green.max(a.red).max(a.blue));
    }
    assert!(gains.len() > 60, "{}", gains.len());
    let mean = gains.iter().sum::<f32>() / gains.len() as f32;
    // Clearly above the night sky around it...
    assert!(mean > 0.006, "{mean}");
    assert!(gains.iter().all(|&g| g > 0.0));
    // ...but nowhere near the moon: a faint glow, not a stripe of paint.
    assert!(brightest < 0.03, "{brightest}");
    assert!(brightest < MOON_GLOW.red / 30.0);
}

#[test]
fn the_dome_is_fine_enough_for_the_band() {
    let mesh = dome_mesh();
    let (sectors, stacks) = DOME_DETAIL;
    assert_eq!(
        mesh.count_vertices(),
        ((sectors + 1) * (stacks + 1)) as usize
    );
    // The band is about 0.44 rad wide: at least six rings of vertices fit in it.
    let ring = std::f32::consts::PI / stacks as f32;
    assert!(0.44 / ring >= 6.0, "{ring}");
    // Built the same way twice, the dome is the same.
    assert_eq!(
        dome_mesh()
            .attribute(Mesh::ATTRIBUTE_COLOR)
            .unwrap()
            .get_bytes(),
        mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap().get_bytes()
    );
}

#[test]
fn moon_is_in_view_at_eye_level_over_the_yard_wall() {
    let to_moon = -moon_direction();
    let elevation = to_moon.y.asin();
    // Looking level towards it, the moon and its halo fit in the upper half
    // of the 72 degree view.
    assert!(elevation + MOON_ANGULAR_RADIUS * 7.0 < 36.0_f32.to_radians());
    // From the middle of the yard it clears the 5 m wall 15 m away.
    let wall_top = (5.0_f32 - 1.6).atan2(15.0);
    assert!(elevation - MOON_ANGULAR_RADIUS > wall_top);
}
