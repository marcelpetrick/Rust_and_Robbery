// SPDX-License-Identifier: GPL-3.0-or-later
//! Player health: fall damage, damage from guards, eating, and death.
//!
//! Health uses the rules in [`rr_core::health`]. When hit points reach zero
//! the game moves to [`Phase::Dead`] and remembers the cause for the death
//! screen.

use crate::player::{LandedMessage, Phase};
use bevy::prelude::*;
use rr_core::health::{DamageCause, Health, fall_damage};

/// The player's health.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct PlayerHealth(pub Health);

/// Damage dealt to the player.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct DamagePlayer {
    /// Hit points to remove.
    pub amount: f32,
    /// What hurt.
    pub cause: DamageCause,
}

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

/// Health, damage and death.
#[derive(Debug, Default)]
pub struct VitalsPlugin;

impl Plugin for VitalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerHealth>()
            .init_resource::<DeathCause>()
            .add_message::<DamagePlayer>()
            .add_systems(
                FixedUpdate,
                (fall_damage_from_landings, apply_damage)
                    .chain()
                    .after(crate::player::simulate_player),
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
}
