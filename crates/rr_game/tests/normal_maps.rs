// SPDX-License-Identifier: GPL-3.0-or-later
//! Normal maps need texture coordinates and tangents: the renderer skips a
//! normal map on a mesh without them. Every mesh drawn with a normal-mapped
//! material, in the tutorial and both missions, must carry both, with the
//! generated and with the photo-scanned textures (WISH-029).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::campaign::MissionId;
use rr_game::guards::model::paint::GuardPaint;
use rr_game::mission_level::SelectedMission;
use rr_game::player::PlayerCamera;
use rr_game::savegame::SaveDir;
use rr_game::textures::{GameMaterials, Mat, TextureSource};
use std::time::Duration;

fn level_app(id: MissionId, source: TextureSource) -> App {
    let dir = std::env::temp_dir().join(format!("rr_normal_maps_{id}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = App::new();
    rr_game::add_headless_engine(&mut app)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir))
        .insert_resource(SelectedMission(id))
        .insert_resource(source)
        .add_plugins(rr_game::GamePlugin);
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    for _ in 0..3 {
        app.update();
    }
    app
}

/// Normal-mapped meshes counted by [`check`].
struct Counts {
    /// Every normal-mapped mesh.
    mapped: usize,
    /// Those drawn with a scan (a UV transform).
    scanned: usize,
    /// Normal-mapped guard meshes.
    guards: usize,
    /// Guard meshes drawn with a scan.
    scanned_guards: usize,
}

/// Counts the normal-mapped meshes, and fails on any without texture
/// coordinates or tangents.
fn check(app: &mut App, label: &str) -> Counts {
    let world = app.world_mut();
    let mut query = world.query::<(
        &Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        Option<&GuardPaint>,
    )>();
    let meshes = world.resource::<Assets<Mesh>>();
    let materials = world.resource::<Assets<StandardMaterial>>();
    // The blade's rust map covers only the blade's part of its mesh, so
    // its material has a UV window whatever the textures (WISH-088).
    let blade = world.resource::<GameMaterials>().get(Mat::Blade);
    let mut counts = Counts {
        mapped: 0,
        scanned: 0,
        guards: 0,
        scanned_guards: 0,
    };
    for (mesh, handle, guard) in query.iter(world) {
        let material = materials.get(&handle.0).expect("material exists");
        if material.normal_map_texture.is_none() {
            continue;
        }
        let mesh = meshes.get(&mesh.0).expect("mesh exists");
        assert!(
            mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_some(),
            "{label}: a normal-mapped mesh has no UVs"
        );
        assert!(
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some(),
            "{label}: a normal-mapped mesh has no tangents"
        );
        let scan = material.uv_transform != bevy::math::Affine2::IDENTITY && handle.0 != blade;
        counts.mapped += 1;
        counts.scanned += usize::from(scan);
        counts.guards += usize::from(guard.is_some());
        counts.scanned_guards += usize::from(guard.is_some() && scan);
    }
    counts
}

#[test]
fn every_normal_mapped_mesh_has_uvs_and_tangents() {
    for id in [
        MissionId::Tutorial,
        MissionId::Mansion,
        MissionId::Warehouse,
    ] {
        let mut app = level_app(id, TextureSource::Generated);
        let c = check(&mut app, &format!("{id} generated"));
        assert!(
            c.mapped > 50,
            "{id}: only {} normal-mapped meshes",
            c.mapped
        );
        assert!(c.guards > 0, "{id}: no normal-mapped guard mesh checked");
        assert_eq!(
            c.scanned, 0,
            "{id}: generated textures need no UV transform"
        );
    }
}

#[test]
fn scanned_textures_reach_the_level_meshes() {
    for id in [
        MissionId::Tutorial,
        MissionId::Mansion,
        MissionId::Warehouse,
    ] {
        let mut app = level_app(id, TextureSource::Scanned);
        let c = check(&mut app, &format!("{id} scanned"));
        assert!(
            c.scanned > 50,
            "{id}: only {} of {} meshes are scanned",
            c.scanned,
            c.mapped
        );
        // Guards wear the leather and quilting scans.
        assert!(
            c.scanned_guards > 0,
            "{id}: none of {} guard meshes is scanned",
            c.guards
        );
    }
}
