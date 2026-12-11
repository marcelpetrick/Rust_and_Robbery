// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::collision::Aabb;
use crate::level::blueprint::ZoneSpec;
use rr_core::ai::{AwarenessState, Guard, GuardId};
use rr_core::stealth::Surface;

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-5, "{a} vs {b}");
}

fn impacts(app: &mut App) -> Vec<Impact> {
    app.world_mut()
        .resource_mut::<Messages<Impact>>()
        .drain()
        .collect()
}

fn noises(app: &mut App) -> Vec<NoiseEvent> {
    app.world_mut()
        .resource_mut::<Messages<Noise>>()
        .drain()
        .map(|n| n.0)
        .collect()
}

fn falls_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).add_plugins(FallsPlugin);
    app
}

fn guard_at(app: &mut App, pos: Vec3) -> Entity {
    let brain = Guard::new(GuardId(1), bridge::v3(pos), vec![bridge::v3(pos)], 3);
    app.world_mut()
        .spawn((GuardBrain(brain), Transform::from_translation(pos)))
        .id()
}

fn knock_down(app: &mut App, e: Entity) {
    app.world_mut().get_mut::<GuardBrain>(e).unwrap().0.state = AwarenessState::Unconscious;
}

#[test]
fn a_body_is_heavy_and_its_noise_follows_the_floor() {
    let i = Impact::body(Vec3::X, 4.0, SurfaceKind::Wood);
    assert_eq!(i.kind, ImpactKind::Body);
    close(i.mass_kg, BODY_MASS_KG);
    close(i.speed, 4.0);
    assert_eq!(i.surface, SurfaceKind::Wood);
    close(
        i.loudness(),
        impact_loudness(BODY_MASS_KG, 4.0, Surface::Wood),
    );
    let n = impact_noise(&i);
    assert_eq!(n.kind, NoiseKind::BodyDrop);
    assert_eq!(n.pos, bridge::v3(Vec3::X));
    close(n.loudness, i.loudness());
    let rug = Impact {
        surface: SurfaceKind::Carpet,
        ..i
    };
    assert!(rug.loudness() < i.loudness() / 2.0);
    for kind in [ImpactKind::Item, ImpactKind::Meat] {
        let thing = Impact {
            kind,
            mass_kg: 0.5,
            ..i
        };
        let n = impact_noise(&thing);
        assert_eq!(n.kind, NoiseKind::Thrown);
        close(n.loudness, impact_loudness(0.5, 4.0, Surface::Wood));
    }
}

#[test]
fn every_impact_becomes_noise() {
    let mut app = falls_app();
    let item = Impact {
        position: Vec3::new(1.0, 0.0, 2.0),
        kind: ImpactKind::Item,
        mass_kg: 0.3,
        speed: 5.0,
        surface: SurfaceKind::Stone,
    };
    app.world_mut().write_message(item);
    app.update();
    let heard = noises(&mut app);
    assert_eq!(heard, vec![impact_noise(&item)]);
}

#[test]
fn a_guard_going_down_falls_with_a_thud_once() {
    let mut app = falls_app();
    let at = Vec3::new(2.0, 0.0, -1.0);
    let g = guard_at(&mut app, at);
    app.update();
    assert_eq!(impacts(&mut app).len(), 0);
    knock_down(&mut app, g);
    app.update();
    let fell = impacts(&mut app);
    assert_eq!(
        fell,
        vec![Impact::body(at, COLLAPSE_SPEED, SurfaceKind::Earth)]
    );
    let heard = noises(&mut app);
    assert_eq!(heard, vec![impact_noise(&fell[0])]);
    // Lying there makes no more noise.
    app.update();
    assert_eq!(impacts(&mut app).len(), 0);
    assert_eq!(app.world().resource::<DownGuards>().0.get(&g), Some(&true));
}

#[test]
fn guards_found_lying_down_and_gone_guards_make_no_sound() {
    let mut app = falls_app();
    let g = guard_at(&mut app, Vec3::ZERO);
    knock_down(&mut app, g);
    app.update();
    assert_eq!(impacts(&mut app).len(), 0);
    app.world_mut().despawn(g);
    app.update();
    assert_eq!(app.world().resource::<DownGuards>().0.len(), 0);
}

#[test]
fn a_collapse_sounds_like_the_floor_it_hits() {
    let mut app = falls_app();
    app.insert_resource(StaticWorld {
        zones: vec![ZoneSpec {
            surface: SurfaceKind::Wood,
            bounds: Aabb::from_center(Vec3::ZERO, Vec3::new(5.0, 1.0, 5.0)),
        }],
        ..default()
    });
    let g = guard_at(&mut app, Vec3::new(1.0, 0.0, 1.0));
    app.update();
    knock_down(&mut app, g);
    app.update();
    let fell = impacts(&mut app);
    assert_eq!(fell.len(), 1);
    assert_eq!(fell[0].surface, SurfaceKind::Wood);
}

#[test]
fn a_dropped_body_reaches_a_guards_ears() {
    use crate::guards::GuardBrain;
    let mut app = crate::testing::game_app();
    let (g, start) = {
        let mut q = app
            .world_mut()
            .query_filtered::<(Entity, &Transform), With<GuardBrain>>();
        let (e, t) = q.iter(app.world()).next().unwrap();
        (e, t.translation)
    };
    // Freeze the patrol, so only the noise matters.
    app.world_mut().get_mut::<GuardBrain>(g).unwrap().0.patrol = vec![bridge::v3(start)];
    let drop_at = start + Vec3::new(-3.0, 0.0, 1.5);
    app.world_mut().write_message(Impact::body(
        drop_at,
        SHOULDER_DROP_SPEED,
        SurfaceKind::Stone,
    ));
    crate::testing::run(&mut app, 3);
    let brain = app.world().get::<GuardBrain>(g).unwrap().0.clone();
    assert_ne!(brain.state, AwarenessState::Routine, "{brain:?}");
    let heard_at = bridge::vec3(brain.last_known.unwrap());
    assert!(heard_at.xz().distance(drop_at.xz()) < 1.6, "{heard_at}");
}
