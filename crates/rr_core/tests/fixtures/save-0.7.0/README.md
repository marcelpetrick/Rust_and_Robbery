<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Rust & Robbery 0.7.0 saves

The code of tag `v0.7.0` (commit `a4dd8ac763c4af2f634b64745350a1bb61737039e54f92c20b1ff79c30c2c850`) wrote these
files on 2026-12-24. Each file is unchanged from that run. The tests that read them are
`rr_core` `save::tests::published_v0_7_0_quicksaves_round_trip`, `save::tests::published_v0_7_0_quicksaves_keep_what_was_done`,
`campaign::profile::tests::a_published_v0_7_0_profile_loads_unchanged_with_the_high_preset` and `rr_game`
`savegame::tests::published_v0_7_0_saves_load_in_the_game_and_play_goes_on` (WISH-081, plan v0.8.0 D9 and C2b).

| File | Level | What it holds | SHA-256 |
|---|---|---|---|
| `quicksave-tutorial.json` | Practice yard | Benedikt's chest emptied, the shed door open, the rampart candle pinched, both straw targets hit, the bow, two loot items, Gerald away from his first post | `c326c8544039e53d67db93de0c945e81273eb598f140a1de6cadfad4d118b644` |
| `quicksave-mansion.json` | Mansion | The reliquary, the inkwell, the petty cash and the signet ring carried, the strongbox key, the study strongbox open with one item left, the desk candle out, Henrike knocked out, the cat met | `ad395900c5865582786d32ffe30c417efb4b1ab00f25ce49f0e0e19b105a796d` |
| `quicksave-warehouse.json` | Warehouse | The toll seal, the astrolabe and the harbour tolls carried, the toll chest open with one item left, the office candle out, Pieter knocked out, the dog met | `4760107e75777939a7c4d2e5b1ac800229c0a3c62ccac6d92dbaca0c3505f15f` |
| `profile.json` | Profile | The yard finished, 203 crowns, its best run (53 crowns of loot, 85 s); no graphics preset, because 0.7.0 kept none | `fd8bfb4d8dba03d8cb92b967adbc751cad0d963ef18fecb90a577e04df57ad3d` |

## How they were made

1. Unpack the tag into an empty folder: `git archive v0.7.0 | tar -x -C <folder>`.
2. Build it: `cargo build --locked -p rr_game`.
3. The yard and the profile: run the built game with `--headless --autoplay --save-dir <saves>`. The scripted player
   of 0.7.0 plays the whole yard. It quicksaves once on the way, after the straw targets, and writes the profile when
   the yard is finished. Both files come from that run.
4. The mansion and the warehouse: copy `make_save_fixtures.rs` from this folder into `crates/rr_game/tests/` of the
   unpacked tag and run `RR_FIXTURE_OUT=<out> cargo test --locked -p rr_game --test make_save_fixtures --
   --test-threads=1`. The file is a copy of that harness; nothing in this repository builds it.
   - Mansion: the scripted player of 0.7.0 walks its walnut-tree route until it has taken the petty cash. Then the
     harness stops it and moves the player to each spot. There it presses the game's own keys: it takes the strongbox
     key from the bedroom slipper and eases the study strongbox open. It takes the signet ring and knocks Henrike out
     from behind with the blackjack.
   - Warehouse: the scripted player walks its skylight route. The harness adds three steps after the astrolabe:
     walk to the toll chest, ease it open, take the harbour tolls. Then it stops the player, moves him behind Pieter
     and knocks Pieter out with the blackjack.
   - Each file is then written by the game's own quicksave command, and the harness checks the notice
     "Quicksaved.".

0.7.0 saves no door of the mansion or the warehouse, so only the yard file can hold an open door.

You can see that a copy is unchanged when `sha256sum *.json` prints the sums in the table above. The sums name these
files only: the routes wait for guards frame by frame, so a new run writes the same kind of state with other bytes.
`.gitattributes` keeps the files with LF line ends on every system, so the sums hold everywhere. The tests load each file
as version 5 and check that it saves and loads back equal.
