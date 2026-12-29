<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Rust & Robbery 0.10.0 saves

The release build of tag `v0.10.0` (commit `c44d0be6d32489eeb02c8b128e777e15cc8f7140cca85269450e87764984085d`) wrote these
files on 2026-12-29. Each file is unchanged from that run. The tests that read them are `rr_core`
`save::tests::published_v0_10_0_quicksaves_load_with_no_fight_under_way`,
`campaign::profile::tests::published_v0_10_0_and_v0_11_0_profiles_load_unchanged` and `rr_game`
`savegame::tests::published_v0_10_0_saves_load_in_the_game_and_play_goes_on` (WISH-081).

| File | Level | What it holds | SHA-256 |
|---|---|---|---|
| `quicksave-tutorial.json` | Practice yard | Two shot arrows that stay in the straw targets (WISH-073), the shed door open | `40fff13b55bc10507281bd1923bc6f2715b58d4592b9c24085c44b2e2e0478fd` |
| `quicksave-mansion.json` | Mansion | Gustav hunts the thief with four wound points from two sword cuts (WISH-072) | `d1dc32a6ee23e5d0573c08f03f3690209deab93eadcc7716d939671ebdf14987` |
| `profile.json` | Profile | The yard finished, 203 crowns, its best run | `f6088c1c43c54a86dc897d40ac4c4fb7ca48f47e5d9642e8fff3686788b70efa` |

## How they were made

1. Build the tag: `cargo build --release --locked -p rr_game` in a clean checkout of `v0.10.0`.
2. The yard and the profile: `rust_and_robbery --headless --autoplay --save-dir <saves>`. The scripted player quicksaves
   once on the way and writes the profile when the yard is finished.
3. The mansion: `rust_and_robbery --headless --save-dir <saves> --mission mansion --equip sword --spawn
   -0.45,0,15.5,180,2 --script <file> --frames 300`, where the file holds the steps of the tag's
   `docs/media/scripts/play-duel.txt` up to frame 210, then `245 release back` and `250 press quicksave`.

You can see that a copy is unchanged when `sha256sum *.json` prints the sums in the table above. `.gitattributes` keeps
the files with LF line ends on every system, so the sums hold everywhere.
