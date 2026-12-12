// SPDX-License-Identifier: GPL-3.0-or-later
//! The game chooses its textures from the command line (WISH-029): the
//! photo-scanned ones by default, the generated ones with
//! `--generated-textures`.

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
        let _ = std::fs::remove_dir_all(dir);
    }
}
