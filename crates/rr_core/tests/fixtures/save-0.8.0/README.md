<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Rust & Robbery 0.8.0 saves

The code of tag `v0.8.0` (commit `5d0e1f681cc16ab705adb864e44a85eee0cb5307c15557e317e8c215cead7bef`) wrote these
files on 2026-12-25. Each file is unchanged from that run. The tests that read them are `rr_core`
`save::tests::published_v0_8_0_quicksaves_round_trip`, `save::tests::published_v0_8_0_quicksaves_keep_what_was_done`,
`campaign::profile::tests::a_published_v0_8_0_profile_loads_unchanged_with_the_high_preset` and `rr_game`
`savegame::tests::published_v0_8_0_saves_load_in_the_game_and_play_goes_on` (WISH-081, plan v0.9.0 C3), and
`savegame::tests::a_v0_8_0_mansion_save_still_sends_bruno_to_his_library_post` (BUG-006).

| File | Level | What it holds | SHA-256 |
|---|---|---|---|
| `quicksave-tutorial.json` | Practice yard | Benedikt's chest emptied, the shed door open, the rampart candle pinched, both straw targets hit, the bow, two loot items, Gerald away from his first post | `8f0c2458d99678713c2590425e25799ddd1f372cc7c5f5bed11fa2f44800c146` |
| `quicksave-mansion.json` | Mansion | The reliquary, the inkwell, the petty cash and the signet ring carried, the strongbox key, the study strongbox open with one item left, the desk candle out, Henrike knocked out, the cat met; Bruno's library post moved into the hall (−2.375, 0, −5.125), as the walk grid of 0.8.0 moved it | `4bc6be6bb2d51a123d8a7c7842c934d417687be254574490eccbe9a8e5de3dee` |
| `quicksave-warehouse.json` | Warehouse | The toll seal, the astrolabe and the harbour tolls carried, the toll chest open with one item left, the office candle out, Pieter knocked out, the dog met | `f1c07ec2a5eb1441b1ac1d18c540fc88296dc50023f03f5447d0557681cc4c09` |
| `profile.json` | Profile | The yard finished, 203 crowns, its best run (53 crowns of loot, 87 s); no graphics preset, because 0.8.0 writes one only after the player chose it | `f6088c1c43c54a86dc897d40ac4c4fb7ca48f47e5d9642e8fff3686788b70efa` |

## How they were made

The steps are those of [the 0.7.0 saves](../save-0.7.0/README.md), with the tag `v0.8.0`:

1. Unpack the tag into an empty folder: `git archive v0.8.0 | tar -x -C <folder>`.
2. Build it: `cargo build --locked -p rr_game`. This run added one thing to the unpacked `Cargo.toml`: a build profile
   `fixture` that inherits `dev` and optimises the dependencies, as `dev` does
   (`[profile.fixture]` with `inherits = "dev"`, `[profile.fixture.package."*"]` with `opt-level = 3` and
   `debug = false`), and it built and ran with `--profile fixture`. The profile keeps the old build apart from a newer
   one in the same target folder; it changes no code.
3. The yard and the profile: run the built game with `--headless --autoplay --save-dir <saves>`. The scripted player
   of 0.8.0 plays the whole yard. It quicksaves once on the way, after the straw targets, and writes the profile when
   the yard is finished. Both files come from that run. It reported
   `mission complete | mission tutorial | time 1:26 | loot 53 coins | reward 203 coins | alarms 0 | quickload ok`.
4. The mansion and the warehouse: copy `make_save_fixtures.rs` from this folder into `crates/rr_game/tests/` of the
   unpacked tag and run `RR_FIXTURE_OUT=<out> cargo test --locked -p rr_game --test make_save_fixtures --
   --test-threads=1`. The file is the harness of the 0.7.0 saves with "0.7.0" changed to "0.8.0" in its first
   comment; the routes and the levels it plays are the same in both tags. Nothing in this repository builds it.
   What each run does is described in [the 0.7.0 README](../save-0.7.0/README.md), step 4.

0.8.0 saves no door of the mansion or the warehouse, so only the yard file can hold an open door.

You can see that a copy is unchanged when `sha256sum *.json` prints the sums in the table above. The sums name these
files only: the routes wait for guards frame by frame, so a new run writes the same kind of state with other bytes.
`.gitattributes` keeps the files with LF line ends on every system, so the sums hold everywhere. The tests load each file
as version 5 and check that it saves and loads back equal.
