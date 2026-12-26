// SPDX-License-Identifier: GPL-3.0-or-later
//! Stealth bridge: the rules' light field and noise, fed from the world.
//!
//! Every fixed tick [`StealthPlugin`] rebuilds an `rr_core` [`LightField`]
//! from the [`GameLight`] entities (plus the moon), keeps solid level boxes as
//! [`AabbOccluders`], and computes how lit and how visible the player is
//! ([`PlayerExposure`]); a burning fire arrow on the string adds the light
//! the player carries ([`CarriedLight`]), and a fire arrow in flight or
//! stuck adds its own light while it burns ([`BurningArrows`]). Bushes and loose hedges ([`FoliageCover`]) hide a player
//! whose feet are inside them. Footsteps and landings become [`Noise`]
//! messages that guards hear, and so does the rustle of every step through
//! foliage. Other systems (doors, arrows, the blackjack) send [`Noise`] too.

use crate::bridge;
use crate::level::{FoliageCover, GameLight, StaticWorld, moon_direction};
use crate::player::{FootstepMessage, LandedMessage, PlayerState, simulate_player};
use bevy::prelude::*;
use rr_core::foliage::{cover_factor, rustle_loudness};
use rr_core::light::{AabbOccluders, LightField, LightId, LightKind, LightSource, Occlusion};
use rr_core::stealth::{
    self, NoiseEvent, NoiseKind, board_creak, exposure_level, footstep_loudness, landing_loudness,
    player_visibility, step_roll, with_carried_light,
};

/// Light present everywhere, even in the darkest corner.
pub const AMBIENT: f32 = 0.03;
/// Brightness of the moonlight on open ground.
pub const MOON_INTENSITY: f32 = 0.22;
/// Id of the moon in the light field (level lights start at 1).
pub const MOON_ID: u32 = 0;
/// The thief's clothes: dark, matte wool.
pub const CLOTHING_CONTRAST: f32 = 0.3;
/// Chest height as a share of eye height; lights and eyes aim here.
pub const CHEST_SHARE: f32 = 0.7;

/// Light the player carries, in the units of the light field: a fire
/// arrow on the string. The equipment side writes it each fixed tick
/// before [`StealthUpdate`], so this module needs no view of the hands.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct CarriedLight(pub f32);

/// Burning fire arrows as lights of the field: where each one is and its
/// light. The arrows write them each fixed tick before [`StealthUpdate`].
/// They are never `GameLight` entities, so no save holds them.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct BurningArrows(pub Vec<(Vec3, GameLight)>);

/// A sound in the world, for guards to hear.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Noise(pub NoiseEvent);

/// The gameplay light field, rebuilt every fixed tick.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct LightFieldRes(pub LightField);

/// Solid level boxes that block light, sight and sound.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Occluders(pub AabbOccluders);

/// How lit and how visible the player is.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayerExposure {
    /// Light at the player's chest, `0..=1`.
    pub illumination: f32,
    /// Visibility to guards, `0..=1` (light, stance, motion and clothing).
    pub visibility: f32,
    /// Coarse level `0..=4` for the light gem.
    pub level: u8,
}

/// The player's chest: where lights shine and guards look.
pub fn chest(state: &PlayerState) -> Vec3 {
    state.position() + Vec3::Y * (state.eye_height * CHEST_SHARE)
}

/// Builds the light field from level lights and the moon.
pub fn light_field<'a>(lights: impl IntoIterator<Item = (Vec3, &'a GameLight)>) -> LightField {
    let mut field = LightField::new(AMBIENT);
    let towards_moon = bridge::v3(-moon_direction());
    field.add(LightSource {
        intensity: MOON_INTENSITY,
        ..LightSource::new(LightId(MOON_ID), LightKind::Moon, towards_moon)
    });
    for (pos, l) in lights {
        field.add(bridge::light_source(
            l.id,
            l.kind,
            pos,
            l.radius,
            l.intensity,
            l.lit,
        ));
    }
    field
}

/// Exposure of a player at `chest` in the given stance and motion, with
/// visibility scaled by the foliage factor `cover` (1 in the open), and
/// the light the player carries (`carried`) added to the light around.
pub fn exposure_at(
    field: &LightField,
    occ: &dyn Occlusion,
    chest: Vec3,
    stance: stealth::Stance,
    motion: stealth::MotionState,
    cover: f32,
    carried: f32,
) -> PlayerExposure {
    let illumination = with_carried_light(field.illumination_dyn(bridge::v3(chest), occ), carried);
    let visibility = player_visibility(illumination, stance, motion, CLOTHING_CONTRAST) * cover;
    PlayerExposure {
        illumination,
        visibility,
        level: exposure_level(visibility),
    }
}

/// The noise of one footstep.
pub fn footstep_noise(step: &FootstepMessage, stance: stealth::Stance) -> NoiseEvent {
    let surface = bridge::surface(step.surface);
    NoiseEvent {
        pos: bridge::v3(step.position),
        loudness: footstep_loudness(surface, bridge::motion_state(step.motion), stance),
        kind: NoiseKind::Footstep(surface),
    }
}

/// The creak of a floorboard under a step, if this board creaks. The roll
/// comes from the step's position, so the sound and the noise always agree.
pub fn creak_noise(step: &FootstepMessage, stance: stealth::Stance) -> Option<NoiseEvent> {
    let pos = bridge::v3(step.position);
    let surface = bridge::surface(step.surface);
    let motion = bridge::motion_state(step.motion);
    board_creak(surface, motion, stance, step_roll(pos)).map(|loudness| NoiseEvent {
        pos,
        loudness,
        kind: NoiseKind::Creak,
    })
}

/// The rustle of a step through foliage, or `None` when the step is
/// outside every cover or the feet are still.
pub fn rustle_noise<'a>(
    step: &FootstepMessage,
    covers: impl IntoIterator<Item = &'a FoliageCover>,
) -> Option<NoiseEvent> {
    let pos = bridge::v3(step.position);
    if !covers.into_iter().any(|c| c.0.contains(pos)) {
        return None;
    }
    rustle_loudness(bridge::motion_state(step.motion)).map(|loudness| NoiseEvent {
        pos,
        loudness,
        kind: NoiseKind::Rustle,
    })
}

/// The noise of a landing.
pub fn landing_noise(landing: &LandedMessage) -> NoiseEvent {
    let surface = bridge::surface(landing.surface);
    NoiseEvent {
        pos: bridge::v3(landing.position),
        loudness: landing_loudness(surface, landing.impact_speed),
        kind: NoiseKind::Landing(surface),
    }
}

/// Keeps the occluders in step with the level collision.
pub fn sync_occluders(world: Res<StaticWorld>, mut occ: ResMut<Occluders>) {
    if world.is_changed() {
        occ.0 = bridge::occluders(&world.collision.boxes);
    }
}

/// Rebuilds the light field from the light entities and burning arrows.
pub fn rebuild_light_field(
    lights: Query<(&Transform, &GameLight)>,
    burning: Res<BurningArrows>,
    mut field: ResMut<LightFieldRes>,
) {
    field.0 = light_field(
        lights
            .iter()
            .map(|(t, l)| (t.translation, l))
            .chain(burning.0.iter().map(|(p, l)| (*p, l))),
    );
}

/// Computes the player's exposure, hidden by any bush the feet are in.
pub fn update_exposure(
    state: Res<PlayerState>,
    field: Res<LightFieldRes>,
    occ: Res<Occluders>,
    covers: Query<&FoliageCover>,
    carried: Res<CarriedLight>,
    mut exposure: ResMut<PlayerExposure>,
) {
    let stance = bridge::stance(state.stance());
    let feet = bridge::v3(state.position());
    let cover = cover_factor(covers.iter().map(|c| &c.0), feet, stance);
    *exposure = exposure_at(
        &field.0,
        &occ.0,
        chest(&state),
        stance,
        bridge::motion_state(state.motion()),
        cover,
        carried.0,
    );
}

/// Turns footsteps, landings and rustling leaves into noise.
pub fn emit_movement_noise(
    state: Res<PlayerState>,
    covers: Query<&FoliageCover>,
    mut steps: MessageReader<FootstepMessage>,
    mut landings: MessageReader<LandedMessage>,
    mut noise: MessageWriter<Noise>,
) {
    let stance = bridge::stance(state.stance());
    for step in steps.read() {
        noise.write(Noise(footstep_noise(step, stance)));
        if let Some(creak) = creak_noise(step, stance) {
            noise.write(Noise(creak));
        }
        if let Some(rustle) = rustle_noise(step, covers.iter()) {
            noise.write(Noise(rustle));
        }
    }
    for landing in landings.read() {
        noise.write(Noise(landing_noise(landing)));
    }
}

/// System set of the stealth bridge in `FixedUpdate`; guards run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StealthUpdate;

/// Feeds the stealth rules from the world.
#[derive(Debug, Default)]
pub struct StealthPlugin;

impl Plugin for StealthPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightFieldRes>()
            .init_resource::<Occluders>()
            .init_resource::<PlayerExposure>()
            .init_resource::<CarriedLight>()
            .init_resource::<BurningArrows>()
            .add_message::<Noise>()
            .add_systems(
                FixedUpdate,
                (
                    sync_occluders,
                    rebuild_light_field,
                    update_exposure,
                    emit_movement_noise,
                )
                    .chain()
                    .in_set(StealthUpdate)
                    .after(simulate_player)
                    .after(crate::level::sync_static_world),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::blueprint::{LightKind as LevelLight, SurfaceKind};
    use crate::player::motor::Motion;
    use rr_core::foliage::{BushSize, Plant};
    use rr_core::light::NoOcclusion;
    use rr_core::stealth::{MotionState, Stance, Surface};

    fn candle(id: u32, lit: bool) -> GameLight {
        GameLight {
            id,
            kind: LevelLight::Candle,
            radius: 3.0,
            intensity: 0.35,
            lit,
        }
    }

    #[test]
    fn the_field_holds_the_moon_and_every_light() {
        let a = candle(1, true);
        let b = candle(2, false);
        let f = light_field([(Vec3::ZERO, &a), (Vec3::X, &b)]);
        assert_eq!(f.sources.len(), 3);
        assert!((f.ambient - AMBIENT).abs() < f32::EPSILON);
        let moon = f.get(LightId(MOON_ID)).unwrap();
        assert_eq!(moon.kind, LightKind::Moon);
        assert!((moon.intensity - MOON_INTENSITY).abs() < f32::EPSILON);
        // The moon hangs low but well above the horizon (22 degrees).
        assert!(moon.pos.y > 0.35, "the moon is up: {:?}", moon.pos);
        assert!(f.get(LightId(1)).unwrap().lit);
        assert!(!f.get(LightId(2)).unwrap().lit);
    }

    #[test]
    fn exposure_follows_light_stance_and_motion() {
        let a = candle(1, true);
        let mut f = light_field([(Vec3::new(0.0, 1.0, 0.0), &a)]);
        // Hide the moon to test the candle alone.
        f.set_lit(LightId(MOON_ID), false);
        let at = Vec3::new(0.0, 1.0, 0.0);
        let lit = exposure_at(
            &f,
            &NoOcclusion,
            at,
            Stance::Standing,
            MotionState::Walking,
            1.0,
            0.0,
        );
        assert!((lit.illumination - (AMBIENT + 0.35)).abs() < 1e-5);
        let fire = rr_core::stealth::FIRE_ARROW_LIGHT;
        let burning = exposure_at(
            &f,
            &NoOcclusion,
            at,
            Stance::Standing,
            MotionState::Walking,
            1.0,
            fire,
        );
        assert!((burning.illumination - (AMBIENT + 0.35 + fire)).abs() < 1e-5);
        assert!(burning.visibility > lit.visibility);
        let contrast = 0.7 + 0.6 * CLOTHING_CONTRAST;
        assert!((lit.visibility - lit.illumination * contrast).abs() < 1e-5);
        assert_eq!(lit.level, exposure_level(lit.visibility));
        let low = exposure_at(
            &f,
            &NoOcclusion,
            at,
            Stance::Crouched,
            MotionState::Still,
            1.0,
            0.0,
        );
        assert!(low.visibility < lit.visibility * 0.5);
        f.extinguish(LightId(1));
        let dark = exposure_at(
            &f,
            &NoOcclusion,
            at,
            Stance::Standing,
            MotionState::Walking,
            1.0,
            0.0,
        );
        assert!((dark.illumination - AMBIENT).abs() < 1e-5);
        assert_eq!(dark.level, 0);
    }

    #[test]
    fn foliage_scales_visibility_and_the_light_gem() {
        let a = candle(1, true);
        let mut f = light_field([(Vec3::new(0.0, 1.0, 0.0), &a)]);
        f.set_lit(LightId(MOON_ID), false);
        let at = Vec3::new(0.0, 1.0, 0.0);
        let walk = (Stance::Standing, MotionState::Walking);
        let open = exposure_at(&f, &NoOcclusion, at, walk.0, walk.1, 1.0, 0.0);
        let hidden = exposure_at(&f, &NoOcclusion, at, walk.0, walk.1, 0.6, 0.0);
        assert!((hidden.visibility - open.visibility * 0.6).abs() < 1e-6);
        assert!((hidden.illumination - open.illumination).abs() < f32::EPSILON);
        assert_eq!(hidden.level, exposure_level(hidden.visibility));
        let deep = exposure_at(&f, &NoOcclusion, at, walk.0, walk.1, 0.25, 0.0);
        assert!((deep.visibility - open.visibility * 0.25).abs() < 1e-6);
        assert_eq!((open.level, hidden.level, deep.level), (1, 1, 0));
    }

    fn bush() -> FoliageCover {
        FoliageCover(Plant::bush(BushSize::Large, 0.0, 0.0, 0.0).cover().unwrap())
    }

    fn step_at(x: f32, motion: Motion) -> FootstepMessage {
        FootstepMessage {
            position: Vec3::new(x, 0.0, 0.0),
            surface: SurfaceKind::Earth,
            motion,
        }
    }

    #[test]
    fn steps_inside_a_bush_rustle() {
        let covers = [bush()];
        let inside = rustle_noise(&step_at(0.5, Motion::Walking), &covers).unwrap();
        assert_eq!(inside.kind, NoiseKind::Rustle);
        assert_eq!(inside.pos, rr_core::math::V3::new(0.5, 0.0, 0.0));
        assert!((inside.loudness - 0.375).abs() < 1e-6);
        let running = rustle_noise(&step_at(0.5, Motion::Running), &covers).unwrap();
        assert!((running.loudness - 0.375 * 1.8).abs() < 1e-6);
        let sneaking = rustle_noise(&step_at(0.5, Motion::Sneaking), &covers).unwrap();
        assert!((sneaking.loudness - 0.375).abs() < 1e-6);
        assert_eq!(rustle_noise(&step_at(0.5, Motion::Idle), &covers), None);
        assert_eq!(rustle_noise(&step_at(1.5, Motion::Walking), &covers), None);
        assert_eq!(rustle_noise(&step_at(0.5, Motion::Walking), &[]), None);
    }

    #[test]
    fn crouching_in_a_bush_hides_the_player_and_moving_rustles() {
        let mut app = App::new();
        let mut state = PlayerState::default();
        state.body.stance = crate::player::motor::Stance::Crouching;
        state.eye_height = 1.0;
        app.add_plugins(MinimalPlugins)
            .insert_resource(state)
            .init_resource::<LightFieldRes>()
            .init_resource::<Occluders>()
            .init_resource::<PlayerExposure>()
            .init_resource::<CarriedLight>()
            .add_message::<FootstepMessage>()
            .add_message::<LandedMessage>()
            .add_message::<Noise>()
            .add_systems(Update, (update_exposure, emit_movement_noise));
        app.world_mut().resource_mut::<LightFieldRes>().0 = LightField::new(0.5);
        app.update();
        let open = *app.world().resource::<PlayerExposure>();
        let leaves = app.world_mut().spawn(bush()).id();
        app.world_mut()
            .write_message(step_at(0.0, Motion::Sneaking));
        app.update();
        let hidden = *app.world().resource::<PlayerExposure>();
        assert!(open.visibility > 0.0);
        assert!((hidden.visibility - open.visibility * 0.25).abs() < 1e-6);
        let kinds: Vec<NoiseKind> = app
            .world_mut()
            .resource_mut::<Messages<Noise>>()
            .drain()
            .map(|n| n.0.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![NoiseKind::Footstep(Surface::Earth), NoiseKind::Rustle]
        );
        app.world_mut().despawn(leaves);
        app.update();
        let again = *app.world().resource::<PlayerExposure>();
        assert!((again.visibility - open.visibility).abs() < 1e-6);
    }

    #[test]
    fn chest_is_below_the_eyes() {
        let mut s = PlayerState::default();
        s.body.position = Vec3::new(1.0, 2.0, 3.0);
        s.eye_height = 1.6;
        assert!(chest(&s).abs_diff_eq(Vec3::new(1.0, 2.0 + 1.6 * CHEST_SHARE, 3.0), 1e-6));
    }

    #[test]
    fn footsteps_and_landings_become_noise() {
        let step = FootstepMessage {
            position: Vec3::new(1.0, 0.0, 2.0),
            surface: SurfaceKind::Cobble,
            motion: Motion::Running,
        };
        let n = footstep_noise(&step, Stance::Standing);
        assert_eq!(n.kind, NoiseKind::Footstep(Surface::Stone));
        assert!((n.loudness - 0.6 * 1.8).abs() < 1e-5);
        assert_eq!(n.pos, bridge::v3(step.position));
        let sneaking = FootstepMessage {
            motion: Motion::Sneaking,
            surface: SurfaceKind::Straw,
            ..step
        };
        let quiet = footstep_noise(&sneaking, Stance::Crouched);
        assert_eq!(quiet.kind, NoiseKind::Footstep(Surface::Straw));
        assert!((quiet.loudness - 0.3 * 0.5).abs() < 1e-5);
        let landing = LandedMessage {
            position: Vec3::ZERO,
            impact_speed: 4.0,
            surface: SurfaceKind::Wood,
        };
        let thump = landing_noise(&landing);
        assert_eq!(thump.kind, NoiseKind::Landing(Surface::Wood));
        assert!((thump.loudness - landing_loudness(Surface::Wood, 4.0)).abs() < 1e-6);
    }

    /// A wooden step at `x` whose roll is below (creaks) or above the chance.
    fn wood_step(creaks: bool) -> FootstepMessage {
        let x = (0..10_000)
            .map(|i| i as f32 * 0.05)
            .find(|x| {
                let roll = step_roll(bridge::v3(Vec3::new(*x, 0.0, 0.0)));
                (roll < stealth::BOARD_CREAK_CHANCE) == creaks
            })
            .unwrap();
        FootstepMessage {
            position: Vec3::new(x, 0.0, 0.0),
            surface: SurfaceKind::Wood,
            motion: Motion::Walking,
        }
    }

    #[test]
    fn some_boards_creak_and_the_creak_is_extra_noise() {
        let creaky = wood_step(true);
        let n = creak_noise(&creaky, Stance::Standing).unwrap();
        assert_eq!(n.kind, NoiseKind::Creak);
        assert_eq!(n.pos, bridge::v3(creaky.position));
        assert!((n.loudness - stealth::BOARD_CREAK_LOUDNESS).abs() < 1e-6);
        assert_eq!(creak_noise(&wood_step(false), Stance::Standing), None);
        let stone = FootstepMessage {
            surface: SurfaceKind::Stone,
            ..creaky
        };
        assert_eq!(creak_noise(&stone, Stance::Standing), None);
    }

    #[test]
    fn a_creaky_step_sends_two_noises_and_a_quiet_one_sends_one() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(PlayerState::default())
            .add_message::<FootstepMessage>()
            .add_message::<LandedMessage>()
            .add_message::<Noise>()
            .add_systems(Update, emit_movement_noise);
        app.world_mut().write_message(wood_step(true));
        app.world_mut().write_message(wood_step(false));
        app.update();
        let kinds: Vec<NoiseKind> = app
            .world_mut()
            .resource_mut::<Messages<Noise>>()
            .drain()
            .map(|n| n.0.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                NoiseKind::Footstep(Surface::Wood),
                NoiseKind::Creak,
                NoiseKind::Footstep(Surface::Wood),
            ]
        );
    }
    /// The flame flicker moves only the rendered light. The rules see every
    /// light at its steady place, so the player's exposure never depends on
    /// the frame clock.
    #[test]
    fn flame_flicker_never_moves_the_light_the_rules_see() {
        use crate::level::blueprint::practice_yard;
        let mut app = crate::testing::game_app();
        let spec = practice_yard();
        let steady = |id: u32| spec.lights.iter().find(|l| l.id == id).unwrap().position;
        // Stand next to the brazier in the middle of the yard.
        let brazier = spec
            .lights
            .iter()
            .filter(|l| l.kind == LevelLight::Brazier)
            .min_by(|a, b| a.position.length().total_cmp(&b.position.length()))
            .unwrap()
            .position;
        let feet = Vec3::new(brazier.x + 1.2, 0.0, brazier.z);
        crate::testing::place(&mut app, feet, brazier);
        let mut rendered_moved = false;
        for _ in 0..40 {
            app.update();
            let world = app.world_mut();
            let lights: Vec<GameLight> = world.query::<&GameLight>().iter(world).copied().collect();
            assert_eq!(lights.len(), spec.lights.len());
            let expected = light_field(lights.iter().map(|l| (steady(l.id), l)));
            assert_eq!(world.resource::<LightFieldRes>().0, expected);
            let mut covers = world.query::<&FoliageCover>();
            let covers: Vec<_> = covers.iter(world).map(|c| c.0).collect();
            let state = world.resource::<PlayerState>();
            let stance = bridge::stance(state.stance());
            let cover = cover_factor(covers.iter(), bridge::v3(state.position()), stance);
            assert!(
                (cover - 1.0).abs() < f32::EPSILON,
                "the spot by the brazier is open"
            );
            let still = exposure_at(
                &expected,
                &world.resource::<Occluders>().0,
                chest(state),
                stance,
                bridge::motion_state(state.motion()),
                cover,
                0.0,
            );
            assert_eq!(*world.resource::<PlayerExposure>(), still);
            let mut rendered = world.query::<(&PointLight, &GlobalTransform)>();
            for (_, at) in rendered.iter(world) {
                let nearest = spec
                    .lights
                    .iter()
                    .map(|l| l.position.distance(at.translation()))
                    .fold(f32::INFINITY, f32::min);
                rendered_moved |= (1e-4..0.05).contains(&nearest);
            }
        }
        assert!(rendered_moved, "the rendered lights flicker");
        let exposure = *app.world().resource::<PlayerExposure>();
        assert!(exposure.illumination > AMBIENT + 0.1, "{exposure:?}");
    }

    #[test]
    fn a_fire_arrow_on_the_string_lights_the_player_in_the_same_tick() {
        use rr_core::inventory::ArrowKind;
        let mut app = crate::testing::game_app();
        crate::testing::run(&mut app, 3);
        app.world_mut().run_schedule(FixedUpdate);
        let before = app.world().resource::<PlayerExposure>().illumination;
        assert_eq!(*app.world().resource::<CarriedLight>(), CarriedLight(0.0));
        {
            let mut inv = app
                .world_mut()
                .resource_mut::<crate::interact::PlayerInventory>();
            inv.0.bow = true;
            inv.0.add_arrows(ArrowKind::Fire, 1);
            inv.0.select_arrow(ArrowKind::Fire).unwrap();
        }
        // One fixed tick: the carried light is written before the exposure
        // is computed, so the player is lit at once, not a tick later.
        app.world_mut().run_schedule(FixedUpdate);
        let fire = rr_core::stealth::FIRE_ARROW_LIGHT;
        assert_eq!(*app.world().resource::<CarriedLight>(), CarriedLight(fire));
        let lit = app.world().resource::<PlayerExposure>().illumination;
        assert!(
            (lit - (before + fire).min(1.0)).abs() < 1e-5,
            "{before} -> {lit}"
        );
    }

    #[test]
    fn the_occluders_follow_a_door_in_the_tick_it_swings() {
        // Final review: the occluders are copied from the level's boxes after
        // the fixed tick has moved a swinging door's box, so sight and sound
        // in that tick already meet the door where it now blocks.
        let mut app = crate::testing::game_app();
        app.world_mut()
            .query::<&mut crate::interact::Door>()
            .single_mut(app.world_mut())
            .unwrap()
            .open = true;
        for frame in 0..10 {
            app.update();
            let world = &app.world().resource::<StaticWorld>().collision.boxes;
            assert!(
                app.world().resource::<Occluders>().0 == bridge::occluders(world),
                "frame {frame}: the occluders lag the level's boxes"
            );
        }
    }
}
