// SPDX-License-Identifier: GPL-3.0-or-later
//! Player health: fall damage, damage from guards, eating, and death.
//!
//! Health uses the rules in [`rr_core::health`]. When hit points reach zero
//! the game moves to [`Phase::Dead`] and remembers the cause for the death
//! screen.

pub mod block;

use crate::player::motor::Motion;
use crate::player::{LandedMessage, MoveIntent, Phase, PlayerState};
use bevy::prelude::*;
use rr_core::ai::Block;
use rr_core::health::{DamageCause, Health, IdleRegen, fall_damage};

/// The player's health.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct PlayerHealth(pub Health);

/// The player's block (combat design 7, D20). Saved; raised and lowered
/// by the block's fixed step ([`block::meet_blows`]).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerBlock(pub Block);

/// Damage dealt to the player.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct DamagePlayer {
    /// Hit points to remove.
    pub amount: f32,
    /// What hurt.
    pub cause: DamageCause,
}

/// Progress towards the next hit point regained by standing still
/// (WISH-023). Not saved: the count restarts after a load.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct IdleRecovery(pub IdleRegen);

/// Why the last attempt ended, for the death screen.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct DeathCause(pub Option<DamageCause>);

/// Line shown on the death screen for a cause.
pub fn death_text(cause: Option<DamageCause>) -> String {
    let reason = cause.map_or("You have died.", DamageCause::death_message);
    format!("{reason}\nBenedikt sighs audibly.")
}

/// Turns hard landings into fall damage.
pub fn fall_damage_from_landings(
    mut landings: MessageReader<LandedMessage>,
    mut out: MessageWriter<DamagePlayer>,
) {
    for landed in landings.read() {
        let amount = fall_damage(landed.impact_speed);
        if amount > 0.0 {
            out.write(DamagePlayer {
                amount,
                cause: DamageCause::Fall,
            });
        }
    }
}

/// Applies damage while playing; moves to the death screen at zero.
pub fn apply_damage(
    mut hits: MessageReader<DamagePlayer>,
    mut health: ResMut<PlayerHealth>,
    mut phase: ResMut<Phase>,
    mut death: ResMut<DeathCause>,
) {
    for hit in hits.read() {
        if !phase.is_playing() {
            continue;
        }
        health.0.damage(hit.amount, hit.cause);
        if health.0.is_dead() {
            *phase = Phase::Dead;
            death.0 = Some(hit.cause);
        }
    }
}

/// Regains health while the player stands or crouches still (WISH-023).
///
/// Idle means no movement input and an idle body: not walking, sliding,
/// climbing, mantling or in the air. Damage this step and any phase but
/// [`Phase::Playing`] reset the count. Runs on the fixed clock, which stops
/// while the world is paused or a menu is up.
pub fn regenerate_while_idle(
    time: Res<Time>,
    phase: Res<Phase>,
    intent: Res<MoveIntent>,
    state: Res<PlayerState>,
    mut hits: MessageReader<DamagePlayer>,
    mut health: ResMut<PlayerHealth>,
    mut recovery: ResMut<IdleRecovery>,
) {
    let hurt = hits.read().count() > 0;
    let idle = phase.is_playing() && intent.axis == Vec2::ZERO && state.motion() == Motion::Idle;
    recovery
        .0
        .tick(&mut health.0, time.delta_secs(), idle, hurt);
}

/// Health, damage and death.
#[derive(Debug, Default)]
pub struct VitalsPlugin;

impl Plugin for VitalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerHealth>()
            .init_resource::<PlayerBlock>()
            .init_resource::<DeathCause>()
            .init_resource::<IdleRecovery>()
            .add_message::<DamagePlayer>()
            .add_message::<block::GuardBlow>()
            .add_message::<crate::guards::GuardEvent>()
            .add_message::<crate::sfx::Sfx>()
            .add_message::<crate::stealth::Noise>()
            .add_message::<crate::interact::Notify>()
            // After the guards' step, whose contacts it meets, and before
            // the damage that passes the block is applied.
            .add_systems(
                FixedUpdate,
                block::meet_blows
                    .after(crate::guards::GuardUpdate)
                    .before(apply_damage),
            )
            .add_systems(
                FixedUpdate,
                (
                    fall_damage_from_landings,
                    apply_damage,
                    regenerate_while_idle,
                )
                    .chain()
                    .after(crate::player::simulate_player)
                    // A guard's blow lands in the step of its contact.
                    .after(crate::guards::GuardUpdate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::blueprint::SurfaceKind;
    use crate::text::tests::assert_font_safe;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .init_resource::<Phase>()
            .init_resource::<MoveIntent>()
            .init_resource::<PlayerState>()
            .add_message::<LandedMessage>()
            .add_plugins(VitalsPlugin);
        app.update();
        app
    }

    fn land(app: &mut App, speed: f32) {
        app.world_mut().write_message(LandedMessage {
            position: Vec3::ZERO,
            impact_speed: speed,
            surface: SurfaceKind::Earth,
        });
        app.update();
        app.update();
    }

    #[test]
    fn soft_landings_do_not_hurt_and_hard_ones_do() {
        let mut app = app();
        land(&mut app, 6.9);
        assert!((app.world().resource::<PlayerHealth>().0.hp - 100.0).abs() < f32::EPSILON);
        land(&mut app, 9.0);
        assert!((app.world().resource::<PlayerHealth>().0.hp - 76.0).abs() < 1e-3);
        assert_eq!(*app.world().resource::<Phase>(), Phase::Playing);
    }

    #[test]
    fn lethal_damage_ends_the_attempt_once() {
        let mut app = app();
        app.world_mut().write_message(DamagePlayer {
            amount: 150.0,
            cause: DamageCause::Blade,
        });
        app.world_mut().write_message(DamagePlayer {
            amount: 5.0,
            cause: DamageCause::Fall,
        });
        app.update();
        assert_eq!(*app.world().resource::<Phase>(), Phase::Dead);
        assert_eq!(
            app.world().resource::<DeathCause>().0,
            Some(DamageCause::Blade)
        );
        assert!(app.world().resource::<PlayerHealth>().0.hp.abs() < f32::EPSILON);
    }

    #[test]
    fn death_text_has_the_sigh() {
        let t = death_text(Some(DamageCause::Fall));
        assert_eq!(t, "Gravity remains undefeated.\nBenedikt sighs audibly.");
        assert_eq!(death_text(None), "You have died.\nBenedikt sighs audibly.");
        for cause in [
            DamageCause::Fall,
            DamageCause::Blade,
            DamageCause::Arrow,
            DamageCause::Blunt,
            DamageCause::Fire,
            DamageCause::Environment,
        ] {
            assert_font_safe(&death_text(Some(cause)));
        }
    }

    fn hp(app: &App) -> f32 {
        app.world().resource::<PlayerHealth>().0.hp
    }

    /// Sets the player's hit points and the idle body's motion.
    fn hurt_to(app: &mut App, hp: f32, motion: Motion) {
        app.world_mut().resource_mut::<PlayerHealth>().0.hp = hp;
        app.world_mut().resource_mut::<PlayerState>().body.motion = motion;
        app.world_mut().insert_resource(IdleRecovery::default());
    }

    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
        }
    }

    #[test]
    fn an_idle_hurt_player_regains_one_point_every_two_seconds() {
        let mut app = app();
        hurt_to(&mut app, 50.0, Motion::Idle);
        run(&mut app, 119);
        assert!((hp(&app) - 50.0).abs() < 1e-4, "{}", hp(&app));
        run(&mut app, 1);
        assert!((hp(&app) - 51.0).abs() < 1e-4, "{}", hp(&app));
        run(&mut app, 480);
        assert!((hp(&app) - 55.0).abs() < 1e-4, "{}", hp(&app));
    }

    #[test]
    fn moving_or_wanting_to_move_gives_nothing() {
        for motion in [
            Motion::Sneaking,
            Motion::Walking,
            Motion::Running,
            Motion::Airborne,
            Motion::Climbing,
            Motion::Mantling,
        ] {
            let mut app = app();
            hurt_to(&mut app, 50.0, motion);
            run(&mut app, 300);
            assert!((hp(&app) - 50.0).abs() < 1e-4, "{motion:?}");
        }
        // Pushing against a wall: the body is idle, the input is not.
        let mut app = app();
        hurt_to(&mut app, 50.0, Motion::Idle);
        app.world_mut().resource_mut::<MoveIntent>().axis = Vec2::Y;
        run(&mut app, 300);
        assert!((hp(&app) - 50.0).abs() < 1e-4);
    }

    #[test]
    fn a_step_restarts_the_count() {
        let mut app = app();
        hurt_to(&mut app, 50.0, Motion::Idle);
        run(&mut app, 100);
        app.world_mut().resource_mut::<PlayerState>().body.motion = Motion::Walking;
        run(&mut app, 1);
        app.world_mut().resource_mut::<PlayerState>().body.motion = Motion::Idle;
        run(&mut app, 100);
        assert!((hp(&app) - 50.0).abs() < 1e-4);
        run(&mut app, 20);
        assert!((hp(&app) - 51.0).abs() < 1e-4);
    }

    #[test]
    fn damage_restarts_the_count() {
        let mut app = app();
        hurt_to(&mut app, 50.0, Motion::Idle);
        run(&mut app, 100);
        app.world_mut().write_message(DamagePlayer {
            amount: 2.0,
            cause: DamageCause::Blunt,
        });
        run(&mut app, 100);
        assert!((hp(&app) - 48.0).abs() < 1e-4, "{}", hp(&app));
        assert_eq!(
            app.world().resource::<PlayerHealth>().0.last_cause,
            Some(DamageCause::Blunt)
        );
        run(&mut app, 30);
        assert!((hp(&app) - 49.0).abs() < 1e-4, "{}", hp(&app));
    }

    #[test]
    fn no_regen_outside_play_or_when_full() {
        let mut full = app();
        let mut app = app();
        hurt_to(&mut app, 50.0, Motion::Idle);
        *app.world_mut().resource_mut::<Phase>() = Phase::Complete;
        run(&mut app, 300);
        assert!((hp(&app) - 50.0).abs() < 1e-4);
        run(&mut full, 300);
        assert!((hp(&full) - 100.0).abs() < 1e-4);
    }
}
