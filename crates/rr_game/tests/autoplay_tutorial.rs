// SPDX-License-Identifier: GPL-3.0-or-later
//! End to end in a headless app: the scripted player completes the tutorial
//! with the real gameplay plugins.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use rr_core::chest::ChestState;
use rr_game::autoplay::{Autoplay, AutoplayPlugin, FRAME_LIMIT, Outcome};
use rr_game::chests::TreasureChest;
use rr_game::player::{Phase, PlayerCamera};
use rr_game::savegame::SaveDir;
use rr_game::textures::TextureSettings;
use std::time::Duration;

#[test]
fn autoplay_completes_the_tutorial_headless() {
    let dir = std::env::temp_dir().join(format!("rr_autoplay_{}", std::process::id()));
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(TextureSettings { max_size: 8 })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(SaveDir(dir.clone()))
        .add_plugins((rr_game::GamePlugin, AutoplayPlugin));
    app.world_mut().spawn((PlayerCamera, Transform::default()));
    let mut frames = 0;
    while app.world().resource::<Autoplay>().outcome.is_none() && frames < FRAME_LIMIT + 10 {
        app.update();
        frames += 1;
    }
    let bot = app.world().resource::<Autoplay>();
    let line = bot.line.clone().unwrap_or_default();
    assert_eq!(bot.outcome, Some(Outcome::Complete), "{line}");
    assert!(bot.reloaded, "{line}");
    assert!(line.starts_with("autoplay: mission complete"), "{line}");
    assert_eq!(*app.world().resource::<Phase>(), Phase::Complete);
    // On the way the bot eased Benedikt's chest open and emptied it.
    let chest = app
        .world_mut()
        .query::<&TreasureChest>()
        .single(app.world())
        .unwrap()
        .chest
        .clone();
    assert_eq!(chest.state, ChestState::Open);
    assert!(chest.contents.is_empty(), "{:?}", chest.contents);
    let _ = std::fs::remove_dir_all(dir);
}
