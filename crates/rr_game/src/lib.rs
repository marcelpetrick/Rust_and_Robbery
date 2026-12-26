// SPDX-License-Identifier: GPL-3.0-or-later
//! Rust & Robbery: the Bevy application.
//!
//! The binary in `main.rs` only parses the command line and calls
//! [`bootstrap::build_app`]. Gameplay lives in engine plugins that also run
//! headless, so tests build them on top of `MinimalPlugins`.

// `println!` and `eprintln!` panic when the reader of the output is gone:
// write lines with `cli::stdout_line` and `cli::stderr_line` (WISH-081).
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]

pub mod about;
pub mod animals;
pub mod arrows;
pub mod audio;
pub mod autoplay;
pub mod bootstrap;
pub mod bridge;
pub mod chests;
pub mod cli;
pub mod collision;
pub mod debug_overlay;
pub mod equipment;
pub mod falls;
pub mod flinch;
pub mod flow;
pub mod graphics;
pub mod guards;
pub mod hud;
pub mod input;
pub mod interact;
pub mod journal;
pub mod level;
pub mod link_doors;
pub mod map;
pub mod menu;
pub mod mission_level;
pub mod mist;
pub mod models;
pub mod nav;
pub mod player;
pub mod savegame;
pub mod screens;
pub mod script;
pub mod sfx;
pub mod sky;
pub mod stealth;
pub mod text;
pub mod textures;
pub mod tutorial;
pub mod version;
pub mod viewmodel;
pub mod vitals;

#[cfg(test)]
pub(crate) mod testing;

use bevy::prelude::*;

/// All gameplay plugins: input, textures, the level (tutorial yard or
/// mission), the sky, the mist, the player, the HUD and the graphics
/// presets.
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
            models::ModelsPlugin,
            mission_level::MissionLevelPlugin,
            player::PlayerPlugin,
            vitals::VitalsPlugin,
            stealth::StealthPlugin,
            guards::GuardsPlugin,
            falls::FallsPlugin,
        ))
        .add_plugins(animals::AnimalsPlugin)
        .add_plugins((
            interact::InteractPlugin,
            chests::ChestPlugin,
            link_doors::LinkDoorsPlugin,
            equipment::EquipmentPlugin,
            flinch::FlinchPlugin,
            arrows::ArrowsPlugin,
            viewmodel::ViewModelPlugin,
            tutorial::TutorialPlugin,
            journal::JournalPlugin,
            map::MapPlugin,
            screens::ScreensPlugin,
            savegame::SavePlugin,
            audio::AudioPlugin,
            debug_overlay::DebugOverlayPlugin,
            hud::HudPlugin,
        ))
        .add_plugins((flow::FlowPlugin, menu::MenuPlugin, graphics::GraphicsPlugin));
    }
}

/// Engine plugins for a run without window, renderer or audio device:
/// enough for every gameplay plugin. Textures are kept tiny because nobody
/// sees them: the generated ones are painted at 8 px, and when scans are on,
/// the photo-scanned ones are still decoded in full but then shrunk to 16 px
/// (8 px roughness).
pub fn add_headless_engine(app: &mut App) -> &mut App {
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(textures::TextureSettings { max_size: 8 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{PlayerCamera, PlayerState};
    use crate::textures::TextureSettings;

    #[test]
    fn game_plugin_runs_headless() {
        let mut app = App::new();
        add_headless_engine(&mut app).add_plugins(GamePlugin);
        assert_eq!(app.world().resource::<TextureSettings>().max_size, 8);
        assert_eq!(
            *app.world().resource::<graphics::GraphicsQuality>(),
            graphics::GraphicsQuality::High
        );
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
