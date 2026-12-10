// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust & Robbery: the Bevy application.
//!
//! The binary in `main.rs` only parses the command line and calls
//! [`bootstrap::build_app`]. Gameplay lives in engine plugins that also run
//! headless, so tests build them on top of `MinimalPlugins`.

pub mod bootstrap;
pub mod cli;
pub mod collision;
pub mod hud;
pub mod input;
pub mod level;
pub mod mist;
pub mod player;
pub mod sky;
pub mod textures;

use bevy::prelude::*;

/// All gameplay plugins: input, textures, the level, the sky, the mist, the
/// player and the HUD.
#[derive(Debug, Default)]
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            input::InputActionsPlugin,
            textures::TexturePlugin,
            level::LevelPlugin,
            sky::SkyPlugin,
            mist::MistPlugin,
            player::PlayerPlugin,
            hud::HudPlugin,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{PlayerCamera, PlayerState};
    use crate::textures::TextureSettings;

    #[test]
    fn game_plugin_runs_headless() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(TextureSettings { max_size: 8 })
            .add_plugins(GamePlugin);
        app.world_mut().spawn((PlayerCamera, Transform::default()));
        app.update();
        app.update();
        let layout = app
            .world()
            .resource::<level::blueprint::LevelLayout>()
            .clone();
        let state = app.world().resource::<PlayerState>();
        assert!(state.position().distance(layout.spawn) < 0.05);
        assert!(
            app.world()
                .resource::<hud::Subtitles>()
                .current_text()
                .is_some()
        );
    }
}
