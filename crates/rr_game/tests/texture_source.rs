// SPDX-License-Identifier: GPL-3.0-or-later
//! The game chooses its textures from the command line (WISH-029): the
//! photo-scanned ones by default, the generated ones with
//! `--generated-textures`. A headless run keeps every picture tiny, the
//! scans too, because nobody sees them.

use bevy::prelude::*;
use rr_game::bootstrap::build_app;
use rr_game::cli::LaunchOptions;
use rr_game::textures::{GameMaterials, Scan, TextureSource};

#[test]
fn the_game_wears_the_scans_unless_the_flag_asks_for_generated_textures() {
    for (generated, source, scans) in [
        (false, TextureSource::Scanned, Scan::ALL.len()),
        (true, TextureSource::Generated, 0),
    ] {
        let dir = std::env::temp_dir().join(format!(
            "rr_texture_source_{generated}_{}",
            std::process::id()
        ));
        let mut app = build_app(LaunchOptions {
            headless: true,
            generated_textures: generated,
            save_dir: Some(dir.clone()),
            ..LaunchOptions::default()
        });
        assert_eq!(
            *app.world().resource::<TextureSource>(),
            source,
            "--generated-textures {generated}"
        );
        app.update();
        let palette = app.world().resource::<GameMaterials>();
        assert_eq!(
            palette.scans.len(),
            scans,
            "--generated-textures {generated}"
        );
        // Headless runs ask for 8 px textures, a 64th of the full 512 px:
        // the 1024 px colour and normal maps shrink to 16 px, the 512 px
        // roughness maps to 8 px.
        let images = app.world().resource::<Assets<Image>>();
        for maps in palette.scans.values() {
            assert_eq!(images.get(&maps.albedo).map(Image::width), Some(16));
            assert_eq!(images.get(&maps.normal).map(Image::width), Some(16));
            assert_eq!(images.get(&maps.orm).map(Image::width), Some(8));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
